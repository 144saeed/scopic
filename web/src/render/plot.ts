import type { BlockIR } from "../ir/generated";
import { type InlineRenderContext, renderInlines } from "./inlines";
import { loadAssetText } from "../ir/jsonp";
import { loadRuntime, whenNearViewport } from "./runtimes";

type PlotBlock = Extract<BlockIR, { type: "plot" }>;

interface PlotlyApi {
  newPlot(
    el: HTMLElement,
    data: unknown[],
    layout: Record<string, unknown>,
    config: Record<string, unknown>,
  ): Promise<unknown>;
}

interface VegaLoader {
  load: (...args: unknown[]) => Promise<never>;
  sanitize: (...args: unknown[]) => Promise<never>;
}

declare global {
  interface Window {
    Plotly?: PlotlyApi;
    vega?: { loader(): VegaLoader };
    vegaEmbed?: (
      el: HTMLElement,
      spec: unknown,
      opts: Record<string, unknown>,
    ) => Promise<unknown>;
    vegaInterpreter?: { expressionInterpreter: unknown };
  }
}

/** Plotly partial bundles, smallest first (§11.6). */
const PLOTLY = ["plotly-basic", "plotly-cartesian", "plotly-full"] as const;
let plotlyRank = -1;

/** `{plot}` (§6.5.3): a Plotly figure or Vega(-Lite) spec, drawn when near the viewport. */
export function renderPlot(
  block: PlotBlock,
  resolveAssetUrl: InlineRenderContext["resolveAssetUrl"],
  inlineCtx: InlineRenderContext,
): HTMLElement {
  const figure = document.createElement("figure");
  figure.className = `sc-plot sc-plot-${block.plot_kind}`;
  const host = document.createElement("div");
  host.className = "sc-plot-host";
  host.style.height = block.height;
  const wait = document.createElement("p");
  wait.className = "sc-plot-status";
  wait.textContent = "Loading plot…";
  host.appendChild(wait);
  figure.appendChild(host);

  if (block.caption && block.caption.length > 0) {
    const cap = document.createElement("figcaption");
    cap.className = "sc-plot-caption";
    renderInlines(block.caption, cap, inlineCtx);
    figure.appendChild(cap);
  }
  const url = resolveAssetUrl?.(block.asset) ?? "";
  whenNearViewport(host, () => {
    void drawPlot(host, block, url).catch((err: unknown) => {
      wait.textContent = `Plot could not be drawn: ${err instanceof Error ? err.message : String(err)}`;
      wait.classList.add("sc-plot-error");
    });
  });
  return figure;
}

async function drawPlot(host: HTMLElement, block: PlotBlock, url: string): Promise<void> {
  const spec = (await loadJson(url)) as Record<string, unknown>;
  if (block.plot_kind === "plotly") {
    if (!(await ensurePlotly(block.runtime))) throw new Error("the Plotly runtime is not available");
    const plotly = window.Plotly;
    if (!plotly || !host.isConnected) return;
    host.replaceChildren();
    const layout = { autosize: true, ...(spec.layout as Record<string, unknown> | undefined) };
    const config = {
      ...(spec.config as Record<string, unknown> | undefined),
      responsive: true,
      displaylogo: false,
      // No cloud or editor links: a Bundle never talks to the network (NFR-9).
      showLink: false,
      showSendToCloud: false,
      showEditInChartStudio: false,
    };
    await plotly.newPlot(host, (spec.data as unknown[] | undefined) ?? [], layout, config);
  } else {
    const ok = await loadRuntime(
      "vega",
      () => window.vegaEmbed !== undefined && window.vegaInterpreter !== undefined,
    );
    const embed = window.vegaEmbed;
    if (!ok || !embed || !host.isConnected) throw new Error("the Vega runtime is not available");
    host.replaceChildren();
    host.style.height = "";
    host.style.minHeight = block.height;
    const dark = window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
    await embed(host, spec, {
      mode: block.plot_kind === "vega_lite" ? "vega-lite" : "vega",
      renderer: "svg",
      actions: false,
      // CSP-safe expression evaluation (§11.9): no `new Function`.
      ast: true,
      expr: window.vegaInterpreter?.expressionInterpreter,
      loader: offlineLoader(),
      ...(dark ? { theme: "dark" } : {}),
    });
  }
}

/** Data must be inline in the spec: a Bundle never fetches (NFR-9). */
function offlineLoader(): VegaLoader | undefined {
  const base = window.vega?.loader();
  if (!base) return undefined;
  const refuse = (): Promise<never> =>
    Promise.reject(new Error("plots cannot load external data; inline it in the spec"));
  base.load = refuse;
  base.sanitize = refuse;
  return base;
}

/**
 * The map ships one Plotly bundle (the largest any plot needs); a plot asks for its own
 * minimum and gets the smallest shipped bundle that covers it. In dev every holder
 * exists, so a larger bundle replaces a smaller one when first needed.
 */
async function ensurePlotly(min: string): Promise<boolean> {
  const start = Math.max(0, PLOTLY.indexOf(min as (typeof PLOTLY)[number]));
  for (let r = start; r < PLOTLY.length; r++) {
    if (plotlyRank >= r && window.Plotly) return true;
    const name = PLOTLY[r] as string;
    if (!document.getElementById(`scopic-rt-${name}`)) continue;
    if (plotlyRank >= 0) delete window.Plotly;
    const ok = await loadRuntime(name, () => window.Plotly !== undefined);
    if (ok) plotlyRank = Math.max(plotlyRank, r);
    return ok;
  }
  return false;
}

/**
 * Text asset: decoded in place for `data:` URLs (single file), read from its JSONP
 * twin in the static folder; only the dev server `fetch`es (§11.2).
 */
export async function loadText(url: string): Promise<string> {
  const comma = url.indexOf(",");
  if (url.startsWith("data:") && comma > 0 && url.slice(0, comma).endsWith(";base64")) {
    const binary = atob(url.slice(comma + 1));
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    return new TextDecoder().decode(bytes);
  }
  const jsonp = loadAssetText(url);
  if (jsonp) return jsonp;
  const res = await fetch(url);
  if (!res.ok) throw new Error(`asset ${url}: ${res.status}`);
  return res.text();
}

/** JSON asset (see `loadText`). */
export async function loadJson(url: string): Promise<unknown> {
  return JSON.parse(await loadText(url));
}

/** Test hook. */
export function resetPlotsForTests(): void {
  plotlyRank = -1;
}
