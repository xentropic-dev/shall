# The language at a glance

A spec is a list of terms, requirements, definitions, properties and
examples, in any order, spread over the `spec` blocks of a file. These
are all the forms there are. The words in capitals stand for what you
write.

```shall
term NAME: number | integer | natural | real | text | bool
term NAME: i8 | i16 | i32 | i64 | u8 | u16 | u32 | u64 | f32 | f64
term NAME: NUMBER TYPE, LO..HI
term NAME: real, within AMOUNT
term NAME: real, LO..HI, within PERCENT%
term NAME: text, LO..HI chars
term NAME: text, LO..HI chars of "ALLOWED CHARACTERS"
term NAME: list of TYPE, LO..HI items
term NAME: CASE(TYPE, ...) | CASE | ...
term NAME: CASE(FIELD: TYPE, ...) | ...

requirement NAME(PARAM: TYPE, ...) -> TYPE = EXPRESSION
define      NAME(PARAM: TYPE, ...) -> TYPE = EXPRESSION
define      NAME(PARAM: TYPE, ...) -> TYPE where CONDITION = EXPRESSION

property for all NAME: TYPE, ...: EXPRESSION

example NAME(ARG, ...) = EXPRESSION
example NAME(ARG, ...) is rejected
```

`--` starts a comment, which runs to the end of the line.

| To read about | See |
|---|---|
| `term`, the types, ranges, lists and cases | [Terms and types](terms.md) |
| `requirement`, `define`, `property` and `example` | [Requirements, definitions, properties and examples](requirements.md) |
| What may be written after the `=` | [Expressions](expressions.md) |
| `match`, and a `let` that takes a case apart | [Patterns](patterns.md) |
| A case that names its values, the dot and `with` | [Named fields](fields.md) |
| `where` | [Conditions](conditions.md) |
| The fourteen types for a number, arithmetic and `within` | [Numbers](numbers/index.md) |
| What every operation gives, to the last detail | [Exact meanings](exact-meanings.md) |
| Which inputs are tried | [Generated inputs](generated-inputs.md) |

## Words that are taken

`where`, `with`, `within`, `div`, `mod`, `quot` and `rem` are reserved
words, like `if` and `match`, and cannot be names. Nor can the names of
the fourteen types for a number. The name of a built-in function cannot
be given to a requirement or a definition.

A number may not run straight into a name: `10px` is an error, not ten
followed by a name.
