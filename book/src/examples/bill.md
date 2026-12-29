# Splitting a bill

A table of diners splits a restaurant bill evenly. The bill is counted in
pence, so it is exact. There are between one and twenty diners, which is
all a table seats.

```spec
term Pence:  natural, 0..100000
term Diners: u8, 1..20
```

`Pence` is a plain type with a range: the requirement cares how much
money there is, not how a machine holds it. `Diners` is a sized type,
because the till keeps the number of diners in one byte, and says so.

## What each diner pays

Each diner pays the same, in pence, and the bill is rounded down to make
it so.

```spec
requirement each_pays(bill: Pence, diners: Diners) -> Pence
  = bill div diners
```

`div` rounds down and stays among the Integers. A `u8` and a Natural
meet as Naturals, so the answer is a Natural, and here a `Pence`.

## What is left over

The pence that do not divide are left for the restaurant to write off.

```spec
requirement left_over(bill: Pence, diners: Diners) -> natural
  = bill mod diners
```

Nothing is lost between the two, and what is left over is always less
than a penny each:

```spec
property for all bill: Pence, diners: Diners:
  each_pays(bill, diners) * diners + left_over(bill, diners) == bill

property for all bill: Pence, diners: Diners:
  left_over(bill, diners) < diners
```

Both sides of each `==` are Integers, so the comparison is exact.

## The fair share

The receipt also prints the fair share in pounds, which is the bill
divided by the diners with nothing rounded away.

```spec
term Pounds: real, 0..1000, within 0.005

requirement fair_share(bill: Pence, diners: Diners) -> Pounds
  = bill / diners / 100
```

`/` gives the true quotient. When the bill divides exactly, `bill / diners`
is an Integer, and when it does not, it is a Real. Either may be used as
a `Pounds`.

`Pounds` is a plain Real, so its precision is not stated and an
implementation may work in whatever precision it likes. The term says
how close its answer must be: within half a penny.

The fair share times the diners comes back to the bill. Two Reals are
not compared with `==`, so the property says how close:

```spec
property for all bill: Pence, diners: Diners:
  fair_share(bill, diners) * diners within 0.01 of bill / 100
```

What each diner pays is the true quotient rounded down, so it is never
more than the quotient and never a whole penny less. `<=` and `<` are
exact, even between an Integer and a Real:

```spec
property for all bill: Pence, diners: Diners:
  each_pays(bill, diners) <= bill / diners
    and bill / diners < each_pays(bill, diners) + 1
```

## Examples: each_pays

| bill | diners | result   |
|-----:|-------:|:---------|
| 1000 | 4      | 250      |
| 1000 | 3      | 333      |
| 5    | 20     | 0        |
| 1000 | 0      | rejected |
| 1000 | 21     | rejected |

## Examples: left_over

| bill | diners | result |
|-----:|-------:|:-------|
| 1000 | 4      | 0      |
| 1000 | 3      | 1      |
| 5    | 20     | 5      |

## Examples: fair_share

An example for a Real passes when the answer is within the tolerance of
its term, so 3.33 will do for a third of ten pounds.

| bill | diners | result |
|-----:|-------:|:-------|
| 1000 | 4      | 2.5    |
| 1000 | 3      | 3.33   |
| 1    | 20     | 0.0005 |
