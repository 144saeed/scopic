/**
 * Wheel / pinch zoom-out gesture (§12.6.6, blueprint §9.2 "Zoom out: scroll/pinch out").
 *
 * - Pinch **in** (trackpad pinch arrives as `wheel` with `ctrlKey`, fingers together
 *   → positive `deltaY`): cumulative `deltaY > 40` within 250 ms → Up.
 * - Plain wheel **overscroll up** at the top of the Port: cumulative `deltaY < −120`
 *   within 250 ms → Up. Scrolling up inside the page never zooms out.
 * - After firing: 300 ms cool-down.
 */
export interface WheelSample {
  deltaY: number;
  /** `WheelEvent.deltaMode`: 0 pixels, 1 lines, 2 pages. */
  deltaMode: number;
  ctrlKey: boolean;
  /** ms, monotonic (`event.timeStamp`). */
  time: number;
  /** The active layer is scrolled to its top. */
  atTop: boolean;
}

export const GESTURE = {
  windowMs: 250,
  cooldownMs: 300,
  wheelThreshold: 120,
  pinchThreshold: 40,
  lineHeight: 16,
  pageHeight: 800,
} as const;

export class ZoomOutGesture {
  private sum = 0;
  private kind: "wheel" | "pinch" | null = null;
  private startedAt = 0;
  private coolUntil = -Infinity;

  /** Feed one wheel event; `true` means "dispatch Up now" (and prevent default). */
  feed(e: WheelSample): boolean {
    if (e.time < this.coolUntil) return false;
    const dy =
      e.deltaY *
      (e.deltaMode === 1 ? GESTURE.lineHeight : e.deltaMode === 2 ? GESTURE.pageHeight : 1);
    const kind = e.ctrlKey ? "pinch" : "wheel";
    const relevant = kind === "pinch" ? dy > 0 : e.atTop && dy < 0;
    if (!relevant) {
      this.reset();
      return false;
    }
    if (this.kind !== kind || e.time - this.startedAt > GESTURE.windowMs) {
      this.kind = kind;
      this.startedAt = e.time;
      this.sum = 0;
    }
    this.sum += dy;
    const fired =
      kind === "pinch" ? this.sum > GESTURE.pinchThreshold : this.sum < -GESTURE.wheelThreshold;
    if (fired) {
      this.reset();
      this.coolUntil = e.time + GESTURE.cooldownMs;
    }
    return fired;
  }

  private reset(): void {
    this.sum = 0;
    this.kind = null;
  }
}
