mod ast;
mod check;
mod doc;
mod eval;
mod gen;
mod host;
mod lex;
mod lsp;
mod parse;
mod selfcheck;
mod wire;

use ast::*;
use check::{Example, Model, Req};
use doc::Doc;
use eval::{Interp, Stop};
use gen::Rng;
use serde_json::{json, Value as Json};
use std::collections::HashSet;
use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const USAGE: &str = "\
shall: executable requirements in Markdown

  shall hold   FILE                      check the spec itself: types, examples, properties
  shall match  FILE -- COMMAND...        check an implementation against the spec
  shall give   FILE REQUIREMENT ARG...   compute one answer from the spec
  shall decide FILE                      list the open questions
  shall lsp                              run as a language server on stdin/stdout

Options for hold and match:
  --cases N      generated inputs per requirement and property (default: up
                 to 10000, stopping early after a few seconds on a slow spec)
  --seed N       repeat an earlier run exactly
  --only NAME    match a single requirement

`check`, `verify`, `eval` and `open` are accepted for hold, match, give and decide.";

fn main() {
    // Requirements may recurse deeply, so run on a thread with a large stack.
    let worker = std::thread::Builder::new().stack_size(512 << 20).spawn(run).expect("a thread");
    std::process::exit(worker.join().unwrap_or(101));
}

fn run() -> i32 {
    // Output piped into something like `head` may be cut short; stop quietly.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.to_string().contains("Broken pipe") {
            std::process::exit(141);
        }
        default_hook(info);
    }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("hold" | "check") => hold(&args[1..]),
        Some("match" | "verify") => matching(&args[1..]),
        Some("give" | "eval") => give(&args[1..]),
        Some("decide" | "open") => decide(&args[1..]),
        Some("lsp") => lsp::serve(),
        // Not in the help: answers docs/reqs/tokenizer.req.md from the real tokenizer.
        Some("self") => selfcheck::serve(),
        Some("version" | "--version" | "-V") => {
            println!("shall {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("help" | "--help" | "-h") => {
            println!("{USAGE}");
            0
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

// ---------------------------------------------------------------- options

struct Opts {
    file: String,
    cases: usize,
    /// Whether --cases was given. If so, every case runs however long it takes.
    exact: bool,
    seed: u64,
    only: Option<String>,
    command: Vec<String>,
}

fn opts(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts { file: String::new(), cases: 10_000, exact: false, seed: 0, only: None, command: Vec::new() };
    let mut seed = None;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let mut value = |name: &str| {
            i += 1;
            args.get(i).cloned().ok_or(format!("{name} needs a value"))
        };
        match flag {
            "--" => {
                o.command = args[i + 1..].to_vec();
                break;
            }
            "--cases" => {
                o.cases = value("--cases")?.replace([',', '_'], "").parse().map_err(|_| "--cases needs a number")?;
                o.exact = true;
            }
            "--seed" => seed = Some(value("--seed")?.parse().map_err(|_| "--seed needs a number")?),
            "--only" => o.only = Some(value("--only")?),
            other => files.push(other.to_string()),
        }
        i += 1;
    }
    if files.len() != 1 {
        return Err("give exactly one spec file".to_string());
    }
    o.file = files.remove(0);
    o.seed = seed.unwrap_or_else(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        now.map(|d| d.subsec_nanos() as u64 % 1_000_000).unwrap_or(1)
    });
    Ok(o)
}

// ---------------------------------------------------------------- loading

struct Loaded {
    doc: Doc,
    model: Model,
}

fn let_names(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        Kind::Lit(_) | Kind::Var(_) | Kind::Host => {}
        Kind::Call(_, args) | Kind::List(args) => args.iter().for_each(|a| let_names(a, out)),
        Kind::Neg(a) | Kind::Not(a) => let_names(a, out),
        Kind::Bin(_, a, b) => {
            let_names(a, out);
            let_names(b, out);
        }
        Kind::If(a, b, c) => {
            let_names(a, out);
            let_names(b, out);
            let_names(c, out);
        }
        Kind::Let(name, a, b) => {
            out.insert(name.clone());
            let_names(a, out);
            let_names(b, out);
        }
        Kind::Match(subject, arms, otherwise) => {
            let_names(subject, out);
            for arm in arms {
                out.extend(arm.binds.iter().cloned());
                let_names(&arm.body, out);
            }
            if let Some(e) = otherwise {
                let_names(e, out);
            }
        }
    }
}

/// Everything prose is allowed to mention in backticks.
fn known_names(m: &Model) -> HashSet<String> {
    let mut known: HashSet<String> = HashSet::new();
    known.extend(["int", "f32", "text", "bool", "list", "of", "items", "spec", "result"].map(String::from));
    known.extend(check::BUILTINS.map(String::from));
    known.extend(m.terms.iter().map(|t| t.name.clone()));
    known.extend(m.cases.all.iter().map(|c| c.name.clone()));
    for r in &m.reqs {
        known.insert(r.name.clone());
        known.extend(r.params.iter().map(|(n, _)| n.clone()));
        let_names(&r.body, &mut known);
    }
    for p in &m.props {
        known.extend(p.vars.iter().map(|(n, _)| n.clone()));
    }
    known
}

/// Everything that can be learned from a file's text without running it.
pub struct Analysis {
    pub doc: Option<Doc>,
    pub model: Option<Model>,
    pub diags: Vec<Diag>,
}

pub fn analyze(text: &str) -> Analysis {
    let doc = match doc::read(text) {
        Ok(d) => d,
        Err(d) => return Analysis { doc: None, model: None, diags: vec![d] },
    };
    if doc.blocks == 0 {
        return Analysis { doc: Some(doc), model: None, diags: Vec::new() };
    }
    let spec = match parse::parse_spec(&doc.source) {
        Ok(s) => s,
        Err(d) => return Analysis { doc: Some(doc), model: None, diags: vec![d] },
    };
    let model = match check::check(spec, &doc.tables) {
        Ok(mut m) => {
            m.python = doc.python.clone();
            m
        }
        Err(diags) => return Analysis { doc: Some(doc), model: None, diags },
    };
    let known = known_names(&model);
    let mut diags = Vec::new();
    for (line, name) in &doc.mentions {
        if !known.contains(name) && !parse::is_reserved(name) {
            let msg = format!("the text mentions `{name}`, but the spec defines nothing by that name");
            diags.push(Diag::new(*line, msg));
        }
    }
    Analysis { doc: Some(doc), model: Some(model), diags }
}

fn load(file: &str) -> Option<Loaded> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{file}: {e}");
            return None;
        }
    };
    let a = analyze(&text);
    for d in &a.diags {
        match a.doc.as_ref().map(|x| x.section(d.line)) {
            Some(section) if !section.is_empty() => eprintln!("{file}:{} ({section}): {}", d.line, d.msg),
            _ => eprintln!("{file}:{}: {}", d.line, d.msg),
        }
    }
    if !a.diags.is_empty() {
        return None;
    }
    match (a.doc, a.model) {
        (Some(doc), Some(model)) => Some(Loaded { doc, model }),
        _ => {
            eprintln!("{file}: no ```spec blocks found");
            None
        }
    }
}

// ---------------------------------------------------------------- shared helpers

/// What a requirement does with an input: gives a value or refuses it.
enum Outcome {
    Value(Value),
    Rejected,
}

impl Outcome {
    fn agrees(&self, other: &Outcome) -> bool {
        match (self, other) {
            (Outcome::Value(a), Outcome::Value(b)) => a.same(b),
            (Outcome::Rejected, Outcome::Rejected) => true,
            _ => false,
        }
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Outcome::Value(v) => write!(f, "{v}"),
            Outcome::Rejected => write!(f, "rejected"),
        }
    }
}

/// Runs the spec on an input. Err means the spec itself is broken there.
fn outcome(it: &Interp, req: &Req, args: &[Value]) -> Result<Outcome, String> {
    match it.invoke(req, args) {
        Ok(v) => Ok(Outcome::Value(v)),
        Err(Stop::Rejected(_)) => Ok(Outcome::Rejected),
        Err(Stop::Fault { line, msg }) => Err(format!("{msg} (line {line})")),
    }
}

fn constant(it: &Interp, e: &Expr) -> Result<Value, String> {
    match it.eval(e, &mut Vec::new()) {
        Ok(v) => Ok(v),
        Err(Stop::Fault { msg, .. }) | Err(Stop::Rejected(msg)) => Err(msg),
    }
}

fn example_args(it: &Interp, ex: &Example) -> Result<Vec<Value>, String> {
    ex.args.iter().map(|a| constant(it, a)).collect()
}

fn bindings(names: &[&str], vals: &[Value]) -> String {
    let parts: Vec<String> = names.iter().zip(vals).map(|(n, v)| format!("{n}={v}")).collect();
    parts.join(", ")
}

fn show_call(req: &Req, args: &[Value]) -> String {
    let names: Vec<&str> = req.params.iter().map(|(n, _)| n.as_str()).collect();
    format!("{}({})", req.name, bindings(&names, args))
}

fn noun(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", count(n), if n == 1 { one } else { many })
}

fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// All valid inputs if they can be listed, otherwise `cases` generated ones.
fn inputs(types: &[&Type], cases: usize, rng: &mut Rng, known: &Cases) -> (Vec<Vec<Value>>, bool) {
    match gen::enumerate(types, 200_000) {
        Some(all) => (all, true),
        None => ((0..cases).map(|_| gen::args(types, rng, known)).collect(), false),
    }
}

/// How long one check may spend on generated inputs before settling for
/// those it has tried. Checks that try every possible input always finish.
pub const HOLD_LIMIT: Duration = Duration::from_secs(2);
const MATCH_LIMIT: Duration = Duration::from_secs(5);

/// Runs `check` on each input until one fails or the time runs out.
/// Returns how many were tried and the first failure.
pub fn sweep(
    all: &[Vec<Value>],
    limit: Option<Duration>,
    mut check: impl FnMut(&[Value]) -> Option<String>,
) -> (usize, Option<String>) {
    let start = Instant::now();
    for (i, vals) in all.iter().enumerate() {
        if let Some(why) = check(vals) {
            return (i + 1, Some(why));
        }
        if limit.is_some_and(|l| i % 8 == 7 && start.elapsed() > l) {
            return (i + 1, None);
        }
    }
    (all.len(), None)
}

fn coverage(tried: usize, of: usize, every: bool) -> String {
    if every {
        format!("all {} possible inputs", count(tried))
    } else if tried < of {
        format!("{} generated inputs (stopped at the time limit; --cases N runs exactly N)", count(tried))
    } else {
        format!("{} generated inputs", count(tried))
    }
}

// ---------------------------------------------------------------- hold

fn hold(args: &[String]) -> i32 {
    let o = match opts(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("shall hold: {e}");
            return 2;
        }
    };
    let Some(l) = load(&o.file) else { return 1 };
    let m = &l.model;
    let it = Interp::new(m);
    let mut rng = Rng::new(o.seed);
    let mut problems = 0;

    println!(
        "{}: {}, {}, {}, {}, {}",
        o.file,
        noun(m.terms.len(), "term", "terms"),
        noun(m.reqs.iter().filter(|r| !r.helper).count(), "requirement", "requirements"),
        noun(m.reqs.iter().filter(|r| r.helper).count(), "definition", "definitions"),
        noun(m.props.len(), "property", "properties"),
        noun(m.examples.len(), "example", "examples")
    );

    if !m.examples.is_empty() {
        println!("\nExamples");
        let mut held = 0;
        for ex in &m.examples {
            let req = &m.reqs[ex.req];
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
            match verdict {
                Ok(()) => held += 1,
                Err(why) => {
                    problems += 1;
                    println!("  ✗ line {}: {why}", ex.line);
                }
            }
        }
        if held > 0 {
            println!("  ✓ {held} of {} hold", m.examples.len());
        }
    }

    if !m.props.is_empty() {
        println!("\nProperties");
        for p in &m.props {
            let types: Vec<&Type> = p.vars.iter().map(|(_, t)| t).collect();
            let names: Vec<&str> = p.vars.iter().map(|(n, _)| n.as_str()).collect();
            let label = format!("{} (line {})", l.doc.section(p.line), p.line);
            let (all, every) = inputs(&types, o.cases, &mut rng, &m.cases);
            let limit = (!every && !o.exact).then_some(HOLD_LIMIT);
            let (tried, failure) = sweep(&all, limit, |vals| {
                let mut env = p.vars.iter().map(|(n, _)| n.as_str()).zip(vals.iter().cloned()).collect();
                match it.eval(&p.body, &mut env) {
                    Ok(Value::Bool(true)) => None,
                    Ok(_) => Some(format!("fails for {}", bindings(&names, vals))),
                    Err(Stop::Fault { line, msg }) => {
                        Some(format!("cannot be computed for {}: {msg} (line {line})", bindings(&names, vals)))
                    }
                    Err(Stop::Rejected(msg)) => Some(msg),
                }
            });
            match failure {
                None if every => println!("  ✓ {label}: proved by checking {}", coverage(tried, all.len(), true)),
                None => println!("  ✓ {label}: holds for {}", coverage(tried, all.len(), false)),
                Some(why) => {
                    problems += 1;
                    println!("  ✗ {label}: {why}");
                }
            }
        }
    }

    println!("\nRequirements and definitions");
    for req in &m.reqs {
        let types: Vec<&Type> = req.params.iter().map(|(_, t)| t).collect();
        let (all, every) = inputs(&types, o.cases, &mut rng, &m.cases);
        let limit = (!every && !o.exact).then_some(HOLD_LIMIT);
        let (tried, failure) = sweep(&all, limit, |vals| {
            outcome(&it, req, vals).err().map(|why| format!("{}: {why}", show_call(req, vals)))
        });
        match failure {
            None => println!("  ✓ {}: gives an answer for {}", req.name, coverage(tried, all.len(), every)),
            Some(why) => {
                problems += 1;
                println!("  ✗ {why}");
            }
        }
    }

    if !l.doc.open.is_empty() {
        println!("\nOpen questions (`shall match` will not run until these are decided)");
        for (line, question) in &l.doc.open {
            println!("  ? line {line}: {question}");
        }
    }

    if problems == 0 {
        println!("\nThe spec holds.");
        0
    } else {
        println!("\n{} in the spec.", noun(problems, "problem", "problems"));
        1
    }
}

// ---------------------------------------------------------------- match

struct Case {
    req: usize,
    args: Vec<Value>,
    want: Outcome,
}

/// Reads what the implementation said about one case.
/// Reads a value typed on the command line. Unlike the wire format, an f32
/// here is an ordinary number.
fn typed(base: &Base, cases: &Cases, j: &Json) -> Option<Value> {
    let all = |items: &[Json], item: &dyn Fn(usize, &Json) -> Option<Value>| {
        items.iter().enumerate().map(|(i, each)| item(i, each)).collect::<Option<Vec<Value>>>().map(std::rc::Rc::new)
    };
    match base {
        Base::Int => j.as_i64().map(Value::Int),
        Base::F32 => j.as_f64().map(|x| Value::F32(x as f32)).filter(|v| matches!(v, Value::F32(x) if x.is_finite())),
        Base::Text => j.as_str().map(|s| Value::Text(s.to_string())),
        Base::Bool => j.as_bool().map(Value::Bool),
        Base::List(item) => all(j.as_array()?, &|_, each| typed(item, cases, each)).map(Value::List),
        Base::Case(term) => {
            let (name, values) = j.as_object().filter(|o| o.len() == 1)?.iter().next()?;
            let case = cases.find(name).filter(|c| *c.term == **term)?;
            let values = values.as_array().filter(|v| v.len() == case.fields.len())?;
            all(values, &|i, each| typed(&case.fields[i].base, cases, each)).map(|v| Value::Case(name.as_str().into(), v))
        }
        Base::Any => None,
    }
}

fn reply_outcome(base: &Base, cases: &Cases, reply: Option<&Json>) -> Result<Outcome, String> {
    let Some(j) = reply else { return Err("no reply".to_string()) };
    if j.get("rejected").and_then(|r| r.as_bool()) == Some(true) {
        return Ok(Outcome::Rejected);
    }
    if let Some(ok) = j.get("ok") {
        return wire::from_json(base, cases, ok).map(Outcome::Value);
    }
    match j.get("error") {
        Some(e) => Err(format!("error: {}", e.as_str().map(String::from).unwrap_or(e.to_string()))),
        None => Err("a reply with neither `ok` nor `rejected`".to_string()),
    }
}

fn matching(args: &[String]) -> i32 {
    let o = match opts(args) {
        Ok(o) if !o.command.is_empty() => o,
        Ok(_) => {
            eprintln!("shall match: give the implementation's command after `--`");
            return 2;
        }
        Err(e) => {
            eprintln!("shall match: {e}");
            return 2;
        }
    };
    let Some(l) = load(&o.file) else { return 1 };
    if !l.doc.open.is_empty() {
        eprintln!("{}: decide these open questions before matching an implementation:", o.file);
        for (line, question) in &l.doc.open {
            eprintln!("  ? line {line}: {question}");
        }
        return 1;
    }
    let m = &l.model;
    let it = Interp::new(m);
    let mut rng = Rng::new(o.seed);

    if let Some(only) = &o.only {
        if !m.find(only).is_some_and(|r| !r.helper) {
            eprintln!("{}: there is no requirement called `{only}`", o.file);
            return 2;
        }
    }

    // Build every case, computing the expected answer from the spec.
    let mut cases: Vec<Case> = Vec::new();
    let mut every = vec![false; m.reqs.len()];
    for (idx, req) in m.reqs.iter().enumerate() {
        // Definitions are the spec's own vocabulary; implementations are not asked for them.
        if req.helper || o.only.as_ref().is_some_and(|only| *only != req.name) {
            continue;
        }
        let types: Vec<&Type> = req.params.iter().map(|(_, t)| t).collect();
        let mut all: Vec<Vec<Value>> = Vec::new();
        for ex in m.examples.iter().filter(|ex| ex.req == idx) {
            match example_args(&it, ex) {
                Ok(vals) => all.push(vals),
                Err(why) => {
                    eprintln!("{}:{}: {why}; run `shall hold` first", o.file, ex.line);
                    return 1;
                }
            }
        }
        match gen::enumerate(&types, 200_000) {
            Some(valid) => {
                every[idx] = true;
                all.extend(valid);
                // Listing covers the valid inputs; add a few invalid ones per parameter.
                for i in 0..types.len() {
                    for _ in 0..4 {
                        if let Some(bad) = gen::outside(types[i], &mut rng, &m.cases) {
                            let mut vals = gen::args(&types, &mut rng, &m.cases);
                            vals[i] = bad;
                            all.push(vals);
                        }
                    }
                }
            }
            None => {
                for _ in 0..o.cases {
                    let mut vals = gen::args(&types, &mut rng, &m.cases);
                    if !types.is_empty() && rng.chance(0.05) {
                        let i = rng.below(types.len() as u64) as usize;
                        if let Some(bad) = gen::outside(types[i], &mut rng, &m.cases) {
                            vals[i] = bad;
                        }
                    }
                    all.push(vals);
                }
            }
        }
        // Working out the expected answers is the slow part for a spec that
        // searches. Unless --cases was given, stop adding generated cases
        // once this requirement has used its share of time.
        let started = Instant::now();
        let limited = !every[idx] && !o.exact;
        for vals in all {
            if limited && started.elapsed() > MATCH_LIMIT {
                break;
            }
            match outcome(&it, req, &vals) {
                Ok(want) => cases.push(Case { req: idx, args: vals, want }),
                Err(why) => {
                    eprintln!("{}: the spec fails for {}: {why}", o.file, show_call(req, &vals));
                    eprintln!("run `shall hold {}` and fix the spec first", o.file);
                    return 1;
                }
            }
        }
    }

    // Send every case to the implementation and collect its replies.
    let mut payload = String::new();
    for (id, case) in cases.iter().enumerate() {
        let args: Vec<Json> = case.args.iter().map(wire::to_json).collect();
        payload.push_str(&json!({ "id": id, "requirement": m.reqs[case.req].name, "args": args }).to_string());
        payload.push('\n');
    }
    let mut child = match Command::new(&o.command[0])
        .args(&o.command[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("shall match: could not start `{}`: {e}", o.command[0]);
            return 2;
        }
    };
    let mut stdin = child.stdin.take().expect("piped");
    // Write from another thread so a full pipe in either direction cannot stall us.
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(payload.as_bytes());
    });
    let mut replies: Vec<Option<Json>> = vec![None; cases.len()];
    let mut stray: Option<String> = None;
    for line in BufReader::new(child.stdout.take().expect("piped")).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let parsed = serde_json::from_str::<Json>(&line).ok();
        let id = parsed.as_ref().and_then(|j| j.get("id")).and_then(|x| x.as_u64()).map(|x| x as usize);
        match (parsed, id) {
            (Some(j), Some(id)) if id < replies.len() => replies[id] = Some(j),
            _ => {
                stray.get_or_insert(line);
            }
        }
    }
    let _ = writer.join();
    let status = child.wait();

    // Compare.
    println!("{} against `{}` (seed {})\n", o.file, o.command.join(" "), o.seed);
    let width = m.reqs.iter().map(|r| r.name.len()).max().unwrap_or(0);
    let mut all_match = true;
    for (idx, req) in m.reqs.iter().enumerate() {
        let mine: Vec<usize> = (0..cases.len()).filter(|i| cases[*i].req == idx).collect();
        if mine.is_empty() {
            continue;
        }
        // (how the call reads, what was expected, what came back)
        let mut misses: Vec<(String, String, String)> = Vec::new();
        for i in &mine {
            let case = &cases[*i];
            let got = reply_outcome(&req.ret.base, &m.cases, replies[*i].as_ref());
            if !matches!(&got, Ok(g) if g.agrees(&case.want)) {
                let got = got.map(|g| g.to_string()).unwrap_or_else(|why| why);
                misses.push((show_call(req, &case.args), case.want.to_string(), got));
            }
        }
        let note = if every[idx] { " (every valid input)" } else { "" };
        if misses.is_empty() {
            println!("  ✓ {:<width$}  {} of {} match{note}", req.name, count(mine.len()), count(mine.len()));
            continue;
        }
        all_match = false;
        println!(
            "  ✗ {:<width$}  {} of {} match{note}",
            req.name,
            count(mine.len() - misses.len()),
            count(mine.len())
        );
        // Show the shortest failures: they are the easiest to reason about.
        misses.sort_by_key(|(call, _, _)| call.chars().count());
        for (call, want, got) in misses.iter().take(3) {
            println!("      {call}");
            println!("        expected  {want}");
            println!("        got       {got}");
        }
        if misses.len() > 3 {
            println!("      ... and {} more", count(misses.len() - 3));
        }
    }

    if let Some(line) = stray {
        let shown: String = line.chars().take(120).collect();
        println!("\nThe implementation printed a line that is not a reply: {shown}");
    }
    if let Ok(status) = status {
        if !status.success() {
            println!("\nThe implementation exited with {status}.");
        }
    }
    if all_match {
        println!("\nThe implementation matches the spec on every input tried.");
        0
    } else {
        println!("\nThe implementation does not match the spec. Repeat this run with --seed {}.", o.seed);
        1
    }
}

// ---------------------------------------------------------------- give

fn give(args: &[String]) -> i32 {
    let [file, name, raw @ ..] = args else {
        eprintln!("usage: shall give FILE REQUIREMENT ARG...");
        return 2;
    };
    let Some(l) = load(file) else { return 1 };
    let Some(req) = l.model.find(name) else {
        let names: Vec<&str> = l.model.reqs.iter().map(|r| r.name.as_str()).collect();
        eprintln!("{file}: there is no requirement called `{name}`; it defines {}", names.join(", "));
        return 2;
    };
    if raw.len() != req.params.len() {
        let params: Vec<String> = req.params.iter().map(|(n, t)| format!("{n}: {}", t.name)).collect();
        eprintln!("`{name}` takes {} arguments ({})", params.len(), params.join(", "));
        return 2;
    }
    let mut vals = Vec::new();
    for (text, (pname, ty)) in raw.iter().zip(&req.params) {
        let parsed = match &ty.base {
            Base::Int => text.parse().ok().map(Value::Int),
            Base::F32 => text.parse().ok().filter(|x: &f32| x.is_finite()).map(Value::F32),
            Base::Text => Some(Value::Text(text.clone())),
            Base::Bool => text.parse().ok().map(Value::Bool),
            // A list or a case is written as JSON, for example '["..#", "..."]',
            // '[1, 2, 3]' or '{"Add": [1, 2]}'.
            base => serde_json::from_str::<Json>(text).ok().and_then(|j| typed(base, &l.model.cases, &j)),
        };
        match parsed {
            Some(v) => vals.push(v),
            None => {
                eprintln!("`{text}` is not {} {} for `{pname}`", if ty.base == Base::Int { "an" } else { "a" }, ty.base);
                return 2;
            }
        }
    }
    match Interp::new(&l.model).invoke(req, &vals) {
        Ok(v) => {
            println!("{v}");
            0
        }
        Err(Stop::Rejected(why)) => {
            println!("rejected: {why}");
            0
        }
        Err(Stop::Fault { line, msg }) => {
            eprintln!("{file}:{line}: the spec fails on this input: {msg}");
            1
        }
    }
}

// ---------------------------------------------------------------- decide

fn decide(args: &[String]) -> i32 {
    let [file] = args else {
        eprintln!("usage: shall decide FILE");
        return 2;
    };
    let Some(l) = load(file) else { return 1 };
    if l.doc.open.is_empty() {
        println!("{file}: nothing left to decide.");
        return 0;
    }
    println!("{file}: {} to decide", count(l.doc.open.len()));
    for (line, question) in &l.doc.open {
        match l.doc.section(*line) {
            "" => println!("  ? line {line}: {question}"),
            section => println!("  ? line {line} ({section}): {question}"),
        }
    }
    1
}
