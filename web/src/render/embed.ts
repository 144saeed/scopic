import type { BlockIR } from "../ir/generated";
import { type InlineRenderContext, renderInlines } from "./inlines";
import { loadText } from "./plot";
import { whenNearViewport } from "./runtimes";

type EmbedBlock = Extract<BlockIR, { type: "embed" }>;

/**
 * The CSP prepended to every embed document (§11.9): no network at all. Must equal
 * `EMBED_CSP` in `crates/scopic-render/src/embed.rs` (checked by a test).
 */
export const EMBED_CSP =
  "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:";

const MIN_HEIGHT = 100;
const MAX_HEIGHT = 4000;
const frames = new Set<HTMLIFrameElement>();
let listening = false;

/** `{embed}` (§6.5.4): an opaque-origin, sandboxed `srcdoc` iframe, loaded lazily. */
export function renderEmbed(
  block: EmbedBlock,
  resolveAssetUrl: InlineRenderContext["resolveAssetUrl"],
  inlineCtx: InlineRenderContext,
): HTMLElement {
  const figure = document.createElement("figure");
  figure.className = "sc-embed";
  const frame = document.createElement("iframe");
  frame.className = "sc-embed-frame";
  // Tokens come from the IR enum, which cannot express same-origin, top navigation
  // or forms (§14.4).
  frame.setAttribute("sandbox", block.sandbox.join(" "));
  frame.setAttribute("referrerpolicy", "no-referrer");
  frame.setAttribute("loading", "lazy");
  frame.style.height = block.height;
  const captionText = block.caption ? plainText(block.caption) : "";
  frame.title = captionText || "Embedded content";
  figure.appendChild(frame);

  if (block.caption && block.caption.length > 0) {
    const cap = document.createElement("figcaption");
    cap.className = "sc-embed-caption";
    renderInlines(block.caption, cap, inlineCtx);
    figure.appendChild(cap);
  }

  const url = resolveAssetUrl?.(block.asset) ?? "";
  whenNearViewport(frame, () => {
    void loadText(url).then(
      (html) => {
        frame.srcdoc = `<meta http-equiv="Content-Security-Policy" content="${EMBED_CSP}">${html}`;
        frames.add(frame);
        listen();
      },
      (err: unknown) => {
        const note = document.createElement("p");
        note.className = "sc-embed-error";
        note.textContent = `Embed could not be loaded: ${err instanceof Error ? err.message : String(err)}`;
        figure.insertBefore(note, frame);
      },
    );
  });
  return figure;
}

/**
 * Resize protocol (§11.9): an embed may post `{scopic: "resize", height}`. Only
 * messages whose `source` is one of our frames count; heights are clamped.
 */
function listen(): void {
  if (listening || typeof window === "undefined") return;
  listening = true;
  window.addEventListener("message", (event: MessageEvent) => {
    const data = event.data as { scopic?: unknown; height?: unknown } | null;
    if (!data || data.scopic !== "resize" || typeof data.height !== "number") return;
    for (const frame of frames) {
      if (!frame.isConnected) {
        frames.delete(frame);
        continue;
      }
      if (event.source === frame.contentWindow) {
        const h = Math.min(MAX_HEIGHT, Math.max(MIN_HEIGHT, Math.round(data.height)));
        frame.style.height = `${h}px`;
      }
    }
  });
}

function plainText(inlines: NonNullable<EmbedBlock["caption"]>): string {
  const div = document.createElement("div");
  renderInlines(inlines, div, {});
  return (div.textContent ?? "").trim();
}

/** Test hook. */
export function resetEmbedsForTests(): void {
  frames.clear();
}
