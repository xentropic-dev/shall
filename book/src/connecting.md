# Connecting an implementation

`shall match` starts your command once, writes one JSON case per line to
its standard input, and reads one JSON reply per line from its standard
output.

    {"id": 0, "requirement": "days_in_month", "args": [2024, 2]}

Reply with the same `id` and one of:

    {"id": 0, "ok": 29}
    {"id": 0, "rejected": true}
    {"id": 0, "error": "why this case could not be run"}

## Values

Text and bools are plain JSON, and a list is a JSON array. A case
is an object with one key, its name, holding its values as an array:
`Add(1, 2)` is `{"Add": [1, 2]}` and a case with no values is
`{"Unclosed": []}`. Named fields change nothing here: the values still
go by position.

## Numbers

Numbers of a plain type look plain:

| Type | Sent as |
|---|---|
| An Integer of any type for one, up to 2^53 either side of zero | a JSON number, `42` |
| A larger Integer | its digits in a text, `"-18446744073709551616"` |
| A plain Real | a JSON number with the fewest digits that read back the same, `5.0` |
| `f32` | `{"f32": "0x3fc00000"}`, its raw 32 bits in hex |
| `f64` | `{"f64": "0x3ff8000000000000"}`, its raw 64 bits in hex |

Every JSON reader holds an Integer up to 2^53 exactly, and past that a
JSON number cannot be relied on. An `f32` and an `f64` go as bits in
both directions, so no number parser can alter them. A plain Real is
matched by its tolerance, so it needs no exact bits, and an adapter for
a requirement written in plain types needs no special handling.

## Numbers in a reply

In a reply, a number of a plain type may be a JSON number or digits in a
text, whichever suits the implementation, and any JSON number is read:
`3`, `3.0` and `"3"` are all the Integer three where an Integer is
expected.

## Adapters

The adapters in [`examples/rust`](https://github.com/xentropic-dev/shall/tree/main/examples/rust),
[`examples/python`](https://github.com/xentropic-dev/shall/tree/main/examples/python) and
[`examples/go`](https://github.com/xentropic-dev/shall/tree/main/examples/go) are 40 to 70 lines each and
serve all five specs. A smaller one, for a single requirement, is on
[A first spec](first-spec.md).
