pub mod physics {
    pub struct Solver<T> {
        dt: T,
    }

    impl<T: Copy> Solver<T> {
        pub fn new(dt: T) -> Self {
            Self { dt }
        }

        pub fn step(&self) -> T {
            self.dt
        }
    }

    pub trait Integrate {
        fn step(&self) -> f64;
        fn order(&self) -> u32 {
            1
        }
    }

    impl Integrate for Solver<f64> {
        fn step(&self) -> f64 {
            self.dt * 2.0
        }
    }
}

pub enum Mode {
    Explicit,
    Implicit,
}

pub type Real = f64;
const SAFETY: f64 = 0.9;

macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}

fn private_helper() {}
