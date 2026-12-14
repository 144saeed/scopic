//! A tiny explicit Euler solver.

/// One explicit Euler step: `u + dt * f(u)`.
pub fn euler_step(u: &[f64], dt: f64, rhs: &dyn Fn(&[f64]) -> Vec<f64>) -> Vec<f64> {
    let du = rhs(u);
    u.iter().zip(du).map(|(x, d)| x + dt * d).collect()
}

pub struct Solver {
    pub dt: f64,
}
