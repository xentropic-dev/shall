//! Runs requirements. This is what computes the expected answer for any input.

use crate::ast::*;
use crate::check::{Model, Req};
use crate::host::Host;
use crate::wire;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::rc::Rc;

/// Requirements may call themselves, so the evaluator bounds the work one
/// question may take. Hitting either limit is reported as a fault in the spec.
const MAX_STEPS: u64 = 5_000_000;
const MAX_DEPTH: usize = 10_000;

pub enum Stop {
    /// An argument does not satisfy its term. Implementations must refuse it too.
    Rejected(String),
    /// The spec itself went wrong on this input: overflow, division by zero, a
    /// result outside its declared range, recursion that does not end.
    /// `shall hold` reports these.
    Fault { line: usize, msg: String },
}

/// A call that has already been answered: which requirement, with what arguments.
struct Key(usize, Vec<Value>);

impl PartialEq for Key {
    fn eq(&self, other: &Key) -> bool {
        self.0 == other.0 && self.1.len() == other.1.len() && self.1.iter().zip(&other.1).all(|(a, b)| a.same(b))
    }
}

impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.hash(h);
        self.1.iter().for_each(|v| v.hash_into(h));
    }
}

/// A small, fast hash for memo keys. The standard one resists hostile
/// input, which is not a concern here, and costs several times as much.
#[derive(Default)]
struct FastHasher(u64);

impl FastHasher {
    fn mix(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.mix(*b as u64));
    }
    fn write_u8(&mut self, n: u8) {
        self.mix(n as u64);
    }
    fn write_u32(&mut self, n: u32) {
        self.mix(n as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.mix(n);
    }
    fn write_i64(&mut self, n: i64) {
        self.mix(n as u64);
    }
    fn write_usize(&mut self, n: usize) {
        self.mix(n as u64);
    }
}

#[derive(Default)]
struct State {
    /// Requirements are pure, so each distinct call is computed once per
    /// question. This is what makes the obvious recursive definition of
    /// something like Fibonacci run in linear time.
    memo: HashMap<Key, Value, BuildHasherDefault<FastHasher>>,
    /// Lists already checked against a term in this question. A grid handed
    /// down a recursion is checked once, not at every call. Holding the list
    /// keeps its address from being reused by another.
    admitted: Vec<(usize, Rc<Vec<Value>>)>,
    steps: u64,
    depth: usize,
}

pub struct Interp<'a> {
    pub model: &'a Model,
    state: RefCell<State>,
    /// The Python process answering requirements written `in python`, once one is asked.
    host: RefCell<Option<Host>>,
}

pub type Env<'e> = Vec<(&'e str, Value)>;

fn fault<T>(line: usize, msg: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Fault { line, msg: msg.into() })
}

fn finite(line: usize, x: f32, what: &str) -> Result<Value, Stop> {
    if x.is_finite() {
        Ok(Value::F32(x))
    } else {
        fault(line, format!("{what} does not give a finite number"))
    }
}

impl<'a> Interp<'a> {
    pub fn new(model: &'a Model) -> Interp<'a> {
        Interp { model, state: RefCell::default(), host: RefCell::new(None) }
    }

    /// Asks the file's Python for the answer to a requirement written `in python`.
    fn ask_host(&self, req: &Req, args: &[Value]) -> Result<Value, Stop> {
        let mut host = self.host.borrow_mut();
        if host.is_none() {
            *host = Some(Host::start(&self.model.python).or_else(|why| fault(req.line, why))?);
        }
        let args: Vec<serde_json::Value> = args.iter().map(wire::to_json).collect();
        let reply = host.as_mut().expect("started").call(&req.name, &args);
        let reply = reply.or_else(|why| fault(req.line, format!("the Python for `{}` failed: {why}", req.name)))?;
        wire::from_json(&req.ret.base, &self.model.cases, &reply)
            .or_else(|why| fault(req.line, format!("the Python for `{}` gave {why}", req.name)))
    }

    /// Each question from outside starts with a clean slate.
    fn begin(&self) {
        let mut state = self.state.borrow_mut();
        if state.depth == 0 {
            state.memo.clear();
            state.admitted.clear();
            state.steps = 0;
        }
    }

    /// Whether a value satisfies a term, remembering the answer for lists.
    fn admits(&self, ty: &Type, v: &Value) -> bool {
        let cases = &self.model.cases;
        let Value::List(items) = v else { return ty.admits(v, cases) };
        let id = ty as *const Type as usize;
        let mut state = self.state.borrow_mut();
        if state.admitted.iter().any(|(t, known)| *t == id && Rc::ptr_eq(known, items)) {
            return true;
        }
        let ok = ty.admits(v, cases);
        if ok {
            state.admitted.push((id, items.clone()));
        }
        ok
    }

    /// Applies a requirement the way an implementation is asked to.
    pub fn invoke(&self, req: &Req, args: &[Value]) -> Result<Value, Stop> {
        self.begin();
        for ((name, ty), arg) in req.params.iter().zip(args) {
            if !ty.admits(arg, &self.model.cases) {
                return Err(Stop::Rejected(format!("{name} = {arg} is outside {}", ty.describe())));
            }
        }
        self.run(req, args)
    }

    /// Evaluates a stand-alone expression, such as a property's body.
    pub fn eval<'e>(&'e self, e: &'e Expr, env: &mut Env<'e>) -> Result<Value, Stop> {
        self.begin();
        self.ev(e, env)
    }

    fn run(&self, req: &Req, args: &[Value]) -> Result<Value, Stop> {
        let key = Key(req as *const Req as usize, args.to_vec());
        {
            let mut state = self.state.borrow_mut();
            if let Some(known) = state.memo.get(&key) {
                return Ok(known.clone());
            }
            state.steps += 1;
            if state.steps > MAX_STEPS {
                return fault(req.line, format!("`{}` did not finish within {MAX_STEPS} steps", req.name));
            }
            if state.depth >= MAX_DEPTH {
                return fault(
                    req.line,
                    format!("`{}` calls itself more than {MAX_DEPTH} deep; does the recursion reach its end?", req.name),
                );
            }
            state.depth += 1;
        }
        let result = (|| {
            let mut env: Env = req.params.iter().map(|(n, _)| n.as_str()).zip(args.iter().cloned()).collect();
            let out = match req.body.kind {
                Kind::Host => self.ask_host(req, args)?,
                _ => self.ev(&req.body, &mut env)?,
            };
            if !req.ret.admits(&out, &self.model.cases) {
                return fault(
                    req.line,
                    format!("`{}` gives {out}, which is outside its declared result {}", req.name, req.ret.describe()),
                );
            }
            Ok(out)
        })();
        let mut state = self.state.borrow_mut();
        state.depth -= 1;
        if let Ok(value) = &result {
            state.memo.insert(key, value.clone());
        }
        result
    }

    fn ev<'e>(&'e self, e: &'e Expr, env: &mut Env<'e>) -> Result<Value, Stop> {
        let line = e.line;
        match &e.kind {
            Kind::Host => unreachable!("answered by ask_host"),
            Kind::Lit(v) => Ok(v.clone()),
            Kind::Var(name) => Ok(match env.iter().rev().find(|(k, _)| *k == name.as_str()) {
                Some((_, v)) => v.clone(),
                // A case that carries nothing.
                None => Value::Case(name.as_str().into(), Rc::new(Vec::new())),
            }),
            Kind::Call(name, args) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.ev(a, env)?);
                }
                // Like a list, a case is checked against its terms where it is
                // handed to a requirement or given as a result, not where it is built.
                if self.model.cases.find(name).is_some() {
                    return Ok(Value::Case(name.as_str().into(), Rc::new(vals)));
                }
                match self.model.find(name) {
                    Some(req) => {
                        // Inside a spec, passing an out-of-range value is the spec's mistake.
                        for ((pname, ty), v) in req.params.iter().zip(&vals) {
                            if !self.admits(ty, v) {
                                return fault(
                                    line,
                                    format!("`{name}` is given {pname} = {v}, outside {}", ty.describe()),
                                );
                            }
                        }
                        self.run(req, &vals)
                    }
                    None => builtin(name, &vals, line),
                }
            }
            Kind::List(items) => {
                let mut vals = Vec::with_capacity(items.len());
                for item in items {
                    vals.push(self.ev(item, env)?);
                }
                Ok(Value::List(Rc::new(vals)))
            }
            Kind::Neg(inner) => match self.ev(inner, env)? {
                Value::Int(n) => n.checked_neg().map(Value::Int).ok_or(()).or_else(|_| fault(line, "integer overflow")),
                Value::F32(x) => Ok(Value::F32(-x)),
                _ => unreachable!(),
            },
            Kind::Not(inner) => match self.ev(inner, env)? {
                Value::Bool(b) => Ok(Value::Bool(!b)),
                _ => unreachable!(),
            },
            Kind::Bin(op, l, r) => {
                // The logical operators only evaluate their right side when needed.
                if matches!(op, Op::And | Op::Or | Op::Implies) {
                    let Value::Bool(a) = self.ev(l, env)? else { unreachable!() };
                    let decided = match op {
                        Op::And => (!a).then_some(false),
                        Op::Or => a.then_some(true),
                        _ => (!a).then_some(true),
                    };
                    return match decided {
                        Some(b) => Ok(Value::Bool(b)),
                        None => self.ev(r, env),
                    };
                }
                let (a, b) = (self.ev(l, env)?, self.ev(r, env)?);
                binary(*op, a, b, line)
            }
            Kind::If(c, t, f) => match self.ev(c, env)? {
                Value::Bool(true) => self.ev(t, env),
                _ => self.ev(f, env),
            },
            Kind::Let(name, value, body) => {
                let v = self.ev(value, env)?;
                env.push((name.as_str(), v));
                let out = self.ev(body, env);
                env.pop();
                out
            }
            Kind::Match(subject, arms, otherwise) => {
                let Value::Case(name, values) = self.ev(subject, env)? else { unreachable!() };
                match (arms.iter().find(|arm| *arm.case == *name), otherwise) {
                    (Some(arm), _) => {
                        let before = env.len();
                        env.extend(arm.binds.iter().map(|b| b.as_str()).zip(values.iter().cloned()));
                        let out = self.ev(&arm.body, env);
                        env.truncate(before);
                        out
                    }
                    (None, Some(e)) => self.ev(e, env),
                    (None, None) => unreachable!("the checker makes every match cover every case"),
                }
            }
        }
    }
}

/// Digits, optionally followed by a dot and more digits.
fn is_decimal(s: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    match s.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(s),
    }
}

fn binary(op: Op, a: Value, b: Value, line: usize) -> Result<Value, Stop> {
    use Value::*;
    let overflow = |r: Option<i64>| r.map(Int).ok_or(()).or_else(|_| fault(line, "integer overflow"));
    match (op, a, b) {
        (Op::Add, Int(a), Int(b)) => overflow(a.checked_add(b)),
        (Op::Sub, Int(a), Int(b)) => overflow(a.checked_sub(b)),
        (Op::Mul, Int(a), Int(b)) => overflow(a.checked_mul(b)),
        (Op::Div | Op::Rem, Int(_), Int(0)) => fault(line, "division by zero"),
        // Integer division rounds toward zero, and the remainder takes the
        // sign of the left side, so (a / b) * b + a % b == a.
        (Op::Div, Int(a), Int(b)) => overflow(a.checked_div(b)),
        (Op::Rem, Int(a), Int(b)) => overflow(a.checked_rem(b)),
        // IEEE 754 single precision, one operation at a time, round to nearest even.
        (Op::Add, F32(a), F32(b)) => finite(line, a + b, "this addition"),
        (Op::Sub, F32(a), F32(b)) => finite(line, a - b, "this subtraction"),
        (Op::Mul, F32(a), F32(b)) => finite(line, a * b, "this multiplication"),
        (Op::Div, F32(a), F32(b)) => finite(line, a / b, "this division"),
        (Op::Concat, Text(a), Text(b)) => Ok(Text(a + &b)),
        (Op::Concat, List(a), List(b)) => Ok(List(Rc::new(a.iter().chain(b.iter()).cloned().collect()))),
        (Op::Eq, a, b) => Ok(Bool(a == b)),
        (Op::Ne, a, b) => Ok(Bool(a != b)),
        (Op::Lt, Int(a), Int(b)) => Ok(Bool(a < b)),
        (Op::Le, Int(a), Int(b)) => Ok(Bool(a <= b)),
        (Op::Gt, Int(a), Int(b)) => Ok(Bool(a > b)),
        (Op::Ge, Int(a), Int(b)) => Ok(Bool(a >= b)),
        (Op::Lt, F32(a), F32(b)) => Ok(Bool(a < b)),
        (Op::Le, F32(a), F32(b)) => Ok(Bool(a <= b)),
        (Op::Gt, F32(a), F32(b)) => Ok(Bool(a > b)),
        (Op::Ge, F32(a), F32(b)) => Ok(Bool(a >= b)),
        _ => unreachable!("the checker rules out other combinations"),
    }
}

fn builtin(name: &str, args: &[Value], line: usize) -> Result<Value, Stop> {
    use Value::*;
    let whole = |x: f32| {
        if x.abs() < 9.0e18 {
            Ok(Int(x as i64))
        } else {
            fault(line, format!("{x:?} is too large to turn into an int"))
        }
    };
    match (name, args) {
        ("floor", [F32(x)]) => whole(x.floor()),
        ("ceil", [F32(x)]) => whole(x.ceil()),
        ("trunc", [F32(x)]) => whole(x.trunc()),
        // Rounds to the nearest f32, ties to even.
        ("to_f32", [Int(n)]) => Ok(F32(*n as f32)),
        ("to_text", [Int(n)]) => Ok(Text(n.to_string())),
        ("min", [Int(a), Int(b)]) => Ok(Int(*a.min(b))),
        ("max", [Int(a), Int(b)]) => Ok(Int(*a.max(b))),
        ("min", [F32(a), F32(b)]) => Ok(F32(if b < a { *b } else { *a })),
        ("max", [F32(a), F32(b)]) => Ok(F32(if b > a { *b } else { *a })),
        ("abs", [Int(n)]) => n.checked_abs().map(Int).ok_or(()).or_else(|_| fault(line, "integer overflow")),
        ("abs", [F32(x)]) => Ok(F32(x.abs())),
        ("sqrt", [F32(x)]) => finite(line, x.sqrt(), "this square root"),
        ("len", [Text(s)]) => Ok(Int(s.chars().count() as i64)),
        ("len", [List(items)]) => Ok(Int(items.len() as i64)),
        // Positions count from zero. Asking for one that is not there is the spec's mistake.
        ("at", [List(items), Int(i)]) => match usize::try_from(*i).ok().and_then(|i| items.get(i)) {
            Some(v) => Ok(v.clone()),
            None => fault(line, format!("there is no item {i} in a list of {}", items.len())),
        },
        ("char_at", [Text(s), Int(i)]) => match usize::try_from(*i).ok().and_then(|i| s.chars().nth(i)) {
            Some(c) => Ok(Text(c.to_string())),
            None => fault(line, format!("there is no character {i} in {s:?}")),
        },
        // A character's Unicode number, and back.
        ("code", [Text(s)]) => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Ok(Int(c as i64)),
                _ => fault(line, format!("`code` needs exactly one character, not {s:?}")),
            }
        }
        ("char", [Int(n)]) => match u32::try_from(*n).ok().and_then(char::from_u32) {
            Some(c) => Ok(Text(c.to_string())),
            None => fault(line, format!("{n} is not the number of any character")),
        },
        // The f32 nearest to a decimal written out in digits, ties to even.
        ("f32_of" | "fits_f32", [Text(s)]) if !is_decimal(s) => {
            fault(line, format!("{s:?} is not a decimal number written in digits"))
        }
        ("fits_f32", [Text(s)]) => Ok(Bool(s.parse::<f32>().is_ok_and(|x| x.is_finite()))),
        ("f32_of", [Text(s)]) => match s.parse::<f32>() {
            Ok(x) if x.is_finite() => Ok(F32(x)),
            _ => fault(line, format!("{s} is too large to be an f32; ask `fits_f32` first")),
        },
        ("starts_with", [Text(s), Text(p)]) => Ok(Bool(s.starts_with(p.as_str()))),
        ("ends_with", [Text(s), Text(p)]) => Ok(Bool(s.ends_with(p.as_str()))),
        ("contains", [Text(s), Text(p)]) => Ok(Bool(s.contains(p.as_str()))),
        _ => unreachable!("the checker rules out other calls"),
    }
}
