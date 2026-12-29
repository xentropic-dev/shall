# Ticket prices

A cinema sells tickets by age. A child under five gets in free. Anyone
else under sixteen pays 6, anyone of 65 or more pays 8, and everyone
else pays the full price of 12.

```spec
term Age: integer, 0..120

requirement ticket_price(age: Age) -> integer
  = if age < 5 then 0
    else if age < 16 then 6
    else if age >= 65 then 8
    else 12
```

Nobody pays more than the full price, and only a child under five gets
in free:

```spec
property for all age: Age:
  ticket_price(age) <= 12

property for all age: Age:
  ticket_price(age) == 0 implies age < 5
```

## Examples: ticket_price

| age | result   |
|----:|:---------|
| 4   | 0        |
| 5   | 6        |
| 16  | 12       |
| 65  | 8        |
| 121 | rejected |
