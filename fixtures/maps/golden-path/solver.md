---
id: solver
title: Solver
summary: Rust core with a Python driver.
---

The step {sym}`euler_step <src/solver.rs#euler_step>` implements {eq}`eq-step`.

```{anchor} src/solver.rs#euler_step
:implements: eq-step
:caption: One explicit Euler step
```

```{anchor} py/model.py#Model.rhs
:caption: Right-hand side $f(u)$
```

```{portal} notes
```

Plain fenced code stays code:

```rust
let u1 = euler_step(&u0, 0.1, &rhs);
```
