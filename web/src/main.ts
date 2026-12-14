import type { PortId } from "./ir/loader";
import type { CrossLinkIR, MapIR, PortSummaryIR } from "./ir/generated";
import { createDataSource, type MapDataSource } from "./ir/loader";
import { animateStageTransition, type TransitionMode } from "./nav/motion";
import { buildBreadcrumbChain, parseHashRoute } from "./nav/router";
import { renderBlocks } from "./render/blocks";
import { renderInlines } from "./render/inlines";

export class ScopicApp {
  private manifest!: MapIR;
  private currentPortId: PortId | null = null;
  private pendingTransition: TransitionMode = { kind: "none" };
  private pendingFocusId: string | undefined;

  constructor(
    private readonly rootEl: HTMLElement,
    private readonly dataSource: MapDataSource,
  ) {}

  async mount(): Promise<void> {
    this.manifest = await this.dataSource.loadManifest();
    window.addEventListener("hashchange", () => {
      void this.renderCurrentRoute();
    });
    window.addEventListener("keydown", (ev) => {
      const target = ev.target as HTMLElement | null;
      if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName))
        return;
      if (
        (ev.key === "Backspace" || ev.key === "u" || ev.key === "U") &&
        !ev.metaKey &&
        !ev.ctrlKey
      ) {
        this.navigateUp();
      }
    });
    await this.renderCurrentRoute();
  }

  zoomInTo(portId: PortId, sourceEl: HTMLElement): void {
    this.pendingTransition = {
      kind: "zoom",
      sourceRect: sourceEl.getBoundingClientRect(),
    };
    this.pendingFocusId = undefined;
    this.setRouteHash(portId);
  }

  teleportTo(portId: PortId, focusBlockId?: string): void {
    const fromIdx = this.manifest.ports.findIndex(
      (p) => p.id === this.currentPortId,
    );
    const toIdx = this.manifest.ports.findIndex((p) => p.id === portId);
    const dir: 1 | -1 = toIdx >= fromIdx ? 1 : -1;
    this.pendingTransition = { kind: "teleport", direction: dir };
    this.pendingFocusId = focusBlockId;
    this.setRouteHash(portId, focusBlockId);
  }

  navigateUp(): void {
    if (!this.currentPortId) return;
    const summary = this.manifest.ports.find(
      (p) => p.id === this.currentPortId,
    );
    if (summary?.parent) {
      this.pendingTransition = { kind: "zoom", sourceRect: null };
      this.pendingFocusId = undefined;
      this.setRouteHash(summary.parent);
    }
  }

  private setRouteHash(portId: PortId, focus?: string): void {
    const nextHash = focus
      ? `#/port/${encodeURIComponent(portId)}/${encodeURIComponent(focus)}`
      : `#/port/${encodeURIComponent(portId)}`;
    if (window.location.hash === nextHash) {
      void this.renderCurrentRoute();
    } else {
      window.location.hash = nextHash;
    }
  }

  async renderCurrentRoute(): Promise<void> {
    const route = parseHashRoute(window.location.hash, this.manifest);
    this.currentPortId = route.portId;
    const port = await this.dataSource.loadPort(route.portId);
    const chain = buildBreadcrumbChain(this.manifest, route.portId);
    const summary = this.manifest.ports.find((p) => p.id === route.portId);
    const macros = Object.fromEntries(this.manifest.map.math_macros);

    this.rootEl.innerHTML = "";

    // Top navigation & breadcrumb bar
    const nav = document.createElement("header");
    nav.className = "sc-topbar";

    const mapTitle = document.createElement("span");
    mapTitle.className = "sc-map-title";
    mapTitle.textContent = this.manifest.map.title;
    nav.appendChild(mapTitle);

    if (summary?.parent) {
      const upBtn = document.createElement("button");
      upBtn.type = "button";
      upBtn.className = "sc-up-btn";
      upBtn.title = "Go up to canonical parent (Backspace / U)";
      upBtn.textContent = "↑ Up";
      upBtn.addEventListener("click", () => this.navigateUp());
      nav.appendChild(upBtn);
    }

    const crumbs = document.createElement("nav");
    crumbs.className = "sc-breadcrumbs";
    crumbs.setAttribute("aria-label", "Breadcrumb");
    chain.forEach((item, idx) => {
      if (idx > 0) {
        const sep = document.createElement("span");
        sep.className = "sc-crumb-sep";
        sep.textContent = "/";
        crumbs.appendChild(sep);
      }
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className =
        item.id === route.portId ? "sc-crumb sc-crumb-active" : "sc-crumb";
      btn.textContent = item.title;
      btn.addEventListener("click", () => {
        if (item.id !== route.portId) {
          this.pendingTransition = { kind: "zoom", sourceRect: null };
          this.setRouteHash(item.id);
        }
      });
      crumbs.appendChild(btn);
    });
    nav.appendChild(crumbs);

    if (
      this.manifest.diagnostics.error > 0 ||
      this.manifest.diagnostics.warning > 0
    ) {
      const diagBadge = document.createElement("span");
      diagBadge.className = "sc-diag-summary";
      diagBadge.textContent = `⚠ ${this.manifest.diagnostics.error} err · ${this.manifest.diagnostics.warning} warn`;
      nav.appendChild(diagBadge);
    }

    this.rootEl.appendChild(nav);

    // Main Port article stage
    const article = document.createElement("main");
    article.className = "sc-port-stage";

    const header = document.createElement("div");
    header.className = "sc-port-header";
    const h1 = document.createElement("h1");
    h1.className = "sc-port-title";
    renderInlines(port.title, h1, {
      onTeleport: (tid, blk) => this.teleportTo(tid, blk),
      resolveAssetUrl: (a) => this.dataSource.resolveAssetUrl(a),
      macros,
    });
    header.appendChild(h1);
    article.appendChild(header);

    const body = document.createElement("div");
    body.className = "sc-port-body";
    renderBlocks(port.blocks, body, {
      onZoomInPort: (targetId, cardEl) => this.zoomInTo(targetId, cardEl),
      onTeleportPort: (targetId, focusBlk) =>
        this.teleportTo(targetId, focusBlk),
      resolveAssetUrl: (asset) => this.dataSource.resolveAssetUrl(asset),
      diagnostics: port.diagnostics,
      macros,
    });
    article.appendChild(body);

    // Footnotes section
    if (port.footnotes.length > 0) {
      const fnSec = document.createElement("section");
      fnSec.className = "sc-footnotes";
      const ol = document.createElement("ol");
      for (const fn of port.footnotes) {
        const li = document.createElement("li");
        li.value = fn.n;
        renderBlocks(fn.blocks, li, {
          onZoomInPort: (targetId, cardEl) => this.zoomInTo(targetId, cardEl),
          onTeleportPort: (targetId, focusBlk) =>
            this.teleportTo(targetId, focusBlk),
          resolveAssetUrl: (asset) => this.dataSource.resolveAssetUrl(asset),
          diagnostics: port.diagnostics,
          macros,
        });
        ol.appendChild(li);
      }
      fnSec.appendChild(ol);
      article.appendChild(fnSec);
    }

    // Related Cross-Links footer panel (T-5 / MG-5)
    const relatedLinks = this.collectRelatedLinks(route.portId);
    if (relatedLinks.length > 0) {
      article.appendChild(this.renderRelatedPanel(relatedLinks));
    }

    this.rootEl.appendChild(article);

    const transition = this.pendingTransition;
    this.pendingTransition = { kind: "none" };
    animateStageTransition(transition, article);

    const focusTarget = this.pendingFocusId ?? route.focus;
    this.pendingFocusId = undefined;
    if (focusTarget) {
      const focusEl =
        document.getElementById(focusTarget) ??
        document.querySelector<HTMLElement>(
          `[data-anchor-name="${focusTarget}"]`,
        );
      if (focusEl) {
        focusEl.classList.add("sc-focus-highlight");
        focusEl.scrollIntoView?.({ behavior: "smooth", block: "center" });
      }
    }
  }

  private collectRelatedLinks(
    portId: PortId,
  ): Array<{ target: PortSummaryIR; link: CrossLinkIR; incoming: boolean }> {
    const byId = new Map<PortId, PortSummaryIR>(
      this.manifest.ports.map((p) => [p.id, p]),
    );
    const out: Array<{
      target: PortSummaryIR;
      link: CrossLinkIR;
      incoming: boolean;
    }> = [];
    const seen = new Set<string>();

    for (const link of this.manifest.cross_links) {
      if (link.from === portId) {
        const target = byId.get(link.to);
        const key = `out:${link.to}:${link.link_type}`;
        if (target && !seen.has(key)) {
          seen.add(key);
          out.push({ target, link, incoming: false });
        }
      } else if (link.to === portId) {
        const target = byId.get(link.from);
        const key = `in:${link.from}:${link.link_type}`;
        if (target && !seen.has(key)) {
          seen.add(key);
          out.push({ target, link, incoming: true });
        }
      }
    }
    return out;
  }

  private renderRelatedPanel(
    items: Array<{
      target: PortSummaryIR;
      link: CrossLinkIR;
      incoming: boolean;
    }>,
  ): HTMLElement {
    const aside = document.createElement("aside");
    aside.className = "sc-related-panel";

    const title = document.createElement("h2");
    title.className = "sc-related-title";
    title.textContent = "Related Ports (Cross-Links)";
    aside.appendChild(title);

    const list = document.createElement("div");
    list.className = "sc-related-list";

    for (const { target, link, incoming } of items) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "sc-related-chip";
      const relLabel = incoming ? `← ${link.link_type}` : `${link.link_type} →`;
      btn.textContent = `${relLabel}: ${target.title} ↗`;
      btn.addEventListener("click", () => this.teleportTo(target.id));
      list.appendChild(btn);
    }

    aside.appendChild(list);
    return aside;
  }
}

if (typeof document !== "undefined") {
  const mountNode = document.getElementById("scopic-app");
  if (mountNode) {
    const app = new ScopicApp(mountNode, createDataSource());
    void app.mount();
  }
}
