//! `shall self`: answers the requirements in docs/reqs from the tool's own
//! code, over the same protocol any implementation uses, so that
//! `shall match docs/reqs/tokenizer.req.md -- shall self` checks the tool.

use crate::ast::{Base, Cases, Expr, Kind, Op, Value};
use crate::num::{Int, Num, Written};
use crate::wire::to_json;
use crate::check::{type_of, Model};
use crate::eval::{Interp, Stop};
use crate::lex::{scan, Problem, Tok, Token};
use crate::parse::{parse_cell, parse_spec};
use std::rc::Rc;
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

/// The Integer some digits are: a JSON number while 64 bits hold it, and
/// its digits in a text past that.
fn integer(digits: &str) -> Json {
    match Int::parse(digits) {
        Some(Int::Small(n)) => json!(n),
        Some(n) => json!(n.to_string()),
        None => json!(digits),
    }
}

fn float(x: f32) -> Json {
    json!({ "f32": format!("0x{:08x}", x.to_bits()) })
}

fn token(t: &Token) -> Json {
    let (start, end) = (t.start, t.end);
    match &t.tok {
        Tok::Ident(s) => json!({ "Name": [s, start, end] }),
        // The tokenizer keeps the digits of a number. Without a point they
        // are reported as the Integer they are, and with one as they stand.
        Tok::Int(n) => json!({ "Integer": [integer(n), start, end] }),
        Tok::Real(digits) => json!({ "Real": [digits, start, end] }),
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
                Problem::RealTooLarge => "RealTooLarge",
            };
            json!({ "Failed": [found, { problem: [] }, f.at] })
        }
    }
}

/// The one number some digits are to the tokenizer itself: None when it
/// refuses them.
fn number_token(written: &str) -> Option<Tok> {
    match scan(written, 1) {
        (found, None) => match found.as_slice() {
            [Token { tok: number @ (Tok::Int(_) | Tok::Real(_)), .. }] => Some(number.clone()),
            _ => unreachable!("digits are one number"),
        },
        (_, Some(_)) => None,
    }
}

/// The Integer the tokenizer makes of some digits.
fn integer_value(digits: &str) -> Json {
    match number_token(digits) {
        Some(Tok::Int(n)) => integer(&n),
        _ => unreachable!("digits without a point are an Integer"),
    }
}

/// A count times two to the power of a scale, written out in full with
/// one more digit after it, or a hair to one side of that: the digits
/// before the point and the digits after.
fn beside(count: &Json, scale: &Json, side: &Json, bits: u64, lowest: i64, highest: i64) -> Maybe<(String, String)> {
    let count = match crate::wire::from_json(&Base::INTEGER, &Cases::default(), count) {
        Ok(Value::Int(n)) => n,
        _ => return wrong(count),
    };
    if count.is_negative() || count >= Int::Small(1).shifted(bits) {
        return Err(No::Outside);
    }
    let scale = within(scale, lowest, highest)?;
    let nudge = match bare(side)? {
        "Under" => -1,
        "Exactly" => 0,
        "Over" => 1,
        _ => return wrong(side),
    };
    // Halving is five tenths, so each halving is one more place and five times the digits.
    let places = (-scale).max(0) as usize;
    let exact = if scale >= 0 { count.shifted(scale as u64) } else { (0..places).fold(count, |n, _| n.mul(&Int::Small(5))) };
    let last = exact.mul(&Int::Small(10)).add(&Int::Small(nudge));
    let digits = if last.is_negative() { "0".to_string() } else { last.to_string() };
    let digits = format!("{digits:0>width$}", width = places + 2);
    let (whole, fraction) = digits.split_at(digits.len() - (places + 1));
    Ok((whole.to_string(), fraction.to_string()))
}

/// The text a `Written` of tokenizer.req.md stands for.
fn spelling(written: &Json) -> Maybe<String> {
    const DIGITS: &str = "0123456789";
    let digits = |j: &Json| -> Maybe<String> {
        let s = letters(j, 320, DIGITS)?;
        if s.is_empty() { Err(No::Outside) } else { Ok(s.to_string()) }
    };
    let (whole, fraction) = match node(written)? {
        ("Spelled", [whole, fraction]) => (digits(whole)?, digits(fraction)?),
        ("Beside64", [count, scale, side]) => beside(count, scale, side, 54, -1075, 970)?,
        ("Beside32", [count, scale, side]) => beside(count, scale, side, 25, -150, 103)?,
        _ => return wrong(written),
    };
    Ok(format!("{whole}.{fraction}"))
}

/// What a number written with a point is once the tokenizer has taken
/// it: the Real it is on its own, or the f32 it is when it meets one.
fn written_value(requirement: &str, written: &Json) -> Maybe<Json> {
    let text = spelling(written)?;
    let read = match number_token(&text) {
        Some(Tok::Real(text)) => Some(Written { negative: false, text }),
        Some(_) => unreachable!("digits with a point are a Real"),
        None => None,
    };
    Ok(match requirement {
        "spelling" => json!(text),
        "real_value" => match read.map(|w| w.own()) {
            Some(Value::Real(d)) => json!({ "RealValue": [{ "f64": format!("0x{:016x}", d.to_bits()) }] }),
            _ => json!({ "NoReal": [] }),
        },
        _ => match read.and_then(|w| w.takes_on(Num::F32)) {
            Some(Value::F32(x)) => json!({ "F32Value": [float(x)] }),
            _ => json!({ "NoF32": [] }),
        },
    })
}

// ---- docs/reqs/expressions.req.md
//
// An expression arrives as the tree that file's `Expr` term describes. It
// is written out as source text here, on its own, and the real parser,
// checker and evaluator are run on that text. A tree that breaks one of
// the file's terms is turned away, as any implementation must.

// (case in the spec, operator, precedence)
const OPERATORS: [(&str, Op, u8); 18] = [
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
    ("Over", Op::Div, 8),
    ("Div", Op::FloorDiv, 8),
    ("Mod", Op::Mod, 8),
    ("Quot", Op::Quot, 8),
    ("Rem", Op::Rem, 8),
];

const FUNCTIONS: [(&str, &str); 12] = [
    ("Min", "min"),
    ("Max", "max"),
    ("Abs", "abs"),
    ("Len", "len"),
    ("Floor", "floor"),
    ("ToF32", "f32"),
    ("ToU8", "u8"),
    ("ToText", "text"),
    ("CharAt", "char_at"),
    ("At", "at"),
    ("Sqrt", "sqrt"),
    ("Contains", "contains"),
];

// The two written numbers the file chooses for where they fall.
const HUGE: &str = "9007199254740993";
const MIDWAY: &str = "1.0000000596046447753906251";

/// The one case of a value written as `{"Case": [values]}`.
fn case(j: &Json) -> Result<(&str, &Vec<Json>), String> {
    let wrong = || format!("{j} is not a case");
    let (name, values) = j.as_object().filter(|o| o.len() == 1).and_then(|o| o.iter().next()).ok_or_else(wrong)?;
    Ok((name.as_str(), values.as_array().ok_or_else(wrong)?))
}

/// A name: one letter from a to e.
fn expression_word(j: &Json) -> Maybe<String> {
    let word = letters(j, 1, "abcde")?;
    if word.is_empty() { Err(No::Outside) } else { Ok(word.to_string()) }
}

/// The tool's own syntax tree for a tree of the file's `Expr` term, as it
/// would be before anything is read: a minus sign is still a minus sign.
fn tree(j: &Json) -> Maybe<Expr> {
    let written = |text: String| Kind::Num(Written { negative: false, text });
    let all = |j: &Json| items(j, 3)?.iter().map(tree).collect::<Maybe<Vec<Expr>>>();
    let kind = match node(j)? {
        ("Integer", [n]) => written(within(n, 0, 20)?.to_string()),
        // Real(n) is the number n and a half.
        ("Real", [n]) => written(format!("{}.5", within(n, 0, 20)?)),
        ("Huge", []) => written(HUGE.to_string()),
        ("Midway", []) => written(MIDWAY.to_string()),
        ("Bool", [Json::Bool(b)]) => Kind::Lit(Value::Bool(*b)),
        ("Text", [w]) => Kind::Lit(Value::Text(expression_word(w)?)),
        ("Var", [w]) => Kind::Var(expression_word(w)?),
        ("Neg", [x]) => Kind::Neg(Box::new(tree(x)?)),
        ("Not", [x]) => Kind::Not(Box::new(tree(x)?)),
        ("Bin", [o, l, r]) => {
            let operator = bare(o)?;
            let Some((_, op, _)) = OPERATORS.iter().find(|(n, _, _)| *n == operator) else { return wrong(o) };
            Kind::Bin(*op, Box::new(tree(l)?), Box::new(tree(r)?))
        }
        ("If", [c, t, f]) => Kind::If(Box::new(tree(c)?), Box::new(tree(t)?), Box::new(tree(f)?)),
        ("Let", [w, v, b]) => Kind::Let(expression_word(w)?, Box::new(tree(v)?), Box::new(tree(b)?)),
        ("Call", [f, args]) => {
            let function = bare(f)?;
            let Some((_, name)) = FUNCTIONS.iter().find(|(n, _)| *n == function) else { return wrong(f) };
            Kind::Call(name.to_string(), all(args)?)
        }
        ("List", [args]) => Kind::List(all(args)?),
        _ => return wrong(j),
    };
    Ok(Expr { kind, line: 1 })
}

/// The tree the spec's `Expr` term describes, from the tool's own.
fn untree(e: &Expr) -> Json {
    let each = |items: &[Expr]| items.iter().map(untree).collect::<Vec<Json>>();
    match &e.kind {
        // The parser makes a minus sign in front of a written number part of
        // it. The file writes that as the number under one minus sign.
        Kind::Num(w) => {
            let size = match (w.text.as_str(), w.text.split_once('.')) {
                (HUGE, _) => json!({ "Huge": [] }),
                (MIDWAY, _) => json!({ "Midway": [] }),
                (_, Some((whole, "5"))) => whole.parse::<i64>().map_or(json!({ "Unknown": [] }), |n| json!({ "Real": [n] })),
                (text, None) => text.parse::<i64>().map_or(json!({ "Unknown": [] }), |n| json!({ "Integer": [n] })),
                _ => json!({ "Unknown": [] }),
            };
            if w.negative { json!({ "Neg": [size] }) } else { size }
        }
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
    matches!(e.kind, Kind::Lit(_) | Kind::Num(_) | Kind::Var(_) | Kind::Call(..) | Kind::List(_))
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
        Kind::Num(w) => w.to_string(),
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

/// A type as the file's `Type` term has it. None for a type its trees
/// cannot reach.
fn type_tree(base: &Base) -> Option<Json> {
    let name = match base {
        Base::Num(Num::Number) => "TNumber",
        Base::Num(Num::Integer) => "TInteger",
        Base::Num(Num::Real) => "TReal",
        Base::Num(Num::U8) => "TU8",
        Base::Num(Num::F32) => "TF32",
        Base::Text => "TText",
        Base::Bool => "TBool",
        Base::Any => "TAny",
        Base::List(item) => return Some(json!({ "TList": [type_tree(item)?] })),
        Base::Num(_) | Base::Case(_) => return None,
    };
    Some(json!({ name: [] }))
}

/// A value as the file's `V` term has it: an Integer whatever its type, a
/// Real whose precision is not stated as the 64 bits it is worked out in,
/// and a number of 32 bits as its bits.
fn value_tree(v: &Value) -> Option<Json> {
    Some(match v {
        Value::Int(_) => json!({ "VInteger": [to_json(v)] }),
        Value::Real(d) => json!({ "VReal": [to_json(&Value::F64(*d))] }),
        Value::F32(_) => json!({ "VF32": [to_json(v)] }),
        Value::Text(s) => json!({ "VText": [s] }),
        Value::Bool(b) => json!({ "VBool": [b] }),
        Value::List(items) => json!({ "VList": [items.iter().map(value_tree).collect::<Option<Vec<Json>>>()?] }),
        Value::F64(_) | Value::Case(..) => return None,
    })
}

/// The names every expression may use: a is the Integer -7, b is "ab", c is
/// true, d is the u8 250 and e is the f32 nearest to a tenth.
fn given() -> (Vec<(String, Base)>, Vec<(&'static str, Value)>) {
    let all = [
        ("a", Base::INTEGER, Value::int(-7)),
        ("b", Base::Text, Value::Text("ab".to_string())),
        ("c", Base::Bool, Value::Bool(true)),
        ("d", Base::Num(Num::U8), Value::int(250)),
        ("e", Base::Num(Num::F32), Value::F32(0.1)),
    ];
    (all.iter().map(|(n, b, _)| (n.to_string(), b.clone())).collect(), all.iter().map(|(n, _, v)| (*n, v.clone())).collect())
}

fn expression(requirement: &str, arg: &Json) -> Maybe<Json> {
    let source = write(&tree(arg)?);
    if requirement == "written" {
        return Ok(json!(source));
    }
    // Everything else is asked of the text, through the real parser.
    let read = parse_cell(&source, 1).map_err(|d| No::Wrong(format!("`{source}` was not read: {}", d.msg)))?;
    let (mut types, mut values) = given();
    let outside = |what: String| No::Wrong(format!("`{source}` gave {what}, which the file has no word for"));
    Ok(match requirement {
        "parsed" => untree(&read),
        "type_of" => match type_of(&read, &mut types) {
            Ok((base, _)) => json!({ "Well": [type_tree(&base).ok_or_else(|| outside(base.to_string()))?] }),
            Err(_) => json!({ "IllTyped": [] }),
        },
        _ => {
            // What is run is the expression as the checker leaves it.
            let Ok((_, checked)) = type_of(&read, &mut types) else {
                return Ok(json!({ "Ill": [] }));
            };
            let model =
                Model { python: String::new(), terms: Vec::new(), cases: Cases::default(), reqs: Vec::new(), examples: Vec::new(), props: Vec::new() };
            let result = match Interp::new(&model).eval(&checked, &mut values) {
                Ok(v) => json!({ "Gives": [value_tree(&v).ok_or_else(|| outside(v.to_string()))?] }),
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

// ---- docs/reqs/specs.req.md
//
// A whole small spec arrives as the tree that file's `Program` term
// describes. It is written out as source, and the real parser, checker and
// evaluator are run on that.

fn int_text(j: &Json) -> Result<String, String> {
    let (name, p) = case(j)?;
    let bad = || format!("{j} is not an int expression");
    let int = |i: usize| p.get(i).ok_or_else(bad).and_then(int_text);
    let shape = |i: usize| p.get(i).ok_or_else(bad).and_then(shape_text);
    Ok(match name {
        // A number written out is an i64, as everything in these specs is.
        "Lit" => format!("i64({})", p.first().and_then(|v| v.as_i64()).ok_or_else(bad)?),
        "N" => "n".to_string(),
        "K" => "k".to_string(),
        "FuelLeft" => "fuel".to_string(),
        "Plus" => format!("({} + {})", int(0)?, int(1)?),
        "Minus" => format!("({} - {})", int(0)?, int(1)?),
        "Times" => format!("({} * {})", int(0)?, int(1)?),
        "Pick" => format!("(if {} then {} else {})", bool_text(p.first().ok_or_else(bad)?)?, int(1)?, int(2)?),
        "CallG" => format!("g({}, {}, w, fuel - 1)", int(0)?, shape(1)?),
        "WordLen" => format!("i64(len(at(w, {})))", int(0)?),
        "Match" => format!("(match {} | Dot -> {} | Box(k) -> {} | Pair(l, r) -> {})", shape(0)?, int(1)?, int(2)?, int(3)?),
        "MatchElse" => format!("(match {} | Box(k) -> {} | else -> {})", shape(0)?, int(1)?, int(2)?),
        _ => return Err(bad()),
    })
}

fn shape_text(j: &Json) -> Result<String, String> {
    let (name, p) = case(j)?;
    let bad = || format!("{j} is not a shape expression");
    let shape = |i: usize| p.get(i).ok_or_else(bad).and_then(shape_text);
    Ok(match name {
        "S" => "s".to_string(),
        "L" => "l".to_string(),
        "R" => "r".to_string(),
        "MakeDot" => "Dot".to_string(),
        "MakeBox" => format!("Box({})", int_text(p.first().ok_or_else(bad)?)?),
        "MakePair" => format!("Pair({}, {})", shape(0)?, shape(1)?),
        _ => return Err(bad()),
    })
}

fn bool_text(j: &Json) -> Result<String, String> {
    let (name, p) = case(j)?;
    let bad = || format!("{j} is not a bool expression");
    let int = |i: usize| p.get(i).ok_or_else(bad).and_then(int_text);
    let shape = |i: usize| p.get(i).ok_or_else(bad).and_then(shape_text);
    let both = |i: usize| p.get(i).ok_or_else(bad).and_then(bool_text);
    Ok(match name {
        "Less" => format!("({} < {})", int(0)?, int(1)?),
        "Same" => format!("({} == {})", shape(0)?, shape(1)?),
        "HasFuel" => "(fuel > 0)".to_string(),
        "Both" => format!("({} and {})", both(0)?, both(1)?),
        _ => return Err(bad()),
    })
}

fn program_source(j: &Json) -> Result<String, String> {
    let (_, p) = case(j)?;
    let bad = || format!("{j} is not a program");
    let [low, high, letters, flaw, f_body, g_body] = p.as_slice() else { return Err(bad()) };
    // Two of the ten flaws make f's body something the checker must refuse.
    let f_text = match (flaw.as_i64(), int_text(f_body)?) {
        (Some(4), body) => format!("({body} + q)"),
        (Some(6), body) => format!("({body} + (match s | Dot -> i64(0)))"),
        (_, body) => body,
    };
    let named = "let k = n in let l = s in let r = s in ";
    let (low, high) = (low.as_i64().ok_or_else(bad)?, high.as_i64().ok_or_else(bad)?);
    let letters = letters.as_str().ok_or_else(bad)?;
    Ok(format!(
        "term Size: i64, {low}..{high}\n\
         term Fuel: i64, 0..3\n\
         term Word: text, 0..2 chars of \"{letters}\"\n\
         term Words: list of Word, 0..2 items\n\
         term Shape: Dot | Box(Size) | Pair(Shape, Shape)\n\
         \n\
         define g(n: i64, s: Shape, w: Words, fuel: Fuel) -> Size\n  = {named}{}\n\
         \n\
         requirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> i64\n  = {named}{f_text}\n",
        int_text(g_body)?,
    ))
}

fn shape_value(j: &Json) -> Result<Value, String> {
    let (name, p) = case(j)?;
    let bad = || format!("{j} is not a shape");
    let (name, values) = match name {
        "VDot" => ("Dot", Vec::new()),
        "VBox" => ("Box", vec![Value::int(p.first().and_then(|v| v.as_i64()).ok_or_else(bad)?)]),
        "VPair" => ("Pair", p.iter().map(shape_value).collect::<Result<Vec<_>, _>>()?),
        _ => return Err(bad()),
    };
    Ok(Value::Case(name.into(), Rc::new(values)))
}

/// What the tool makes of a question put to a spec.
enum Ran {
    /// The parser or the checker turned the spec down.
    Refused,
    Rejected,
    Fault,
    Gives(Value),
}

/// Whether the parser and the checker accept some source as a spec.
fn accepted(source: &str) -> bool {
    parse_spec(source).map_err(|d| vec![d]).and_then(|spec| crate::check::check(spec, &[])).is_ok()
}

/// Runs requirement `name` of a spec's source on some arguments, through the
/// same steps as `shall give`.
fn run(source: &str, name: &str, args: &[Value]) -> Ran {
    let model = match parse_spec(source).map_err(|d| vec![d]).and_then(|spec| crate::check::check(spec, &[])) {
        Ok(model) => model,
        Err(_) => return Ran::Refused,
    };
    let Some(req) = model.find(name) else { return Ran::Refused };
    let result = match Interp::new(&model).invoke(req, args) {
        Ok(value) => Ran::Gives(value),
        Err(Stop::Rejected(_)) => Ran::Rejected,
        Err(Stop::Fault { .. }) => Ran::Fault,
    };
    result
}

fn ask(source: &str, name: &str, args: &[Value]) -> Json {
    match run(source, name, args) {
        Ran::Refused => json!({ "Refused": [] }),
        Ran::Gives(n @ Value::Int(_)) => json!({ "Gives": [to_json(&n)] }),
        Ran::Gives(_) => json!({ "Unknown": [] }),
        Ran::Rejected => json!({ "Rejected": [] }),
        Ran::Fault => json!({ "Fault": [] }),
    }
}

const COUNTDOWN: &str = "requirement down(n: i64) -> i64 = if n <= 0 then 0 else 1 + down(n - 1)\n";
const CLIMB: &str = "requirement climb(n: i64) -> i64 = if n <= 0 then 0 else max(climb(n - 1), climb(n - 1)) + 1\n";

/// None when an argument breaks its term.
fn specs(requirement: &str, args: &[Json]) -> Result<Option<Json>, String> {
    let int = |j: &Json, low: i64, high: i64| j.as_i64().filter(|n| (low..=high).contains(n));
    Ok(match (requirement, args) {
        ("source", [program]) => Some(json!(program_source(program)?)),
        ("countdown", [n]) => int(n, 9990, 10010).map(|n| ask(COUNTDOWN, "down", &[Value::int(n)])),
        ("climb", [n]) => int(n, 0, 200).map(|n| ask(CLIMB, "climb", &[Value::int(n)])),
        ("outcome", [program, n, s, w, fuel]) => {
            let words: Option<Vec<Value>> = w.as_array().filter(|items| items.len() <= 3).and_then(|items| {
                let word = |s: &str| s.len() <= 2 && s.chars().all(|c| "ab".contains(c));
                items.iter().map(|j| j.as_str().filter(|s| word(s)).map(|s| Value::Text(s.to_string()))).collect()
            });
            let (Some(n), Some(fuel), Some(words)) = (int(n, 0, 9), int(fuel, 0, 3), words) else { return Ok(None) };
            let args = [Value::int(n), shape_value(s)?, Value::List(Rc::new(words)), Value::int(fuel)];
            Some(ask(&program_source(program)?, "f", &args))
        }
        _ => return Err(format!("no requirement `{requirement}` taking {} arguments", args.len())),
    })
}

// ---- the files that follow: slices, preconditions, patterns, fields, bits,
// whole numbers, doubles, numbers, conversions and tolerance
//
// Each gives a small spec as a tree. The tree is written out as source
// here, on its own, and the real parser, checker and evaluator are run on
// that. A tree that breaks one of its file's terms is turned away, as any
// implementation must.

/// Why a question gets no answer.
enum No {
    /// An argument breaks its term.
    Outside,
    /// An argument is not what the file describes at all.
    Wrong(String),
}

type Maybe<T> = Result<T, No>;

fn wrong<T>(j: &Json) -> Maybe<T> {
    Err(No::Wrong(format!("{j} is not what this requirement takes")))
}

fn node(j: &Json) -> Maybe<(&str, &[Json])> {
    case(j).map(|(name, values)| (name, values.as_slice())).map_err(No::Wrong)
}

/// An int from `low` to `high`.
fn within(j: &Json, low: i64, high: i64) -> Maybe<i64> {
    let Some(n) = j.as_i64() else { return wrong(j) };
    if (low..=high).contains(&n) { Ok(n) } else { Err(No::Outside) }
}

/// A text of at most `most` characters, all of them among `allowed`.
fn letters<'a>(j: &'a Json, most: usize, allowed: &str) -> Maybe<&'a str> {
    let Some(s) = j.as_str() else { return wrong(j) };
    if s.chars().count() <= most && s.chars().all(|c| allowed.contains(c)) { Ok(s) } else { Err(No::Outside) }
}

/// A list of at most `most` items.
fn items(j: &Json, most: usize) -> Maybe<&[Json]> {
    let Some(all) = j.as_array() else { return wrong(j) };
    if all.len() <= most { Ok(all) } else { Err(No::Outside) }
}

/// The name of a case that carries nothing: one of a file's trials.
fn bare(j: &Json) -> Maybe<&str> {
    match node(j)? {
        (name, []) => Ok(name),
        _ => wrong(j),
    }
}

/// The source of the trial of a given name, from a file's list of them.
fn trial<'a>(all: &'a [(&str, &str)], j: &Json) -> Maybe<&'a str> {
    let name = bare(j)?;
    all.iter().find(|(n, _)| *n == name).map(|(_, source)| *source).ok_or(()).or_else(|_| wrong(j))
}

fn case_value(name: &str, values: Vec<Value>) -> Value {
    Value::Case(name.into(), Rc::new(values))
}

// ---- docs/reqs/slices.req.md

fn slice_int(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Lit", [v]) => within(v, 0, 5)?.to_string(),
        ("I", []) => "i".to_string(),
        ("J", []) => "j".to_string(),
        ("Plus", [a, b]) => format!("({} + {})", slice_int(a)?, slice_int(b)?),
        ("TextLen", [x]) => format!("len({})", slice_text(x)?),
        ("ListLen", [x]) => format!("len({})", slice_list(x)?),
        _ => return wrong(j),
    })
}

fn slice_text(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("T", []) => "t".to_string(),
        ("Quoted", [w]) => format!("\"{}\"", letters(w, 3, "ab")?),
        ("TextSlice", [x, a, b]) => format!("slice({}, {}, {})", slice_text(x)?, slice_int(a)?, slice_int(b)?),
        ("TextJoin", [x, y]) => format!("({} ++ {})", slice_text(x)?, slice_text(y)?),
        _ => return wrong(j),
    })
}

fn slice_list(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("L", []) => "l".to_string(),
        ("Items", [all]) => {
            let each: Vec<String> = items(all, 2)?.iter().map(slice_int).collect::<Maybe<_>>()?;
            format!("[{}]", each.join(", "))
        }
        ("ListSlice", [x, a, b]) => format!("slice({}, {}, {})", slice_list(x)?, slice_int(a)?, slice_int(b)?),
        ("ListJoin", [x, y]) => format!("({} ++ {})", slice_list(x)?, slice_list(y)?),
        _ => return wrong(j),
    })
}

fn slice_source(body: &Json) -> Maybe<String> {
    let (result, text) = match node(body)? {
        ("GiveInt", [e]) => ("integer", slice_int(e)?),
        ("GiveText", [e]) => ("text", slice_text(e)?),
        ("GiveList", [e]) => ("list of integer", slice_list(e)?),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(t: text, l: list of integer, i: integer, j: integer) -> {result}\n  = {text}\n"))
}

const SLICE_TRIALS: [(&str, &str); 16] = [
    ("OfText", "define h(t: text) -> text = slice(t, 0, 1)\n"),
    ("OfList", "define h(l: list of integer) -> list of integer = slice(l, 0, 1)\n"),
    ("OfLists", "define h(l: list of list of text) -> list of list of text = slice(l, 0, 1)\n"),
    ("OfTextTerm", "term Word: text, 1..3 chars\ndefine h(w: Word) -> text = slice(w, 0, 1)\n"),
    ("OfListTerm", "term Row: list of bool, 1..3 items\ndefine h(r: Row) -> list of bool = slice(r, 0, 1)\n"),
    ("OfNothing", "define h(i: integer) -> list of text = slice([], 0, i)\n"),
    ("OfInt", "define h(i: integer) -> integer = slice(i, 0, 1)\n"),
    ("OfBool", "define h(c: bool) -> bool = slice(c, 0, 1)\n"),
    ("TwoArguments", "define h(t: text) -> text = slice(t, 0)\n"),
    ("FourArguments", "define h(t: text) -> text = slice(t, 0, 1, 2)\n"),
    ("FloatPlace", "define h(t: text) -> text = slice(t, 0.0, 1)\n"),
    ("TextPlace", "define h(t: text) -> text = slice(t, 0, \"1\")\n"),
    ("TextAsList", "define h(t: text) -> list of text = slice(t, 0, 1)\n"),
    ("ListAsText", "define h(l: list of text) -> text = slice(l, 0, 1)\n"),
    ("ItemsOfAnotherKind", "define h(l: list of integer) -> list of text = slice(l, 0, 1)\n"),
    ("NameTaken", "define slice(t: text) -> text = t\n"),
];

fn slice_outcome(body: &Json, t: &Json, l: &Json, i: &Json, j: &Json) -> Maybe<Json> {
    let source = slice_source(body)?;
    let numbers: Vec<Value> = items(l, 3)?.iter().map(|n| within(n, 0, 9).map(Value::int)).collect::<Maybe<_>>()?;
    let args = [
        Value::Text(letters(t, 4, "ab")?.to_string()),
        Value::List(Rc::new(numbers)),
        Value::int(within(i, -1, 5)?),
        Value::int(within(j, -1, 5)?),
    ];
    Ok(match run(&source, "f", &args) {
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(n @ Value::Int(_)) => json!({ "Gives": [{ "Number": [to_json(&n)] }] }),
        Ran::Gives(Value::Text(s)) => json!({ "Gives": [{ "Wording": [s] }] }),
        Ran::Gives(v @ Value::List(_)) => json!({ "Gives": [{ "Listing": [crate::wire::to_json(&v)] }] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

// ---- docs/reqs/preconditions.req.md

fn guard_operand(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Lit", [v]) => within(v, 0, 3)?.to_string(),
        ("A", []) => "a".to_string(),
        ("B", []) => "b".to_string(),
        _ => return wrong(j),
    })
}

fn guard_condition(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Always", []) => "true".to_string(),
        ("Less", [x, y]) => format!("{} < {}", guard_operand(x)?, guard_operand(y)?),
        ("Divides", [x, y]) => format!("{} rem {} == 0", guard_operand(y)?, guard_operand(x)?),
        ("Both", [c1, c2]) => format!("({} and {})", guard_condition(c1)?, guard_condition(c2)?),
        ("Either", [c1, c2]) => format!("({} or {})", guard_condition(c1)?, guard_condition(c2)?),
        _ => return wrong(j),
    })
}

fn guard_int(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Num", [v]) => within(v, 0, 3)?.to_string(),
        ("GivenA", []) => "a".to_string(),
        ("GivenB", []) => "b".to_string(),
        ("Plus", [x, y]) => format!("({} + {})", guard_int(x)?, guard_int(y)?),
        ("CallG", [x, y]) => format!("g({}, {})", guard_int(x)?, guard_int(y)?),
        ("Pick", [x, y, p, q]) => {
            format!("(if {} < {} then {} else {})", guard_int(x)?, guard_int(y)?, guard_int(p)?, guard_int(q)?)
        }
        _ => return wrong(j),
    })
}

fn guard_source(condition: &Json, body: &Json) -> Maybe<String> {
    Ok(format!(
        "define g(a: integer, b: integer) -> integer where {}\n  = a - b\n\nrequirement f(a: integer, b: integer) -> integer\n  = {}\n",
        guard_condition(condition)?,
        guard_int(body)?
    ))
}

const GUARD_TRIALS: [(&str, &str); 13] = [
    ("OnDefinition", "define h(a: integer) -> integer where a > 0 = a\n"),
    ("NoParameters", "define h() -> integer where true = 1\n"),
    ("CallsAnother", "define p(a: integer) -> bool = a > 0\ndefine h(a: integer) -> integer where p(a) = a\n"),
    ("CallsItself", "define h(a: integer) -> integer where a <= 0 or h(a - 1) >= 0 = a\n"),
    ("WithLet", "define h(a: integer) -> integer where let c = a + 1 in c > 0 = a\n"),
    ("OnRequirement", "requirement h(a: integer) -> integer where a > 0 = a\n"),
    ("NotBool", "define h(a: integer) -> integer where a + 1 = a\n"),
    ("UnknownName", "define h(a: integer) -> integer where q > 0 = a\n"),
    ("Twice", "define h(a: integer) -> integer where a > 0 where a < 9 = a\n"),
    ("Empty", "define h(a: integer) -> integer where = a\n"),
    ("AfterBody", "define h(a: integer) -> integer = a where a > 0\n"),
    ("BeforeResult", "define h(a: integer) where a > 0 -> integer = a\n"),
    ("AsName", "define h(where: integer) -> integer = where\n"),
];

/// The answer when it can only be an int or a fault.
fn int_or_fault(source: &str, args: &[Value]) -> Maybe<Json> {
    Ok(match run(source, "f", args) {
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(n @ Value::Int(_)) => json!({ "Gives": [to_json(&n)] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

fn guard_outcome(condition: &Json, body: &Json, a: &Json, b: &Json) -> Maybe<Json> {
    let source = guard_source(condition, body)?;
    int_or_fault(&source, &[Value::int(within(a, 0, 3)?), Value::int(within(b, 0, 3)?)])
}

// ---- docs/reqs/patterns.req.md

fn int_pattern(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("AnyInt", []) => "_".to_string(),
        ("NameK", []) => "k".to_string(),
        ("Is", [m]) => within(m, 0, 3)?.to_string(),
        _ => return wrong(j),
    })
}

fn shape_pattern(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Any", []) => "_".to_string(),
        ("NameL", []) => "l".to_string(),
        ("NameR", []) => "r".to_string(),
        ("IsDot", []) => "Dot".to_string(),
        ("IsBox", [w]) => format!("Box({})", int_pattern(w)?),
        ("IsPair", [a, b]) => format!("Pair({}, {})", shape_pattern(a)?, shape_pattern(b)?),
        _ => return wrong(j),
    })
}

/// The pattern a branch starts with, which is always a case.
fn top_pattern(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("TopDot", []) => "Dot".to_string(),
        ("TopBox", [w]) => format!("Box({})", int_pattern(w)?),
        ("TopPair", [a, b]) => format!("Pair({}, {})", shape_pattern(a)?, shape_pattern(b)?),
        _ => return wrong(j),
    })
}

fn branch_result(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Fixed", [m]) => format!("Box({})", within(m, 0, 3)?),
        ("BoxK", []) => "Box(k)".to_string(),
        ("GiveS", []) => "s".to_string(),
        ("GiveL", []) => "l".to_string(),
        ("GiveR", []) => "r".to_string(),
        ("Trap", []) => "Box(1 quot 0)".to_string(),
        _ => return wrong(j),
    })
}

/// What follows the word `else`, if there is one.
fn last_result(j: &Json) -> Maybe<Option<String>> {
    Ok(match node(j)? {
        ("NoElse", []) => None,
        ("Else", [b]) => Some(branch_result(b)?),
        _ => return wrong(j),
    })
}

fn match_text(branches: &Json, last: &Json) -> Maybe<String> {
    let mut text = "match s".to_string();
    for branch in items(branches, 3)? {
        text += &match node(branch)? {
            ("One", [p, b]) => format!(" | {} -> {}", top_pattern(p)?, branch_result(b)?),
            ("Two", [p, q, b]) => format!(" | {} | {} -> {}", top_pattern(p)?, top_pattern(q)?, branch_result(b)?),
            _ => return wrong(branch),
        };
    }
    if let Some(otherwise) = last_result(last)? {
        text += &format!(" | else -> {otherwise}");
    }
    Ok(text)
}

fn let_text(taken: &Json, last: &Json, body: &Json) -> Maybe<String> {
    let start = match node(taken)? {
        ("Whole", [p]) => format!("{} = s", top_pattern(p)?),
        ("Halves", [p, q]) => format!("Two({}, {}) = Two(s, Box(n))", shape_pattern(p)?, shape_pattern(q)?),
        _ => return wrong(taken),
    };
    let otherwise = last_result(last)?.map(|b| format!(" else {b}")).unwrap_or_default();
    Ok(format!("let {start}{otherwise} in {}", branch_result(body)?))
}

fn outline(body: &str) -> String {
    format!(
        "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\n\
         term Both: Two(Shape, Shape)\n\
         \n\
         requirement f(n: integer, s: Shape) -> Shape\n  = let k = n in let l = s in let r = s in\n    {body}\n"
    )
}

/// A shape as the patterns file gives one, turned into a value of the spec's `Shape`.
fn shape_asked(j: &Json) -> Maybe<Value> {
    Ok(match node(j)? {
        ("VDot", []) => case_value("Dot", Vec::new()),
        ("VBox", [m]) => case_value("Box", vec![Value::int(within(m, 0, 3)?)]),
        ("VPair", [a, b]) => case_value("Pair", vec![shape_asked(a)?, shape_asked(b)?]),
        _ => return wrong(j),
    })
}

/// And back again, for the answer.
fn shape_given(v: &Value) -> Option<Json> {
    let Value::Case(name, values) = v else { return None };
    Some(match (&**name, values.as_slice()) {
        ("Dot", []) => json!({ "VDot": [] }),
        ("Box", [m @ Value::Int(_)]) => json!({ "VBox": [to_json(m)] }),
        ("Pair", [a, b]) => json!({ "VPair": [shape_given(a)?, shape_given(b)?] }),
        _ => return None,
    })
}

fn shape_outcome(source: &str, n: &Json, s: &Json) -> Maybe<Json> {
    Ok(match run(source, "f", &[Value::int(within(n, 0, 3)?), shape_asked(s)?]) {
        Ran::Refused => json!({ "Refused": [] }),
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(v) => match shape_given(&v) {
            Some(shape) => json!({ "Gives": [shape] }),
            None => return Err(No::Wrong(format!("the tool gave {v}, which is not a shape"))),
        },
        Ran::Rejected => return Err(No::Wrong(format!("the tool turned the arguments away for:\n{source}"))),
    })
}

const SHAPE_TERMS: &str = "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\nterm Mark: Flag(text, bool)\nterm Level: Height(f32)\n";

const PATTERN_TRIALS: [(&str, &str); 26] = [
    ("TextAndBool", "define h(m: Mark) -> integer = match m | Flag(\"a\", true) -> 1 | Flag(_, false) -> 2 | Flag(_, _) -> 3"),
    ("MinusOne", "define h(s: Shape) -> integer = match s | Box(-1) -> 1 | else -> 2"),
    ("CoveredByPlain", "define h(m: Mark) -> integer = match m | Flag(\"a\", _) -> 1 | Flag(_, _) -> 2"),
    ("NameWithUnderscore", "define h(s: Shape) -> integer = match s | Box(_k) -> _k | else -> 2"),
    ("LetInBranch", "define h(s: Shape) -> integer = match s | Pair(l, _) -> let Box(k) = l else 1 in k | else -> 2"),
    ("StartsWithUnderscore", "define h(s: Shape) -> integer = match s | _ -> 1 | else -> 2"),
    ("StartsWithName", "define h(s: Shape) -> integer = match s | t -> 1 | else -> 2"),
    ("StartsWithLiteral", "define h(s: Shape) -> integer = match s | 0 -> 1 | else -> 2"),
    ("CaseForInt", "define h(s: Shape) -> integer = match s | Box(Dot) -> 1 | else -> 2"),
    ("IntForCase", "define h(s: Shape) -> integer = match s | Pair(0, _) -> 1 | else -> 2"),
    ("TextForInt", "define h(s: Shape) -> integer = match s | Box(\"a\") -> 1 | else -> 2"),
    ("CapitalName", "define h(s: Shape) -> integer = match s | Box(K) -> K | else -> 2"),
    ("FloatLiteral", "define h(v: Level) -> integer = match v | Height(1.5) -> 1 | else -> 2"),
    ("ListLiteral", "define h(s: Shape) -> integer = match s | Box([]) -> 1 | else -> 2"),
    ("TooManyValues", "define h(s: Shape) -> integer = match s | Box(_, _) -> 1 | else -> 2"),
    ("TooFewValues", "define h(s: Shape) -> integer = match s | Pair(_) -> 1 | else -> 2"),
    ("ValuesForNone", "define h(s: Shape) -> integer = match s | Dot(_) -> 1 | else -> 2"),
    ("CaseOfAnotherTerm", "define h(s: Shape) -> integer = match s | Pair(Flag(_, _), _) -> 1 | else -> 2"),
    ("MatchOnInt", "define h(i: integer) -> integer = match i | 0 -> 1 | else -> 2"),
    ("UnderscoreAsValue", "define h(s: Shape) -> Shape = match s | Box(_) -> _ | else -> s"),
    ("LetUnderscore", "define h(i: integer) -> integer = let _ = i in 2"),
    ("ParameterUnderscore", "define h(_: integer) -> integer = 2"),
    ("NameWithElse", "define h(s: Shape) -> integer = let t = s else 1 in 2"),
    ("ElseOfAnotherType", "define h(s: Shape) -> integer = let Box(k) = s else \"a\" in k"),
    ("LetOnInt", "define h(i: integer) -> integer = let Box(k) = i else 1 in k"),
    ("ElseNotLast", "define h(s: Shape) -> integer = match s | else -> 1 | Dot -> 2"),
];

fn pattern_trial(j: &Json) -> Maybe<String> {
    Ok(format!("{SHAPE_TERMS}{}\n", trial(&PATTERN_TRIALS, j)?))
}

// ---- docs/reqs/fields.req.md

fn field_int(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Num", [v]) => within(v, 0, 5)?.to_string(),
        ("OneOver", [x]) => format!("(1 quot ({}))", field_int(x)?),
        ("PairA", [x]) => format!("{}.a", field_pair(x)?),
        ("PairB", [x]) => format!("{}.b", field_pair(x)?),
        ("NestA", [x]) => format!("{}.a", field_nest(x)?),
        ("Plus", [x, y]) => format!("{} + {}", field_int(x)?, field_int(y)?),
        ("First", [x]) => format!("(match {} | Both(m, n) -> m)", field_pair(x)?),
        _ => return wrong(j),
    })
}

fn field_pair(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("P", []) => "p".to_string(),
        ("NestP", [x]) => format!("{}.p", field_nest(x)?),
        ("Make", [x, y]) => format!("Both({}, {})", field_int(x)?, field_int(y)?),
        ("WithA", [x, v]) => format!("({} with a = {})", field_pair(x)?, field_int(v)?),
        ("WithB", [x, v]) => format!("({} with b = {})", field_pair(x)?, field_int(v)?),
        ("WithAB", [x, v, w]) => format!("({} with a = {}, b = {})", field_pair(x)?, field_int(v)?, field_int(w)?),
        ("WithBA", [x, v, w]) => format!("({} with b = {}, a = {})", field_pair(x)?, field_int(v)?, field_int(w)?),
        _ => return wrong(j),
    })
}

fn field_nest(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("S", []) => "s".to_string(),
        ("MakeNest", [x, v]) => format!("Wrap({}, {})", field_pair(x)?, field_int(v)?),
        ("WithP", [x, y]) => format!("({} with p = {})", field_nest(x)?, field_pair(y)?),
        ("NestWithA", [x, v]) => format!("({} with a = {})", field_nest(x)?, field_int(v)?),
        ("Swallow", [x, y, v, w]) => {
            format!("({} with p = {} with b = {}, a = {})", field_nest(x)?, field_pair(y)?, field_int(v)?, field_int(w)?)
        }
        _ => return wrong(j),
    })
}

fn field_source(body: &Json) -> Maybe<String> {
    Ok(format!(
        "term Pair: Both(a: integer, b: integer)\n\
         term Nest: Wrap(p: Pair, a: integer)\n\
         \n\
         requirement f(p: Pair, s: Nest) -> integer\n  = {}\n",
        field_int(body)?
    ))
}

fn field_outcome(body: &Json, given: &[Json]) -> Maybe<Json> {
    let source = field_source(body)?;
    let ints: Vec<Value> = given.iter().map(|n| within(n, 0, 5).map(Value::int)).collect::<Maybe<_>>()?;
    let [a, b, c, d, e] = ints.as_slice() else { return wrong(body) };
    let both = |x: &Value, y: &Value| case_value("Both", vec![x.clone(), y.clone()]);
    int_or_fault(&source, &[both(a, b), case_value("Wrap", vec![both(c, d), e.clone()])])
}

const POINT: &str = "term Point: At(x: integer, y: integer)\n";
const SHAPE: &str = "term Shape: Dot | Box(side: integer)\n";

// (trial, the line it starts with, the rest)
const FIELD_TRIALS: [(&str, &str, &str); 26] = [
    ("ReadField", POINT, "define h(p: Point) -> integer = p.x + p.y"),
    ("ReadSpaced", POINT, "define h(p: Point) -> integer = p . x + p .y + p. x"),
    ("ReadSameAsParameter", POINT, "define h(x: Point) -> integer = x.x"),
    ("ReadFromCall", POINT, "define o() -> Point = At(1, 2)\ndefine h() -> integer = o().y"),
    ("CopyField", POINT, "define h(p: Point) -> Point = p with y = p.x"),
    ("CopyPastLimit", "", "term Digit: integer, 0..9\nterm Code: Key(d: Digit)\ndefine h(k: Code) -> Code = k with d = 12"),
    ("NamedInSeveralCases", SHAPE, "define h(s: Shape) -> integer = match s | Dot -> 0 | Box(n) -> n"),
    ("UnknownField", POINT, "define h(p: Point) -> integer = p.z"),
    ("FieldOfAnotherTerm", POINT, "term Size: Wide(w: integer)\ndefine h(p: Point) -> integer = p.w"),
    ("FieldNotNamed", "", "term Point: At(integer, integer)\ndefine h(p: Point) -> integer = p.x"),
    ("FieldOfSeveralCases", SHAPE, "define h(s: Shape) -> integer = s.side"),
    ("FieldOfInt", POINT, "define h(i: integer) -> integer = i.x"),
    ("FieldOfList", POINT, "define h(l: list of Point) -> integer = l.x"),
    ("FieldIsNumber", POINT, "define h(p: Point) -> integer = p.0"),
    ("PartlyNamed", "", "term Point: At(x: integer, integer)"),
    ("NamedTwice", "", "term Point: At(x: integer, x: integer)"),
    ("ReservedField", "", "term Point: At(if: integer, y: integer)"),
    ("CopyUnknownField", POINT, "define h(p: Point) -> Point = p with z = 1"),
    ("CopyFieldTwice", POINT, "define h(p: Point) -> Point = p with x = 1, x = 2"),
    ("CopyWrongType", POINT, "define h(p: Point) -> Point = p with x = true"),
    ("CopyNothing", POINT, "define h(p: Point) -> Point = p with"),
    ("CopyOfSeveralCases", SHAPE, "define h(s: Shape) -> Shape = s with side = 1"),
    ("CopyOfInt", POINT, "define h(i: integer) -> integer = i with x = 1"),
    ("BuiltByName", POINT, "define h() -> Point = At(x: 1, y: 2)"),
    ("MatchedByName", POINT, "define h(p: Point) -> integer = match p | At(x: v, y: w) -> v"),
    ("WithAsName", POINT, "define h(with: integer) -> integer = with"),
];

fn field_trial(j: &Json) -> Maybe<String> {
    let name = bare(j)?;
    match FIELD_TRIALS.iter().find(|(n, _, _)| *n == name) {
        Some((_, start, rest)) => Ok(format!("{start}{rest}\n")),
        None => wrong(j),
    }
}

// ---- docs/reqs/bits.req.md

fn bits_int(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("N", []) => "n".to_string(),
        // A number written out, from its sign, exponent and fraction.
        ("Packed", [sign, exponent, fraction]) => {
            let packed = (within(sign, 0, 1)? << 31) | (within(exponent, 0, 255)? << 23) | within(fraction, 0, 8388607)?;
            packed.to_string()
        }
        ("Bits", [x]) => format!("bits({})", bits_float(x)?),
        ("Next", [x]) => format!("({} + 1)", bits_int(x)?),
        _ => return wrong(j),
    })
}

fn bits_float(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("X", []) => "x".to_string(),
        ("Made", [x]) => format!("f32_from_bits({})", bits_int(x)?),
        ("Negated", [x]) => format!("(-{})", bits_float(x)?),
        _ => return wrong(j),
    })
}

fn bits_source(body: &Json) -> Maybe<String> {
    let (result, text) = match node(body)? {
        ("GiveNumber", [e]) => ("integer", bits_int(e)?),
        ("GiveFloat", [e]) => ("f32", bits_float(e)?),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(n: integer, x: f32) -> {result}\n  = {text}\n"))
}

/// The bits a number crosses the wire as, under the name of its type.
fn wire_bits(j: &Json, name: &str, digits: usize) -> Maybe<u64> {
    let hex = j.as_object().filter(|o| o.len() == 1).and_then(|o| o.get(name)).and_then(Json::as_str);
    match hex.and_then(|h| h.strip_prefix("0x")).filter(|h| h.len() == digits).and_then(|h| u64::from_str_radix(h, 16).ok()) {
        Some(bits) => Ok(bits),
        None => wrong(j),
    }
}

/// An f32 as it crosses the wire. An infinity or not-a-number breaks every term.
fn single(j: &Json) -> Maybe<f32> {
    let x = f32::from_bits(wire_bits(j, "f32", 8)? as u32);
    if x.is_finite() { Ok(x) } else { Err(No::Outside) }
}

fn bits_outcome(body: &Json, n: &Json, x: &Json) -> Maybe<Json> {
    let source = bits_source(body)?;
    let args = [Value::int(within(n, -1, 4294967296)?), Value::F32(single(x)?)];
    Ok(match run(&source, "f", &args) {
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(v @ Value::Int(_)) => json!({ "Gives": [{ "Number": [to_json(&v)] }] }),
        Ran::Gives(Value::F32(v)) => json!({ "Gives": [{ "Float": [float(v)] }] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

const BITS_TRIALS: [(&str, &str); 45] = [
    ("FromBits", "define h(n: integer) -> f32 = f32_from_bits(n)\n"),
    ("ToBits", "define h(x: f32) -> integer = bits(x)\n"),
    ("ThereAndBack", "define h(x: f32) -> f32 = f32_from_bits(bits(x))\n"),
    ("BackAndThere", "define h(n: integer) -> integer = bits(f32_from_bits(n))\n"),
    ("FromWritten", "define h() -> f32 = f32_from_bits(1065353216) + 1.0\n"),
    ("FromLong", "define h() -> f32 = f32_from_bits(99999999999999999999)\n"),
    ("OfWrittenSingle", "define h() -> integer = bits(f32(1.5)) + 1\n"),
    ("FromTerm", "term Pattern: integer, 0..2139095039\ndefine h(p: Pattern) -> f32 = f32_from_bits(p)\n"),
    ("OfTerm", "term Force: f32, 0.0..9.0\ndefine h(x: Force) -> integer = bits(x)\n"),
    ("NextAbove", "define h(x: f32) -> f32 = f32_from_bits(bits(x) + 1)\n"),
    ("FromNatural", "define h(n: natural) -> f32 = f32_from_bits(n)\n"),
    ("FromSized", "define h(n: u32) -> f32 = f32_from_bits(n)\n"),
    ("FromSigned", "define h(n: i64) -> f32 = f32_from_bits(n)\n"),
    ("FromNumber", "define h(n: number) -> f32 = f32_from_bits(n)\n"),
    ("OfDouble", "define h(d: f64) -> integer = bits(d)\n"),
    ("OfWidened", "define h(x: f32) -> integer = bits(f64(x))\n"),
    ("OfProduct", "define h(x: f32) -> integer = bits(x * 1.5)\n"),
    ("OfBoth", "define h(x: f32, d: f64) -> integer = bits(x + d)\n"),
    ("BitsAsNatural", "define h(x: f32) -> natural = bits(x)\n"),
    ("BitsWrittenAsSized", "define h(x: f32) -> u32 = u32(bits(x))\n"),
    ("OwnBitsOf", "define bits_of(x: f32) -> integer = bits(x)\n"),
    ("FromSingle", "define h(x: f32) -> f32 = f32_from_bits(x)\n"),
    ("FromDouble", "define h(d: f64) -> f32 = f32_from_bits(d)\n"),
    ("FromReal", "define h(x: real) -> f32 = f32_from_bits(x)\n"),
    ("FromWrittenReal", "define h() -> f32 = f32_from_bits(1.0)\n"),
    ("FromText", "define h(t: text) -> f32 = f32_from_bits(t)\n"),
    ("FromBool", "define h(c: bool) -> f32 = f32_from_bits(c)\n"),
    ("FromTwo", "define h(n: integer) -> f32 = f32_from_bits(n, n)\n"),
    ("FromNone", "define h() -> f32 = f32_from_bits()\n"),
    ("OfInteger", "define h(n: integer) -> integer = bits(n)\n"),
    ("OfSized", "define h(n: u32) -> integer = bits(n)\n"),
    ("OfWrittenInteger", "define h() -> integer = bits(1)\n"),
    ("OfWrittenReal", "define h() -> integer = bits(1.5) + 1\n"),
    ("OfReal", "define h(x: real) -> integer = bits(x)\n"),
    ("OfNumber", "define h(x: number) -> integer = bits(x)\n"),
    ("OfMixed", "define h(x: f32, n: integer) -> integer = bits(x * n)\n"),
    ("OfText", "define h(t: text) -> integer = bits(t)\n"),
    ("OfTwo", "define h(x: f32) -> integer = bits(x, x)\n"),
    ("OfNone", "define h() -> integer = bits()\n"),
    ("BitsAsSingle", "define h(x: f32) -> f32 = bits(x)\n"),
    ("BitsAsSized", "define h(x: f32) -> u32 = bits(x)\n"),
    ("SingleAsBits", "define h(n: integer) -> integer = f32_from_bits(n)\n"),
    ("OldName", "define h(x: f32) -> integer = bits_of(x)\n"),
    ("FromTaken", "define f32_from_bits(n: integer) -> integer = n\n"),
    ("BitsTaken", "define bits(x: f32) -> integer = 0\n"),
];

// ---- docs/reqs/whole_numbers.req.md
//
// A spec of two Integers and an i64, as a tree. The i64 stands in it as it
// is, with nothing written to make an Integer of it.

/// A text of `least` to `most` characters, all of them among `allowed`.
fn spelled<'a>(j: &'a Json, least: usize, most: usize, allowed: &str) -> Maybe<&'a str> {
    let s = letters(j, most, allowed)?;
    if s.chars().count() >= least { Ok(s) } else { Err(No::Outside) }
}

const DIGITS: &str = "1234567890";

fn whole_expr(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("X", []) => "x".to_string(),
        ("Y", []) => "y".to_string(),
        ("I", []) => "i".to_string(),
        ("Lit", [v]) => within(v, 0, 9)?.to_string(),
        ("Read", [t]) => format!("integer(\"{}\")", spelled(t, 1, 20, DIGITS)?),
        ("ReadOdd", [t]) => format!("integer(\"{}\")", spelled(t, 0, 3, "1-+. a")?),
        ("Fitted", [a]) => format!("i64({})", whole_expr(a)?),
        ("One", [u, a]) => match bare(u)? {
            "Negated" => format!("(-{})", whole_expr(a)?),
            "Size" => format!("abs({})", whole_expr(a)?),
            _ => return wrong(u),
        },
        ("Two", [o, a, b]) => {
            let (left, right) = (whole_expr(a)?, whole_expr(b)?);
            match bare(o)? {
                "Plus" => format!("({left} + {right})"),
                "Minus" => format!("({left} - {right})"),
                "Times" => format!("({left} * {right})"),
                "Quot" => format!("({left} quot {right})"),
                "Rem" => format!("({left} rem {right})"),
                "Least" => format!("min({left}, {right})"),
                "Most" => format!("max({left}, {right})"),
                _ => return wrong(o),
            }
        }
        _ => return wrong(j),
    })
}

/// How a comparison is written. The two number files name the six alike.
fn comparison(j: &Json) -> Maybe<&'static str> {
    Ok(match bare(j)? {
        "Equal" => "==",
        "Unequal" => "!=",
        "Less" => "<",
        "AtMost" => "<=",
        "More" => ">",
        "AtLeast" => ">=",
        _ => return wrong(j),
    })
}

fn whole_source(body: &Json) -> Maybe<String> {
    let (result, text) = match node(body)? {
        ("GiveInteger", [a]) => ("integer", whole_expr(a)?),
        ("GiveSized", [a]) => ("i64", format!("i64({})", whole_expr(a)?)),
        ("GiveText", [a]) => ("text", format!("text({})", whole_expr(a)?)),
        ("GiveFits", [a]) => {
            let inside = whole_expr(a)?;
            ("bool", format!("{} <= {inside} and {inside} <= {}", i64::MIN, i64::MAX))
        }
        ("GiveCompared", [c, a, b]) => ("bool", format!("{} {} {}", whole_expr(a)?, comparison(c)?, whole_expr(b)?)),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(x: integer, y: integer, i: i64) -> {result}\n  = {text}\n"))
}

/// An Integer given as its digits and which side of zero it is on, or as
/// a step or two from an end of 64 bits.
fn whole_given(j: &Json) -> Maybe<Value> {
    let (below, digits) = match node(j)? {
        ("Above", [digits]) => (false, digits),
        ("Below", [digits]) => (true, digits),
        ("Beside", [end, step]) => {
            let end = match bare(end)? {
                "Lowest" => Int::Small(i64::MIN),
                "Highest" => Int::Small(i64::MAX),
                "HighestWithoutSign" => Int::from_u64(u64::MAX),
                _ => return wrong(end),
            };
            return Ok(Value::Int(end.add(&Int::Small(within(step, -2, 2)?))));
        }
        _ => return wrong(j),
    };
    match Int::parse(spelled(digits, 1, 20, DIGITS)?) {
        Some(n) => Ok(Value::Int(if below { n.neg() } else { n })),
        None => wrong(j),
    }
}

/// An i64 as it crosses the wire: a number, or its digits in a text. An
/// Integer that 64 bits with a sign do not hold breaks the type.
fn whole_sized(j: &Json) -> Maybe<Value> {
    let n = whole_json(j)?;
    if Num::I64.holds(&n) { Ok(Value::Int(n)) } else { Err(No::Outside) }
}

fn whole_outcome(body: &Json, x: &Json, y: &Json, i: &Json) -> Maybe<Json> {
    let source = whole_source(body)?;
    let args = [whole_given(x)?, whole_given(y)?, whole_sized(i)?];
    // What comes of an i64 result is given as an i64, and an Integer in digits.
    let sized = matches!(node(body)?, ("GiveSized", _));
    Ok(match run(&source, "f", &args) {
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(n @ Value::Int(_)) if sized => json!({ "Gives": [{ "In64": [to_json(&n)] }] }),
        Ran::Gives(Value::Int(n)) => json!({ "Gives": [{ "AnInteger": [n.to_string()] }] }),
        Ran::Gives(Value::Text(s)) => json!({ "Gives": [{ "Wording": [s] }] }),
        Ran::Gives(Value::Bool(b)) => json!({ "Gives": [{ "Truth": [b] }] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

const WHOLE_TRIALS: [(&str, &str); 56] = [
    ("Arithmetic", "define h(a: integer, b: integer) -> integer = a + b - a * b quot a rem b\n"),
    ("Compared", "define h(a: integer, b: integer) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b\n"),
    ("MinusInFront", "define h(a: integer) -> integer = -a\n"),
    ("AbsMinMax", "define h(a: integer, b: integer) -> integer = abs(min(a, max(a, b)))\n"),
    ("WrittenAlone", "define h() -> integer = 1\n"),
    ("LongWritten", "define h() -> integer = 99999999999999999999 + 1\n"),
    ("WithWritten", "define h(a: integer) -> integer = a + 1\n"),
    ("ComparedWithWritten", "define h(a: integer) -> bool = a < 0\n"),
    ("SizedAsInteger", "define h(i: i64) -> integer = i\n"),
    ("SizedProductAsInteger", "define h(i: i64) -> integer = i * 10\n"),
    ("SizedTermAsInteger", "term Count: i64, 0..9\ndefine h(c: Count) -> integer = c\n"),
    ("WithSized", "define h(a: integer, i: i64) -> integer = a + i - a * i\n"),
    ("WordsWithSized", "define h(a: integer, i: i64) -> integer = a quot i + i rem a\n"),
    ("EqualToSized", "define h(a: integer, i: i64) -> bool = a == i\n"),
    ("MinWithSized", "define h(a: integer, i: i64) -> integer = min(a, i)\n"),
    ("FromText", "define h(t: text) -> integer = integer(t) + integer(\"12\")\n"),
    ("WrittenOut", "define h(a: integer) -> text = text(a)\n"),
    ("ToSized", "define h(a: integer) -> i64 = i64(a) + 1\n"),
    ("SizedToSized", "define h(i: i64) -> i64 = i64(i)\n"),
    ("FitsByComparison", "define h(a: integer) -> bool = -9223372036854775808 <= a and a <= 9223372036854775807\n"),
    ("SizedFitsByComparison", "define h(i: i64) -> bool = -9223372036854775808 <= i and i <= 9223372036854775807\n"),
    ("ToSingle", "define h(a: integer) -> f32 = f32(a)\n"),
    ("TrueQuotient", "define h(a: integer, b: integer) -> integer = a / b\n"),
    ("PlainTerm", "term Count: integer\ndefine h(c: Count) -> integer = c + c\n"),
    ("RangedTerm", "term Count: integer, -5..5\ndefine h(c: Count) -> integer = c + 1\n"),
    ("LongRange", "term Count: integer, 0..99999999999999999999\ndefine h(c: Count) -> integer = c\n"),
    ("InRequirement", "requirement h(a: integer) -> integer = a\n"),
    ("InList", "define h(l: list of integer) -> integer = at(l, 0) + at([1], 0)\n"),
    ("InCase", "term Pair: Both(a: integer, b: integer)\ndefine h(p: Pair) -> integer = p.a * p.b\n"),
    ("NamedInPattern", "term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(n) -> n\n"),
    ("WrittenInPattern", "term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(0) -> 1 | else -> 2\n"),
    ("OwnToBig", "define to_big(i: i64) -> i64 = i\n"),
    ("OwnBigOf", "define big_of(t: text) -> integer = len(t)\n"),
    ("OwnToInt", "define to_int(i: i64) -> i64 = i\n"),
    ("OwnFitsInt", "define fits_int(i: i64) -> bool = true\n"),
    ("IntegerAsSized", "define h(a: integer) -> i64 = a\n"),
    ("SumWithSizedAsSized", "define h(a: integer, i: i64) -> i64 = a + i\n"),
    ("MinWithSizedAsSized", "define h(a: integer, i: i64) -> i64 = min(a, i)\n"),
    ("TimesSingleAsInteger", "define h(a: integer, x: f32) -> integer = a * x\n"),
    ("IntegerAsSingle", "define h(a: integer) -> f32 = a\n"),
    ("IntegerFromSized", "define h(i: i64) -> integer = integer(i)\n"),
    ("IntegerFromInteger", "define h(a: integer) -> integer = integer(a)\n"),
    ("SizedFromText", "define h(t: text) -> i64 = i64(t)\n"),
    ("SizedFromTwo", "define h(a: integer) -> i64 = i64(a, a)\n"),
    ("LengthOfInteger", "define h(a: integer) -> integer = len(a)\n"),
    ("RangeOfReals", "term Count: integer, 0.0..9.0\ndefine h(c: Count) -> integer = c\n"),
    ("PercentSign", "define h(a: integer, b: integer) -> integer = a % b\n"),
    ("OldBig", "define h(a: big) -> big = a\n"),
    ("OldInt", "define h(i: int) -> int = i\n"),
    ("OldToBig", "define h(i: i64) -> integer = to_big(i)\n"),
    ("OldBigOf", "define h(t: text) -> integer = big_of(t)\n"),
    ("OldToInt", "define h(a: integer) -> i64 = to_int(a)\n"),
    ("OldFitsInt", "define h(a: integer) -> bool = fits_int(a)\n"),
    ("OldToText", "define h(a: integer) -> text = to_text(a)\n"),
    ("IntegerTaken", "define integer(t: text) -> text = t\n"),
    ("SizedTaken", "define i64(a: integer) -> integer = a\n"),
];

// ---- docs/reqs/doubles.req.md

fn double_expr(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("I", []) => "f64(i)".to_string(),
        ("J", []) => "f64(j)".to_string(),
        ("G", []) => "f64(g)".to_string(),
        ("H", []) => "f64(h)".to_string(),
        // A written Integer, and that number and a half, each handed to f64.
        ("Whole", [v]) => format!("f64({})", within(v, 0, 20)?),
        ("Half", [v]) => format!("f64({}.5)", within(v, 0, 20)?),
        ("One", [u, a]) => {
            let inner = double_expr(a)?;
            match bare(u)? {
                "Negated" => format!("(-{inner})"),
                "Size" => format!("abs({inner})"),
                "Root" => format!("sqrt({inner})"),
                "Through" => format!("f64(f32({inner}))"),
                _ => return wrong(u),
            }
        }
        ("Two", [o, a, b]) => {
            let (left, right) = (double_expr(a)?, double_expr(b)?);
            match bare(o)? {
                "Plus" => format!("({left} + {right})"),
                "Minus" => format!("({left} - {right})"),
                "Times" => format!("({left} * {right})"),
                "Over" => format!("({left} / {right})"),
                "Least" => format!("min({left}, {right})"),
                "Most" => format!("max({left}, {right})"),
                _ => return wrong(o),
            }
        }
        _ => return wrong(j),
    })
}

/// Halfway from the largest f32 to the power of two that would follow it.
/// An f64 has a nearest f32 exactly when its size is below this.
const DOUBLE_PAST_SINGLE: &str = "340282356779733661637539395458142568448";

fn double_source(body: &Json) -> Maybe<String> {
    let (result, text) = match node(body)? {
        ("GiveDouble", [a]) => ("f64", double_expr(a)?),
        ("GiveSingle", [a]) => ("f32", format!("f32({})", double_expr(a)?)),
        ("GiveFits", [a]) => ("bool", format!("abs({}) < f64({DOUBLE_PAST_SINGLE})", double_expr(a)?)),
        ("GiveWhole", [r, a]) => {
            let rounding = match bare(r)? {
                "Floor" => "floor",
                "Ceil" => "ceil",
                "Trunc" => "trunc",
                "Round" => "round",
                _ => return wrong(r),
            };
            ("integer", format!("{rounding}({})", double_expr(a)?))
        }
        ("GiveCompared", [c, a, b]) => ("bool", format!("{} {} {}", double_expr(a)?, comparison(c)?, double_expr(b)?)),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(i: i64, j: i64, g: f32, h: f32) -> {result}\n  = {text}\n"))
}

/// An f32 given by the three parts of its bits: the sign, the eight bits
/// after it and the last 23.
fn double_single(j: &Json) -> Maybe<Value> {
    let ("Parts", [negative, exponent, fraction]) = node(j)? else { return wrong(j) };
    let Some(negative) = negative.as_bool() else { return wrong(j) };
    let bits = ((negative as i64) << 31) | (within(exponent, 0, 254)? << 23) | within(fraction, 0, 8388607)?;
    Ok(Value::F32(f32::from_bits(bits as u32)))
}

/// An i64 as it crosses the wire: a number, or its digits in a text. An
/// Integer that 64 bits do not hold breaks the term.
fn double_sized(j: &Json) -> Maybe<Value> {
    match whole_json(j)?.small() {
        Some(n) => Ok(Value::int(n)),
        None => Err(No::Outside),
    }
}

fn double_outcome(body: &Json, i: &Json, j: &Json, g: &Json, h: &Json) -> Maybe<Json> {
    let source = double_source(body)?;
    let args = [double_sized(i)?, double_sized(j)?, double_single(g)?, double_single(h)?];
    Ok(match run(&source, "f", &args) {
        Ran::Fault => json!({ "Fault": [] }),
        // An f64 is answered by its bits, as the first 32 and the last 32.
        Ran::Gives(Value::F64(x)) => json!({ "Gives": [{ "Double": [x.to_bits() >> 32, x.to_bits() & 0xffff_ffff] }] }),
        Ran::Gives(Value::F32(x)) => json!({ "Gives": [{ "Float": [x.to_bits()] }] }),
        // An Integer of any size: a number, or its digits in a text.
        Ran::Gives(n @ Value::Int(_)) => json!({ "Gives": [{ "Number": [to_json(&n)] }] }),
        Ran::Gives(Value::Bool(b)) => json!({ "Gives": [{ "Truth": [b] }] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

const DOUBLE_TRIALS: [(&str, &str); 63] = [
    ("Arithmetic", "define h(a: f64, b: f64) -> f64 = a + b - a * b / a\n"),
    ("Compared", "define h(a: f64, b: f64) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b\n"),
    ("MinusInFront", "define h(a: f64) -> f64 = -a\n"),
    ("FromSized", "define h(i: i64) -> f64 = f64(i)\n"),
    ("FromInteger", "define h(n: integer) -> f64 = f64(n)\n"),
    ("FromSingle", "define h(x: f32) -> f64 = f64(x)\n"),
    ("FromReal", "define h(x: real) -> f64 = f64(x)\n"),
    ("FromDouble", "define h(a: f64) -> f64 = f64(a)\n"),
    ("FromText", "define h(t: text) -> f64 = f64(t)\n"),
    ("FromNumbers", "define h() -> f64 = f64(1.5) + f64(2)\n"),
    ("FromSingleTerm", "term Force: f32, 0.0..9.0\ndefine h(x: Force) -> f64 = f64(x)\n"),
    ("BackToSingle", "define h(a: f64) -> f32 = f32(a) + 1.0\n"),
    ("SingleFromSingle", "define h(x: f32) -> f32 = f32(x)\n"),
    ("AsksWhetherItFits", "define h(a: f64) -> bool = abs(a) < f64(340282356779733661637539395458142568448)\n"),
    ("AbsMinMaxRoot", "define h(a: f64, b: f64) -> f64 = abs(min(a, max(a, sqrt(b))))\n"),
    ("RootOfSingle", "define h(x: f32) -> f32 = sqrt(x)\n"),
    ("Roundings", "define h(a: f64) -> integer = floor(a) + ceil(a) + trunc(a) + round(a)\n"),
    ("RoundedToSized", "define h(a: f64) -> i64 = i64(floor(a))\n"),
    ("WrittenOut", "define h(a: f64) -> text = text(a)\n"),
    ("PlainTerm", "term Ratio: f64\ndefine h(r: Ratio) -> f64 = r * r\n"),
    ("RangedTerm", "term Ratio: f64, 0.0..1.5\ndefine h(r: Ratio) -> f64 = r + f64(1)\n"),
    ("RangeOfIntegers", "term Ratio: f64, 0..1\ndefine h(r: Ratio) -> f64 = r\n"),
    ("InRequirement", "requirement h(a: f64) -> f64 = a\n"),
    ("InList", "define h(l: list of f64) -> f64 = at(l, 0) + at([f64(1)], 0)\n"),
    ("InCase", "term Pair: Both(a: f64, b: f64)\ndefine h(p: Pair) -> f64 = p.a * p.b\n"),
    ("NamedInPattern", "term Box: Holds(f64)\ndefine h(b: Box) -> f64 = match b | Holds(d) -> d\n"),
    ("WrittenAsDouble", "define h() -> f64 = 1.5\n"),
    ("WrittenIntegerAsDouble", "define h() -> f64 = 2\n"),
    ("SingleAsDouble", "define h(x: f32) -> f64 = x\n"),
    ("DoubleAsReal", "define h(a: f64) -> real = a\n"),
    ("BesideWritten", "define h(a: f64) -> f64 = a + 1.5\n"),
    ("BesideWrittenInteger", "define h(a: f64) -> f64 = a * 2\n"),
    ("BesideSingle", "define h(a: f64, x: f32) -> f64 = a + x\n"),
    ("BesideInteger", "define h(a: f64, n: integer) -> real = a + n\n"),
    ("BesideSized", "define h(a: f64, i: i64) -> real = a + i\n"),
    ("ComparedWithSingle", "define h(a: f64, x: f32) -> bool = a < x\n"),
    ("ComparedWithWritten", "define h(a: f64) -> bool = a < 0.0\n"),
    ("ComparedWithInteger", "define h(a: f64, n: integer) -> bool = a < n\n"),
    ("EqualToSingle", "define h(a: f64, x: f32) -> bool = a == x\n"),
    ("EqualToInteger", "define h(a: f64, n: integer) -> bool = a == n\n"),
    ("MinOfDoubleAndSingle", "define h(a: f64, x: f32) -> f64 = min(a, x)\n"),
    ("OwnOldName", "define to_f64(i: i64) -> f64 = f64(i)\ndefine h(i: i64) -> f64 = to_f64(i)\n"),
    ("BesideIntegerAsDouble", "define h(a: f64, n: integer) -> f64 = a + n\n"),
    ("BesideSizedAsDouble", "define h(a: f64, i: i64) -> f64 = a + i\n"),
    ("BesideLongWritten", "define h(a: f64) -> f64 = a + 9007199254740993\n"),
    ("BesideSingleAsSingle", "define h(a: f64, x: f32) -> f32 = a + x\n"),
    ("LongWrittenAsDouble", "define h() -> f64 = 9007199254740993\n"),
    ("DoubleAsSingle", "define h(a: f64) -> f32 = a\n"),
    ("SizedAsDouble", "define h(i: i64) -> f64 = i\n"),
    ("IntegerAsDouble", "define h(n: integer) -> f64 = n\n"),
    ("RealAsDouble", "define h(x: real) -> f64 = x\n"),
    ("RootOfIntegerAsDouble", "define h(n: integer) -> f64 = sqrt(n)\n"),
    ("RootAsSingle", "define h(a: f64) -> f32 = sqrt(a)\n"),
    ("EqualToReal", "define h(a: f64, x: real) -> bool = a == x\n"),
    ("Remainder", "define h(a: f64, b: f64) -> f64 = a rem b\n"),
    ("RoundedAsSized", "define h(a: f64) -> i64 = floor(a)\n"),
    ("SizedOverDouble", "define h(a: f64) -> i64 = i64(a)\n"),
    ("MakeFromBool", "define h(c: bool) -> f64 = f64(c)\n"),
    ("MakeFromTwo", "define h(i: i64) -> f64 = f64(i, i)\n"),
    ("RealInPattern", "term Box: Holds(f64)\ndefine h(b: Box) -> integer = match b | Holds(1.5) -> 1 | else -> 2\n"),
    ("IntegerInPattern", "term Box: Holds(f64)\ndefine h(b: Box) -> integer = match b | Holds(1) -> 1 | else -> 2\n"),
    ("OldName", "define h(i: i64) -> f64 = to_f64(i)\n"),
    ("TypeTaken", "define f64(i: i64) -> i64 = i\n"),
];

// ---- docs/reqs/numbers.req.md
//
// A spec of two numbers, as a tree. It is written out here, the numbers a
// question names are made into values of the two parameters' types, and
// the real tokenizer, parser, checker and evaluator do the rest.

const KINDS: [(&str, Num); 14] = [
    ("Number", Num::Number),
    ("Integer", Num::Integer),
    ("Natural", Num::Natural),
    ("Real", Num::Real),
    ("I8", Num::I8),
    ("I16", Num::I16),
    ("I32", Num::I32),
    ("I64", Num::I64),
    ("U8", Num::U8),
    ("U16", Num::U16),
    ("U32", Num::U32),
    ("U64", Num::U64),
    ("F32", Num::F32),
    ("F64", Num::F64),
];

fn number_kind(j: &Json) -> Maybe<Num> {
    let name = bare(j)?;
    match KINDS.iter().find(|(case, _)| *case == name) {
        Some((_, k)) => Ok(*k),
        None => wrong(j),
    }
}

/// One of a few fixed words, by the name of its case.
fn word<'a>(j: &Json, words: &[(&str, &'a str)]) -> Maybe<&'a str> {
    let name = bare(j)?;
    match words.iter().find(|(case, _)| *case == name) {
        Some((_, text)) => Ok(text),
        None => wrong(j),
    }
}

const NUMBER_OPERATORS: [(&str, &str); 8] = [
    ("Plus", "+"),
    ("Minus", "-"),
    ("Times", "*"),
    ("Over", "/"),
    ("Div", "div"),
    ("Mod", "mod"),
    ("Quot", "quot"),
    ("Rem", "rem"),
];

const ROUNDINGS: [(&str, &str); 4] = [("Floor", "floor"), ("Ceil", "ceil"), ("Trunc", "trunc"), ("Round", "round")];

const COMPARISONS: [(&str, &str); 6] =
    [("Equal", "=="), ("Unequal", "!="), ("Less", "<"), ("AtMost", "<="), ("More", ">"), ("AtLeast", ">=")];

fn number_written(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Count", [n]) => within(n, 0, 300)?.to_string(),
        ("Long", []) => "16777217".to_string(),
        ("Huge", []) => "9007199254740993".to_string(),
        ("Fraction", [n, digits]) => format!("{}.{}", within(n, 0, 300)?, spelled(digits, 1, 3, "5012")?),
        ("Midway", []) => "1.0000000596046447753906251".to_string(),
        _ => return wrong(j),
    })
}

fn number_leaf(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("A", []) => "a".to_string(),
        ("B", []) => "b".to_string(),
        ("Lit", [written]) => number_written(written)?,
        _ => return wrong(j),
    })
}

/// A part or an expression: the two have the same five shapes, under
/// different names, over leaves and over parts.
fn number_step(j: &Json, names: [&str; 5], inner: fn(&Json) -> Maybe<String>) -> Maybe<String> {
    let (name, values) = node(j)?;
    let Some(shape) = names.iter().position(|n| *n == name) else { return wrong(j) };
    Ok(match (shape, values) {
        (0, [x]) => inner(x)?,
        (1, [x]) => format!("(-{})", inner(x)?),
        (2, [operator, l, r]) => format!("({} {} {})", inner(l)?, word(operator, &NUMBER_OPERATORS)?, inner(r)?),
        (3, [rounding, x]) => format!("{}({})", word(rounding, &ROUNDINGS)?, inner(x)?),
        (4, [kind, x]) => format!("{}({})", number_kind(kind)?.name(), inner(x)?),
        _ => return wrong(j),
    })
}

fn number_part(j: &Json) -> Maybe<String> {
    number_step(j, ["Just", "Opposite", "Op", "Whole", "To"], number_leaf)
}

fn number_expr(j: &Json) -> Maybe<String> {
    number_step(j, ["Only", "Negated", "Two", "Rounded", "As"], number_part)
}

fn number_source(body: &Json, a: &Json, b: &Json) -> Maybe<String> {
    let (result, text) = match node(body)? {
        ("Give", [e]) => ("number", number_expr(e)?),
        ("GiveAs", [kind, e]) => (number_kind(kind)?.name(), number_expr(e)?),
        ("Compare", [comparison, l, r]) => {
            ("bool", format!("{} {} {}", number_part(l)?, word(comparison, &COMPARISONS)?, number_part(r)?))
        }
        _ => return wrong(body),
    };
    Ok(format!("requirement f(a: {}, b: {}) -> {result}\n  = {text}\n", number_kind(a)?.name(), number_kind(b)?.name()))
}

fn two_to(power: i64) -> Int {
    Int::Small(1).shifted(power as u64)
}

fn number_centre(j: &Json) -> Maybe<Int> {
    Ok(match node(j)? {
        ("Nought", []) => Int::Small(0),
        ("Limit53", []) => two_to(53),
        ("Limit24", []) => two_to(24),
        ("Low", [kind]) => number_kind(kind)?.ends().map_or(Int::Small(0), |(low, _)| low),
        ("High", [kind]) => number_kind(kind)?.ends().map_or(Int::Small(0), |(_, high)| high),
        _ => return wrong(j),
    })
}

/// The value of a type that a number comes to: rounded down and brought
/// inside the type for an Integer, the nearest for a Real. A Number is
/// handed a ratio as a Real and anything else as an Integer.
fn number_given(j: &Json, k: Num) -> Maybe<Value> {
    // The number as one Integer over another.
    let (top, bottom, ratio) = match node(j)? {
        ("Beside", [centre, step]) => (number_centre(centre)?.add(&Int::Small(within(step, -2, 2)?)), Int::Small(1), false),
        ("Ratio", [top, bottom]) => (Int::Small(within(top, -4096, 4096)?), Int::Small(within(bottom, 1, 10)?), true),
        ("Power", [power]) => (two_to(within(power, 0, 130)?), Int::Small(1), false),
        _ => return wrong(j),
    };
    if k.is_real() || (k == Num::Number && ratio) {
        let d = crate::num::quotient(&top, &bottom);
        return Ok(match k {
            Num::F32 => Value::F32((d as f32).clamp(f32::MIN, f32::MAX)),
            Num::F64 => Value::F64(d),
            _ => Value::Real(d),
        });
    }
    let Some((down, _)) = top.div_mod(&bottom) else { return wrong(j) };
    let (low, high) = match k.ends() {
        Some((low, high)) => (Some(low), Some(high)),
        None => ((k == Num::Natural).then_some(Int::Small(0)), None),
    };
    let down = match low {
        Some(low) if down < low => low,
        _ => down,
    };
    Ok(Value::Int(match high {
        Some(high) if down > high => high,
        _ => down,
    }))
}

/// A Real as the numbers file is given one: the Real it is equal to, in 64 bits.
fn real_json(d: f64) -> Json {
    to_json(&Value::F64(d))
}

fn number_outcome(body: &Json, a: &Json, b: &Json, x: &Json, y: &Json) -> Maybe<Json> {
    let source = number_source(body, a, b)?;
    let args = [number_given(x, number_kind(a)?)?, number_given(y, number_kind(b)?)?];
    let value = match run(&source, "f", &args) {
        Ran::Refused => return Ok(json!({ "Refused": [] })),
        Ran::Fault => return Ok(json!({ "Fault": [] })),
        Ran::Rejected => return Err(No::Wrong(format!("the tool turned the arguments away for:\n{source}"))),
        Ran::Gives(Value::Int(n)) => json!({ "AnInteger": [n.to_string()] }),
        Ran::Gives(Value::Real(d) | Value::F64(d)) => json!({ "AReal": [real_json(d)] }),
        Ran::Gives(Value::F32(x)) => json!({ "AReal": [real_json(x as f64)] }),
        Ran::Gives(Value::Bool(b)) => json!({ "Truth": [b] }),
        Ran::Gives(v) => return Err(No::Wrong(format!("the tool gave {v}, which is not a number"))),
    };
    Ok(json!({ "Gives": [value] }))
}

/// Whether a type lets a number in, when it is handed over as the Integer
/// or the Real it is.
fn number_admitted(kind: &Json, offer: &Json) -> Maybe<Json> {
    let k = number_kind(kind)?;
    let ratio = |top: &Json, bottom: &Json| -> Maybe<f64> { Ok(within(top, -4096, 4096)? as f64 / within(bottom, 1, 10)? as f64) };
    let offered = match node(offer)? {
        ("Exactly", [n]) => Value::int(within(n, -300, 300)?),
        ("Edge", [centre, step]) => Value::Int(number_centre(centre)?.add(&Int::Small(within(step, -2, 2)?))),
        ("TwoTo", [power]) => Value::Int(two_to(within(power, 0, 130)?)),
        ("Share", [top, bottom]) => Value::Real(ratio(top, bottom)?),
        ("RealTwoTo", [power]) => Value::Real(crate::num::quotient(&two_to(within(power, 0, 130)?), &Int::Small(1))),
        _ => return wrong(offer),
    };
    // A Real arrives at a sized type as a number of that type's own bits,
    // which it can only do when those bits hold it.
    let arrived = match (k, &offered) {
        (Num::F32, Value::Real(d)) if k.holds_real(*d) => Value::F32(*d as f32),
        (Num::F32, Value::Real(_)) => return Ok(json!(false)),
        (Num::F64, Value::Real(d)) => Value::F64(*d),
        _ => offered,
    };
    let source = format!("requirement f(a: {k}) -> {k}\n  = a\n");
    Ok(match run(&source, "f", &[arrived]) {
        Ran::Gives(_) => json!(true),
        Ran::Rejected => json!(false),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

const NUMBER_TRIALS: [(&str, &str); 72] = [
    ("PlainTypes", "define h(a: number, b: integer, c: natural, d: real) -> number = a + b + c + d\n"),
    ("SignedTypes", "define h(a: i8, b: i16, c: i32, d: i64) -> i64 = a + b + c + d\n"),
    ("UnsignedTypes", "define h(a: u8, b: u16, c: u32, d: u64) -> u64 = a + b + c + d\n"),
    ("RealTypes", "define h(a: f32, b: f64) -> f64 = a * b\n"),
    ("RangedInteger", "term Index: integer, 0..90\ndefine h(i: Index) -> integer = i + 1\n"),
    ("RangedNatural", "term Count: natural, 1..12\ndefine h(c: Count) -> natural = c * 2\n"),
    ("RangedReal", "term Pixels: real, -4096..4096\ndefine h(p: Pixels) -> real = p * p\n"),
    ("RangedRealWithPoints", "term Share: real, 0.0..1.5\ndefine h(s: Share) -> real = s + s\n"),
    ("RangedSized", "term Level: u8, 0..200\ndefine h(l: Level) -> u8 = l\n"),
    ("RangedSingle", "term Force: f32, 0..4.5\ndefine h(x: Force) -> f32 = x\n"),
    ("LongRange", "term Count: integer, 0..99999999999999999999\ndefine h(c: Count) -> integer = c\n"),
    ("LongNumber", "define h() -> integer = 340282366920938463463374607431768211456\n"),
    ("WrittenAsSized", "define h() -> u8 = 200\n"),
    ("WrittenAsSingle", "define h() -> f32 = 0.1\n"),
    ("WrittenCountAsSingle", "define h() -> f32 = 4\n"),
    ("CountAsReal", "define h(n: integer) -> real = n\n"),
    ("SingleBesideCount", "define h(distance: f32) -> bool = distance <= 4\n"),
    ("NaturalLess", "define h(a: natural, b: natural) -> integer = a - b\n"),
    ("NaturalLessAsNatural", "define h(a: natural, b: natural) -> natural = a - b\n"),
    ("MinusOneAsNatural", "define h() -> natural = -1\n"),
    ("SizedMeet", "define h(a: i32, b: i64) -> i64 = a + b\n"),
    ("RealsMeet", "define h(a: f32, b: f64) -> f64 = a * b\n"),
    ("SignsMeet", "define h(a: i64, b: u64) -> integer = a + b\n"),
    ("SingleTimesCount", "define h(speed: f32, count: integer) -> real = speed * count\n"),
    ("NarrowedAgain", "define h(speed: f32, count: integer) -> f32 = f32(speed * count)\n"),
    ("FourWords", "define h(a: integer, b: integer) -> integer = a div b + a mod b + a quot b + a rem b\n"),
    ("WordsBind", "define h(a: integer, b: integer) -> integer = a + b div 2 * 3 mod 5\n"),
    ("TrueQuotient", "define h(a: integer, b: integer) -> number = a / b\n"),
    ("QuotientAsPosition", "define h(l: list of integer, n: natural) -> integer = at(l, n / 2)\n"),
    ("FloorOfQuotient", "define h(low: integer, high: integer) -> integer = floor((low + high) / 2)\n"),
    ("FourRoundings", "define h(x: real) -> integer = floor(x) + ceil(x) + trunc(x) + round(x)\n"),
    ("OrderOfIntegerAndReal", "define h(n: integer, x: real) -> bool = n < x or x <= n or n > x or x >= n\n"),
    ("EqualSingles", "define h(a: f32, b: f32) -> bool = a == b or a != b\n"),
    ("EqualSizedReals", "define h(a: f32, b: f64) -> bool = a == b\n"),
    ("EqualIntegerAndSized", "define h(a: integer, b: u8) -> bool = a == b\n"),
    ("EqualNumber", "define h(a: number) -> bool = a == 3\n"),
    ("IntegerInPattern", "term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(0) -> 1 | else -> 2\n"),
    ("LongInPattern", "term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(99999999999999999999) -> 1 | else -> 2\n"),
    ("OldInt", "define h(a: int) -> int = a\n"),
    ("OldBig", "define h(a: big) -> big = a\n"),
    ("OldBigint", "define h(a: bigint) -> bigint = a\n"),
    ("NarrowUnwritten", "define h(a: i64) -> i32 = a\n"),
    ("IntegerAsSized", "define h(a: integer) -> i64 = a\n"),
    ("NumberAsSized", "define h(a: number) -> u8 = a\n"),
    ("DoubleAsSingle", "define h(a: f64) -> f32 = a\n"),
    ("RealAsDouble", "define h(x: real) -> f64 = x\n"),
    ("SingleTimesCountAsSingle", "define h(speed: f32, count: integer) -> f32 = speed * count\n"),
    ("UnsignedAsSigned", "define h(a: u8) -> i16 = a\n"),
    ("SignsMeetAsSized", "define h(a: i64, b: u64) -> i64 = a + b\n"),
    ("RealAsInteger", "define h(x: real) -> integer = x\n"),
    ("RealAsPosition", "define h(l: list of integer, x: real) -> integer = at(l, x)\n"),
    ("WrittenRealAsInteger", "define h() -> integer = 7.0\n"),
    ("TooLargeForSized", "define h() -> u8 = 300\n"),
    ("FractionAsSized", "define h() -> i32 = 1.5\n"),
    ("EqualReals", "define h(x: real, y: real) -> bool = x == y\n"),
    ("UnequalReals", "define h(x: real, y: real) -> bool = x != y\n"),
    ("EqualRealAndCount", "define h(x: real) -> bool = x == 3\n"),
    ("EqualIntegerAndWrittenReal", "define h(n: integer) -> bool = n == 3.0\n"),
    ("EqualRoots", "define h(x: real) -> bool = sqrt(x) * sqrt(x) == x\n"),
    ("WordOnReals", "define h(x: real, y: real) -> real = x div y\n"),
    ("WordOnSingles", "define h(x: f32, y: f32) -> f32 = x mod y\n"),
    ("PercentSign", "define h(a: integer, b: integer) -> integer = a % b\n"),
    ("WordAsName", "define h(div: integer) -> integer = div\n"),
    ("WordAsDefinition", "define rem(a: integer) -> integer = a\n"),
    ("TypeAsName", "define h(real: integer) -> integer = real\n"),
    ("TypeAsDefinition", "define natural(a: integer) -> integer = a\n"),
    ("RoundAsDefinition", "define round(a: integer) -> integer = a\n"),
    ("RangeOutsideSized", "term Level: u8, 0..300\ndefine h(l: Level) -> u8 = l\n"),
    ("RangeBelowNatural", "term Count: natural, -1..5\ndefine h(c: Count) -> natural = c\n"),
    ("RangeOfFractionsOnInteger", "term Index: integer, 0.5..2\ndefine h(i: Index) -> integer = i\n"),
    ("RealInPattern", "term Box: Holds(real)\ndefine h(b: Box) -> integer = match b | Holds(1.5) -> 1 | else -> 2\n"),
    ("TooLargeInPattern", "term Box: Holds(u8)\ndefine h(b: Box) -> integer = match b | Holds(300) -> 1 | else -> 2\n"),
];

// ---- docs/reqs/conversions.req.md

const SAMPLES: [(&str, &str); 17] = [
    ("OneAndHalf", "1.5"),
    ("Tenth", "0.1"),
    ("Five", "5.0"),
    ("TrailingZero", "4.50"),
    ("LongTenth", "0.1000000000000000055511151231257827"),
    ("TenthAndFifth", "(0.1 + 0.2)"),
    ("Third", "(1 / 3)"),
    ("BelowZero", "(-2.5)"),
    ("ZeroBelowZero", "(-0.0)"),
    ("VeryLarge", "100000000000000000000000.0"),
    ("VerySmall", "0.000001"),
    ("NarrowTenth", "f32(0.1)"),
    ("NarrowTenthWidened", "f64(f32(0.1))"),
    ("NarrowThird", "(f32(1) / f32(3))"),
    ("ExactQuotient", "(6 / 2)"),
    ("InexactQuotient", "(7 / 2)"),
    ("WholeReal", "(2.0 * 3)"),
];

fn conversion_int(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("N", []) => "n".to_string(),
        ("SingleBits", [x]) => format!("bits({})", conversion_single(x)?),
        ("DoubleBits", [d]) => format!("bits({})", conversion_double(d)?),
        _ => return wrong(j),
    })
}

fn conversion_single(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("X", []) => "x".to_string(),
        ("SingleFrom", [n]) => format!("f32_from_bits({})", conversion_int(n)?),
        ("Narrowed", [d]) => format!("f32({})", conversion_double(d)?),
        _ => return wrong(j),
    })
}

fn conversion_double(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("D", []) => "d".to_string(),
        ("DoubleFrom", [n]) => format!("f64_from_bits({})", conversion_int(n)?),
        ("Widened", [x]) => format!("f64({})", conversion_single(x)?),
        _ => return wrong(j),
    })
}

fn conversion_source(body: &Json) -> Maybe<String> {
    const MIDWAY: &str = "1.0000000596046447753906251";
    let (result, text) = match node(body)? {
        ("WriteInteger", []) => ("text", "text(n)".to_string()),
        ("WriteSample", [sample]) => ("text", format!("text({})", word(sample, &SAMPLES)?)),
        ("ReadInteger", []) => ("integer", "integer(t)".to_string()),
        ("ReadReal", []) => ("real", "real(t)".to_string()),
        ("ReadSingle", []) => ("f32", "f32(t)".to_string()),
        ("ReadDouble", []) => ("f64", "f64(t)".to_string()),
        ("WriteAndRead", []) => ("integer", "integer(text(n))".to_string()),
        ("MidwayAtOnce", []) => ("f32", format!("f32(\"{MIDWAY}\")")),
        ("MidwayInTwo", []) => ("f32", format!("f32(real(\"{MIDWAY}\"))")),
        ("GiveInteger", [n]) => ("integer", conversion_int(n)?),
        ("GiveSingle", [x]) => ("f32", conversion_single(x)?),
        ("GiveDouble", [d]) => ("f64", conversion_double(d)?),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(n: integer, x: f32, d: f64, t: text) -> {result}\n  = {text}\n"))
}

/// An Integer as it crosses the wire: a number, or its digits in a text.
fn whole_json(j: &Json) -> Maybe<Int> {
    match crate::wire::from_json(&Base::INTEGER, &Cases::default(), j) {
        Ok(Value::Int(n)) => Ok(n),
        _ => wrong(j),
    }
}

/// An f64 as it crosses the wire. An infinity or not-a-number breaks every term.
fn double(j: &Json) -> Maybe<f64> {
    let d = f64::from_bits(wire_bits(j, "f64", 16)?);
    if d.is_finite() { Ok(d) } else { Err(No::Outside) }
}

fn conversion_outcome(body: &Json, n: &Json, x: &Json, d: &Json, t: &Json) -> Maybe<Json> {
    let source = conversion_source(body)?;
    // The Integer as it is, or as the bits of a number: its sign, exponent and fraction.
    let packed = |sign: &Json, exponent: (&Json, i64), fraction: (&Json, i64), bits: u64| -> Maybe<Int> {
        let (sign, exponent, last) = (within(sign, 0, 1)?, within(exponent.0, 0, exponent.1)?, within(fraction.0, 0, fraction.1)?);
        Ok(Int::from_u64(((sign as u64) << (bits - 1)) | ((exponent as u64) << fraction.1.count_ones()) | last as u64))
    };
    let n = match node(n)? {
        ("Plain", [n]) => whole_json(n)?,
        ("Packed", [sign, exponent, fraction]) => packed(sign, (exponent, 255), (fraction, 8388607), 32)?,
        ("Stacked", [sign, exponent, fraction]) => packed(sign, (exponent, 2047), (fraction, 4503599627370495), 64)?,
        _ => return wrong(n),
    };
    let args = [Value::Int(n), Value::F32(single(x)?), Value::F64(double(d)?), Value::Text(letters(t, 7, "1.-05 29")?.to_string())];
    let value = match run(&source, "f", &args) {
        Ran::Fault => return Ok(json!({ "Fault": [] })),
        Ran::Gives(Value::Text(s)) => json!({ "Wording": [s] }),
        Ran::Gives(Value::Int(n)) => json!({ "AnInteger": [n.to_string()] }),
        Ran::Gives(v @ Value::F32(_)) => json!({ "In32": [to_json(&v)] }),
        // A plain Real is given in 64 bits.
        Ran::Gives(Value::F64(d) | Value::Real(d)) => json!({ "In64": [real_json(d)] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    };
    Ok(json!({ "Gives": [value] }))
}

const CONVERSION_TRIALS: [(&str, &str); 53] = [
    ("TextOfInteger", "define h(n: integer) -> text = text(n)\n"),
    ("TextOfSized", "define h(n: u8) -> text = text(n)\n"),
    ("TextOfReal", "define h(x: real) -> text = text(x)\n"),
    ("TextOfSingle", "define h(x: f32) -> text = text(x)\n"),
    ("TextOfNumber", "define h(x: number) -> text = text(x)\n"),
    ("IntegerFromText", "define h(t: text) -> integer = integer(t) + integer(\"12\")\n"),
    ("RealFromText", "define h(t: text) -> real = real(t) + real(\"1.5\")\n"),
    ("SingleFromText", "define h(t: text) -> f32 = f32(t)\n"),
    ("DoubleFromText", "define h(t: text) -> f64 = f64(t)\n"),
    ("SizedFromIntegerFromText", "define h(t: text) -> u8 = u8(integer(t))\n"),
    ("BitsOfSingle", "define h(x: f32) -> integer = bits(x)\n"),
    ("BitsOfDouble", "define h(x: f64) -> integer = bits(x)\n"),
    ("BitsAsNatural", "define h(x: f64) -> natural = bits(x)\n"),
    ("BitsOfWrittenSingle", "define h() -> integer = bits(f32(1.5))\n"),
    ("SingleFromBits", "define h(n: integer) -> f32 = f32_from_bits(n)\n"),
    ("DoubleFromBits", "define h(n: integer) -> f64 = f64_from_bits(n)\n"),
    ("FromSizedBits", "define h(n: u32) -> f32 = f32_from_bits(n)\n"),
    ("FromWrittenBits", "define h() -> f32 = f32_from_bits(1065353216)\n"),
    ("FromNumberBits", "define h(n: number) -> f64 = f64_from_bits(n)\n"),
    ("NextAbove", "define h(x: f32) -> f32 = f32_from_bits(bits(x) + 1)\n"),
    ("FitsByComparison", "define h(x: real) -> bool = abs(x) < 340282356779733661637539395458142568448\n"),
    ("FitsIntegerByComparison", "define h(n: integer) -> bool = -9223372036854775808 <= n and n <= 9223372036854775807\n"),
    ("OwnToText", "define to_text(n: integer) -> text = text(n)\n"),
    ("TextOfText", "define h(t: text) -> text = text(t)\n"),
    ("TextOfBool", "define h(c: bool) -> text = text(c)\n"),
    ("TextOfList", "define h(l: list of integer) -> text = text(l)\n"),
    ("TextOfTwo", "define h(n: integer) -> text = text(n, n)\n"),
    ("IntegerFromNumber", "define h(x: number) -> integer = integer(x)\n"),
    ("RealFromInteger", "define h(n: integer) -> real = real(n)\n"),
    ("NaturalFromText", "define h(t: text) -> natural = natural(t)\n"),
    ("NumberFromText", "define h(t: text) -> number = number(t)\n"),
    ("SizedFromText", "define h(t: text) -> u8 = u8(t)\n"),
    ("BitsOfReal", "define h(x: real) -> integer = bits(x)\n"),
    ("BitsOfInteger", "define h(n: integer) -> integer = bits(n)\n"),
    ("BitsOfNumber", "define h(x: number) -> integer = bits(x)\n"),
    ("BitsOfWrittenReal", "define h() -> integer = bits(1.5)\n"),
    ("BitsOfText", "define h(t: text) -> integer = bits(t)\n"),
    ("SingleFromRealBits", "define h(x: real) -> f32 = f32_from_bits(x)\n"),
    ("SingleFromSingle", "define h(x: f32) -> f32 = f32_from_bits(x)\n"),
    ("DoubleFromTextBits", "define h(t: text) -> f64 = f64_from_bits(t)\n"),
    ("OldToText", "define h(n: integer) -> text = to_text(n)\n"),
    ("OldToBig", "define h(n: i64) -> integer = to_big(n)\n"),
    ("OldBigOf", "define h(t: text) -> integer = big_of(t)\n"),
    ("OldToInt", "define h(n: integer) -> i64 = to_int(n)\n"),
    ("OldFitsInt", "define h(n: integer) -> bool = fits_int(n)\n"),
    ("OldToF64", "define h(x: f32) -> f64 = to_f64(x)\n"),
    ("OldToF32", "define h(x: f64) -> f32 = to_f32(x)\n"),
    ("OldF32Of", "define h(t: text) -> f32 = f32_of(t)\n"),
    ("OldFitsF32", "define h(x: f64) -> bool = fits_f32(x)\n"),
    ("OldBitsOf", "define h(x: f32) -> integer = bits_of(x)\n"),
    ("TextTaken", "define text(n: integer) -> integer = n\n"),
    ("BitsTaken", "define bits(x: f32) -> integer = 0\n"),
    ("FromBitsTaken", "define f64_from_bits(n: integer) -> integer = n\n"),
];

// ---- docs/reqs/tolerance.req.md

/// A number written out: a count, or a count and so many thousandths.
fn tolerance_written(j: &Json, names: [&str; 2], least: i64, least_parts: i64) -> Maybe<String> {
    let (name, values) = node(j)?;
    Ok(match (names.iter().position(|n| *n == name), values) {
        (Some(0), [n]) => within(n, least, 300)?.to_string(),
        (Some(1), [n, parts]) => format!("{}.{:03}", within(n, 0, 300)?, within(parts, least_parts, 999)?),
        _ => return wrong(j),
    })
}

/// `within 0.010`, or `within 10%`.
fn tolerance_stated(j: &Json) -> Maybe<String> {
    let amount = |w: &Json| tolerance_written(w, ["Count", "Fraction"], 1, 1);
    Ok(match node(j)? {
        ("Within", [w]) => format!("within {}", amount(w)?),
        ("Share", [w]) => format!("within {}%", amount(w)?),
        _ => return wrong(j),
    })
}

fn within_source(left: &Json, amount: &Json, right: &Json) -> Maybe<String> {
    const SIDES: [(&str, &str); 3] = [("A", "a"), ("B", "b"), ("N", "n")];
    Ok(format!(
        "requirement f(a: real, b: real, n: integer) -> bool\n  = {} {} of {}\n",
        word(left, &SIDES)?,
        tolerance_stated(amount)?,
        word(right, &SIDES)?
    ))
}

/// A Real from a thousand below zero to a thousand above.
fn close_reading(j: &Json) -> Maybe<f64> {
    let d = double(j)?;
    if (-1000.0..=1000.0).contains(&d) { Ok(d) } else { Err(No::Outside) }
}

fn within_outcome(left: &Json, amount: &Json, right: &Json, a: &Json, b: &Json, n: &Json) -> Maybe<Json> {
    let source = within_source(left, amount, right)?;
    let args = [Value::Real(close_reading(a)?), Value::Real(close_reading(b)?), Value::int(within(n, -1000, 1000)?)];
    Ok(match run(&source, "f", &args) {
        Ran::Gives(Value::Bool(b)) => json!(b),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

/// What follows the colon of a term: a type, and for a Real or a Number
/// perhaps a tolerance.
fn tolerance_how(j: &Json) -> Maybe<String> {
    let tolerance = |t: &Json| -> Maybe<String> {
        Ok(match node(t)? {
            ("Unstated", []) => String::new(),
            ("Tolerated", [stated]) => format!(", {}", tolerance_stated(stated)?),
            _ => return wrong(t),
        })
    };
    Ok(match node(j)? {
        ("AsInteger", []) => "integer".to_string(),
        ("AsSingle", []) => "f32".to_string(),
        ("AsDouble", []) => "f64".to_string(),
        ("AsReal", [t]) => format!("real{}", tolerance(t)?),
        ("AsNumber", [t]) => format!("number{}", tolerance(t)?),
        _ => return wrong(j),
    })
}

fn tolerance_source(shape: &Json) -> Maybe<String> {
    Ok(match node(shape)? {
        ("One", [how]) => format!("term First: {}\nrequirement f(x: First) -> First\n  = x\n", tolerance_how(how)?),
        ("Many", [how]) => {
            format!("term First: {}\nrequirement f(x: list of First) -> list of First\n  = x\n", tolerance_how(how)?)
        }
        ("Two", [first, second]) => format!(
            "term First: {}\nterm Second: {}\nterm Both: Pair(First, Second)\nrequirement f(x: Both) -> Both\n  = x\n",
            tolerance_how(first)?,
            tolerance_how(second)?
        ),
        _ => return wrong(shape),
    })
}

/// An answer as the numbers it holds, each the Integer or the Real it is.
fn tolerance_answer(j: &Json) -> Maybe<Value> {
    let number = |n: &Json| -> Maybe<Value> {
        Ok(match node(n)? {
            ("Whole", [n]) => Value::int(within(n, -1000, 1000)?),
            ("Part", [d]) => Value::Real(close_reading(d)?),
            _ => return wrong(n),
        })
    };
    Ok(match node(j)? {
        ("Single", [n]) => number(n)?,
        ("Several", [all]) => Value::List(Rc::new(items(all, 3)?.iter().map(number).collect::<Maybe<Vec<Value>>>()?)),
        ("Couple", [first, second]) => case_value("Pair", vec![number(first)?, number(second)?]),
        _ => return wrong(j),
    })
}

/// The question `shall match` asks of every reply and an example of its
/// two sides, put to the one piece of code that answers it.
fn tolerance_verdict(shape: &Json, right: &Json, given: &Json) -> Maybe<Json> {
    let source = tolerance_source(shape)?;
    let (right, given) = (tolerance_answer(right)?, tolerance_answer(given)?);
    let model = match parse_spec(&source).map_err(|d| vec![d]).and_then(|spec| crate::check::check(spec, &[])) {
        Ok(model) => model,
        Err(_) => return Err(No::Wrong(format!("the tool would not take this spec:\n{source}"))),
    };
    let Some(f) = model.find("f") else { return wrong(shape) };
    Ok(match crate::judge::judge(&f.ret, &model.cases, &right, &given) {
        crate::judge::Verdict::Misfit => json!({ "Misfit": [] }),
        crate::judge::Verdict::Unmatchable(_) => json!({ "Unmatchable": [] }),
        crate::judge::Verdict::Different => json!({ "Different": [] }),
        crate::judge::Verdict::Same => json!({ "Same": [] }),
    })
}

fn tolerance_example_source(tolerance: &Json, argument: &Json, expected: &Json) -> Maybe<String> {
    let stated = match node(tolerance)? {
        ("Unstated", []) => String::new(),
        ("Tolerated", [stated]) => format!(", {}", tolerance_stated(stated)?),
        _ => return wrong(tolerance),
    };
    let shown = |w: &Json| tolerance_written(w, ["Plain", "Point"], 0, 0);
    Ok(format!(
        "term Close: real{stated}\n\nrequirement third(x: real) -> Close\n  = x / 3\n\nexample third({}) = {}\n",
        shown(argument)?,
        shown(expected)?
    ))
}

/// Whether the one example of a spec holds, as `shall hold` asks.
fn tolerance_example(tolerance: &Json, argument: &Json, expected: &Json) -> Maybe<Json> {
    let source = tolerance_example_source(tolerance, argument, expected)?;
    let model = match parse_spec(&source).map_err(|d| vec![d]).and_then(|spec| crate::check::check(spec, &[])) {
        Ok(model) => model,
        Err(_) => return Err(No::Wrong(format!("the tool would not take this spec:\n{source}"))),
    };
    let [example] = model.examples.as_slice() else { return wrong(tolerance) };
    Ok(match crate::example_holds(&Interp::new(&model), &model, example) {
        Ok(()) => json!({ "Passes": [] }),
        Err(_) => json!({ "Fails": [] }),
    })
}

const TOLERANCE_TRIALS: [(&str, &str); 40] = [
    ("Amount", "term T: real, within 0.01\n"),
    ("AmountAfterRange", "term T: real, 0..200, within 0.01\n"),
    ("PerCent", "term T: real, within 0.1%\n"),
    ("WholeAmount", "term T: real, within 5\n"),
    ("LargePerCent", "term T: real, within 150%\n"),
    ("OnNumber", "term T: number, within 0.01\n"),
    ("InList", "term T: real, within 0.01\ndefine h(x: list of T) -> list of T = x\n"),
    ("NoToleranceOnResult", "requirement half(x: real) -> real = x / 2\n"),
    ("CloseReals", "define h(a: real, b: real) -> bool = a within 0.01 of b\n"),
    ("CloseByShare", "define h(a: real, b: real) -> bool = a within 0.1% of b\n"),
    ("CloseSized", "define h(a: f32, b: f64) -> bool = a within 0.5 of b\n"),
    ("CloseIntegers", "define h(a: integer, b: u8) -> bool = a within 2 of b\n"),
    ("CloseMixed", "define h(a: real, n: integer) -> bool = a within 0.5 of n\n"),
    ("CloseSums", "define h(a: real, b: real) -> bool = a + 1 within 0.01 of b * 2\n"),
    ("CloseTwice", "define h(a: real, b: real) -> bool = a within 1 of b and b within 5% of a\n"),
    ("CloseInProperty", "term T: real, 0..9, within 0.01\nrequirement half(x: T) -> T = x / 2\nproperty for all x: T: half(x) within 0.01 of x / 2\n"),
    ("OnInteger", "term T: integer, within 1\n"),
    ("OnNatural", "term T: natural, 0..9, within 1\n"),
    ("OnSized", "term T: u8, within 1\n"),
    ("OnSingle", "term T: f32, within 0.01\n"),
    ("OnText", "term T: text, within 1\n"),
    ("OnBool", "term T: bool, within 1\n"),
    ("ZeroAmount", "term T: real, within 0\n"),
    ("ZeroReal", "term T: real, within 0.0%\n"),
    ("NegativeAmount", "term T: real, within -0.01\n"),
    ("NamedAmount", "define e() -> real = 0.01\nterm T: real, within e\n"),
    ("SumAmount", "term T: real, within 1 / 100\n"),
    ("TwoTolerances", "term T: real, within 0.01, within 1%\n"),
    ("BeforeRange", "term T: real, within 0.01, 0..200\n"),
    ("OnParameter", "define h(x: real, within 0.01) -> bool = true\n"),
    ("OnResult", "define h(x: real) -> real, within 0.01 = x\n"),
    ("CloseToText", "define h(a: real, t: text) -> bool = a within 0.01 of t\n"),
    ("CloseByZero", "define h(a: real, b: real) -> bool = a within 0 of b\n"),
    ("CloseByNegative", "define h(a: real, b: real) -> bool = a within -1 of b\n"),
    ("CloseByName", "define h(a: real, b: real, e: real) -> bool = a within e of b\n"),
    ("CloseWithoutOf", "define h(a: real, b: real) -> bool = a within 0.01 b\n"),
    ("EqualWithTolerance", "term T: real, within 0.01\ndefine h(a: T, b: T) -> bool = a == b\n"),
    ("WordAsName", "define within(a: integer) -> integer = a\n"),
    ("WordAsParameter", "define h(within: integer) -> integer = within\n"),
    ("PerCentAlone", "define h() -> real = 5%\n"),
];

/// The requirements of the files above. None when the name is not one of theirs.
fn newer(requirement: &str, args: &[Json]) -> Option<Maybe<Json>> {
    let text = |source: Maybe<String>| source.map(|s| json!(s));
    let whether = |source: Maybe<String>| source.map(|s| json!(accepted(&s)));
    Some(match (requirement, args) {
        ("slice_source", [body]) => text(slice_source(body)),
        ("slice_outcome", [body, t, l, i, j]) => slice_outcome(body, t, l, i, j),
        ("slice_trial", [which]) => text(trial(&SLICE_TRIALS, which).map(String::from)),
        ("slice_accepted", [which]) => whether(trial(&SLICE_TRIALS, which).map(String::from)),

        ("guard_source", [condition, body]) => text(guard_source(condition, body)),
        ("guard_outcome", [condition, body, a, b]) => guard_outcome(condition, body, a, b),
        ("guard_trial", [which]) => text(trial(&GUARD_TRIALS, which).map(String::from)),
        ("guard_accepted", [which]) => whether(trial(&GUARD_TRIALS, which).map(String::from)),

        ("match_source", [branches, last]) => text(match_text(branches, last).map(|m| outline(&m))),
        ("match_outcome", [branches, last, n, s]) => {
            match_text(branches, last).and_then(|m| shape_outcome(&outline(&m), n, s))
        }
        ("let_source", [taken, last, body]) => text(let_text(taken, last, body).map(|l| outline(&l))),
        ("let_outcome", [taken, last, body, n, s]) => {
            let_text(taken, last, body).and_then(|l| shape_outcome(&outline(&l), n, s))
        }
        ("pattern_trial", [which]) => text(pattern_trial(which)),
        ("pattern_accepted", [which]) => whether(pattern_trial(which)),

        ("field_source", [body]) => text(field_source(body)),
        ("field_outcome", [body, given @ ..]) if given.len() == 5 => field_outcome(body, given),
        ("field_trial", [which]) => text(field_trial(which)),
        ("field_accepted", [which]) => whether(field_trial(which)),

        ("bits_source", [body]) => text(bits_source(body)),
        ("bits_outcome", [body, n, x]) => bits_outcome(body, n, x),
        ("bits_trial", [which]) => text(trial(&BITS_TRIALS, which).map(String::from)),
        ("bits_accepted", [which]) => whether(trial(&BITS_TRIALS, which).map(String::from)),

        ("big_source", [body]) => text(whole_source(body)),
        ("big_outcome", [body, x, y, i]) => whole_outcome(body, x, y, i),
        ("big_trial", [which]) => text(trial(&WHOLE_TRIALS, which).map(String::from)),
        ("big_accepted", [which]) => whether(trial(&WHOLE_TRIALS, which).map(String::from)),

        ("double_source", [body]) => text(double_source(body)),
        ("double_outcome", [body, i, j, g, h]) => double_outcome(body, i, j, g, h),
        ("double_trial", [which]) => text(trial(&DOUBLE_TRIALS, which).map(String::from)),
        ("double_accepted", [which]) => whether(trial(&DOUBLE_TRIALS, which).map(String::from)),

        ("number_source", [body, a, b]) => text(number_source(body, a, b)),
        ("number_outcome", [body, a, b, x, y]) => number_outcome(body, a, b, x, y),
        ("number_admitted", [kind, offer]) => number_admitted(kind, offer),
        ("number_trial", [which]) => text(trial(&NUMBER_TRIALS, which).map(String::from)),
        ("number_accepted", [which]) => whether(trial(&NUMBER_TRIALS, which).map(String::from)),

        ("conversion_source", [body]) => text(conversion_source(body)),
        ("conversion_outcome", [body, n, x, d, t]) => conversion_outcome(body, n, x, d, t),
        ("conversion_trial", [which]) => text(trial(&CONVERSION_TRIALS, which).map(String::from)),
        ("conversion_accepted", [which]) => whether(trial(&CONVERSION_TRIALS, which).map(String::from)),

        ("within_source", [left, amount, right]) => text(within_source(left, amount, right)),
        ("within_outcome", [left, amount, right, a, b, n]) => within_outcome(left, amount, right, a, b, n),
        ("tolerance_source", [shape]) => text(tolerance_source(shape)),
        ("tolerance_verdict", [shape, right, given]) => tolerance_verdict(shape, right, given),
        ("tolerance_example_source", [tolerance, argument, expected]) => {
            text(tolerance_example_source(tolerance, argument, expected))
        }
        ("tolerance_example", [tolerance, argument, expected]) => tolerance_example(tolerance, argument, expected),
        ("tolerance_trial", [which]) => text(trial(&TOLERANCE_TRIALS, which).map(String::from)),
        ("tolerance_accepted", [which]) => whether(trial(&TOLERANCE_TRIALS, which).map(String::from)),
        _ => return None,
    })
}

/// None when an argument breaks its term.
fn answer(requirement: &str, args: &[Json]) -> Result<Option<Json>, String> {
    if let ("written" | "parsed" | "type_of" | "value_of", [arg]) = (requirement, args) {
        return match expression(requirement, arg) {
            Ok(reply) => Ok(Some(reply)),
            Err(No::Outside) => Ok(None),
            Err(No::Wrong(why)) => Err(why),
        };
    }
    if let "source" | "countdown" | "climb" | "outcome" = requirement {
        return specs(requirement, args);
    }
    match newer(requirement, args) {
        Some(Ok(reply)) => return Ok(Some(reply)),
        Some(Err(No::Outside)) => return Ok(None),
        Some(Err(No::Wrong(why))) => return Err(why),
        None => {}
    }
    match (requirement, args) {
        ("line_text", [line]) => return line_text(line).map(|text| Some(json!(text))),
        // A page has at most twelve lines; a longer one breaks its term.
        ("reading", [page]) if page.as_array().is_some_and(|lines| lines.len() > 12) => return Ok(None),
        ("reading", [page]) => return reading(page).map(Some),
        _ => {}
    }
    if let ("spelling" | "real_value" | "f32_value", [written]) = (requirement, args) {
        return match written_value(requirement, written) {
            Ok(reply) => Ok(Some(reply)),
            Err(No::Outside) => Ok(None),
            Err(No::Wrong(why)) => Err(why),
        };
    }
    let texts: Option<Vec<&str>> = args.iter().map(|a| a.as_str()).collect();
    let texts = texts.ok_or("arguments that are not text")?;
    Ok(match (requirement, texts.as_slice()) {
        ("tokens", [source]) => is_source(source).then(|| tokens(source)),
        ("integer_value", [digits]) => is_digits(digits, 320).then(|| integer_value(digits)),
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
