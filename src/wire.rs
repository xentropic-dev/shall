//! How values travel to and from an implementation: one JSON object per line.
//! An f32 or an f64 is sent as its raw bits so no number parser can change
//! it, and a big as its digits in text, since a JSON number may not hold it.

use crate::ast::{Base, Cases, Value};
use crate::big::Big;
use serde_json::{json, Value as Json};
use std::rc::Rc;

pub fn to_json(v: &Value) -> Json {
    match v {
        Value::Int(n) => json!(n),
        Value::F32(x) => json!({ "f32": format!("0x{:08x}", x.to_bits()) }),
        Value::Big(n) => json!({ "big": n.to_string() }),
        Value::F64(x) => json!({ "f64": format!("0x{:016x}", x.to_bits()) }),
        Value::Text(s) => json!(s),
        Value::Bool(b) => json!(b),
        Value::List(items) => Json::Array(items.iter().map(to_json).collect()),
        // A case is an object with one key, its name, holding its values.
        Value::Case(name, values) => json!({ &**name: values.iter().map(to_json).collect::<Vec<Json>>() }),
    }
}

pub fn from_json(base: &Base, cases: &Cases, j: &Json) -> Result<Value, String> {
    match base {
        Base::Int => j.as_i64().map(Value::Int).ok_or_else(|| format!("{j}, which is not an int")),
        Base::F32 => {
            let s = j
                .get("f32")
                .and_then(|x| x.as_str())
                .ok_or_else(|| format!("{j}, which is not an f32 written as {{\"f32\": \"0x...\"}}"))?;
            u32::from_str_radix(s.trim_start_matches("0x"), 16)
                .map(|bits| Value::F32(f32::from_bits(bits)))
                .map_err(|_| format!("{s}, which is not 32 bits of hex"))
        }
        Base::Big => {
            let s = j
                .get("big")
                .and_then(|x| x.as_str())
                .ok_or_else(|| format!("{j}, which is not a big written as {{\"big\": \"DIGITS\"}}"))?;
            Big::from_signed(s).map(Value::Big).ok_or_else(|| format!("{s:?}, which is not a whole number written in digits"))
        }
        Base::F64 => {
            let s = j
                .get("f64")
                .and_then(|x| x.as_str())
                .ok_or_else(|| format!("{j}, which is not an f64 written as {{\"f64\": \"0x...\"}}"))?;
            u64::from_str_radix(s.trim_start_matches("0x"), 16)
                .map(|bits| Value::F64(f64::from_bits(bits)))
                .map_err(|_| format!("{s}, which is not 64 bits of hex"))
        }
        Base::Text => j.as_str().map(|s| Value::Text(s.to_string())).ok_or_else(|| format!("{j}, which is not text")),
        Base::Bool => j.as_bool().map(Value::Bool).ok_or_else(|| format!("{j}, which is not a bool")),
        Base::List(item) => {
            let items = j.as_array().ok_or_else(|| format!("{j}, which is not a list"))?;
            let values: Result<Vec<Value>, String> = items.iter().map(|each| from_json(item, cases, each)).collect();
            Ok(Value::List(Rc::new(values?)))
        }
        Base::Case(term) => {
            let wrong = || format!("{j}, which is not a {term} written as {{\"CaseName\": [values]}}");
            let (name, values) = j.as_object().filter(|o| o.len() == 1).and_then(|o| o.iter().next()).ok_or_else(wrong)?;
            let case = cases.find(name).filter(|c| *c.term == **term).ok_or_else(wrong)?;
            let values = values.as_array().filter(|v| v.len() == case.fields.len()).ok_or_else(wrong)?;
            let values: Result<Vec<Value>, String> =
                values.iter().zip(&case.fields).map(|(v, field)| from_json(&field.base, cases, v)).collect();
            Ok(Value::Case(name.as_str().into(), Rc::new(values?)))
        }
        Base::Any => Err(format!("{j}, where no value is expected")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(text: &str) -> Value {
        Value::Big(Big::from_signed(text).expect("a number"))
    }

    #[test]
    fn a_big_crosses_as_its_digits_in_text() {
        let cases = Cases::default();
        for text in ["0", "7", "-7", "9223372036854775808", "-18446744073709551616"] {
            let sent = to_json(&big(text));
            assert_eq!(sent, json!({ "big": text }));
            assert!(from_json(&Base::Big, &cases, &sent).is_ok_and(|v| v.same(&big(text))));
        }
        // Zeros in front change nothing, and there is one zero.
        assert!(from_json(&Base::Big, &cases, &json!({ "big": "-007" })).is_ok_and(|v| v.same(&big("-7"))));
        assert!(from_json(&Base::Big, &cases, &json!({ "big": "-0" })).is_ok_and(|v| v.same(&big("0"))));
        for wrong in [json!(7), json!("7"), json!({ "big": 7 }), json!({ "big": "" }), json!({ "big": "1.5" }), json!({ "f64": "0x0" })] {
            assert!(from_json(&Base::Big, &cases, &wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn an_f64_crosses_as_its_sixty_four_bits_in_hex() {
        let cases = Cases::default();
        assert_eq!(to_json(&Value::F64(1.5)), json!({ "f64": "0x3ff8000000000000" }));
        assert_eq!(to_json(&Value::F64(-0.0)), json!({ "f64": "0x8000000000000000" }));
        assert_eq!(to_json(&Value::F64(5e-324)), json!({ "f64": "0x0000000000000001" }));
        for x in [0.0, -0.0, 1.5, 0.1, -1.0e300, 5e-324, f64::MAX] {
            let back = from_json(&Base::F64, &cases, &to_json(&Value::F64(x)));
            assert!(back.is_ok_and(|v| v.same(&Value::F64(x))), "{x:?}");
        }
        for wrong in [json!(1.5), json!({ "f32": "0x3fc00000" }), json!({ "f64": "0xzz" }), json!({ "f64": 1.5 })] {
            assert!(from_json(&Base::F64, &cases, &wrong).is_err(), "{wrong}");
        }
        // An f32 is still eight digits.
        assert_eq!(to_json(&Value::F32(1.5)), json!({ "f32": "0x3fc00000" }));
    }
}
