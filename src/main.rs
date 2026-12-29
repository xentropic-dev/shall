mod ast;
mod big;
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
        Kind::LetCase(pat, a, otherwise, b) => {
            let mut named = Vec::new();
            pat.names(&mut named);
            out.extend(named.into_iter().map(String::from));
            let_names(a, out);
            let_names(b, out);
            if let Some(e) = otherwise {
                let_names(e, out);
            }
        }
        Kind::Field(a, _) => let_names(a, out),
        Kind::With(a, fields) => {
            let_names(a, out);
            fields.iter().for_each(|(_, e)| let_names(e, out));
        }
        Kind::Match(subject, arms, otherwise) => {
            let_names(subject, out);
            for arm in arms {
                let mut named = Vec::new();
                arm.pats.iter().for_each(|p| p.names(&mut named));
                out.extend(named.into_iter().map(String::from));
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
    known.extend(["int", "f32", "big", "f64", "text", "bool", "list", "of", "items", "spec", "result", "_"].map(String::from));
    known.extend(check::BUILTINS.map(String::from));
    known.extend(m.terms.iter().map(|t| t.name.clone()));
    known.extend(m.cases.all.iter().map(|c| c.name.clone()));
    known.extend(m.cases.all.iter().flat_map(|c| c.names.iter().cloned()));
    for r in &m.reqs {
        known.insert(r.name.clone());
        known.extend(r.params.iter().map(|(n, _)| n.clone()));
        let_names(&r.body, &mut known);
        if let Some(cond) = &r.cond {
            let_names(cond, &mut known);
        }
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

/// What a check makes of one input.
pub enum Verdict {
    Held,
    /// The input breaks the condition a definition gives after `where`, so
    /// the definition says nothing about it. It does not count as tried.
    PassedOver,
    Failed(String),
}

pub struct Swept {
    /// How many inputs were tried, not counting those passed over.
    pub tried: usize,
    pub passed_over: usize,
    /// Whether the time ran out before the inputs did.
    pub cut_short: bool,
    pub failure: Option<String>,
}

/// Runs `check` on each input until one fails, `most` have been tried or
/// the time runs out.
pub fn sweep(
    all: &[Vec<Value>],
    most: usize,
    limit: Option<Duration>,
    mut check: impl FnMut(&[Value]) -> Verdict,
) -> Swept {
    let start = Instant::now();
    let mut swept = Swept { tried: 0, passed_over: 0, cut_short: false, failure: None };
    for (i, vals) in all.iter().enumerate() {
        if swept.tried >= most {
            break;
        }
        match check(vals) {
            Verdict::Held => swept.tried += 1,
            Verdict::PassedOver => swept.passed_over += 1,
            Verdict::Failed(why) => {
                swept.tried += 1;
                swept.failure = Some(why);
                break;
            }
        }
        if limit.is_some_and(|l| i % 8 == 7 && i + 1 < all.len() && start.elapsed() > l) {
            swept.cut_short = true;
            break;
        }
    }
    swept
}

/// For each input wanted for a definition with a condition, how many are
/// generated in the hope that enough of them keep it.
const DRAWS: usize = 10;

/// The inputs to try a requirement or definition on, whether they are all
/// there are, and how many of them to try at most.
pub fn inputs_for(req: &Req, cases: usize, rng: &mut Rng, known: &Cases) -> (Vec<Vec<Value>>, bool, usize) {
    let types: Vec<&Type> = req.params.iter().map(|(_, t)| t).collect();
    let draws = if req.cond.is_some() { cases.saturating_mul(DRAWS) } else { cases };
    let (all, every) = inputs(&types, draws, rng, known);
    let most = if every { all.len() } else { cases };
    (all, every, most)
}

/// Whether a requirement or definition gives an answer for an input.
/// A failure says why not, without naming the call.
pub fn answers(it: &Interp, req: &Req, vals: &[Value]) -> Verdict {
    match it.meets(req, vals) {
        Ok(true) => {}
        Ok(false) => return Verdict::PassedOver,
        Err(Stop::Fault { line, msg }) => {
            return Verdict::Failed(format!("its condition cannot be worked out: {msg} (line {line})"))
        }
        Err(Stop::Rejected(msg)) => return Verdict::Failed(msg),
    }
    match outcome(it, req, vals) {
        Ok(_) => Verdict::Held,
        Err(why) => Verdict::Failed(why),
    }
}

/// What to say when no input tried keeps a definition's condition.
pub fn none_met(req: &Req, looked_at: usize) -> String {
    format!(
        "none of the {} tried {} the condition of `{}`, so nothing was checked",
        noun(looked_at, "input", "inputs"),
        if looked_at == 1 { "meets" } else { "meet" },
        req.name
    )
}

fn coverage(tried: usize, cut_short: bool, every: bool) -> String {
    if every {
        format!("all {} possible inputs", count(tried))
    } else if cut_short {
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
            let swept = sweep(&all, all.len(), limit, |vals| {
                let mut env = p.vars.iter().map(|(n, _)| n.as_str()).zip(vals.iter().cloned()).collect();
                match it.eval(&p.body, &mut env) {
                    Ok(Value::Bool(true)) => Verdict::Held,
                    Ok(_) => Verdict::Failed(format!("fails for {}", bindings(&names, vals))),
                    Err(Stop::Fault { line, msg }) => {
                        Verdict::Failed(format!("cannot be computed for {}: {msg} (line {line})", bindings(&names, vals)))
                    }
                    Err(Stop::Rejected(msg)) => Verdict::Failed(msg),
                }
            });
            match swept.failure {
                None if every => println!("  ✓ {label}: proved by checking {}", coverage(swept.tried, false, true)),
                None => println!("  ✓ {label}: holds for {}", coverage(swept.tried, swept.cut_short, false)),
                Some(why) => {
                    problems += 1;
                    println!("  ✗ {label}: {why}");
                }
            }
        }
    }

    println!("\nRequirements and definitions");
    for req in &m.reqs {
        let (all, every, most) = inputs_for(req, o.cases, &mut rng, &m.cases);
        let limit = (!every && !o.exact).then_some(HOLD_LIMIT);
        let swept = sweep(&all, most, limit, |vals| match answers(&it, req, vals) {
            Verdict::Failed(why) => Verdict::Failed(format!("{}: {why}", show_call(req, vals))),
            other => other,
        });
        // Inputs that break a definition's condition were passed over. If
        // that was all of them, nothing was checked.
        let kept = if req.cond.is_some() { " that meet its condition" } else { "" };
        match swept.failure {
            None if req.cond.is_some() && swept.tried == 0 => {
                problems += 1;
                println!("  ✗ {}", none_met(req, swept.passed_over));
            }
            None => {
                let covered = coverage(swept.tried, swept.cut_short, every);
                println!("  ✓ {}: gives an answer for {covered}{kept}", req.name);
            }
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
        // A big is a number, or its digits in quotes when it is too long for one.
        Base::Big => match j.as_str() {
            Some(digits) => big::Big::from_signed(digits).map(Value::Big),
            None => j.as_i64().map(|n| Value::Big(big::Big::from_int(n))),
        },
        Base::F64 => j.as_f64().filter(|x| x.is_finite()).map(Value::F64),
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
            Base::Big => big::Big::from_signed(text).map(Value::Big),
            Base::F64 => text.parse().ok().filter(|x: &f64| x.is_finite()).map(Value::F64),
            Base::Text => Some(Value::Text(text.clone())),
            Base::Bool => text.parse().ok().map(Value::Bool),
            // A list or a case is written as JSON, for example '["..#", "..."]',
            // '[1, 2, 3]' or '{"Add": [1, 2]}'.
            base => serde_json::from_str::<Json>(text).ok().and_then(|j| typed(base, &l.model.cases, &j)),
        };
        match parsed {
            Some(v) => vals.push(v),
            None => {
                eprintln!("`{text}` is not {} {} for `{pname}`", if matches!(ty.base, Base::Int | Base::F64) { "an" } else { "a" }, ty.base);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// What `shall hold` finds for one definition of a spec: how many inputs
    /// it tried, how many it passed over, and the problem it reports if any.
    fn held(source: &str, name: &str, cases: usize) -> (Swept, bool, Option<String>) {
        let text = format!("```spec\n{source}\n```\n");
        let analysis = analyze(&text);
        let model = analysis.model.unwrap_or_else(|| panic!("{}", analysis.diags[0].msg));
        let it = Interp::new(&model);
        let req = model.find(name).expect("defined");
        let (all, every, most) = inputs_for(req, cases, &mut Rng::new(11), &model.cases);
        let swept = sweep(&all, most, None, |vals| answers(&it, req, vals));
        let problem = match &swept.failure {
            Some(why) => Some(why.clone()),
            None if req.cond.is_some() && swept.tried == 0 => Some(none_met(req, swept.passed_over)),
            None => None,
        };
        (swept, every, problem)
    }

    const SMALL: &str = "term Small: int, 0..3\n";

    /// Inputs that break a condition are neither tried nor a problem, and
    /// when every input can be listed the count is of those that keep it.
    #[test]
    fn hold_passes_over_inputs_that_break_a_condition() {
        let spec = format!("{SMALL}define gap(a: Small, b: Small) -> int where b < a = 6 / (a - b)");
        let (swept, every, problem) = held(&spec, "gap", 1_000);
        assert!(every);
        assert_eq!((swept.tried, swept.passed_over), (6, 10));
        assert_eq!(problem, None);
    }

    /// Without the condition the same definition has inputs with no answer.
    #[test]
    fn hold_reports_what_a_condition_would_have_ruled_out() {
        let spec = format!("{SMALL}define gap(a: Small, b: Small) -> int = 6 / (a - b)");
        let (_, _, problem) = held(&spec, "gap", 1_000);
        assert_eq!(problem.as_deref(), Some("division by zero (line 3)"));
    }

    #[test]
    fn hold_still_reports_a_fault_on_an_input_that_keeps_the_condition() {
        let spec = format!("{SMALL}define gap(a: Small, b: Small) -> int where b <= a = 6 / (a - b)");
        let (swept, _, problem) = held(&spec, "gap", 1_000);
        assert_eq!(problem.as_deref(), Some("division by zero (line 3)"));
        assert_eq!(swept.tried, 1, "a = 0, b = 0 is the first input that keeps the condition");
    }

    #[test]
    fn hold_reports_a_fault_inside_a_condition() {
        let spec = format!("{SMALL}define share(a: Small, b: Small) -> int where b % a == 0 = b / a");
        let (_, _, problem) = held(&spec, "share", 1_000);
        assert_eq!(problem.as_deref(), Some("its condition cannot be worked out: division by zero (line 3)"));
    }

    #[test]
    fn hold_reports_a_condition_nothing_meets() {
        let spec = format!("{SMALL}define never(a: Small) -> int where a > 5 = a");
        let (swept, _, problem) = held(&spec, "never", 1_000);
        assert_eq!((swept.tried, swept.passed_over), (0, 4));
        assert_eq!(problem.as_deref(), Some("none of the 4 inputs tried meet the condition of `never`, so nothing was checked"));
    }

    /// With inputs that cannot be listed, more are drawn than are wanted, so
    /// that enough of them keep the condition.
    #[test]
    fn hold_draws_extra_inputs_for_a_condition_on_generated_values() {
        let spec = "define digit_at(digits: text, place: int) -> int\n  where 0 <= place and place < len(digits)\n  = code(char_at(digits, place))";
        let (swept, every, problem) = held(spec, "digit_at", 200);
        assert!(!every);
        assert_eq!(problem, None);
        assert_eq!(swept.tried, 200, "only {} of {} drawn kept the condition", swept.tried, swept.tried + swept.passed_over);
        assert!(swept.passed_over > 0);
    }

    /// A definition with no condition is tried on exactly the inputs asked for.
    #[test]
    fn hold_tries_every_input_of_a_definition_without_a_condition() {
        let (swept, every, problem) = held("define double(n: int) -> int = n + n", "double", 300);
        assert!(!every);
        assert_eq!((swept.tried, swept.passed_over, problem), (300, 0, None));
    }

    /// The generator builds values of cases with named fields like any others.
    #[test]
    fn generated_values_of_cases_with_named_fields_satisfy_their_terms() {
        let text = "```spec\nterm Digit: int, 0..9\nterm State: Reading(words: list of text, at: Digit) | Done\n\
                    define step(s: State) -> State = match s | Reading(w, d) -> Reading(w, d) | Done -> Done\n```\n";
        let model = analyze(text).model.expect("checks");
        let state = &model.find("step").expect("defined").params[0].1;
        let mut rng = Rng::new(3);
        for _ in 0..500 {
            let made = gen::args(&[state], &mut rng, &model.cases);
            assert!(state.admits(&made[0], &model.cases), "{} is outside State", made[0]);
        }
    }

    /// Prose may mention the two number types and the functions that go with them.
    #[test]
    fn prose_may_mention_big_and_f64_and_their_functions() {
        let text = "A `big` and an `f64`: `to_big`, `big_of`, `to_int`, `fits_int`, `to_f64`, `f32_from_bits`, `bits_of`.\n\n\
                    ```spec\ndefine f(n: big) -> big = n\n```\n";
        let analysis = analyze(text);
        assert!(analysis.diags.is_empty(), "{}", analysis.diags[0].msg);
    }

    /// A big typed on the command line is a number, or digits in quotes
    /// when it is too long for one; an f64 is a number.
    #[test]
    fn bigs_and_f64s_are_read_from_the_command_line() {
        let cases = Cases::default();
        let read = |base: Base, text: &str| typed(&base, &cases, &serde_json::from_str(text).expect("JSON")).map(|v| v.to_string());
        assert_eq!(read(Base::list(Base::Big), "[7, \"-18446744073709551616\"]").as_deref(), Some("[7, -18446744073709551616]"));
        assert_eq!(read(Base::Big, "1.5"), None);
        assert_eq!(read(Base::list(Base::F64), "[1.5, -2, 0.1]").as_deref(), Some("[1.5, -2.0, 0.1]"));
        assert_eq!(read(Base::F64, "\"1.5\""), None);
    }

    /// Prose may mention field names, the names a pattern gives, and the new words.
    #[test]
    fn prose_may_mention_fields_pattern_names_and_the_new_words() {
        let text = "Uses `slice`, `where`, `with`, `_`, `line`, `rest` and `inner`.\n\n```spec\n\
                    term State: Reading(line: int, words: list of text)\n\
                    term Shape: Dot | Box(Shape)\n\
                    define f(s: State) -> int = let Reading(_, rest) = s in len(rest)\n\
                    define g(s: Shape) -> Shape = match s | Box(Box(inner)) -> inner | else -> s\n```\n";
        let analysis = analyze(text);
        assert!(analysis.diags.is_empty(), "{}", analysis.diags[0].msg);
        let stale = analyze(&text.replace("`inner`", "`outer`"));
        assert!(stale.diags[0].msg.contains("mentions `outer`"));
    }
}
