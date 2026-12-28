from common import Rejected


def fibonacci(n):
    """Iterative, where the spec is recursive."""
    if not 0 <= n <= 90:
        raise Rejected
    a, b = 0, 1
    for _ in range(n):
        a, b = b, a + b
    return a
