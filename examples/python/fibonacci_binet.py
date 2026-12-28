"""Fibonacci by Binet's closed-form formula.

It looks cleverer than a loop and is right for small numbers, but it
computes in 64-bit floating point, which runs out of precision around the
70th Fibonacci number. It is here to show `shall match` catching that.

    python3 adapter.py fibonacci_binet
"""

import math

from common import Rejected


def fibonacci(n):
    if not 0 <= n <= 90:
        raise Rejected
    golden = (1 + math.sqrt(5)) / 2
    return round(golden**n / math.sqrt(5))
