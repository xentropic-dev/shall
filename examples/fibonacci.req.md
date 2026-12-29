# Fibonacci

The Fibonacci sequence starts 0, 1, and every later number is the sum of
the two before it: 0, 1, 1, 2, 3, 5, 8, 13, 21, ...

```spec
term Index: natural, 0..90

requirement fibonacci(n: Index) -> natural
  = if n < 2 then n
    else fibonacci(n - 1) + fibonacci(n - 2)
```

The spec is the textbook definition, written for clarity. Implementations
are free to compute it any way they like, as long as the answers agree.
The range stops at 90 because the 93rd number no longer fits in a 64-bit
integer.

Each number is at least as large as the one before, and the sequence
obeys Cassini's identity in the form that avoids negative numbers:

```spec
term Later: integer, 1..90

property for all n: Later:
  fibonacci(n) >= fibonacci(n - 1)

term Small: integer, 1..45

property for all n: Small:
  let gap = fibonacci(n - 1) * fibonacci(n + 1) - fibonacci(n) * fibonacci(n) in
  gap == 1 or gap == -1
```

## Examples: fibonacci

| n  | result              |
|---:|--------------------:|
| 0  | 0                   |
| 1  | 1                   |
| 2  | 1                   |
| 10 | 55                  |
| 50 | 12586269025         |
| 90 | 2880067194370816120 |
| 91 | rejected            |
| -1 | rejected            |
