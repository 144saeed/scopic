/**
 * ScOpic web shell (§12): chrome + one scroll layer per Port, driven by the pure
 * nav reducer (§12.3) and the WAAPI motion engine (§12.6).
 */
import { MapIndex } from "./core/map-index";
import {
  type NavEffect,
  type NavEvent,
  type NavState,
  announcement,
  initialNavState,
  reduce,
} from "./core/nav-reducer";
import {
  type FocusRef,
  formatRoute,
  parseRoute,
  resolveRoute,
} from "./core/route";
import type {
  CrossLinkIR,
  LinkTypeIR,
  PortIR,
  PortSummaryIR,
} from "./ir/generated";
import type { PortId } from "./ir/loader";
import { createDataSource, type MapDataSource } from "./ir/loader";
import { GESTURE, ZoomOutGesture } from "./nav/gesture";
import {
  MotionEngine,
  type MotionPrefs,
  type Rect,
  startsDegraded,
  systemMotionPrefs,
} from "./motion/engine";
import { renderBlocks, TELEPORT_DESC_ID } from "./render/blocks";
import { inlinesToPlainText, renderInlines } from "./render/inlines";

const LINK_TYPES: readonly LinkTypeIR[] = [
  "see-also",
  "implements",
  "derives-from",
  "uses",
  "validates",
];

export interface ShellOptions {
  /** Override motion preferences (tests); defaults to the live system setting. */
  motionPrefs?: () => MotionPrefs;
}

export class ScopicApp {
  private index!: MapIndex;
  private state: NavState = initialNavState();
  private readonly motion = new MotionEngine(
    typeof navigator !== "undefined" &&
      startsDegraded(navigator as Navigator & { deviceMemory?: number }),
  );
  private readonly gesture = new ZoomOutGesture();
  /** `timeStamp` of the last scroll in the active layer (momentum guard for overscroll). */
  private lastScrollAt = -Infinity;
  private readonly scrollMemo = new Map<PortId, number>();
  private generation = 0;

  private stage!: HTMLElement;
  private layer: HTMLElement | null = null;
  private crumbs!: HTMLOListElement;
  private upBtn!: HTMLButtonElement;
  private announcer!: HTMLElement;
  private toast!: HTMLElement;

  constructor(
    private readonly rootEl: HTMLElement,
    private readonly dataSource: MapDataSource,
    private readonly options: ShellOptions = {},
  ) {}

  async mount(): Promise<void> {
    this.index = new MapIndex(await this.dataSource.loadManifest());
    this.buildChrome();

    window.addEventListener("popstate", (ev) => {
      const entryId =
        typeof ev.state?.scop === "number" ? (ev.state.scop as number) : null;
      const route = resolveRoute(window.location.hash, this.index);
      void this.dispatch({
        type: "POPSTATE",
        entryId,
        port: route.port,
        focus: route.focus,
      });
    });
    window.addEventListener("keydown", (ev) => this.onKey(ev));
    this.rootEl.addEventListener("click", (ev) => this.onClick(ev));
    this.stage.addEventListener("wheel", (ev) => this.onWheel(ev), { passive: false });
    // `scroll` does not bubble; capture it from the layers.
    this.stage.addEventListener(
      "scroll",
      (ev) => {
        this.lastScrollAt = ev.timeStamp;
      },
      { capture: true, passive: true },
    );

    const route = resolveRoute(window.location.hash, this.index);
    if (route.notFound) this.showToast("Port not found");
    await this.dispatch({
      type: "DEEP_LINK",
      port: route.port,
      focus: route.focus,
    });
  }

  /** Apply one navigation event: reduce, sync browser history, then render. */
  async dispatch(event: NavEvent, cardEl?: HTMLElement): Promise<void> {
    // MG-1: a new event first finishes the running transition instantly.
    this.motion.settle();
    const from = this.state.current;
    const [next, effect] = reduce(this.state, event, this.index);
    this.state = next;
    this.applyHistory(effect);

    if (effect.bump) {
      if (this.layer) this.motion.bump(this.layer, this.prefs());
      return;
    }
    const to = next.current;
    if (to === null) return;
    if (to === from && this.layer) {
      this.applyFocus(this.layer, next.focus, true);
      return;
    }

    const gen = ++this.generation;
    const port = await this.dataSource.loadPort(to);
    if (gen !== this.generation) return; // superseded while loading

    this.show(port, effect, cardEl ?? null);
  }

  // ── rendering ────────────────────────────────────────────────────────────

  private show(port: PortIR, effect: NavEffect, cardEl: HTMLElement | null): void {
    const out = this.layer;
    const t = effect.transition;
    const inn = this.renderLayer(port);
    const stageRect = this.stage.getBoundingClientRect();
    let rect: Rect | null = null;

    if (out) {
      this.scrollMemo.set(out.dataset.port!, out.scrollTop);
      out.removeAttribute("data-active");
      out.setAttribute("aria-hidden", "true");
    }

    if (t.kind === "zoom-out" && out) {
      // §12.6.3: lay the parent out hidden, restore its scroll, centre the card.
      inn.style.visibility = "hidden";
      this.stage.insertBefore(inn, out);
      inn.scrollTop = this.scrollMemo.get(port.id) ?? 0;
      const card = findCard(inn, t.via);
      if (card) {
        centreInLayer(inn, card);
        rect = relativeRect(card.getBoundingClientRect(), stageRect);
      }
      inn.style.visibility = "";
    } else {
      if (t.kind === "zoom-in" && out) {
        const card = cardEl ?? findCard(out, t.via);
        if (card) rect = relativeRect(card.getBoundingClientRect(), stageRect);
      }
      this.stage.appendChild(inn);
      const memo = this.scrollMemo.get(port.id);
      if (effect.announce?.kind === "back" || effect.announce?.kind === "forward") {
        inn.scrollTop = memo ?? 0;
      }
    }

    inn.dataset.active = "";
    this.layer = inn;
    this.updateChrome(port.id);

    this.motion.run(
      t,
      out,
      inn,
      rect,
      { width: this.stage.clientWidth, height: this.stage.clientHeight },
      this.prefs(),
      () => {
        out?.remove();
        inn.style.transform = "";
        inn.style.opacity = "";
        if (this.layer !== inn) return;
        if (effect.announce) {
          this.announce(announcement(effect.announce, port.id, this.index));
        }
        // §12.9: focus moves to the Port's heading (or the focus target).
        this.applyFocus(inn, this.state.focus, out !== null);
      },
    );
  }

  private renderLayer(port: PortIR): HTMLElement {
    const layer = document.createElement("section");
    layer.className = "scop-layer";
    layer.dataset.port = port.id;
    layer.setAttribute("aria-label", this.index.title(port.id));

    const macros = Object.fromEntries(this.index.manifest.map.math_macros);
    const ctx = {
      resolveAssetUrl: (a: Parameters<MapDataSource["resolveAssetUrl"]>[0]) =>
        this.dataSource.resolveAssetUrl(a),
      diagnostics: port.diagnostics,
      macros,
      showDrift: this.index.manifest.map.show_drift,
    };

    const article = document.createElement("article");
    article.className = "sc-port-stage";

    const h1 = document.createElement("h1");
    h1.className = "sc-port-title";
    h1.tabIndex = -1;
    renderInlines(port.title, h1, ctx);
    article.appendChild(h1);

    const body = document.createElement("div");
    body.className = "sc-port-body";
    renderBlocks(withoutTitleHeading(port), body, ctx);
    article.appendChild(body);

    if (port.footnotes.length > 0) {
      const fnSec = document.createElement("section");
      fnSec.className = "sc-footnotes";
      const ol = document.createElement("ol");
      for (const fn of port.footnotes) {
        const li = document.createElement("li");
        li.value = fn.n;
        renderBlocks(fn.blocks, li, ctx);
        ol.appendChild(li);
      }
      fnSec.appendChild(ol);
      article.appendChild(fnSec);
    }

    const related = this.collectRelatedLinks(port.id);
    if (related.length > 0) article.appendChild(this.renderRelatedPanel(related));

    layer.appendChild(article);
    return layer;
  }

  private buildChrome(): void {
    this.rootEl.innerHTML = "";
    this.rootEl.classList.add("scop-root");

    const header = document.createElement("header");
    header.className = "sc-topbar";

    const mapTitle = document.createElement("span");
    mapTitle.className = "sc-map-title";
    mapTitle.textContent = this.index.manifest.map.title;
    header.appendChild(mapTitle);

    this.upBtn = document.createElement("button");
    this.upBtn.type = "button";
    this.upBtn.className = "sc-up-btn";
    this.upBtn.title = "Go up to canonical parent (Backspace / U)";
    this.upBtn.textContent = "↑ Up";
    this.upBtn.addEventListener("click", () => void this.dispatch({ type: "UP" }));
    header.appendChild(this.upBtn);

    const nav = document.createElement("nav");
    nav.className = "sc-breadcrumbs";
    nav.setAttribute("aria-label", "Breadcrumb");
    this.crumbs = document.createElement("ol");
    this.crumbs.className = "sc-crumb-list";
    nav.appendChild(this.crumbs);
    header.appendChild(nav);

    const counts = this.index.manifest.diagnostics;
    if (counts.error > 0 || counts.warning > 0) {
      const badge = document.createElement("span");
      badge.className = "sc-diag-summary";
      badge.textContent = `⚠ ${counts.error} err · ${counts.warning} warn`;
      header.appendChild(badge);
    }
    this.rootEl.appendChild(header);

    this.stage = document.createElement("main");
    this.stage.className = "scop-stage";
    this.rootEl.appendChild(this.stage);

    this.announcer = document.createElement("div");
    this.announcer.className = "sr-only";
    this.announcer.setAttribute("aria-live", "polite");
    this.rootEl.appendChild(this.announcer);

    const desc = document.createElement("span");
    desc.id = TELEPORT_DESC_ID;
    desc.className = "sr-only";
    desc.textContent = "Related, opens elsewhere in the map";
    this.rootEl.appendChild(desc);

    this.toast = document.createElement("div");
    this.toast.className = "sc-toast";
    this.toast.setAttribute("role", "status");
    this.toast.hidden = true;
    this.rootEl.appendChild(this.toast);
  }

  private updateChrome(current: PortId): void {
    this.upBtn.hidden = this.index.parent(current) === null;
    this.crumbs.replaceChildren();
    for (const p of this.index.chain(current)) {
      const li = document.createElement("li");
      li.className = "sc-crumb-item";
      const a = document.createElement("a");
      a.href = formatRoute(p.id);
      a.textContent = p.title;
      if (p.id === current) {
        a.className = "sc-crumb sc-crumb-active";
        a.setAttribute("aria-current", "page");
      } else {
        a.className = "sc-crumb";
        a.dataset.nav = "ancestor";
      }
      li.appendChild(a);
      this.crumbs.appendChild(li);
    }
    document.title = `${this.index.title(current)} · ${this.index.manifest.map.title}`;
  }

  // ── input ────────────────────────────────────────────────────────────────

  private onClick(ev: MouseEvent): void {
    if (ev.defaultPrevented || ev.button !== 0) return;
    if (ev.metaKey || ev.ctrlKey || ev.shiftKey || ev.altKey) return; // new tab etc.
    const a = (ev.target as Element | null)?.closest?.("a[data-nav]");
    if (!(a instanceof HTMLAnchorElement) || !this.rootEl.contains(a)) return;
    const route = parseRoute(a.getAttribute("href") ?? "");
    const target = route ? this.index.resolve(route.port) : null;
    if (!route || target === null) return;
    ev.preventDefault();

    switch (a.dataset.nav) {
      case "zoom":
        void this.dispatch({ type: "ZOOM_IN", target }, a);
        break;
      case "ancestor":
        void this.dispatch({ type: "ANCESTOR", target });
        break;
      default:
        void this.dispatch({
          type: "TELEPORT",
          target,
          linkType: asLinkType(a.dataset.linkType),
          focus: route.focus,
        });
    }
  }

  private onWheel(ev: WheelEvent): void {
    const up = this.gesture.feed({
      deltaY: ev.deltaY,
      deltaMode: ev.deltaMode,
      ctrlKey: ev.ctrlKey,
      time: ev.timeStamp,
      // At the top, and settled there: momentum from scrolling up must not zoom out.
      atTop:
        (this.layer?.scrollTop ?? 0) <= 0 &&
        ev.timeStamp - this.lastScrollAt > GESTURE.windowMs,
    });
    if (up) {
      ev.preventDefault();
      void this.dispatch({ type: "UP" });
    } else if (ev.ctrlKey && ev.deltaY > 0) {
      // A pinch-in in progress is ours, not the browser's page zoom.
      ev.preventDefault();
    }
  }

  private onKey(ev: KeyboardEvent): void {
    const t = ev.target as HTMLElement | null;
    if (
      t &&
      (["INPUT", "TEXTAREA", "SELECT", "IFRAME"].includes(t.tagName) ||
        t.isContentEditable)
    ) {
      return;
    }
    // Enter activates links natively; Space does not, so cards get it here (§12.8).
    if (ev.key === " " && t instanceof HTMLAnchorElement && t.classList.contains("sc-portal-card")) {
      ev.preventDefault();
      t.click();
      return;
    }
    if (ev.metaKey || ev.ctrlKey) return;
    if (ev.altKey) {
      if (ev.key === "ArrowLeft") {
        ev.preventDefault();
        history.back();
      } else if (ev.key === "ArrowRight") {
        ev.preventDefault();
        history.forward();
      }
      return;
    }
    if (ev.key === "Backspace" || ev.key === "u" || ev.key === "U") {
      ev.preventDefault();
      void this.dispatch({ type: "UP" });
    } else if (ev.key === "Home") {
      ev.preventDefault();
      void this.dispatch({ type: "ANCESTOR", target: this.index.root });
    }
  }

  // ── effects ──────────────────────────────────────────────────────────────

  private applyHistory(effect: NavEffect): void {
    for (const { op, entry } of effect.history) {
      const url = formatRoute(entry.port, entry.focus);
      const state = { scop: entry.id };
      try {
        if (op === "push") history.pushState(state, "", url);
        else history.replaceState(state, "", url);
      } catch {
        // Sandboxed frames may refuse history access; navigation still works.
      }
    }
  }

  private applyFocus(layer: HTMLElement, focus: FocusRef | null, moveFocus: boolean): void {
    const target = focus ? this.findFocusTarget(layer, focus) : null;
    if (target) {
      for (const el of layer.querySelectorAll(".sc-focus-highlight")) {
        el.classList.remove("sc-focus-highlight");
      }
      target.classList.add("sc-focus-highlight");
      if (!target.hasAttribute("tabindex")) target.tabIndex = -1;
      target.focus?.({ preventScroll: true });
      target.scrollIntoView?.({ block: "center" });
      return;
    }
    if (moveFocus) {
      layer.querySelector<HTMLElement>("h1.sc-port-title")?.focus({ preventScroll: true });
    }
  }

  private findFocusTarget(layer: HTMLElement, f: FocusRef): HTMLElement | null {
    const q = (sel: string) => layer.querySelector<HTMLElement>(sel);
    const v = cssEscape(f.value);
    switch (f.kind) {
      case "block":
        return q(`[data-block-id="${v}"]`);
      case "heading":
        return q(`[data-slug="${v}"]`);
      case "anchor":
        return q(`[data-anchor-key="${v}"]`) ?? q(`[data-anchor-name="${v}"]`);
      case "eq":
      case "ref": {
        const hit = this.index.label(f.value);
        return hit ? q(`[data-block-id="${cssEscape(hit.block)}"]`) : null;
      }
    }
  }

  private announce(text: string): void {
    this.announcer.textContent = "";
    // A fresh text node in a new task makes screen readers repeat identical text.
    setTimeout(() => {
      this.announcer.textContent = text;
    }, 0);
  }

  private showToast(text: string): void {
    this.toast.textContent = text;
    this.toast.hidden = false;
    setTimeout(() => {
      this.toast.hidden = true;
    }, 3000);
  }

  private prefs(): MotionPrefs {
    return (this.options.motionPrefs ?? systemMotionPrefs)();
  }

  // ── Related panel (T-5, MG-5) ────────────────────────────────────────────

  private collectRelatedLinks(
    portId: PortId,
  ): Array<{ target: PortSummaryIR; link: CrossLinkIR; incoming: boolean }> {
    const out: Array<{ target: PortSummaryIR; link: CrossLinkIR; incoming: boolean }> = [];
    const seen = new Set<string>();
    for (const link of this.index.manifest.cross_links) {
      const incoming = link.to === portId;
      if (link.from !== portId && !incoming) continue;
      const other = incoming ? link.from : link.to;
      const target = this.index.get(other);
      const key = `${incoming ? "in" : "out"}:${other}:${link.link_type}`;
      if (target && !seen.has(key)) {
        seen.add(key);
        out.push({ target, link, incoming });
      }
    }
    return out;
  }

  private renderRelatedPanel(
    items: Array<{ target: PortSummaryIR; link: CrossLinkIR; incoming: boolean }>,
  ): HTMLElement {
    const aside = document.createElement("aside");
    aside.className = "sc-related-panel";
    const title = document.createElement("h2");
    title.className = "sc-related-title";
    title.textContent = "Related";
    aside.appendChild(title);

    const list = document.createElement("div");
    list.className = "sc-related-list";
    for (const { target, link, incoming } of items) {
      const a = document.createElement("a");
      a.href = formatRoute(target.id);
      a.className = "sc-related-chip";
      a.dataset.nav = "teleport";
      a.dataset.linkType = link.link_type;
      const rel = incoming ? `← ${link.link_type}` : `${link.link_type} →`;
      a.textContent = `${rel}: ${target.title} ↗`;
      list.appendChild(a);
    }
    aside.appendChild(list);
    return aside;
  }
}

/** The title is rendered as the layer's `<h1>`; drop a leading H1 that repeats it. */
export function withoutTitleHeading(port: PortIR): PortIR["blocks"] {
  const first = port.blocks[0];
  if (
    first?.type === "heading" &&
    first.level === 1 &&
    inlinesToPlainText(first.inlines).trim() === inlinesToPlainText(port.title).trim()
  ) {
    return port.blocks.slice(1);
  }
  return port.blocks;
}

function findCard(layer: HTMLElement, target: PortId): HTMLElement | null {
  return layer.querySelector<HTMLElement>(
    `a.sc-portal-card[data-target-port="${cssEscape(target)}"]`,
  );
}

function relativeRect(r: DOMRect, stage: DOMRect): Rect {
  return { x: r.left - stage.left, y: r.top - stage.top, w: r.width, h: r.height };
}

/** Scroll `layer` so `el` is centred when it is not fully visible (clamped). */
function centreInLayer(layer: HTMLElement, el: HTMLElement): void {
  const lr = layer.getBoundingClientRect();
  const er = el.getBoundingClientRect();
  if (er.top >= lr.top && er.bottom <= lr.bottom) return;
  const delta = er.top + er.height / 2 - (lr.top + lr.height / 2);
  const max = Math.max(0, layer.scrollHeight - layer.clientHeight);
  layer.scrollTop = Math.min(max, Math.max(0, layer.scrollTop + delta));
}

function asLinkType(raw: string | undefined): LinkTypeIR | null {
  return LINK_TYPES.includes(raw as LinkTypeIR) ? (raw as LinkTypeIR) : null;
}

function cssEscape(s: string): string {
  return typeof CSS !== "undefined" && typeof CSS.escape === "function"
    ? CSS.escape(s)
    : s.replace(/["\\]/g, "\\$&");
}

if (typeof document !== "undefined") {
  const mountNode = document.getElementById("scopic-app");
  if (mountNode) {
    const app = new ScopicApp(mountNode, createDataSource());
    void app.mount();
  }
}
