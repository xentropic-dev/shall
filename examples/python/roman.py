from common import Rejected

NUMERALS = [
    (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"),
    (100, "C"), (90, "XC"), (50, "L"), (40, "XL"),
    (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
]


def roman(n):
    """A table and divmod, where the spec is a chain of cases."""
    if not 1 <= n <= 3999:
        raise Rejected
    out = []
    for value, numeral in NUMERALS:
        count, n = divmod(n, value)
        out.append(numeral * count)
    return "".join(out)
