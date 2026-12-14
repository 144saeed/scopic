import { describe, expect, it } from "vitest";
import { ZoomOutGesture } from "../src/nav/gesture";

const ev = (time: number, deltaY: number, o: { ctrlKey?: boolean; atTop?: boolean; deltaMode?: number } = {}) => ({
  time,
  deltaY,
  deltaMode: o.deltaMode ?? 0,
  ctrlKey: o.ctrlKey ?? false,
  atTop: o.atTop ?? true,
});

describe("zoom-out gesture (§12.6.6)", () => {
  it("fires on a pinch-in once its deltas pass the threshold", () => {
    const g = new ZoomOutGesture();
    expect(g.feed(ev(0, 15, { ctrlKey: true }))).toBe(false);
    expect(g.feed(ev(20, 15, { ctrlKey: true }))).toBe(false);
    expect(g.feed(ev(40, 15, { ctrlKey: true }))).toBe(true);
  });

  it("never fires on a pinch-out (zoom in)", () => {
    const g = new ZoomOutGesture();
    for (let t = 0; t < 200; t += 10) expect(g.feed(ev(t, -30, { ctrlKey: true }))).toBe(false);
  });

  it("fires on overscroll up at the top, but not while scrolling up mid-page", () => {
    const mid = new ZoomOutGesture();
    for (let t = 0; t < 200; t += 10) expect(mid.feed(ev(t, -60, { atTop: false }))).toBe(false);

    const top = new ZoomOutGesture();
    expect(top.feed(ev(0, -60))).toBe(false);
    expect(top.feed(ev(30, -61))).toBe(true);
  });

  it("counts line-mode deltas and restarts after the 250 ms window", () => {
    const g = new ZoomOutGesture();
    expect(g.feed(ev(0, -5, { deltaMode: 1 }))).toBe(false); // −80 px
    expect(g.feed(ev(400, -5, { deltaMode: 1 }))).toBe(false); // window expired: −80 again
    expect(g.feed(ev(450, -3, { deltaMode: 1 }))).toBe(true); // −128
  });

  it("cools down for 300 ms after firing", () => {
    const g = new ZoomOutGesture();
    expect(g.feed(ev(0, 50, { ctrlKey: true }))).toBe(true);
    expect(g.feed(ev(100, 50, { ctrlKey: true }))).toBe(false);
    expect(g.feed(ev(299, 50, { ctrlKey: true }))).toBe(false);
    expect(g.feed(ev(301, 50, { ctrlKey: true }))).toBe(true);
  });
});
