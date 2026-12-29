mod ast;
mod big;
mod check;
mod doc;
mod eval;
mod gen;
mod host;
mod judge;
mod lex;
mod lsp;
mod num;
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
        Kind::Lit(_) | Kind::Num(_) | Kind::Var(_) | Kind::Host => {}
        Kind::Conv(_, a) => let_names(a, out),
        Kind::Within(a, _, b) => {
            let_names(a, out);
            let_names(b, out);
        }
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
    known.extend(["text", "bool", "list", "of", "items", "spec", "result", "_"].map(String::from));
    known.extend(num::NUMS.map(|(name, _)| name.to_string()));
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

/// Whether an answer is the right one.
enum Agreement {
    Yes,
    No,
    /// The right answer holds a Real with no tolerance, so nothing matches it.
    Unmatchable(String),
}

impl Outcome {
    /// Whether what was given agrees with this, the right answer, going by
    /// the type of the answer.
    fn agrees(&self, given: &Outcome, ty: &Type, cases: &Cases) -> Agreement {
        match (self, given) {
            (Outcome::Value(right), Outcome::Value(given)) => match judge::judge(ty, cases, right, given) {
                judge::Verdict::Same => Agreement::Yes,
                judge::Verdict::Unmatchable(why) => Agreement::Unmatchable(why),
                judge::Verdict::Different | judge::Verdict::Misfit => Agreement::No,
            },
            (Outcome::Rejected, Outcome::Rejected) => Agreement::Yes,
            _ => Agreement::No,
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

/// Whether an example holds: what its requirement gives for the arguments
/// matches the answer written in it. Err says why not.
pub fn example_holds(it: &Interp, m: &Model, ex: &Example) -> Result<(), String> {
    let req = &m.reqs[ex.req];
    let args = example_args(it, ex)?;
    let call = show_call(req, &args);
    let want = match &ex.expect {
        Expect::Rejected => Outcome::Rejected,
        Expect::Value(e) => Outcome::Value(constant(it, e)?),
    };
    let got = outcome(it, req, &args).map_err(|why| format!("{call} cannot be computed: {why}"))?;
    // The answer written in the example is the right one, and what the
    // requirement gives is held against it.
    match want.agrees(&got, &req.ret, &m.cases) {
        Agreement::Yes => Ok(()),
        Agreement::No => Err(format!("{call}: the example says {want}, the requirement gives {got}")),
        Agreement::Unmatchable(why) => Err(format!("{call}: the example cannot pass: {why}")),
    }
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
            let verdict = example_holds(&it, m, ex);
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

/// A number typed on the command line or written in its JSON, as a value
/// of the type it is for. Unlike the wire format, an f32 or an f64 here is
/// an ordinary number.
fn typed_number(k: num::Num, text: &str) -> Option<Value> {
    use num::Num;
    match k {
        Num::F32 => text.parse().ok().filter(|x: &f32| x.is_finite()).map(Value::F32),
        Num::F64 => text.parse().ok().filter(|x: &f64| x.is_finite()).map(Value::F64),
        Num::Real => text.parse().ok().filter(|x: &f64| x.is_finite()).map(Value::Real),
        Num::Number => match num::read_integer(text) {
            Some(n) => Some(Value::Int(n)),
            None => text.parse().ok().filter(|x: &f64| x.is_finite()).map(Value::Real),
        },
        _ => num::read_integer(text).map(Value::Int),
    }
}

/// Reads a value typed on the command line.
fn typed(base: &Base, cases: &Cases, j: &Json) -> Option<Value> {
    let all = |items: &[Json], item: &dyn Fn(usize, &Json) -> Option<Value>| {
        items.iter().enumerate().map(|(i, each)| item(i, each)).collect::<Option<Vec<Value>>>().map(std::rc::Rc::new)
    };
    match base {
        // A number, or its digits in quotes when it is too long for one.
        Base::Num(k) => match j {
            Json::String(digits) => typed_number(*k, digits),
            Json::Number(n) => typed_number(*k, &n.to_string()),
            _ => None,
        },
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
        return wire::from_reply(base, cases, ok).map(Outcome::Value);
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
        // Why no answer of this requirement can be matched, if none can.
        let mut unmatchable: Option<String> = None;
        for i in &mine {
            let case = &cases[*i];
            let got = reply_outcome(&req.ret.base, &m.cases, replies[*i].as_ref());
            let agreement = match &got {
                Ok(g) => case.want.agrees(g, &req.ret, &m.cases),
                Err(_) => Agreement::No,
            };
            match agreement {
                Agreement::Yes => {}
                Agreement::Unmatchable(why) => {
                    unmatchable.get_or_insert(why);
                }
                Agreement::No => {
                    let got = got.map(|g| g.to_string()).unwrap_or_else(|why| why);
                    misses.push((show_call(req, &case.args), case.want.to_string(), got));
                }
            }
        }
        let note = if every[idx] { " (every valid input)" } else { "" };
        if let Some(why) = unmatchable {
            all_match = false;
            println!("  ✗ {:<width$}  cannot be matched: {why}", req.name);
            continue;
        }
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
            Base::Num(k) => typed_number(*k, text),
            Base::Text => Some(Value::Text(text.clone())),
            Base::Bool => text.parse().ok().map(Value::Bool),
            // A list or a case is written as JSON, for example '["..#", "..."]',
            // '[1, 2, 3]' or '{"Add": [1, 2]}'.
            base => serde_json::from_str::<Json>(text).ok().and_then(|j| typed(base, &l.model.cases, &j)),
        };
        match parsed {
            Some(v) => vals.push(v),
            None => {
                eprintln!("`{text}` is not {} {} for `{pname}`", if ty.base.to_string().starts_with(['i', 'f', 'u']) { "an" } else { "a" }, ty.base);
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

    /// The model of a spec written as the one spec block of a file.
    fn model(source: &str) -> Model {
        let analysis = analyze(&format!("```spec\n{source}\n```\n"));
        analysis.model.unwrap_or_else(|| panic!("{}: {source}", analysis.diags[0].msg))
    }

    /// What `shall hold` finds for one definition of a spec: how many inputs
    /// it tried, how many it passed over, and the problem it reports if any.
    fn held(source: &str, name: &str, cases: usize) -> (Swept, bool, Option<String>) {
        let model = model(source);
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

    /// What `shall hold` finds for each example of a spec, in the order written.
    fn examples(source: &str) -> Vec<Result<(), String>> {
        let model = model(source);
        let it = Interp::new(&model);
        model.examples.iter().map(|ex| example_holds(&it, &model, ex)).collect()
    }

    /// Whether the one example of a spec passes, or why it does not.
    fn example(source: &str) -> Result<(), String> {
        let mut all = examples(source);
        assert_eq!(all.len(), 1, "one example: {source}");
        all.remove(0)
    }

    fn fails(found: Result<(), String>, about: &[&str]) {
        match found {
            Ok(()) => panic!("the example passes, but should not"),
            Err(why) => assert!(about.iter().all(|word| why.contains(word)), "said: {why}\n  wanted something about: {about:?}"),
        }
    }

    /// What `shall hold` finds for the first property of a spec: how its
    /// inputs were swept, and whether they were all there are.
    fn proved(source: &str, cases: usize) -> (Swept, bool) {
        let model = model(source);
        let it = Interp::new(&model);
        let p = &model.props[0];
        let types: Vec<&Type> = p.vars.iter().map(|(_, t)| t).collect();
        let names: Vec<&str> = p.vars.iter().map(|(n, _)| n.as_str()).collect();
        let (all, every) = inputs(&types, cases, &mut Rng::new(11), &model.cases);
        let swept = sweep(&all, all.len(), None, |vals| {
            let mut env = names.iter().copied().zip(vals.iter().cloned()).collect();
            match it.eval(&p.body, &mut env) {
                Ok(Value::Bool(true)) => Verdict::Held,
                Ok(_) => Verdict::Failed(format!("fails for {}", bindings(&names, vals))),
                Err(Stop::Fault { msg, .. }) => Verdict::Failed(format!("cannot be computed for {}: {msg}", bindings(&names, vals))),
                Err(Stop::Rejected(msg)) => Verdict::Failed(msg),
            }
        });
        (swept, every)
    }

    const SMALL: &str = "term Small: integer, 0..3\n";

    /// Inputs that break a condition are neither tried nor a problem, and
    /// when every input can be listed the count is of those that keep it.
    #[test]
    fn hold_passes_over_inputs_that_break_a_condition() {
        let spec = format!("{SMALL}define gap(a: Small, b: Small) -> integer where b < a = 6 / (a - b)");
        let (swept, every, problem) = held(&spec, "gap", 1_000);
        assert!(every);
        assert_eq!((swept.tried, swept.passed_over), (6, 10));
        assert_eq!(problem, None);
    }

    /// Without the condition the same definition has inputs with no answer.
    #[test]
    fn hold_reports_what_a_condition_would_have_ruled_out() {
        let spec = format!("{SMALL}define gap(a: Small, b: Small) -> integer = 6 / (a - b)");
        let (_, _, problem) = held(&spec, "gap", 1_000);
        assert_eq!(problem.as_deref(), Some("division by zero (line 3)"));
    }

    #[test]
    fn hold_still_reports_a_fault_on_an_input_that_keeps_the_condition() {
        let spec = format!("{SMALL}define gap(a: Small, b: Small) -> integer where b <= a = 6 / (a - b)");
        let (swept, _, problem) = held(&spec, "gap", 1_000);
        assert_eq!(problem.as_deref(), Some("division by zero (line 3)"));
        assert_eq!(swept.tried, 1, "a = 0, b = 0 is the first input that keeps the condition");
    }

    #[test]
    fn hold_reports_a_fault_inside_a_condition() {
        let spec = format!("{SMALL}define share(a: Small, b: Small) -> integer where b rem a == 0 = b quot a");
        let (_, _, problem) = held(&spec, "share", 1_000);
        assert_eq!(problem.as_deref(), Some("its condition cannot be worked out: division by zero (line 3)"));
    }

    #[test]
    fn hold_reports_a_condition_nothing_meets() {
        let spec = format!("{SMALL}define never(a: Small) -> integer where a > 5 = a");
        let (swept, _, problem) = held(&spec, "never", 1_000);
        assert_eq!((swept.tried, swept.passed_over), (0, 4));
        assert_eq!(problem.as_deref(), Some("none of the 4 inputs tried meet the condition of `never`, so nothing was checked"));
    }

    /// With inputs that cannot be listed, more are drawn than are wanted, so
    /// that enough of them keep the condition.
    #[test]
    fn hold_draws_extra_inputs_for_a_condition_on_generated_values() {
        let spec = "define digit_at(digits: text, place: integer) -> integer\n  where 0 <= place and place < len(digits)\n  = code(char_at(digits, place))";
        let (swept, every, problem) = held(spec, "digit_at", 200);
        assert!(!every);
        assert_eq!(problem, None);
        assert_eq!(swept.tried, 200, "only {} of {} drawn kept the condition", swept.tried, swept.tried + swept.passed_over);
        assert!(swept.passed_over > 0);
    }

    /// A definition with no condition is tried on exactly the inputs asked for.
    #[test]
    fn hold_tries_every_input_of_a_definition_without_a_condition() {
        let (swept, every, problem) = held("define double(n: integer) -> integer = n + n", "double", 300);
        assert!(!every);
        assert_eq!((swept.tried, swept.passed_over, problem), (300, 0, None));
    }

    /// A quotient given as an Integer is a fault when it does not divide
    /// exactly, and `shall hold` finds the input.
    #[test]
    fn hold_finds_a_quotient_that_is_not_the_integer_it_is_given_as() {
        let spec = format!("{SMALL}define middle(l: list of integer, n: Small) -> integer where n < len(l) = at(l, n / 2)");
        let (_, _, problem) = held(&spec, "middle", 500);
        assert!(problem.is_some_and(|why| why.contains("is a Real, where an Integer is needed")));
        let spec = format!("{SMALL}define middle(l: list of integer, n: Small) -> integer where n < len(l) = at(l, n div 2)");
        let (swept, _, problem) = held(&spec, "middle", 500);
        assert_eq!((swept.tried, problem), (500, None));
    }

    /// In a sized type the answer must fit, and `shall hold` finds an input
    /// for which it does not. A plain Integer never fails for size.
    #[test]
    fn hold_finds_an_answer_that_does_not_fit_its_sized_type() {
        let (swept, every, problem) = held("define sum(a: u8, b: u8) -> u8 = a + b", "sum", 1_000);
        assert!(every, "two u8s are few enough to list");
        assert!(problem.is_some_and(|why| why.contains("does not fit u8")));
        assert_eq!(swept.tried, 512, "every sum with 0 fits, and 1 + 255 is the first that does not");
        let (swept, every, problem) = held("define sum(a: u8, b: i8) -> integer = a + b", "sum", 1_000);
        assert!(every);
        assert_eq!((swept.tried, problem), (65_536, None));
        let (swept, _, problem) = held("define cube(a: integer) -> integer = a * a * a", "cube", 2_000);
        assert_eq!((swept.tried, problem), (2_000, None));
        let (_, _, problem) = held("define cube(a: i64) -> i64 = a * a * a", "cube", 2_000);
        assert!(problem.is_some_and(|why| why.contains("does not fit i64")));
    }

    /// A Number is tried with Integers and with Reals, so a definition that
    /// only answers for one of them is found out.
    #[test]
    fn hold_tries_a_number_with_integers_and_with_reals() {
        let (_, _, problem) = held("define whole(x: number) -> integer = x", "whole", 200);
        assert!(problem.is_some_and(|why| why.contains("is a Real, where an Integer is needed")));
        let (_, _, problem) = held("define same(x: number) -> bool = x == 3", "same", 200);
        assert!(problem.is_some_and(|why| why.contains("turned out to be a Real")));
        let (swept, _, problem) = held("define near(x: number) -> bool = x within 0.5 of 3", "near", 200);
        assert_eq!((swept.tried, problem), (200, None));
    }

    #[test]
    fn an_example_holds_when_the_requirement_gives_what_it_says() {
        let spec = "requirement double(n: integer) -> integer = n + n\n\
                    example double(2) = 4\n\
                    example double(2) = 5\n\
                    example double(9223372036854775807) = 18446744073709551614\n\
                    example double(1 + 1) = 2 * 2";
        let found = examples(spec);
        assert_eq!(found.len(), 4);
        assert_eq!(found[0], Ok(()));
        assert!(found[1].as_ref().is_err_and(|why| why.contains("double(n=2)") && why.contains("the example says 5") && why.contains("gives 4")));
        assert_eq!(found[2], Ok(()));
        assert_eq!(found[3], Ok(()));
        // An answer of another shape is another answer.
        assert_eq!(example("requirement name(n: integer) -> text = text(n)\nexample name(-7) = \"-7\""), Ok(()));
        fails(example("requirement name(n: integer) -> text = text(n)\nexample name(7) = \"7.0\""), &["the example says \"7.0\""]);
        assert_eq!(example("requirement pair(n: integer) -> list of integer = [n, n * n]\nexample pair(3) = [3, 9]"), Ok(()));
        fails(example("requirement pair(n: integer) -> list of integer = [n, n * n]\nexample pair(3) = [3, 6]"), &["[3, 9]"]);
    }

    #[test]
    fn an_example_may_say_an_input_is_rejected() {
        let spec = format!("{SMALL}requirement same(n: Small) -> Small = n\nexample same(4) is rejected\nexample same(3) is rejected\nexample same(4) = 4");
        let found = examples(&spec);
        assert_eq!(found[0], Ok(()));
        assert!(found[1].as_ref().is_err_and(|why| why.contains("the example says rejected") && why.contains("gives 3")));
        assert!(found[2].as_ref().is_err_and(|why| why.contains("the example says 4") && why.contains("gives rejected")));
        assert_eq!(example("requirement low(n: integer) -> u8 = u8(n mod 256)\nexample low(-1) = 255"), Ok(()));
    }

    /// A type turns an argument away as the range of a term does, so an
    /// example may say so.
    #[test]
    fn an_example_may_say_a_number_below_zero_is_rejected_as_a_natural() {
        assert_eq!(example("requirement low(n: natural) -> natural = n\nexample low(-1) is rejected"), Ok(()));
        assert_eq!(example("requirement low(n: natural) -> natural = n\nexample low(0 - 1) is rejected"), Ok(()));
    }

    /// An example whose answer cannot be worked out says why.
    #[test]
    fn an_example_on_a_fault_does_not_hold() {
        fails(example("requirement inverse(n: integer) -> number = 1 / n\nexample inverse(0) = 1"), &["cannot be computed", "division by zero"]);
        fails(example("requirement sum(a: u8, b: u8) -> u8 = a + b\nexample sum(200, 100) = 44"), &["cannot be computed", "does not fit u8"]);
        fails(example("requirement half(n: integer) -> integer = n / 2\nexample half(7) = 3"), &["cannot be computed", "where an Integer is needed"]);
        assert_eq!(example("requirement half(n: integer) -> integer = n / 2\nexample half(6) = 3"), Ok(()));
        fails(example("requirement same(n: integer) -> integer = n\nexample same(1 quot 0) = 1"), &["division by zero"]);
    }

    /// An Integer answer is the same number or it is not, and a sized type
    /// for a Real is the same bits.
    #[test]
    fn an_example_of_an_exact_type_holds_only_for_the_same_number_or_bits() {
        let third = |says: &str| example(&format!("requirement third(x: f32) -> f32 = x / 3\nexample third(1) = {says}"));
        assert_eq!(third("0.33333334"), Ok(()));
        assert_eq!(third("0.333333343"), Ok(()), "another way to write the same f32");
        fails(third("0.3333333"), &["the example says 0.3333333", "gives 0.33333334"]);
        let tenth = |says: &str| example(&format!("requirement tenth(x: f64) -> f64 = x / 10\nexample tenth(1) = {says}"));
        assert_eq!(tenth("0.1"), Ok(()));
        fails(tenth("0.10000000000000002"), &["the example says"]);
        // The two zeros of a sized type are different answers.
        let zero = |says: &str| example(&format!("requirement zero(x: f64) -> f64 = x * 0\nexample zero(-1) = {says}"));
        assert_eq!(zero("-0.0"), Ok(()));
        fails(zero("0.0"), &["the example says 0.0", "gives -0.0"]);
        // A written tenth is the f32 nearest to it where an f32 is the answer.
        assert_eq!(example("requirement sum(x: f32) -> f32 = x + 0.2\nexample sum(0.1) = 0.3"), Ok(()));
        fails(example("requirement sum(x: f64) -> f64 = x + 0.2\nexample sum(0.1) = 0.3"), &["0.30000000000000004"]);
    }

    /// An example on a term with a tolerance passes when what the
    /// requirement gives is within it of the answer written, and not past it.
    #[test]
    fn an_example_on_a_term_with_a_tolerance_passes_inside_it_and_fails_outside() {
        let third = |tolerance: &str, of: &str, says: &str| {
            example(&format!("term Third: real, within {tolerance}\nrequirement third(x: real) -> Third = x / 3\nexample third({of}) = {says}"))
        };
        // A third of 1 is within a hundredth of 0.33 and of 0.34, and not of 0.35 or 0.32.
        assert_eq!(third("0.01", "1", "0.33"), Ok(()));
        assert_eq!(third("0.01", "1", "0.34"), Ok(()));
        fails(third("0.01", "1", "0.35"), &["third(x=1.0)", "the example says 0.35", "gives 0.3333333333333333"]);
        fails(third("0.01", "1", "0.32"), &["the example says 0.32"]);
        assert_eq!(third("0.5", "1", "0"), Ok(()), "a count written where a Real is wanted is the Real equal to it");
        fails(third("0.25", "1", "0"), &["the example says 0.0"]);
        // A difference equal to the amount is within it.
        assert_eq!(third("0.5", "4.5", "1"), Ok(()));
        assert_eq!(third("0.5", "4.5", "2"), Ok(()));
        fails(third("0.5", "4.5", "2.0000000000000004"), &["the example says"]);
        // A share is of the answer written in the example: against 110 it
        // is 11 and the answer is ten away, and against 90 it is only 9.
        assert_eq!(third("10%", "300", "110"), Ok(()));
        fails(third("10%", "300", "90"), &["the example says 90.0", "gives 100.0"]);
        assert_eq!(third("10%", "300", "100"), Ok(()));
        // Of zero a share is nothing, so only zero is within it.
        assert_eq!(third("10%", "0", "0"), Ok(()));
        fails(third("10%", "0.003", "0"), &["the example says 0.0"]);
        // The tolerance is that of the result. One on a parameter says nothing of the answer.
        fails(
            example("term Close: real, within 0.5\nrequirement third(x: Close) -> real = x / 3\nexample third(3) = 1"),
            &["cannot pass", "tolerance"],
        );
    }

    /// A Real whose term states no tolerance cannot be matched, even by the
    /// very Real the requirement gives.
    #[test]
    fn an_example_on_a_plain_real_with_no_tolerance_cannot_pass() {
        fails(example("requirement half(x: real) -> real = x / 2\nexample half(1) = 0.5"), &["half(x=1.0)", "cannot pass", "no tolerance", "`real`"]);
        fails(example("requirement half(x: real) -> real = x / 2\nexample half(1) = 0.6"), &["cannot pass"]);
        fails(example("term Bare: real, 0..9\nrequirement half(x: Bare) -> Bare = x / 2\nexample half(1) = 0.5"), &["cannot pass", "`Bare`"]);
        // A Number goes by what the answer written turns out to be.
        let half = "requirement half(x: number) -> number = x / 2\n";
        assert_eq!(example(&format!("{half}example half(4) = 2")), Ok(()));
        fails(example(&format!("{half}example half(4) = 3")), &["the example says 3", "gives 2"]);
        fails(example(&format!("{half}example half(1) = 0.5")), &["cannot pass", "no tolerance"]);
        let close = "term Close: number, within 0.01\nrequirement half(x: number) -> Close = x / 2\n";
        assert_eq!(example(&format!("{close}example half(1) = 0.505")), Ok(()));
        fails(example(&format!("{close}example half(1) = 0.52")), &["the example says 0.52"]);
        assert_eq!(example(&format!("{close}example half(4) = 2")), Ok(()));
        // A Real inside a list goes by the term of the item.
        fails(example("requirement both(x: real) -> list of real = [x, x]\nexample both(1) = [1.0, 1.0]"), &["cannot pass"]);
        assert_eq!(example("requirement none(x: real) -> list of real = []\nexample none(1) = []"), Ok(()), "it holds no Real");
        let each = "term Close: real, within 0.5\nrequirement both(x: real) -> list of Close = [x, x * 2]\n";
        assert_eq!(example(&format!("{each}example both(1) = [1.5, 1.5]")), Ok(()));
        fails(example(&format!("{each}example both(1) = [1.5, 1.4]")), &["the example says [1.5, 1.4]"]);
        // A sized type needs none.
        assert_eq!(example("requirement half(x: f64) -> f64 = x / 2\nexample half(1) = 0.5"), Ok(()));
    }

    /// Such a requirement still gives an answer for every input, so that is
    /// all `shall hold` asks of it.
    #[test]
    fn hold_asks_only_for_an_answer_of_a_real_with_no_tolerance() {
        let (swept, every, problem) = held("requirement half(x: real) -> real = x / 2", "half", 300);
        assert!(!every);
        assert_eq!((swept.tried, problem), (300, None));
    }

    /// What `shall match` makes of a reply: a plain type is taken as the
    /// number it is, and a Real with no tolerance matches nothing.
    #[test]
    fn a_reply_is_held_against_the_right_answer_by_the_type_of_the_answer() {
        let model = model("term Close: real, within 0.01\n\
                           requirement whole(n: integer) -> integer = n\n\
                           requirement close(x: real) -> Close = x\n\
                           requirement bare(x: real) -> real = x\n\
                           requirement single(x: f32) -> f32 = x");
        let agreement = |name: &str, right: Value, reply: Json| {
            let req = model.find(name).expect("defined");
            let got = reply_outcome(&req.ret.base, &model.cases, Some(&reply)).unwrap_or_else(|why| panic!("{reply}: {why}"));
            match Outcome::Value(right).agrees(&got, &req.ret, &model.cases) {
                Agreement::Yes => "yes",
                Agreement::No => "no",
                Agreement::Unmatchable(_) => "unmatchable",
            }
        };
        assert_eq!(agreement("whole", Value::int(3), json!({ "ok": 3 })), "yes");
        assert_eq!(agreement("whole", Value::int(3), json!({ "ok": 3.0 })), "yes", "3.0 is the number 3");
        assert_eq!(agreement("whole", Value::int(3), json!({ "ok": 3.5 })), "no");
        assert_eq!(agreement("whole", Value::int(3), json!({ "rejected": true })), "no");
        assert_eq!(agreement("close", Value::Real(5.0), json!({ "ok": 5.01 })), "yes");
        assert_eq!(agreement("close", Value::Real(5.0), json!({ "ok": 5 })), "yes");
        assert_eq!(agreement("close", Value::Real(5.0), json!({ "ok": 5.02 })), "no");
        assert_eq!(agreement("bare", Value::Real(5.0), json!({ "ok": 5.0 })), "unmatchable");
        assert_eq!(agreement("single", Value::F32(1.5), json!({ "ok": { "f32": "0x3fc00000" } })), "yes");
        assert_eq!(agreement("single", Value::F32(1.5), json!({ "ok": { "f32": "0x3fc00001" } })), "no");
        let req = model.find("single").expect("defined");
        assert!(reply_outcome(&req.ret.base, &model.cases, Some(&json!({ "ok": 1.5 }))).is_err(), "an f32 crosses as its bits");
        assert!(reply_outcome(&req.ret.base, &model.cases, Some(&json!({ "error": "no such requirement" }))).is_err_and(|why| why.contains("no such requirement")));
        assert!(reply_outcome(&req.ret.base, &model.cases, None).is_err());
        assert!(matches!(Outcome::Rejected.agrees(&Outcome::Rejected, &req.ret, &model.cases), Agreement::Yes));
    }

    /// A property over inputs few enough to list is tried on every one.
    #[test]
    fn a_property_over_a_small_term_is_tried_on_every_input() {
        let spec = format!("{SMALL}define double(n: Small) -> integer = n + n\nproperty for all n: Small, flag: bool: double(n) == n * 2 or flag");
        let (swept, every) = proved(&spec, 1_000);
        assert!(every);
        assert_eq!((swept.tried, swept.failure), (8, None));
        let (swept, every) = proved("property for all a: u8: a div 2 * 2 + a mod 2 == a", 10);
        assert!(every);
        assert_eq!((swept.tried, swept.failure), (256, None));
    }

    #[test]
    fn a_property_fails_for_the_first_input_that_breaks_it() {
        let (swept, every) = proved(&format!("{SMALL}property for all n: Small: n < 3"), 1_000);
        assert!(every);
        assert_eq!((swept.tried, swept.failure.as_deref()), (4, Some("fails for n=3")));
        let (swept, _) = proved(&format!("{SMALL}property for all n: Small: 6 / n > 0"), 1_000);
        assert_eq!(swept.tried, 1);
        assert!(swept.failure.is_some_and(|why| why.contains("cannot be computed for n=0") && why.contains("division by zero")));
        // In a sized type a sum that does not fit is a fault of the property.
        let (swept, _) = proved("property for all a: u8: a + 1 > a", 10);
        assert_eq!(swept.tried, 256);
        assert!(swept.failure.is_some_and(|why| why.contains("a=255") && why.contains("does not fit u8")));
    }

    /// A property over inputs that cannot be listed is tried on as many
    /// generated ones as asked for, of any size.
    #[test]
    fn a_property_over_generated_numbers_is_tried_on_as_many_as_asked() {
        let (swept, every) = proved("property for all a: integer, b: integer: a + b == b + a and (a + b) - b == a", 2_000);
        assert!(!every);
        assert_eq!((swept.tried, swept.failure), (2_000, None));
        let (swept, _) = proved("property for all a: integer, b: integer: b == 0 or (a div b) * b + a mod b == a and (a quot b) * b + a rem b == a", 2_000);
        assert_eq!((swept.tried, swept.failure), (2_000, None));
        let (swept, _) = proved("property for all a: integer, b: integer: b == 0 or (a * b) / b == a", 2_000);
        assert_eq!((swept.tried, swept.failure), (2_000, None));
        let (swept, _) = proved("property for all x: real: floor(x) <= x and x <= ceil(x) and abs(trunc(x)) <= abs(x)", 2_000);
        assert_eq!((swept.tried, swept.failure), (2_000, None));
        let (swept, _) = proved("property for all x: f32: f32(f64(x)) == x and f32_from_bits(bits(x)) == x", 2_000);
        assert_eq!((swept.tried, swept.failure), (2_000, None));
        let (swept, _) = proved("property for all n: integer: integer(text(n)) == n", 2_000);
        assert_eq!((swept.tried, swept.failure), (2_000, None));
        // A Number is offered Reals, for which equality is a fault.
        let (_, _) = proved("property for all x: number: x within 1 of x", 500);
        let (swept, _) = proved("property for all x: number: x == x", 500);
        assert!(swept.failure.is_some_and(|why| why.contains("turned out to be a Real")));
    }

    /// Closeness is asked in a property with its own amount.
    #[test]
    fn a_property_may_ask_how_close_two_reals_are() {
        let spec = "term Len: real, 0..9, within 0.01\nrequirement half(x: Len) -> Len = x / 2\n";
        let (swept, every) = proved(&format!("{spec}property for all x: Len: half(x) within 0.01 of x / 2"), 1_000);
        assert!(!every, "a Real cannot be listed");
        assert_eq!((swept.tried, swept.failure), (1_000, None));
        let (swept, _) = proved(&format!("{spec}property for all x: Len: half(x) within 1 of x"), 1_000);
        assert!(swept.failure.is_some_and(|why| why.starts_with("fails for x=")));
        let (swept, _) = proved(&format!("{spec}property for all x: Len: half(x) + half(x) within 0.000001 of x"), 1_000);
        assert_eq!((swept.tried, swept.failure), (1_000, None));
    }

    fn rows(many: i64) -> Vec<Vec<Value>> {
        (0..many).map(|n| vec![Value::int(n)]).collect()
    }

    #[test]
    fn a_sweep_stops_at_the_first_failure_or_at_the_most_asked_for() {
        let all = rows(20);
        let swept = sweep(&all, 20, None, |_| Verdict::Held);
        assert_eq!((swept.tried, swept.passed_over, swept.cut_short, swept.failure), (20, 0, false, None));
        let swept = sweep(&all, 5, None, |_| Verdict::Held);
        assert_eq!((swept.tried, swept.cut_short), (5, false));
        let third = |vals: &[Value]| if vals[0].same(&Value::int(3)) { Verdict::Failed("three".to_string()) } else { Verdict::Held };
        let swept = sweep(&all, 20, None, third);
        assert_eq!((swept.tried, swept.failure.as_deref()), (4, Some("three")));
        let swept = sweep(&all, 3, None, third);
        assert_eq!((swept.tried, swept.failure), (3, None), "the failing input was never reached");
        assert_eq!(sweep(&[], 5, None, |_| Verdict::Held).tried, 0);
    }

    /// An input passed over does not count toward the most to try.
    #[test]
    fn a_sweep_does_not_count_what_it_passes_over() {
        let all = rows(20);
        let even = |vals: &[Value]| match &vals[0] {
            Value::Int(n) if n.small().is_some_and(|n| n % 2 == 0) => Verdict::Held,
            _ => Verdict::PassedOver,
        };
        let swept = sweep(&all, 20, None, even);
        assert_eq!((swept.tried, swept.passed_over), (10, 10));
        let swept = sweep(&all, 4, None, even);
        assert_eq!((swept.tried, swept.passed_over), (4, 3));
        let swept = sweep(&all, 20, None, |_| Verdict::PassedOver);
        assert_eq!((swept.tried, swept.passed_over, swept.failure), (0, 20, None));
    }

    /// With a limit on the time, a sweep settles for what it has tried.
    #[test]
    fn a_sweep_is_cut_short_when_the_time_runs_out() {
        let all = rows(100);
        let slow = |_: &[Value]| {
            std::thread::sleep(Duration::from_millis(1));
            Verdict::Held
        };
        let swept = sweep(&all, 100, Some(Duration::ZERO), slow);
        assert_eq!((swept.tried, swept.cut_short, swept.failure), (8, true, None));
        let swept = sweep(&all, 100, Some(Duration::from_secs(3_600)), |_| Verdict::Held);
        assert_eq!((swept.tried, swept.cut_short), (100, false));
        // Running out on the last input cuts nothing short.
        let swept = sweep(&rows(8), 8, Some(Duration::ZERO), slow);
        assert_eq!((swept.tried, swept.cut_short), (8, false));
    }

    #[test]
    fn what_was_covered_is_said_in_words() {
        assert_eq!(coverage(65_536, false, true), "all 65,536 possible inputs");
        assert_eq!(coverage(10_000, false, false), "10,000 generated inputs");
        assert!(coverage(1_234, true, false).starts_with("1,234 generated inputs (stopped at the time limit"));
        assert_eq!((count(0), count(999), count(1_000), count(1_234_567)), ("0".to_string(), "999".to_string(), "1,000".to_string(), "1,234,567".to_string()));
        assert_eq!((noun(1, "input", "inputs"), noun(2, "input", "inputs")), ("1 input".to_string(), "2 inputs".to_string()));
    }

    /// The generator builds values of cases with named fields like any others.
    #[test]
    fn generated_values_of_cases_with_named_fields_satisfy_their_terms() {
        let model = model(
            "term Digit: integer, 0..9\nterm State: Reading(words: list of text, at: Digit, level: u8, share: f32) | Done\n\
             define step(s: State) -> State = match s | Reading(w, d, l, x) -> Reading(w, d, l, x) | Done -> Done",
        );
        let state = &model.find("step").expect("defined").params[0].1;
        let mut rng = Rng::new(3);
        for _ in 0..500 {
            let made = gen::args(&[state], &mut rng, &model.cases);
            assert!(state.admits(&made[0], &model.cases), "{} is outside State", made[0]);
        }
    }

    /// Prose may mention the types for a number and the functions that go
    /// with them. The older names are names like any other.
    #[test]
    fn prose_may_mention_the_types_for_a_number_and_their_functions() {
        let text = "A `number`, an `integer`, a `natural` and a `real`; an `i8`, a `u64`, an `f32` and an `f64`.\n\
                    With `text`, `bits`, `f32_from_bits`, `f64_from_bits`, `round`, `div`, `mod`, `quot`, `rem` and `within`.\n\n\
                    ```spec\ndefine f(n: integer) -> integer = n\n```\n";
        let analysis = analyze(text);
        assert!(analysis.diags.is_empty(), "{}", analysis.diags[0].msg);
        for old in ["big", "int", "to_big", "big_of", "to_int", "fits_int", "to_f64", "to_text", "bits_of"] {
            let stale = analyze(&text.replace("`round`", &format!("`{old}`")));
            assert!(stale.diags.first().is_some_and(|d| d.msg.contains(&format!("mentions `{old}`"))), "{old}");
        }
        let defined = analyze(&text.replace("`round`", "`to_text`").replace("define f(", "define to_text("));
        assert!(defined.diags.is_empty(), "a spec may define its own `to_text`");
    }

    /// An Integer typed on the command line is a number, or digits in
    /// quotes when it is too long for one; a Real is a number.
    #[test]
    fn numbers_are_read_from_the_command_line() {
        let cases = Cases::default();
        let read = |base: Base, text: &str| typed(&base, &cases, &serde_json::from_str(text).expect("JSON")).map(|v| v.to_string());
        let of = |kind: num::Num| Base::Num(kind);
        assert_eq!(read(Base::list(Base::INTEGER), "[7, \"-18446744073709551616\"]").as_deref(), Some("[7, -18446744073709551616]"));
        assert_eq!(read(Base::INTEGER, "1.5"), None);
        assert_eq!(read(Base::INTEGER, "true"), None);
        assert_eq!(read(Base::list(of(num::Num::F64)), "[1.5, -2, 0.1]").as_deref(), Some("[1.5, -2.0, 0.1]"));
        assert_eq!(read(Base::list(of(num::Num::Real)), "[1.5, -2, 0.1]").as_deref(), Some("[1.5, -2.0, 0.1]"));
        assert_eq!(read(of(num::Num::U8), "200").as_deref(), Some("200"));
        // Each is a value of the type it is for.
        let exactly = |kind: num::Num, text: &str, want: Value| assert!(typed_number(kind, text).is_some_and(|v| v.same(&want)), "{text} as {kind}");
        exactly(num::Num::F32, "0.1", Value::F32(0.1));
        exactly(num::Num::F32, "1.0000000596046447753906251", Value::F32(f32::from_bits(1065353217)));
        exactly(num::Num::F64, "0.1", Value::F64(0.1));
        exactly(num::Num::Real, "0.1", Value::Real(0.1));
        exactly(num::Num::Real, "5", Value::Real(5.0));
        exactly(num::Num::Integer, "-0012", Value::int(-12));
        exactly(num::Num::Natural, "18446744073709551616", Value::Int(num::Int::Small(1).shifted(64)));
        // A Number is the Integer or the Real it is written as.
        exactly(num::Num::Number, "3", Value::int(3));
        exactly(num::Num::Number, "3.0", Value::Real(3.0));
        exactly(num::Num::Number, "99999999999999999999", Value::Int(num::Int::parse("99999999999999999999").expect("digits")));
        for (kind, wrong) in [(num::Num::Integer, "1.0"), (num::Num::I64, "x"), (num::Num::F32, "inf"), (num::Num::Real, "nan"), (num::Num::Number, "one"), (num::Num::F64, "")] {
            assert!(typed_number(kind, wrong).is_none(), "{wrong:?} as {kind}");
        }
    }

    /// Prose may mention field names, the names a pattern gives, and the new words.
    #[test]
    fn prose_may_mention_fields_pattern_names_and_the_new_words() {
        let text = "Uses `slice`, `where`, `with`, `_`, `line`, `rest` and `inner`.\n\n```spec\n\
                    term State: Reading(line: integer, words: list of text)\n\
                    term Shape: Dot | Box(Shape)\n\
                    define f(s: State) -> integer = let Reading(_, rest) = s in len(rest)\n\
                    define g(s: Shape) -> Shape = match s | Box(Box(inner)) -> inner | else -> s\n```\n";
        let analysis = analyze(text);
        assert!(analysis.diags.is_empty(), "{}", analysis.diags[0].msg);
        let stale = analyze(&text.replace("`inner`", "`outer`"));
        assert!(stale.diags[0].msg.contains("mentions `outer`"));
    }

    /// The rows of an examples table are examples like those written out.
    #[test]
    fn the_rows_of_a_table_are_examples() {
        let text = "```spec\nterm Third: real, within 0.01\nrequirement third(x: real) -> Third = x / 3\n```\n\n\
                    ## Examples: third\n\n| x | result |\n|---|---|\n| 1 | 0.33 |\n| 1.5 | 0.5 |\n| 3 | 1.02 |\n";
        let model = analyze(text).model.expect("checks");
        let it = Interp::new(&model);
        let found: Vec<bool> = model.examples.iter().map(|ex| example_holds(&it, &model, ex).is_ok()).collect();
        assert_eq!(found, [true, true, false]);
    }
}
