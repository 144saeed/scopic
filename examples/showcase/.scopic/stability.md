---
id: stability
title: Why r ≤ 1/2?
summary: A von Neumann analysis in four lines.
---

Insert a single Fourier mode $u_i^n = g^n e^{\mathrm{i} k i \Delta x}$ into
{eq}`eq-ftcs`. The amplification factor per step is

(eq-amp)=
$$
g = 1 - 4r \sin^2\!\left(\frac{k\,\Delta x}{2}\right).
$$

```{plot} results/amplification.json
:caption: $|g|$ over all resolvable modes: only $r = 0.55$ leaves the unit band
:height: 300px
```

The mode stays bounded when $|g| \le 1$ for every $k$. The worst case is
$\sin^2 = 1$, which gives $1 - 4r \ge -1$, that is $r \le 1/2$: exactly
the limit {eq}`eq-cfl`.

The {port}`implementation <implementation>` picks $\Delta t$ just below this limit.
