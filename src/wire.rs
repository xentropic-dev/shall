//! How values travel to and from an implementation: one JSON object per line.
//!
//! An Integer is a JSON number when it is within 2^53 either side of zero,
//! where every JSON reader keeps it exact, and otherwise its digits in a
//! text. A plain Real is a JSON number, written with the fewest digits that
//! read back as it. An f32 or an f64 is sent as its raw bits, so that no
//! number parser can change it.

use crate::ast::{Base, Cases, Value};
use crate::num::{Int, Num};
use serde_json::{json, Value as Json};
use std::rc::Rc;

/// The last Integer every JSON reader is sure to keep exact, either side of zero.
const SAFE: i64 = 1 << 53;

pub fn to_json(v: &Value) -> Json {
    match v {
        Value::Int(Int::Small(n)) if (-SAFE..=SAFE).contains(n) => json!(n),
        Value::Int(n) => json!(n.to_string()),
        // 3.0 is written 3.0, so a reader that tells the two apart sees a Real.
        Value::Real(x) => json!(x),
        Value::F32(x) => json!({ "f32": format!("0x{:08x}", x.to_bits()) }),
        Value::F64(x) => json!({ "f64": format!("0x{:016x}", x.to_bits()) }),
        Value::Text(s) => json!(s),
        Value::Bool(b) => json!(b),
        Value::List(items) => Json::Array(items.iter().map(to_json).collect()),
        // A case is an object with one key, its name, holding its values.
        Value::Case(name, values) => json!({ &**name: values.iter().map(to_json).collect::<Vec<Json>>() }),
    }
}

/// An Integer from a JSON number without a point, or from digits in a text.
fn integer(j: &Json) -> Option<Int> {
    match j {
        Json::Number(n) => n.as_i64().map(Int::Small).or_else(|| n.as_u64().map(Int::from_u64)),
        Json::String(s) => crate::num::read_integer(s),
        _ => None,
    }
}

/// A Real from any JSON number.
fn real(j: &Json) -> Option<f64> {
    j.as_f64().filter(|x| x.is_finite())
}

/// Reads a value of a type. A number must arrive as its type says: an
/// Integer without a point, an f32 as its bits.
pub fn from_json(base: &Base, cases: &Cases, j: &Json) -> Result<Value, String> {
    read(base, cases, j, false)
}

/// Reads an answer from an implementation. For a plain type the number is
/// taken as the number it is, however it arrived, since many languages
/// cannot send 3 without it looking like 3.0: so what comes back for an
/// Integer may be a Real, and it is for the comparison to say if they match.
pub fn from_reply(base: &Base, cases: &Cases, j: &Json) -> Result<Value, String> {
    read(base, cases, j, true)
}

fn read(base: &Base, cases: &Cases, j: &Json, reply: bool) -> Result<Value, String> {
    let bits = |key: &str, digits: usize| {
        let s = j
            .get(key)
            .and_then(|x| x.as_str())
            .ok_or_else(|| format!("{j}, which is not an {key} written as {{\"{key}\": \"0x...\"}}"))?;
        let hex = s.trim_start_matches("0x");
        // An infinity and not a number are no value of any type.
        match u64::from_str_radix(hex, 16) {
            Ok(n) if hex.len() <= digits => Ok(n),
            _ => Err(format!("{s}, which is not {} bits of hex", digits * 4)),
        }
    };
    match base {
        Base::Num(Num::F32) => {
            let x = f32::from_bits(bits("f32", 8)? as u32);
            if x.is_finite() { Ok(Value::F32(x)) } else { Err(format!("{j}, which is an infinity or not a number")) }
        }
        Base::Num(Num::F64) => {
            let x = f64::from_bits(bits("f64", 16)?);
            if x.is_finite() { Ok(Value::F64(x)) } else { Err(format!("{j}, which is an infinity or not a number")) }
        }
        Base::Num(k) => {
            let whole = integer(j);
            match (k, whole) {
                // A Real is any JSON number. An Integer is the Real equal to
                // it, or in an answer the Integer it is.
                (Num::Real, Some(n)) if reply => Ok(Value::Int(n)),
                (Num::Real, _) => real(j).map(Value::Real).ok_or_else(|| format!("{j}, which is not a number")),
                (_, Some(n)) => Ok(Value::Int(n)),
                (Num::Number, None) => real(j).map(Value::Real).ok_or_else(|| format!("{j}, which is not a number")),
                // A plain Integer that arrives with a point is still a number.
                (Num::Integer | Num::Natural, None) if reply => {
                    real(j).map(Value::Real).ok_or_else(|| format!("{j}, which is not a number"))
                }
                _ => Err(format!("{j}, which is not an Integer: a JSON number without a point, or digits in a text")),
            }
        }
        Base::Text => j.as_str().map(|s| Value::Text(s.to_string())).ok_or_else(|| format!("{j}, which is not text")),
        Base::Bool => j.as_bool().map(Value::Bool).ok_or_else(|| format!("{j}, which is not a bool")),
        Base::List(item) => {
            let items = j.as_array().ok_or_else(|| format!("{j}, which is not a list"))?;
            let values: Result<Vec<Value>, String> = items.iter().map(|each| read(item, cases, each, reply)).collect();
            Ok(Value::List(Rc::new(values?)))
        }
        Base::Case(term) => {
            let wrong = || format!("{j}, which is not a {term} written as {{\"CaseName\": [values]}}");
            let (name, values) = j.as_object().filter(|o| o.len() == 1).and_then(|o| o.iter().next()).ok_or_else(wrong)?;
            let case = cases.find(name).filter(|c| *c.term == **term).ok_or_else(wrong)?;
            let values = values.as_array().filter(|v| v.len() == case.fields.len()).ok_or_else(wrong)?;
            let values: Result<Vec<Value>, String> =
                values.iter().zip(&case.fields).map(|(v, field)| read(&field.base, cases, v, reply)).collect();
            Ok(Value::Case(name.as_str().into(), Rc::new(values?)))
        }
        Base::Any => Err(format!("{j}, where no value is expected")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(text: &str) -> Value {
        Value::Int(Int::parse(text).expect("a number"))
    }

    const INTEGER: Base = Base::Num(Num::Integer);
    const REAL: Base = Base::Num(Num::Real);

    #[test]
    fn an_integer_crosses_as_a_number_until_a_reader_might_round_it() {
        let cases = Cases::default();
        assert_eq!(to_json(&int("7")), json!(7));
        assert_eq!(to_json(&int("-9007199254740992")), json!(-9007199254740992i64));
        assert_eq!(to_json(&int("9007199254740992")), json!(9007199254740992i64));
        assert_eq!(to_json(&int("9007199254740993")), json!("9007199254740993"));
        assert_eq!(to_json(&int("-9007199254740993")), json!("-9007199254740993"));
        assert_eq!(to_json(&int("-18446744073709551616")), json!("-18446744073709551616"));
        for text in ["0", "7", "-7", "9007199254740993", "9223372036854775808", "-18446744073709551616"] {
            for base in [INTEGER, Base::Num(Num::Number), Base::Num(Num::I64), Base::Num(Num::U8)] {
                assert!(from_json(&base, &cases, &to_json(&int(text))).is_ok_and(|v| v.same(&int(text))), "{text}");
            }
        }
        // Either way of writing it is read, whatever its size.
        assert!(from_json(&INTEGER, &cases, &json!("-007")).is_ok_and(|v| v.same(&int("-7"))));
        assert!(from_json(&INTEGER, &cases, &json!(18446744073709551615u64)).is_ok_and(|v| v.same(&int("18446744073709551615"))));
        for wrong in [json!(7.0), json!(7.5), json!(""), json!("1.5"), json!("+1"), json!({ "big": "7" }), json!(null), json!([7])] {
            assert!(from_json(&INTEGER, &cases, &wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_real_crosses_as_a_number_in_the_fewest_digits() {
        let cases = Cases::default();
        assert_eq!(to_json(&Value::Real(0.1)).to_string(), "0.1");
        assert_eq!(to_json(&Value::Real(3.0)).to_string(), "3.0");
        assert_eq!(to_json(&Value::Real(0.1 + 0.2)).to_string(), "0.30000000000000004");
        for x in [0.0, 1.5, 0.1, -1.0e300, 5e-324, f64::MAX, 1.0 / 3.0] {
            let sent: Json = serde_json::from_str(&to_json(&Value::Real(x)).to_string()).expect("JSON");
            assert!(from_json(&REAL, &cases, &sent).is_ok_and(|v| v.same(&Value::Real(x))), "{x:?}");
        }
        // Any JSON number is a Real, with a point or without.
        assert!(from_json(&REAL, &cases, &json!(5)).is_ok_and(|v| v.same(&Value::Real(5.0))));
        for wrong in [json!("5"), json!({ "f64": "0x0" }), json!(null)] {
            assert!(from_json(&REAL, &cases, &wrong).is_err(), "{wrong}");
        }
        // A Number is the Integer or the Real it arrives as.
        let number = Base::Num(Num::Number);
        assert!(from_json(&number, &cases, &json!(3)).is_ok_and(|v| v.same(&int("3"))));
        assert!(from_json(&number, &cases, &json!(3.0)).is_ok_and(|v| v.same(&Value::Real(3.0))));
        assert!(from_json(&number, &cases, &json!("99999999999999999999")).is_ok_and(|v| v.same(&int("99999999999999999999"))));
    }

    #[test]
    fn an_answer_of_a_plain_type_is_read_as_the_number_it_is() {
        let cases = Cases::default();
        assert!(from_reply(&INTEGER, &cases, &json!(3.0)).is_ok_and(|v| v.same(&Value::Real(3.0))));
        assert!(from_reply(&INTEGER, &cases, &json!("12")).is_ok_and(|v| v.same(&int("12"))));
        assert!(from_reply(&REAL, &cases, &json!(5)).is_ok_and(|v| v.same(&int("5"))));
        assert!(from_reply(&REAL, &cases, &json!(5.5)).is_ok_and(|v| v.same(&Value::Real(5.5))));
        // A sized type is not read so freely.
        assert!(from_reply(&Base::Num(Num::I64), &cases, &json!(3.0)).is_err());
        assert!(from_reply(&Base::Num(Num::F64), &cases, &json!(3.0)).is_err());
    }

    #[test]
    fn a_sized_real_crosses_as_its_bits_in_hex() {
        let cases = Cases::default();
        let f64_type = Base::Num(Num::F64);
        assert_eq!(to_json(&Value::F64(1.5)), json!({ "f64": "0x3ff8000000000000" }));
        assert_eq!(to_json(&Value::F64(-0.0)), json!({ "f64": "0x8000000000000000" }));
        assert_eq!(to_json(&Value::F64(5e-324)), json!({ "f64": "0x0000000000000001" }));
        for x in [0.0, -0.0, 1.5, 0.1, -1.0e300, 5e-324, f64::MAX] {
            let back = from_json(&f64_type, &cases, &to_json(&Value::F64(x)));
            assert!(back.is_ok_and(|v| v.same(&Value::F64(x))), "{x:?}");
        }
        for wrong in [json!(1.5), json!({ "f32": "0x3fc00000" }), json!({ "f64": "0xzz" }), json!({ "f64": 1.5 }), json!({ "f64": "0x7ff0000000000000" })] {
            assert!(from_json(&f64_type, &cases, &wrong).is_err(), "{wrong}");
        }
        // An f32 is still eight digits.
        assert_eq!(to_json(&Value::F32(1.5)), json!({ "f32": "0x3fc00000" }));
        assert!(from_json(&Base::Num(Num::F32), &cases, &json!({ "f32": "0x3fc00000" })).is_ok_and(|v| v.same(&Value::F32(1.5))));
        assert!(from_json(&Base::Num(Num::F32), &cases, &json!({ "f32": "0x7f800000" })).is_err());
    }
}
