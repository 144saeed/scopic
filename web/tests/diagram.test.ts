// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import type { BlockIR } from "../src/ir/generated";
import { renderBlocks } from "../src/render/blocks";
import { resetDiagramsForTests } from "../src/render/diagram";
import { loadRuntime, resetRuntimesForTests } from "../src/render/runtimes";

afterEach(() => {
  resetDiagramsForTests();
  resetRuntimesForTests();
  delete (window as { mermaid?: unknown }).mermaid;
  document.head.innerHTML = "";
  document.body.innerHTML = "";
});

const callbacks = {
  resolveAssetUrl: (a: { hash: string; ext: string }) => `assets/${a.hash}.${a.ext}`,
  diagnostics: [],
};

function diagram(source: unknown, caption: string | null = null): BlockIR {
  return {
    id: "d1",
    type: "diagram",
    source,
    caption: caption === null ? null : [{ type: "text", text: caption }],
    label: null,
  } as unknown as BlockIR;
}

async function settle(): Promise<void> {
  for (let i = 0; i < 6; i++) await Promise.resolve();
}

describe("{diagram} (§6.5.5)", () => {
  it("shows an SVG asset as an image with the caption as alt text", () => {
    const root = document.createElement("div");
    renderBlocks(
      [diagram({ type: "svg", asset: { hash: "abc", ext: "svg" } }, "Data flow")],
      root,
      callbacks as never,
    );
    const img = root.querySelector("img.sc-diagram-img") as HTMLImageElement;
    expect(img.getAttribute("src")).toBe("assets/abc.svg");
    expect(img.alt).toBe("Data flow");
    expect(root.querySelector("figcaption")?.textContent).toBe("Data flow");
  });

  it("renders Mermaid with strict security, replacing the source", async () => {
    const calls: unknown[] = [];
    (window as unknown as { mermaid: unknown }).mermaid = {
      initialize: (c: unknown) => calls.push(c),
      render: async (id: string, code: string) => ({
        svg: `<svg id="${id}"><text>${code.length}</text></svg>`,
      }),
    };
    const root = document.createElement("div");
    document.body.appendChild(root);
    renderBlocks([diagram({ type: "mermaid", code: "graph TD; A-->B" })], root, callbacks as never);
    const host = root.querySelector(".sc-mermaid") as HTMLElement;
    expect(host.querySelector("pre")?.textContent).toBe("graph TD; A-->B");
    await settle();
    expect(host.dataset.rendered).toBe("true");
    expect(host.querySelector("svg")).not.toBeNull();
    expect(calls).toEqual([
      { startOnLoad: false, securityLevel: "strict", theme: "default" },
    ]);
  });

  it("keeps the source and shows the error when Mermaid cannot parse it", async () => {
    (window as unknown as { mermaid: unknown }).mermaid = {
      initialize: () => {},
      render: async () => {
        throw new Error("Parse error on line 1");
      },
    };
    const root = document.createElement("div");
    document.body.appendChild(root);
    renderBlocks([diagram({ type: "mermaid", code: "graph ???" })], root, callbacks as never);
    await settle();
    expect(root.querySelector("pre")?.textContent).toBe("graph ???");
    expect(root.querySelector(".sc-mermaid-error")?.textContent).toContain("Parse error");
  });

  it("stays as source when no runtime is shipped", async () => {
    const root = document.createElement("div");
    document.body.appendChild(root);
    renderBlocks([diagram({ type: "mermaid", code: "graph LR" })], root, callbacks as never);
    await settle();
    expect(root.querySelector(".sc-mermaid")?.hasAttribute("data-rendered")).toBe(false);
  });
});

describe("loadRuntime (§11.4)", () => {
  it("injects one src script per runtime and resolves when it is ready", async () => {
    const holder = document.createElement("script");
    holder.type = "text/plain";
    holder.id = "scopic-rt-mermaid";
    holder.dataset.src = "/rt/mermaid.js";
    document.head.appendChild(holder);
    const a = loadRuntime("mermaid", () => window.mermaid !== undefined);
    const b = loadRuntime("mermaid", () => window.mermaid !== undefined);
    expect(a).toBe(b);
    const loaders = [...document.head.querySelectorAll("script")].filter((s) => s.src);
    expect(loaders.map((s) => s.getAttribute("src"))).toEqual(["/rt/mermaid.js"]);
    (window as unknown as { mermaid: unknown }).mermaid = {};
    loaders[0]?.dispatchEvent(new Event("load"));
    await expect(a).resolves.toBe(true);
  });
});

describe("deferred hydration (MG-6)", () => {
  it("starts heavy blocks only after the running transition ends", async () => {
    const { holdHydration, releaseHydration } = await import("../src/render/runtimes");
    let rendered = 0;
    (window as unknown as { mermaid: unknown }).mermaid = {
      initialize: () => {},
      render: async () => {
        rendered += 1;
        return { svg: "<svg></svg>" };
      },
    };
    holdHydration();
    const root = document.createElement("div");
    document.body.appendChild(root);
    renderBlocks([diagram({ type: "mermaid", code: "graph TD" })], root, callbacks as never);
    await settle();
    expect(rendered).toBe(0);
    expect(root.querySelector("pre")?.textContent).toBe("graph TD");
    releaseHydration();
    await settle();
    expect(rendered).toBe(1);
  });
});
