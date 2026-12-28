//! `shall self`: answers the requirements in docs/reqs from the tool's own
//! code, over the same protocol any implementation uses, so that
//! `shall match docs/reqs/tokenizer.req.md -- shall self` checks the tool.

use crate::lex::{scan, Problem, Tok, Token};
use serde_json::{json, Value as Json};
use std::io::{BufRead, Write};

// These repeat the terms of tokenizer.req.md. An implementation has to
// refuse what the terms refuse, like any other.
const SOURCE: &str = " \nan_01.-+=<>!(),\"\\";

fn is_source(s: &str) -> bool {
    s.chars().count() <= 16 && s.chars().all(|c| SOURCE.contains(c))
}

fn is_digits(s: &str, most: usize) -> bool {
    (1..=most).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

fn float(x: f32) -> Json {
    json!({ "f32": format!("0x{:08x}", x.to_bits()) })
}

fn token(t: &Token) -> Json {
    let (start, end) = (t.start, t.end);
    match &t.tok {
        Tok::Ident(s) => json!({ "Name": [s, start, end] }),
        Tok::Int(n) => json!({ "Int": [n, start, end] }),
        Tok::Float(x) => json!({ "Float": [float(*x), start, end] }),
        Tok::Str(s) => json!({ "Text": [s, start, end] }),
        Tok::Sym(s) => json!({ "Symbol": [s, start, end] }),
        Tok::Eof => unreachable!("scan does not add an end marker"),
    }
}

fn tokens(source: &str) -> Json {
    let (found, failure) = scan(source, 1);
    let found: Vec<Json> = found.iter().map(token).collect();
    match failure {
        None => json!({ "Tokens": [found] }),
        Some(f) => {
            let problem = match f.problem {
                Problem::Unexpected => "Unexpected",
                Problem::Unclosed => "Unclosed",
                Problem::Escape => "Escape",
                Problem::IntTooLarge => "IntTooLarge",
                Problem::FloatTooLarge => "FloatTooLarge",
            };
            json!({ "Failed": [found, { problem: [] }, f.at] })
        }
    }
}

/// The value of one number, read by the tokenizer itself.
fn number(written: &str) -> Json {
    match scan(written, 1) {
        (found, None) => match found.first().map(|t| &t.tok) {
            Some(Tok::Int(n)) => json!({ "IntValue": [n] }),
            Some(Tok::Float(x)) => json!({ "FloatValue": [float(*x)] }),
            _ => unreachable!("digits are a number"),
        },
        (_, Some(f)) if f.problem == Problem::IntTooLarge => json!({ "IntOverflow": [] }),
        (_, Some(_)) => json!({ "FloatOverflow": [] }),
    }
}

/// None when an argument breaks its term.
fn answer(requirement: &str, args: &[Json]) -> Result<Option<Json>, String> {
    let texts: Option<Vec<&str>> = args.iter().map(|a| a.as_str()).collect();
    let texts = texts.ok_or("arguments that are not text")?;
    Ok(match (requirement, texts.as_slice()) {
        ("tokens", [source]) => is_source(source).then(|| tokens(source)),
        ("int_value", [digits]) => is_digits(digits, 25).then(|| number(digits)),
        ("float_value", [whole, fraction]) => {
            (is_digits(whole, 45) && is_digits(fraction, 45)).then(|| number(&format!("{whole}.{fraction}")))
        }
        _ => return Err(format!("no requirement `{requirement}` taking {} arguments", args.len())),
    })
}

pub fn serve() -> i32 {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(case) = serde_json::from_str::<Json>(&line) else { continue };
        let name = case["requirement"].as_str().unwrap_or("");
        let args = case["args"].as_array().cloned().unwrap_or_default();
        let reply = match answer(name, &args) {
            Ok(Some(value)) => json!({ "id": case["id"], "ok": value }),
            Ok(None) => json!({ "id": case["id"], "rejected": true }),
            Err(why) => json!({ "id": case["id"], "error": why }),
        };
        if writeln!(out, "{reply}").is_err() {
            break;
        }
    }
    0
}
