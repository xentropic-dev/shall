# Arithmetic

A fixture for terms with cases, `match`, lists of lists and the empty
list. An `Expr` is a small sum; `value` works it out.

```spec
term Small: integer, 0..9

term Expr:
  | Number(Small)
  | Add(Expr, Expr)
  | Negate(Expr)
  | Sum(list of Expr)

requirement value(e: Expr) -> integer
  = match e
      | Number(n) -> n
      | Add(a, b) -> value(a) + value(b)
      | Negate(inner) -> 0 - value(inner)
      | Sum(parts) -> total(parts, 0)

define total(parts: list of Expr, from: Small) -> integer
  = if from >= len(parts) then 0
    else value(at(parts, from)) + total(parts, from + 1)

requirement depth(e: Expr) -> integer
  = match e
      | Number(n) -> 0
      | Add(a, b) -> 1 + max(depth(a), depth(b))
      | Negate(inner) -> 1 + depth(inner)
      | else -> 1

requirement rows(n: Small) -> list of list of integer
  = if n == 0 then [] else rows(n - 1) ++ [[n, n]]

requirement letter(n: Small) -> text = char(code("a") + n)

example value(Add(Number(1), Negate(Number(3)))) = -2
example value(Sum([])) = 0
example value(Sum([Number(1), Number(2), Add(Number(3), Number(4))])) = 10
example value(Number(10)) is rejected
example rows(2) = [[1, 1], [2, 2]]
example rows(0) = []
example letter(2) = "c"
```

```spec
property for all e: Expr: value(Negate(e)) == 0 - value(e)
property for all e: Expr: Negate(e) != e
property for all e: Expr: depth(e) <= 4
```
