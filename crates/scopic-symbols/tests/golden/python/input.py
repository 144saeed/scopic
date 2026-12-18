import functools


class Model:
    """A model."""

    def __init__(self, n):
        self.n = n

    @property
    def size(self):
        return self.n

    @functools.lru_cache
    def rhs(self, u):
        def inner(v):
            return -v
        return [inner(x) for x in u]

    async def fetch(self):
        return None


def _private():
    pass


def simulate(model, steps=10):
    return model
