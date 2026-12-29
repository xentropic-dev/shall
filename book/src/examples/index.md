# Examples

Five specs in
[`examples`](https://github.com/xentropic-dev/shall/tree/main/examples),
each implemented in Rust, Python and Go:

| Spec | What it shows |
|---|---|
| [`fizzbuzz.req.md`](fizzbuzz.md) | The smallest useful spec. All 100 valid inputs are tried, so a pass is a proof. |
| [`leap_year.req.md`](leap_year.md) | One requirement built on another, and properties proved over every year and month. |
| [`fibonacci.req.md`](fibonacci.md) | A recursive spec matched by iterative implementations. |
| [`roman.req.md`](roman.md) | A helper written with `define`, which implementations do not have to provide. |
| [`shortest_path.req.md`](shortest_path.md) | Lists and a grid. The spec tries every route; the implementations use A*. |

The pages that follow are those files, as they are in the repository.

One more spec lives only on this site and has no implementation:

| Spec | What it shows |
|---|---|
| [Splitting a bill](bill.md) | A Real quantity with a tolerance, a sized type, and `/` as the true quotient beside `div` and `mod`. |

## Running them

Run them all:

    examples/run.sh

This needs Rust, Go and Python 3. It checks each spec, then matches the
three implementations against it. Last, it runs a Fibonacci written with
Binet's closed-form formula in floating point, which looks right and
fails from the 71st number on:

    ✗ fibonacci  82 of 103 match (every valid input)
        fibonacci(n=71)
          expected  308061521170129
          got       308061521170130
