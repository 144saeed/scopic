---
id: implementation
title: The Implementation
summary: Rust does the stepping; Python sets up experiments.
---

The grid is a plain struct:

```{anchor} src/heat.rs#Grid
:caption: Uniform grid on $[0, L]$
```

The time step comes from the stability limit, scaled by a safety factor:

```{anchor} src/heat.rs#stable_dt
:implements: eq-cfl
:caption: Largest stable $\Delta t$
```

One FTCS step is a direct transcription of {eq}`eq-ftcs`; the boundary values
stay untouched, which is how {eq}`eq-bc` is enforced:

```{anchor} src/heat.rs#ftcs_step
:implements: eq-ftcs
:caption: One forward-time, centred-space step
```

The Python driver builds the initial hot spot and calls the same update rule
(see {sym}`Experiment.run <py/run.py#Experiment.run>`):

```{anchor} py/run.py#Experiment.run
:caption: Running an experiment
```

Running the same step past the limit shows why the safety factor matters. Below
$r = 1/2$ the hot spot decays; above it, round-off-sized wiggles grow by orders of
magnitude within a few hundred steps
(`results/make_results.py` regenerates the data):

```{plot} results/growth.json
:caption: Largest $|u|$ per step for $r$ below, at and above $1/2$
:height: 340px
:validates: stability
```

Typical use from Rust:

```rust
let grid = Grid { n: 101, length: 1.0 };
let dt = stable_dt(0.01, grid.dx(), 0.9);
let u = solve(initial, 0.01 * dt / grid.dx().powi(2), 500);
```

:::{diagram}
:lang: mermaid
:caption: How a run flows through the code: `solve` zooms into the loop
:portals: solve -> time-loop, stable_dt -> stability
flowchart LR
  driver["py/driver.py"] --> stable_dt["stable_dt(α, Δx, s)"]
  stable_dt --> solve["solve(u0, r, steps)"]
  solve --> result(["u after steps"])
:::

```{portal} time-loop
```

```{portal} numerics
:summary: Back to the scheme behind this code
```
