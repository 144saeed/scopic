/**
 * §12.7 deep links: `#/<port-id>[?trail=<id>&step=<n>][&focus=<kind>:<value>]`.
 * Parsing is purely syntactic; resolution against the manifest is `resolveRoute`.
 */
import type { MapIndex } from "./map-index";

export type FocusKind = "eq" | "anchor" | "heading" | "ref" | "block";
export interface FocusRef {
  kind: FocusKind;
  value: string;
}
export interface Route {
  port: string;
  focus: FocusRef | null;
  trail: { id: string; step: number } | null;
}

const FOCUS_KINDS: readonly FocusKind[] = ["eq", "anchor", "heading", "ref", "block"];

export function parseFocus(raw: string | null): FocusRef | null {
  if (!raw) return null;
  const i = raw.indexOf(":");
  if (i <= 0) return null;
  const kind = raw.slice(0, i) as FocusKind;
  const value = raw.slice(i + 1);
  return FOCUS_KINDS.includes(kind) && value ? { kind, value } : null;
}

/** `null` for an empty hash (→ root). Accepts the pre-§12.7 `#/port/<id>/<block>` form. */
export function parseRoute(hash: string): Route | null {
  const clean = hash.replace(/^#\/?/, "");
  if (!clean) return null;
  const q = clean.indexOf("?");
  const path = q >= 0 ? clean.slice(0, q) : clean;
  const params = new URLSearchParams(q >= 0 ? clean.slice(q + 1) : "");
  const parts = path.split("/").filter(Boolean).map(safeDecode);

  if (parts[0] === "port" && parts.length >= 2) {
    const block = parts[2];
    return {
      port: parts[1]!,
      focus: block ? { kind: "block", value: block } : null,
      trail: null,
    };
  }
  if (parts.length === 0) return null;
  const trailId = params.get("trail");
  const step = Number.parseInt(params.get("step") ?? "0", 10);
  return {
    port: parts.join("/"),
    focus: parseFocus(params.get("focus")),
    trail: trailId ? { id: trailId, step: Number.isFinite(step) && step >= 0 ? step : 0 } : null,
  };
}

export function formatRoute(port: string, focus: FocusRef | null = null, trail: Route["trail"] = null): string {
  const query: string[] = [];
  if (trail) query.push(`trail=${encodeURIComponent(trail.id)}`, `step=${trail.step}`);
  if (focus) query.push(`focus=${focus.kind}:${encodeURIComponent(focus.value)}`);
  const path = port.split("/").map(encodeURIComponent).join("/");
  return `#/${path}${query.length ? `?${query.join("&")}` : ""}`;
}

export interface ResolvedRoute {
  port: string;
  focus: FocusRef | null;
  /** The URL named an alias or the legacy form; rewrite it with `replaceState`. */
  rewrite: boolean;
  /** Unknown id: fell back to root (toast "Port not found"). */
  notFound: boolean;
}

export function resolveRoute(hash: string, m: MapIndex): ResolvedRoute {
  const r = parseRoute(hash);
  if (!r) return { port: m.root, focus: null, rewrite: false, notFound: false };
  const port = m.resolve(r.port);
  if (port === null) return { port: m.root, focus: null, rewrite: true, notFound: true };
  const canonical = formatRoute(port, r.focus, r.trail);
  return { port, focus: r.focus, rewrite: canonical !== normalizeHash(hash), notFound: false };
}

function normalizeHash(hash: string): string {
  return hash.startsWith("#") ? hash : `#${hash}`;
}

function safeDecode(s: string): string {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
}
