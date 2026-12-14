//! 1-D heat equation, explicit FTCS scheme.
//!
//! Solves `u_t = alpha * u_xx` on `[0, L]` with Dirichlet boundaries.

/// Uniform grid on `[0, length]` with `n` points.
pub struct Grid {
    pub n: usize,
    pub length: f64,
}

impl Grid {
    /// Spacing between neighbouring points.
    pub fn dx(&self) -> f64 {
        self.length / (self.n - 1) as f64
    }
}

/// Largest stable time step: `r = alpha * dt / dx^2 <= 1/2`.
pub fn stable_dt(alpha: f64, dx: f64, safety: f64) -> f64 {
    safety * 0.5 * dx * dx / alpha
}

/// One forward-time, centred-space step. Boundary values are kept fixed.
pub fn ftcs_step(u: &[f64], r: f64) -> Vec<f64> {
    let mut next = u.to_vec();
    for i in 1..u.len() - 1 {
        next[i] = u[i] + r * (u[i + 1] - 2.0 * u[i] + u[i - 1]);
    }
    next
}

/// Advance `steps` times and return the final state.
pub fn solve(mut u: Vec<f64>, r: f64, steps: usize) -> Vec<f64> {
    for _ in 0..steps {
        u = ftcs_step(&u, r);
    }
    u
}
