---
id: time-loop
parent: implementation
title: Inside the Time Loop
summary: Two nested loops — time steps outside, grid points inside.
---

The whole solver is two nested loops. The **outer loop** advances time; every
iteration replaces the state with one step of the scheme:

:::{diagram}
:lang: mermaid
:caption: The control flow of `solve`: time steps outside, grid points inside
flowchart LR
  start([u at t = 0]) --> step{n < steps?}
  step -- yes --> sweep[for i in 1..N-1: apply stencil]
  sweep --> swap[u = next]
  swap --> step
  step -- no --> done([u at t = steps * dt])
:::

In code:

```{anchor} src/heat.rs#solve
:caption: Outer loop — one iteration per time step
:emphasize-lines: 2-4
```

Each iteration calls {sym}`ftcs_step <src/heat.rs#ftcs_step>`. Its **inner loop**
sweeps the interior grid points and applies the three-point stencil of
{eq}`eq-ftcs`. Only those lines matter here, so this anchor shows a region of the
file rather than the whole function:

```{anchor} src/heat.rs:L26-L28
:name: stencil-loop
:context: 1
:emphasize-lines: 2-4
:caption: Inner loop — the stencil, one grid point per iteration
```

The two boundary points are never written: the inner loop runs over
`1..u.len() - 1`, which is how {eq}`eq-bc` holds at every step.
