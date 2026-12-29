# Shall

The language requirements are written in, and the words used to talk about it.

## Language

### Numbers

**Plain type**:
A numeric type named by a word from mathematics that says what kind of number a value is and nothing about how a machine holds it: **Number**, **Integer**, **Natural** and **Real**.
_Avoid_: teacher's vocabulary, abstract type, default type

**Sized type**:
A numeric type that states the size or precision a machine holds a value in, such as `i64`, `u8`, `f32` or `f64`. Each sized type is a narrower kind of one **Plain type**.
_Avoid_: engineering term, granular type, precise type, machine type

**Number**:
Any numeric value. The broadest numeric type: every **Integer** and every **Real** is a number.
_Avoid_: numeric, value

**Integer**:
A **Number** with no fractional part, of any size, negative or not, always held exactly. Dividing one Integer by another gives an Integer when it divides exactly and a **Real** when it does not.
_Avoid_: int, whole number, bigint, big

**Natural**:
An **Integer** that is zero or more, of any size.
_Avoid_: unsigned, whole number, non-negative integer

**Real**:
A **Number** that may have a fractional part, held approximately, with its precision left unstated. A Real is never an **Integer**, however whole its value.
_Avoid_: float, decimal, double

**Tolerance**:
How far a **Real** answer may be from the right one and still count as right, stated either as an amount or as a share of the right answer. A spec must state one before a Real answer can be matched; a **Sized type** has none and is matched exactly.
_Avoid_: epsilon, delta, margin, precision, error bound
