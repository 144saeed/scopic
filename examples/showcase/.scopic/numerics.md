---
id: numerics
parent: index
title: The Numerics
summary: Forward time, centred space.
---

We sample $u$ on a uniform grid $x_i = i\,\Delta x$ and step in time with
$\Delta t$. Replacing the derivatives in {eq}`eq-heat` by finite differences gives
the explicit **FTCS** scheme:

```{math}
:label: eq-ftcs
u_i^{n+1} = u_i^n + r \left( u_{i+1}^n - 2u_i^n + u_{i-1}^n \right),
\qquad r = \frac{\alpha \, \Delta t}{\Delta x^2}
```

:::{warning}
:title: Stability limit
The scheme is only stable when

$$
r \le \tfrac{1}{2} \quad\Longleftrightarrow\quad \Delta t \le \frac{\Delta x^2}{2\alpha}.
$$ (eq-cfl)

Larger steps make the solution oscillate and blow up.
:::

| $r$ | Behaviour |
| ---: | :--- |
| 0.25 | smooth, accurate |
| 0.50 | stable, at the limit |
| 0.60 | grows without bound |

```{portal} stability
:summary: Where the limit comes from
```
