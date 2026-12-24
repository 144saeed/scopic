/**
 * Motion engine (§12.6): WAAPI on two layer elements, `transform`/`opacity` only.
 * Every transition is interruptible: `settle()` jumps to the end state synchronously
 * and runs the pending completion exactly once (MG-1).
 */
import { holdHydration, releaseHydration } from "../render/runtimes";
import type { TransitionKind } from "../core/map-index";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface ZoomGeometry {
  s: number;
  k: number;
  tx: number;
  ty: number;
  /** Child layer's start transform: the stage shrunk onto the card. */
  childFrom: string;
  /** Parent layer's end transform: the card grown onto the stage. */
  parentTo: string;
}

/** §12.6.2 — `c` is the card rect in stage coordinates, `W×H` the stage size. */
export function zoomGeometry(c: Rect, W: number, H: number): ZoomGeometry {
  const s = Math.max(W / c.w, H / c.h);
  const k = 1 / s;
  const cx = c.x + c.w / 2;
  const cy = c.y + c.h / 2;
  const tx = W / 2 - s * cx;
  const ty = H / 2 - s * cy;
  return {
    s,
    k,
    tx,
    ty,
    childFrom: `translate(${cx - (k * W) / 2}px, ${cy - (k * H) / 2}px) scale(${k})`,
    parentTo: `translate(${tx}px, ${ty}px) scale(${s})`,
  };
}

/** §12.6.4: `clamp(200 + 25·log2(s), 200, 300)` ms. */
export function zoomDuration(s: number): number {
  return Math.min(300, Math.max(200, 200 + 25 * Math.log2(Math.max(s, 1))));
}

export const TIMING = {
  zoomEasing: "cubic-bezier(0.2, 0, 0, 1)",
  teleport: { duration: 180, easing: "cubic-bezier(0.3, 0, 0, 1)" },
  crossfade: { duration: 120, easing: "linear" },
  bump: { duration: 120, easing: "ease-out" },
} as const;

/** Layers above this size use crossfade (MG-7). */
export const DOM_BUDGET = 4000;

export interface LayerAnimation {
  el: HTMLElement;
  keyframes: Keyframe[];
  options: KeyframeAnimationOptions;
}

/**
 * Keyframes for one transition. `out` is the layer being left, `inn` the one entered.
 * Zoom-out plays the zoom-in keyframes in reverse (§12.6.3).
 */
export function plan(
  t: TransitionKind,
  out: HTMLElement,
  inn: HTMLElement,
  rect: Rect | null,
  W: number,
  H: number,
): LayerAnimation[] {
  const fade = (): LayerAnimation[] => [
    { el: out, keyframes: [{ opacity: 1 }, { opacity: 0 }], options: { ...TIMING.crossfade } },
    { el: inn, keyframes: [{ opacity: 0 }, { opacity: 1 }], options: { ...TIMING.crossfade } },
  ];
  switch (t.kind) {
    case "zoom-in":
    case "zoom-out": {
      if (!rect || rect.w <= 0 || rect.h <= 0 || W <= 0 || H <= 0) return fade();
      const g = zoomGeometry(rect, W, H);
      const options: KeyframeAnimationOptions = {
        duration: zoomDuration(g.s),
        easing: TIMING.zoomEasing,
        direction: t.kind === "zoom-in" ? "normal" : "reverse",
      };
      const [parent, child] = t.kind === "zoom-in" ? [out, inn] : [inn, out];
      return [
        {
          el: parent,
          keyframes: [
            { transform: "none", opacity: 1, offset: 0 },
            { opacity: 1, offset: 0.35 },
            { transform: g.parentTo, opacity: 0, offset: 1 },
          ],
          options,
        },
        {
          el: child,
          keyframes: [
            { transform: g.childFrom, opacity: 0, offset: 0 },
            { opacity: 1, offset: 0.6 },
            { transform: "none", opacity: 1, offset: 1 },
          ],
          options,
        },
      ];
    }
    case "teleport": {
      const d = 32 * t.direction;
      return [
        {
          el: out,
          keyframes: [
            { transform: "translateX(0)", opacity: 1 },
            { transform: `translateX(${-d}px)`, opacity: 0 },
          ],
          options: { ...TIMING.teleport },
        },
        {
          el: inn,
          keyframes: [
            { transform: `translateX(${d}px)`, opacity: 0 },
            { transform: "translateX(0)", opacity: 1 },
          ],
          options: { ...TIMING.teleport },
        },
      ];
    }
    case "crossfade":
      return fade();
    case "none":
      return [];
  }
}

export interface MotionPrefs {
  reduced: boolean;
}

export function systemMotionPrefs(): MotionPrefs {
  const reduced =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  return { reduced };
}

/** MG-7: a single transition with more than this many slow frames is "janky". */
export const JANK_FRAMES = 3;
/** A frame slower than this (ms) counts as slow. */
export const SLOW_FRAME_MS = 32;
/** MG-7: the session degrades only after this many janky zooms in a row. */
export const JANKY_ZOOMS = 2;

/** MG-7: weak devices start in crossfade mode. */
export function startsDegraded(nav: {
  hardwareConcurrency?: number;
  deviceMemory?: number;
}): boolean {
  return (
    nav.hardwareConcurrency !== undefined &&
    nav.hardwareConcurrency <= 2 &&
    nav.deviceMemory !== undefined &&
    nav.deviceMemory <= 2
  );
}

/**
 * Count slow frames in a list of rAF timestamps (MG-7, §12.6.9 v1.18).
 * The first delta is skipped: it carries the layout of the new layer, not the
 * animation. A frame is slow when it is over {@link SLOW_FRAME_MS} and over twice
 * the transition's median frame, so a display or power mode that paces rAF at
 * 30 Hz (33 ms frames, seen on iPhone) is not mistaken for jank.
 */
export function slowFrames(timestamps: readonly number[]): number {
  const deltas: number[] = [];
  for (let i = 2; i < timestamps.length; i++) deltas.push(timestamps[i]! - timestamps[i - 1]!);
  if (deltas.length === 0) return 0;
  const sorted = [...deltas].sort((a, b) => a - b);
  const median = sorted[Math.floor((sorted.length - 1) / 2)]!;
  const limit = Math.max(SLOW_FRAME_MS, 2 * median);
  return deltas.filter((d) => d > limit).length;
}

export class MotionEngine {
  private running: Animation[] = [];
  private pending: (() => void) | null = null;
  /** Janky zooms in a row (MG-7). */
  private jankyZooms = 0;
  /** Session switched to crossfade after janky zooms (MG-7). */
  degraded: boolean;

  constructor(degraded = false) {
    this.degraded = degraded;
  }

  get busy(): boolean {
    return this.pending !== null;
  }

  /**
   * Animate `out` → `inn` and call `done` once (at the end, or on `settle()`).
   * With no `out`, no WAAPI, or transition `none`, `done` runs synchronously.
   */
  run(
    t: TransitionKind,
    out: HTMLElement | null,
    inn: HTMLElement,
    rect: Rect | null,
    stage: { width: number; height: number },
    prefs: MotionPrefs,
    done: () => void,
  ): void {
    this.settle();
    if (!out || t.kind === "none" || typeof inn.animate !== "function") {
      done();
      return;
    }
    let kind = t;
    if (
      prefs.reduced ||
      this.degraded ||
      countElements(out) > DOM_BUDGET ||
      countElements(inn) > DOM_BUDGET
    ) {
      kind = { kind: "crossfade" };
    }
    const frames: number[] = [];
    const watch = kind.kind === "zoom-in" || kind.kind === "zoom-out";
    const steps = plan(kind, out, inn, rect, stage.width, stage.height);
    for (const el of [out, inn]) {
      el.style.willChange = "transform, opacity";
      el.style.transformOrigin = "0 0";
    }
    out.style.pointerEvents = "none";
    // MG-6: plots, diagrams and embeds in the new layer start after the transition.
    holdHydration();
    let finished = false;
    let guard: ReturnType<typeof setTimeout> | undefined;
    // MG-7: sample frame pacing while a zoom runs.
    const tick = (ts: number): void => {
      frames.push(ts);
      if (!finished) requestAnimationFrame(tick);
    };
    if (watch && typeof requestAnimationFrame === "function") requestAnimationFrame(tick);
    const finish = (): void => {
      if (finished) return;
      finished = true;
      if (guard !== undefined) clearTimeout(guard);
      for (const el of [out, inn]) {
        el.style.willChange = "";
        el.style.transformOrigin = "";
      }
      this.running = [];
      this.pending = null;
      if (watch && !this.degraded) {
        this.jankyZooms = slowFrames(frames) > JANK_FRAMES ? this.jankyZooms + 1 : 0;
      }
      if (watch && !this.degraded && this.jankyZooms >= JANKY_ZOOMS) {
        this.degraded = true;
        console.info("ScOpic: slow frames during zoom; using crossfade transitions for this session (MG-7).");
      }
      done();
      releaseHydration();
    };
    this.pending = finish;
    try {
      this.running = steps.map((a) => a.el.animate(a.keyframes, a.options));
    } catch (e) {
      // An engine that rejects the keyframes must not leave two layers on screen.
      console.info("ScOpic: transition not animated; settled it (§12.6).", e);
      this.running = [];
      finish();
      return;
    }
    void Promise.all(this.running.map((a) => a.finished.catch(() => undefined))).then(() => {
      if (this.pending === finish) finish();
    });
    // §12.6 v1.17: if an engine never resolves `finished` (seen on iOS), settle after
    // the planned time so the shell keeps answering input.
    guard = setTimeout(() => {
      if (this.pending !== finish) return;
      console.info("ScOpic: transition did not report its end; settled it (§12.6).");
      this.settle();
    }, plannedMs(steps) + SETTLE_GRACE_MS);
  }

  /** Instantly finish running animations and settle the DOM (MG-1). */
  settle(): void {
    for (const a of this.running) {
      try {
        a.finish();
      } catch {
        a.cancel();
      }
    }
    this.pending?.();
  }

  /** Up at the root: a short nudge (nothing with reduced motion). */
  bump(el: HTMLElement, prefs: MotionPrefs): void {
    if (prefs.reduced || typeof el.animate !== "function") return;
    el.animate(
      [{ transform: "translateY(0)" }, { transform: "translateY(-6px)" }, { transform: "translateY(0)" }],
      { ...TIMING.bump },
    );
  }
}

/** Slack after the longest planned animation before a transition is settled anyway. */
export const SETTLE_GRACE_MS = 250;

/** Longest delay + duration of a plan, ms. */
export function plannedMs(steps: readonly LayerAnimation[]): number {
  return Math.max(
    0,
    ...steps.map((a) => Number(a.options.delay ?? 0) + Number(a.options.duration ?? 0)),
  );
}

function countElements(el: HTMLElement): number {
  return el.getElementsByTagName("*").length;
}
