//! `shall self`: answers the requirements in docs/reqs from the tool's own
//! code, over the same protocol any implementation uses, so that
//! `shall match docs/reqs/tokenizer.req.md -- shall self` checks the tool.

use crate::ast::{Base, Cases, Expr, Kind, Op, Value};
use crate::check::{type_of, Model};
use crate::eval::Interp;
use crate::lex::{scan, Problem, Tok, Token};
use crate::parse::parse_cell;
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

// ---- docs/reqs/expressions.req.md
//
// An expression arrives as the tree that file's `Expr` term describes, and
// is turned into the tool's own syntax tree to be written out, read back,
// typed and run by the real code.

// (case in the spec, operator, precedence)
const OPERATORS: [(&str, Op, u8); 15] = [
    ("Implies", Op::Implies, 1),
    ("Or", Op::Or, 2),
    ("And", Op::And, 3),
    ("Eq", Op::Eq, 5),
    ("Ne", Op::Ne, 5),
    ("Lt", Op::Lt, 5),
    ("Le", Op::Le, 5),
    ("Gt", Op::Gt, 5),
    ("Ge", Op::Ge, 5),
    ("Join", Op::Concat, 6),
    ("Add", Op::Add, 7),
    ("Sub", Op::Sub, 7),
    ("Mul", Op::Mul, 8),
    ("Div", Op::Div, 8),
    ("Rem", Op::Rem, 8),
];

const FUNCTIONS: [(&str, &str); 11] = [
    ("Min", "min"),
    ("Max", "max"),
    ("Abs", "abs"),
    ("Len", "len"),
    ("Floor", "floor"),
    ("ToF32", "to_f32"),
    ("ToText", "to_text"),
    ("CharAt", "char_at"),
    ("At", "at"),
    ("Sqrt", "sqrt"),
    ("Contains", "contains"),
];

/// The one case of a value written as `{"Case": [values]}`.
fn case(j: &Json) -> Result<(&str, &Vec<Json>), String> {
    let wrong = || format!("{j} is not a case");
    let (name, values) = j.as_object().filter(|o| o.len() == 1).and_then(|o| o.iter().next()).ok_or_else(wrong)?;
    Ok((name.as_str(), values.as_array().ok_or_else(wrong)?))
}

fn tree(j: &Json) -> Result<Expr, String> {
    let (name, p) = case(j)?;
    let bad = || format!("{j} is not an expression");
    let sub = |i: usize| p.get(i).ok_or_else(bad).and_then(tree).map(Box::new);
    let all = |i: usize| p.get(i).and_then(|v| v.as_array()).ok_or_else(bad)?.iter().map(tree).collect::<Result<Vec<_>, _>>();
    let text = |i: usize| p.get(i).and_then(|v| v.as_str()).map(String::from).ok_or_else(bad);
    let int = |i: usize| p.get(i).and_then(|v| v.as_i64()).ok_or_else(bad);
    let kind = match name {
        "Int" => Kind::Lit(Value::Int(int(0)?)),
        // Float(n) is the number n and a half.
        "Float" => Kind::Lit(Value::F32(int(0)? as f32 + 0.5)),
        "Bool" => Kind::Lit(Value::Bool(p.first().and_then(|v| v.as_bool()).ok_or_else(bad)?)),
        "Text" => Kind::Lit(Value::Text(text(0)?)),
        "Var" => Kind::Var(text(0)?),
        "Neg" => Kind::Neg(sub(0)?),
        "Not" => Kind::Not(sub(0)?),
        "Bin" => {
            let operator = case(p.first().ok_or_else(bad)?)?.0;
            let (_, op, _) = OPERATORS.iter().find(|(n, _, _)| *n == operator).ok_or_else(bad)?;
            Kind::Bin(*op, sub(1)?, sub(2)?)
        }
        "If" => Kind::If(sub(0)?, sub(1)?, sub(2)?),
        "Let" => Kind::Let(text(0)?, sub(1)?, sub(2)?),
        "Call" => {
            let function = case(p.first().ok_or_else(bad)?)?.0;
            let (_, written) = FUNCTIONS.iter().find(|(n, _)| *n == function).ok_or_else(bad)?;
            Kind::Call(written.to_string(), all(1)?)
        }
        "List" => Kind::List(all(0)?),
        _ => return Err(bad()),
    };
    Ok(Expr { kind, line: 1 })
}

/// The tree the spec's `Expr` term describes, from the tool's own.
fn untree(e: &Expr) -> Json {
    let each = |items: &[Expr]| items.iter().map(untree).collect::<Vec<Json>>();
    match &e.kind {
        // A literal below zero is what the parser makes of a minus sign and a number.
        Kind::Lit(Value::Int(n)) if *n < 0 => json!({ "Neg": [{ "Int": [-n] }] }),
        Kind::Lit(Value::Int(n)) => json!({ "Int": [n] }),
        Kind::Lit(Value::F32(x)) if *x < 0.0 => json!({ "Neg": [{ "Float": [(-x - 0.5) as i64] }] }),
        Kind::Lit(Value::F32(x)) => json!({ "Float": [(x - 0.5) as i64] }),
        Kind::Lit(Value::Bool(b)) => json!({ "Bool": [b] }),
        Kind::Lit(Value::Text(s)) => json!({ "Text": [s] }),
        Kind::Var(name) => json!({ "Var": [name] }),
        Kind::Neg(a) => json!({ "Neg": [untree(a)] }),
        Kind::Not(a) => json!({ "Not": [untree(a)] }),
        Kind::Bin(op, a, b) => {
            let (name, _, _) = OPERATORS.iter().find(|(_, o, _)| o == op).expect("every operator is listed");
            json!({ "Bin": [{ *name: [] }, untree(a), untree(b)] })
        }
        Kind::If(c, t, f) => json!({ "If": [untree(c), untree(t), untree(f)] }),
        Kind::Let(name, v, body) => json!({ "Let": [name, untree(v), untree(body)] }),
        Kind::Call(written, args) => {
            let name = FUNCTIONS.iter().find(|(_, w)| w == written).map_or("Unknown", |(n, _)| n);
            json!({ "Call": [{ name: [] }, each(args)] })
        }
        Kind::List(items) => json!({ "List": [each(items)] }),
        _ => json!({ "Unknown": [] }),
    }
}

fn precedence(op: Op) -> u8 {
    OPERATORS.iter().find(|(_, o, _)| *o == op).expect("every operator is listed").2
}

fn is_atom(e: &Expr) -> bool {
    matches!(e.kind, Kind::Lit(_) | Kind::Var(_) | Kind::Call(..) | Kind::List(_))
}

fn parenthesized(e: &Expr, bare: bool) -> String {
    if bare { write(e) } else { format!("({})", write(e)) }
}

/// One side of an operator. `tighter` is the side that must bind more
/// tightly than the operator itself: the right of most, the left of `implies`.
fn operand(e: &Expr, parent: u8, tighter: bool) -> String {
    let bare = match &e.kind {
        Kind::Neg(_) => true,
        Kind::Not(_) => parent <= 3,
        Kind::Bin(op, _, _) => precedence(*op) > parent || (precedence(*op) == parent && !tighter),
        _ => is_atom(e),
    };
    parenthesized(e, bare)
}

/// An expression as source text, with only the parentheses it needs.
fn write(e: &Expr) -> String {
    let list = |items: &[Expr]| items.iter().map(write).collect::<Vec<_>>().join(", ");
    match &e.kind {
        Kind::Lit(v) => v.to_string(),
        Kind::Var(name) => name.clone(),
        Kind::Neg(a) => {
            let inner = parenthesized(a, is_atom(a) || matches!(a.kind, Kind::Neg(_)));
            format!("-{}{inner}", if inner.starts_with('-') { " " } else { "" })
        }
        Kind::Not(a) => {
            let bare = match &a.kind {
                Kind::Neg(_) | Kind::Not(_) => true,
                Kind::Bin(op, _, _) => precedence(*op) >= 5,
                _ => is_atom(a),
            };
            format!("not {}", parenthesized(a, bare))
        }
        Kind::Bin(op, a, b) => {
            let (p, right) = (precedence(*op), *op == Op::Implies);
            format!("{} {} {}", operand(a, p, right), op.symbol(), operand(b, p, !right))
        }
        Kind::If(c, t, f) => format!("if {} then {} else {}", write(c), write(t), write(f)),
        Kind::Let(name, v, body) => format!("let {name} = {} in {}", write(v), write(body)),
        Kind::Call(name, args) => format!("{name}({})", list(args)),
        Kind::List(items) => format!("[{}]", list(items)),
        _ => String::new(),
    }
}

fn type_tree(base: &Base) -> Json {
    match base {
        Base::Int => json!({ "TInt": [] }),
        Base::F32 => json!({ "TF32": [] }),
        Base::Text => json!({ "TText": [] }),
        Base::Bool => json!({ "TBool": [] }),
        Base::List(item) => json!({ "TList": [type_tree(item)] }),
        Base::Any | Base::Case(_) => json!({ "TAny": [] }),
    }
}

fn value_tree(v: &Value) -> Json {
    match v {
        Value::Int(n) => json!({ "VInt": [n] }),
        Value::F32(x) => json!({ "VF32": [float(*x)] }),
        Value::Text(s) => json!({ "VText": [s] }),
        Value::Bool(b) => json!({ "VBool": [b] }),
        Value::List(items) => json!({ "VList": [items.iter().map(value_tree).collect::<Vec<Json>>()] }),
        Value::Case(..) => json!({ "Unknown": [] }),
    }
}

/// The names every expression may use: a is 3, b is "ab" and c is true.
fn given() -> (Vec<(String, Base)>, Vec<(&'static str, Value)>) {
    let values = vec![("a", Value::Int(3)), ("b", Value::Text("ab".to_string())), ("c", Value::Bool(true))];
    (values.iter().map(|(n, v)| (n.to_string(), v.base())).collect(), values)
}

fn expression(requirement: &str, arg: &Json) -> Result<Json, String> {
    let e = tree(arg)?;
    let (mut types, mut values) = given();
    Ok(match requirement {
        "written" => json!(write(&e)),
        "parsed" => untree(&parse_cell(&write(&e), 1).map_err(|d| d.msg)?),
        "type_of" => match type_of(&e, &mut types) {
            Ok(base) => json!({ "Well": [type_tree(&base)] }),
            Err(_) => json!({ "IllTyped": [] }),
        },
        _ => {
            if type_of(&e, &mut types).is_err() {
                return Ok(json!({ "Ill": [] }));
            }
            let model =
                Model { python: String::new(), terms: Vec::new(), cases: Cases::default(), reqs: Vec::new(), examples: Vec::new(), props: Vec::new() };
            let result = match Interp::new(&model).eval(&e, &mut values) {
                Ok(v) => json!({ "Gives": [value_tree(&v)] }),
                Err(_) => json!({ "Fault": [] }),
            };
            result
        }
    })
}

// ---- docs/reqs/markdown.req.md
//
// A page arrives as the lines that file's `Line` term describes. Each is
// written out as text and the real reader is run on the result.

fn line_text(j: &Json) -> Result<String, String> {
    let (name, p) = case(j)?;
    let bad = || format!("{j} is not a line");
    let word = |i: usize| p.get(i).and_then(|v| v.as_str()).ok_or_else(bad);
    let info = |i: usize| -> Result<&str, String> {
        Ok(match case(p.get(i).ok_or_else(bad)?)?.0 {
            "Spec" => "spec",
            "Python" => "python",
            "Other" => "text",
            _ => "",
        })
    };
    Ok(match name {
        "Fence" => {
            let marker = match case(p.first().ok_or_else(bad)?)?.0 {
                "LongTicks" => "````",
                "Tildes" => "~~~",
                _ => "```",
            };
            format!("{marker}{}", info(1)?)
        }
        "Heading" => {
            let level = p.first().and_then(|v| v.as_u64()).ok_or_else(bad)? as usize;
            let (kind, title) = case(p.get(1).ok_or_else(bad)?)?;
            let title = title.first().and_then(|v| v.as_str()).ok_or_else(bad)?;
            let title = match kind {
                "Examples" => format!("Examples: {title}"),
                "ExamplesTicked" => format!("Examples: `{title}`"),
                _ => title.to_string(),
            };
            format!("{} {title}", "#".repeat(level))
        }
        "Prose" => word(0)?.to_string(),
        "Mention" => format!("see `{}` here", word(0)?),
        "Open" => format!("- [ ] {}", word(0)?),
        "Done" => format!("- [x] {}", word(0)?),
        "Row" => format!("| {} | {} |", word(0)?, word(1)?),
        "Rule" => "|---|---|".to_string(),
        "Indented" => format!("  {}", word(0)?),
        "Blank" => String::new(),
        _ => return Err(bad()),
    })
}

fn reading(lines: &Json) -> Result<Json, String> {
    let lines = lines.as_array().ok_or("a page that is not a list")?;
    let text: Vec<String> = lines.iter().map(line_text).collect::<Result<_, _>>()?;
    let doc = match crate::doc::read(&text.join("\n")) {
        Ok(doc) => doc,
        Err(d) => return Ok(json!({ "NeverClosed": [d.line] })),
    };
    // One entry per line of the page, whatever the page ends with.
    let kept = |all: &str| -> Vec<String> {
        (0..text.len()).map(|i| all.lines().nth(i).unwrap_or("").to_string()).collect()
    };
    let pairs = |items: &[(usize, String)], name: &str| {
        items.iter().map(|(line, what)| json!({ name: [line, what] })).collect::<Vec<Json>>()
    };
    let blocks: Vec<Json> = doc.spec_blocks.iter().map(|(a, b)| json!({ "Block": [a, b] })).collect();
    let tables: Vec<Json> = doc
        .tables
        .iter()
        .map(|t| {
            let rows: Vec<Json> = t.rows.iter().map(|(line, cells)| json!({ "Cells": [line, cells] })).collect();
            json!({ "ExamplesFor": [t.requirement, t.line, t.header, rows] })
        })
        .collect();
    Ok(json!({ "Read": [
        kept(&doc.source), kept(&doc.python), blocks, pairs(&doc.headings, "Under"), tables,
        pairs(&doc.open, "Asked"), pairs(&doc.mentions, "Mentioned"),
    ] }))
}

/// None when an argument breaks its term.
fn answer(requirement: &str, args: &[Json]) -> Result<Option<Json>, String> {
    if let ("written" | "parsed" | "type_of" | "value_of", [arg]) = (requirement, args) {
        return expression(requirement, arg).map(Some);
    }
    match (requirement, args) {
        ("line_text", [line]) => return line_text(line).map(|text| Some(json!(text))),
        // A page has at most twelve lines; a longer one breaks its term.
        ("reading", [page]) if page.as_array().is_some_and(|lines| lines.len() > 12) => return Ok(None),
        ("reading", [page]) => return reading(page).map(Some),
        _ => {}
    }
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
