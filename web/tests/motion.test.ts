import { describe, expect, it } from "vitest";
import { zoomDuration, zoomGeometry } from "../src/motion/engine";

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
