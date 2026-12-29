//! Runs requirements. This is what computes the expected answer for any input.

use crate::ast::*;
use crate::check::{Model, Req};
use crate::host::Host;
use crate::num::{self, Int, Num};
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

/// A Real that is not finite is no number: too large, a division by zero or
/// the square root of a number below zero is a fault.
fn finite(line: usize, x: f64, what: &str) -> Result<f64, Stop> {
    if x.is_finite() {
        Ok(x)
    } else {
        fault(line, format!("{what} does not give a finite number"))
    }
}

fn finite32(line: usize, x: f32, what: &str) -> Result<Value, Stop> {
    if x.is_finite() {
        Ok(Value::F32(x))
    } else {
        fault(line, format!("{what} does not give a finite number in 32 bits"))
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
            // The checker settles every written number; one that it never saw is its own value.
            Kind::Num(w) => Ok(w.own()),
            Kind::Conv(c, inner) => {
                let v = self.ev(inner, env)?;
                // Most values are already what they are used as.
                match (c, &v) {
                    (Conv::Integer | Conv::Number, Value::Int(_)) => return Ok(v),
                    (Conv::Fit(Num::I64), Value::Int(Int::Small(_))) => return Ok(v),
                    _ => {}
                }
                match num::convert(*c, v.clone()) {
                    Some(v) => Ok(v),
                    None => fault(line, match c {
                        Conv::Real => format!("no Real is equal to {v}, and nothing loses precision without it being written; say f64(...)"),
                        Conv::Integer => format!("{v} is a Real, where an Integer is needed; say which with floor, ceil, trunc or round"),
                        Conv::Natural => format!("{v} is not a Natural"),
                        Conv::Fit(k) => format!("{v} does not fit {k}"),
                        Conv::Number | Conv::F64 => format!("{v} is not a number"),
                    }),
                }
            }
            Kind::Within(l, tol, r) => {
                let (a, b) = (self.ev(l, env)?, self.ev(r, env)?);
                Ok(Value::Bool(tol.holds(&a, &b)))
            }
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
            // Zero minus it. For a Real it changes the sign and nothing else, for zero too.
            Kind::Neg(inner) => match self.ev(inner, env)? {
                Value::Int(n) => Ok(Value::Int(n.neg())),
                Value::Real(x) => Ok(Value::Real(-x)),
                Value::F32(x) => Ok(Value::F32(-x)),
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
        // A written Integer fits the Integer equal to it. A Real is never one.
        (Pat::Lit(want), _) => want == v,
        (Pat::Case(case, inner), Value::Case(name, values)) => {
            **case == **name && inner.iter().zip(values.iter()).all(|(p, v)| fits(p, v, env))
        }
        (Pat::Case(..), _) => false,
    }
}

/// The positions a slice asks for, if they are all there.
fn span(from: &Int, to: &Int, length: usize) -> Option<(usize, usize)> {
    let (from, to) = (from.to_usize()?, to.to_usize()?);
    (from <= to && to <= length).then_some((from, to))
}

/// Whether two values are equal. Numbers are compared as the numbers they
/// are, so the two zeros of a sized type for a Real are equal.
pub fn equal(a: &Value, b: &Value) -> bool {
    let all = |x: &[Value], y: &[Value]| x.len() == y.len() && x.iter().zip(y).all(|(p, q)| equal(p, q));
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Text(x), Value::Text(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y) || all(x, y),
        (Value::Case(m, x), Value::Case(n, y)) => m == n && (Rc::ptr_eq(x, y) || all(x, y)),
        _ => num::order(a, b).is_some_and(|o| o.is_eq()),
    }
}

/// Arithmetic on two Reals of one precision, each operation rounded on its own.
fn real_op(op: Op, a: f64, b: f64, line: usize) -> Result<f64, Stop> {
    match op {
        Op::Add => finite(line, a + b, "this addition"),
        Op::Sub => finite(line, a - b, "this subtraction"),
        Op::Mul => finite(line, a * b, "this multiplication"),
        Op::Div => finite(line, a / b, "this division"),
        _ => fault(
            line,
            format!("`{}` takes Integers only, and this number turned out to be a Real", op.symbol()),
        ),
    }
}

fn binary(op: Op, a: Value, b: Value, line: usize) -> Result<Value, Stop> {
    use Value::*;
    match (op, a, b) {
        (Op::Concat, Text(a), Text(b)) => Ok(Text(a + &b)),
        (Op::Concat, List(a), List(b)) => Ok(List(Rc::new(a.iter().chain(b.iter()).cloned().collect()))),
        (Op::Eq | Op::Ne, a, b) => {
            // Only a Number can turn out to be a Real here: the checker
            // refuses the two signs beside a type that is one.
            if matches!(a, Real(_)) || matches!(b, Real(_)) {
                return fault(
                    line,
                    format!("`{}` is asked of a number that turned out to be a Real; say how close with `within`", op.symbol()),
                );
            }
            Ok(Bool(equal(&a, &b) == (op == Op::Eq)))
        }
        (Op::Lt | Op::Le | Op::Gt | Op::Ge, a, b) => {
            // As the two numbers they are, with no rounding.
            let order = match (&a, &b) {
                (Int(x), Int(y)) => x.cmp(y),
                _ => num::order(&a, &b).unwrap_or_else(|| unreachable!("the checker lets only numbers be ordered")),
            };
            Ok(Bool(match op {
                Op::Lt => order.is_lt(),
                Op::Le => order.is_le(),
                Op::Gt => order.is_gt(),
                _ => order.is_ge(),
            }))
        }
        // Integers are exact, and can never be too large.
        (Op::Add, Int(a), Int(b)) => Ok(Int(a.add(&b))),
        (Op::Sub, Int(a), Int(b)) => Ok(Int(a.sub(&b))),
        (Op::Mul, Int(a), Int(b)) => Ok(Int(a.mul(&b))),
        (op, Int(a), Int(b)) => {
            if b.is_zero() {
                return fault(line, "division by zero");
            }
            let pair = if matches!(op, Op::FloorDiv | Op::Mod) { a.div_mod(&b) } else { a.quot_rem(&b) };
            let Some((quotient, left)) = pair else { return fault(line, "division by zero") };
            Ok(match op {
                // The true quotient: an Integer when it divides exactly, and
                // otherwise the Real nearest to it, in one rounding.
                Op::Div if left.is_zero() => Int(quotient),
                Op::Div => Real(finite(line, num::quotient(&a, &b), "this division")?),
                Op::FloorDiv | Op::Quot => Int(quotient),
                _ => Int(left),
            })
        }
        // A sized type for a Real: one operation at a time, rounded to its
        // own precision, a half going to the even neighbour.
        (Op::Add, F32(a), F32(b)) => finite32(line, a + b, "this addition"),
        (Op::Sub, F32(a), F32(b)) => finite32(line, a - b, "this subtraction"),
        (Op::Mul, F32(a), F32(b)) => finite32(line, a * b, "this multiplication"),
        (Op::Div, F32(a), F32(b)) => finite32(line, a / b, "this division"),
        (op, F64(a), F64(b)) => real_op(op, a, b, line).map(F64),
        (op, Real(a), Real(b)) => real_op(op, a, b, line).map(Real),
        // A Number is worked out as Integers when both are, and as Reals
        // otherwise. The Integer becomes the Real equal to it, or is a fault.
        (op, Int(a), Real(b)) => real_op(op, as_real(&a, line)?, b, line).map(Real),
        (op, Real(a), Int(b)) => real_op(op, a, as_real(&b, line)?, line).map(Real),
        _ => unreachable!("the checker rules out other combinations"),
    }
}

fn as_real(n: &Int, line: usize) -> Result<f64, Stop> {
    match num::exact_real(n) {
        Some(d) => Ok(d),
        None => fault(line, format!("no Real is equal to {n}, and nothing loses precision without it being written; say f64(...)")),
    }
}

fn builtin(name: &str, args: &[Value], line: usize) -> Result<Value, Stop> {
    use Value::*;
    // The name of a type: a number taken to a sized type, or a text read as a number.
    if let Some(k) = Num::from_name(name) {
        let [v] = args else { unreachable!("the checker hands the name of a type one value") };
        return match num::moved(k, v) {
            Some(v) => Ok(v),
            None => fault(line, match v {
                Text(t) => format!("{t:?} does not say {}", match k {
                    Num::Integer => "an Integer: digits, with at most a minus sign in front",
                    _ => "a Real: digits, or digits, a point and digits, with at most a minus sign in front",
                }),
                Real(_) if !k.is_real() => format!("{v} is a Real, and `{k}` takes an Integer; say which with floor, ceil, trunc or round"),
                _ if k.is_real() => format!("{v} is too large for {k} to hold"),
                _ => format!("{v} does not fit {k}"),
            }),
        };
    }
    match (name, args) {
        ("floor" | "ceil" | "trunc" | "round", [v]) => match num::rounded(name, v) {
            Some(n) => Ok(n),
            None => unreachable!("the checker lets only numbers be rounded"),
        },
        ("text", [v]) => match num::text_of(v) {
            Some(t) => Ok(Text(t)),
            None => unreachable!("the checker lets only numbers be made text"),
        },
        // One of the two numbers, in the type where they meet.
        ("min", [a, b]) => Ok(if num::order(b, a).is_some_and(|o| o.is_lt()) { b.clone() } else { a.clone() }),
        ("max", [a, b]) => Ok(if num::order(b, a).is_some_and(|o| o.is_gt()) { b.clone() } else { a.clone() }),
        ("abs", [Int(n)]) => Ok(Int(n.abs())),
        ("abs", [Real(x)]) => Ok(Real(x.abs())),
        ("abs", [F64(x)]) => Ok(F64(x.abs())),
        ("abs", [F32(x)]) => Ok(F32(x.abs())),
        ("sqrt", [Real(x)]) => finite(line, x.sqrt(), "this square root").map(Real),
        ("sqrt", [F64(x)]) => finite(line, x.sqrt(), "this square root").map(F64),
        ("sqrt", [F32(x)]) => finite32(line, x.sqrt(), "this square root"),
        ("len", [Text(s)]) => Ok(Value::count(s.chars().count())),
        ("len", [List(items)]) => Ok(Value::count(items.len())),
        // Positions count from zero. Asking for one that is not there is the spec's mistake.
        ("at", [List(items), Int(i)]) => match i.to_usize().and_then(|i| items.get(i)) {
            Some(v) => Ok(v.clone()),
            None => fault(line, format!("there is no item {i} in a list of {}", items.len())),
        },
        ("char_at", [Text(s), Int(i)]) => match i.to_usize().and_then(|i| s.chars().nth(i)) {
            Some(c) => Ok(Text(c.to_string())),
            None => fault(line, format!("there is no character {i} in {s:?}")),
        },
        // The positions from `from` up to, but not including, `to`. Nothing is cut down to fit.
        ("slice", [Text(s), Int(from), Int(to)]) => match span(from, to, s.chars().count()) {
            Some((from, to)) => Ok(Text(s.chars().skip(from).take(to - from).collect())),
            None => fault(line, format!("there is no slice from {from} to {to} of {s:?}")),
        },
        ("slice", [List(items), Int(from), Int(to)]) => match span(from, to, items.len()) {
            // The whole list is the list itself, which keeps it recognisable down a recursion.
            Some((0, to)) if to == items.len() => Ok(List(items.clone())),
            Some((from, to)) => Ok(List(Rc::new(items[from..to].to_vec()))),
            None => fault(line, format!("there is no slice from {from} to {to} of a list of {}", items.len())),
        },
        // A character's Unicode number, and back.
        ("code", [Text(s)]) => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Ok(Value::int(c as i64)),
                _ => fault(line, format!("`code` needs exactly one character, not {s:?}")),
            }
        }
        ("char", [Int(n)]) => match n.small().and_then(|n| u32::try_from(n).ok()).and_then(char::from_u32) {
            Some(c) => Ok(Text(c.to_string())),
            None => fault(line, format!("{n} is not the number of any character")),
        },
        // The bits of a sized type for a Real, read as one Integer, sign bit highest.
        ("bits", [F32(x)]) => Ok(Value::int(x.to_bits() as i64)),
        ("bits", [F64(x)]) => Ok(Int(num::Int::from_u64(x.to_bits()))),
        ("f32_from_bits", [Int(n)]) => match n.small().and_then(|n| u32::try_from(n).ok()).map(f32::from_bits) {
            Some(x) if x.is_finite() => Ok(F32(x)),
            Some(_) => fault(line, format!("the bits {n} are an infinity or not a number, which no f32 in a spec may be")),
            None => fault(line, format!("{n} is not 32 bits: the bits of an f32 are an Integer from 0 to 4294967295")),
        },
        ("f64_from_bits", [Int(n)]) => match n.to_u64().map(f64::from_bits) {
            Some(x) if x.is_finite() => Ok(F64(x)),
            Some(_) => fault(line, format!("the bits {n} are an infinity or not a number, which no f64 in a spec may be")),
            None => fault(line, format!("{n} is not 64 bits: the bits of an f64 are an Integer from 0 to 18446744073709551615")),
        },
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
    use crate::parse::parse_spec;

    fn model(source: &str) -> Model {
        let spec = parse_spec(source).unwrap_or_else(|d| panic!("{}: {source}", d.msg));
        check(spec, &[]).unwrap_or_else(|d| panic!("{}: {source}", d[0].msg))
    }

    /// A value with its sort and, for a Real, its bits: what `Value::same` goes by.
    fn exact(v: &Value) -> String {
        match v {
            Value::Int(n) => format!("Integer {n}"),
            Value::Real(x) => format!("Real {x:?} {:016x}", x.to_bits()),
            Value::F32(x) => format!("f32 {x:?} {:08x}", x.to_bits()),
            Value::F64(x) => format!("f64 {x:?} {:016x}", x.to_bits()),
            Value::List(items) => format!("[{}]", items.iter().map(exact).collect::<Vec<_>>().join(", ")),
            Value::Case(name, values) => format!("{name}({})", values.iter().map(exact).collect::<Vec<_>>().join(", ")),
            other => other.to_string(),
        }
    }

    /// What a spec gives for one expression, as it prints and exactly, or
    /// the fault it meets. The expression is checked with the spec, as the
    /// value of a `let` in a property of it, so every written number in it
    /// has met its type.
    fn give(source: &str, asked: &str) -> Result<(String, String), String> {
        let source = format!("{source}\nproperty for all unused_: bool: let asked_ = {asked} in true");
        // The tool runs on a thread with a large stack, so the tests do too.
        let worker = std::thread::Builder::new().stack_size(512 << 20).spawn(move || {
            let model = model(&source);
            let Some(Kind::Let(_, value, _)) = model.props.last().map(|p| &p.body.kind) else { panic!("no property") };
            let result = match Interp::new(&model).eval(value, &mut Vec::new()) {
                Ok(v) => Ok((v.to_string(), exact(&v))),
                Err(Stop::Fault { msg, .. }) | Err(Stop::Rejected(msg)) => Err(msg),
            };
            result
        });
        worker.expect("a thread").join().expect("the question can be asked")
    }

    /// The answer, written the way a value prints.
    fn gives(source: &str, asked: &str, want: &str) {
        assert_eq!(give(source, asked).map(|(shown, _)| shown).as_deref(), Ok(want), "{asked}");
    }

    /// The answer exactly: the same sort of value, and for a Real the same bits.
    fn is(source: &str, asked: &str, want: Value) {
        assert_eq!(give(source, asked).map(|(_, found)| found), Ok(exact(&want)), "{asked}");
    }

    fn faults(source: &str, asked: &str, about: &str) {
        match give(source, asked) {
            Ok((v, _)) => panic!("{asked} gave {v}, but should be a fault"),
            Err(msg) => assert!(msg.contains(about), "{asked}\n  said: {msg}\n  wanted something about: {about}"),
        }
    }

    fn int(digits: &str) -> Value {
        Value::Int(Int::parse(digits).unwrap_or_else(|| panic!("{digits} is not an Integer")))
    }

    const NONE: &str = "define unused() -> integer = 0";

    #[test]
    fn a_slice_holds_the_positions_asked_for_or_is_a_fault() {
        gives(NONE, "slice(\"hello\", 1, 3)", "\"el\"");
        gives(NONE, "slice(\"hello\", 0, 5)", "\"hello\"");
        gives(NONE, "slice(\"hello\", 5, 5)", "\"\"");
        gives(NONE, "slice(\"\", 0, 0)", "\"\"");
        gives(NONE, "slice([7, 8, 9], 1, 3)", "[8, 9]");
        gives(NONE, "slice([7, 8, 9], 3, 3)", "[]");
        gives(NONE, "slice([], 0, 0)", "[]");
        gives(NONE, "slice(slice(\"abba\", 1, 4), 1, 2)", "\"b\"");
        // Positions count characters, not bytes.
        gives(NONE, "slice(\"né日本😀x\", 1, 5)", "\"é日本😀\"");
        faults(NONE, "slice(\"hello\", 2, 6)", "there is no slice from 2 to 6");
        faults(NONE, "slice(\"hello\", -1, 2)", "there is no slice from -1 to 2");
        faults(NONE, "slice(\"hello\", 3, 2)", "there is no slice from 3 to 2");
        faults(NONE, "slice(\"hello\", 6, 6)", "there is no slice");
        faults(NONE, "slice([7], 0, 2)", "there is no slice from 0 to 2 of a list of 1");
        faults(NONE, "slice([7], 9223372036854775807, 9223372036854775807)", "there is no slice");
        faults(NONE, "slice([7], 0, 99999999999999999999)", "there is no slice from 0 to 99999999999999999999");
        // A position that is a quotient is one when it divides exactly.
        gives(NONE, "slice(\"hello\", 4 / 2, 3)", "\"l\"");
        faults(NONE, "slice(\"hello\", 5 / 2, 3)", "where an Integer is needed");
        gives(NONE, "at([7, 8, 9], 4 / 2)", "9");
        faults(NONE, "at([7, 8, 9], 3 / 2)", "where an Integer is needed");
        faults(NONE, "at([7, 8, 9], 18446744073709551616)", "there is no item 18446744073709551616");
        faults(NONE, "char_at(\"abc\", -1)", "there is no character -1");
        gives(NONE, "[len(\"né日本😀x\"), len([1, 2]), code(\"A\")]", "[6, 2, 65]");
        gives(NONE, "char(code(\"é\") + 0)", "\"é\"");
        faults(NONE, "char(99999999999999999999)", "is not the number of any character");
    }

    #[test]
    fn the_bits_of_an_f32_are_one_number_and_back() {
        gives(NONE, "f32_from_bits(1065353216)", "1.0");
        gives(NONE, "f32_from_bits(1065353217)", "1.0000001");
        gives(NONE, "f32_from_bits(3221225472)", "-2.0");
        gives(NONE, "f32_from_bits(0)", "0.0");
        gives(NONE, "f32_from_bits(1)", "1e-45");
        gives(NONE, "f32_from_bits(2147483648)", "-0.0");
        gives(NONE, "f32_from_bits(2139095039)", "3.4028235e38");
        gives(NONE, "bits(f32(1.0))", "1065353216");
        gives(NONE, "bits(f32(-1.0))", "3212836864");
        gives(NONE, "bits(f32(0.1))", "1036831949");
        gives(NONE, "bits(f32(0.0))", "0");
        // Negating zero changes its bits, though the two zeros are equal.
        gives(NONE, "bits(-f32_from_bits(0))", "2147483648");
        gives(NONE, "f32_from_bits(2147483648) == 0.0", "true");
        gives(NONE, "f32_from_bits(bits(f32(1.0)) + 1)", "1.0000001");
        gives(NONE, "bits(f32_from_bits(4286578687))", "4286578687");
        is(NONE, "f32_from_bits(1036831949)", Value::F32(0.1));
        faults(NONE, "f32_from_bits(2139095040)", "an infinity or not a number");
        faults(NONE, "f32_from_bits(2143289344)", "an infinity or not a number");
        faults(NONE, "f32_from_bits(4286578688)", "an infinity or not a number");
        faults(NONE, "f32_from_bits(4294967295)", "an infinity or not a number");
        faults(NONE, "f32_from_bits(4294967296)", "is not 32 bits");
        faults(NONE, "f32_from_bits(-1)", "is not 32 bits");
        faults(NONE, "f32_from_bits(18446744073709551616)", "is not 32 bits");
        faults(NONE, "f32_from_bits(bits(f32(340282350000000000000000000000000000000.0)) + 1)", "an infinity");
        // A Number that is the bits is taken by its value.
        gives(NONE, "f32_from_bits(2130706432 / 2)", "1.0");
        faults(NONE, "f32_from_bits(3 / 2)", "where an Integer is needed");
    }

    /// The bits of 64 are an Integer from 0 to 18446744073709551615, which
    /// 64 bits with a sign do not hold.
    #[test]
    fn the_bits_of_an_f64_are_one_integer_and_back() {
        gives(NONE, "bits(f64(1.0))", "4607182418800017408");
        gives(NONE, "bits(f64(0.1))", &0.1f64.to_bits().to_string());
        gives(NONE, "bits(f64(0.0))", "0");
        gives(NONE, "bits(-f64(0.0))", "9223372036854775808");
        gives(NONE, "bits(f64(-2.0))", "13835058055282163712");
        is(NONE, "f64_from_bits(4607182418800017408)", Value::F64(1.0));
        is(NONE, "f64_from_bits(1)", Value::F64(5e-324));
        is(NONE, "f64_from_bits(9223372036854775808)", Value::F64(-0.0));
        is(NONE, "f64_from_bits(18442240474082181119)", Value::F64(-f64::MAX));
        is(NONE, "f64_from_bits(bits(f64(1.0)) + 1)", Value::F64(1.0f64.next_up()));
        gives(NONE, "bits(f64_from_bits(18442240474082181119))", "18442240474082181119");
        faults(NONE, "f64_from_bits(9218868437227405312)", "an infinity or not a number");
        faults(NONE, "f64_from_bits(18442240474082181120)", "an infinity or not a number");
        faults(NONE, "f64_from_bits(18446744073709551615)", "an infinity or not a number");
        faults(NONE, "f64_from_bits(18446744073709551616)", "is not 64 bits");
        faults(NONE, "f64_from_bits(-1)", "is not 64 bits");
    }

    #[test]
    fn an_integer_has_no_limit() {
        gives(NONE, "9223372036854775807 + 1", "9223372036854775808");
        gives(NONE, "-9223372036854775808 - 1", "-9223372036854775809");
        gives(NONE, "18446744073709551616 * 18446744073709551616", "340282366920938463463374607431768211456");
        gives(NONE, "9223372036854775807 * 9223372036854775807", "85070591730234615847396907784232501249");
        gives(NONE, "1 - 18446744073709551616", "-18446744073709551615");
        gives(NONE, "340282366920938463463374607431768211456 - 340282366920938463463374607431768211455", "1");
        gives(NONE, "-integer(\"007\")", "-7");
        gives(NONE, "-integer(\"0\") == 0", "true");
        gives(NONE, "text(-integer(\"0\"))", "\"0\"");
        gives(NONE, "text(-18446744073709551616 * 10)", "\"-184467440737095516160\"");
        gives(NONE, "abs(-18446744073709551616)", "18446744073709551616");
        gives(NONE, "abs(-9223372036854775808)", "9223372036854775808");
        gives(NONE, "-(-9223372036854775808)", "9223372036854775808");
        gives(NONE, "[min(-5, 3), max(-5, 3)]", "[-5, 3]");
        gives(NONE, "max(18446744073709551616, 18446744073709551617)", "18446744073709551617");
        gives(NONE, "18446744073709551616 < 18446744073709551617", "true");
        gives(NONE, "-18446744073709551616 < -18446744073709551617", "false");
        gives(NONE, "18446744073709551616 == 4294967296 * 4294967296", "true");
        gives(NONE, "18446744073709551616 != 18446744073709551617", "true");
        gives(NONE, "7 >= 7 and 7 <= 7 and not (7 > 7)", "true");
        // An Integer made small again is the small one it is equal to.
        is(NONE, "18446744073709551616 - 18446744073709551611", Value::int(5));
        is(NONE, "18446744073709551616 * 18446744073709551616 quot 18446744073709551616", int("18446744073709551616"));
    }

    /// `div` and `mod` round down, `quot` and `rem` toward zero. What is
    /// left over takes the sign of the second number with the first pair
    /// and of the first number with the second.
    #[test]
    fn the_four_words_divide_integers_down_or_toward_zero() {
        gives(NONE, "[7 div 2, -7 div 2, 7 div -2, -7 div -2]", "[3, -4, -4, 3]");
        gives(NONE, "[7 mod 2, -7 mod 2, 7 mod -2, -7 mod -2]", "[1, 1, -1, -1]");
        gives(NONE, "[7 quot 2, -7 quot 2, 7 quot -2, -7 quot -2]", "[3, -3, -3, 3]");
        gives(NONE, "[7 rem 2, -7 rem 2, 7 rem -2, -7 rem -2]", "[1, -1, 1, -1]");
        gives(NONE, "[6 div 2, 6 mod 2, -6 div 2, -6 mod 2, 6 quot -2, 6 rem -2]", "[3, 0, -3, 0, -3, 0]");
        gives(NONE, "[0 div 5, 0 mod -5, 0 quot 5, 0 rem -5]", "[0, 0, 0, 0]");
        gives(NONE, "-36893488147419103233 div 18446744073709551616", "-3");
        gives(NONE, "-36893488147419103233 mod 18446744073709551616", "18446744073709551615");
        gives(NONE, "-36893488147419103233 quot 18446744073709551616", "-2");
        gives(NONE, "-36893488147419103233 rem 18446744073709551616", "-1");
        gives(NONE, "-9223372036854775808 div -1", "9223372036854775808");
        gives(NONE, "-9223372036854775808 quot -1", "9223372036854775808");
        // They bind as `*` does, from the left.
        gives(NONE, "1 + 17 div 2 * 3 mod 5", "5");
        gives(NONE, "-7 div 2", "-4");
        for word in ["div", "mod", "quot", "rem"] {
            faults(NONE, &format!("7 {word} 0"), "division by zero");
            faults(NONE, &format!("18446744073709551616 {word} (3 - 3)"), "division by zero");
        }
        // A Number is divided this way when it is an Integer, and is a fault when it is not.
        let spec = "define down(a: number, b: number) -> number = a div b\ndefine left(a: number, b: number) -> number = a rem b";
        is(spec, "down(8, 3)", Value::int(2));
        is(spec, "left(-8, 3)", Value::int(-2));
        is(spec, "down(6 / 2, 2)", Value::int(1));
        faults(spec, "down(8.0, 2)", "takes Integers only");
        faults(spec, "left(8, 2.0)", "takes Integers only");
        faults(spec, "down(7 / 2, 2)", "turned out to be a Real");
    }

    #[test]
    fn in_a_sized_type_the_answer_must_still_fit() {
        let spec = "define add(a: u8, b: u8) -> u8 = a + b\n\
                    define less(a: u8, b: u8) -> u8 = a - b\n\
                    define times(a: i8, b: i8) -> i8 = a * b\n\
                    define wider(a: u8, b: u16) -> u16 = a + b\n\
                    define far(a: i32, b: i64) -> i64 = a + b\n\
                    define top(a: i32) -> i32 = a + 1\n\
                    define apart(a: i64, b: u64) -> integer = a + b\n\
                    define minus(a: i8) -> i8 = -a\n\
                    define none(a: u8) -> u8 = -a\n\
                    define size(a: i8) -> i8 = abs(a)\n\
                    define down(a: i8, b: i8) -> i8 = a div b\n\
                    define toward(a: i8, b: i8) -> i8 = a quot b\n\
                    define left(a: i8, b: i8) -> i8 = a mod b\n\
                    define mixed(a: i8, b: i16) -> i16 = a div b\n\
                    define half(a: u8) -> u8 = a div 2\n\
                    define more(a: u8) -> u8 = a + 55\n\
                    define most(a: u8) -> u8 = a + 56\n\
                    define plain(a: u8) -> integer = a + 300\n\
                    define under(a: u8) -> integer = a + -5\n\
                    define signed(a: i8) -> i8 = a + -5";
        gives(spec, "add(200, 55)", "255");
        faults(spec, "add(200, 100)", "300 does not fit u8");
        faults(spec, "less(3, 5)", "-2 does not fit u8");
        gives(spec, "less(5, 3)", "2");
        faults(spec, "times(16, 8)", "128 does not fit i8");
        gives(spec, "times(-16, 8)", "-128");
        // Two sized types, one inside the other, meet in the wider.
        gives(spec, "wider(200, 100)", "300");
        faults(spec, "wider(1, 65535)", "does not fit u16");
        faults(spec, "far(1, 9223372036854775807)", "9223372036854775808 does not fit i64");
        gives(spec, "far(2147483647, 2147483647)", "4294967294");
        faults(spec, "top(2147483647)", "does not fit i32");
        // With and without a sign they meet as plain Integers.
        gives(spec, "apart(9223372036854775807, 18446744073709551615)", "27670116110564327422");
        // A minus sign is zero minus the number, in its own type.
        faults(spec, "minus(-128)", "128 does not fit i8");
        gives(spec, "minus(127)", "-127");
        faults(spec, "none(1)", "-1 does not fit u8");
        gives(spec, "none(0)", "0");
        faults(spec, "size(-128)", "128 does not fit i8");
        gives(spec, "size(-127)", "127");
        // The words stay in the sized type.
        faults(spec, "down(-128, -1)", "128 does not fit i8");
        faults(spec, "toward(-128, -1)", "128 does not fit i8");
        gives(spec, "left(-128, -1)", "0");
        gives(spec, "mixed(-128, -1)", "128");
        gives(spec, "half(255)", "127");
        // A written number that takes the type on is in it, and one that cannot is not.
        gives(spec, "more(200)", "255");
        faults(spec, "most(200)", "256 does not fit u8");
        gives(spec, "plain(200)", "500");
        gives(spec, "under(3)", "-2");
        gives(spec, "signed(3)", "-2");
        faults(spec, "signed(-126)", "-131 does not fit i8");
        // The plain types do not fail for size, though a Natural is not below zero.
        let plain = "define less(a: natural, b: natural) -> integer = a - b\n\
                     define kept(a: natural, b: natural) -> natural = a - b\n\
                     define minus(a: natural) -> integer = -a\n\
                     define none() -> natural = -1";
        gives(plain, "less(3, 5)", "-2");
        gives(plain, "kept(5, 3)", "2");
        faults(plain, "kept(3, 5)", "-2 is not a Natural");
        gives(plain, "minus(5)", "-5");
        faults(plain, "none()", "-1 is not a Natural");
        gives(plain, "kept(18446744073709551616 * 18446744073709551616, 1)", "340282366920938463463374607431768211455");
    }

    #[test]
    fn division_gives_an_integer_when_exact_and_the_nearest_real_when_not() {
        is(NONE, "6 / 2", Value::int(3));
        is(NONE, "-6 / 2", Value::int(-3));
        is(NONE, "0 / 5", Value::int(0));
        is(NONE, "7 / 2", Value::Real(3.5));
        is(NONE, "-7 / 2", Value::Real(-3.5));
        is(NONE, "1 / 10", Value::Real(0.1));
        is(NONE, "1 / 3", Value::Real(1.0 / 3.0));
        is(NONE, "1267650600228229401496703205376 / 316912650057057350374175801344", Value::int(4));
        is(NONE, "340282366920938463463374607431768211456 / 18446744073709551616", int("18446744073709551616"));
        // Two to the power 100 over 3 is 6004799503160661 and a third, times two to the power 46.
        is(NONE, "1267650600228229401496703205376 / 3", Value::Real(6004799503160661.0 * 70368744177664.0));
        is(NONE, "9007199254740993 / 2", Value::Real(4503599627370496.0));
        // One rounding, from the two Integers as they are. Made into Reals
        // first they would be 9007199254740996 and 9007199254740992, whose
        // quotient is the next Real up.
        is(NONE, "9007199254740995 / 9007199254740993", Value::Real(1.0f64.next_up()));
        assert_eq!(9007199254740995u64 as f64 / 9007199254740993u64 as f64, 1.0f64.next_up().next_up());
        // A quotient too small to hold is rounded like any other.
        is(NONE, "1 / 340282366920938463463374607431768211456", Value::Real(2.0f64.powi(-128)));
        // On sized types it means the same, and the Integer it gives is a plain one.
        let spec = "define over(a: i64, b: i64) -> number = a / b\n\
                    define small(a: u8, b: u8) -> number = a / b\n\
                    define apart(a: u8, b: i64) -> number = a / b\n\
                    define any(a: number, b: number) -> number = a / b\n\
                    define whole(a: integer, b: integer) -> integer = a / b";
        is(spec, "over(-9223372036854775808, -1)", int("9223372036854775808"));
        is(spec, "small(7, 2)", Value::Real(3.5));
        is(spec, "small(6, 2)", Value::int(3));
        is(spec, "apart(6, -2)", Value::int(-3));
        is(spec, "any(2, 1)", Value::int(2));
        is(spec, "any(2.0, 1)", Value::Real(2.0));
        is(spec, "whole(6, 2)", Value::int(3));
        faults(spec, "whole(7, 2)", "3.5 is a Real, where an Integer is needed");
        // With a Real on either side it is a division of Reals, even when the quotient is whole.
        is(NONE, "6.0 / 2", Value::Real(3.0));
        is(NONE, "7 / 2.0", Value::Real(3.5));
        faults(NONE, "7 / 0", "division by zero");
        faults(NONE, "0 / 0", "division by zero");
        faults(NONE, "18446744073709551616 / (2 - 2)", "division by zero");
        faults(NONE, "7.0 / 0", "does not give a finite number");
        faults(NONE, "7.0 / 0.0", "does not give a finite number");
        faults(spec, "any(6.0, 0)", "does not give a finite number");
    }

    #[test]
    fn an_integer_with_a_real_gives_a_real_or_is_a_fault() {
        is(NONE, "3 * 1.5", Value::Real(4.5));
        is(NONE, "1.5 * 2", Value::Real(3.0));
        is(NONE, "0.1 + 0.2", Value::Real(0.30000000000000004));
        is(NONE, "9007199254740994 + 0.0", Value::Real(9007199254740994.0));
        faults(NONE, "9007199254740993 + 0.0", "no Real is equal to 9007199254740993");
        faults(NONE, "0.5 * 9223372036854775807", "no Real is equal to");
        is(NONE, "1267650600228229401496703205376 * 0.5", Value::Real(2.0f64.powi(99)));
        let spec = "define twice(a: number) -> number = a * 2\n\
                    define sum(a: number, b: number) -> number = a + b\n\
                    define plain(n: integer) -> real = n\n\
                    define scaled(speed: f32, count: integer) -> real = speed * count\n\
                    define back(speed: f32, count: integer) -> f32 = f32(speed * count)";
        // The kind of the answer follows the values.
        is(spec, "twice(3)", Value::int(6));
        is(spec, "twice(1.5)", Value::Real(3.0));
        is(spec, "sum(2, 0.5)", Value::Real(2.5));
        is(spec, "sum(255, 255)", Value::int(510));
        faults(spec, "sum(9007199254740993, 0.5)", "no Real is equal to");
        // An Integer used where a Real is needed becomes the Real equal to it.
        is(spec, "plain(3)", Value::Real(3.0));
        is(spec, "plain(9007199254740992)", Value::Real(9007199254740992.0));
        faults(spec, "plain(9007199254740993)", "no Real is equal to 9007199254740993");
        // An f32 with an Integer is worked out as Reals, in 64 bits.
        is(spec, "scaled(16777216, 16777217)", Value::Real(16777216.0 * 16777217.0));
        is(spec, "back(0.5, 3)", Value::F32(1.5));
        is(NONE, "sqrt(16)", Value::Real(4.0));
        is(NONE, "sqrt(2)", Value::Real(2.0f64.sqrt()));
        faults(NONE, "sqrt(-4)", "does not give a finite number");
        faults(NONE, "sqrt(9007199254740993)", "no Real is equal to");
    }

    /// A number used where a plain type below its own is needed is checked
    /// by its value.
    #[test]
    fn down_among_the_plain_types_is_checked_by_the_value() {
        let spec = "define whole(a: number) -> integer = a\n\
                    define count(a: integer) -> natural = a\n\
                    define either(a: number) -> natural = a\n\
                    define same(a: number) -> bool = a == 2\n\
                    define other(a: number, b: number) -> bool = a != b\n\
                    define narrow(a: number) -> u8 = u8(a)";
        is(spec, "whole(3)", Value::int(3));
        is(spec, "whole(18446744073709551616)", int("18446744073709551616"));
        // A Real is not an Integer, however whole its value.
        faults(spec, "whole(3.0)", "3.0 is a Real, where an Integer is needed");
        faults(spec, "whole(3.5)", "where an Integer is needed");
        is(spec, "count(0)", Value::int(0));
        faults(spec, "count(-1)", "-1 is not a Natural");
        is(spec, "either(7)", Value::int(7));
        faults(spec, "either(-7)", "is not a Natural");
        faults(spec, "either(7.0)", "is not a Natural");
        // Equality of a Number is a fault when it turns out to be a Real.
        gives(spec, "same(2)", "true");
        gives(spec, "same(3)", "false");
        gives(spec, "same(4 / 2)", "true");
        faults(spec, "same(2.0)", "turned out to be a Real");
        faults(spec, "same(5 / 2)", "turned out to be a Real");
        gives(spec, "other(2, 3)", "true");
        faults(spec, "other(2, 3.0)", "turned out to be a Real");
        gives(spec, "narrow(2)", "2");
        faults(spec, "narrow(2.0)", "is a Real");
        faults(spec, "narrow(256)", "256 does not fit u8");
    }

    #[test]
    fn a_number_is_rounded_to_an_integer_of_any_size() {
        gives(NONE, "[floor(2.5), ceil(2.5), trunc(2.5), round(2.5)]", "[2, 3, 2, 3]");
        gives(NONE, "[floor(-2.5), ceil(-2.5), trunc(-2.5), round(-2.5)]", "[-3, -2, -2, -3]");
        // A half goes away from zero, not to the even neighbour.
        gives(NONE, "[round(0.5), round(-0.5), round(1.5), round(3.5), round(-3.5)]", "[1, -1, 2, 4, -4]");
        gives(NONE, "[round(2.4), round(2.6), round(-2.4), round(-2.6), round(3.0)]", "[2, 3, -2, -3, 3]");
        gives(NONE, "round(0.49999999999999994)", "0");
        gives(NONE, "[floor(-0.0), ceil(-0.5), trunc(-0.9)]", "[0, 0, 0]");
        is(NONE, "round(2.5)", Value::int(3));
        // Of an Integer each gives that Integer.
        gives(NONE, "[floor(3), ceil(-3), trunc(3), round(18446744073709551617)]", "[3, -3, 3, 18446744073709551617]");
        // Of a sized type and of a Number.
        gives(NONE, "[round(f32(2.6)), floor(f32(2.6)), round(f64(-2.5)), ceil(f64(2.1))]", "[3, 2, -3, 3]");
        gives(NONE, "[round(7 / 2), floor(-7 / 2), ceil(6 / 2)]", "[4, -4, 3]");
        // A Real past 64 bits of Integer is rounded to the Integer it is.
        gives(NONE, "floor(1267650600228229401496703205376.0)", "1267650600228229401496703205376");
        gives(NONE, "round(-1267650600228229401496703205376.0)", "-1267650600228229401496703205376");
        gives(NONE, "ceil(9223372036854775808.0)", "9223372036854775808");
        gives(NONE, "trunc(f64(9223372036854775807))", "9223372036854775808");
        gives(NONE, "floor(f64(-9223372036854775807) * 2)", "-18446744073709551616");
        gives(NONE, "floor(9100000000000000000.0)", "9100000000000000000");
        gives(NONE, "floor(f64(-9223372036854775807))", "-9223372036854775808");
        gives(NONE, "trunc(f64(9223372036854775295))", "9223372036854774784");
        gives(NONE, "floor(f64(4503599627370496) - 0.5)", "4503599627370495");
        gives(NONE, "round(f32(340282350000000000000000000000000000000.0))", "340282346638528859811704183484516925440");
        gives(NONE, "-round(2.5)", "-3");
        gives(NONE, "u8(round(254.5))", "255");
        faults(NONE, "u8(round(255.5))", "256 does not fit u8");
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
        assert_eq!(double_bits("1.5"), "3ff8000000000000");
        assert_eq!(double_bits("3"), "4008000000000000");
        assert_eq!(double_bits("f64(3)"), "4008000000000000");
        // A tenth as an f32 holds it is not a tenth as an f64 holds it.
        assert_eq!(double_bits("f64(f32(0.1))"), "3fb99999a0000000");
        assert_eq!(double_bits("f64(0.1)"), "3fb999999999999a");
        assert_eq!(double_bits("0.1"), "3fb999999999999a");
        assert_eq!(double_bits("f64(1) / f64(10)"), "3fb999999999999a");
        assert_eq!(double_bits("f64(1) / 10 + f64(2) / 10"), "3fd3333333333334");
        assert_eq!(double_bits("f64(3) / 10"), "3fd3333333333333");
        assert_eq!(double_bits("sqrt(f64(2))"), "3ff6a09e667f3bcd");
        // An Integer past 2^53 goes to the nearest f64, and half way to the even one.
        assert_eq!(double_bits("f64(9007199254740993)"), "4340000000000000");
        assert_eq!(double_bits("f64(9007199254740995)"), "4340000000000002");
        assert_eq!(double_bits("f64(9223372036854775807)"), "43e0000000000000");
        assert_eq!(double_bits("f64(18446744073709551616 * 18446744073709551616 + 1)"), "47f0000000000000");
        // Zeros keep their signs.
        assert_eq!(double_bits("-f64(0)"), "8000000000000000");
        assert_eq!(double_bits("-0.0"), "8000000000000000");
        assert_eq!(double_bits("f64(0) * -1"), "8000000000000000");
        assert_eq!(double_bits("-f64(0) + f64(0)"), "0000000000000000");
        assert_eq!(double_bits("sqrt(-f64(0))"), "8000000000000000");
        assert_eq!(double_bits("abs(-f64(0))"), "0000000000000000");
        // Of two zeros, min and max give the first.
        assert_eq!(double_bits("min(f64(0), -f64(0))"), "0000000000000000");
        assert_eq!(double_bits("max(-f64(0), f64(0))"), "8000000000000000");
        assert_eq!(double_bits("min(f64(3), f64(-4))"), "c010000000000000");
        // Too large, a division by zero and the root of a number below zero are faults.
        let huge = "f64(f32(340282350000000000000000000000000000000.0))";
        assert_eq!(double_bits(&format!("{huge} * {huge}")), "4fefffffc0000020");
        assert_eq!(double_bits(&format!("{huge} * {huge} * {huge} * {huge} * {huge} * {huge} * {huge} * {huge} * {huge}")), "fault");
        assert_eq!(double_bits("f64(1) / f64(0)"), "fault");
        assert_eq!(double_bits("f64(0) / f64(0)"), "fault");
        assert_eq!(double_bits("sqrt(f64(-4))"), "fault");
        let most = format!("17976931348623157{}.0", "0".repeat(292));
        assert_eq!(double_bits(&most), "7fefffffffffffff");
        assert_eq!(double_bits(&format!("f64({most}) * 2")), "fault");
        assert_eq!(double_bits(&format!("{most} + f64({most})")), "fault");
        // Too small is not: it is rounded, to zero if need be.
        let tiny = "f64(f32(0.000000000000000000000000000000000000000000001))";
        assert_eq!(double_bits(&format!("{tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny}")), "0000000080000000");
        assert_eq!(double_bits(&format!("{tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny} * {tiny}")), "0000000000000000");
    }

    #[test]
    fn an_f32_is_single_precision_rounded_one_operation_at_a_time() {
        let spec = "define add(a: f32, b: f32) -> f32 = a + b\n\
                    define wide(a: f64, b: f64) -> f64 = a + b\n\
                    define mixed(a: f32, b: f64) -> f64 = a + b\n\
                    define times(a: f32, b: f32) -> f32 = a * b\n\
                    define scaled(a: f32, b: f64) -> f64 = a * b\n\
                    define over(a: f32, b: f32) -> f32 = a / b\n\
                    define next(a: f32) -> f32 = a + 1\n\
                    define long(a: f32) -> real = a + 16777217";
        // In 32 bits 16777216 and 1 make 16777216.
        is(spec, "add(16777216, 1)", Value::F32(16777216.0));
        is(spec, "wide(16777216, 1)", Value::F64(16777217.0));
        is(spec, "mixed(16777216, 1)", Value::F64(16777217.0));
        is(spec, "next(16777216)", Value::F32(16777216.0));
        // 16777217 is no f32, so the sum is of plain Reals.
        is(spec, "long(1)", Value::Real(16777218.0));
        // A tenth and a fifth make the f32 nearest to three tenths, which in 64 bits they do not.
        is(spec, "add(0.1, 0.2)", Value::F32(0.3));
        is(spec, "wide(0.1, 0.2)", Value::F64(0.30000000000000004));
        is(spec, "mixed(0.1, 0.2)", Value::F64(0.1f32 as f64 + 0.2));
        is(spec, "over(1, 3)", Value::F32(1.0 / 3.0));
        is(spec, "times(0.1, 0.1)", Value::F32(0.1f32 * 0.1f32));
        // Twice two to the power 127 is too large for 32 bits, and not for 64.
        faults(spec, "times(170141183460469231731687303715884105728, 2)", "does not give a finite number in 32 bits");
        is(spec, "scaled(170141183460469231731687303715884105728, 2)", Value::F64(2.0f64.powi(128)));
        faults(spec, "over(1, 0)", "does not give a finite number in 32 bits");
        faults(NONE, "sqrt(f32(-1.0))", "does not give a finite number in 32 bits");
        is(NONE, "sqrt(f32(2.0))", Value::F32(2.0f32.sqrt()));
        is(NONE, "-f32(0.0)", Value::F32(-0.0));
        is(NONE, "abs(f32(-0.1))", Value::F32(0.1));
        is(NONE, "min(f32(0.1), f64(0.1))", Value::F64(0.1));
        is(NONE, "max(f32(0.1), f64(0.1))", Value::F64(0.1f32 as f64));
    }

    /// A written Real becomes the nearest number of the type it meets in
    /// one step from its digits. This one is a hair above halfway between
    /// two neighbours in 32 bits: the Real nearest to it is exactly halfway,
    /// and rounding that again goes the other way.
    #[test]
    fn a_written_real_meets_a_sized_type_in_one_rounding() {
        let midway = "1.0000000596046447753906251";
        let above = Value::F32(f32::from_bits(1065353217));
        is(NONE, &format!("f32({midway})"), above.clone());
        is(NONE, &format!("f32(f64({midway}))"), Value::F32(1.0));
        is(NONE, midway, Value::Real(1.0 + 1.0 / 16777216.0));
        is(NONE, &format!("f32(\"{midway}\")"), above.clone());
        is(NONE, &format!("f32(real(\"{midway}\"))"), Value::F32(1.0));
        let spec = format!(
            "define less(a: f32) -> f32 = a - {midway}\n\
             define wide(a: f64) -> f64 = a - {midway}\n\
             define own() -> f32 = {midway}\n\
             define tenth(a: f32) -> bool = a == 0.1\n\
             define below(a: real) -> bool = a < f32(a)\n\
             define written(a: real) -> bool = 0.1 < f32(a)"
        );
        is(&spec, "less(1)", Value::F32(-f32::EPSILON));
        is(&spec, "wide(1)", Value::F64(-1.0 / 16777216.0));
        is(&spec, "own()", above);
        // A written tenth beside an f32 is the f32 nearest to a tenth.
        gives(&spec, "tenth(0.1)", "true");
        gives(&spec, "tenth(f32_from_bits(1036831948))", "false");
        is(NONE, "f32(0.1)", Value::F32(0.1));
        is(NONE, "f32(0.1) + 0.2", Value::F32(0.3));
        // The Real nearest to a tenth is below that f32, and the written tenth, having met it, is not.
        gives(&spec, "below(0.1)", "true");
        gives(&spec, "written(0.1)", "false");
        // A written Integer takes on a type for a Real when that type holds it exactly.
        is(NONE, "f32(1.5) * 4", Value::F32(6.0));
        is(NONE, "f32(1.5) * 16777217", Value::Real(1.5 * 16777217.0));
        is(NONE, "f32(16777217)", Value::F32(16777216.0));
        is(NONE, "f32(9007199254740993)", Value::F32(9007199254740992.0));
    }

    #[test]
    fn a_number_goes_to_a_sized_type_by_its_name() {
        gives(NONE, "u8(200)", "200");
        faults(NONE, "u8(300)", "300 does not fit u8");
        faults(NONE, "u8(-1)", "-1 does not fit u8");
        gives(NONE, "u8(integer(\"255\"))", "255");
        faults(NONE, "u8(integer(\"256\"))", "256 does not fit u8");
        faults(NONE, "i8(u8(128))", "128 does not fit i8");
        gives(NONE, "i16(u8(128))", "128");
        gives(NONE, "i64(integer(\"9223372036854775807\"))", "9223372036854775807");
        gives(NONE, "i64(-9223372036854775808) + 1", "-9223372036854775807");
        faults(NONE, "i64(integer(\"9223372036854775808\"))", "9223372036854775808 does not fit i64");
        faults(NONE, "i64(-9223372036854775809)", "does not fit i64");
        gives(NONE, "i64(u64(9223372036854775807))", "9223372036854775807");
        gives(NONE, "u64(18446744073709551615)", "18446744073709551615");
        faults(NONE, "u64(18446744073709551616)", "does not fit u64");
        faults(NONE, "u8(4 / 2 + 0.5)", "takes an Integer");
        // The names of the sized types for a Real round, as they are written to.
        is(NONE, "f32(f64(0.1))", Value::F32(0.1));
        gives(NONE, "bits(f32(f64(1) / f64(3)))", "1051372203");
        // Half way between two f32s goes to the even one.
        is(NONE, "f32(f64(16777217))", Value::F32(16777216.0));
        is(NONE, "f32(f64(16777219))", Value::F32(16777220.0));
        is(NONE, "f32(integer(\"16777217\"))", Value::F32(16777216.0));
        is(NONE, "f32(integer(\"16777219\"))", Value::F32(16777220.0));
        // Rounded once as an f64 and again as an f32 is not the Integer rounded once.
        gives(NONE, "bits(f32(f64(1152921573326323713)))", "1568669696");
        gives(NONE, "bits(f32(1152921573326323713))", "1568669697");
        is(NONE, "f64(f32(0.1))", Value::F64(0.1f32 as f64));
        is(NONE, "f64(1 / 10)", Value::F64(0.1));
        is(NONE, "f64(integer(\"9007199254740993\"))", Value::F64(9007199254740992.0));
        // The largest f32 and half a step more is half way to 2^128: there is no nearest f32.
        // A comparison with that number says whether there is one.
        let most = "f64(f32(340282350000000000000000000000000000000.0))";
        let half_step = "f64(f32(10141204801825835000000000000000.0))";
        let limit = "340282356779733661637539395458142568448";
        gives(NONE, &format!("abs({most}) < {limit}"), "true");
        gives(NONE, &format!("abs({most} + {half_step}) < {limit}"), "false");
        gives(NONE, &format!("abs({most} + {half_step} / 2) < {limit}"), "true");
        gives(NONE, &format!("f32({most} + {half_step} / 2)"), "3.4028235e38");
        faults(NONE, &format!("f32({most} + {half_step})"), "is too large for f32");
        faults(NONE, &format!("f32(-{most} * {most})"), "is too large for f32");
        faults(NONE, &format!("f32({limit})"), "is too large for f32");
        gives(NONE, &format!("f32({limit} - 1)"), "3.4028235e38");
        faults(NONE, "f32(340282366920938463463374607431768211456.0)", "f32");
        faults(NONE, "f32(real(\"340282366920938463463374607431768211456\"))", "f32");
        // Too small for an f32 is zero, with its sign.
        gives(NONE, "bits(f32(-f64(f32(0.000000000000000000000000000000000000000000001)) / 4))", "2147483648");
        gives(NONE, "f64(1) / 3 < f64(f32(f64(1) / 3))", "true");
        gives(NONE, "f64(0) == -f64(0)", "true");
        gives(NONE, "f64(9007199254740992) == f64(9007199254740993)", "true");
    }

    #[test]
    fn a_real_too_large_for_an_f32_is_said_to_be_too_large() {
        faults(NONE, "f32(340282366920938463463374607431768211456.0)", "is too large for f32");
        faults(NONE, "f32(real(\"340282366920938463463374607431768211456\"))", "is too large for f32");
    }

    #[test]
    fn numbers_are_compared_as_the_numbers_they_are() {
        // No Real is equal to 9007199254740993, and it is still above the Real below it.
        gives(NONE, "9007199254740992.0 < 9007199254740993", "true");
        gives(NONE, "9007199254740992.0 >= 9007199254740993", "false");
        gives(NONE, "9007199254740992 <= 9007199254740992.0", "true");
        gives(NONE, "[3 > 2.5, -3 < -2.5, -2 < -2.5]", "[true, true, false]");
        gives(NONE, "18446744073709551617 > 18446744073709551616.0", "true");
        gives(NONE, "f32(4.0) <= 4", "true");
        // A tenth in 32 bits is above a tenth in 64.
        gives(NONE, "[f32(0.1) < f64(0.1), f32(0.1) > f64(0.1), f32(0.1) == f64(0.1), f32(0.5) == f64(0.5)]", "[false, true, false, true]");
        gives(NONE, "[f64(9007199254740992) == 9007199254740993, f64(9007199254740992) == 9007199254740992]", "[false, true]");
        gives(NONE, "[u8(3) == 3, i8(3) != u64(3), u8(200) == 200 + 0]", "[true, false, true]");
        gives(NONE, "f32(0.5) == 0.5", "true");
        gives(NONE, "-f64(0.0) == f64(0.0)", "true");
        gives(NONE, "6 / 2 == 3", "true");
        faults(NONE, "7 / 2 == 3", "turned out to be a Real");
        gives(NONE, "7 / 2 > 3", "true");
        gives(NONE, "[\"a\" == \"a\", [1, 2] == [1, 2], [1, 2] != [1, 3], true == false]", "[true, true, true, false]");
    }

    #[test]
    fn a_number_is_made_text_and_read_back() {
        gives(NONE, "[text(12), text(-5), text(0), text(18446744073709551616)]", "[\"12\", \"-5\", \"0\", \"18446744073709551616\"]");
        // A Real is the fewest digits that read back as it, with a digit on each side of the point.
        gives(NONE, "[text(5.0), text(-0.5), text(0.1 + 0.2), text(-0.0)]", "[\"5.0\", \"-0.5\", \"0.30000000000000004\", \"-0.0\"]");
        gives(NONE, "text(100000000000000000000000.0)", "\"100000000000000000000000.0\"");
        gives(NONE, "text(0.000001)", "\"0.000001\"");
        // A sized type at its own precision.
        gives(NONE, "[text(f32(0.1)), text(f64(f32(0.1))), text(f64(0.1)), text(u8(7))]", "[\"0.1\", \"0.10000000149011612\", \"0.1\", \"7\"]");
        gives(NONE, "text(f32(1) / f32(3))", "\"0.33333334\"");
        // A Number is written as what it turns out to be.
        gives(NONE, "[text(6 / 2), text(7 / 2)]", "[\"3\", \"3.5\"]");
        gives(NONE, "\"n = \" ++ text(3)", "\"n = 3\"");
        is(NONE, "integer(\"12\")", Value::int(12));
        is(NONE, "integer(\"-12\")", Value::int(-12));
        is(NONE, "integer(\"007\")", Value::int(7));
        is(NONE, "integer(\"-0\")", Value::int(0));
        is(NONE, "integer(\"340282366920938463463374607431768211456\")", int("340282366920938463463374607431768211456"));
        is(NONE, "integer(text(-18446744073709551616))", int("-18446744073709551616"));
        for wrong in ["", "-", "1.5", "1.0", " 1", "1 ", "1a", "+1", "--1", "1e5", "one"] {
            faults(NONE, &format!("integer({wrong:?})"), "does not say an Integer");
        }
        is(NONE, "real(\"1.5\")", Value::Real(1.5));
        is(NONE, "real(\"5\")", Value::Real(5.0));
        is(NONE, "real(\"-0\")", Value::Real(-0.0));
        is(NONE, "real(\"02.50\")", Value::Real(2.5));
        is(NONE, "real(\"0.1\")", Value::Real(0.1));
        is(NONE, "f64(\"0.1\")", Value::F64(0.1));
        is(NONE, "f32(\"0.1\")", Value::F32(0.1));
        is(NONE, "f32(\"-0.0\")", Value::F32(-0.0));
        is(NONE, "f32(\"16777217\")", Value::F32(16777216.0));
        is(NONE, "real(text(0.1 + 0.2))", Value::Real(0.1 + 0.2));
        for wrong in ["", "-", ".5", "1.", "1.2.5", "1e5", "+1", "inf", "abc", " 1.5"] {
            for name in ["real", "f32", "f64"] {
                faults(NONE, &format!("{name}({wrong:?})"), "does not say a Real");
            }
        }
        // A text that says a number too large to hold is a fault as well.
        let long = "9".repeat(400);
        faults(NONE, &format!("real(\"{long}\")"), "does not say a Real");
        faults(NONE, "f32(\"999999999999999999999999999999999999999999\")", "does not say a Real");
        is(NONE, "f64(\"999999999999999999999999999999999999999999\")", Value::F64(1.0e42));
        is(NONE, &format!("integer(\"{long}\") - integer(\"{long}\")"), Value::int(0));
    }

    #[test]
    fn within_holds_up_to_the_amount_and_not_past_it() {
        // The Real nearest to 5.01 is a little below it and the one nearest to 0.01 a little above.
        gives(NONE, "[5.01 within 0.01 of 5.0, 5.02 within 0.01 of 5.0, 4.99 within 0.01 of 5.0]", "[true, false, true]");
        // A difference equal to the amount is within it, and the next Real further off is not.
        gives(NONE, "[1.5 within 0.5 of 1.0, 1.5000000000000002 within 0.5 of 1.0]", "[true, false]");
        gives(NONE, "[0.5 within 0.5 of 1.0, 0.49999999999999994 within 0.5 of 1.0]", "[true, false]");
        gives(NONE, "[7 within 2 of 5, 8 within 2 of 5, 3 within 2 of 5, 2 within 2 of 5]", "[true, false, true, false]");
        gives(NONE, "[2.5 within 0.5 of 3, 3 within 0.5 of 2.5, 2 within 0.5 of 2.6]", "[true, true, false]");
        gives(NONE, "[-0.0 within 1 of 0.0, 5.0 within 0.001 of 5.0]", "[true, true]");
        // A sized type on either side is the number it is.
        gives(NONE, "[f32(0.1) within 0.00000001 of f64(0.1), f32(0.1) within 0.000000001 of f64(0.1)]", "[true, false]");
        gives(NONE, "[u8(7) within 2 of i64(5), f32(1.5) within 0.5 of 1]", "[true, true]");
        // Nothing is rounded, however large the numbers.
        gives(NONE, "[18446744073709551617 within 1 of 18446744073709551616, 18446744073709551617 within 1 of 18446744073709551615]", "[true, false]");
        gives(NONE, "9007199254740993 within 0.5 of 9007199254740992.0", "false");
        gives(NONE, "9007199254740993 within 1 of 9007199254740992.0", "true");
        // It binds as the comparisons do.
        gives(NONE, "[1 + 2 within 1 of 2 * 2, 1 + 1 within 1 of 2 * 2]", "[true, false]");
        gives(NONE, "1 within 1 of 2 and 2 within 1 of 3", "true");
    }

    /// So many per cent is that many hundredths of the size of the number
    /// on the right.
    #[test]
    fn within_a_share_is_of_the_number_on_the_right() {
        gives(NONE, "[220.0 within 10% of 200.0, 220.00000000000003 within 10% of 200.0, 180.0 within 10% of 200.0, 179.99999999999997 within 10% of 200.0]", "[true, false, true, false]");
        gives(NONE, "[-220.0 within 10% of -200.0, -221.0 within 10% of -200.0, -180 within 10% of -200]", "[true, false, true]");
        // It is not the same either way round: ten per cent of 220 is 22.
        gives(NONE, "[200.0 within 10% of 220.0, 198 within 10% of 220, 197.5 within 10% of 220, 221 within 10% of 200]", "[true, true, false, false]");
        // Of zero it is nothing.
        gives(NONE, "[0.0 within 10% of 0.0, 0 within 10% of 0, -0.0 within 10% of 0, 0.000001 within 10% of 0.0, 1 within 1000% of 0]", "[true, true, true, false, false]");
        gives(NONE, "[3 within 150% of 2, 5 within 150% of 2, 6 within 150% of 2]", "[true, true, false]");
        gives(NONE, "[100.1 within 0.1% of 100, 100.2 within 0.1% of 100]", "[true, false]");
        gives(NONE, "[201 within 0.5% of 200, 202 within 0.5% of 200]", "[true, false]");
        let spec = "define close(a: real, b: real) -> bool = a within 5% of b";
        gives(spec, "[close(105, 100), close(95, 100), close(105.5, 100), close(100, 105.5)]", "[true, true, false, false]");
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
        let narrowed = |r: Result<Value, Stop>| bits(r.and_then(|d| builtin("f32", &[d], 1)));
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
    /// calls, and equal Integers are one however they were made.
    #[test]
    fn calls_with_numbers_are_remembered_by_what_they_are() {
        let spec = "define narrow(d: f64) -> f32 = f32(d)\n\
                    define climb(n: integer, top: integer) -> integer = if n >= top then n else max(climb(n + 1, top), climb(n + 1, top))";
        gives(spec, "[bits(narrow(f64(0))), bits(narrow(-f64(0)))]", "[0, 2147483648]");
        gives(spec, "[bits(narrow(-f64(0))), bits(narrow(f64(0)))]", "[2147483648, 0]");
        // Without remembering, this would be 2 ** 300 calls.
        gives(spec, "climb(18446744073709551616, 18446744073709551916)", "18446744073709551916");
        gives(spec, "climb(9223372036854775707, 9223372036854775907)", "9223372036854775907");
    }

    /// What the memo goes by: an Integer by its value however it was made
    /// and however large, and a Real of any sort by its bits.
    #[test]
    fn values_are_the_same_and_hash_alike_by_what_they_are() {
        use std::collections::hash_map::DefaultHasher;
        let hash = |v: &Value| {
            let mut h = DefaultHasher::new();
            v.hash_into(&mut h);
            h.finish()
        };
        let alike = |a: &Value, b: &Value| a.same(b) && b.same(a) && hash(a) == hash(b);
        let two_64 = Int::Small(1).shifted(64);
        let large = Value::Int(two_64.mul(&two_64));
        assert!(alike(&large, &int("340282366920938463463374607431768211456")));
        assert!(alike(&Value::Int(two_64.sub(&two_64.sub(&Int::Small(5)))), &Value::int(5)));
        assert!(alike(&Value::Int(Int::Small(i64::MAX).add(&Int::Small(1)).sub(&Int::Small(1))), &Value::int(i64::MAX)));
        assert!(!large.same(&int("340282366920938463463374607431768211457")));
        assert!(!int("18446744073709551616").same(&int("-18446744073709551616")));
        for (zero, other) in [(Value::F32(0.0), Value::F32(-0.0)), (Value::F64(0.0), Value::F64(-0.0)), (Value::Real(0.0), Value::Real(-0.0))] {
            assert!(alike(&zero, &zero.clone()));
            assert!(!zero.same(&other), "{zero:?} and {other:?} are different bits");
            assert!(equal(&zero, &other), "{zero:?} and {other:?} are equal numbers");
        }
        assert!(alike(&Value::F32(0.1), &Value::F32(f32::from_bits(1036831949))));
        assert!(!Value::F64(0.1).same(&Value::F64(0.1f64.next_up())));
        // The same number held as different sorts of value is not the same argument.
        let threes = [Value::int(3), Value::Real(3.0), Value::F32(3.0), Value::F64(3.0)];
        for (i, a) in threes.iter().enumerate() {
            for (j, b) in threes.iter().enumerate() {
                assert_eq!(a.same(b), i == j, "{a:?} and {b:?}");
                assert!(equal(a, b));
            }
        }
        let list = |items: Vec<Value>| Value::List(Rc::new(items));
        assert!(alike(&list(vec![large.clone(), Value::F64(-0.0)]), &list(vec![large.clone(), Value::F64(-0.0)])));
        assert!(!list(vec![Value::F64(0.0)]).same(&list(vec![Value::F64(-0.0)])));
    }

    #[test]
    fn a_number_outside_its_type_or_its_term_is_turned_away() {
        let spec = "term Dozen: integer, 0..12\nterm Share: f64, 0.0..1.5\nterm Far: integer, 0..99999999999999999999\n\
                    requirement twice(d: Dozen) -> Dozen = d + d\n\
                    requirement rest(s: Share) -> Share = 1.5 - s\n\
                    requirement far(n: Far) -> integer = n\n\
                    requirement small(n: u8) -> u8 = n\n\
                    requirement count(n: natural) -> natural = n\n\
                    requirement whole(n: integer) -> integer = n\n\
                    requirement part(x: real) -> real = x\n\
                    requirement single(x: f32) -> f32 = x\n\
                    requirement any(x: number) -> number = x";
        let model = model(spec);
        let it = Interp::new(&model);
        let ask = |name: &str, v: Value| it.invoke(model.find(name).expect("defined"), &[v]);
        assert!(matches!(ask("twice", Value::int(6)), Ok(Value::Int(n)) if n == Int::Small(12)));
        assert!(ask("twice", Value::int(0)).is_ok());
        assert!(matches!(ask("twice", Value::int(13)), Err(Stop::Rejected(_))));
        assert!(matches!(ask("twice", Value::int(-1)), Err(Stop::Rejected(_))));
        assert!(matches!(ask("twice", Value::Real(6.0)), Err(Stop::Rejected(_))));
        assert!(matches!(ask("twice", Value::int(7)), Err(Stop::Fault { .. })), "14 is outside the declared result");
        assert!(matches!(ask("rest", Value::F64(1.5)), Ok(Value::F64(x)) if x == 0.0));
        assert!(ask("rest", Value::F64(0.0)).is_ok());
        assert!(matches!(ask("rest", Value::F64(1.5f64.next_up())), Err(Stop::Rejected(_))));
        assert!(matches!(ask("rest", Value::F64(-f64::MIN_POSITIVE)), Err(Stop::Rejected(_))));
        assert!(ask("far", int("99999999999999999999")).is_ok());
        assert!(matches!(ask("far", int("100000000000000000000")), Err(Stop::Rejected(_))));
        // A type turns away what does not belong to it, as a term does.
        assert!(ask("small", Value::int(255)).is_ok());
        assert!(matches!(ask("small", Value::int(256)), Err(Stop::Rejected(_))));
        assert!(matches!(ask("small", Value::int(-1)), Err(Stop::Rejected(_))));
        assert!(ask("count", int("18446744073709551616")).is_ok());
        assert!(matches!(ask("count", Value::int(-1)), Err(Stop::Rejected(_))));
        // An Integer never belongs to a type for a Real, nor a Real to a type for an Integer.
        assert!(matches!(ask("whole", Value::Real(3.0)), Err(Stop::Rejected(_))));
        assert!(matches!(ask("part", Value::int(3)), Err(Stop::Rejected(_))));
        assert!(ask("part", Value::Real(3.0)).is_ok());
        assert!(matches!(ask("part", Value::Real(f64::INFINITY)), Err(Stop::Rejected(_))));
        assert!(matches!(ask("part", Value::Real(f64::NAN)), Err(Stop::Rejected(_))));
        assert!(matches!(ask("single", Value::F32(f32::INFINITY)), Err(Stop::Rejected(_))));
        assert!(ask("single", Value::F32(0.1)).is_ok());
        assert!(ask("any", Value::int(3)).is_ok() && ask("any", Value::Real(3.5)).is_ok());
        assert!(matches!(ask("any", Value::Text("3".to_string())), Err(Stop::Rejected(_))));
    }

    const SHAPES: &str = "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\nterm Both: Two(Shape, Shape)\nterm Mark: Flag(text, bool)\n";

    #[test]
    fn the_first_pattern_that_fits_decides() {
        let spec = format!(
            "{SHAPES}define f(n: integer, s: Shape) -> Shape = let k = n in let l = s in
               match s
                 | Box(0)                      -> Box(100)
                 | Dot | Box(-1)               -> Box(200)
                 | Box(18446744073709551616)   -> Box(300)
                 | Box(_)                      -> Box(k)
                 | Pair(Pair(l, Dot), Box(k))  -> Pair(l, Box(k))
                 | Pair(Box(k), _)             -> Box(k + 1)
                 | else                        -> l
             define g(m: Mark) -> integer = match m | Flag(\"a\", true) -> 1 | Flag(_, false) -> 2 | Flag(_, _) -> 3"
        );
        gives(&spec, "f(7, Box(0))", "Box(100)");
        gives(&spec, "f(7, Dot)", "Box(200)");
        gives(&spec, "f(7, Box(-1))", "Box(200)");
        // A written Integer fits the Integer equal to it, of any size and however it was made.
        gives(&spec, "f(7, Box(4294967296 * 4294967296))", "Box(300)");
        gives(&spec, "f(7, Box(2 - 2))", "Box(100)");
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
        let spec = format!("{SHAPES}define f(s: Shape) -> integer = match s | Dot -> 1 / 0 | Box(0) -> 1 / 0 | else -> 2");
        gives(&spec, "f(Box(1))", "2");
        faults(&spec, "f(Dot)", "division by zero");
        faults(&spec, "f(Box(0))", "division by zero");
        gives(NONE, "if 1 < 2 then 5 else 1 / 0", "5");
        gives(NONE, "1 > 2 and 1 / 0 > 0", "false");
        gives(NONE, "1 < 2 or 1 / 0 > 0", "true");
        gives(NONE, "1 > 2 implies 1 / 0 > 0", "true");
        faults(NONE, "1 < 2 and 1 / 0 > 0", "division by zero");
    }

    #[test]
    fn a_let_gives_its_else_when_the_pattern_does_not_fit() {
        let spec = format!(
            "{SHAPES}define f(k: integer, s: Shape) -> integer = let Box(k) = s else k in k + 1
             define g(s: Shape) -> Shape = let Two(_, r) = Two(s, Box(3)) in r
             define h(s: Shape) -> integer = let Pair(Box(1), Box(k)) = s else 1 / 0 in k
             define i(s: Shape) -> integer = let Dot = s else 5 in 1 / 0"
        );
        gives(&spec, "f(10, Box(4))", "5");
        gives(&spec, "f(10, Dot)", "10");
        gives(&spec, "g(Dot)", "Box(3)");
        gives(&spec, "h(Pair(Box(1), Box(6)))", "6");
        faults(&spec, "h(Pair(Box(2), Box(6)))", "division by zero");
        gives(&spec, "i(Box(1))", "5");
        faults(&spec, "i(Dot)", "division by zero");
    }

    const NEST: &str = "term Pair: Both(a: integer, b: integer)\nterm Nest: Wrap(p: Pair, a: integer)\ndefine unused() -> integer = 0\n";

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
        faults(NEST, "(Both(1, 2) with a = 1 quot 0).b", "division by zero");
        faults(NEST, "Both(1, 1 quot 0).a", "division by zero");
        // A field holds a value of its own type, so a written number in it is one.
        let level = "term Level: Height(h: f32)\ndefine unused() -> integer = 0";
        is(level, "Height(0.1).h", Value::F32(0.1));
        is(level, "(Height(0.5) with h = 0.1).h + 0.2", Value::F32(0.3));
    }

    #[test]
    fn a_copy_past_a_fields_limits_is_a_fault_where_it_is_handed_on() {
        let spec = "term Digit: integer, 0..9\nterm Code: Key(d: Digit)\n\
                    define bump(k: Code) -> Code = k with d = k.d + 5\n\
                    define twice(k: Code) -> Code = bump(bump(k))";
        gives(spec, "bump(Key(4))", "Key(9)");
        faults(spec, "bump(Key(5))", "outside its declared result");
        faults(spec, "twice(Key(3))", "outside its declared result");
        // An argument outside its term is the spec's mistake when the spec hands it over.
        let narrow = "term Digit: integer, 0..9\ndefine same(d: Digit) -> Digit = d\ndefine wide(n: integer) -> integer = same(n)";
        gives(narrow, "wide(9)", "9");
        faults(narrow, "wide(10)", "`same` is given d = 10, outside Digit");
    }

    const GUARDED: &str = "define g(a: integer, b: integer) -> integer where b < a = a - b\n\
                           define f(a: integer, b: integer) -> integer = if b < a then g(a, b) else 0\n\
                           define d(a: integer, b: integer) -> integer where b rem a == 0 = b quot a\n\
                           define e(a: integer, b: integer) -> integer where a != 0 and b rem a == 0 = b / a\n\
                           define down(n: integer) -> integer where n <= 0 or down(n - 1) >= 0 = n";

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
        faults(GUARDED, "e(4, 6)", "breaks its condition");
        // A condition may call its own definition.
        gives(GUARDED, "down(50)", "50");
    }

    #[test]
    fn meets_says_whether_arguments_keep_a_condition() {
        let model = model(GUARDED);
        let it = Interp::new(&model);
        let ask = |name: &str, a: i64, b: i64| it.meets(model.find(name).expect("defined"), &[Value::int(a), Value::int(b)]);
        assert!(matches!(ask("g", 3, 1), Ok(true)));
        assert!(matches!(ask("g", 1, 3), Ok(false)));
        assert!(matches!(ask("f", 1, 3), Ok(true)), "no condition is a condition that always holds");
        assert!(matches!(ask("d", 0, 3), Err(Stop::Fault { .. })));
    }

    /// A call that kept its condition is remembered; one that broke it is
    /// not mistaken for it, and stays a fault however often it is asked.
    #[test]
    fn calls_are_worked_out_once_with_cases_and_texts() {
        let spec = "term Pair: Both(a: integer, b: integer)\n\
                    define climb(n: integer, p: Pair) -> integer where n >= 0\n\
                      = if n == 0 then p.a else max(climb(n - 1, p with b = 0), climb(n - 1, p with b = 0)) + 1\n\
                    define halves(t: text) -> integer\n\
                      = if len(t) <= 1 then 1 else halves(slice(t, 0, len(t) / 2)) + halves(slice(t, 0, len(t) / 2))";
        // Without remembering, these would be 2 ** 200 calls.
        gives(spec, "climb(200, Both(1, 2))", "201");
        gives(spec, &format!("halves(\"{}\")", "a".repeat(256)), "256");
        faults(spec, "climb(-1, Both(1, 2))", "breaks its condition");
        faults(spec, "climb(0, Both(1, 2)) + climb(-1, Both(1, 2))", "breaks its condition");
        // Two copies that differ in one field are different arguments.
        let apart = "term Pair: Both(a: integer, b: integer)\ndefine first(p: Pair) -> integer = p.a";
        gives(apart, "first(Both(1, 2) with a = 5) + first(Both(1, 2) with a = 7)", "12");
    }

    #[test]
    fn the_limits_still_hold_inside_conditions_and_patterns() {
        let spec = "term Shape: Dot | Box(integer)\n\
                    define deep(n: integer) -> integer where n <= 0 or deep(n - 1) >= 0 = n\n\
                    define wide(n: integer, s: Shape) -> integer = match s | Box(0) -> 0 | else -> wide(n + 1, s) + wide(n + 2, s)\n\
                    define count(n: integer) -> integer = if n <= 0 then 0 else count(n - 1) + 1";
        gives(spec, "deep(5000)", "5000");
        faults(spec, "deep(20000)", "more than 10000 deep");
        faults(spec, "wide(0, Dot)", "more than 10000 deep");
        gives(spec, "count(9999)", "9999");
        faults(spec, "count(10000)", "`count` calls itself more than 10000 deep");
        // Past 64 bits the same.
        faults(spec, "wide(18446744073709551616, Dot)", "more than 10000 deep");
    }

    /// A question that never goes deep still stops, after five million
    /// calls that were not answered before.
    #[test]
    fn a_question_stops_after_five_million_calls() {
        let spec = "define tree(path: integer, top: integer) -> integer = if path >= top then 1 else tree(path * 2, top) + tree(path * 2 + 1, top)";
        gives(spec, "tree(1, 1024)", "1024");
        faults(spec, "tree(1, 8388608)", "`tree` did not finish within 5000000 steps");
    }
}
