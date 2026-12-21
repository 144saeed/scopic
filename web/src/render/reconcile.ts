/**
 * In-place live update (§12.11): keep the DOM of unchanged blocks (hydrated plots
 * and iframes are not re-created), replace the rest, and keep the reader's place.
 */
import type { BlockIR, DiagnosticIR } from "../ir/generated";

/** Everything a block's rendering depends on, as a comparable string. */
export function blockKey(block: BlockIR, diagnostics: readonly DiagnosticIR[], context: string): string {
  const own = diagnostics.filter((d) => d.block === block.id);
  return `${context}\u0000${JSON.stringify(block)}\u0000${JSON.stringify(own)}`;
}

export interface ScrollAnchor {
  /** Block ids in document order before the update. */
  order: string[];
  /** The first block whose bottom is below the viewport top. */
  id: string;
  /** Each block's top relative to the layer's top, before the update. */
  offsets: Map<string, number>;
}

function blockChildren(body: HTMLElement): HTMLElement[] {
  return Array.from(body.children).filter(
    (el): el is HTMLElement => el instanceof HTMLElement && el.dataset.blockId !== undefined,
  );
}

/** Step 1: capture `(BlockId, offset within the viewport)`. */
export function captureAnchor(layer: HTMLElement, body: HTMLElement): ScrollAnchor | null {
  const blocks = blockChildren(body);
  const top = layer.getBoundingClientRect().top;
  const first = blocks.find((el) => el.getBoundingClientRect().bottom > top);
  if (!first) return null;
  return {
    order: blocks.map((el) => el.dataset.blockId!),
    id: first.dataset.blockId!,
    offsets: new Map(blocks.map((el) => [el.dataset.blockId!, el.getBoundingClientRect().top - top])),
  };
}

/**
 * Step 2: make `body` show `fresh`'s blocks in `fresh`'s order, reusing the existing
 * element of every block `unchanged` accepts. Returns the ids that were kept.
 */
export function reconcileBlocks(
  body: HTMLElement,
  fresh: HTMLElement,
  unchanged: (id: string) => boolean,
): Set<string> {
  const existing = new Map(blockChildren(body).map((el) => [el.dataset.blockId!, el]));
  const kept = new Set<string>();
  const next: Element[] = [];
  for (const el of Array.from(fresh.children)) {
    const id = el instanceof HTMLElement ? el.dataset.blockId : undefined;
    const old = id !== undefined ? existing.get(id) : undefined;
    if (id !== undefined && old && unchanged(id)) {
      next.push(old);
      kept.add(id);
    } else {
      next.push(el);
    }
  }
  // Minimal moves: a node already in place is not touched (moving a focused node
  // would blur it).
  let cursor: ChildNode | null = body.firstChild;
  for (const el of next) {
    if (el === cursor) {
      cursor = cursor.nextSibling;
    } else {
      body.insertBefore(el, cursor);
    }
  }
  while (cursor) {
    const stale = cursor;
    cursor = cursor.nextSibling;
    stale.remove();
  }
  return kept;
}

/**
 * Step 3: put the anchor block (or the nearest preceding survivor) back at its
 * offset; otherwise keep `scrollTop`, clamped.
 */
export function restoreAnchor(layer: HTMLElement, body: HTMLElement, anchor: ScrollAnchor | null): void {
  const max = Math.max(0, layer.scrollHeight - layer.clientHeight);
  if (anchor) {
    const present = new Map(blockChildren(body).map((el) => [el.dataset.blockId!, el]));
    const start = anchor.order.indexOf(anchor.id);
    for (let i = start; i >= 0; i--) {
      const el = present.get(anchor.order[i]!);
      if (!el) continue;
      const now = el.getBoundingClientRect().top - layer.getBoundingClientRect().top;
      const before = anchor.offsets.get(anchor.order[i]!) ?? now;
      layer.scrollTop = Math.min(max, Math.max(0, layer.scrollTop + now - before));
      return;
    }
  }
  // Without layout information (scrollHeight 0) there is nothing to clamp against.
  if (layer.scrollHeight > 0) layer.scrollTop = Math.min(max, Math.max(0, layer.scrollTop));
}
