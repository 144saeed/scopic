class Model:
    """Linear decay model."""

    def rhs(self, u):
        return [-x for x in u]
