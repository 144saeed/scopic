import type { LinkTypeIR, MapIR, PortSummaryIR } from "../ir/generated";
import type { PortId } from "../ir/loader";

/**
 * O(1) topology queries over the manifest (§12.4, §12.10). Built once per manifest;
 * no shard is needed for cards, breadcrumb or Related panel.
 */
export class MapIndex {
  readonly root: PortId;
  private readonly byId = new Map<PortId, PortSummaryIR>();
  private readonly aliases = new Map<string, PortId>();
  private readonly tin = new Map<PortId, number>();
  private readonly tout = new Map<PortId, number>();

  constructor(readonly manifest: MapIR) {
    this.root = manifest.map.root;
    for (const p of manifest.ports) this.byId.set(p.id, p);
    for (const a of manifest.aliases) this.aliases.set(a.alias, a.port);
    // Euler tour over `children` for O(1) isAncestor.
    let clock = 0;
    const stack: Array<[PortId, boolean]> = [[this.root, false]];
    while (stack.length > 0) {
      const [id, done] = stack.pop()!;
      if (done) {
        this.tout.set(id, clock++);
        continue;
      }
      if (this.tin.has(id)) continue;
      this.tin.set(id, clock++);
      stack.push([id, true]);
      const kids = this.byId.get(id)?.children ?? [];
      for (let i = kids.length - 1; i >= 0; i--) stack.push([kids[i]!, false]);
    }
  }

  get(id: PortId): PortSummaryIR | undefined {
    return this.byId.get(id);
  }

  has(id: PortId): boolean {
    return this.byId.has(id);
  }

  /** Canonical id for an id or alias (§12.7); `null` when unknown. */
  resolve(idOrAlias: string): PortId | null {
    if (this.byId.has(idOrAlias)) return idOrAlias;
    return this.aliases.get(idOrAlias) ?? null;
  }

  title(id: PortId): string {
    return this.byId.get(id)?.title ?? id;
  }

  parent(id: PortId): PortId | null {
    return this.byId.get(id)?.parent ?? null;
  }

  depth(id: PortId): number {
    return this.byId.get(id)?.depth ?? 0;
  }

  preorder(id: PortId): number {
    return this.byId.get(id)?.preorder ?? 0;
  }

  /** Strict ancestor test. */
  isAncestor(anc: PortId, desc: PortId): boolean {
    if (anc === desc) return false;
    const a = this.tin.get(anc);
    const d = this.tin.get(desc);
    if (a === undefined || d === undefined) return false;
    return a < d && this.tout.get(desc)! < this.tout.get(anc)!;
  }

  /** The child of `anc` on the containment path to `desc` (`desc` itself if a child). */
  childOnPath(anc: PortId, desc: PortId): PortId {
    let curr = desc;
    const guard = new Set<PortId>();
    for (;;) {
      const par = this.parent(curr);
      if (par === null || par === anc || guard.has(curr)) return curr;
      guard.add(curr);
      curr = par;
    }
  }

  /** Containment path root → … → `id`. */
  chain(id: PortId): PortSummaryIR[] {
    const out: PortSummaryIR[] = [];
    const guard = new Set<PortId>();
    let curr = this.byId.get(id);
    while (curr && !guard.has(curr.id)) {
      guard.add(curr.id);
      out.push(curr);
      curr = curr.parent ? this.byId.get(curr.parent) : undefined;
    }
    return out.reverse();
  }

  /** Port holding a numbered label (`{eq}`, `{ref}` targets). */
  label(label: string): { port: PortId; block: string } | null {
    const hit = this.manifest.labels.find((l) => l.label === label);
    return hit ? { port: hit.port, block: hit.block } : null;
  }
}

export type TransitionKind =
  | { kind: "zoom-in"; via: PortId; levels: number }
  | { kind: "zoom-out"; via: PortId; levels: number }
  | { kind: "teleport"; direction: 1 | -1; linkType: LinkTypeIR | null }
  | { kind: "crossfade" }
  | { kind: "none" };

/** §12.4 — only for relation-driven moves (Back/Forward fallbacks, deep links). */
export function classify(
  from: PortId,
  to: PortId,
  m: MapIndex,
): TransitionKind {
  if (from === to) return { kind: "none" };
  if (m.isAncestor(from, to))
    return {
      kind: "zoom-in",
      via: m.childOnPath(from, to),
      levels: m.depth(to) - m.depth(from),
    };
  if (m.isAncestor(to, from))
    return {
      kind: "zoom-out",
      via: m.childOnPath(to, from),
      levels: m.depth(from) - m.depth(to),
    };
  return { kind: "teleport", direction: teleportDirection(from, to, m), linkType: null };
}

export function teleportDirection(from: PortId, to: PortId, m: MapIndex): 1 | -1 {
  return m.preorder(to) > m.preorder(from) ? 1 : -1;
}

/** The transition that undoes `t` (Back after `t`). */
export function inverse(t: TransitionKind): TransitionKind {
  switch (t.kind) {
    case "zoom-in":
      return { kind: "zoom-out", via: t.via, levels: t.levels };
    case "zoom-out":
      return { kind: "zoom-in", via: t.via, levels: t.levels };
    case "teleport":
      return { kind: "teleport", direction: t.direction === 1 ? -1 : 1, linkType: t.linkType };
    default:
      return t;
  }
}
