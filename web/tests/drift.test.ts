// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { AnchorIR, BlockIR } from "../src/ir/generated";
import { renderBlocks } from "../src/render/blocks";

type Drift = AnchorIR["drift"];

function anchor(drift: Partial<Drift>, stale = false, withSlice = true): BlockIR {
  const a: AnchorIR = {
    key: "index/step",
    name: "step",
    target: { type: "symbol", file: "src/a.py", path: "Solver.step" },
    caption: null,
    implements: [],
    collapse: "full",
    slice: withSlice
      ? {
          file: "src/a.py",
          lang: "python",
          start_line: 4,
          end_line: 4,
          symbol_kind: null,
          qualified_path: null,
          signature_lines: null,
          lines: [[[0, "x = 1"]]],
          emphasize: [],
          stale,
        }
      : null,
    drift: { state: "fresh", baselined: true, relocated_to: null, candidates: [], ...drift },
  };
  return { id: "b1", type: "anchor", ...a };
}

function render(block: BlockIR, showDrift?: boolean, dev?: { acks: string[]; opens: string[] }): HTMLElement {
  const host = document.createElement("div");
  renderBlocks([block], host, {
    resolveAssetUrl: () => "",
    diagnostics: [],
    showDrift,
    onAck: dev ? (key) => dev.acks.push(key) : undefined,
    onOpen: dev ? (origin, file, line) => dev.opens.push(`${origin}:${file}:${line}`) : undefined,
  });
  return host;
}

describe("drift badges (§7.4)", () => {
  it("labels unreviewed anchors and explains states in the pill title", () => {
    const pill = render(anchor({ baselined: false })).querySelector(".sc-drift-pill")!;
    expect(pill.textContent).toBe("unreviewed");
    expect(pill.getAttribute("title")).toContain("--baseline");
    const changed = render(anchor({ state: "changed" })).querySelector(".sc-drift-pill")!;
    expect(changed.className).toContain("sc-drift-changed");
    expect(render(anchor({})).querySelector(".sc-drift-note")).toBeNull();
  });

  it("shows where a moved anchor went", () => {
    const host = render(
      anchor({ state: "moved", relocated_to: { file: "src/b.py", path: "Solver.advance", start_line: 12 } }),
    );
    expect(host.querySelector(".sc-drift-note")!.textContent).toBe(
      "Moved to src/b.py#Solver.advance (line 12).",
    );
    const region = render(anchor({ state: "moved", relocated_to: { file: "a.txt", path: "L5-L9", start_line: 5 } }));
    expect(region.querySelector(".sc-drift-note")!.textContent).toBe("Moved to a.txt:L5-L9.");
  });

  it("lists A508 candidates and marks stale slices", () => {
    const host = render(
      anchor(
        {
          state: "broken",
          candidates: [
            { file: "a.py", path: "x", start_line: 1 },
            { file: "a.py", path: "y", start_line: 5 },
          ],
        },
        true,
      ),
    );
    const note = host.querySelector(".sc-drift-note")!.textContent!;
    expect(note).toContain("2 times: a.py#x (line 1); a.py#y (line 5).");
    expect(note).toContain("last known lines");
    expect(host.querySelector(".sc-slice-stale")).not.toBeNull();
  });

  it("hides badges and notes when show_drift is off", () => {
    const host = render(anchor({ state: "changed" }), false);
    expect(host.querySelector(".sc-drift-pill")).toBeNull();
    expect(host.querySelector(".sc-drift-note")).toBeNull();
    expect(host.querySelector("figure")!.className).toBe("sc-anchor");
  });

  it("dev: Mark reviewed on changed/moved anchors and open-in-editor on the location", () => {
    const dev = { acks: [] as string[], opens: [] as string[] };
    const changed = render(anchor({ state: "changed" }), true, dev);
    const btn = changed.querySelector<HTMLButtonElement>(".sc-ack-btn")!;
    btn.click();
    expect(dev.acks).toEqual(["index/step"]);
    expect(btn.disabled).toBe(true);
    changed.querySelector<HTMLButtonElement>("button.sc-anchor-loc")!.click();
    expect(dev.opens).toEqual(["target:src/a.py:4"]);

    expect(render(anchor({}), true, dev).querySelector(".sc-ack-btn")).toBeNull();
    // Bundles: no dev controls.
    const bundle = render(anchor({ state: "changed" }));
    expect(bundle.querySelector(".sc-ack-btn")).toBeNull();
    expect(bundle.querySelector("button.sc-anchor-loc")).toBeNull();
  });
});
