---
id: shell
title: "Shell: the zoomable page"
summary: A TypeScript app, embedded in the binary, that renders shards and animates the zoom.
---

The shell is written in TypeScript (`web/`), built into the `scopic-shell` crate and
embedded in the `scopic` binary, so a bundle needs nothing else.

It does three things:

1. **Navigate.** A pure reducer turns events (tap a box, Up, a link, the browser's
   Back) into the next state and the transition to play. The URL hash always names
   the current Port, so every view is a link.
2. **Render.** Shards become DOM. Heavy blocks (diagrams, plots, embeds) start after
   the transition, so text is readable as soon as the zoom ends.
3. **Animate.** The zoom grows the box you tapped into the whole screen, in at most
   300 ms, animating only `transform` and `opacity`. Any input during a zoom finishes
   it at once.

```{portal} shell-code
:summary: The navigation reducer and the motion engine
```

**Back to the start:** {port}`How ScOpic works <index>`.
