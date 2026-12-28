from common import Rejected


def fizzbuzz(n):
    if not 1 <= n <= 100:
        raise Rejected
    return "Fizz" * (n % 3 == 0) + "Buzz" * (n % 5 == 0) or str(n)
