---
id: boundary-conditions
title: Boundary conditions
summary: Both ends are held at a fixed temperature.
parent: physics
group: Details
order: 1
---

We use **Dirichlet** conditions: the ends of the rod are held fixed,

```{math}
:label: eq-bc
u(0, t) = u(L, t) = 0 .
```

In the code this simply means the first and last grid values are never updated.
