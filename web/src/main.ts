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
import { DevChannel } from "./ir/dev";
import type {
  CrossLinkIR,
  DiagnosticIR,
  LinkTypeIR,
  MapIR,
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
} from "./motion/engine";
import {
  type MotionSetting,
  loadMotionSetting,
  resolveMotion,
  saveMotionSetting,
  systemReducedMotion,
  watchSystemMotion,
} from "./motion/prefs";
import { createHelpDialog, type HelpDialog } from "./ui/help";
import { renderBlocks, TELEPORT_DESC_ID } from "./render/blocks";
import {
  blockKey,
  captureAnchor,
  reconcileBlocks,
  restoreAnchor,
  type ScrollAnchor,
} from "./render/reconcile";
import { inlinesToPlainText, renderInlines } from "./render/inlines";

/** §12.9: live updates are announced at most once per 5 s. */
const LIVE_ANNOUNCE_MS = 5000;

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
  /** Called with the Port now on screen (dev: subscribe to its updates). */
  onShow?: (port: PortId) => void;
  /** Dev only: "Mark reviewed" (§7.7). */
  onAck?: (key: string) => void;
  /** Dev only: open in editor (§10.8). */
  onOpen?: (origin: "map" | "target", file: string, line: number) => void;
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
  /** The Port rendered in `layer` (for in-place reconciliation). */
  private shown: PortIR | null = null;
  /** A live update that arrived during a transition. */
  private deferred: PortIR | null = null;
  private crumbs!: HTMLOListElement;
  private upBtn!: HTMLButtonElement;
  private announcer!: HTMLElement;
  private toast!: HTMLElement;
  private mapTitle!: HTMLElement;
  private diagBadge!: HTMLElement;
  private banner!: HTMLElement;
  private bannerText!: HTMLElement;
  private help!: HelpDialog;
  private motionSetting: MotionSetting = "system";
  /** `performance.now()` of the last "Content updated." (§12.9: at most one per 5 s). */
  private lastLiveAnnounce = -Infinity;

  constructor(
    private readonly rootEl: HTMLElement,
    private readonly dataSource: MapDataSource,
    private readonly options: ShellOptions = {},
  ) {}

  async mount(): Promise<void> {
    this.index = new MapIndex(await this.dataSource.loadManifest());
    this.motionSetting = loadMotionSetting();
    this.buildChrome();
    this.syncMotionAttr();
    watchSystemMotion(() => this.syncMotionAttr());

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

  /** The Port on screen. */
  currentPort(): PortId | null {
    return this.state.current;
  }

  /** IR version of the loaded manifest (dev hello). */
  irVersion(): string {
    return this.index.manifest.ir_version;
  }

  /** Apply one navigation event: reduce, sync browser history, then render. */
  async dispatch(event: NavEvent, cardEl?: Element): Promise<void> {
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

  // ── live updates (dev, §10.7 / §12.11) ──────────────────────────────────

  /** A new manifest: refresh chrome; leave a removed Port for the root. */
  applyMap(manifest: MapIR, changed: readonly PortId[], removed: readonly PortId[]): void {
    const previous = this.index;
    this.index = new MapIndex(manifest);
    this.dataSource.evict?.([...changed, ...removed]);
    this.setBanner(null);
    this.rootEl.removeAttribute("data-compiling");
    this.syncMapTitle();
    this.renderDiagSummary();
    const current = this.state.current;
    if (current === null) return;
    if (removed.includes(current) || !this.index.has(current)) {
      // §12.11 step 5: the nearest surviving ancestor, else the root.
      const ancestors = previous.has(current) ? previous.chain(current).map((p) => p.id) : [];
      const target =
        ancestors.reverse().find((id) => id !== current && this.index.has(id)) ?? this.index.root;
      this.showToast("This Port was removed");
      void this.dispatch({ type: "DEEP_LINK", port: target, focus: null });
      return;
    }
    this.updateChrome(current);
  }

  /**
   * A pushed Port: cache it; if it is on screen, update it **in place** (§12.11):
   * unchanged blocks keep their DOM, the reader's block stays where it was, focus
   * stays in a surviving block. No navigation, no zoom reset.
   */
  applyPort(port: PortIR): void {
    this.dataSource.prime?.(port);
    const layer = this.layer;
    const before = this.shown;
    if (port.id !== this.state.current || !layer || !before) return;
    // Subscribing to a Port answers with its current shard: nothing to redraw.
    if (port.content_hash === before.content_hash) return;
    // Never cut a zoom short (MG-1 is for user input): apply when it has finished.
    if (this.motion.busy) {
      this.deferred = port;
      return;
    }
    const body = layer.querySelector<HTMLElement>(".sc-port-body");
    const article = layer.querySelector<HTMLElement>(".sc-port-stage");
    const fresh = this.renderLayer(port);
    const freshBody = fresh.querySelector<HTMLElement>(".sc-port-body");
    const freshArticle = fresh.querySelector<HTMLElement>(".sc-port-stage");
    if (!body || !article || !freshBody || !freshArticle) return;

    const focused = document.activeElement;
    const hadFocus = focused instanceof HTMLElement && layer.contains(focused);
    const anchor = captureAnchor(layer, body);

    const context = String(this.index.manifest.map.show_drift);
    const oldKeys = new Map(
      withoutTitleHeading(before).map((b) => [b.id, blockKey(b, before.diagnostics, context)]),
    );
    const newKeys = new Map(
      withoutTitleHeading(port).map((b) => [b.id, blockKey(b, port.diagnostics, context)]),
    );
    reconcileBlocks(body, freshBody, (id) => oldKeys.get(id) === newKeys.get(id));

    // Title, footnotes and the Related panel are small: take them from the fresh render.
    const title = article.querySelector(".sc-port-title");
    const freshTitle = freshArticle.querySelector(".sc-port-title");
    if (title && freshTitle) title.replaceChildren(...Array.from(freshTitle.childNodes));
    for (const sel of [".sc-footnotes", ".sc-related-panel"]) {
      article.querySelector(sel)?.remove();
      const next = freshArticle.querySelector(sel);
      if (next) article.appendChild(next);
    }
    layer.setAttribute("aria-label", this.index.title(port.id));
    this.shown = port;

    restoreAnchor(layer, body, anchor);
    const now = typeof performance !== "undefined" ? performance.now() : Date.now();
    if (now - this.lastLiveAnnounce >= LIVE_ANNOUNCE_MS) {
      this.lastLiveAnnounce = now;
      this.announce("Content updated.");
    }
    if (hadFocus) {
      const el = focused as HTMLElement;
      if (!el.isConnected) {
        this.focusNearestHeading(layer, anchor);
      } else if (document.activeElement !== el) {
        el.focus({ preventScroll: true }); // a moved node loses focus
      }
    }
  }

  /** §12.11 step 6: focus the heading of the nearest surviving block, else the title. */
  private focusNearestHeading(layer: HTMLElement, anchor: ScrollAnchor | null): void {
    const start = anchor ? anchor.order.indexOf(anchor.id) : -1;
    for (let i = start; i >= 0; i--) {
      const el = layer.querySelector<HTMLElement>(`[data-block-id="${cssEscape(anchor!.order[i]!)}"]`);
      if (el && /^H[1-6]$/.test(el.tagName)) {
        el.tabIndex = -1;
        el.focus({ preventScroll: true });
        return;
      }
    }
    layer.querySelector<HTMLElement>(".sc-port-title")?.focus({ preventScroll: true });
  }

  /** Dev: a short status message. */
  notify(text: string): void {
    this.showToast(text);
  }

  /** Dev: a compile started. */
  markCompiling(): void {
    this.rootEl.dataset.compiling = "";
  }

  /** Dev: a fatal error; the last good map stays navigable (§10.6). */
  showFatal(diagnostic: DiagnosticIR): void {
    this.rootEl.removeAttribute("data-compiling");
    this.setBanner(`${diagnostic.code}: ${diagnostic.message}`);
  }

  private setBanner(text: string | null): void {
    this.banner.hidden = text === null;
    this.bannerText.textContent = text ?? "";
  }

  private renderDiagSummary(): void {
    const counts = this.index.manifest.diagnostics;
    this.diagBadge.hidden = counts.error === 0 && counts.warning === 0;
    this.diagBadge.textContent = `⚠ ${counts.error} err · ${counts.warning} warn`;
  }

  // ── rendering ────────────────────────────────────────────────────────────

  private show(port: PortIR, effect: NavEffect, cardEl: Element | null): void {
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
    this.shown = port;
    this.updateChrome(port.id);
    this.options.onShow?.(port.id);

    // §17.4: the e2e suite reads `scopic:transition` measures (MG-1, ≤ 300 ms).
    const t0 = typeof performance !== "undefined" ? performance.now() : 0;
    this.motion.run(
      t,
      out,
      inn,
      rect,
      { width: this.stage.clientWidth, height: this.stage.clientHeight },
      this.prefs(),
      () => {
        if (out && typeof performance?.measure === "function") {
          try {
            performance.measure("scopic:transition", { start: t0, detail: t.kind });
          } catch {
            // Older engines without measure options: no mark, nothing else changes.
          }
        }
        out?.remove();
        inn.style.transform = "";
        inn.style.opacity = "";
        if (this.layer !== inn) return;
        const deferred = this.deferred;
        this.deferred = null;
        if (deferred) this.applyPort(deferred);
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
      onAck: this.options.onAck,
      onOpen: this.options.onOpen,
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

    this.mapTitle = document.createElement("span");
    this.mapTitle.className = "sc-map-title";
    this.syncMapTitle();
    header.appendChild(this.mapTitle);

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

    this.diagBadge = document.createElement("span");
    this.diagBadge.className = "sc-diag-summary";
    header.appendChild(this.diagBadge);
    this.renderDiagSummary();

    const helpBtn = document.createElement("button");
    helpBtn.type = "button";
    helpBtn.className = "sc-help-btn";
    helpBtn.setAttribute("aria-label", "Keyboard shortcuts and settings");
    helpBtn.title = "Keyboard shortcuts and settings (?)";
    helpBtn.textContent = "?";
    helpBtn.addEventListener("click", () => this.help.open());
    header.appendChild(helpBtn);
    this.rootEl.appendChild(header);

    this.help = createHelpDialog(
      () => this.motionSetting,
      (s) => this.setMotion(s),
    );
    this.rootEl.appendChild(this.help.el);

    this.banner = document.createElement("div");
    this.banner.className = "sc-dev-banner";
    this.banner.setAttribute("role", "alert");
    this.banner.hidden = true;
    this.bannerText = document.createElement("span");
    this.banner.appendChild(this.bannerText);
    const dismiss = document.createElement("button");
    dismiss.type = "button";
    dismiss.className = "sc-dev-banner-close";
    dismiss.setAttribute("aria-label", "Dismiss");
    dismiss.textContent = "×";
    dismiss.addEventListener("click", () => this.setBanner(null));
    this.banner.appendChild(dismiss);
    this.rootEl.appendChild(this.banner);

    this.stage = document.createElement("main");
    this.stage.className = "scop-stage";
    this.rootEl.appendChild(this.stage);

    // Inside the banner landmark (axe: region), not after `<main>`.
    this.announcer = document.createElement("div");
    this.announcer.className = "sr-only";
    this.announcer.setAttribute("aria-live", "polite");
    header.appendChild(this.announcer);

    const desc = document.createElement("span");
    desc.id = TELEPORT_DESC_ID;
    desc.className = "sr-only";
    desc.textContent = "Related, opens elsewhere in the map";
    header.appendChild(desc);

    this.toast = document.createElement("div");
    this.toast.className = "sc-toast";
    this.toast.setAttribute("role", "status");
    this.toast.hidden = true;
    this.rootEl.appendChild(this.toast);
  }

  /**
   * The map title, unless the root Port has the same title: then the first
   * breadcrumb already says it, and the top bar would show it twice.
   */
  private syncMapTitle(): void {
    const title = this.index.manifest.map.title;
    this.mapTitle.textContent = title;
    this.mapTitle.hidden = this.index.title(this.index.root) === title;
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
    // Links, and diagram portal nodes (SVG elements with `data-href`, D-12).
    const a = (ev.target as Element | null)?.closest?.("a[data-nav], [data-nav][data-href]");
    if (!(a instanceof HTMLElement || a instanceof SVGElement) || !this.rootEl.contains(a)) {
      return;
    }
    const route = parseRoute(a.getAttribute("href") ?? a.getAttribute("data-href") ?? "");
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
    // A shell whose root left the document (tests, embedding hosts) stays quiet.
    if (!this.rootEl.isConnected) return;
    const t = ev.target as HTMLElement | null;
    if (
      t &&
      (["INPUT", "TEXTAREA", "SELECT", "IFRAME"].includes(t.tagName) ||
        t.isContentEditable)
    ) {
      return;
    }
    // The help dialog is modal: it handles its own keys (`Esc` closes it).
    if (this.help.isOpen) return;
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
    if (ev.key === "?") {
      ev.preventDefault();
      this.help.open();
    } else if (ev.key === "f" || ev.key === "F") {
      ev.preventDefault();
      this.toggleFullscreen();
    } else if (ev.key === "Backspace" || ev.key === "u" || ev.key === "U") {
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
    return this.options.motionPrefs
      ? this.options.motionPrefs()
      : resolveMotion(this.motionSetting, systemReducedMotion());
  }

  /** The motion setting in effect (system, reduced or full; §12.6.7). */
  motionSettingInUse(): MotionSetting {
    return this.motionSetting;
  }

  private setMotion(s: MotionSetting): void {
    this.motionSetting = s;
    saveMotionSetting(s);
    this.syncMotionAttr();
  }

  /** CSS follows the effective setting: `data-motion="reduced|full"` on the root. */
  private syncMotionAttr(): void {
    this.rootEl.dataset.motion = this.prefs().reduced ? "reduced" : "full";
  }

  private toggleFullscreen(): void {
    const doc = document as Document & { fullscreenElement?: Element | null };
    try {
      if (doc.fullscreenElement) void document.exitFullscreen?.();
      else void document.documentElement.requestFullscreen?.();
    } catch {
      // Not allowed here (e.g. inside an iframe without `allowfullscreen`).
    }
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

/**
 * What a zoom starts from or returns to: the portal card, else the diagram node, else
 * its entry in the diagram's link list (§12.6.2a).
 */
function findCard(layer: HTMLElement, target: PortId): Element | null {
  const t = cssEscape(target);
  return (
    layer.querySelector(`a.sc-portal-card[data-target-port="${t}"]`) ??
    layer.querySelector(`.sc-dp-node[data-target-port="${t}"]`) ??
    layer.querySelector(`a.sc-dp-link[data-target-port="${t}"]`)
  );
}

function relativeRect(r: DOMRect, stage: DOMRect): Rect {
  return { x: r.left - stage.left, y: r.top - stage.top, w: r.width, h: r.height };
}

/** Scroll `layer` so `el` is centred when it is not fully visible (clamped). */
function centreInLayer(layer: HTMLElement, el: Element): void {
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
    const dev = window.__SCOPIC_DEV__;
    let channel: DevChannel | null = null;
    const app = new ScopicApp(mountNode, createDataSource(), {
      onShow: (port) => channel?.subscribe([port]),
      onAck: dev ? (key) => channel?.ack([key]) : undefined,
      onOpen: dev ? (origin, file, line) => channel?.openInEditor(origin, file, line) : undefined,
    });
    void app.mount().then(() => {
      if (!dev) return;
      const url = new URL(dev.ws, window.location.href);
      url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
      channel = new DevChannel(url.toString(), app.irVersion(), {
        onMap: (m, changed, removed) => app.applyMap(m, changed, removed),
        onPort: (p) => app.applyPort(p),
        onCompiling: () => app.markCompiling(),
        onFatal: (d) => app.showFatal(d),
        onReload: () => window.location.reload(),
        onAckResult: (_keys, ok, message) =>
          app.notify(ok ? (message ?? "Marked reviewed") : `Not recorded: ${message ?? "error"}`),
      });
      channel.connect();
      const current = app.currentPort();
      if (current) channel.subscribe([current]);
    });
  }
}
