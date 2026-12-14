import type { MapIR, PortSummaryIR } from "../src/ir/generated";

/** Minimal manifest from `[id, parent, title?]` rows, in preorder. */
export function manifestOf(
  rows: Array<[string, string | null, string?]>,
  extra: Partial<MapIR> = {},
): MapIR {
  const depth = new Map<string, number>();
  const ports: PortSummaryIR[] = rows.map(([id, parent, title], i) => {
    const d = parent === null ? 0 : (depth.get(parent) ?? 0) + 1;
    depth.set(id, d);
    return {
      id,
      title: title ?? id.toUpperCase(),
      summary: null,
      parent,
      children: rows.filter((r) => r[1] === id).map((r) => r[0]),
      depth: d,
      preorder: i,
      emphasis: "normal",
      group: null,
      tags: [],
      shard_hash: "0".repeat(32),
      shard_bytes: 1,
      drift: { fresh: 0, moved: 0, changed: 0, broken: 0 },
      diagnostics: { error: 0, warning: 0, info: 0, hint: 0 },
      runtimes: [],
      source_path: `${id}.md`,
    };
  });
  return {
    ir_version: "1.0.0",
    content_hash: "0".repeat(32),
    generator: { name: "scopic", version: "0.1.0" },
    map: {
      title: "Map",
      description: null,
      namespace: null,
      root: rows[0]![0],
      format_version: 1,
      numbering: "map",
      math_macros: [],
      show_drift: true,
    },
    target: { mode: "in_repo", remote: null, revision: null, pinned_revision: null, dirty: false, license: null },
    ports,
    cross_links: [],
    trails: [],
    labels: [],
    aliases: [],
    runtimes: [],
    diagnostics: { error: 0, warning: 0, info: 0, hint: 0 },
    map_diagnostics: [],
    ...extra,
  };
}
