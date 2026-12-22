---
id: index
title: Heat Equation, End to End
summary: From the PDE to the code that solves it.
---

This map explains a small solver for the one-dimensional heat equation[^why].
Each card below is a **zoomable** part of the story: open one to go *inside* it,
then come back up.

:::{tip}
:title: Getting around
Click a box in the diagram or a card, or press **Enter**, to zoom in · **U** or **Backspace** goes up ·
**Alt+←** goes back · **Home** returns here · pinch in, or scroll up past the top, to zoom out.
:::

:::{diagram}
:lang: mermaid
:caption: The story in three steps: every box zooms in
:portals: physics -> physics, numerics -> numerics, implementation -> implementation
flowchart LR
  physics["Physics<br/>the heat equation"] --> numerics["Numerics<br/>the FTCS scheme"]
  numerics --> implementation["Implementation<br/>Rust core, Python driver"]
:::

```{portal} physics
:summary: The equation and what it means
:emphasis: primary
```

```{portal} numerics
:summary: Turning it into a computable scheme
```

```{portal} implementation
:summary: Rust core and Python driver, linked to the equations
```

| Quantity | Symbol | Value in the demo |
| :--- | :---: | ---: |
| Diffusivity | $\alpha$ | 0.01 |
| Grid points | $n$ | 101 |
| Safety factor | $s$ | 0.9 |

[^why]: Small enough to read in one sitting, rich enough to show every ScOpic feature.
