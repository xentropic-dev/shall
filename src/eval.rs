//! Runs requirements. This is what computes the expected answer for any input.

use crate::ast::*;
use crate::check::{Model, Req};

pub enum Stop {
    /// An argument lies outside its term's range. Implementations must refuse it too.
    Rejected(String),
    /// The spec itself went wrong on this input: overflow, division by zero, a
    /// result outside its declared range. `shall hold` reports these.
    Fault { line: usize, msg: String },
}

pub struct Interp<'a> {
    pub model: &'a Model,
}

type Env = Vec<(String, Value)>;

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

impl Interp<'_> {
    /// Applies a requirement the way an implementation is asked to.
    pub fn invoke(&self, req: &Req, args: &[Value]) -> Result<Value, Stop> {
        for ((name, ty), arg) in req.params.iter().zip(args) {
            if !ty.admits(arg) {
                return Err(Stop::Rejected(format!("{name} = {arg} is outside {}", ty.describe())));
            }
        }
        self.run(req, args)
    }

    fn run(&self, req: &Req, args: &[Value]) -> Result<Value, Stop> {
        let mut env: Env = req.params.iter().map(|(n, _)| n.clone()).zip(args.iter().cloned()).collect();
        let out = self.eval(&req.body, &mut env)?;
        if !req.ret.admits(&out) {
            return fault(
                req.line,
                format!("`{}` gives {out}, which is outside its declared result {}", req.name, req.ret.describe()),
            );
        }
        Ok(out)
    }

    pub fn eval(&self, e: &Expr, env: &mut Env) -> Result<Value, Stop> {
        let line = e.line;
        match &e.kind {
            Kind::Lit(v) => Ok(v.clone()),
            Kind::Var(name) => Ok(env.iter().rev().find(|(k, _)| k == name).expect("checked").1.clone()),
            Kind::Call(name, args) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(a, env)?);
                }
                match self.model.find(name) {
                    Some(req) => {
                        // Inside a spec, passing an out-of-range value is the spec's mistake.
                        for ((pname, ty), v) in req.params.iter().zip(&vals) {
                            if !ty.admits(v) {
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
            Kind::Neg(inner) => match self.eval(inner, env)? {
                Value::Int(n) => n.checked_neg().map(Value::Int).ok_or(()).or_else(|_| fault(line, "integer overflow")),
                Value::F32(x) => Ok(Value::F32(-x)),
                _ => unreachable!(),
            },
            Kind::Not(inner) => match self.eval(inner, env)? {
                Value::Bool(b) => Ok(Value::Bool(!b)),
                _ => unreachable!(),
            },
            Kind::Bin(op, l, r) => {
                // The logical operators only evaluate their right side when needed.
                if matches!(op, Op::And | Op::Or | Op::Implies) {
                    let Value::Bool(a) = self.eval(l, env)? else { unreachable!() };
                    let decided = match op {
                        Op::And => (!a).then_some(false),
                        Op::Or => a.then_some(true),
                        _ => (!a).then_some(true),
                    };
                    return match decided {
                        Some(b) => Ok(Value::Bool(b)),
                        None => self.eval(r, env),
                    };
                }
                let (a, b) = (self.eval(l, env)?, self.eval(r, env)?);
                binary(*op, a, b, line)
            }
            Kind::If(c, t, f) => match self.eval(c, env)? {
                Value::Bool(true) => self.eval(t, env),
                _ => self.eval(f, env),
            },
            Kind::Let(name, value, body) => {
                let v = self.eval(value, env)?;
                env.push((name.clone(), v));
                let out = self.eval(body, env);
                env.pop();
                out
            }
        }
    }
}

fn binary(op: Op, a: Value, b: Value, line: usize) -> Result<Value, Stop> {
    use Value::*;
    let overflow = |r: Option<i64>| r.map(Int).ok_or(()).or_else(|_| fault(line, "integer overflow"));
    match (op, a, b) {
        (Op::Add, Int(a), Int(b)) => overflow(a.checked_add(b)),
        (Op::Sub, Int(a), Int(b)) => overflow(a.checked_sub(b)),
        (Op::Mul, Int(a), Int(b)) => overflow(a.checked_mul(b)),
        (Op::Div, Int(_), Int(0)) => fault(line, "division by zero"),
        // Integer division rounds toward zero.
        (Op::Div, Int(a), Int(b)) => overflow(a.checked_div(b)),
        // IEEE 754 single precision, one operation at a time, round to nearest even.
        (Op::Add, F32(a), F32(b)) => finite(line, a + b, "this addition"),
        (Op::Sub, F32(a), F32(b)) => finite(line, a - b, "this subtraction"),
        (Op::Mul, F32(a), F32(b)) => finite(line, a * b, "this multiplication"),
        (Op::Div, F32(a), F32(b)) => finite(line, a / b, "this division"),
        (Op::Concat, Text(a), Text(b)) => Ok(Text(a + &b)),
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
        ("starts_with", [Text(s), Text(p)]) => Ok(Bool(s.starts_with(p.as_str()))),
        ("ends_with", [Text(s), Text(p)]) => Ok(Bool(s.ends_with(p.as_str()))),
        ("contains", [Text(s), Text(p)]) => Ok(Bool(s.contains(p.as_str()))),
        _ => unreachable!("the checker rules out other calls"),
    }
}
