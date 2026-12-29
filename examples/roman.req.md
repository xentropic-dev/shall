# Roman numerals

Write a number from 1 to 3999 in Roman numerals. The symbols are I (1),
V (5), X (10), L (50), C (100), D (500) and M (1000). A smaller symbol
before a larger one is subtracted, but only in six pairs: IV (4), IX (9),
XL (40), XC (90), CD (400) and CM (900).

```spec
term Number: integer, 1..3999
term Left:   integer, 0..3999
```

## Writing a number

Take the largest value that fits, write its symbol, and carry on with
what is left, which is a `Left`: it may come down to 0.

```spec
define numerals(n: Left) -> text
  = if n >= 1000 then "M"  ++ numerals(n - 1000)
    else if n >= 900 then "CM" ++ numerals(n - 900)
    else if n >= 500 then "D"  ++ numerals(n - 500)
    else if n >= 400 then "CD" ++ numerals(n - 400)
    else if n >= 100 then "C"  ++ numerals(n - 100)
    else if n >= 90  then "XC" ++ numerals(n - 90)
    else if n >= 50  then "L"  ++ numerals(n - 50)
    else if n >= 40  then "XL" ++ numerals(n - 40)
    else if n >= 10  then "X"  ++ numerals(n - 10)
    else if n >= 9   then "IX" ++ numerals(n - 9)
    else if n >= 5   then "V"  ++ numerals(n - 5)
    else if n >= 4   then "IV" ++ numerals(n - 4)
    else if n >= 1   then "I"  ++ numerals(n - 1)
    else ""

requirement roman(n: Number) -> text
  = numerals(n)
```

`numerals` is written with `define`, not `requirement`: it is part of how
the spec states the rule, and implementations do not have to provide it.

No numeral is longer than 15 symbols (3888 is MMMDCCCLXXXVIII), and none
repeats a symbol four times in a row:

```spec
property for all n: Number:
  len(roman(n)) >= 1 and len(roman(n)) <= 15

property for all n: Number:
  not contains(roman(n), "IIII") and not contains(roman(n), "XXXX")
    and not contains(roman(n), "CCCC") and not contains(roman(n), "MMMM")
```

## Examples: roman

| n    | result            |
|-----:|:------------------|
| 1    | "I"               |
| 4    | "IV"              |
| 9    | "IX"              |
| 14   | "XIV"             |
| 40   | "XL"              |
| 1994 | "MCMXCIV"         |
| 2024 | "MMXXIV"          |
| 3888 | "MMMDCCCLXXXVIII" |
| 3999 | "MMMCMXCIX"       |
| 0    | rejected          |
| 4000 | rejected          |
