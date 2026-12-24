---
id: shell-code
title: The shell in code
summary: reduce and MotionEngine.
---

Navigation is a pure function, tested without a browser:

```{anchor} web/src/core/nav-reducer.ts#reduce
:caption: State + event → next state and the effect to play
:collapse: signature
```

The motion engine plays the effect with the Web Animations API. If frames are slow
on two zooms in a row, the session switches to a short crossfade:

```{anchor} web/src/motion/engine.ts#MotionEngine
:caption: Interruptible transitions on two layers
:collapse: signature
```
