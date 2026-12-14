export type TransitionMode =
  | { kind: "zoom"; sourceRect: DOMRect | null }
  | { kind: "teleport"; direction: 1 | -1 }
  | { kind: "none" };

function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

export function animateStageTransition(
  mode: TransitionMode,
  targetEl: HTMLElement,
): void {
  if (mode.kind === "none" || typeof targetEl.animate !== "function") {
    return;
  }

  if (prefersReducedMotion()) {
    targetEl.animate([{ opacity: 0.4 }, { opacity: 1 }], {
      duration: 120,
      easing: "linear",
    });
    return;
  }

  if (mode.kind === "teleport") {
    const offset = 32 * mode.direction;
    targetEl.animate(
      [
        { transform: `translateX(${offset}px)`, opacity: 0.25 },
        { transform: "translateX(0px)", opacity: 1 },
      ],
      {
        duration: 180,
        easing: "cubic-bezier(0.3, 0, 0, 1)",
      },
    );
    return;
  }

  const firstRect = mode.sourceRect;
  if (!firstRect) return;

  const lastRect = targetEl.getBoundingClientRect();
  if (lastRect.width === 0 || lastRect.height === 0) return;

  const dx = firstRect.left - lastRect.left;
  const dy = firstRect.top - lastRect.top;
  const sx = Math.max(0.25, firstRect.width / lastRect.width);
  const sy = Math.max(0.25, firstRect.height / lastRect.height);

  targetEl.animate(
    [
      {
        transformOrigin: "top left",
        transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})`,
        opacity: 0.72,
      },
      {
        transformOrigin: "top left",
        transform: "translate(0px, 0px) scale(1, 1)",
        opacity: 1,
      },
    ],
    {
      duration: 240,
      easing: "cubic-bezier(0.2, 0, 0, 1)",
    },
  );
}
