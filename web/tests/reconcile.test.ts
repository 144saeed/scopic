// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { BlockIR, DiagnosticIR } from "../src/ir/generated";
import { blockKey, captureAnchor, reconcileBlocks, restoreAnchor } from "../src/render/reconcile";

/** Lay blocks out vertically (40px each) and make the layer scrollable. */
function layout(layer: HTMLElement, body: HTMLElement): void {
  const top = () => 100;
  layer.getBoundingClientRect = () => ({ top: top(), bottom: top() + 200 }) as DOMRect;
  Object.defineProperty(layer, "scrollHeight", { configurable: true, value: 1000 });
  Object.defineProperty(layer, "clientHeight", { configurable: true, value: 200 });
  Array.from(body.children).forEach((el, i) => {
    (el as HTMLElement).getBoundingClientRect = () => {
      const y = top() + i * 40 - layer.scrollTop;
      return { top: y, bottom: y + 40 } as DOMRect;
    };
  });
}

function blockEls(ids: string[], label = "v1"): HTMLElement {
  const body = document.createElement("div");
  for (const id of ids) {
    const p = document.createElement("p");
    p.dataset.blockId = id;
    p.textContent = `${id} ${label}`;
    body.appendChild(p);
  }
  return body;
}

const para = (id: string, text: string): BlockIR => ({
  id,
  type: "paragraph",
  inlines: [{ type: "text", text }],
});

describe("in-place reconciliation (§12.11)", () => {
  it("keys blocks by content, context and their own diagnostics", () => {
    const d: DiagnosticIR = {
      code: "SCOP-R401",
      severity: "warning",
      message: "m",
      port: "p",
      block: "a",
      span: null,
      help: null,
      related: [],
    };
    expect(blockKey(para("a", "x"), [], "true")).toBe(blockKey(para("a", "x"), [], "true"));
    expect(blockKey(para("a", "x"), [], "true")).not.toBe(blockKey(para("a", "y"), [], "true"));
    expect(blockKey(para("a", "x"), [d], "true")).not.toBe(blockKey(para("a", "x"), [], "true"));
    expect(blockKey(para("b", "x"), [d], "true")).toBe(blockKey(para("b", "x"), [], "true"));
    expect(blockKey(para("a", "x"), [], "true")).not.toBe(blockKey(para("a", "x"), [], "false"));
  });

  it("keeps unchanged block nodes, replaces changed ones, follows the new order", () => {
    const body = blockEls(["a", "b", "c"]);
    const [a, b] = Array.from(body.children);
    (a as HTMLElement).dataset.hydrated = "plot"; // e.g. a hydrated plot
    const fresh = blockEls(["b", "a", "d"], "v2");
    const kept = reconcileBlocks(body, fresh, (id) => id === "a");
    expect([...kept]).toEqual(["a"]);
    expect(Array.from(body.children).map((e) => e.textContent)).toEqual(["b v2", "a v1", "d v2"]);
    expect(body.children[1]).toBe(a);
    expect((body.children[1] as HTMLElement).dataset.hydrated).toBe("plot");
    expect(body.children[0]).not.toBe(b);
  });

  it("puts the reader's block back at the same offset after content above grows", () => {
    const layer = document.createElement("section");
    const body = blockEls(["a", "b", "c", "d", "e"]);
    layer.appendChild(body);
    layout(layer, body);
    layer.scrollTop = 90; // "c" is the first block reaching below the viewport top
    const anchor = captureAnchor(layer, body)!;
    expect(anchor.id).toBe("c");
    expect(anchor.offsets.get("c")).toBe(-10);

    // Two new blocks above: "c" moves down by 80px; scroll follows it.
    reconcileBlocks(body, blockEls(["n1", "n2", "a", "b", "c", "d", "e"]), () => true);
    layout(layer, body);
    restoreAnchor(layer, body, anchor);
    expect(layer.scrollTop).toBe(170);

    // The anchor block disappears: the nearest preceding survivor ("b") holds its place.
    const anchor2 = captureAnchor(layer, body)!;
    expect(anchor2.id).toBe("c");
    reconcileBlocks(body, blockEls(["n1", "n2", "a", "b", "x", "d", "e"]), (id) => id !== "x");
    layout(layer, body);
    restoreAnchor(layer, body, anchor2);
    expect(layer.scrollTop).toBe(170);
  });
});
