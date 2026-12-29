//! `shall self`: answers the requirements in docs/reqs from the tool's own
//! code, over the same protocol any implementation uses, so that
//! `shall match docs/reqs/tokenizer.req.md -- shall self` checks the tool.

use crate::ast::{Base, Cases, Expr, Kind, Op, Value};
use crate::big::Big;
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
        // The expressions file has no bigs or f64s, so no tree of its gives one.
        Base::Any | Base::Case(_) | Base::Big | Base::F64 => json!({ "TAny": [] }),
    }
}

fn value_tree(v: &Value) -> Json {
    match v {
        Value::Int(n) => json!({ "VInt": [n] }),
        Value::F32(x) => json!({ "VF32": [float(*x)] }),
        Value::Text(s) => json!({ "VText": [s] }),
        Value::Bool(b) => json!({ "VBool": [b] }),
        Value::List(items) => json!({ "VList": [items.iter().map(value_tree).collect::<Vec<Json>>()] }),
        Value::Case(..) | Value::Big(_) | Value::F64(_) => json!({ "Unknown": [] }),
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
        "Lit" => p.first().and_then(|v| v.as_i64()).ok_or_else(bad)?.to_string(),
        "N" => "n".to_string(),
        "K" => "k".to_string(),
        "FuelLeft" => "fuel".to_string(),
        "Plus" => format!("({} + {})", int(0)?, int(1)?),
        "Minus" => format!("({} - {})", int(0)?, int(1)?),
        "Times" => format!("({} * {})", int(0)?, int(1)?),
        "Pick" => format!("(if {} then {} else {})", bool_text(p.first().ok_or_else(bad)?)?, int(1)?, int(2)?),
        "CallG" => format!("g({}, {}, w, fuel - 1)", int(0)?, shape(1)?),
        "WordLen" => format!("len(at(w, {}))", int(0)?),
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
        (Some(6), body) => format!("({body} + (match s | Dot -> 0))"),
        (_, body) => body,
    };
    let named = "let k = n in let l = s in let r = s in ";
    let (low, high) = (low.as_i64().ok_or_else(bad)?, high.as_i64().ok_or_else(bad)?);
    let letters = letters.as_str().ok_or_else(bad)?;
    Ok(format!(
        "term Size: int, {low}..{high}\n\
         term Fuel: int, 0..3\n\
         term Word: text, 0..2 chars of \"{letters}\"\n\
         term Words: list of Word, 0..2 items\n\
         term Shape: Dot | Box(Size) | Pair(Shape, Shape)\n\
         \n\
         define g(n: int, s: Shape, w: Words, fuel: Fuel) -> Size\n  = {named}{}\n\
         \n\
         requirement f(n: Size, s: Shape, w: Words, fuel: Fuel) -> int\n  = {named}{f_text}\n",
        int_text(g_body)?,
    ))
}

fn shape_value(j: &Json) -> Result<Value, String> {
    let (name, p) = case(j)?;
    let bad = || format!("{j} is not a shape");
    let (name, values) = match name {
        "VDot" => ("Dot", Vec::new()),
        "VBox" => ("Box", vec![Value::Int(p.first().and_then(|v| v.as_i64()).ok_or_else(bad)?)]),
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
        Ran::Gives(Value::Int(n)) => json!({ "Gives": [n] }),
        Ran::Gives(_) => json!({ "Unknown": [] }),
        Ran::Rejected => json!({ "Rejected": [] }),
        Ran::Fault => json!({ "Fault": [] }),
    }
}

const COUNTDOWN: &str = "requirement down(n: int) -> int = if n <= 0 then 0 else 1 + down(n - 1)\n";
const CLIMB: &str = "requirement climb(n: int) -> int = if n <= 0 then 0 else max(climb(n - 1), climb(n - 1)) + 1\n";

/// None when an argument breaks its term.
fn specs(requirement: &str, args: &[Json]) -> Result<Option<Json>, String> {
    let int = |j: &Json, low: i64, high: i64| j.as_i64().filter(|n| (low..=high).contains(n));
    Ok(match (requirement, args) {
        ("source", [program]) => Some(json!(program_source(program)?)),
        ("countdown", [n]) => int(n, 9990, 10010).map(|n| ask(COUNTDOWN, "down", &[Value::Int(n)])),
        ("climb", [n]) => int(n, 0, 200).map(|n| ask(CLIMB, "climb", &[Value::Int(n)])),
        ("outcome", [program, n, s, w, fuel]) => {
            let words: Option<Vec<Value>> = w.as_array().filter(|items| items.len() <= 3).and_then(|items| {
                let word = |s: &str| s.len() <= 2 && s.chars().all(|c| "ab".contains(c));
                items.iter().map(|j| j.as_str().filter(|s| word(s)).map(|s| Value::Text(s.to_string()))).collect()
            });
            let (Some(n), Some(fuel), Some(words)) = (int(n, 0, 9), int(fuel, 0, 3), words) else { return Ok(None) };
            let args = [Value::Int(n), shape_value(s)?, Value::List(Rc::new(words)), Value::Int(fuel)];
            Some(ask(&program_source(program)?, "f", &args))
        }
        _ => return Err(format!("no requirement `{requirement}` taking {} arguments", args.len())),
    })
}

// ---- the files that follow: slices, preconditions, patterns, fields, bits,
// whole numbers and doubles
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
        ("GiveInt", [e]) => ("int", slice_int(e)?),
        ("GiveText", [e]) => ("text", slice_text(e)?),
        ("GiveList", [e]) => ("list of int", slice_list(e)?),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(t: text, l: list of int, i: int, j: int) -> {result}\n  = {text}\n"))
}

const SLICE_TRIALS: [(&str, &str); 16] = [
    ("OfText", "define h(t: text) -> text = slice(t, 0, 1)\n"),
    ("OfList", "define h(l: list of int) -> list of int = slice(l, 0, 1)\n"),
    ("OfLists", "define h(l: list of list of text) -> list of list of text = slice(l, 0, 1)\n"),
    ("OfTextTerm", "term Word: text, 1..3 chars\ndefine h(w: Word) -> text = slice(w, 0, 1)\n"),
    ("OfListTerm", "term Row: list of bool, 1..3 items\ndefine h(r: Row) -> list of bool = slice(r, 0, 1)\n"),
    ("OfNothing", "define h(i: int) -> list of text = slice([], 0, i)\n"),
    ("OfInt", "define h(i: int) -> int = slice(i, 0, 1)\n"),
    ("OfBool", "define h(c: bool) -> bool = slice(c, 0, 1)\n"),
    ("TwoArguments", "define h(t: text) -> text = slice(t, 0)\n"),
    ("FourArguments", "define h(t: text) -> text = slice(t, 0, 1, 2)\n"),
    ("FloatPlace", "define h(t: text) -> text = slice(t, 0.0, 1)\n"),
    ("TextPlace", "define h(t: text) -> text = slice(t, 0, \"1\")\n"),
    ("TextAsList", "define h(t: text) -> list of text = slice(t, 0, 1)\n"),
    ("ListAsText", "define h(l: list of text) -> text = slice(l, 0, 1)\n"),
    ("ItemsOfAnotherKind", "define h(l: list of int) -> list of text = slice(l, 0, 1)\n"),
    ("NameTaken", "define slice(t: text) -> text = t\n"),
];

fn slice_outcome(body: &Json, t: &Json, l: &Json, i: &Json, j: &Json) -> Maybe<Json> {
    let source = slice_source(body)?;
    let numbers: Vec<Value> = items(l, 3)?.iter().map(|n| within(n, 0, 9).map(Value::Int)).collect::<Maybe<_>>()?;
    let args = [
        Value::Text(letters(t, 4, "ab")?.to_string()),
        Value::List(Rc::new(numbers)),
        Value::Int(within(i, -1, 5)?),
        Value::Int(within(j, -1, 5)?),
    ];
    Ok(match run(&source, "f", &args) {
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(Value::Int(n)) => json!({ "Gives": [{ "Number": [n] }] }),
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
        ("Divides", [x, y]) => format!("{} % {} == 0", guard_operand(y)?, guard_operand(x)?),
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
        "define g(a: int, b: int) -> int where {}\n  = a - b\n\nrequirement f(a: int, b: int) -> int\n  = {}\n",
        guard_condition(condition)?,
        guard_int(body)?
    ))
}

const GUARD_TRIALS: [(&str, &str); 13] = [
    ("OnDefinition", "define h(a: int) -> int where a > 0 = a\n"),
    ("NoParameters", "define h() -> int where true = 1\n"),
    ("CallsAnother", "define p(a: int) -> bool = a > 0\ndefine h(a: int) -> int where p(a) = a\n"),
    ("CallsItself", "define h(a: int) -> int where a <= 0 or h(a - 1) >= 0 = a\n"),
    ("WithLet", "define h(a: int) -> int where let c = a + 1 in c > 0 = a\n"),
    ("OnRequirement", "requirement h(a: int) -> int where a > 0 = a\n"),
    ("NotBool", "define h(a: int) -> int where a + 1 = a\n"),
    ("UnknownName", "define h(a: int) -> int where q > 0 = a\n"),
    ("Twice", "define h(a: int) -> int where a > 0 where a < 9 = a\n"),
    ("Empty", "define h(a: int) -> int where = a\n"),
    ("AfterBody", "define h(a: int) -> int = a where a > 0\n"),
    ("BeforeResult", "define h(a: int) where a > 0 -> int = a\n"),
    ("AsName", "define h(where: int) -> int = where\n"),
];

/// The answer when it can only be an int or a fault.
fn int_or_fault(source: &str, args: &[Value]) -> Maybe<Json> {
    Ok(match run(source, "f", args) {
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(Value::Int(n)) => json!({ "Gives": [n] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

fn guard_outcome(condition: &Json, body: &Json, a: &Json, b: &Json) -> Maybe<Json> {
    let source = guard_source(condition, body)?;
    int_or_fault(&source, &[Value::Int(within(a, 0, 3)?), Value::Int(within(b, 0, 3)?)])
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
        ("Trap", []) => "Box(1 / 0)".to_string(),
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
        "term Shape: Dot | Box(int) | Pair(Shape, Shape)\n\
         term Both: Two(Shape, Shape)\n\
         \n\
         requirement f(n: int, s: Shape) -> Shape\n  = let k = n in let l = s in let r = s in\n    {body}\n"
    )
}

/// A shape as the patterns file gives one, turned into a value of the spec's `Shape`.
fn shape_asked(j: &Json) -> Maybe<Value> {
    Ok(match node(j)? {
        ("VDot", []) => case_value("Dot", Vec::new()),
        ("VBox", [m]) => case_value("Box", vec![Value::Int(within(m, 0, 3)?)]),
        ("VPair", [a, b]) => case_value("Pair", vec![shape_asked(a)?, shape_asked(b)?]),
        _ => return wrong(j),
    })
}

/// And back again, for the answer.
fn shape_given(v: &Value) -> Option<Json> {
    let Value::Case(name, values) = v else { return None };
    Some(match (&**name, values.as_slice()) {
        ("Dot", []) => json!({ "VDot": [] }),
        ("Box", [Value::Int(m)]) => json!({ "VBox": [m] }),
        ("Pair", [a, b]) => json!({ "VPair": [shape_given(a)?, shape_given(b)?] }),
        _ => return None,
    })
}

fn shape_outcome(source: &str, n: &Json, s: &Json) -> Maybe<Json> {
    Ok(match run(source, "f", &[Value::Int(within(n, 0, 3)?), shape_asked(s)?]) {
        Ran::Refused => json!({ "Refused": [] }),
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(v) => match shape_given(&v) {
            Some(shape) => json!({ "Gives": [shape] }),
            None => return Err(No::Wrong(format!("the tool gave {v}, which is not a shape"))),
        },
        Ran::Rejected => return Err(No::Wrong(format!("the tool turned the arguments away for:\n{source}"))),
    })
}

const SHAPE_TERMS: &str = "term Shape: Dot | Box(int) | Pair(Shape, Shape)\nterm Mark: Flag(text, bool)\nterm Level: Height(f32)\n";

const PATTERN_TRIALS: [(&str, &str); 26] = [
    ("TextAndBool", "define h(m: Mark) -> int = match m | Flag(\"a\", true) -> 1 | Flag(_, false) -> 2 | Flag(_, _) -> 3"),
    ("MinusOne", "define h(s: Shape) -> int = match s | Box(-1) -> 1 | else -> 2"),
    ("CoveredByPlain", "define h(m: Mark) -> int = match m | Flag(\"a\", _) -> 1 | Flag(_, _) -> 2"),
    ("NameWithUnderscore", "define h(s: Shape) -> int = match s | Box(_k) -> _k | else -> 2"),
    ("LetInBranch", "define h(s: Shape) -> int = match s | Pair(l, _) -> let Box(k) = l else 1 in k | else -> 2"),
    ("StartsWithUnderscore", "define h(s: Shape) -> int = match s | _ -> 1 | else -> 2"),
    ("StartsWithName", "define h(s: Shape) -> int = match s | t -> 1 | else -> 2"),
    ("StartsWithLiteral", "define h(s: Shape) -> int = match s | 0 -> 1 | else -> 2"),
    ("CaseForInt", "define h(s: Shape) -> int = match s | Box(Dot) -> 1 | else -> 2"),
    ("IntForCase", "define h(s: Shape) -> int = match s | Pair(0, _) -> 1 | else -> 2"),
    ("TextForInt", "define h(s: Shape) -> int = match s | Box(\"a\") -> 1 | else -> 2"),
    ("CapitalName", "define h(s: Shape) -> int = match s | Box(K) -> K | else -> 2"),
    ("FloatLiteral", "define h(v: Level) -> int = match v | Height(1.5) -> 1 | else -> 2"),
    ("ListLiteral", "define h(s: Shape) -> int = match s | Box([]) -> 1 | else -> 2"),
    ("TooManyValues", "define h(s: Shape) -> int = match s | Box(_, _) -> 1 | else -> 2"),
    ("TooFewValues", "define h(s: Shape) -> int = match s | Pair(_) -> 1 | else -> 2"),
    ("ValuesForNone", "define h(s: Shape) -> int = match s | Dot(_) -> 1 | else -> 2"),
    ("CaseOfAnotherTerm", "define h(s: Shape) -> int = match s | Pair(Flag(_, _), _) -> 1 | else -> 2"),
    ("MatchOnInt", "define h(i: int) -> int = match i | 0 -> 1 | else -> 2"),
    ("UnderscoreAsValue", "define h(s: Shape) -> Shape = match s | Box(_) -> _ | else -> s"),
    ("LetUnderscore", "define h(i: int) -> int = let _ = i in 2"),
    ("ParameterUnderscore", "define h(_: int) -> int = 2"),
    ("NameWithElse", "define h(s: Shape) -> int = let t = s else 1 in 2"),
    ("ElseOfAnotherType", "define h(s: Shape) -> int = let Box(k) = s else \"a\" in k"),
    ("LetOnInt", "define h(i: int) -> int = let Box(k) = i else 1 in k"),
    ("ElseNotLast", "define h(s: Shape) -> int = match s | else -> 1 | Dot -> 2"),
];

fn pattern_trial(j: &Json) -> Maybe<String> {
    Ok(format!("{SHAPE_TERMS}{}\n", trial(&PATTERN_TRIALS, j)?))
}

// ---- docs/reqs/fields.req.md

fn field_int(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("Num", [v]) => within(v, 0, 5)?.to_string(),
        ("OneOver", [x]) => format!("(1 / ({}))", field_int(x)?),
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
        "term Pair: Both(a: int, b: int)\n\
         term Nest: Wrap(p: Pair, a: int)\n\
         \n\
         requirement f(p: Pair, s: Nest) -> int\n  = {}\n",
        field_int(body)?
    ))
}

fn field_outcome(body: &Json, given: &[Json]) -> Maybe<Json> {
    let source = field_source(body)?;
    let ints: Vec<Value> = given.iter().map(|n| within(n, 0, 5).map(Value::Int)).collect::<Maybe<_>>()?;
    let [a, b, c, d, e] = ints.as_slice() else { return wrong(body) };
    let both = |x: &Value, y: &Value| case_value("Both", vec![x.clone(), y.clone()]);
    int_or_fault(&source, &[both(a, b), case_value("Wrap", vec![both(c, d), e.clone()])])
}

const POINT: &str = "term Point: At(x: int, y: int)\n";
const SHAPE: &str = "term Shape: Dot | Box(side: int)\n";

// (trial, the line it starts with, the rest)
const FIELD_TRIALS: [(&str, &str, &str); 26] = [
    ("ReadField", POINT, "define h(p: Point) -> int = p.x + p.y"),
    ("ReadSpaced", POINT, "define h(p: Point) -> int = p . x + p .y + p. x"),
    ("ReadSameAsParameter", POINT, "define h(x: Point) -> int = x.x"),
    ("ReadFromCall", POINT, "define o() -> Point = At(1, 2)\ndefine h() -> int = o().y"),
    ("CopyField", POINT, "define h(p: Point) -> Point = p with y = p.x"),
    ("CopyPastLimit", "", "term Digit: int, 0..9\nterm Code: Key(d: Digit)\ndefine h(k: Code) -> Code = k with d = 12"),
    ("NamedInSeveralCases", SHAPE, "define h(s: Shape) -> int = match s | Dot -> 0 | Box(n) -> n"),
    ("UnknownField", POINT, "define h(p: Point) -> int = p.z"),
    ("FieldOfAnotherTerm", POINT, "term Size: Wide(w: int)\ndefine h(p: Point) -> int = p.w"),
    ("FieldNotNamed", "", "term Point: At(int, int)\ndefine h(p: Point) -> int = p.x"),
    ("FieldOfSeveralCases", SHAPE, "define h(s: Shape) -> int = s.side"),
    ("FieldOfInt", POINT, "define h(i: int) -> int = i.x"),
    ("FieldOfList", POINT, "define h(l: list of Point) -> int = l.x"),
    ("FieldIsNumber", POINT, "define h(p: Point) -> int = p.0"),
    ("PartlyNamed", "", "term Point: At(x: int, int)"),
    ("NamedTwice", "", "term Point: At(x: int, x: int)"),
    ("ReservedField", "", "term Point: At(if: int, y: int)"),
    ("CopyUnknownField", POINT, "define h(p: Point) -> Point = p with z = 1"),
    ("CopyFieldTwice", POINT, "define h(p: Point) -> Point = p with x = 1, x = 2"),
    ("CopyWrongType", POINT, "define h(p: Point) -> Point = p with x = true"),
    ("CopyNothing", POINT, "define h(p: Point) -> Point = p with"),
    ("CopyOfSeveralCases", SHAPE, "define h(s: Shape) -> Shape = s with side = 1"),
    ("CopyOfInt", POINT, "define h(i: int) -> int = i with x = 1"),
    ("BuiltByName", POINT, "define h() -> Point = At(x: 1, y: 2)"),
    ("MatchedByName", POINT, "define h(p: Point) -> int = match p | At(x: v, y: w) -> v"),
    ("WithAsName", POINT, "define h(with: int) -> int = with"),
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
        ("Bits", [x]) => format!("bits_of({})", bits_float(x)?),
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
        ("GiveNumber", [e]) => ("int", bits_int(e)?),
        ("GiveFloat", [e]) => ("f32", bits_float(e)?),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(n: int, x: f32) -> {result}\n  = {text}\n"))
}

/// An f32 as it crosses the wire. An infinity or not-a-number breaks every term.
fn single(j: &Json) -> Maybe<f32> {
    match crate::wire::from_json(&Base::F32, &Cases::default(), j) {
        Ok(Value::F32(x)) if x.is_finite() => Ok(x),
        Ok(_) => Err(No::Outside),
        Err(_) => wrong(j),
    }
}

fn bits_outcome(body: &Json, n: &Json, x: &Json) -> Maybe<Json> {
    let source = bits_source(body)?;
    let args = [Value::Int(within(n, -1, 4294967296)?), Value::F32(single(x)?)];
    Ok(match run(&source, "f", &args) {
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(Value::Int(v)) => json!({ "Gives": [{ "Number": [v] }] }),
        Ran::Gives(Value::F32(v)) => json!({ "Gives": [{ "Float": [float(v)] }] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

const BITS_TRIALS: [(&str, &str); 26] = [
    ("FromBits", "define h(n: int) -> f32 = f32_from_bits(n)\n"),
    ("ToBits", "define h(x: f32) -> int = bits_of(x)\n"),
    ("ThereAndBack", "define h(x: f32) -> f32 = f32_from_bits(bits_of(x))\n"),
    ("BackAndThere", "define h(n: int) -> int = bits_of(f32_from_bits(n))\n"),
    ("FromNumber", "define h() -> f32 = f32_from_bits(1065353216) + 1.0\n"),
    ("OfNumber", "define h() -> int = bits_of(1.5) + 1\n"),
    ("FromTerm", "term Pattern: int, 0..2139095039\ndefine h(p: Pattern) -> f32 = f32_from_bits(p)\n"),
    ("OfTerm", "term Force: f32, 0.0..9.0\ndefine h(x: Force) -> int = bits_of(x)\n"),
    ("NextAbove", "define h(x: f32) -> f32 = f32_from_bits(bits_of(x) + 1)\n"),
    ("FromFloat", "define h(x: f32) -> f32 = f32_from_bits(x)\n"),
    ("FromText", "define h(t: text) -> f32 = f32_from_bits(t)\n"),
    ("FromBool", "define h(c: bool) -> f32 = f32_from_bits(c)\n"),
    ("FromTwo", "define h(n: int) -> f32 = f32_from_bits(n, n)\n"),
    ("FromNone", "define h() -> f32 = f32_from_bits()\n"),
    ("FromFractionalNumber", "define h() -> f32 = f32_from_bits(1.0)\n"),
    ("OfInt", "define h(n: int) -> int = bits_of(n)\n"),
    ("OfWholeNumber", "define h() -> int = bits_of(1)\n"),
    ("OfText", "define h(t: text) -> int = bits_of(t)\n"),
    ("OfTwo", "define h(x: f32) -> int = bits_of(x, x)\n"),
    ("OfDouble", "define h(x: f32) -> int = bits_of(to_f64(x))\n"),
    ("OfBig", "define h(n: int) -> int = bits_of(to_big(n))\n"),
    ("FromBig", "define h(n: int) -> f32 = f32_from_bits(to_big(n))\n"),
    ("BitsAsFloat", "define h(x: f32) -> f32 = bits_of(x)\n"),
    ("FloatAsBits", "define h(n: int) -> int = f32_from_bits(n)\n"),
    ("FromTaken", "define f32_from_bits(n: int) -> int = n\n"),
    ("OfTaken", "define bits_of(x: f32) -> int = 0\n"),
];

// ---- docs/reqs/whole_numbers.req.md

/// A text of `least` to `most` characters, all of them among `allowed`.
fn spelled<'a>(j: &'a Json, least: usize, most: usize, allowed: &str) -> Maybe<&'a str> {
    let s = letters(j, most, allowed)?;
    if s.chars().count() >= least { Ok(s) } else { Err(No::Outside) }
}

const DIGITS: &str = "1234567890";

fn whole_big(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("X", []) => "x".to_string(),
        ("Y", []) => "y".to_string(),
        ("OfInt", [n]) => format!("to_big({})", whole_int(n)?),
        ("Read", [t]) => format!("big_of(\"{}\")", spelled(t, 1, 20, DIGITS)?),
        ("ReadOdd", [t]) => format!("big_of(\"{}\")", spelled(t, 0, 3, "1-. a")?),
        ("One", [u, a]) => match bare(u)? {
            "Negated" => format!("(-{})", whole_big(a)?),
            "Size" => format!("abs({})", whole_big(a)?),
            _ => return wrong(u),
        },
        ("Two", [o, a, b]) => {
            let (left, right) = (whole_big(a)?, whole_big(b)?);
            match bare(o)? {
                "Plus" => format!("({left} + {right})"),
                "Minus" => format!("({left} - {right})"),
                "Times" => format!("({left} * {right})"),
                "Over" => format!("({left} / {right})"),
                "Rest" => format!("({left} % {right})"),
                "Least" => format!("min({left}, {right})"),
                "Most" => format!("max({left}, {right})"),
                _ => return wrong(o),
            }
        }
        _ => return wrong(j),
    })
}

fn whole_int(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("I", []) => "i".to_string(),
        ("Lit", [v]) => within(v, 0, 9)?.to_string(),
        ("ToInt", [a]) => format!("to_int({})", whole_big(a)?),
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
        ("GiveBig", [a]) => ("big", whole_big(a)?),
        ("GiveInt", [n]) => ("int", whole_int(n)?),
        ("GiveText", [a]) => ("text", format!("to_text({})", whole_big(a)?)),
        ("GiveFits", [a]) => ("bool", format!("fits_int({})", whole_big(a)?)),
        ("GiveCompared", [c, a, b]) => ("bool", format!("{} {} {}", whole_big(a)?, comparison(c)?, whole_big(b)?)),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(x: big, y: big, i: int) -> {result}\n  = {text}\n"))
}

/// A big given as its digits and which side of zero it is on.
fn whole_given(j: &Json) -> Maybe<Value> {
    let (below, digits) = match node(j)? {
        ("Above", [digits]) => (false, digits),
        ("Below", [digits]) => (true, digits),
        _ => return wrong(j),
    };
    match Big::from_digits(spelled(digits, 1, 20, DIGITS)?) {
        Some(n) => Ok(Value::Big(if below { n.opposite() } else { n })),
        None => wrong(j),
    }
}

fn whole_outcome(body: &Json, x: &Json, y: &Json, i: &Json) -> Maybe<Json> {
    let source = whole_source(body)?;
    let args = [whole_given(x)?, whole_given(y)?, Value::Int(within(i, -i64::MAX, i64::MAX)?)];
    Ok(match run(&source, "f", &args) {
        Ran::Fault => json!({ "Fault": [] }),
        Ran::Gives(Value::Big(n)) => json!({ "Gives": [{ "Big": [n.to_string()] }] }),
        Ran::Gives(Value::Int(n)) => json!({ "Gives": [{ "Number": [n] }] }),
        Ran::Gives(Value::Text(s)) => json!({ "Gives": [{ "Wording": [s] }] }),
        Ran::Gives(Value::Bool(b)) => json!({ "Gives": [{ "Truth": [b] }] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

const WHOLE_TRIALS: [(&str, &str); 41] = [
    ("Arithmetic", "define h(a: big, b: big) -> big = a + b - a * b / a % b\n"),
    ("Compared", "define h(a: big, b: big) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b\n"),
    ("MinusInFront", "define h(a: big) -> big = -a\n"),
    ("FromInt", "define h(i: int) -> big = to_big(i) * to_big(10)\n"),
    ("FromIntTerm", "term Count: int, 0..9\ndefine h(c: Count) -> big = to_big(c)\n"),
    ("FromText", "define h(t: text) -> big = big_of(t) + big_of(\"12\")\n"),
    ("BackToInt", "define h(a: big) -> int = to_int(a) + 1\n"),
    ("AsksWhetherItFits", "define h(a: big) -> bool = fits_int(a)\n"),
    ("WrittenOut", "define h(a: big) -> text = to_text(a)\n"),
    ("AbsMinMax", "define h(a: big, b: big) -> big = abs(min(a, max(a, b)))\n"),
    ("PlainTerm", "term Count: big\ndefine h(c: Count) -> big = c + c\n"),
    ("RangedTerm", "term Count: big, -5..5\ndefine h(c: Count) -> big = c + to_big(1)\n"),
    ("InRequirement", "requirement h(a: big) -> big = a\n"),
    ("InList", "define h(l: list of big) -> big = at(l, 0) + at([to_big(1)], 0)\n"),
    ("InCase", "term Pair: Both(a: big, b: big)\ndefine h(p: Pair) -> big = p.a * p.b\n"),
    ("NamedInPattern", "term Box: Holds(big)\ndefine h(b: Box) -> big = match b | Holds(n) -> n\n"),
    ("MixedWithInt", "define h(a: big, i: int) -> big = a + i\n"),
    ("MixedWithNumber", "define h(a: big) -> big = a + 1\n"),
    ("MixedWithFloat", "define h(a: big, x: f32) -> big = a * x\n"),
    ("NumberAsBig", "define h() -> big = 1\n"),
    ("IntAsBig", "define h(i: int) -> big = i\n"),
    ("BigAsInt", "define h(a: big) -> int = a\n"),
    ("ComparedWithNumber", "define h(a: big) -> bool = a < 0\n"),
    ("EqualToInt", "define h(a: big, i: int) -> bool = a == i\n"),
    ("MinOfBigAndInt", "define h(a: big, i: int) -> big = min(a, i)\n"),
    ("MakeFromBig", "define h(a: big) -> big = to_big(a)\n"),
    ("MakeFromText", "define h(t: text) -> big = to_big(t)\n"),
    ("MakeFromFloat", "define h(x: f32) -> big = to_big(x)\n"),
    ("MakeFromTwo", "define h(i: int) -> big = to_big(i, i)\n"),
    ("ReadFromInt", "define h(i: int) -> big = big_of(i)\n"),
    ("BackFromInt", "define h(i: int) -> int = to_int(i)\n"),
    ("FitsOfInt", "define h(i: int) -> bool = fits_int(i)\n"),
    ("LengthOfBig", "define h(a: big) -> int = len(a)\n"),
    ("BigToFloat", "define h(a: big) -> f32 = to_f32(a)\n"),
    ("RangeTooLong", "term Count: big, 0..99999999999999999999\ndefine h(c: Count) -> big = c\n"),
    ("RangeOfFloats", "term Count: big, 0.0..9.0\ndefine h(c: Count) -> big = c\n"),
    ("NumberInPattern", "term Box: Holds(big)\ndefine h(b: Box) -> int = match b | Holds(0) -> 1 | else -> 2\n"),
    ("MakeTaken", "define to_big(i: int) -> int = i\n"),
    ("ReadTaken", "define big_of(t: text) -> int = len(t)\n"),
    ("BackTaken", "define to_int(i: int) -> int = i\n"),
    ("FitsTaken", "define fits_int(i: int) -> bool = true\n"),
];

// ---- docs/reqs/doubles.req.md

fn double_expr(j: &Json) -> Maybe<String> {
    Ok(match node(j)? {
        ("I", []) => "to_f64(i)".to_string(),
        ("J", []) => "to_f64(j)".to_string(),
        ("G", []) => "to_f64(g)".to_string(),
        ("H", []) => "to_f64(h)".to_string(),
        ("Whole", [v]) => format!("to_f64({})", within(v, 0, 20)?),
        // That number and a half, written as an f32.
        ("Half", [v]) => format!("to_f64({}.5)", within(v, 0, 20)?),
        ("One", [u, a]) => {
            let inner = double_expr(a)?;
            match bare(u)? {
                "Negated" => format!("(-{inner})"),
                "Size" => format!("abs({inner})"),
                "Root" => format!("sqrt({inner})"),
                "Through" => format!("to_f64(to_f32({inner}))"),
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

fn double_source(body: &Json) -> Maybe<String> {
    let (result, text) = match node(body)? {
        ("GiveDouble", [a]) => ("f64", double_expr(a)?),
        ("GiveSingle", [a]) => ("f32", format!("to_f32({})", double_expr(a)?)),
        ("GiveFits", [a]) => ("bool", format!("fits_f32({})", double_expr(a)?)),
        ("GiveWhole", [r, a]) => {
            let rounding = match bare(r)? {
                "Floor" => "floor",
                "Ceil" => "ceil",
                "Trunc" => "trunc",
                _ => return wrong(r),
            };
            ("int", format!("{rounding}({})", double_expr(a)?))
        }
        ("GiveCompared", [c, a, b]) => ("bool", format!("{} {} {}", double_expr(a)?, comparison(c)?, double_expr(b)?)),
        _ => return wrong(body),
    };
    Ok(format!("requirement f(i: int, j: int, g: f32, h: f32) -> {result}\n  = {text}\n"))
}

/// An f32 given by the three parts of its bits: the sign, the eight bits
/// after it and the last 23.
fn double_single(j: &Json) -> Maybe<Value> {
    let ("Parts", [negative, exponent, fraction]) = node(j)? else { return wrong(j) };
    let Some(negative) = negative.as_bool() else { return wrong(j) };
    let bits = ((negative as i64) << 31) | (within(exponent, 0, 254)? << 23) | within(fraction, 0, 8388607)?;
    Ok(Value::F32(f32::from_bits(bits as u32)))
}

fn double_outcome(body: &Json, i: &Json, j: &Json, g: &Json, h: &Json) -> Maybe<Json> {
    let source = double_source(body)?;
    let any = |n: &Json| within(n, -i64::MAX, i64::MAX).map(Value::Int);
    let args = [any(i)?, any(j)?, double_single(g)?, double_single(h)?];
    Ok(match run(&source, "f", &args) {
        Ran::Fault => json!({ "Fault": [] }),
        // An f64 is answered by its bits, as the first 32 and the last 32.
        Ran::Gives(Value::F64(x)) => json!({ "Gives": [{ "Double": [x.to_bits() >> 32, x.to_bits() & 0xffff_ffff] }] }),
        Ran::Gives(Value::F32(x)) => json!({ "Gives": [{ "Float": [x.to_bits()] }] }),
        Ran::Gives(Value::Int(n)) => json!({ "Gives": [{ "Number": [n] }] }),
        Ran::Gives(Value::Bool(b)) => json!({ "Gives": [{ "Truth": [b] }] }),
        _ => return Err(No::Wrong(format!("the tool would not run this spec:\n{source}"))),
    })
}

const DOUBLE_TRIALS: [(&str, &str); 43] = [
    ("Arithmetic", "define h(a: f64, b: f64) -> f64 = a + b - a * b / a\n"),
    ("Compared", "define h(a: f64, b: f64) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b\n"),
    ("MinusInFront", "define h(a: f64) -> f64 = -a\n"),
    ("FromInt", "define h(i: int) -> f64 = to_f64(i)\n"),
    ("FromFloat", "define h(x: f32) -> f64 = to_f64(x)\n"),
    ("FromNumbers", "define h() -> f64 = to_f64(1.5) + to_f64(2)\n"),
    ("FromFloatTerm", "term Force: f32, 0.0..9.0\ndefine h(x: Force) -> f64 = to_f64(x)\n"),
    ("BackToFloat", "define h(a: f64) -> f32 = to_f32(a) + 1.0\n"),
    ("AsksWhetherItFits", "define h(a: f64) -> bool = fits_f32(a)\n"),
    ("OldConversions", "define h(i: int, t: text) -> f32 = if fits_f32(t) then f32_of(t) else to_f32(i)\n"),
    ("AbsMinMaxRoot", "define h(a: f64, b: f64) -> f64 = abs(min(a, max(a, sqrt(b))))\n"),
    ("WholeNumbers", "define h(a: f64) -> int = floor(a) + ceil(a) + trunc(a)\n"),
    ("PlainTerm", "term Ratio: f64\ndefine h(r: Ratio) -> f64 = r * r\n"),
    ("RangedTerm", "term Ratio: f64, 0.0..1.5\ndefine h(r: Ratio) -> f64 = r + to_f64(1)\n"),
    ("InRequirement", "requirement h(a: f64) -> f64 = a\n"),
    ("InList", "define h(l: list of f64) -> f64 = at(l, 0) + at([to_f64(1)], 0)\n"),
    ("InCase", "term Pair: Both(a: f64, b: f64)\ndefine h(p: Pair) -> f64 = p.a * p.b\n"),
    ("NamedInPattern", "term Box: Holds(f64)\ndefine h(b: Box) -> f64 = match b | Holds(d) -> d\n"),
    ("MixedWithFloat", "define h(a: f64, x: f32) -> f64 = a + x\n"),
    ("MixedWithInt", "define h(a: f64, i: int) -> f64 = a + i\n"),
    ("MixedWithNumber", "define h(a: f64) -> f64 = a + 1.5\n"),
    ("MixedWithWholeNumber", "define h(a: f64) -> f64 = a * 2\n"),
    ("NumberAsDouble", "define h() -> f64 = 1.5\n"),
    ("FloatAsDouble", "define h(x: f32) -> f64 = x\n"),
    ("DoubleAsFloat", "define h(a: f64) -> f32 = a\n"),
    ("IntAsDouble", "define h(i: int) -> f64 = i\n"),
    ("ComparedWithFloat", "define h(a: f64, x: f32) -> bool = a < x\n"),
    ("ComparedWithNumber", "define h(a: f64) -> bool = a < 0.0\n"),
    ("EqualToFloat", "define h(a: f64, x: f32) -> bool = a == x\n"),
    ("MinOfDoubleAndFloat", "define h(a: f64, x: f32) -> f64 = min(a, x)\n"),
    ("Remainder", "define h(a: f64, b: f64) -> f64 = a % b\n"),
    ("MakeFromDouble", "define h(a: f64) -> f64 = to_f64(a)\n"),
    ("MakeFromText", "define h(t: text) -> f64 = to_f64(t)\n"),
    ("MakeFromBool", "define h(c: bool) -> f64 = to_f64(c)\n"),
    ("MakeFromTwo", "define h(i: int) -> f64 = to_f64(i, i)\n"),
    ("NarrowFromFloat", "define h(x: f32) -> f32 = to_f32(x)\n"),
    ("FitsOfInt", "define h(i: int) -> bool = fits_f32(i)\n"),
    ("FitsOfFloat", "define h(x: f32) -> bool = fits_f32(x)\n"),
    ("WrittenOut", "define h(a: f64) -> text = to_text(a)\n"),
    ("RangeOfInts", "term Ratio: f64, 0..1\ndefine h(r: Ratio) -> f64 = r\n"),
    ("FloatInPattern", "term Box: Holds(f64)\ndefine h(b: Box) -> int = match b | Holds(1.5) -> 1 | else -> 2\n"),
    ("IntInPattern", "term Box: Holds(f64)\ndefine h(b: Box) -> int = match b | Holds(1) -> 1 | else -> 2\n"),
    ("MakeTaken", "define to_f64(i: int) -> int = i\n"),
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
        _ => return None,
    })
}

/// None when an argument breaks its term.
fn answer(requirement: &str, args: &[Json]) -> Result<Option<Json>, String> {
    if let ("written" | "parsed" | "type_of" | "value_of", [arg]) = (requirement, args) {
        return expression(requirement, arg).map(Some);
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
