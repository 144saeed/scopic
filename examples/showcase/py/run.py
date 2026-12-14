"""Driver: set up an initial hot spot and run the solver."""

import math


class Experiment:
    """A rod of length 1 with a Gaussian hot spot in the middle."""

    def __init__(self, n=101, alpha=1.0e-2):
        self.n = n
        self.alpha = alpha

    def initial_state(self):
        xs = [i / (self.n - 1) for i in range(self.n)]
        return [math.exp(-200.0 * (x - 0.5) ** 2) for x in xs]

    def run(self, steps=500):
        dx = 1.0 / (self.n - 1)
        dt = 0.9 * 0.5 * dx * dx / self.alpha
        r = self.alpha * dt / dx**2
        u = self.initial_state()
        for _ in range(steps):
            u = [u[0]] + [
                u[i] + r * (u[i + 1] - 2 * u[i] + u[i - 1]) for i in range(1, self.n - 1)
            ] + [u[-1]]
        return u
