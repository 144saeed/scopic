---
id: theory
title: Theory
links:
  - to: solver
    type: implements
    label: Reference implementation
---

The state $u \in \RR^n$ evolves by

(eq-ode)=
$$
\frac{du}{dt} = f(u)
$$

and one explicit step is

```{math}
:label: eq-step
u_{n+1} = u_n + \Delta t \, f(u_n)
```

:::{note}
:title: Stability
Equation {eq}`eq-step` is only conditionally stable; see {ref}`fig-flow`.
:::

```{figure} ./img/flow.svg
:name: fig-flow
:alt: Data flow from state to update

State flows through $f$ into the update.
```
