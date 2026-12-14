/**
 * Navigation state machine (§12.3, H-10): pure, DOM-free, unit-tested.
 * Containment position, history stack and pending focus are separate concerns:
 * `UP` reads only the manifest, `BACK`/`FORWARD` read only the history.
 */
import type { LinkTypeIR } from "../ir/generated";
import type { PortId } from "../ir/loader";
import {
  type MapIndex,
  type TransitionKind,
  classify,
  inverse,
  teleportDirection,
} from "./map-index";
import type { FocusRef } from "./route";

export const HISTORY_LIMIT = 200;

export interface HistoryEntry {
  id: number;
  port: PortId;
  via: TransitionKind;
  focus: FocusRef | null;
}

export interface NavState {
  current: PortId | null;
  focus: FocusRef | null;
  history: { entries: HistoryEntry[]; index: number };
  nextEntryId: number;
}

export type NavEvent =
  | { type: "DEEP_LINK"; port: PortId; focus: FocusRef | null }
  | { type: "ZOOM_IN"; target: PortId }
  | { type: "UP" }
  | { type: "ANCESTOR"; target: PortId } // breadcrumb / Home: multi-level zoom-out
  | { type: "TELEPORT"; target: PortId; linkType: LinkTypeIR | null; focus?: FocusRef | null }
  | { type: "POPSTATE"; entryId: number | null; port: PortId; focus: FocusRef | null };

export type HistoryOp = { op: "push" | "replace"; entry: HistoryEntry };

export type AnnounceKind = "zoom-in" | "zoom-out" | "teleport" | "back" | "forward";

export interface NavEffect {
  transition: TransitionKind;
  /** Browser history operations, applied in order. */
  history: HistoryOp[];
  announce: { kind: AnnounceKind; linkType: LinkTypeIR | null } | null;
  /** Up at the root: no move, a short "bump" (reduced motion: nothing). */
  bump: boolean;
}

export function initialNavState(): NavState {
  return { current: null, focus: null, history: { entries: [], index: -1 }, nextEntryId: 1 };
}

const NO_EFFECT: NavEffect = { transition: { kind: "none" }, history: [], announce: null, bump: false };

export function reduce(s: NavState, e: NavEvent, m: MapIndex): [NavState, NavEffect] {
  switch (e.type) {
    case "DEEP_LINK":
      return deepLink(s, e.port, e.focus, m);
    case "ZOOM_IN": {
      if (s.current === null || !m.has(e.target)) return [s, NO_EFFECT];
      if (m.parent(e.target) !== s.current) {
        // Stale card: treated as a teleport (§12.3).
        return go(s, e.target, null, teleport(s.current, e.target, null, m), "teleport");
      }
      return go(s, e.target, null, { kind: "zoom-in", via: e.target, levels: 1 }, "zoom-in");
    }
    case "UP": {
      if (s.current === null) return [s, NO_EFFECT];
      const par = m.parent(s.current);
      if (par === null) return [s, { ...NO_EFFECT, bump: true }];
      return go(s, par, null, { kind: "zoom-out", via: s.current, levels: 1 }, "zoom-out");
    }
    case "ANCESTOR": {
      if (s.current === null || !m.isAncestor(e.target, s.current)) {
        return s.current === e.target ? [s, { ...NO_EFFECT, bump: e.target === m.root }] : [s, NO_EFFECT];
      }
      const t: TransitionKind = {
        kind: "zoom-out",
        via: m.childOnPath(e.target, s.current),
        levels: m.depth(s.current) - m.depth(e.target),
      };
      return go(s, e.target, null, t, "zoom-out");
    }
    case "TELEPORT": {
      if (s.current === null || !m.has(e.target)) return [s, NO_EFFECT];
      const focus = e.focus ?? null;
      if (e.target === s.current) {
        // Same-Port focus: no transition, the URL records the focus.
        return go(s, e.target, focus, { kind: "none" }, null, "replace");
      }
      return go(s, e.target, focus, teleport(s.current, e.target, e.linkType, m), "teleport", "push", e.linkType);
    }
    case "POPSTATE":
      return popState(s, e, m);
  }
}

function teleport(from: PortId, to: PortId, linkType: LinkTypeIR | null, m: MapIndex): TransitionKind {
  return { kind: "teleport", direction: teleportDirection(from, to, m), linkType };
}

function go(
  s: NavState,
  port: PortId,
  focus: FocusRef | null,
  transition: TransitionKind,
  announce: AnnounceKind | null,
  op: "push" | "replace" = "push",
  linkType: LinkTypeIR | null = null,
): [NavState, NavEffect] {
  const entry: HistoryEntry = { id: s.nextEntryId, port, via: transition, focus };
  let entries: HistoryEntry[];
  let index: number;
  if (op === "replace" && s.history.index >= 0) {
    entries = s.history.entries.slice();
    entries[s.history.index] = entry;
    index = s.history.index;
  } else {
    entries = [...s.history.entries.slice(0, s.history.index + 1), entry];
    if (entries.length > HISTORY_LIMIT) entries = entries.slice(entries.length - HISTORY_LIMIT);
    index = entries.length - 1;
  }
  const next: NavState = {
    current: port,
    focus,
    history: { entries, index },
    nextEntryId: s.nextEntryId + 1,
  };
  return [
    next,
    {
      transition,
      history: [{ op, entry }],
      announce: announce ? { kind: announce, linkType } : null,
      bump: false,
    },
  ];
}

/** Initial load: history seeded with ancestor entries so the first Back goes up (§12.7). */
function deepLink(s: NavState, port: PortId, focus: FocusRef | null, m: MapIndex): [NavState, NavEffect] {
  const target = m.has(port) ? port : m.root;
  const chain = m.chain(target).map((p) => p.id);
  let id = s.nextEntryId;
  const entries: HistoryEntry[] = chain.map((p, i) => ({
    id: id++,
    port: p,
    via: i === 0 ? { kind: "none" } : { kind: "zoom-in", via: p, levels: 1 },
    focus: i === chain.length - 1 ? focus : null,
  }));
  const ops: HistoryOp[] = entries.map((entry, i) => ({ op: i === 0 ? "replace" : "push", entry }));
  return [
    { current: target, focus, history: { entries, index: entries.length - 1 }, nextEntryId: id },
    { transition: { kind: "none" }, history: ops, announce: null, bump: false },
  ];
}

function popState(
  s: NavState,
  e: Extract<NavEvent, { type: "POPSTATE" }>,
  m: MapIndex,
): [NavState, NavEffect] {
  if (s.current === null) return deepLink(s, e.port, e.focus, m);
  const idx = e.entryId === null ? -1 : s.history.entries.findIndex((h) => h.id === e.entryId);
  if (idx < 0) {
    // Not in our history (manual URL edit, reload): classify from the current Port.
    const port = m.has(e.port) ? e.port : m.root;
    const t = classify(s.current, port, m);
    return go(s, port, e.focus, t, null, "replace");
  }
  const from = s.history.index;
  const target = s.history.entries[idx]!;
  let transition: TransitionKind;
  let announce: AnnounceKind;
  if (idx < from) {
    transition = idx === from - 1 ? inverse(s.history.entries[from]!.via) : classify(s.current, target.port, m);
    announce = "back";
  } else if (idx > from) {
    transition = idx === from + 1 ? target.via : classify(s.current, target.port, m);
    announce = "forward";
  } else {
    return [s, NO_EFFECT];
  }
  if (target.port === s.current && transition.kind !== "none") transition = { kind: "none" };
  return [
    { ...s, current: target.port, focus: target.focus, history: { entries: s.history.entries, index: idx } },
    {
      transition,
      history: [],
      announce: { kind: announce, linkType: transition.kind === "teleport" ? transition.linkType : null },
      bump: false,
    },
  ];
}

/** §12.9 screen-reader text. */
export function announcement(
  a: NonNullable<NavEffect["announce"]>,
  port: PortId,
  m: MapIndex,
): string {
  const title = m.title(port);
  const par = m.parent(port);
  const inside = par ? ` Inside ${m.title(par)}.` : "";
  switch (a.kind) {
    case "zoom-in": {
      const n = m.get(port)?.children.length ?? 0;
      const sections = n > 0 ? ` ${n} ${n === 1 ? "section" : "sections"}.` : "";
      return `Entered ${title}${par ? `, inside ${m.title(par)}` : ""}.${sections}`;
    }
    case "zoom-out":
      return `Went up to ${title}.`;
    case "teleport":
      return `Jumped to ${title}${a.linkType ? ` — related (${a.linkType})` : ""}.${inside}`;
    case "back":
      return `Back to ${title}.`;
    case "forward":
      return `Forward to ${title}.`;
  }
}
