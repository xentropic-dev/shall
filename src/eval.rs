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

/// The same for an f64: too large, a division by zero or the square root of
/// a number below zero is a fault.
fn finite64(line: usize, x: f64, what: &str) -> Result<Value, Stop> {
    if x.is_finite() {
        Ok(Value::F64(x))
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

    /// Whether some arguments keep the condition a definition gives after
    /// `where`. True when it has none. `shall hold` asks this to pass over
    /// inputs the definition says nothing about.
    pub fn meets(&self, req: &Req, args: &[Value]) -> Result<bool, Stop> {
        let Some(cond) = &req.cond else { return Ok(true) };
        self.begin();
        let mut env: Env = req.params.iter().map(|(n, _)| n.as_str()).zip(args.iter().cloned()).collect();
        Ok(matches!(self.ev(cond, &mut env)?, Value::Bool(true)))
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
            // The condition comes first: a call that breaks it has no answer,
            // whatever the body would have given.
            if let Some(cond) = &req.cond {
                if !matches!(self.ev(cond, &mut env)?, Value::Bool(true)) {
                    let names: Vec<&str> = req.params.iter().map(|(n, _)| n.as_str()).collect();
                    return fault(
                        cond.line,
                        format!("`{}` is called with {}, which breaks its condition", req.name, crate::bindings(&names, args)),
                    );
                }
            }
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
                Value::Big(n) => Ok(Value::Big(n.opposite())),
                // Changes the sign and nothing else, for zero too.
                Value::F64(x) => Ok(Value::F64(-x)),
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
            Kind::LetCase(pat, value, otherwise, body) => {
                let v = self.ev(value, env)?;
                let before = env.len();
                if fits(pat, &v, env) {
                    let out = self.ev(body, env);
                    env.truncate(before);
                    return out;
                }
                env.truncate(before);
                match otherwise {
                    Some(e) => self.ev(e, env),
                    None => unreachable!("the checker asks for an `else` when the pattern can fail"),
                }
            }
            Kind::Field(value, field) => {
                let Value::Case(name, values) = self.ev(value, env)? else { unreachable!() };
                Ok(values[self.position(&name, field)].clone())
            }
            Kind::With(value, fields) => {
                let Value::Case(name, values) = self.ev(value, env)? else { unreachable!() };
                // Every new value is worked out from the value as it was.
                let mut copy = (*values).clone();
                for (field, new) in fields {
                    copy[self.position(&name, field)] = self.ev(new, env)?;
                }
                Ok(Value::Case(name, Rc::new(copy)))
            }
            Kind::Match(subject, arms, otherwise) => {
                let v = self.ev(subject, env)?;
                let before = env.len();
                // Branches are tried from the top, and the patterns of one from the left.
                for arm in arms {
                    for pat in &arm.pats {
                        if fits(pat, &v, env) {
                            let out = self.ev(&arm.body, env);
                            env.truncate(before);
                            return out;
                        }
                        env.truncate(before);
                    }
                }
                match otherwise {
                    Some(e) => self.ev(e, env),
                    None => unreachable!("the checker makes every match cover every case"),
                }
            }
        }
    }
}

impl Interp<'_> {
    /// Where a case keeps the field of a given name.
    fn position(&self, case: &str, field: &str) -> usize {
        let found = self.model.cases.find(case).and_then(|c| c.names.iter().position(|n| n == field));
        found.expect("the checker only lets through fields the case has")
    }
}

/// Whether a value has the shape a pattern asks for. The names the pattern
/// gives are added to `env`; the caller takes them off again.
fn fits<'e>(pat: &'e Pat, v: &Value, env: &mut Env<'e>) -> bool {
    match (pat, v) {
        (Pat::Any, _) => true,
        (Pat::Name(name), _) => {
            env.push((name.as_str(), v.clone()));
            true
        }
        (Pat::Lit(want), _) => want == v,
        (Pat::Case(case, inner), Value::Case(name, values)) => {
            **case == **name && inner.iter().zip(values.iter()).all(|(p, v)| fits(p, v, env))
        }
        (Pat::Case(..), _) => false,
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

/// The positions a slice asks for, if they are all there.
fn span(from: i64, to: i64, length: usize) -> Option<(usize, usize)> {
    let (from, to) = (usize::try_from(from).ok()?, usize::try_from(to).ok()?);
    (from <= to && to <= length).then_some((from, to))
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
        // Whole numbers of any size: nothing overflows.
        (Op::Add, Big(a), Big(b)) => Ok(Big(a.plus(&b))),
        (Op::Sub, Big(a), Big(b)) => Ok(Big(a.minus(&b))),
        (Op::Mul, Big(a), Big(b)) => Ok(Big(a.times(&b))),
        // As for an int: toward zero, and the remainder takes the sign of the left side.
        (Op::Div | Op::Rem, Big(a), Big(b)) => match a.over(&b) {
            Some((quotient, left)) => Ok(Big(if op == Op::Div { quotient } else { left })),
            None => fault(line, "division by zero"),
        },
        // IEEE 754 double precision, each operation rounded on its own.
        (Op::Add, F64(a), F64(b)) => finite64(line, a + b, "this addition"),
        (Op::Sub, F64(a), F64(b)) => finite64(line, a - b, "this subtraction"),
        (Op::Mul, F64(a), F64(b)) => finite64(line, a * b, "this multiplication"),
        (Op::Div, F64(a), F64(b)) => finite64(line, a / b, "this division"),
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
        (Op::Lt, Big(a), Big(b)) => Ok(Bool(a < b)),
        (Op::Le, Big(a), Big(b)) => Ok(Bool(a <= b)),
        (Op::Gt, Big(a), Big(b)) => Ok(Bool(a > b)),
        (Op::Ge, Big(a), Big(b)) => Ok(Bool(a >= b)),
        (Op::Lt, F64(a), F64(b)) => Ok(Bool(a < b)),
        (Op::Le, F64(a), F64(b)) => Ok(Bool(a <= b)),
        (Op::Gt, F64(a), F64(b)) => Ok(Bool(a > b)),
        (Op::Ge, F64(a), F64(b)) => Ok(Bool(a >= b)),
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
    // An f64 can say exactly where an int ends: from -2^63 up to, but not including, 2^63.
    let whole64 = |x: f64| {
        if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&x) {
            Ok(Int(x as i64))
        } else {
            fault(line, format!("{x:?} is not an int"))
        }
    };
    match (name, args) {
        ("floor", [F64(x)]) => whole64(x.floor()),
        ("ceil", [F64(x)]) => whole64(x.ceil()),
        ("trunc", [F64(x)]) => whole64(x.trunc()),
        // An int or an f32 as an f64. An f32 is the same number; an int is the nearest, ties to even.
        ("to_f64", [Int(n)]) => Ok(F64(*n as f64)),
        ("to_f64", [F32(x)]) => Ok(F64(*x as f64)),
        // The f32 nearest to an f64, in one rounding, ties to even. There is
        // none when that would be 2^128 or more.
        ("to_f32", [F64(x)]) => match *x as f32 {
            y if y.is_finite() => Ok(F32(y)),
            _ => fault(line, format!("{x:?} is too large to be an f32; ask `fits_f32` first")),
        },
        ("fits_f32", [F64(x)]) => Ok(Bool((*x as f32).is_finite())),
        ("min", [F64(a), F64(b)]) => Ok(F64(if b < a { *b } else { *a })),
        ("max", [F64(a), F64(b)]) => Ok(F64(if b > a { *b } else { *a })),
        ("abs", [F64(x)]) => Ok(F64(x.abs())),
        ("sqrt", [F64(x)]) => finite64(line, x.sqrt(), "this square root"),
        ("to_big", [Int(n)]) => Ok(Big(crate::big::Big::from_int(*n))),
        // Digits only: a minus sign goes in front of the call.
        ("big_of", [Text(s)]) => match crate::big::Big::from_digits(s) {
            Some(n) => Ok(Big(n)),
            None => fault(line, format!("{s:?} is not a whole number written in digits")),
        },
        ("to_int", [Big(n)]) => match n.to_int() {
            Some(i) => Ok(Int(i)),
            None => fault(line, format!("{n} is too large to be an int; ask `fits_int` first")),
        },
        ("fits_int", [Big(n)]) => Ok(Bool(n.to_int().is_some())),
        ("to_text", [Big(n)]) => Ok(Text(n.to_string())),
        ("min", [Big(a), Big(b)]) => Ok(Big(if b < a { b.clone() } else { a.clone() })),
        ("max", [Big(a), Big(b)]) => Ok(Big(if b > a { b.clone() } else { a.clone() })),
        ("abs", [Big(n)]) => Ok(Big(n.abs())),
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
        // The positions from `from` up to, but not including, `to`. Nothing is cut down to fit.
        ("slice", [Text(s), Int(from), Int(to)]) => match span(*from, *to, s.chars().count()) {
            Some((from, to)) => Ok(Text(s.chars().skip(from).take(to - from).collect())),
            None => fault(line, format!("there is no slice from {from} to {to} of {s:?}")),
        },
        ("slice", [List(items), Int(from), Int(to)]) => match span(*from, *to, items.len()) {
            // The whole list is the list itself, which keeps it recognisable down a recursion.
            Some((0, to)) if to == items.len() => Ok(List(items.clone())),
            Some((from, to)) => Ok(List(Rc::new(items[from..to].to_vec()))),
            None => fault(line, format!("there is no slice from {from} to {to} of a list of {}", items.len())),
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
        // The f32 whose 32 bits are a number from 0 to 4294967295, sign bit highest.
        ("f32_from_bits", [Int(n)]) => match u32::try_from(*n).map(f32::from_bits) {
            Ok(x) if x.is_finite() => Ok(F32(x)),
            Ok(_) => fault(line, format!("the bits {n} are an infinity or not a number, which no f32 in a spec may be")),
            Err(_) => fault(line, format!("{n} is not 32 bits: the bits of an f32 are a number from 0 to 4294967295")),
        },
        ("bits_of", [F32(x)]) => Ok(Int(x.to_bits() as i64)),
        ("starts_with", [Text(s), Text(p)]) => Ok(Bool(s.starts_with(p.as_str()))),
        ("ends_with", [Text(s), Text(p)]) => Ok(Bool(s.ends_with(p.as_str()))),
        ("contains", [Text(s), Text(p)]) => Ok(Bool(s.contains(p.as_str()))),
        _ => unreachable!("the checker rules out other calls"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::check;
    use crate::parse::{parse_cell, parse_spec};

    fn model(source: &str) -> Model {
        let spec = parse_spec(source).unwrap_or_else(|d| panic!("{}: {source}", d.msg));
        check(spec, &[]).unwrap_or_else(|d| panic!("{}: {source}", d[0].msg))
    }

    /// What a spec gives for one expression, written the way a value prints,
    /// or the fault it meets.
    fn give(source: &str, asked: &str) -> Result<String, String> {
        let (source, asked) = (source.to_string(), asked.to_string());
        // The tool runs on a thread with a large stack, so the tests do too.
        let worker = std::thread::Builder::new().stack_size(512 << 20).spawn(move || {
            let model = model(&source);
            let e = parse_cell(&asked, 1).unwrap_or_else(|d| panic!("{}: {asked}", d.msg));
            let result = match Interp::new(&model).eval(&e, &mut Vec::new()) {
                Ok(v) => Ok(v.to_string()),
                Err(Stop::Fault { msg, .. }) | Err(Stop::Rejected(msg)) => Err(msg),
            };
            result
        });
        worker.expect("a thread").join().expect("the question can be asked")
    }

    fn gives(source: &str, asked: &str, want: &str) {
        assert_eq!(give(source, asked).as_deref(), Ok(want), "{asked}");
    }

    fn faults(source: &str, asked: &str, about: &str) {
        match give(source, asked) {
            Ok(v) => panic!("{asked} gave {v}, but should be a fault"),
            Err(msg) => assert!(msg.contains(about), "{asked}\n  said: {msg}\n  wanted something about: {about}"),
        }
    }

    #[test]
    fn a_slice_holds_the_positions_asked_for_or_is_a_fault() {
        let none = "define unused() -> int = 0";
        gives(none, "slice(\"hello\", 1, 3)", "\"el\"");
        gives(none, "slice(\"hello\", 0, 5)", "\"hello\"");
        gives(none, "slice(\"hello\", 5, 5)", "\"\"");
        gives(none, "slice(\"\", 0, 0)", "\"\"");
        gives(none, "slice([7, 8, 9], 1, 3)", "[8, 9]");
        gives(none, "slice([7, 8, 9], 3, 3)", "[]");
        gives(none, "slice([], 0, 0)", "[]");
        gives(none, "slice(slice(\"abba\", 1, 4), 1, 2)", "\"b\"");
        // Positions count characters, not bytes.
        gives(none, "slice(\"né日本😀x\", 1, 5)", "\"é日本😀\"");
        faults(none, "slice(\"hello\", 2, 6)", "there is no slice from 2 to 6");
        faults(none, "slice(\"hello\", -1, 2)", "there is no slice from -1 to 2");
        faults(none, "slice(\"hello\", 3, 2)", "there is no slice from 3 to 2");
        faults(none, "slice(\"hello\", 6, 6)", "there is no slice");
        faults(none, "slice([7], 0, 2)", "there is no slice from 0 to 2 of a list of 1");
        faults(none, "slice([7], 9223372036854775807, 9223372036854775807)", "there is no slice");
    }

    const NONE: &str = "define unused() -> int = 0";

    #[test]
    fn the_bits_of_an_f32_are_one_number_and_back() {
        gives(NONE, "f32_from_bits(1065353216)", "1.0");
        gives(NONE, "f32_from_bits(1065353217)", "1.0000001");
        gives(NONE, "f32_from_bits(3221225472)", "-2.0");
        gives(NONE, "f32_from_bits(0)", "0.0");
        gives(NONE, "f32_from_bits(1)", "1e-45");
        gives(NONE, "f32_from_bits(2147483648)", "-0.0");
        gives(NONE, "f32_from_bits(2139095039)", "3.4028235e38");
        gives(NONE, "bits_of(1.0)", "1065353216");
        gives(NONE, "bits_of(-1.0)", "3212836864");
        gives(NONE, "bits_of(0.1)", "1036831949");
        gives(NONE, "bits_of(0.0)", "0");
        // Negating zero changes its bits, though the two zeros are equal.
        gives(NONE, "bits_of(-f32_from_bits(0))", "2147483648");
        gives(NONE, "f32_from_bits(2147483648) == 0.0", "true");
        gives(NONE, "f32_from_bits(bits_of(1.0) + 1)", "1.0000001");
        gives(NONE, "bits_of(f32_from_bits(4286578687))", "4286578687");
        faults(NONE, "f32_from_bits(2139095040)", "an infinity or not a number");
        faults(NONE, "f32_from_bits(2143289344)", "an infinity or not a number");
        faults(NONE, "f32_from_bits(4286578688)", "an infinity or not a number");
        faults(NONE, "f32_from_bits(4294967295)", "an infinity or not a number");
        faults(NONE, "f32_from_bits(4294967296)", "is not 32 bits");
        faults(NONE, "f32_from_bits(-1)", "is not 32 bits");
        faults(NONE, "f32_from_bits(bits_of(340282350000000000000000000000000000000.0) + 1)", "an infinity");
    }

    #[test]
    fn a_big_has_no_limit_and_divides_as_an_int_does() {
        gives(NONE, "to_big(9223372036854775807) + to_big(1)", "9223372036854775808");
        gives(NONE, "big_of(\"18446744073709551616\") * big_of(\"18446744073709551616\")", "340282366920938463463374607431768211456");
        gives(NONE, "to_big(1) - big_of(\"18446744073709551616\")", "-18446744073709551615");
        gives(NONE, "-big_of(\"007\")", "-7");
        gives(NONE, "-to_big(0) == to_big(0)", "true");
        gives(NONE, "to_text(-big_of(\"0\"))", "\"0\"");
        gives(NONE, "to_text(-big_of(\"18446744073709551616\") * to_big(10))", "\"-184467440737095516160\"");
        gives(NONE, "[to_big(7) / to_big(2), to_big(-7) / to_big(2), to_big(7) / to_big(-2), to_big(-7) / to_big(-2)]", "[3, -3, -3, 3]");
        gives(NONE, "[to_big(7) % to_big(2), to_big(-7) % to_big(2), to_big(7) % to_big(-2), to_big(-7) % to_big(-2)]", "[1, -1, 1, -1]");
        gives(NONE, "abs(-big_of(\"18446744073709551616\"))", "18446744073709551616");
        gives(NONE, "min(to_big(-5), to_big(3))", "-5");
        gives(NONE, "max(to_big(-5), to_big(3))", "3");
        gives(NONE, "big_of(\"18446744073709551616\") < big_of(\"18446744073709551617\")", "true");
        gives(NONE, "-big_of(\"18446744073709551616\") < -big_of(\"18446744073709551617\")", "false");
        gives(NONE, "to_big(7) >= to_big(7) and to_big(7) <= to_big(7) and not (to_big(7) > to_big(7))", "true");
        gives(NONE, "to_int(big_of(\"9223372036854775807\"))", "9223372036854775807");
        gives(NONE, "to_int(-big_of(\"9223372036854775808\")) + 1", "-9223372036854775807");
        gives(NONE, "fits_int(big_of(\"9223372036854775808\"))", "false");
        gives(NONE, "fits_int(-big_of(\"9223372036854775808\"))", "true");
        gives(NONE, "fits_int(-big_of(\"9223372036854775809\"))", "false");
        faults(NONE, "to_int(big_of(\"9223372036854775808\"))", "is too large to be an int; ask `fits_int` first");
        faults(NONE, "to_int(-big_of(\"9223372036854775809\"))", "too large to be an int");
        faults(NONE, "to_big(7) / to_big(0)", "division by zero");
        faults(NONE, "to_big(7) % (to_big(3) - to_big(3))", "division by zero");
        for text in ["", "-1", "1.1", " 1", "1 ", "1a", "-"] {
            faults(NONE, &format!("big_of({text:?})"), "is not a whole number written in digits");
        }
        // An int still overflows: only a big has no limit.
        faults(NONE, "9223372036854775807 + 1", "integer overflow");
    }

    /// The bits of what an f64 expression gives, as sixteen hex digits.
    fn double_bits(asked: &str) -> String {
        let source = format!("define ask() -> f64 = {asked}");
        let model = model(&source);
        match Interp::new(&model).invoke(model.find("ask").expect("defined"), &[]) {
            Ok(Value::F64(x)) => format!("{:016x}", x.to_bits()),
            Ok(v) => panic!("{asked} gave {v}"),
            Err(_) => "fault".to_string(),
        }
    }

    #[test]
    fn an_f64_is_double_precision_rounded_one_operation_at_a_time() {
        assert_eq!(double_bits("to_f64(1.5)"), "3ff8000000000000");
        assert_eq!(double_bits("to_f64(3)"), "4008000000000000");
        // A tenth as an f32 holds it is not a tenth as an f64 holds it.
        assert_eq!(double_bits("to_f64(0.1)"), "3fb99999a0000000");
        assert_eq!(double_bits("to_f64(1) / to_f64(10)"), "3fb999999999999a");
        assert_eq!(double_bits("to_f64(1) / to_f64(10) + to_f64(2) / to_f64(10)"), "3fd3333333333334");
        assert_eq!(double_bits("to_f64(3) / to_f64(10)"), "3fd3333333333333");
        assert_eq!(double_bits("sqrt(to_f64(2))"), "3ff6a09e667f3bcd");
        // An int past 2^53 goes to the nearest f64, and half way to the even one.
        assert_eq!(double_bits("to_f64(9007199254740993)"), "4340000000000000");
        assert_eq!(double_bits("to_f64(9007199254740995)"), "4340000000000002");
        assert_eq!(double_bits("to_f64(9223372036854775807)"), "43e0000000000000");
        // Zeros keep their signs.
        assert_eq!(double_bits("-to_f64(0)"), "8000000000000000");
        assert_eq!(double_bits("to_f64(0) * to_f64(-1)"), "8000000000000000");
        assert_eq!(double_bits("-to_f64(0) + to_f64(0)"), "0000000000000000");
        assert_eq!(double_bits("sqrt(-to_f64(0))"), "8000000000000000");
        assert_eq!(double_bits("abs(-to_f64(0))"), "0000000000000000");
        // Of two zeros, min and max give the first.
        assert_eq!(double_bits("min(to_f64(0), -to_f64(0))"), "0000000000000000");
        assert_eq!(double_bits("max(-to_f64(0), to_f64(0))"), "8000000000000000");
        assert_eq!(double_bits("min(to_f64(3), to_f64(-4))"), "c010000000000000");
        // Too large, a division by zero and the root of a number below zero are faults.
        let huge = "to_f64(340282350000000000000000000000000000000.0)";
        assert_eq!(double_bits(&format!("{huge} * {huge}")), "4fefffffc0000020");
        assert_eq!(double_bits(&format!("{huge} * {huge} * {huge} * {huge} * {huge} * {huge} * {huge} * {huge} * {huge}")), "fault");
        assert_eq!(double_bits("to_f64(1) / to_f64(0)"), "fault");
        assert_eq!(double_bits("to_f64(0) / to_f64(0)"), "fault");
        assert_eq!(double_bits("sqrt(to_f64(-4))"), "fault");
        // Too small is not: it is rounded, to zero if need be.
        let tiny = "to_f64(0.000000000000000000000000000000000000000000001)";
        assert_eq!(double_bits(&format!("{tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny}")), "0000000080000000");
        assert_eq!(double_bits(&format!("{tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny}")), "0000000000000000");
    }

    #[test]
    fn an_f64_goes_back_to_an_f32_in_one_rounding_or_to_a_whole_number() {
        gives(NONE, "to_f32(to_f64(0.1))", "0.1");
        gives(NONE, "bits_of(to_f32(to_f64(1) / to_f64(3)))", "1051372203");
        // Half way between two f32s goes to the even one.
        gives(NONE, "to_f32(to_f64(16777217))", "16777216.0");
        gives(NONE, "to_f32(to_f64(16777219))", "16777220.0");
        // The int is rounded once as an f64 and again as an f32, which is not what to_f32 of the int gives.
        gives(NONE, "bits_of(to_f32(to_f64(1152921573326323713)))", "1568669696");
        gives(NONE, "bits_of(to_f32(1152921573326323713))", "1568669697");
        // The largest f32 and half a step more is half way to 2^128: there is no nearest f32.
        let most = "to_f64(340282350000000000000000000000000000000.0)";
        let half_step = "to_f64(10141204801825835000000000000000.0)";
        gives(NONE, &format!("fits_f32({most})"), "true");
        gives(NONE, &format!("fits_f32({most} + {half_step})"), "false");
        gives(NONE, &format!("fits_f32({most} + {half_step} / to_f64(2))"), "true");
        gives(NONE, &format!("to_f32({most} + {half_step} / to_f64(2))"), "3.4028235e38");
        faults(NONE, &format!("to_f32({most} + {half_step})"), "is too large to be an f32; ask `fits_f32` first");
        faults(NONE, &format!("to_f32(-{most} * {most})"), "too large to be an f32");
        // Too small for an f32 is zero, with its sign.
        gives(NONE, "bits_of(to_f32(-to_f64(0.000000000000000000000000000000000000000000001) / to_f64(4)))", "2147483648");
        gives(NONE, "[floor(to_f64(2.5)), ceil(to_f64(2.5)), trunc(to_f64(2.5))]", "[2, 3, 2]");
        gives(NONE, "[floor(to_f64(-2.5)), ceil(to_f64(-2.5)), trunc(to_f64(-2.5))]", "[-3, -2, -2]");
        gives(NONE, "floor(to_f64(4503599627370496) - to_f64(0.5))", "4503599627370495");
        // An f64 says exactly where an int ends: -2^63 is one, 2^63 is not.
        gives(NONE, "floor(to_f64(-9223372036854775807))", "-9223372036854775808");
        gives(NONE, "trunc(to_f64(9223372036854775295))", "9223372036854774784");
        faults(NONE, "trunc(to_f64(9223372036854775807))", "is not an int");
        faults(NONE, "floor(to_f64(-9223372036854775807) * to_f64(2))", "is not an int");
        // An f32 is still turned away where it always was.
        faults(NONE, "floor(9100000000000000000.0)", "is too large to turn into an int");
        gives(NONE, "to_f64(1) / to_f64(3) < to_f64(to_f32(to_f64(1) / to_f64(3)))", "true");
        gives(NONE, "to_f64(0) == -to_f64(0)", "true");
        gives(NONE, "to_f64(9007199254740992) == to_f64(9007199254740993)", "true");
    }

    /// An f32 operation done on f64s and brought back is the f32 operation,
    /// fault for fault: an f64 has digits enough that rounding twice changes
    /// nothing. This is what lets a spec say in f64s what f32 software owes.
    #[test]
    fn f32_arithmetic_done_in_f64_and_brought_back_is_f32_arithmetic() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        // Any bits that are an f32, with the smallest and the largest sizes drawn often.
        let mut draw = || loop {
            let bits = next() as u32;
            let bits = match next() % 6 {
                0 => bits & 0x807f_ffff,
                1 => (bits & 0x80ff_ffff) | 0x7f00_0000,
                2 => (bits & 0x80ff_ffff) | 0x3f00_0000,
                _ => bits,
            };
            if f32::from_bits(bits).is_finite() {
                return f32::from_bits(bits);
            }
        };
        let bits = |r: Result<Value, Stop>| match r {
            Ok(Value::F32(x)) => Some(x.to_bits()),
            Ok(v) => panic!("{v} is not an f32"),
            Err(_) => None,
        };
        let narrowed = |r: Result<Value, Stop>| bits(r.and_then(|d| builtin("to_f32", &[d], 1)));
        let wide = |x: f32| Value::F64(x as f64);
        for _ in 0..300_000 {
            let (a, b) = (draw(), draw());
            for op in [Op::Add, Op::Sub, Op::Mul, Op::Div] {
                let single = bits(binary(op, Value::F32(a), Value::F32(b), 1));
                let double = binary(op, wide(a), wide(b), 1);
                // Only dividing by zero is a fault of the f64 operation itself.
                assert_eq!(double.is_err(), op == Op::Div && b == 0.0, "{a:?} {} {b:?}", op.symbol());
                assert_eq!(narrowed(double), single, "{a:?} {} {b:?}", op.symbol());
            }
            let single = bits(builtin("sqrt", &[Value::F32(a)], 1));
            assert_eq!(narrowed(builtin("sqrt", &[wide(a)], 1)), single, "sqrt({a:?})");
        }
    }

    /// Two calls whose arguments are equal but not the same bits are two
    /// calls, and equal bigs are one however they were made.
    #[test]
    fn calls_with_new_kinds_of_number_are_remembered_by_what_they_are() {
        let spec = "define bits(d: f64) -> f32 = to_f32(d)\n\
                    define climb(n: big, top: big) -> big = if n >= top then n else max(climb(n + to_big(1), top), climb(n + to_big(1), top))";
        gives(spec, "[bits_of(bits(to_f64(0))), bits_of(bits(-to_f64(0)))]", "[0, 2147483648]");
        gives(spec, "[bits_of(bits(-to_f64(0))), bits_of(bits(to_f64(0)))]", "[2147483648, 0]");
        // Without remembering, this would be 2 ** 300 calls.
        gives(spec, "climb(big_of(\"18446744073709551616\"), big_of(\"18446744073709551916\"))", "18446744073709551916");
    }

    #[test]
    fn a_big_or_an_f64_outside_its_term_is_turned_away() {
        let spec = "term Dozen: big, 0..12\nterm Share: f64, 0.0..1.5\n\
                    requirement twice(d: Dozen) -> Dozen = d + d\n\
                    requirement rest(s: Share) -> Share = to_f64(1.5) - s";
        let model = model(spec);
        let it = Interp::new(&model);
        let twice = |n: i64| it.invoke(model.find("twice").expect("defined"), &[Value::Big(crate::big::Big::from_int(n))]);
        assert!(matches!(twice(6), Ok(Value::Big(n)) if n.to_string() == "12"));
        assert!(matches!(twice(0), Ok(_)));
        assert!(matches!(twice(13), Err(Stop::Rejected(_))));
        assert!(matches!(twice(-1), Err(Stop::Rejected(_))));
        assert!(matches!(twice(7), Err(Stop::Fault { .. })), "14 is outside the declared result");
        let rest = |x: f64| it.invoke(model.find("rest").expect("defined"), &[Value::F64(x)]);
        assert!(matches!(rest(1.5), Ok(Value::F64(x)) if x == 0.0));
        assert!(matches!(rest(0.0), Ok(_)));
        assert!(matches!(rest(1.5f64.next_up()), Err(Stop::Rejected(_))));
        assert!(matches!(rest(-f64::MIN_POSITIVE), Err(Stop::Rejected(_))));
    }

    const SHAPES: &str = "term Shape: Dot | Box(int) | Pair(Shape, Shape)\nterm Both: Two(Shape, Shape)\nterm Mark: Flag(text, bool)\n";

    #[test]
    fn the_first_pattern_that_fits_decides() {
        let spec = format!(
            "{SHAPES}define f(n: int, s: Shape) -> Shape = let k = n in let l = s in
               match s
                 | Box(0)                      -> Box(100)
                 | Dot | Box(-1)               -> Box(200)
                 | Box(_)                      -> Box(k)
                 | Pair(Pair(l, Dot), Box(k))  -> Pair(l, Box(k))
                 | Pair(Box(k), _)             -> Box(k + 1)
                 | else                        -> l
             define g(m: Mark) -> int = match m | Flag(\"a\", true) -> 1 | Flag(_, false) -> 2 | Flag(_, _) -> 3"
        );
        gives(&spec, "f(7, Box(0))", "Box(100)");
        gives(&spec, "f(7, Dot)", "Box(200)");
        gives(&spec, "f(7, Box(-1))", "Box(200)");
        // An underscore names nothing, so k is still what it was outside.
        gives(&spec, "f(7, Box(5))", "Box(7)");
        gives(&spec, "f(7, Pair(Pair(Box(1), Dot), Box(2)))", "Pair(Box(1), Box(2))");
        // The names of a pattern that did not fit are gone again.
        gives(&spec, "f(7, Pair(Pair(Box(1), Box(9)), Box(2)))", "Pair(Pair(Box(1), Box(9)), Box(2))");
        gives(&spec, "f(7, Pair(Box(1), Dot))", "Box(2)");
        gives(&spec, "f(7, Pair(Dot, Dot))", "Pair(Dot, Dot)");
        gives(&spec, "g(Flag(\"a\", true))", "1");
        gives(&spec, "g(Flag(\"a\", false))", "2");
        gives(&spec, "g(Flag(\"b\", true))", "3");
    }

    #[test]
    fn only_the_branch_taken_is_worked_out() {
        let spec = format!("{SHAPES}define f(s: Shape) -> int = match s | Dot -> 1 / 0 | Box(0) -> 1 / 0 | else -> 2");
        gives(&spec, "f(Box(1))", "2");
        faults(&spec, "f(Dot)", "division by zero");
        faults(&spec, "f(Box(0))", "division by zero");
    }

    #[test]
    fn a_let_gives_its_else_when_the_pattern_does_not_fit() {
        let spec = format!(
            "{SHAPES}define f(k: int, s: Shape) -> int = let Box(k) = s else k in k + 1
             define g(s: Shape) -> Shape = let Two(_, r) = Two(s, Box(3)) in r
             define h(s: Shape) -> int = let Pair(Box(1), Box(k)) = s else 1 / 0 in k
             define i(s: Shape) -> int = let Dot = s else 5 in 1 / 0"
        );
        gives(&spec, "f(10, Box(4))", "5");
        gives(&spec, "f(10, Dot)", "10");
        gives(&spec, "g(Dot)", "Box(3)");
        gives(&spec, "h(Pair(Box(1), Box(6)))", "6");
        faults(&spec, "h(Pair(Box(2), Box(6)))", "division by zero");
        gives(&spec, "i(Box(1))", "5");
        faults(&spec, "i(Dot)", "division by zero");
    }

    const NEST: &str = "term Pair: Both(a: int, b: int)\nterm Nest: Wrap(p: Pair, a: int)\ndefine unused() -> int = 0\n";

    #[test]
    fn a_field_is_read_by_name_and_a_copy_changes_only_what_it_names() {
        gives(NEST, "Both(1, 2).a", "1");
        gives(NEST, "Both(1, 2).b", "2");
        gives(NEST, "Wrap(Both(3, 4), 5).p.b", "4");
        gives(NEST, "Wrap(Both(3, 4), 5).a", "5");
        gives(NEST, "-Both(1, 2).a + Both(1, 2).b", "1");
        gives(NEST, "Both(1, 2) with a = 0", "Both(0, 2)");
        gives(NEST, "Both(1, 2) with b = 0, a = 5", "Both(5, 0)");
        gives(NEST, "Both(1, 2) with a = Both(1, 2).b + 3", "Both(5, 2)");
        gives(NEST, "Wrap(Both(3, 4), 5) with p = Both(1, 2) with b = 0, a = 4", "Wrap(Both(4, 0), 5)");
        gives(NEST, "(Wrap(Both(3, 4), 5) with p = Both(1, 2), a = 4).a", "4");
        gives(NEST, "[Both(1, 2) with a = 0, Both(3, 4)]", "[Both(0, 2), Both(3, 4)]");
        // The value copied is worked out once, and every new value from it as it was.
        let swap = format!("{NEST}define swap(p: Pair) -> Pair = p with a = p.b, b = p.a");
        gives(&swap, "swap(Both(1, 2))", "Both(2, 1)");
        // Everything written is worked out, read or not.
        faults(NEST, "(Both(1, 2) with a = 1 / 0).b", "division by zero");
        faults(NEST, "Both(1, 1 / 0).a", "division by zero");
    }

    #[test]
    fn a_copy_past_a_fields_limits_is_a_fault_where_it_is_handed_on() {
        let spec = "term Digit: int, 0..9\nterm Code: Key(d: Digit)\n\
                    define bump(k: Code) -> Code = k with d = k.d + 5\n\
                    define twice(k: Code) -> Code = bump(bump(k))";
        gives(spec, "bump(Key(4))", "Key(9)");
        faults(spec, "bump(Key(5))", "outside its declared result");
        faults(spec, "twice(Key(3))", "outside its declared result");
    }

    const GUARDED: &str = "define g(a: int, b: int) -> int where b < a = a - b\n\
                           define f(a: int, b: int) -> int = if b < a then g(a, b) else 0\n\
                           define d(a: int, b: int) -> int where b % a == 0 = b / a\n\
                           define e(a: int, b: int) -> int where a != 0 and b % a == 0 = b / a\n\
                           define down(n: int) -> int where n <= 0 or down(n - 1) >= 0 = n";

    #[test]
    fn a_call_that_breaks_a_condition_is_a_fault() {
        gives(GUARDED, "g(3, 1)", "2");
        faults(GUARDED, "g(1, 3)", "`g` is called with a=1, b=3, which breaks its condition");
        faults(GUARDED, "g(2, 2)", "breaks its condition");
        // The condition is about the arguments of the call, not the caller's names.
        gives(GUARDED, "g(g(3, 1), 1)", "1");
        faults(GUARDED, "g(g(2, 1), 1)", "`g` is called with a=1, b=1");
        // A call that is never worked out breaks nothing.
        gives(GUARDED, "f(1, 3)", "0");
        gives(GUARDED, "f(3, 1)", "2");
        // A fault in the condition is a fault of the call; `and` leaves its right side alone.
        faults(GUARDED, "d(0, 3)", "division by zero");
        faults(GUARDED, "e(0, 3)", "breaks its condition");
        gives(GUARDED, "e(3, 6)", "2");
        // A condition may call its own definition.
        gives(GUARDED, "down(50)", "50");
    }

    #[test]
    fn meets_says_whether_arguments_keep_a_condition() {
        let model = model(GUARDED);
        let it = Interp::new(&model);
        let ask = |name: &str, a: i64, b: i64| it.meets(model.find(name).expect("defined"), &[Value::Int(a), Value::Int(b)]);
        assert!(matches!(ask("g", 3, 1), Ok(true)));
        assert!(matches!(ask("g", 1, 3), Ok(false)));
        assert!(matches!(ask("f", 1, 3), Ok(true)), "no condition is a condition that always holds");
        assert!(matches!(ask("d", 0, 3), Err(Stop::Fault { .. })));
    }

    /// A call that kept its condition is remembered; one that broke it is
    /// not mistaken for it, and stays a fault however often it is asked.
    #[test]
    fn calls_are_still_worked_out_once_with_the_new_values() {
        let spec = "term Pair: Both(a: int, b: int)\n\
                    define climb(n: int, p: Pair) -> int where n >= 0\n\
                      = if n == 0 then p.a else max(climb(n - 1, p with b = 0), climb(n - 1, p with b = 0)) + 1\n\
                    define halves(t: text) -> int\n\
                      = if len(t) <= 1 then 1 else halves(slice(t, 0, len(t) / 2)) + halves(slice(t, 0, len(t) / 2))";
        // Without remembering, these would be 2 ** 200 calls.
        gives(spec, "climb(200, Both(1, 2))", "201");
        gives(spec, "halves(\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\")", "256");
        faults(spec, "climb(-1, Both(1, 2))", "breaks its condition");
        faults(spec, "climb(0, Both(1, 2)) + climb(-1, Both(1, 2))", "breaks its condition");
        // Two copies that differ in one field are different arguments.
        let apart = "term Pair: Both(a: int, b: int)\ndefine first(p: Pair) -> int = p.a";
        gives(apart, "first(Both(1, 2) with a = 5) + first(Both(1, 2) with a = 7)", "12");
    }

    #[test]
    fn the_limits_still_hold_inside_conditions_and_patterns() {
        let spec = "term Shape: Dot | Box(int)\n\
                    define deep(n: int) -> int where n <= 0 or deep(n - 1) >= 0 = n\n\
                    define wide(n: int, s: Shape) -> int = match s | Box(0) -> 0 | else -> wide(n + 1, s) + wide(n + 2, s)";
        gives(spec, "deep(5000)", "5000");
        faults(spec, "deep(20000)", "more than 10000 deep");
        faults(spec, "wide(0, Dot)", "more than 10000 deep");
    }
}
