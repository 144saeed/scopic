import { describe, expect, it, vi } from "vitest";
import {
  JANK_FRAMES,
  MotionEngine,
  SETTLE_GRACE_MS,
  slowFrames,
  startsDegraded,
  zoomDuration,
  zoomGeometry,
} from "../src/motion/engine";

/** Apply `translate(tx,ty) scale(s)` (origin 0 0) to a point. */
const apply = (p: [number, number], tx: number, ty: number, s: number): [number, number] => [
  tx + s * p[0],
  ty + s * p[1],
];

describe("zoom FLIP math (§12.6.2)", () => {
  const W = 1200;
  const H = 800;
  const c = { x: 100, y: 500, w: 300, h: 150 };
  const g = zoomGeometry(c, W, H);
  const cx = c.x + c.w / 2;
  const cy = c.y + c.h / 2;

  it("grows the card to cover the stage", () => {
    expect(g.s).toBeCloseTo(Math.max(W / c.w, H / c.h));
    expect(g.k).toBeCloseTo(1 / g.s);
    // At t = 1 the card centre sits at the stage centre.
    const [x, y] = apply([cx, cy], g.tx, g.ty, g.s);
    expect(x).toBeCloseTo(W / 2);
    expect(y).toBeCloseTo(H / 2);
  });

  it("keeps the card and the child layer locked together at every t", () => {
    const k = g.k;
    const cTx = cx - (k * W) / 2;
    const cTy = cy - (k * H) / 2;
    for (const t of [0, 0.25, 0.5, 0.75, 1]) {
      // Parent: identity → (tx, ty, s); child: (cTx, cTy, k) → identity, linear per component.
      const ps = 1 + t * (g.s - 1);
      const parentCentre = apply([cx, cy], t * g.tx, t * g.ty, ps);
      const cs = (1 - t) * k + t;
      const childCentre = apply([W / 2, H / 2], (1 - t) * cTx, (1 - t) * cTy, cs);
      expect(childCentre[0]).toBeCloseTo(parentCentre[0], 6);
      expect(childCentre[1]).toBeCloseTo(parentCentre[1], 6);
      // Dominant axis (here height: H/h > W/w) sizes coincide.
      expect(H * cs).toBeCloseTo(c.h * ps, 6);
    }
  });

  it("clamps duration to 200–300 ms (§12.6.4)", () => {
    expect(zoomDuration(1)).toBe(200);
    expect(zoomDuration(16)).toBe(300);
    expect(zoomDuration(4)).toBe(250);
  });
});

describe("smoothness budget (MG-7)", () => {
  it("counts frames slower than 32 ms", () => {
    expect(slowFrames([0, 16, 33, 80, 96, 140])).toBe(2);
    expect(slowFrames([])).toBe(0);
  });

  it("ignores the first frame and a steady 30 Hz pace", () => {
    // A long first frame (layout of the new layer) is not jank.
    expect(slowFrames([0, 120, 136, 152, 168, 184])).toBe(0);
    // iPhone in Low Power Mode: every frame is ~33 ms.
    expect(slowFrames([0, 33, 67, 100, 133, 167, 200, 233])).toBe(0);
    // At 30 Hz a frame is slow only past twice the median.
    expect(slowFrames([0, 33, 67, 100, 200, 233, 333, 367])).toBe(2);
  });

  it("starts in crossfade only on weak devices", () => {
    expect(startsDegraded({ hardwareConcurrency: 2, deviceMemory: 2 })).toBe(true);
    expect(startsDegraded({ hardwareConcurrency: 2 })).toBe(false);
    expect(startsDegraded({ hardwareConcurrency: 8, deviceMemory: 1 })).toBe(false);
  });

  it("switches the session to crossfade after two janky zooms in a row", async () => {
    // Fake layers whose animations finish after 150 ms; every third rAF frame takes 80 ms.
    let clock = 0;
    let n = 0;
    const raf = globalThis.requestAnimationFrame;
    globalThis.requestAnimationFrame = ((cb: FrameRequestCallback) =>
      setTimeout(() => cb((clock += n++ % 3 === 2 ? 80 : 16)), 0)) as typeof requestAnimationFrame;
    const animations: Keyframe[][] = [];
    const layer = () =>
      ({
        style: {},
        getElementsByTagName: () => [],
        animate: (k: Keyframe[]) => {
          animations.push(k);
          return {
            finished: new Promise((r) => setTimeout(r, 150)),
            finish() {},
            cancel() {},
          };
        },
      }) as unknown as HTMLElement;
    try {
      const m = new MotionEngine();
      const rect = { x: 10, y: 10, w: 100, h: 50 };
      const zoom = () =>
        new Promise<void>((done) =>
          m.run({ kind: "zoom-in", via: "a", levels: 1 }, layer(), layer(), rect, { width: 800, height: 600 }, { reduced: false }, done),
        );
      await zoom();
      // One janky zoom is not enough (§12.6.9: the last 2 zooms).
      expect(m.degraded).toBe(false);
      await zoom();
      expect(m.degraded).toBe(true);
      expect(JANK_FRAMES).toBe(3);

      animations.length = 0;
      await new Promise<void>((done) =>
        m.run({ kind: "zoom-in", via: "a", levels: 1 }, layer(), layer(), rect, { width: 800, height: 600 }, { reduced: false }, done),
      );
      // Crossfade keyframes animate opacity only.
      expect(animations.every((k) => k.every((f) => f.transform === undefined))).toBe(true);
    } finally {
      globalThis.requestAnimationFrame = raf;
    }
  });
});

describe("a transition always ends (§12.6 v1.17)", () => {
  const rect = { x: 10, y: 10, w: 100, h: 50 };
  const stage = { width: 800, height: 600 };
  const zoom = { kind: "zoom-in", via: "a", levels: 1 } as const;
  const layer = (animate: () => unknown) =>
    ({ style: {}, getElementsByTagName: () => [], animate }) as unknown as HTMLElement;

  it("settles when `finished` never resolves", async () => {
    vi.useFakeTimers();
    try {
      const m = new MotionEngine();
      let finishCalls = 0;
      const stuck = () => ({
        finished: new Promise(() => undefined),
        finish() {
          finishCalls++;
        },
        cancel() {},
      });
      let done = 0;
      m.run(zoom, layer(stuck), layer(stuck), rect, stage, { reduced: false }, () => done++);
      expect(m.busy).toBe(true);
      await vi.advanceTimersByTimeAsync(300 + SETTLE_GRACE_MS + 1);
      expect(done).toBe(1);
      expect(m.busy).toBe(false);
      expect(finishCalls).toBe(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("settles at once when the engine rejects the keyframes", () => {
    const m = new MotionEngine();
    const bad = () => {
      throw new TypeError("unsupported keyframe");
    };
    let done = 0;
    m.run(zoom, layer(bad), layer(bad), rect, stage, { reduced: false }, () => done++);
    expect(done).toBe(1);
    expect(m.busy).toBe(false);
  });
});
