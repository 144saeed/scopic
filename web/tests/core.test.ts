import { describe, expect, it } from "vitest";
import { MapIndex, classify, inverse } from "../src/core/map-index";
import {
  HISTORY_LIMIT,
  type NavEvent,
  type NavState,
  announcement,
  initialNavState,
  reduce,
} from "../src/core/nav-reducer";
import { formatRoute, parseRoute, resolveRoute } from "../src/core/route";
import { manifestOf } from "./fixtures";

// index ─┬─ a ── a1 ── a2
//        └─ b
const m = new MapIndex(
  manifestOf(
    [
      ["index", null, "Overview"],
      ["a", "index", "Alpha"],
      ["a1", "a"],
      ["a2", "a1"],
      ["b", "index", "Beta"],
    ],
    { aliases: [{ alias: "old-a", port: "a" }] },
  ),
);

function run(events: NavEvent[], s: NavState = initialNavState()) {
  let state = s;
  let effect = reduce(state, events[0]!, m)[1];
  for (const e of events) [state, effect] = reduce(state, e, m);
  return { state, effect };
}

describe("MapIndex / classify (§12.4)", () => {
  it("answers ancestry and path queries", () => {
    expect(m.isAncestor("index", "a2")).toBe(true);
    expect(m.isAncestor("a", "b")).toBe(false);
    expect(m.isAncestor("a", "a")).toBe(false);
    expect(m.childOnPath("index", "a2")).toBe("a");
    expect(m.chain("a2").map((p) => p.id)).toEqual(["index", "a", "a1", "a2"]);
    expect(m.resolve("old-a")).toBe("a");
    expect(m.resolve("nope")).toBeNull();
  });

  it("classifies relation-driven moves", () => {
    expect(classify("index", "a2", m)).toEqual({ kind: "zoom-in", via: "a", levels: 3 });
    expect(classify("a2", "index", m)).toEqual({ kind: "zoom-out", via: "a", levels: 3 });
    expect(classify("a1", "b", m)).toEqual({ kind: "teleport", direction: 1, linkType: null });
    expect(classify("b", "a1", m)).toEqual({ kind: "teleport", direction: -1, linkType: null });
    expect(classify("b", "b", m)).toEqual({ kind: "none" });
    expect(inverse({ kind: "zoom-in", via: "a", levels: 1 })).toEqual({ kind: "zoom-out", via: "a", levels: 1 });
  });
});

describe("routes (§12.7)", () => {
  it("parses and formats the canonical form", () => {
    expect(parseRoute("#/theory?focus=eq:eq-momentum")).toEqual({
      port: "theory",
      focus: { kind: "eq", value: "eq-momentum" },
      trail: null,
    });
    expect(parseRoute("#/index?trail=group-meeting&step=2")?.trail).toEqual({ id: "group-meeting", step: 2 });
    expect(parseRoute("")).toBeNull();
    expect(parseRoute("#/a?focus=bogus:x")?.focus).toBeNull();
    expect(formatRoute("a", { kind: "block", value: "b-1" })).toBe("#/a?focus=block:b-1");
    expect(formatRoute("a")).toBe("#/a");
  });

  it("accepts the legacy form and rewrites aliases", () => {
    expect(parseRoute("#/port/a/b-9")).toEqual({ port: "a", focus: { kind: "block", value: "b-9" }, trail: null });
    expect(resolveRoute("#/port/a", m)).toEqual({ port: "a", focus: null, rewrite: true, notFound: false });
    expect(resolveRoute("#/old-a", m)).toEqual({ port: "a", focus: null, rewrite: true, notFound: false });
    expect(resolveRoute("#/a", m).rewrite).toBe(false);
    expect(resolveRoute("#/zzz", m)).toEqual({ port: "index", focus: null, rewrite: true, notFound: true });
  });
});

describe("nav reducer (§12.3)", () => {
  it("seeds history with ancestors on a deep link", () => {
    const { state, effect } = run([{ type: "DEEP_LINK", port: "a1", focus: null }]);
    expect(state.current).toBe("a1");
    expect(state.history.entries.map((h) => h.port)).toEqual(["index", "a", "a1"]);
    expect(effect.history.map((h) => h.op)).toEqual(["replace", "push", "push"]);
    expect(effect.transition).toEqual({ kind: "none" });
  });

  it("zooms in on a child card and treats a stale card as teleport", () => {
    const start = run([{ type: "DEEP_LINK", port: "index", focus: null }]).state;
    expect(reduce(start, { type: "ZOOM_IN", target: "a" }, m)[1].transition).toEqual({
      kind: "zoom-in",
      via: "a",
      levels: 1,
    });
    expect(reduce(start, { type: "ZOOM_IN", target: "a1" }, m)[1].transition.kind).toBe("teleport");
  });

  it("Up uses the tree, Back uses history", () => {
    // index → teleport to a2 → Up goes to a1, Back goes to index.
    const { state } = run([
      { type: "DEEP_LINK", port: "b", focus: null },
      { type: "TELEPORT", target: "a2", linkType: "see-also" },
    ]);
    const [, up] = reduce(state, { type: "UP" }, m);
    expect(up.transition).toEqual({ kind: "zoom-out", via: "a2", levels: 1 });
    const prev = state.history.entries[state.history.index - 1]!;
    const [back, eff] = reduce(state, { type: "POPSTATE", entryId: prev.id, port: prev.port, focus: null }, m);
    expect(back.current).toBe("b");
    expect(eff.transition).toEqual({ kind: "teleport", direction: 1, linkType: "see-also" });
    expect(eff.announce?.kind).toBe("back");
    // Forward replays the original transition.
    const next = back.history.entries[back.history.index + 1]!;
    const [, fwd] = reduce(back, { type: "POPSTATE", entryId: next.id, port: next.port, focus: null }, m);
    expect(fwd.transition).toEqual({ kind: "teleport", direction: -1, linkType: "see-also" });
  });

  it("bumps at the root and zooms out several levels to an ancestor", () => {
    const atRoot = run([{ type: "DEEP_LINK", port: "index", focus: null }]).state;
    expect(reduce(atRoot, { type: "UP" }, m)[1].bump).toBe(true);
    const deep = run([{ type: "DEEP_LINK", port: "a2", focus: null }]).state;
    expect(reduce(deep, { type: "ANCESTOR", target: "index" }, m)[1].transition).toEqual({
      kind: "zoom-out",
      via: "a",
      levels: 3,
    });
  });

  it("classifies a popstate that is not in our history and bounds the stack", () => {
    const s = run([{ type: "DEEP_LINK", port: "a", focus: null }]).state;
    const [, e] = reduce(s, { type: "POPSTATE", entryId: null, port: "a2", focus: null }, m);
    expect(e.transition).toEqual({ kind: "zoom-in", via: "a1", levels: 2 });
    expect(e.history[0]?.op).toBe("replace");

    let st = s;
    for (let i = 0; i < HISTORY_LIMIT + 20; i++) {
      [st] = reduce(st, { type: "TELEPORT", target: i % 2 ? "a" : "b", linkType: null }, m);
    }
    expect(st.history.entries.length).toBe(HISTORY_LIMIT);
    expect(st.history.index).toBe(HISTORY_LIMIT - 1);
  });

  it("writes §12.9 announcements", () => {
    expect(announcement({ kind: "zoom-in", linkType: null }, "a", m)).toBe("Entered Alpha, inside Overview. 1 section.");
    expect(announcement({ kind: "teleport", linkType: "uses" }, "b", m)).toBe(
      "Jumped to Beta — related (uses). Inside Overview.",
    );
    expect(announcement({ kind: "zoom-out", linkType: null }, "index", m)).toBe("Went up to Overview.");
  });
});
