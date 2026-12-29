//! A language server for requirement files, speaking JSON-RPC on stdin/stdout.
//! It reports everything `shall hold` would, as you type, and answers hover,
//! go-to-definition, completion and outline requests.

use crate::ast::*;
use crate::check::{Model, BUILTINS};
use crate::doc::Doc;
use crate::eval::{Interp, Stop};
use crate::gen::Rng;
use crate::{
    analyze, answers, bindings, constant, example_args, inputs, inputs_for, none_met, outcome, show_call, sweep, Analysis,
    Outcome, Verdict,
};
use std::time::Duration;
use serde_json::{json, Value as Json};
use std::collections::HashMap;
use std::io::{BufRead, Write};

// While typing, each check tries the same inputs every time, so diagnostics
// do not flicker, and gives up after a moment, so a slow spec cannot make
// the editor lag. `shall hold` is the thorough run.
const CASES: usize = 2_000;
const SEED: u64 = 1;
const LIMIT: Duration = Duration::from_millis(100);

const ERROR: u8 = 1;
const INFORMATION: u8 = 3;

struct Open {
    text: String,
    analysis: Analysis,
    /// Completion items from the last version that checked cleanly, so names
    /// stay available while the file is mid-edit.
    names: Vec<Json>,
}

fn read_message(input: &mut impl BufRead) -> Option<Json> {
    let mut length = 0;
    loop {
        let mut header = String::new();
        if input.read_line(&mut header).ok()? == 0 {
            return None;
        }
        let header = header.trim();
        if header.is_empty() {
            break;
        }
        if let Some(n) = header.to_ascii_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn send(out: &mut impl Write, msg: Json) {
    let body = msg.to_string();
    let _ = write!(out, "Content-Length: {}\r\n\r\n{body}", body.len());
    let _ = out.flush();
}

// ---------------------------------------------------------------- positions

/// Length of a string in UTF-16 units, which is how the protocol counts columns.
fn utf16(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

fn line_text(text: &str, line: usize) -> &str {
    text.lines().nth(line.saturating_sub(1)).unwrap_or("")
}

/// The range covering a whole line, without its indentation. `line` is 1-based.
fn line_range(text: &str, line: usize) -> Json {
    let raw = line_text(text, line);
    let indent = utf16(&raw[..raw.len() - raw.trim_start().len()]);
    let row = line.saturating_sub(1);
    json!({ "start": { "line": row, "character": indent }, "end": { "line": row, "character": utf16(raw.trim_end()) } })
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The range of `name` as a whole word on a line, falling back to the line.
fn name_range(text: &str, line: usize, name: &str) -> Json {
    let raw = line_text(text, line);
    let mut from = 0;
    while let Some(at) = raw[from..].find(name) {
        let (start, end) = (from + at, from + at + name.len());
        let before = raw[..start].chars().next_back().is_some_and(is_word);
        let after = raw[end..].chars().next().is_some_and(is_word);
        if !before && !after {
            let row = line.saturating_sub(1);
            return json!({
                "start": { "line": row, "character": utf16(&raw[..start]) },
                "end": { "line": row, "character": utf16(&raw[..end]) },
            });
        }
        from = end;
    }
    line_range(text, line)
}

/// The identifier under a position, and the character just before it.
fn word_at(text: &str, row: usize, column: usize) -> Option<(String, Option<char>)> {
    let chars: Vec<char> = line_text(text, row + 1).chars().collect();
    // Convert the UTF-16 column to an index into `chars`.
    let mut units = 0;
    let mut at = chars.len();
    for (i, c) in chars.iter().enumerate() {
        if units >= column {
            at = i;
            break;
        }
        units += c.len_utf16();
    }
    let mut start = at;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = at;
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    let before = start.checked_sub(1).map(|i| chars[i]);
    Some((chars[start..end].iter().collect(), before))
}

// ---------------------------------------------------------------- diagnostics

fn diagnostic(text: &str, line: usize, severity: u8, message: String) -> Json {
    json!({ "range": line_range(text, line), "severity": severity, "source": "shall", "message": message })
}

/// What `shall hold` checks by running the spec: examples, properties, and
/// that every requirement gives an answer.
fn run_checks(text: &str, doc: &Doc, model: &Model, out: &mut Vec<Json>) {
    let it = Interp::new(model);
    let mut rng = Rng::new(SEED);

    for ex in &model.examples {
        let req = &model.reqs[ex.req];
        let verdict = (|| {
            let args = example_args(&it, ex)?;
            let call = show_call(req, &args);
            let want = match &ex.expect {
                Expect::Rejected => Outcome::Rejected,
                Expect::Value(e) => Outcome::Value(constant(&it, e)?),
            };
            let got = outcome(&it, req, &args).map_err(|why| format!("{call} cannot be computed: {why}"))?;
            if want.agrees(&got) {
                Ok(())
            } else {
                Err(format!("{call}: the example says {want}, the requirement gives {got}"))
            }
        })();
        if let Err(why) = verdict {
            out.push(diagnostic(text, ex.line, ERROR, why));
        }
    }

    for p in &model.props {
        let types: Vec<&Type> = p.vars.iter().map(|(_, t)| t).collect();
        let names: Vec<&str> = p.vars.iter().map(|(n, _)| n.as_str()).collect();
        let (all, _) = inputs(&types, CASES, &mut rng, &model.cases);
        let swept = sweep(&all, all.len(), Some(LIMIT), |vals| {
            let mut env = p.vars.iter().map(|(n, _)| n.as_str()).zip(vals.iter().cloned()).collect();
            match it.eval(&p.body, &mut env) {
                Ok(Value::Bool(true)) => Verdict::Held,
                Ok(_) => Verdict::Failed(format!("this property fails for {}", bindings(&names, vals))),
                Err(Stop::Fault { msg, .. }) | Err(Stop::Rejected(msg)) => {
                    Verdict::Failed(format!("this property cannot be computed for {}: {msg}", bindings(&names, vals)))
                }
            }
        });
        if let Some(why) = swept.failure {
            out.push(diagnostic(text, p.line, ERROR, why));
        }
    }

    for req in &model.reqs {
        let (all, _, most) = inputs_for(req, CASES, &mut rng, &model.cases);
        let swept = sweep(&all, most, Some(LIMIT), |vals| match answers(&it, req, vals) {
            Verdict::Failed(why) => Verdict::Failed(format!("{} has no answer: {why}", show_call(req, vals))),
            other => other,
        });
        // Inputs that break a definition's condition are passed over. When
        // time ran out after only a few, the rest might have met it.
        let nothing_checked = req.cond.is_some() && swept.tried == 0 && (!swept.cut_short || swept.passed_over >= 100);
        if let Some(why) = swept.failure {
            out.push(diagnostic(text, req.line, ERROR, why));
        } else if nothing_checked {
            out.push(diagnostic(text, req.line, ERROR, none_met(req, swept.passed_over)));
        }
    }

    for (line, _) in &doc.open {
        let note = "open question: `shall match` will not run until this is decided";
        out.push(diagnostic(text, *line, INFORMATION, note.to_string()));
    }
}

fn diagnostics(open: &Open) -> Vec<Json> {
    let a = &open.analysis;
    let mut out: Vec<Json> = a.diags.iter().map(|d| diagnostic(&open.text, d.line, ERROR, d.msg.clone())).collect();
    if let (Some(doc), Some(model)) = (&a.doc, &a.model) {
        run_checks(&open.text, doc, model, &mut out);
    }
    out
}

// ---------------------------------------------------------------- answers

fn builtin_help(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "floor" => ("floor(x: f32) -> int", "The largest whole number not above `x`, which may also be an f64."),
        "ceil" => ("ceil(x: f32) -> int", "The smallest whole number not below `x`, which may also be an f64."),
        "trunc" => (
            "trunc(x: f32) -> int",
            "`x` with its fraction dropped, rounding toward zero. `x` may also be an f64.",
        ),
        "to_f32" => (
            "to_f32(n: int) -> f32\nto_f32(d: f64) -> f32",
            "The f32 nearest to an int or an f64, ties to even. An error in the spec for an f64 too large to have one; ask `fits_f32` first.",
        ),
        "to_text" => ("to_text(n: int) -> text\nto_text(n: big) -> text", "`n` written in decimal."),
        "min" => ("min(a, b)", "The smaller of two ints, two bigs, two f32s or two f64s."),
        "max" => ("max(a, b)", "The larger of two ints, two bigs, two f32s or two f64s."),
        "abs" => ("abs(x)", "The distance of an int, a big, an f32 or an f64 from zero."),
        "sqrt" => ("sqrt(x: f32) -> f32\nsqrt(x: f64) -> f64", "The square root, correctly rounded."),
        "len" => ("len(x) -> int", "The number of characters in a text (not bytes), or of items in a list."),
        "at" => ("at(xs: list, i: int)", "Item `i` of a list, counting from zero."),
        "char_at" => ("char_at(s: text, i: int) -> text", "Character `i` of `s`, counting from zero."),
        "slice" => (
            "slice(x, from: int, to: int)",
            "The characters of a text, or the items of a list, from position `from` up to but not including `to`, counting from zero.",
        ),
        "starts_with" => ("starts_with(s: text, prefix: text) -> bool", "Whether `s` begins with `prefix`."),
        "ends_with" => ("ends_with(s: text, suffix: text) -> bool", "Whether `s` ends with `suffix`."),
        "contains" => ("contains(s: text, part: text) -> bool", "Whether `part` appears in `s`."),
        "code" => ("code(c: text) -> int", "The Unicode number of the one character in `c`."),
        "char" => ("char(n: int) -> text", "The character whose Unicode number is `n`."),
        "f32_of" => ("f32_of(digits: text) -> f32", "The f32 nearest to a decimal written in digits, ties to even."),
        "fits_f32" => (
            "fits_f32(digits: text) -> bool\nfits_f32(d: f64) -> bool",
            "Whether a decimal written in digits, or an f64, is small enough to have a nearest f32.",
        ),
        "f32_from_bits" => (
            "f32_from_bits(n: int) -> f32",
            "The f32 whose 32 bits, sign bit highest, are the number `n` from 0 to 4294967295. An error in the spec for bits that are an infinity or not a number.",
        ),
        "bits_of" => ("bits_of(x: f32) -> int", "The 32 bits of `x` as one number from 0 to 4294967295."),
        "to_big" => ("to_big(n: int) -> big", "The big equal to an int."),
        "big_of" => (
            "big_of(digits: text) -> big",
            "The big written out in a text of digits. Anything but the digits 0 to 9 is an error in the spec.",
        ),
        "to_int" => (
            "to_int(n: big) -> int",
            "The int equal to a big. An error in the spec for a big no int can hold; ask `fits_int` first.",
        ),
        "fits_int" => ("fits_int(n: big) -> bool", "Whether a big is small enough to be an int."),
        "to_f64" => (
            "to_f64(x: f32) -> f64\nto_f64(n: int) -> f64",
            "The f64 equal to an f32, or nearest to an int, ties to even.",
        ),
        _ => return None,
    })
}

fn signature(model: &Model, name: &str) -> Option<String> {
    let req = model.find(name)?;
    let params: Vec<String> = req.params.iter().map(|(n, t)| format!("{n}: {}", t.name)).collect();
    let keyword = if req.helper { "define" } else { "requirement" };
    Some(format!("{keyword} {}({}) -> {}", req.name, params.join(", "), req.ret.name))
}

/// The words whose meaning is not obvious from reading them.
fn keyword_help(word: &str) -> Option<(&'static str, &'static str)> {
    Some(match word {
        "match" => (
            "match VALUE | PATTERN -> RESULT | PATTERN | PATTERN -> RESULT | else -> RESULT",
            "Takes a value of a term with cases apart. A pattern is a case holding names, `_`, ints, texts, true, false or more cases. The first that fits is taken.",
        ),
        "let" => (
            "let NAME = VALUE in BODY\nlet PATTERN = VALUE else OTHERWISE in BODY",
            "Names a value. With a case for a pattern it takes the value apart, and gives what follows `else` when the pattern does not fit.",
        ),
        "where" => (
            "define NAME(PARAMETERS) -> TYPE where CONDITION = EXPRESSION",
            "The condition every call of a definition must keep. A call that breaks it is an error in the spec, and `shall hold` only tries inputs that keep it.",
        ),
        "with" => (
            "VALUE with FIELD = NEW, FIELD = NEW",
            "A copy of a value with some of its named fields changed. Every new value is worked out from the value as it was.",
        ),
        "_" => ("_", "In a pattern: fits any value and names nothing."),
        "big" => (
            "term NAME: big\nterm NAME: big, LO..HI",
            "A whole number of any size. Its arithmetic is that of an int, without the overflow. It is made with `to_big` or `big_of`, never mixed with an int, and the ends of its range are written as ints.",
        ),
        "f64" => (
            "term NAME: f64\nterm NAME: f64, LO..HI",
            "IEEE 754 double precision. It is made with `to_f64`, never mixed with an f32 or an int, and the ends of its range are written as f32s, with decimal points.",
        ),
        _ => return None,
    })
}

fn hover(open: &Open, word: &str) -> Json {
    let fenced = |code: &str, note: String| {
        json!({ "contents": { "kind": "markdown", "value": format!("```spec\n{code}\n```\n\n{note}") } })
    };
    if let Some((sig, help)) = builtin_help(word) {
        return fenced(sig, format!("{help} Built in."));
    }
    if let Some((shape, help)) = keyword_help(word) {
        return fenced(shape, help.to_string());
    }
    let (Some(doc), Some(model)) = (&open.analysis.doc, &open.analysis.model) else { return Json::Null };
    if let Some(term) = model.terms.iter().find(|t| t.name == word) {
        return fenced(&term.declaration(), format!("Defined under {}.", doc.section(term.line)));
    }
    if let Some(case) = model.cases.find(word) {
        if let Some(term) = model.terms.iter().find(|t| t.name == case.term) {
            return fenced(&term.declaration(), format!("A case of {}, defined under {}.", term.name, doc.section(term.line)));
        }
    }
    if let (Some(sig), Some(req)) = (signature(model, word), model.find(word)) {
        let examples = model.examples.iter().filter(|ex| model.reqs[ex.req].name == word).count();
        let note = format!(
            "Defined under {}. {} {}.",
            doc.section(req.line),
            examples,
            if examples == 1 { "example" } else { "examples" }
        );
        return fenced(&sig, note);
    }
    Json::Null
}

fn definition(open: &Open, uri: &str, word: &str) -> Json {
    let Some(model) = &open.analysis.model else { return Json::Null };
    let line = model
        .terms
        .iter()
        .find(|t| t.name == word)
        .map(|t| t.line)
        .or_else(|| model.find(word).map(|r| r.line));
    match line {
        Some(line) => json!({ "uri": uri, "range": name_range(&open.text, line, word) }),
        None => Json::Null,
    }
}

// Completion item kinds from the protocol.
const FUNCTION: u8 = 3;
const CLASS: u8 = 7;
const KEYWORD: u8 = 14;

fn defined_names(model: &Model) -> Vec<Json> {
    let mut out = Vec::new();
    for t in &model.terms {
        out.push(json!({ "label": t.name, "kind": CLASS, "detail": t.declaration() }));
    }
    for r in &model.reqs {
        out.push(json!({ "label": r.name, "kind": FUNCTION, "detail": signature(model, &r.name) }));
    }
    out
}

fn completion(open: &Open, row: usize, column: usize) -> Json {
    let line = row + 1;
    let in_spec = match &open.analysis.doc {
        Some(doc) => doc.spec_blocks.iter().any(|(a, b)| *a < line && line < *b),
        // The file is too broken to read; an unclosed block is the likely cause.
        None => true,
    };
    let after_backtick = matches!(word_at(&open.text, row, column), Some((_, Some('`'))));
    if !in_spec {
        // In prose, only offer names, and only inside backticks.
        return if after_backtick { json!(open.names) } else { json!([]) };
    }
    let mut items = open.names.clone();
    for word in [
        "term", "requirement", "define", "property", "example", "list", "of", "items", "for", "all", "if", "then", "else", "let", "in", "match", "where", "with", "and", "or",
        "not", "implies", "is", "rejected", "true", "false", "chars", "int", "f32", "big", "f64", "text", "bool",
    ] {
        items.push(json!({ "label": word, "kind": KEYWORD }));
    }
    for name in BUILTINS {
        let detail = builtin_help(name).map(|(sig, _)| sig);
        items.push(json!({ "label": name, "kind": FUNCTION, "detail": detail }));
    }
    json!(items)
}

fn symbols(open: &Open) -> Json {
    let (Some(doc), Some(model)) = (&open.analysis.doc, &open.analysis.model) else { return json!([]) };
    // Symbol kinds from the protocol.
    const CLASS: u8 = 5;
    const PROPERTY: u8 = 7;
    const FUNCTION: u8 = 12;
    let mut out: Vec<(usize, Json)> = Vec::new();
    let mut add = |line: usize, name: &str, kind: u8, detail: String| {
        out.push((
            line,
            json!({
                "name": name,
                "kind": kind,
                "detail": detail,
                "range": line_range(&open.text, line),
                "selectionRange": name_range(&open.text, line, name),
            }),
        ));
    };
    for t in &model.terms {
        add(t.line, &t.name, CLASS, t.declaration());
    }
    for r in &model.reqs {
        add(r.line, &r.name, FUNCTION, signature(model, &r.name).unwrap_or_default());
    }
    for p in &model.props {
        add(p.line, "property", PROPERTY, doc.section(p.line).to_string());
    }
    out.sort_by_key(|(line, _)| *line);
    json!(out.into_iter().map(|(_, symbol)| symbol).collect::<Vec<_>>())
}

// ---------------------------------------------------------------- the server

pub fn serve() -> i32 {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut out = std::io::stdout().lock();
    let mut docs: HashMap<String, Open> = HashMap::new();
    let mut shutting_down = false;

    while let Some(msg) = read_message(&mut input) {
        let method = msg["method"].as_str().unwrap_or("");
        let id = msg.get("id").cloned();
        let params = &msg["params"];
        let uri = params["textDocument"]["uri"].as_str().unwrap_or("").to_string();
        let row = params["position"]["line"].as_u64().unwrap_or(0) as usize;
        let column = params["position"]["character"].as_u64().unwrap_or(0) as usize;
        let word = || docs.get(&uri).and_then(|open| word_at(&open.text, row, column)).map(|(w, _)| w);

        let result = match method {
            "initialize" => json!({
                "capabilities": {
                    "positionEncoding": "utf-16",
                    "textDocumentSync": { "openClose": true, "change": 1 },
                    "hoverProvider": true,
                    "definitionProvider": true,
                    "documentSymbolProvider": true,
                    "completionProvider": { "triggerCharacters": ["`"] },
                },
                "serverInfo": { "name": "shall", "version": env!("CARGO_PKG_VERSION") },
            }),
            "shutdown" => {
                shutting_down = true;
                Json::Null
            }
            "exit" => return if shutting_down { 0 } else { 1 },
            "textDocument/didOpen" | "textDocument/didChange" => {
                let text = if method == "textDocument/didOpen" {
                    params["textDocument"]["text"].as_str()
                } else {
                    // Full-document sync: the last change holds the whole text.
                    params["contentChanges"].as_array().and_then(|c| c.last()).and_then(|c| c["text"].as_str())
                };
                if let Some(text) = text {
                    let analysis = analyze(text);
                    let names = match &analysis.model {
                        Some(model) => defined_names(model),
                        None => docs.get(&uri).map(|old| old.names.clone()).unwrap_or_default(),
                    };
                    let open = Open { text: text.to_string(), analysis, names };
                    let found = diagnostics(&open);
                    docs.insert(uri.clone(), open);
                    let params = json!({ "uri": uri, "diagnostics": found });
                    send(&mut out, json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": params }));
                }
                continue;
            }
            "textDocument/didClose" => {
                docs.remove(&uri);
                let params = json!({ "uri": uri, "diagnostics": [] });
                send(&mut out, json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": params }));
                continue;
            }
            "textDocument/hover" => match (docs.get(&uri), word()) {
                (Some(open), Some(w)) => hover(open, &w),
                _ => Json::Null,
            },
            "textDocument/definition" => match (docs.get(&uri), word()) {
                (Some(open), Some(w)) => definition(open, &uri, &w),
                _ => Json::Null,
            },
            "textDocument/completion" => match docs.get(&uri) {
                Some(open) => completion(open, row, column),
                None => json!([]),
            },
            "textDocument/documentSymbol" => match docs.get(&uri) {
                Some(open) => symbols(open),
                None => json!([]),
            },
            _ => {
                // Requests get an answer; notifications we do not know are ignored.
                if let Some(id) = id {
                    let error = json!({ "code": -32601, "message": format!("shall does not handle {method}") });
                    send(&mut out, json!({ "jsonrpc": "2.0", "id": id, "error": error }));
                }
                continue;
            }
        };
        if let Some(id) = id {
            send(&mut out, json!({ "jsonrpc": "2.0", "id": id, "result": result }));
        }
    }
    1
}
