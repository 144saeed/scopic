    export function animateFlipTransition(
      firstRect: DOMRect | null,
      targetEl: HTMLElement,
    ): void {
      if (!firstRect) return;
      if (
        typeof window !== 'undefined' &&
        typeof window.matchMedia === 'function' &&
        window.matchMedia('(prefers-reduced-motion: reduce)').matches
      ) {
        return;
      }
      if (typeof targetEl.animate !== 'function') return;

      const lastRect = targetEl.getBoundingClientRect();
      if (lastRect.width === 0 || lastRect.height === 0) return;

      const dx = firstRect.left - lastRect.left;
      const dy = firstRect.top - lastRect.top;
      const sx = Math.max(0.25, firstRect.width / lastRect.width);
      const sy = Math.max(0.25, firstRect.height / lastRect.height);

      targetEl.animate(
        [
          {
            transformOrigin: 'top left',
            transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})`,
            opacity: 0.72,
          },
          {
            transformOrigin: 'top left',
            transform: 'translate(0px, 0px) scale(1, 1)',
            opacity: 1,
          },
        ],
        {
          duration: 240,
          easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)',
        },
      );
    }
    