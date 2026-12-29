# Leap years

The Gregorian calendar adds a day to February in some years, so that the
calendar keeps pace with the seasons.

```spec
term Year:  integer, 1..9999
term Month: integer, 1..12
```

## Which years are leap years

A year divisible by four is a leap year, except that a century year is a
leap year only when it is divisible by 400. So 2000 was one and 1900 was
not.

```spec
requirement leap_year(year: Year) -> bool
  = year mod 4 == 0 and (year mod 100 != 0 or year mod 400 == 0)
```

## Examples: leap_year

| year  | result   |
|------:|:---------|
| 2024  | true     |
| 2023  | false    |
| 2000  | true     |
| 1900  | false    |
| 10000 | rejected |

## Days in a month

February has 29 days in a leap year and 28 otherwise. April, June,
September and November have 30. The rest have 31.

```spec
requirement days_in_month(year: Year, month: Month) -> integer
  = if month == 2 then (if leap_year(year) then 29 else 28)
    else if month == 4 or month == 6 or month == 9 or month == 11 then 30
    else 31
```

No month is shorter than 28 days or longer than 31, and only February is
ever shorter than 30:

```spec
property for all year: Year, month: Month:
  days_in_month(year, month) >= 28 and days_in_month(year, month) <= 31

property for all year: Year, month: Month:
  days_in_month(year, month) < 30 implies month == 2
```

## Examples: days_in_month

| year | month | result   |
|-----:|------:|:---------|
| 2024 | 2     | 29       |
| 2023 | 2     | 28       |
| 1900 | 2     | 28       |
| 2024 | 4     | 30       |
| 2024 | 12    | 31       |
| 2024 | 13    | rejected |
