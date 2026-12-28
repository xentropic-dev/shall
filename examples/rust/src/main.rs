//! Adapter: reads one case per line on stdin, answers on stdout.
//! It serves every example, so the same binary matches any of the specs.

mod fibonacci;
mod fizzbuzz;
mod leap_year;
mod roman;
mod shortest_path;

use serde_json::{json, Value};
use std::io::{BufRead, Write};

/// An input that breaks one of the spec's terms.
pub struct Rejected;

fn main() {
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let case: Value = serde_json::from_str(&line.expect("a line")).expect("a JSON case");
        let a = &case["args"];
        let int = |i: usize| a[i].as_i64().expect("an int argument");
        let result = match case["requirement"].as_str() {
            Some("fizzbuzz") => fizzbuzz::fizzbuzz(int(0)).map(|s| json!(s)),
            Some("leap_year") => leap_year::leap_year(int(0)).map(|b| json!(b)),
            Some("days_in_month") => leap_year::days_in_month(int(0), int(1)).map(|n| json!(n)),
            Some("fibonacci") => fibonacci::fibonacci(int(0)).map(|n| json!(n)),
            Some("roman") => roman::roman(int(0)).map(|s| json!(s)),
            Some("shortest_path") => {
                let rows = a[0].as_array().expect("a list argument");
                let grid: Vec<&str> = rows.iter().map(|r| r.as_str().expect("a text item")).collect();
                shortest_path::shortest_path(&grid, int(1), int(2), int(3), int(4)).map(|n| json!(n))
            }
            other => {
                writeln!(out, "{}", json!({ "id": case["id"], "error": format!("unknown requirement {other:?}") })).unwrap();
                continue;
            }
        };
        let reply = match result {
            Ok(value) => json!({ "id": case["id"], "ok": value }),
            Err(Rejected) => json!({ "id": case["id"], "rejected": true }),
        };
        writeln!(out, "{reply}").unwrap();
    }
}
