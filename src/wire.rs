//! How values travel to and from an implementation: one JSON object per line.
//! An f32 is sent as its raw bits so no number parser can change it.

use crate::ast::{Base, Cases, Value};
use serde_json::{json, Value as Json};
use std::rc::Rc;

pub fn to_json(v: &Value) -> Json {
    match v {
        Value::Int(n) => json!(n),
        Value::F32(x) => json!({ "f32": format!("0x{:08x}", x.to_bits()) }),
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
