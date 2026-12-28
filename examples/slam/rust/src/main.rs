//! Adapter: reads one case per line on stdin, answers on stdout.

mod slam;

use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn f32_arg(v: &Value) -> f32 {
    let hex = v["f32"].as_str().expect("an f32 argument");
    f32::from_bits(u32::from_str_radix(hex.trim_start_matches("0x"), 16).expect("32 bits of hex"))
}

fn main() {
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let case: Value = serde_json::from_str(&line.expect("a line")).expect("a JSON case");
        let a = &case["args"];
        let int = |i: usize| a[i].as_i64().expect("an int argument");
        let result = match case["requirement"].as_str() {
            Some("slam_distance") => slam::slam_distance(f32_arg(&a[0]), f32_arg(&a[1])).map(|n| json!(n)),
            Some("tiles_travelled") => slam::tiles_travelled(f32_arg(&a[0]), f32_arg(&a[1]), int(2)).map(|n| json!(n)),
            Some("impact_damage") => slam::impact_damage(f32_arg(&a[0]), f32_arg(&a[1]), int(2)).map(|n| json!(n)),
            Some("combat_log") => slam::combat_log(a[0].as_str().expect("a text argument"), int(1)).map(|s| json!(s)),
            other => {
                writeln!(out, "{}", json!({ "id": case["id"], "error": format!("unknown requirement {other:?}") })).unwrap();
                continue;
            }
        };
        let reply = match result {
            Ok(value) => json!({ "id": case["id"], "ok": value }),
            Err(slam::Rejected) => json!({ "id": case["id"], "rejected": true }),
        };
        writeln!(out, "{reply}").unwrap();
    }
}
