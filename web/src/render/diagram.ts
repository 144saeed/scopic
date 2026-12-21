import type { BlockIR } from "../ir/generated";
import { type InlineRenderContext, renderInlines } from "./inlines";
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

/** `{diagram}` (§6.5.5): a sanitised SVG asset, or Mermaid rendered lazily. */
export function renderDiagram(
  block: DiagramBlock,
  resolveAssetUrl: InlineRenderContext["resolveAssetUrl"],
  inlineCtx: InlineRenderContext,
): HTMLElement {
  const figure = document.createElement("figure");
  figure.className = "sc-diagram";
  const captionText = block.caption ? plainText(block.caption) : "";

  if (block.source.type === "svg") {
    figure.classList.add("sc-diagram-svg");
    const img = document.createElement("img");
    img.className = "sc-diagram-img";
    img.alt = captionText || "Diagram";
    if (resolveAssetUrl) img.src = resolveAssetUrl(block.source.asset);
    figure.appendChild(img);
  } else {
    figure.classList.add("sc-diagram-mermaid");
    const host = document.createElement("div");
    host.className = "sc-mermaid";
    host.setAttribute("role", "img");
    host.setAttribute("aria-label", captionText || "Diagram");
    const pre = document.createElement("pre");
    pre.className = "sc-mermaid-src";
    pre.textContent = block.source.code;
    host.appendChild(pre);
    figure.appendChild(host);
    const code = block.source.code;
    whenNearViewport(host, () => {
      queue = queue.then(() => drawMermaid(host, code));
    });
  }

  if (block.caption && block.caption.length > 0) {
    const cap = document.createElement("figcaption");
    cap.className = "sc-diagram-caption";
    renderInlines(block.caption, cap, inlineCtx);
    figure.appendChild(cap);
  }
  return figure;
}

/** Render one Mermaid diagram; on failure the source stays, with the error below it. */
async function drawMermaid(host: HTMLElement, code: string): Promise<void> {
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
    // Mermaid's own output, sanitised by it under `securityLevel: "strict"`.
    host.innerHTML = svg;
    host.dataset.rendered = "true";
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
  initialized = false;
  queue = Promise.resolve();
  counter = 0;
}
