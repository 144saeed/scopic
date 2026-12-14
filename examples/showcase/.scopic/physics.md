---
id: physics
title: The Physics
summary: Diffusion of heat along a thin rod.
links:
  - to: numerics
    type: see-also
    label: How we discretise it
---

The temperature $u(x, t)$ along a thin rod obeys the heat equation

(eq-heat)=
$$
\frac{\pd u}{\pd t} = \alpha \, \frac{\pd^2 u}{\pd x^2}, \qquad 0 < x < L
$$

where $\alpha > 0$ is the thermal diffusivity. Heat flows from hot to cold, so a
hot spot spreads out and flattens, as sketched in {ref}`fig-rod`.

```{figure} ./img/rod.svg
:name: fig-rod
:alt: A rod that is hot in the middle and cool at both ends

A hot spot in the middle of the rod diffuses towards the cold ends.
```

:::{note}
:title: Why diffusion is smoothing
Equation {eq}`eq-heat` damps every Fourier mode $e^{ikx}$ at the rate
$\alpha k^2$, so sharp features (large $k$) disappear first.
:::
