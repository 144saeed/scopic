import { formatRoute } from "../core/route";
import type { BlockIR, DiagramPortalIR } from "../ir/generated";
import { type InlineRenderContext, inlinesToPlainText, renderInlines } from "./inlines";
import { loadText } from "./plot";
import { loadRuntime, whenNearViewport } from "./runtimes";

type DiagramBlock = Extract<BlockIR, { type: "diagram" }>;

interface MermaidApi {
  initialize(config: Record<string, unknown>): void;
  render(id: string, code: string): Promise<{ svg: string }>;
}

declare global {
  interface Window {
    mermaid?: MermaidApi;
  }
}

let initialized = false;
let queue: Promise<void> = Promise.resolve();
let counter = 0;

/**
 * Rendered SVG markup by source (Mermaid code or SVG asset URL). A diagram seen once
 * is inserted synchronously when its Port is shown again, so zooming out of a
 * diagram portal can measure the node it started from (§12.6.2a).
 */
const rendered = new Map<string, string>();

/**
 * `{diagram}` (§6.5.5): a sanitised SVG asset, or Mermaid rendered lazily. With
 * portals (D-12) the SVG is inlined so its nodes can be bound, and a link list under
 * the diagram always offers the same targets (keyboard, screen readers, print).
 */
export function renderDiagram(
  block: DiagramBlock,
  resolveAssetUrl: InlineRenderContext["resolveAssetUrl"],
  inlineCtx: InlineRenderContext,
): HTMLElement {
  const figure = document.createElement("figure");
  figure.className = "sc-diagram";
  const captionText = block.caption ? plainText(block.caption) : "";
  const portals = block.portals ?? [];

  if (block.source.type === "svg" && portals.length === 0) {
    figure.classList.add("sc-diagram-svg");
    const img = document.createElement("img");
    img.className = "sc-diagram-img";
    img.alt = captionText || "Diagram";
    if (resolveAssetUrl) img.src = resolveAssetUrl(block.source.asset);
    figure.appendChild(img);
  } else {
    const host = document.createElement("div");
    host.className = "sc-mermaid";
    host.setAttribute("role", portals.length > 0 ? "group" : "img");
    host.setAttribute("aria-label", captionText || "Diagram");
    figure.appendChild(host);
    if (block.source.type === "svg") {
      figure.classList.add("sc-diagram-svg");
      const url = resolveAssetUrl?.(block.source.asset) ?? "";
      const cached = rendered.get(url);
      if (cached !== undefined) {
        show(host, cached, portals);
      } else {
        whenNearViewport(host, () => {
          void loadText(url).then((svg) => {
            rendered.set(url, svg);
            if (host.isConnected) show(host, svg, portals);
          });
        });
      }
    } else {
      figure.classList.add("sc-diagram-mermaid");
      const code = block.source.code;
      const cached = rendered.get(code);
      if (cached !== undefined) {
        show(host, cached, portals);
      } else {
        const pre = document.createElement("pre");
        pre.className = "sc-mermaid-src";
        pre.textContent = code;
        host.appendChild(pre);
        whenNearViewport(host, () => {
          queue = queue.then(() => drawMermaid(host, code, portals));
        });
      }
    }
  }

  if (block.caption && block.caption.length > 0) {
    const cap = document.createElement("figcaption");
    cap.className = "sc-diagram-caption";
    renderInlines(block.caption, cap, inlineCtx);
    figure.appendChild(cap);
  }
  if (portals.length > 0) figure.appendChild(portalList(portals));
  return figure;
}

/** Insert rendered SVG markup and bind the portal nodes. */
function show(host: HTMLElement, svg: string, portals: readonly DiagramPortalIR[]): void {
  // Sanitised at compile time (SVG files) or by Mermaid under `securityLevel: "strict"`.
  host.innerHTML = svg;
  host.dataset.rendered = "true";
  // The host carries the role and name (img, or group with portal links). Mermaid's
  // own `role="img"` on the SVG would hide the links inside it (axe:
  // nested-interactive) and lacks a name (svg-img-alt), so the SVG defers to it.
  const root = host.querySelector(":scope > svg");
  if (root) {
    root.removeAttribute("aria-roledescription");
    if (portals.length > 0) root.setAttribute("role", "presentation");
    else root.setAttribute("aria-hidden", "true");
  }
  bindPortals(host, portals);
}

/**
 * Make each portal node a link (D-12): role, focus, name, and the same `data-nav`
 * attributes as a portal card, so the shell's click handler zooms from the node.
 */
export function bindPortals(host: Element, portals: readonly DiagramPortalIR[]): void {
  for (const p of portals) {
    const node = findNode(host, p.node);
    if (!node) continue;
    const isChild = p.card.kind.type === "child";
    node.classList.add("sc-dp-node", isChild ? "sc-dp-child" : "sc-dp-teleport");
    node.setAttribute("role", "link");
    node.setAttribute("tabindex", "0");
    node.setAttribute("aria-label", inlinesToPlainText(p.card.title));
    node.setAttribute("data-href", formatRoute(p.card.target));
    node.setAttribute("data-target-port", p.card.target);
    node.setAttribute("data-nav", isChild ? "zoom" : "teleport");
    if (p.card.kind.type === "teleport") {
      node.setAttribute("data-link-type", p.card.kind.link_type);
    }
    node.addEventListener("keydown", (ev) => {
      const key = (ev as KeyboardEvent).key;
      if (key !== "Enter" && key !== " ") return;
      ev.preventDefault();
      node.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
    });
  }
}

/** A node by key: Mermaid `data-id`, an SVG `id`, or a Graphviz `<title>`. */
function findNode(host: Element, key: string): Element | null {
  const esc = typeof CSS !== "undefined" && CSS.escape ? CSS.escape(key) : key;
  const direct =
    host.querySelector(`g.node[data-id="${esc}"]`) ?? host.querySelector(`[id="${esc}"]`);
  if (direct) return direct;
  for (const title of host.querySelectorAll("g.node > title")) {
    if (title.textContent === key) return title.parentElement;
  }
  return null;
}

/** The always-present link list under a diagram with portals. */
function portalList(portals: readonly DiagramPortalIR[]): HTMLElement {
  const nav = document.createElement("nav");
  nav.className = "sc-dp-list";
  nav.setAttribute("aria-label", "Parts of this diagram");
  const ul = document.createElement("ul");
  for (const p of portals) {
    const li = document.createElement("li");
    const a = document.createElement("a");
    a.className = "sc-dp-link";
    a.href = formatRoute(p.card.target);
    a.dataset.targetPort = p.card.target;
    const isChild = p.card.kind.type === "child";
    a.dataset.nav = isChild ? "zoom" : "teleport";
    if (p.card.kind.type === "teleport") a.dataset.linkType = p.card.kind.link_type;
    a.textContent = inlinesToPlainText(p.card.title);
    li.appendChild(a);
    ul.appendChild(li);
  }
  nav.appendChild(ul);
  return nav;
}

/** Render one Mermaid diagram; on failure the source stays, with the error below it. */
async function drawMermaid(
  host: HTMLElement,
  code: string,
  portals: readonly DiagramPortalIR[],
): Promise<void> {
  const ok = await loadRuntime("mermaid", () => window.mermaid !== undefined);
  const mermaid = window.mermaid;
  if (!ok || !mermaid || !host.isConnected) return;
  if (!initialized) {
    const dark = window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: dark ? "dark" : "default",
    });
    initialized = true;
  }
  counter += 1;
  const id = `sc-mermaid-${counter}`;
  try {
    const { svg } = await mermaid.render(id, code);
    rendered.set(code, svg);
    show(host, svg, portals);
  } catch (err) {
    const note = document.createElement("p");
    note.className = "sc-mermaid-error";
    note.textContent = `Mermaid: ${err instanceof Error ? err.message : String(err)}`;
    host.appendChild(note);
  } finally {
    // Mermaid's scratch elements (left behind when rendering fails).
    for (const scratch of [`d${id}`, `i${id}`]) {
      const el = document.getElementById(scratch);
      if (el && !host.contains(el)) el.remove();
    }
  }
}

function plainText(inlines: NonNullable<DiagramBlock["caption"]>): string {
  const div = document.createElement("div");
  renderInlines(inlines, div, {});
  return (div.textContent ?? "").trim();
}

/** Test hook. */
export function resetDiagramsForTests(): void {
  rendered.clear();
  initialized = false;
  queue = Promise.resolve();
  counter = 0;
}
