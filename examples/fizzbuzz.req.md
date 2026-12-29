# FizzBuzz

Count from 1 to 100. Say "Fizz" for a multiple of three, "Buzz" for a
multiple of five, "FizzBuzz" for a multiple of both, and the number
itself otherwise.

```spec
term Count: integer, 1..100

requirement fizzbuzz(n: Count) -> text
  = if n mod 15 == 0 then "FizzBuzz"
    else if n mod 3 == 0 then "Fizz"
    else if n mod 5 == 0 then "Buzz"
    else text(n)
```

There are only 100 valid inputs, so `shall match` tries every one of
them. An implementation that passes is correct, not just well tested.

Every answer that is not a number mentions Fizz or Buzz:

```spec
property for all n: Count:
  fizzbuzz(n) == text(n) or contains(fizzbuzz(n), "Fizz") or contains(fizzbuzz(n), "Buzz")
```

## Examples: fizzbuzz

| n   | result     |
|----:|:-----------|
| 1   | "1"        |
| 3   | "Fizz"     |
| 5   | "Buzz"     |
| 15  | "FizzBuzz" |
| 98  | "98"       |
| 0   | rejected   |
| 101 | rejected   |
