// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { AnchorIR, BlockIR } from "../src/ir/generated";
import { appendHlLine, renderBlocks } from "../src/render/blocks";

const callbacks = { resolveAssetUrl: () => "", diagnostics: [] };

function anchorBlock(collapse: "full" | "signature"): BlockIR {
  const anchor: AnchorIR = {
    key: "index/step",
    name: "step",
    target: { type: "symbol", file: "src/a.py", path: "step" },
    caption: null,
    implements: [],
    collapse,
    slice: {
      file: "src/a.py",
      lang: "python",
      start_line: 4,
      end_line: 6,
      symbol_kind: "function",
      qualified_path: "step",
      signature_lines: 1,
      lines: [
        [[1, "def"], [0, " "], [2, "step"], [0, "(u):"]],
        [[0, "    "], [4, '"""Advance."""']],
        [[0, "    "], [1, "return"], [0, " u"]],
      ],
      emphasize: [3],
      stale: false,
    },
    drift: { state: "fresh", baselined: false, relocated_to: null, candidates: [] },
  };
  return { id: "b1", type: "anchor", ...anchor };
}

describe("syntax highlighting (§4.4 class table)", () => {
  it("maps classes to sc-hl-* spans and keeps plain text bare", () => {
    const host = document.createElement("span");
    appendHlLine(host, [
      [1, "fn"],
      [0, " "],
      [2, "main"],
      [99, "?"],
    ]);
    expect(host.textContent).toBe("fn main?");
    expect(host.innerHTML).toBe('<span class="sc-hl-kw">fn</span> <span class="sc-hl-fn">main</span>?');
  });
});

describe(":collapse: signature (§6.5.2)", () => {
  it("folds the body behind a toggle and expands on click", () => {
    const host = document.createElement("div");
    renderBlocks([anchorBlock("signature")], host, callbacks);
    const wrap = host.querySelector(".sc-slice")!;
    expect(wrap.classList.contains("sc-slice-collapsed")).toBe(true);
    const lines = host.querySelectorAll(".sc-code-line");
    expect(lines).toHaveLength(3);
    expect(host.querySelectorAll(".sc-code-line-folded")).toHaveLength(2);
    expect(lines[2]!.classList.contains("sc-code-line-emph")).toBe(true);
    expect(lines[0]!.querySelector(".sc-line-num")!.textContent).toBe("4");

    const toggle = host.querySelector<HTMLButtonElement>(".sc-fold-toggle")!;
    expect(toggle.textContent).toBe("⋯ 2 more lines");
    toggle.click();
    expect(wrap.classList.contains("sc-slice-collapsed")).toBe(false);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
  });

  it("renders full slices without a toggle", () => {
    const host = document.createElement("div");
    renderBlocks([anchorBlock("full")], host, callbacks);
    expect(host.querySelector(".sc-fold-toggle")).toBeNull();
    expect(host.querySelectorAll(".sc-code-line-folded")).toHaveLength(0);
  });
});
