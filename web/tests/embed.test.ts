// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import type { BlockIR } from "../src/ir/generated";
import { renderBlocks } from "../src/render/blocks";
import { EMBED_CSP, resetEmbedsForTests } from "../src/render/embed";
import { resetRuntimesForTests } from "../src/render/runtimes";

afterEach(() => {
  resetEmbedsForTests();
  resetRuntimesForTests();
  document.body.innerHTML = "";
});

const html = "<p>hi</p><script>parent.postMessage({scopic:'resize',height:9000},'*')</script>";
const dataUrl = `data:text/html;base64,${btoa(html)}`;

function embed(sandbox: string[]): BlockIR {
  return {
    id: "e1",
    type: "embed",
    asset: { hash: "h", ext: "html" },
    height: "200px",
    caption: [{ type: "text", text: "Try it" }],
    sandbox,
  } as unknown as BlockIR;
}

async function settle(): Promise<void> {
  for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0));
}

describe("{embed} (§6.5.4, §11.9)", () => {
  it("is a sandboxed srcdoc iframe with the no-network CSP first", async () => {
    const root = document.createElement("div");
    document.body.appendChild(root);
    renderBlocks([embed(["allow-scripts", "allow-popups"])], root, {
      resolveAssetUrl: () => dataUrl,
      diagnostics: [],
    } as never);
    const frame = root.querySelector("iframe") as HTMLIFrameElement;
    expect(frame.getAttribute("sandbox")).toBe("allow-scripts allow-popups");
    expect(frame.getAttribute("sandbox")).not.toContain("same-origin");
    expect(frame.getAttribute("referrerpolicy")).toBe("no-referrer");
    expect(frame.title).toBe("Try it");
    await settle();
    expect(frame.srcdoc).toBe(
      `<meta http-equiv="Content-Security-Policy" content="${EMBED_CSP}">${html}`,
    );
  });

  it("resizes only for messages from its own frame, clamped to 100–4000 px", async () => {
    const root = document.createElement("div");
    document.body.appendChild(root);
    renderBlocks([embed(["allow-scripts"])], root, {
      resolveAssetUrl: () => dataUrl,
      diagnostics: [],
    } as never);
    await settle();
    const frame = root.querySelector("iframe") as HTMLIFrameElement;
    window.dispatchEvent(
      new MessageEvent("message", { data: { scopic: "resize", height: 9000 }, source: window }),
    );
    expect(frame.style.height).toBe("200px");
    window.dispatchEvent(
      new MessageEvent("message", {
        data: { scopic: "resize", height: 9000 },
        source: frame.contentWindow,
      }),
    );
    expect(frame.style.height).toBe("4000px");
    window.dispatchEvent(
      new MessageEvent("message", {
        data: { scopic: "resize", height: 12 },
        source: frame.contentWindow,
      }),
    );
    expect(frame.style.height).toBe("100px");
  });
});
