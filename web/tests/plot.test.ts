// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import type { BlockIR } from "../src/ir/generated";
import { renderBlocks } from "../src/render/blocks";
import { loadJson, resetPlotsForTests } from "../src/render/plot";
import { resetRuntimesForTests } from "../src/render/runtimes";

type Win = Record<string, unknown>;

afterEach(() => {
  resetPlotsForTests();
  resetRuntimesForTests();
  for (const k of ["Plotly", "vega", "vegaEmbed", "vegaInterpreter"]) delete (window as unknown as Win)[k];
  document.head.innerHTML = "";
  document.body.innerHTML = "";
});

const dataUrl = (v: unknown) =>
  `data:application/json;base64,${btoa(unescape(encodeURIComponent(JSON.stringify(v))))}`;

function plot(kind: string, runtime: string, spec: unknown): { block: BlockIR; cb: never } {
  const block = {
    id: "p1",
    type: "plot",
    asset: { hash: "h", ext: "json" },
    plot_kind: kind,
    runtime,
    height: "300px",
    caption: [{ type: "text", text: "Profiles" }],
    label: null,
  } as unknown as BlockIR;
  return { block, cb: { resolveAssetUrl: () => dataUrl(spec), diagnostics: [] } as never };
}

function holder(name: string): void {
  const h = document.createElement("script");
  h.type = "text/plain";
  h.id = `scopic-rt-${name}`;
  h.dataset.src = `/rt/${name}.js`;
  document.head.appendChild(h);
}

async function settle(): Promise<void> {
  for (let i = 0; i < 10; i++) await new Promise((r) => setTimeout(r, 0));
}

describe("{plot} (§6.5.3)", () => {
  it("draws a Plotly figure with network links disabled", async () => {
    holder("plotly-basic");
    const calls: unknown[][] = [];
    (window as unknown as Win).Plotly = {
      newPlot: async (...args: unknown[]) => calls.push(args),
    };
    const root = document.createElement("div");
    document.body.appendChild(root);
    const { block, cb } = plot("plotly", "plotly-basic", {
      data: [{ y: [1, 2] }],
      layout: { title: "T" },
      config: { showLink: true, scrollZoom: true },
    });
    renderBlocks([block], root, cb);
    expect(root.querySelector(".sc-plot-host")?.getAttribute("style")).toContain("300px");
    expect(root.querySelector("figcaption")?.textContent).toBe("Profiles");
    await settle();
    expect(calls).toHaveLength(1);
    const [, data, layout, config] = calls[0] as [unknown, unknown, Win, Win];
    expect(data).toEqual([{ y: [1, 2] }]);
    expect(layout).toEqual({ autosize: true, title: "T" });
    expect(config).toMatchObject({ showLink: false, scrollZoom: true, displaylogo: false });
  });

  it("uses the smallest shipped Plotly bundle that covers the plot", async () => {
    holder("plotly-cartesian");
    holder("plotly-full");
    const root = document.createElement("div");
    document.body.appendChild(root);
    const { block, cb } = plot("plotly", "plotly-basic", { data: [] });
    renderBlocks([block], root, cb);
    await settle();
    const srcs = [...document.head.querySelectorAll("script[src]")].map((s) => s.getAttribute("src"));
    expect(srcs).toEqual(["/rt/plotly-cartesian.js"]);
  });

  it("embeds Vega-Lite with the CSP-safe interpreter and an offline loader", async () => {
    holder("vega");
    let opts: Win = {};
    const loader = { load: async () => "x", sanitize: async () => "x" };
    Object.assign(window as unknown as Win, {
      vega: { loader: () => loader },
      vegaInterpreter: { expressionInterpreter: "interp" },
      vegaEmbed: async (_el: unknown, _spec: unknown, o: Win) => {
        opts = o;
      },
    });
    const root = document.createElement("div");
    document.body.appendChild(root);
    const { block, cb } = plot("vega_lite", "vega", { $schema: "vega-lite", mark: "bar" });
    renderBlocks([block], root, cb);
    await settle();
    expect(opts).toMatchObject({ mode: "vega-lite", ast: true, expr: "interp", actions: false });
    await expect(loader.load()).rejects.toThrow("cannot load external data");
  });

  it("reports a missing runtime in place of the plot", async () => {
    const root = document.createElement("div");
    document.body.appendChild(root);
    const { block, cb } = plot("plotly", "plotly-basic", { data: [] });
    renderBlocks([block], root, cb);
    await settle();
    expect(root.querySelector(".sc-plot-error")?.textContent).toContain("not available");
  });

  it("decodes data: URL assets without fetch", async () => {
    await expect(loadJson(dataUrl({ a: "ü" }))).resolves.toEqual({ a: "ü" });
  });
});
