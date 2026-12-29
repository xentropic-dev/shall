//! Resolves names, checks types, rules out recursion and gathers examples.
//! Its output, the `Model`, is what the evaluator runs. Every body in it has
//! been rewritten: each written number is the value of the type it met, and
//! each move between types that does something is a `Kind::Conv`.

use crate::ast::*;
use crate::doc::Table;
use crate::num::{self, Num, Written};
use crate::parse::parse_cell;

/// The built-in functions. The names of the types are called the same way,
/// and the parser keeps those from being the name of anything else.
pub const BUILTINS: [&str; 21] = [
    "floor", "ceil", "trunc", "round", "text", "min", "max", "abs", "sqrt", "len", "at", "char_at", "slice",
    "starts_with", "ends_with", "contains", "code", "char", "bits", "f32_from_bits", "f64_from_bits",
];

pub struct Req {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub ret: Type,
    /// The condition after `where`. A call that breaks it is a fault.
    pub cond: Option<Expr>,
    pub body: Expr,
    pub line: usize,
    /// Written with `define`: usable in the spec, not asked of implementations.
    pub helper: bool,
}

pub struct Example {
    pub req: usize,
    pub args: Vec<Expr>,
    pub expect: Expect,
    pub line: usize,
}

pub struct Prop {
    pub vars: Vec<(String, Type)>,
    pub body: Expr,
    pub line: usize,
}

pub struct Model {
    /// The file's python blocks, for requirements written `in python`.
    pub python: String,
    pub terms: Vec<Type>,
    pub cases: Cases,
    pub reqs: Vec<Req>,
    pub examples: Vec<Example>,
    pub props: Vec<Prop>,
}

impl Model {
    pub fn find(&self, name: &str) -> Option<&Req> {
        self.reqs.iter().find(|r| r.name == name)
    }
}

/// Turns a written type into a Type: a base type, a term, or `list of` either.
fn resolve_type(terms: &[Type], name: &str, line: usize) -> Result<Type, Diag> {
    if let Some(inner) = name.strip_prefix("list of ") {
        let elem = resolve_type(terms, inner, line)?;
        return Ok(Type {
            name: name.to_string(),
            base: Base::list(elem.base.clone()),
            lo: None,
            hi: None,
            line: 0,
            elem: Some(Box::new(elem)),
            alphabet: None,
            cases: None,
            tol: None,
        });
    }
    if let Some(base) = Base::from_name(name) {
        return Ok(Type::plain(base));
    }
    let hint = match name {
        "int" | "big" | "bigint" => "; an Integer of any size is `integer`, and one of 64 bits is `i64`",
        "float" | "double" => "; a Real is `real`, and one of a stated precision is `f32` or `f64`",
        _ => "",
    };
    terms
        .iter()
        .find(|t| t.name == name)
        .cloned()
        .ok_or_else(|| Diag::new(line, format!("unknown type `{name}`; declare it with `term {name}: ...` first{hint}")))
}

fn term_type(t: &TermDecl, terms: &[Type]) -> Result<Type, Diag> {
    let mut ty = if t.base.starts_with("list of ") {
        resolve_type(terms, &t.base, t.line)?
    } else {
        match Base::from_name(&t.base) {
            Some(base) => Type::plain(base),
            None => {
                return Err(Diag::new(
                    t.line,
                    format!("term `{}` must be a number, a text, a bool, a list or cases, not `{}`", t.name, t.base),
                ))
            }
        }
    };
    ty.name = t.name.clone();
    ty.line = t.line;

    if let Some(allowed) = &t.alphabet {
        if ty.base != Base::Text || allowed.is_empty() {
            return Err(Diag::new(t.line, format!("only a text term can list its allowed characters, and `{}` must list at least one", t.name)));
        }
        ty.alphabet = Some(allowed.clone());
    }
    if let Some(tol) = &t.tol {
        if !matches!(ty.base, Base::Num(Num::Real | Num::Number)) {
            return Err(Diag::new(
                t.line,
                format!("only a term for a real or a number states a tolerance; `{}` is {}, which is compared exactly", t.name, ty.base),
            ));
        }
        ty.tol = Some(tol.clone());
    }

    let Some((lo, hi)) = &t.range else { return Ok(ty) };
    let ends = match &ty.base {
        Base::Num(k) => match (lo.as_end(*k), hi.as_end(*k)) {
            (Some(l), Some(h)) => (l, h),
            _ => {
                let wrong = if lo.as_end(*k).is_none() { lo } else { hi };
                return Err(Diag::new(t.line, format!("the range of term `{}` ends at {wrong}, which is not a value of {k}", t.name)));
            }
        },
        Base::Text | Base::List(_) => match (lo.integer(), hi.integer()) {
            (Some(l), Some(h)) if !l.is_negative() => (Value::Int(l), Value::Int(h)),
            _ => return Err(Diag::new(t.line, format!("the range of term `{}` counts, so its ends are Integers from zero up", t.name))),
        },
        Base::Bool => return Err(Diag::new(t.line, format!("bool term `{}` cannot have a range", t.name))),
        _ => return Err(Diag::new(t.line, format!("term `{}` cannot have a range", t.name))),
    };
    if !num::order(&ends.0, &ends.1).is_some_and(|o| o.is_le()) {
        return Err(Diag::new(t.line, format!("the range of term `{}` is empty", t.name)));
    }
    ty.lo = Some(ends.0);
    ty.hi = Some(ends.1);
    Ok(ty)
}

type Env = Vec<(String, Base)>;

/// An expression as the checker leaves it, with its type.
struct Typed {
    base: Base,
    expr: Expr,
    /// The number as written, while it has yet to meet a type.
    written: Option<Written>,
}

fn lit(v: Value, line: usize) -> Expr {
    Expr { kind: Kind::Lit(v), line }
}

/// A move between types. It is done here when the value is already known
/// and nothing goes wrong, and otherwise left for when the body is worked out.
fn conv(c: Conv, e: Expr) -> Expr {
    if let Kind::Lit(v) = &e.kind {
        if let Some(v) = num::convert(c, v.clone()) {
            return lit(v, e.line);
        }
    }
    let line = e.line;
    Expr { kind: Kind::Conv(c, Box::new(e)), line }
}

/// A number of one type used as another that it may be used as.
fn carried(have: Num, need: Num, e: Expr) -> Expr {
    if have.held_as(need) {
        return e;
    }
    match need {
        Num::Number => conv(Conv::Number, e),
        Num::Real => conv(Conv::Real, e),
        Num::Integer => conv(Conv::Integer, e),
        Num::Natural => conv(Conv::Natural, e),
        Num::F64 => conv(Conv::F64, e),
        _ => e,
    }
}

/// Whether a value of one type is a value of the other as it stands, all
/// the way in: nothing has to be done to it or checked.
fn passes(have: &Base, need: &Base) -> bool {
    match (have, need) {
        (Base::Any, _) | (_, Base::Any) => true,
        (Base::Num(a), Base::Num(b)) => a.held_as(*b),
        (Base::List(a), Base::List(b)) => passes(a, b),
        (a, b) => a == b,
    }
}

/// The one type two values that are not numbers can both be.
fn join(a: &Base, b: &Base) -> Option<Base> {
    match (a, b) {
        (Base::Any, t) | (t, Base::Any) => Some(t.clone()),
        (Base::List(x), Base::List(y)) => join(x, y).map(Base::list),
        _ if passes(a, b) => Some(b.clone()),
        _ if passes(b, a) => Some(a.clone()),
        _ => None,
    }
}

/// What to say after "is X but is given Y" when a number cannot be used as
/// the type needed.
fn way_across(have: &Base, need: &Base) -> String {
    match (have, need) {
        (Base::Num(h), Base::Num(n)) if h.is_real() && n.is_whole() => {
            "; say which Integer is meant with floor, ceil, trunc or round".to_string()
        }
        (Base::Num(_), Base::Num(n)) if n.is_sized() => format!("; going to a sized type is written, as {n}(...)"),
        (Base::Text, Base::Num(Num::Integer | Num::Real | Num::F32 | Num::F64)) => format!("; read the text with {need}(...)"),
        (Base::Num(_), Base::Text) => "; make the number a text with text(...)".to_string(),
        _ => String::new(),
    }
}

struct Cx<'a> {
    reqs: &'a [Req],
    cases: &'a Cases,
}

impl Cx<'_> {
    /// A written number takes on the sized type it is beside, if it can.
    fn settled(&self, t: Typed, beside: &Base) -> Typed {
        if let (Some(w), Base::Num(k)) = (&t.written, beside) {
            if let Some(v) = w.takes_on(*k) {
                return Typed { base: Base::Num(*k), expr: lit(v, t.expr.line), written: None };
            }
        }
        t
    }

    /// Brings values to the one type where they all meet. Numbers move up
    /// the tree, and a written number first takes on the type the others
    /// meet in, if it can.
    fn unify(&self, parts: Vec<Typed>, mismatch: impl Fn(&Base, &Base) -> Diag) -> Result<(Base, Vec<Expr>), Diag> {
        let first = parts.iter().map(|p| &p.base).find(|b| **b != Base::Any);
        if matches!(first, Some(Base::Num(_))) {
            if let Some(odd) = parts.iter().find(|p| p.base.num().is_none() && p.base != Base::Any) {
                return Err(mismatch(first.unwrap_or(&Base::Any), &odd.base));
            }
            let kind = |p: &Typed| p.base.num().unwrap_or(Num::Number);
            let others = parts.iter().filter(|p| p.written.is_none()).map(kind).reduce(Num::meet);
            let parts: Vec<Typed> = match others {
                Some(k) => parts.into_iter().map(|p| self.settled(p, &Base::Num(k))).collect(),
                None => parts,
            };
            let all = parts.iter().map(kind).reduce(Num::meet).unwrap_or(Num::Number);
            let exprs = parts.into_iter().map(|p| carried(kind(&p), all, p.expr)).collect();
            return Ok((Base::Num(all), exprs));
        }
        let mut all = Base::Any;
        for p in &parts {
            all = join(&all, &p.base).ok_or_else(|| mismatch(&all, &p.base))?;
        }
        Ok((all, parts.into_iter().map(|p| p.expr).collect()))
    }

    /// A value used where a type is needed. Up the tree happens by itself,
    /// down among the plain types is left to be checked by the value, and
    /// anything else is refused with what `complaint` says.
    fn fit(&self, t: Typed, need: &Base, complaint: impl Fn(&Base) -> String) -> Result<Expr, Diag> {
        let t = self.settled(t, need);
        match (&t.base, need) {
            (Base::Num(have), Base::Num(k)) if have.usable(*k) => Ok(carried(*have, *k, t.expr)),
            (Base::Num(_), Base::Num(_)) => Err(Diag::new(t.expr.line, complaint(&t.base) + &way_across(&t.base, need))),
            (have, _) if passes(have, need) => Ok(t.expr),
            (have, _) => Err(Diag::new(t.expr.line, complaint(have) + &way_across(have, need))),
        }
    }

    /// Checks an expression that must give a value of the type needed.
    fn want(&self, e: &Expr, need: &Base, env: &mut Env, complaint: impl Fn(&Base) -> String) -> Result<Expr, Diag> {
        let line = e.line;
        let t = self.infer(e, env, Some(need))?;
        self.fit(t, need, complaint).map_err(|d| Diag::new(line, d.msg))
    }

    /// A position or a count: an Integer of any type for one. A Number is
    /// checked by its value, and a type for a Real is refused.
    fn position(&self, t: Typed, name: &str) -> Result<Expr, Diag> {
        self.fit(t, &Base::INTEGER, |have| format!("`{name}` needs an Integer here but is given {have}"))
    }

    /// The type of an expression, and the expression as the evaluator is to
    /// run it. `hint` is the type it is wanted as, when that is known: a
    /// written number takes it on if it can, and it is handed down to the
    /// branches of an `if`, a `match` or a `let` and the items of a list.
    fn infer(&self, e: &Expr, env: &mut Env, hint: Option<&Base>) -> Result<Typed, Diag> {
        let line = e.line;
        let err = |msg: String| Diag::new(line, msg);
        let plain = |base: Base, kind: Kind| Ok(Typed { base, expr: Expr { kind, line }, written: None });
        match &e.kind {
            Kind::Host => plain(Base::Any, Kind::Host),
            Kind::Lit(v) => plain(v.base(), Kind::Lit(v.clone())),
            Kind::Num(w) => {
                let own = Typed { base: Base::Num(w.own_kind()), expr: lit(w.own(), line), written: Some(w.clone()) };
                Ok(match hint {
                    Some(need) => self.settled(own, need),
                    None => own,
                })
            }
            Kind::Conv(_, inner) => self.infer(inner, env, hint),
            Kind::Var(name) => {
                let base = env
                    .iter()
                    .rev()
                    .find(|(k, _)| k == name)
                    .map(|(_, b)| b.clone())
                    .or_else(|| {
                        // A case that carries nothing is written as its bare name.
                        let case = self.cases.find(name).filter(|c| c.fields.is_empty())?;
                        Some(Base::Case(case.term.as_str().into()))
                    })
                    .ok_or_else(|| match self.cases.find(name) {
                        Some(case) => err(format!("`{name}` carries {} values; write them in parentheses", case.fields.len())),
                        None => err(format!("unknown name `{name}`")),
                    })?;
                plain(base, Kind::Var(name.clone()))
            }
            Kind::Call(name, args) => {
                if let Some(case) = self.cases.find(name) {
                    if args.len() != case.fields.len() {
                        return Err(err(format!("`{name}` carries {} values but is given {}", case.fields.len(), args.len())));
                    }
                    let mut out = Vec::new();
                    for (i, (arg, field)) in args.iter().zip(&case.fields).enumerate() {
                        out.push(self.want(arg, &field.base, env, |given| {
                            format!("value {} of `{name}` is {} but is given {given}", i + 1, field.base)
                        })?);
                    }
                    return plain(Base::Case(case.term.as_str().into()), Kind::Call(name.clone(), out));
                }
                if let Some(k) = Num::from_name(name) {
                    return self.type_name(k, args, env, line);
                }
                if BUILTINS.contains(&name.as_str()) {
                    return self.builtin(name, args, env, line);
                }
                let Some(req) = self.reqs.iter().find(|r| r.name == *name) else {
                    return Err(err(format!("`{name}` is not a requirement or a built-in function")));
                };
                if args.len() != req.params.len() {
                    return Err(err(format!("`{name}` takes {} arguments but is given {}", req.params.len(), args.len())));
                }
                let mut out = Vec::new();
                for (arg, (pname, pty)) in args.iter().zip(&req.params) {
                    out.push(self.want(arg, &pty.base, env, |given| {
                        format!("`{name}` needs {} for `{pname}` but is given {given}", pty.base)
                    })?);
                }
                plain(req.ret.base.clone(), Kind::Call(name.clone(), out))
            }
            Kind::List(items) => {
                let item_hint = match hint {
                    Some(Base::List(item)) => Some(&**item),
                    _ => None,
                };
                let mut parts = Vec::new();
                for item in items {
                    let part = self.infer(item, env, item_hint)?;
                    // An item moves to the type the list is wanted in when a
                    // number of its type could stand there by itself.
                    parts.push(match (&part.base, item_hint) {
                        (Base::Num(have), Some(Base::Num(k))) if have != k => {
                            let part = self.settled(part, &Base::Num(*k));
                            match part.base {
                                Base::Num(have) if have.usable(*k) => {
                                    Typed { base: Base::Num(*k), expr: carried(have, *k, part.expr), written: None }
                                }
                                _ => part,
                            }
                        }
                        _ => part,
                    });
                }
                let (item, exprs) = self
                    .unify(parts, |a, b| err(format!("every item of a list must be the same type, found {a} and {b}")))?;
                plain(Base::list(item), Kind::List(exprs))
            }
            Kind::Neg(inner) => {
                let t = self.infer(inner, env, None)?;
                let Base::Num(k) = t.base else {
                    return Err(err(format!("cannot negate {}", t.base)));
                };
                // Zero minus it, in its own type: so a Natural gives an Integer,
                // and in a sized type the answer must still fit.
                let out = Expr { kind: Kind::Neg(Box::new(t.expr)), line };
                let out = if k.width() > 0 { conv(Conv::Fit(k), out) } else { out };
                Ok(Typed { base: Base::Num(if k == Num::Natural { Num::Integer } else { k }), expr: out, written: None })
            }
            Kind::Not(inner) => {
                let t = self.infer(inner, env, None)?;
                if t.base != Base::Bool {
                    return Err(err(format!("`not` needs a bool, found {}", t.base)));
                }
                plain(Base::Bool, Kind::Not(Box::new(t.expr)))
            }
            Kind::Within(l, tol, r) => {
                let (a, b) = (self.infer(l, env, None)?, self.infer(r, env, None)?);
                let (own_a, own_b) = (a.base.clone(), b.base.clone());
                let (a, b) = (self.settled(a, &own_b), self.settled(b, &own_a));
                if a.base.num().is_none() || b.base.num().is_none() {
                    return Err(err(format!("`within` compares two numbers, found {} and {}", a.base, b.base)));
                }
                plain(Base::Bool, Kind::Within(Box::new(a.expr), tol.clone(), Box::new(b.expr)))
            }
            Kind::Bin(op, l, r) => {
                let (a, b) = (self.infer(l, env, None)?, self.infer(r, env, None)?);
                let s = op.symbol();
                let (own_a, own_b) = (a.base.clone(), b.base.clone());
                let mismatch = |a: &Base, b: &Base| {
                    let hint = match (a, b) {
                        (Base::Num(_), Base::Text) | (Base::Text, Base::Num(_)) => "; make the number a text with text(...)",
                        _ => "",
                    };
                    err(format!("`{s}` cannot combine {a} and {b}{hint}"))
                };
                let bin = |l: Expr, r: Expr| Expr { kind: Kind::Bin(*op, Box::new(l), Box::new(r)), line };
                let both_numbers = own_a.num().is_some() && own_b.num().is_some();
                match op {
                    Op::Add | Op::Sub | Op::Mul | Op::Div | Op::FloorDiv | Op::Mod | Op::Quot | Op::Rem => {
                        if !both_numbers {
                            return Err(mismatch(&own_a, &own_b));
                        }
                        let (met, mut sides) = self.unify(vec![a, b], mismatch)?;
                        let met = met.num().unwrap_or(Num::Number);
                        let (right, left) = (sides.pop(), sides.pop());
                        let (Some(left), Some(right)) = (left, right) else { return Err(mismatch(&own_a, &own_b)) };
                        let words = !matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div);
                        if words && met.is_real() {
                            return Err(err(format!(
                                "`{s}` takes Integers only, found {own_a} and {own_b}; divide Reals with `/`, and round with floor, ceil, trunc or round"
                            )));
                        }
                        let gives = match op {
                            // A Natural less a Natural may be below zero.
                            Op::Sub if met == Num::Natural => Num::Integer,
                            // The true quotient: an Integer when it divides exactly, a Real when not.
                            Op::Div if met.is_whole() => Num::Number,
                            _ => met,
                        };
                        let out = bin(left, right);
                        // In a sized type the answer must still fit.
                        let out = if met.width() > 0 && *op != Op::Div { conv(Conv::Fit(met), out) } else { out };
                        Ok(Typed { base: Base::Num(gives), expr: out, written: None })
                    }
                    Op::Concat => {
                        let (both, mut sides) = self.unify(vec![a, b], |a, b| {
                            err(format!(
                                "`++` joins two texts or two lists of the same kind, found {a} and {b}; make a number a text with text(...)"
                            ))
                        })?;
                        if !matches!(both, Base::Text | Base::List(_)) {
                            return Err(err(format!(
                                "`++` joins two texts or two lists of the same kind, found {own_a} and {own_b}; make a number a text with text(...)"
                            )));
                        }
                        let (right, left) = (sides.pop(), sides.pop());
                        let (Some(left), Some(right)) = (left, right) else { return Err(mismatch(&own_a, &own_b)) };
                        plain(both, Kind::Bin(*op, Box::new(left), Box::new(right)))
                    }
                    Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                        let equality = matches!(op, Op::Eq | Op::Ne);
                        if both_numbers {
                            // The two are compared as the numbers they are, so nothing
                            // moves; a written number still takes on a sized type beside it.
                            let (a, b) = (self.settled(a, &own_b), self.settled(b, &own_a));
                            let real = |t: &Typed| t.base == Base::Num(Num::Real);
                            if equality && (real(&a) || real(&b)) {
                                return Err(err(format!(
                                    "`{s}` is not asked of a real, which is held approximately; say how close with `a within 0.01 of b`, or compare sized types such as f64"
                                )));
                            }
                            return plain(Base::Bool, Kind::Bin(*op, Box::new(a.expr), Box::new(b.expr)));
                        }
                        if !equality || own_a.num().is_some() || own_b.num().is_some() || join(&own_a, &own_b).is_none() {
                            return Err(mismatch(&own_a, &own_b));
                        }
                        plain(Base::Bool, Kind::Bin(*op, Box::new(a.expr), Box::new(b.expr)))
                    }
                    Op::And | Op::Or | Op::Implies => {
                        if own_a != Base::Bool || own_b != Base::Bool {
                            return Err(err(format!("`{s}` needs two bools, found {own_a} and {own_b}")));
                        }
                        plain(Base::Bool, Kind::Bin(*op, Box::new(a.expr), Box::new(b.expr)))
                    }
                }
            }
            Kind::If(c, t, f) => {
                let cond = self.infer(c, env, None)?;
                if cond.base != Base::Bool {
                    return Err(err(format!("the condition of `if` must be a bool, found {}", cond.base)));
                }
                let parts = vec![self.infer(t, env, hint)?, self.infer(f, env, hint)?];
                let (base, mut sides) = self
                    .unify(parts, |a, b| err(format!("the two branches of `if` give different types: {a} and {b}")))?;
                let (no, yes) = (sides.pop(), sides.pop());
                let (Some(yes), Some(no)) = (yes, no) else { return Err(err("an `if` has two branches".to_string())) };
                plain(base, Kind::If(Box::new(cond.expr), Box::new(yes), Box::new(no)))
            }
            Kind::Let(name, value, body) => {
                let v = self.infer(value, env, None)?;
                env.push((name.clone(), v.base));
                let out = self.infer(body, env, hint);
                env.pop();
                let out = out?;
                Ok(Typed {
                    base: out.base,
                    expr: Expr { kind: Kind::Let(name.clone(), Box::new(v.expr), Box::new(out.expr)), line },
                    written: None,
                })
            }
            Kind::LetCase(pat, value, otherwise, body) => {
                let given = self.infer(value, env, None)?;
                let Base::Case(term) = &given.base else {
                    return Err(err(format!("a `let` takes a case apart, but this value is {}, which has no cases", given.base)));
                };
                let mut named = Vec::new();
                self.pattern(pat, &given.base, &mut named, line)?;
                let before = env.len();
                env.extend(named);
                let kept = self.infer(body, env, hint);
                env.truncate(before);
                let kept = kept?;
                match otherwise {
                    Some(other) => {
                        let other = self.infer(other, env, hint)?;
                        let (base, mut sides) = self.unify(vec![kept, other], |a, b| {
                            err(format!("the two ways out of this `let` give different types: {a} and {b}"))
                        })?;
                        let (other, kept) = (sides.pop(), sides.pop());
                        let (Some(kept), Some(other)) = (kept, other) else { return Err(err("a `let` has two ways out".to_string())) };
                        plain(base, Kind::LetCase(pat.clone(), Box::new(given.expr), Some(Box::new(other)), Box::new(kept)))
                    }
                    None if pat.plain() && self.cases.only(term).is_some() => Ok(Typed {
                        base: kept.base,
                        expr: Expr { kind: Kind::LetCase(pat.clone(), Box::new(given.expr), None, Box::new(kept.expr)), line },
                        written: None,
                    }),
                    None => Err(err(
                        "this pattern does not fit every value; say what to give when it does not, with `else` before `in`"
                            .to_string(),
                    )),
                }
            }
            Kind::Field(value, field) => {
                let given = self.infer(value, env, None)?;
                let (case, at) = self.field(&given.base, field).map_err(err)?;
                plain(case.fields[at].base.clone(), Kind::Field(Box::new(given.expr), field.clone()))
            }
            Kind::With(value, fields) => {
                let given = self.infer(value, env, None)?;
                let mut out = Vec::new();
                for (i, (field, new)) in fields.iter().enumerate() {
                    let (case, at) = self.field(&given.base, field).map_err(err)?;
                    if fields[..i].iter().any(|(earlier, _)| earlier == field) {
                        return Err(err(format!("field `{field}` is given twice")));
                    }
                    let want = &case.fields[at].base;
                    let new = self.want(new, want, env, |given| {
                        format!("field `{field}` of `{}` is {want} but is given {given}", case.name)
                    })?;
                    out.push((field.clone(), new));
                }
                plain(given.base, Kind::With(Box::new(given.expr), out))
            }
            Kind::Match(subject, arms, otherwise) => {
                let given = self.infer(subject, env, None)?;
                let Base::Case(term) = &given.base else {
                    return Err(err("`match` needs a value of a term with cases".to_string()));
                };
                let mut branches = Vec::new();
                // The cases that already have a plain pattern, which fits every value of its case.
                let mut covered: Vec<&str> = Vec::new();
                // The cases that only have patterns that look inside.
                let mut partly: Vec<&str> = Vec::new();
                for arm in arms {
                    let at = |msg: String| Diag::new(arm.line, msg);
                    let mut named = Vec::new();
                    for pat in &arm.pats {
                        let Pat::Case(case, _) = pat else {
                            return Err(at(format!(
                                "a branch starts with a case of {term}; `| else -> ...` takes whatever is left"
                            )));
                        };
                        self.pattern(pat, &given.base, &mut named, arm.line)?;
                        if covered.contains(&case.as_str()) {
                            return Err(at(match pat.plain() {
                                true => format!("`{case}` has two branches"),
                                false => format!("this pattern can never be reached: an earlier one takes every `{case}`"),
                            }));
                        }
                        match pat.plain() {
                            true => covered.push(case),
                            false => partly.push(case),
                        }
                    }
                    if arm.pats.len() > 1 && !named.is_empty() {
                        return Err(at(format!(
                            "patterns that share a branch cannot name values, but `{}` is named; use `_`",
                            named[0].0
                        )));
                    }
                    let before = env.len();
                    env.extend(named);
                    let branch = self.infer(&arm.body, env, hint);
                    env.truncate(before);
                    branches.push(branch?);
                }
                match otherwise {
                    Some(e) => branches.push(self.infer(e, env, hint)?),
                    None => {
                        let missing: Vec<&str> =
                            self.cases.of(term).map(|c| c.name.as_str()).filter(|c| !covered.contains(c)).collect();
                        if !missing.is_empty() {
                            let hint = match missing.iter().any(|c| partly.contains(c)) {
                                true => " (a pattern that looks inside a value does not cover its case)",
                                false => "",
                            };
                            return Err(err(format!(
                                "this `match` has no branch for {}; add one, or a final `| else -> ...`{hint}",
                                missing.join(", ")
                            )));
                        }
                    }
                }
                let (base, mut bodies) = self
                    .unify(branches, |a, b| err(format!("the branches of `match` give different types: {a} and {b}")))?;
                let last = if otherwise.is_some() { bodies.pop().map(Box::new) } else { None };
                let arms = arms
                    .iter()
                    .zip(bodies)
                    .map(|(arm, body)| Arm { pats: arm.pats.clone(), body, line: arm.line })
                    .collect();
                plain(base, Kind::Match(Box::new(given.expr), arms, last))
            }
        }
    }

    /// The name of a type, called: a number taken to a sized type, or a
    /// text read as a number.
    fn type_name(&self, k: Num, args: &[Expr], env: &mut Env, line: usize) -> Result<Typed, Diag> {
        let err = |msg: String| Diag::new(line, msg);
        let [arg] = args else {
            return Err(err(format!("`{k}` takes one value but is given {}", args.len())));
        };
        if matches!(k, Num::Number | Num::Natural) {
            return Err(err(format!(
                "`{k}` is not written over a value: a number is used as one by itself, and checked by its value"
            )));
        }
        let t = self.infer(arg, env, None)?;
        let call = |e: Expr| Expr { kind: Kind::Call(k.name().to_string(), vec![e]), line };
        let base = Base::Num(k);
        match (&t.base.clone(), k) {
            (Base::Text, Num::Integer | Num::Real | Num::F32 | Num::F64) => Ok(Typed { base, expr: call(t.expr), written: None }),
            (Base::Text, _) => Err(err(format!("`{k}` does not read a text; read it with integer(...) and hand that to `{k}`"))),
            (Base::Num(have), Num::Integer | Num::Real) => Err(err(format!(
                "`{k}` reads a text, and is not written over {have}: a number is used as {k} by itself where it may be{}",
                if have.is_real() && k == Num::Integer { "; say which Integer is meant with floor, ceil, trunc or round" } else { "" }
            ))),
            (Base::Num(have), _) => {
                // A written number handed straight to the name takes the type on if it can.
                let t = self.settled(t, &base);
                let have = t.base.num().unwrap_or(*have);
                if k.width() > 0 && have.is_real() {
                    return Err(err(format!(
                        "`{k}` takes an Integer but is given {have}; say which Integer is meant with floor, ceil, trunc or round"
                    )));
                }
                let expr = if have.held_as(k) { t.expr } else { call(t.expr) };
                Ok(Typed { base, expr, written: None })
            }
            (other, _) => Err(err(format!("`{k}` cannot be applied to ({other})"))),
        }
    }

    fn builtin(&self, name: &str, args: &[Expr], env: &mut Env, line: usize) -> Result<Typed, Diag> {
        let err = |msg: String| Diag::new(line, msg);
        let mut given = Vec::new();
        for a in args {
            given.push(self.infer(a, env, None)?);
        }
        let bases: Vec<Base> = given.iter().map(|t| t.base.clone()).collect();
        let wrong = || {
            let each: Vec<String> = bases.iter().map(|b| b.to_string()).collect();
            err(format!("`{name}` cannot be applied to ({})", each.join(", ")))
        };
        let call = |args: Vec<Expr>| Expr { kind: Kind::Call(name.to_string(), args), line };
        let out = |base: Base, args: Vec<Expr>| Ok(Typed { base, expr: call(args), written: None });
        let mut given = given.into_iter();
        let mut next = || given.next().ok_or_else(wrong);
        match (name, bases.as_slice()) {
            ("floor" | "ceil" | "trunc" | "round", [Base::Num(_)]) => out(Base::INTEGER, vec![next()?.expr]),
            ("text", [Base::Num(_)]) => out(Base::Text, vec![next()?.expr]),
            ("min" | "max", [Base::Num(_), Base::Num(_)]) => {
                let (met, sides) = self.unify(vec![next()?, next()?], |_, _| wrong())?;
                out(met, sides)
            }
            ("abs", [Base::Num(k)]) => {
                let e = call(vec![next()?.expr]);
                // The size of the smallest number of a sized type with a sign does not fit it.
                let e = if k.width() > 0 && k.signed() { conv(Conv::Fit(*k), e) } else { e };
                Ok(Typed { base: Base::Num(*k), expr: e, written: None })
            }
            ("sqrt", [Base::Num(k)]) if k.is_real() => out(Base::Num(*k), vec![next()?.expr]),
            // An Integer becomes the Real equal to it, as in arithmetic.
            ("sqrt", [Base::Num(_)]) => out(Base::Num(Num::Real), vec![conv(Conv::Real, next()?.expr)]),
            ("len", [Base::Text | Base::List(_)]) => out(Base::INTEGER, vec![next()?.expr]),
            ("at", [Base::List(item), Base::Num(_)]) => {
                let list = next()?.expr;
                out((**item).clone(), vec![list, self.position(next()?, name)?])
            }
            ("code", [Base::Text]) => out(Base::INTEGER, vec![next()?.expr]),
            ("char", [Base::Num(_)]) => out(Base::Text, vec![self.position(next()?, name)?]),
            ("char_at", [Base::Text, Base::Num(_)]) => {
                let text = next()?.expr;
                out(Base::Text, vec![text, self.position(next()?, name)?])
            }
            // The type of what is sliced, without the limits of its term.
            ("slice", [whole @ (Base::Text | Base::List(_)), Base::Num(_), Base::Num(_)]) => {
                let sliced = next()?.expr;
                let from = self.position(next()?, name)?;
                out(whole.clone(), vec![sliced, from, self.position(next()?, name)?])
            }
            ("starts_with" | "ends_with" | "contains", [Base::Text, Base::Text]) => out(Base::Bool, vec![next()?.expr, next()?.expr]),
            // Only a sized type has bits. A Real written out has no stated
            // precision until it is given one.
            ("bits", [Base::Num(Num::F32 | Num::F64)]) => out(Base::INTEGER, vec![next()?.expr]),
            ("bits", [Base::Num(k)]) => Err(err(format!(
                "`bits` takes an f32 or an f64 but is given {k}, which states no precision; say which bits with f32(...) or f64(...)"
            ))),
            ("f32_from_bits", [Base::Num(_)]) => out(Base::Num(Num::F32), vec![self.position(next()?, name)?]),
            ("f64_from_bits", [Base::Num(_)]) => out(Base::Num(Num::F64), vec![self.position(next()?, name)?]),
            _ => Err(wrong()),
        }
    }

    /// Checks a pattern against the type of the value it is tried on, and
    /// collects the names it gives.
    fn pattern(&self, pat: &Pat, want: &Base, named: &mut Env, line: usize) -> Result<(), Diag> {
        let err = |msg: String| Err(Diag::new(line, msg));
        match pat {
            Pat::Any => Ok(()),
            Pat::Name(name) => {
                if named.iter().any(|(seen, _)| seen == name) {
                    return err(format!("`{name}` is named twice in one pattern"));
                }
                named.push((name.clone(), want.clone()));
                Ok(())
            }
            Pat::Lit(Value::Real(_) | Value::F32(_) | Value::F64(_)) => {
                err("a pattern cannot hold a Real, since that would ask whether two Reals are equal; name the value and compare it instead".to_string())
            }
            Pat::Lit(Value::Int(n)) => match want {
                Base::Num(k) if k.is_real() => {
                    err(format!("a pattern cannot hold a number where the value is {k}; name the value and compare it instead"))
                }
                Base::Num(k) if *k == Num::Number || k.holds(n) => Ok(()),
                Base::Num(k) => err(format!("this pattern is {n}, which is not a value of {k}")),
                _ => err(format!("this pattern is {n}, where the value is {want}")),
            },
            Pat::Lit(v) if v.base() == *want => Ok(()),
            Pat::Lit(v) => err(format!("this pattern is {v}, where the value is {want}")),
            Pat::Case(name, inner) => {
                let Some(case) = self.cases.find(name) else {
                    return err(format!(
                        "`{name}` is not a case; in a pattern a word with a capital letter is a case, and a name starts without one"
                    ));
                };
                match want {
                    Base::Case(term) if **term == *case.term => {}
                    Base::Case(term) => return err(format!("`{name}` is not a case of {term}")),
                    _ => return err(format!("this pattern is the case `{name}`, where the value is {want}")),
                }
                if inner.len() != case.fields.len() {
                    return err(format!(
                        "`{name}` carries {} values but this pattern has {}",
                        case.fields.len(),
                        inner.len()
                    ));
                }
                for (p, field) in inner.iter().zip(&case.fields) {
                    self.pattern(p, &field.base, named, line)?;
                }
                Ok(())
            }
        }
    }

    /// The one case of a value's term and the position of a field in it, for
    /// `value.field` and `value with field = ...`.
    fn field(&self, given: &Base, field: &str) -> Result<(&CaseDef, usize), String> {
        let Base::Case(term) = given else {
            return Err(format!("{given} has no fields, so there is no `{field}` to read or change"));
        };
        let Some(case) = self.cases.only(term) else {
            return Err(format!(
                "`{field}` cannot be reached with `.` or `with`: {term} has {} cases, so take the value apart with `match`",
                self.cases.of(term).count()
            ));
        };
        if case.names.is_empty() {
            return Err(format!("the values of `{}` are not named, so it has no field `{field}`", case.name));
        }
        match case.names.iter().position(|n| n == field) {
            Some(at) => Ok((case, at)),
            None => Err(format!("`{}` has no field `{field}`; its fields are {}", case.name, case.names.join(", "))),
        }
    }
}

/// The type of a stand-alone expression that uses no requirements or cases,
/// given the types of the names it may mention, and the expression as the
/// evaluator is to run it.
pub fn type_of(e: &Expr, env: &mut Vec<(String, Base)>) -> Result<(Base, Expr), Diag> {
    let cases = Cases::default();
    let t = Cx { reqs: &[], cases: &cases }.infer(e, env, None)?;
    Ok((t.base, t.expr))
}

/// Reads the terms: plain ones in order, and ones with cases, which may
/// refer to each other and to themselves.
fn read_terms(decls: &[TermDecl], errs: &mut Vec<Diag>) -> (Vec<Type>, Cases) {
    let mut terms: Vec<Type> = Vec::new();
    let mut taken: Vec<&str> = Vec::new();
    fn fresh(taken: &[&str], name: &str, line: usize, errs: &mut Vec<Diag>) -> bool {
        let ok = Base::from_name(name).is_none() && !taken.contains(&name);
        if !ok {
            errs.push(Diag::new(line, format!("`{name}` is already defined")));
        }
        ok
    }
    let mut kept: Vec<&TermDecl> = Vec::new();
    for t in decls {
        if !fresh(&taken, &t.name, t.line, errs) {
            continue;
        }
        taken.push(&t.name);
        // Terms and cases share one set of names, so a bare `Int(7)` means one thing.
        let mut ok = true;
        for c in &t.cases {
            if !c.name.starts_with(|ch: char| ch.is_ascii_uppercase()) {
                errs.push(Diag::new(t.line, format!("case `{}` must start with a capital letter", c.name)));
                ok = false;
            } else if fresh(&taken, &c.name, t.line, errs) {
                taken.push(&c.name);
            } else {
                ok = false;
            }
        }
        if ok {
            kept.push(t);
        }
    }
    for t in kept.iter().filter(|t| !t.cases.is_empty()) {
        let mut ty = Type::plain(Base::Case(t.name.as_str().into()));
        ty.line = t.line;
        terms.push(ty);
    }
    for t in kept.iter().filter(|t| t.cases.is_empty()) {
        match term_type(t, &terms) {
            Ok(ty) => terms.push(ty),
            Err(d) => errs.push(d),
        }
    }

    let mut cases = Cases::default();
    for t in kept.iter().filter(|t| !t.cases.is_empty()) {
        let mut written = Vec::new();
        for c in &t.cases {
            let fields: Result<Vec<Type>, Diag> = c.fields.iter().map(|f| resolve_type(&terms, f, t.line)).collect();
            if let Some((_, twice)) = c.names.iter().enumerate().find(|(i, n)| c.names[..*i].contains(n)) {
                errs.push(Diag::new(t.line, format!("case `{}` has two fields called `{twice}`", c.name)));
                continue;
            }
            match fields {
                Ok(fields) => {
                    let each: Vec<String> = match c.names.is_empty() {
                        true => c.fields.clone(),
                        false => c.names.iter().zip(&c.fields).map(|(n, f)| format!("{n}: {f}")).collect(),
                    };
                    written.push(match c.fields.is_empty() {
                        true => c.name.clone(),
                        false => format!("{}({})", c.name, each.join(", ")),
                    });
                    let (name, names) = (c.name.clone(), c.names.clone());
                    cases.all.push(CaseDef { name, term: t.name.clone(), fields, names, rank: ENDLESS });
                }
                Err(d) => errs.push(d),
            }
        }
        if let Some(ty) = terms.iter_mut().find(|ty| ty.name == t.name) {
            ty.cases = Some(written.join(" | "));
        }
        cases.ranks.push((t.name.clone(), ENDLESS));
    }

    // How deep the smallest value of each term nests. A term whose every case
    // holds another value of the term never gets a rank: nothing could be built.
    loop {
        let mut changed = false;
        for i in 0..cases.all.len() {
            let rank = cases.all[i].fields.iter().map(|f| cases.rank(f)).max().unwrap_or(0);
            if rank < cases.all[i].rank {
                cases.all[i].rank = rank;
                changed = true;
            }
        }
        for i in 0..cases.ranks.len() {
            let best = cases.of(&cases.ranks[i].0).map(|c| c.rank).min().unwrap_or(ENDLESS);
            if best != ENDLESS && best + 1 < cases.ranks[i].1 {
                cases.ranks[i].1 = best + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for t in kept.iter().filter(|t| !t.cases.is_empty()) {
        if cases.ranks.iter().any(|(name, rank)| *name == t.name && *rank == ENDLESS) && errs.is_empty() {
            errs.push(Diag::new(
                t.line,
                format!("no value of `{}` could ever be finished: every case holds another one", t.name),
            ));
        }
    }
    terms.sort_by_key(|t| t.line);
    (terms, cases)
}

fn table_examples(t: &Table, reqs: &[Req], errs: &mut Vec<Diag>) -> Vec<ExampleDecl> {
    let Some(req) = reqs.iter().find(|r| r.name == t.requirement) else {
        errs.push(Diag::new(
            t.line,
            format!("this table gives examples for `{}`, which is not a requirement", t.requirement),
        ));
        return Vec::new();
    };
    let header: Vec<&str> = t.header.iter().map(|h| h.trim_matches('`')).collect();
    let column = |name: &str| header.iter().position(|h| *h == name);
    let mut arg_cols = Vec::new();
    for (pname, _) in &req.params {
        match column(pname) {
            Some(c) => arg_cols.push(c),
            None => {
                errs.push(Diag::new(t.line, format!("the examples table for `{}` has no `{pname}` column", req.name)));
                return Vec::new();
            }
        }
    }
    let Some(result_col) = column("result") else {
        errs.push(Diag::new(t.line, format!("the examples table for `{}` has no `result` column", req.name)));
        return Vec::new();
    };
    if header.len() != req.params.len() + 1 {
        errs.push(Diag::new(
            t.line,
            format!("the examples table for `{}` should have one column per parameter plus `result`", req.name),
        ));
        return Vec::new();
    }

    let mut out = Vec::new();
    'rows: for (line, row) in &t.rows {
        if row.len() != header.len() {
            errs.push(Diag::new(*line, format!("this row has {} cells but the table has {} columns", row.len(), header.len())));
            continue;
        }
        let mut args = Vec::new();
        for c in &arg_cols {
            match parse_cell(&row[*c], *line) {
                Ok(e) => args.push(e),
                Err(d) => {
                    errs.push(d);
                    continue 'rows;
                }
            }
        }
        let expect = if row[result_col] == "rejected" {
            Expect::Rejected
        } else {
            match parse_cell(&row[result_col], *line) {
                Ok(e) => Expect::Value(e),
                Err(d) => {
                    errs.push(d);
                    continue;
                }
            }
        };
        out.push(ExampleDecl { name: req.name.clone(), args, expect, line: *line });
    }
    out
}

pub fn check(spec: Spec, tables: &[Table]) -> Result<Model, Vec<Diag>> {
    let mut errs = Vec::new();

    let (terms, cases) = read_terms(&spec.terms, &mut errs);
    let resolve = |name: &str, line: usize| resolve_type(&terms, name, line);
    let resolve_all = |names: &[(String, String)], line: usize, errs: &mut Vec<Diag>| {
        let mut out = Vec::new();
        let mut ok = true;
        for (n, t) in names {
            if out.iter().any(|(seen, _)| seen == n) {
                errs.push(Diag::new(line, format!("`{n}` is named twice")));
                ok = false;
            }
            match resolve(t, line) {
                Ok(ty) => out.push((n.clone(), ty)),
                Err(d) => {
                    errs.push(d);
                    ok = false;
                }
            }
        }
        ok.then_some(out)
    };

    let mut reqs: Vec<Req> = Vec::new();
    for r in spec.reqs {
        if cases.find(&r.name).is_some() || terms.iter().any(|t| t.name == r.name) {
            errs.push(Diag::new(r.line, format!("`{}` is already a term or a case", r.name)));
            continue;
        }
        if BUILTINS.contains(&r.name.as_str()) {
            errs.push(Diag::new(r.line, format!("`{}` is a built-in function and cannot be redefined", r.name)));
            continue;
        }
        if reqs.iter().any(|x| x.name == r.name) {
            errs.push(Diag::new(r.line, format!("requirement `{}` is defined twice", r.name)));
            continue;
        }
        let params = resolve_all(&r.params, r.line, &mut errs);
        let ret = resolve(&r.ret, r.line);
        match (params, ret) {
            (Some(params), Ok(ret)) => {
                let (cond, body) = (r.cond, r.body);
                reqs.push(Req { name: r.name, params, ret, cond, body, line: r.line, helper: r.helper })
            }
            (_, Err(d)) => errs.push(d),
            _ => {}
        }
    }

    let cx = Cx { reqs: &reqs, cases: &cases };
    // Each body as the evaluator is to run it, to put in place of the one written.
    let mut settled: Vec<(Option<Expr>, Option<Expr>)> = Vec::new();
    for r in &reqs {
        let mut done = (None, None);
        if matches!(r.body.kind, Kind::Host) && !cfg!(feature = "bootstrap") {
            errs.push(Diag::new(
                r.line,
                format!("`{}` is written `in python`, which only a build of Shall made to check itself accepts", r.name),
            ));
        }
        let mut env: Vec<(String, Base)> = r.params.iter().map(|(n, t)| (n.clone(), t.base.clone())).collect();
        if let Some(cond) = &r.cond {
            if !r.helper {
                errs.push(Diag::new(
                    r.line,
                    format!(
                        "`{}` is a requirement, and only a `define` may have a `where`; what a requirement refuses is for its terms to say",
                        r.name
                    ),
                ));
            }
            match cx.infer(cond, &mut env, None) {
                Ok(t) if t.base == Base::Bool => done.0 = Some(t.expr),
                Ok(t) => errs.push(Diag::new(cond.line, format!("the condition after `where` must be a bool, found {}", t.base))),
                Err(d) => errs.push(d),
            }
        }
        let declared = |given: &Base| format!("`{}` is declared to give {} but its body gives {given}", r.name, r.ret.base);
        match cx.want(&r.body, &r.ret.base, &mut env, declared) {
            Ok(body) => done.1 = Some(body),
            // The line of the requirement, unless the body itself is at fault.
            Err(d) if d.msg.starts_with(&format!("`{}` is declared", r.name)) => errs.push(Diag::new(r.line, d.msg)),
            Err(d) => errs.push(d),
        }
        settled.push(done);
    }

    let mut decls = spec.examples;
    for t in tables {
        decls.extend(table_examples(t, &reqs, &mut errs));
    }
    decls.sort_by_key(|d| d.line);
    let mut examples = Vec::new();
    'examples: for ex in decls {
        let Some(idx) = reqs.iter().position(|r| r.name == ex.name) else {
            errs.push(Diag::new(ex.line, format!("this example is for `{}`, which is not a requirement", ex.name)));
            continue;
        };
        let req = &reqs[idx];
        if ex.args.len() != req.params.len() {
            errs.push(Diag::new(
                ex.line,
                format!("`{}` takes {} arguments but the example gives {}", req.name, req.params.len(), ex.args.len()),
            ));
            continue;
        }
        let mut args = Vec::new();
        for (arg, (pname, pty)) in ex.args.iter().zip(&req.params) {
            let wrong = |given: &Base| format!("`{pname}` is {} but the example gives {given}", pty.base);
            // An Integer offered where another type for an Integer is asked
            // for goes as it is, so that one the type cannot hold is
            // rejected like any argument that breaks its term.
            let offered = cx.infer(arg, &mut Vec::new(), Some(&pty.base)).and_then(|t| match (&t.base, &pty.base) {
                (Base::Num(have), Base::Num(need)) if have.is_whole() && need.is_whole() => Ok(t.expr),
                _ => cx.fit(t, &pty.base, wrong).map_err(|d| Diag::new(arg.line, d.msg)),
            });
            match offered {
                Ok(e) => args.push(e),
                Err(d) => {
                    errs.push(Diag::new(ex.line, d.msg));
                    continue 'examples;
                }
            }
        }
        let expect = match &ex.expect {
            Expect::Rejected => Expect::Rejected,
            Expect::Value(e) => {
                let wrong = |given: &Base| format!("`{}` gives {} but the example expects {given}", req.name, req.ret.base);
                match cx.want(e, &req.ret.base, &mut Vec::new(), wrong) {
                    Ok(e) => Expect::Value(e),
                    Err(d) => {
                        errs.push(Diag::new(ex.line, d.msg));
                        continue;
                    }
                }
            }
        };
        examples.push(Example { req: idx, args, expect, line: ex.line });
    }

    let mut props = Vec::new();
    for p in spec.props {
        let Some(vars) = resolve_all(&p.vars, p.line, &mut errs) else { continue };
        let mut env: Vec<(String, Base)> = vars.iter().map(|(n, t)| (n.clone(), t.base.clone())).collect();
        match cx.infer(&p.body, &mut env, None) {
            Ok(t) if t.base == Base::Bool => props.push(Prop { vars, body: t.expr, line: p.line }),
            Ok(t) => errs.push(Diag::new(p.line, format!("a property must be true or false, but this one gives {}", t.base))),
            Err(d) => errs.push(d),
        }
    }
    for (r, (cond, body)) in reqs.iter_mut().zip(settled) {
        if let (Some(_), Some(cond)) = (&r.cond, cond) {
            r.cond = Some(cond);
        }
        if let Some(body) = body {
            r.body = body;
        }
    }

    if errs.is_empty() {
        Ok(Model { python: String::new(), terms, cases, reqs, examples, props })
    } else {
        errs.sort_by_key(|d| d.line);
        Err(errs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::num::Int;
    use crate::parse::parse_spec;

    /// The first thing the parser or the checker says against a spec, or
    /// nothing if they accept it.
    fn complaint(source: &str) -> Option<String> {
        match parse_spec(source).map_err(|d| vec![d]).and_then(|spec| check(spec, &[])) {
            Ok(_) => None,
            Err(diags) => Some(diags[0].msg.clone()),
        }
    }

    fn accepted(source: &str) {
        assert_eq!(complaint(source), None, "{source}");
    }

    /// Refused, with a message that mentions `about`.
    fn refused(source: &str, about: &str) {
        let said = complaint(source).unwrap_or_else(|| panic!("accepted, but should not be:\n{source}"));
        assert!(said.contains(about), "{source}\n  said: {said}\n  wanted something about: {about}");
    }

    fn model(source: &str) -> Model {
        let spec = parse_spec(source).unwrap_or_else(|d| panic!("{}: {source}", d.msg));
        check(spec, &[]).unwrap_or_else(|d| panic!("{}: {source}", d[0].msg))
    }

    /// The body of a spec's first definition, as the checker leaves it.
    fn body(source: &str) -> Kind {
        model(source).reqs[0].body.kind.clone()
    }

    /// A name of each type, for an expression to mention.
    const NAMES: [(&str, &str); 15] = [
        ("n", "number"),
        ("i", "integer"),
        ("k", "natural"),
        ("x", "real"),
        ("s", "i8"),
        ("l", "i32"),
        ("m", "i64"),
        ("b", "u8"),
        ("w", "u16"),
        ("q", "u64"),
        ("f", "f32"),
        ("d", "f64"),
        ("t", "text"),
        ("c", "bool"),
        ("s2", "i16"),
    ];

    /// The type the checker finds for an expression over `NAMES`, or what
    /// it says against it.
    fn kind(asked: &str) -> Result<String, String> {
        let e = crate::parse::parse_cell(asked, 1).map_err(|d| d.msg)?;
        let mut env = NAMES.iter().map(|(name, ty)| (name.to_string(), Base::from_name(ty).expect("a type"))).collect();
        type_of(&e, &mut env).map(|(base, _)| base.to_string()).map_err(|d| d.msg)
    }

    fn is(asked: &str, want: &str) {
        assert_eq!(kind(asked).as_deref(), Ok(want), "{asked}");
    }

    #[test]
    fn slice_takes_a_text_or_a_list_and_two_integers() {
        accepted("define h(t: text) -> text = slice(t, 0, 1)");
        accepted("define h(l: list of list of text) -> list of list of text = slice(l, 0, 1)");
        accepted("term Word: text, 1..3 chars\ndefine h(w: Word) -> text = slice(w, 0, 1)");
        accepted("define h(i: integer) -> list of text = slice([], 0, i)");
        // A position is an Integer of any type for one, and a Number is checked by its value.
        accepted("define h(t: text, a: u8, b: i64) -> text = slice(t, a, b)");
        accepted("define h(t: text, n: number) -> text = slice(t, 0, n)");
        accepted("define h(t: text) -> text = slice(t, 0, len(t) / 2)");
        refused("define h(i: integer) -> integer = slice(i, 0, 1)", "`slice` cannot be applied to (integer, integer, integer)");
        refused("define h(t: text) -> text = slice(t, 0)", "`slice` cannot be applied");
        refused("define h(t: text) -> text = slice(t, 0.0, 1)", "needs an Integer here but is given real");
        refused("define h(t: text, x: f32) -> text = slice(t, 0, x)", "needs an Integer here but is given f32");
        refused("define h(t: text) -> list of text = slice(t, 0, 1)", "its body gives text");
        refused("define h(l: list of integer) -> list of text = slice(l, 0, 1)", "its body gives list of integer");
        refused("define slice(t: text) -> text = t", "built-in function");
    }

    #[test]
    fn a_condition_is_a_bool_on_a_definition() {
        accepted("define h(a: integer) -> integer where a > 0 = a");
        accepted("define h() -> integer where true = 1");
        accepted("define h(a: integer) -> integer where a <= 0 or h(a - 1) >= 0 = a");
        accepted("define h(a: integer) -> integer where let c = a + 1 in c > 0 = a");
        refused("requirement h(a: integer) -> integer where a > 0 = a", "only a `define` may have a `where`");
        refused("define h(a: integer) -> integer where a + 1 = a", "the condition after `where` must be a bool, found integer");
        refused("define h(a: integer) -> integer where q > 0 = a", "unknown name `q`");
        refused("define h(a: integer) -> integer where a > 0 where a < 9 = a", "expected `=`, found `where`");
        refused("define h(a: integer) -> integer where = a", "expected a value");
        refused("define h(a: integer) -> integer = a where a > 0", "found `where`");
        refused("define h(where: integer) -> integer = where", "`where` is a reserved word");
    }

    const SHAPES: &str = "term Shape: Dot | Box(integer) | Pair(Shape, Shape)\nterm Both: Two(Shape, Shape)\nterm Mark: Flag(text, bool)\nterm Level: Height(f32)\n";

    fn shapes(definition: &str) -> String {
        format!("{SHAPES}{definition}")
    }

    #[test]
    fn patterns_may_nest_hold_literals_and_share_a_branch() {
        accepted(&shapes("define h(s: Shape) -> integer = match s | Dot -> 0 | Box(k) -> k | Pair(l, r) -> 2"));
        accepted(&shapes("define h(s: Shape) -> integer = match s | Pair(Pair(_, Dot), Box(k)) -> k | else -> 2"));
        accepted(&shapes("define h(s: Shape) -> integer = match s | Dot | Box(_) -> 1 | Pair(_, _) -> 2"));
        accepted(&shapes("define h(s: Shape) -> integer = match s | Box(0) -> 1 | Box(-1) -> 2 | Box(0) -> 3 | else -> 4"));
        accepted(&shapes("define h(m: Mark) -> integer = match m | Flag(\"a\", true) -> 1 | Flag(_, false) -> 2 | Flag(_, _) -> 3"));
        accepted(&shapes("define h(s: Shape) -> integer = match s | Box(_k) -> _k | else -> 2"));
        accepted(&shapes("define h(s: Shape) -> integer = match s | Dot -> 0 | Box(_) -> 1 | Pair(_, _) -> 2 | else -> 3"));
    }

    #[test]
    fn a_match_is_refused_for_what_its_patterns_get_wrong() {
        let refuse = |arms: &str, about: &str| refused(&shapes(&format!("define h(s: Shape) -> integer = match s {arms}")), about);
        refuse("| Pair(l, l) -> 1 | else -> 2", "`l` is named twice in one pattern");
        refuse("| Pair(l, Pair(r, l)) -> 1 | else -> 2", "`l` is named twice");
        refuse("| Dot | Box(k) -> 1 | else -> 2", "patterns that share a branch cannot name values");
        refuse("| Box(_) -> 1 | Box(0) -> 2 | else -> 3", "can never be reached");
        refuse("| Dot -> 1 | Dot -> 2 | else -> 3", "`Dot` has two branches");
        refuse("| Dot | Dot -> 1 | else -> 3", "`Dot` has two branches");
        refuse("| Dot -> 1 | Box(0) -> 2 | Pair(_, _) -> 3", "no branch for Box");
        refuse("| Dot -> 1 | Box(0) -> 2 | Pair(_, _) -> 3", "does not cover its case");
        refuse("| Dot -> 1 | Box(k) -> 2", "no branch for Pair; add one");
        refuse("| _ -> 1 | else -> 2", "a branch starts with a case of Shape");
        refuse("| t -> 1 | else -> 2", "a branch starts with a case of Shape");
        refuse("| 0 -> 1 | else -> 2", "a branch starts with a case of Shape");
        refuse("| Box(Dot) -> 1 | else -> 2", "this pattern is the case `Dot`, where the value is integer");
        refuse("| Pair(0, _) -> 1 | else -> 2", "this pattern is 0, where the value is Shape");
        refuse("| Box(\"a\") -> 1 | else -> 2", "this pattern is \"a\", where the value is integer");
        refuse("| Box(K) -> K | else -> 2", "`K` is not a case");
        refuse("| Box([]) -> 1 | else -> 2", "a pattern cannot hold a list");
        refuse("| Box(_, _) -> 1 | else -> 2", "`Box` carries 1 values but this pattern has 2");
        refuse("| Dot(_) -> 1 | else -> 2", "`Dot` carries 0 values but this pattern has 1");
        refuse("| Pair(Flag(_, _), _) -> 1 | else -> 2", "`Flag` is not a case of Shape");
        refuse("| Flag(_, _) -> 1 | else -> 2", "`Flag` is not a case of Shape");
        refuse("| else -> 1 | Dot -> 2", "expected");
        refuse("| box(k) -> 1 | else -> 2", "`box` is not a case");
        refuse("| Box(k) -> k | else -> _", "`_` stands for any value in a pattern");
        refused(&shapes("define h(v: Level) -> integer = match v | Height(1.5) -> 1 | else -> 2"), "a pattern cannot hold a Real");
        refused(&shapes("define h(i: integer) -> integer = match i | 0 -> 1 | else -> 2"), "`match` needs a value of a term with cases");
    }

    /// A written Integer stands in a pattern where the value is an Integer
    /// it could be. A Real never does, since that would be an equality.
    #[test]
    fn a_pattern_holds_an_integer_of_the_type_of_the_value() {
        let holds = |ty: &str, pattern: &str| format!("term Box: Holds({ty})\ndefine h(b: Box) -> integer = match b | Holds({pattern}) -> 1 | else -> 2");
        accepted(&holds("integer", "0"));
        accepted(&holds("integer", "99999999999999999999"));
        accepted(&holds("integer", "-99999999999999999999"));
        accepted(&holds("u8", "255"));
        accepted(&holds("i8", "-128"));
        accepted(&holds("number", "3"));
        refused(&holds("u8", "300"), "not a value of u8");
        refused(&holds("u8", "-1"), "not a value of u8");
        refused(&holds("natural", "-1"), "not a value of natural");
        refused(&holds("real", "1.5"), "a pattern cannot hold a Real");
        refused(&holds("f64", "1.5"), "a pattern cannot hold a Real");
        refused(&holds("f64", "1"), "where the value is f64");
        refused(&holds("real", "1"), "where the value is real");
        refused(&holds("text", "1"), "where the value is text");
    }

    #[test]
    fn a_let_takes_one_case_apart() {
        accepted(&shapes("define h(s: Shape) -> integer = let Box(k) = s else 1 in k"));
        accepted(&shapes("define h(s: Shape) -> integer = let Pair(Box(1), _) = s else 1 in 2"));
        accepted(&shapes("define h(b: Both) -> Shape = let Two(l, _) = b in l"));
        accepted(&shapes("define h(b: Both) -> Shape = let Two(l, _) = b else Dot in l"));
        accepted(&shapes("define h(s: Shape) -> integer = match s | Pair(l, _) -> let Box(k) = l else 1 in k | else -> 2"));
        refused(&shapes("define h(s: Shape) -> integer = let Box(k) = s in k"), "this pattern does not fit every value");
        refused(&shapes("define h(b: Both) -> integer = let Two(Dot, _) = b in 1"), "this pattern does not fit every value");
        refused(&shapes("define h(b: Both) -> Shape = let Two(l, l) = b in l"), "`l` is named twice");
        refused(&shapes("define h(s: Shape) -> integer = let t = s else 1 in 2"), "takes no `else`");
        refused(&shapes("define h(s: Shape) -> integer = let Box(k) = s else \"a\" in k"), "give different types: integer and text");
        refused(&shapes("define h(i: integer) -> integer = let Box(k) = i else 1 in k"), "this value is integer, which has no cases");
        refused(&shapes("define h(b: Both) -> integer = let Box(k) = b else 1 in k"), "`Box` is not a case of Both");
        refused(&shapes("define h(s: Shape) -> integer = let Box(k) = s else k in 1"), "unknown name `k`");
        refused("define h(i: integer) -> integer = let _ = i in 2", "`_` stands for any value in a pattern and cannot be used as a name");
        refused("define h(_: integer) -> integer = 2", "cannot be used as a name");
        refused("define _(i: integer) -> integer = 2", "cannot be used as a name");
    }

    const POINT: &str = "term Point: At(x: integer, y: integer)\n";
    const SHAPE: &str = "term Shape: Dot | Box(side: integer)\n";

    #[test]
    fn fields_are_read_and_copied_on_a_term_with_one_case() {
        let point = |rest: &str| format!("{POINT}{rest}");
        accepted(&point("define h(p: Point) -> integer = p.x + p.y"));
        accepted(&point("define h(p: Point) -> integer = p . x + p .y + p. x"));
        accepted(&point("define h(x: Point) -> integer = x.x"));
        accepted(&point("define o() -> Point = At(1, 2)\ndefine h() -> integer = o().y + At(3, 4).x + (o()).x"));
        accepted(&point("define h(p: Point) -> Point = p with y = p.x"));
        accepted(&point("define h(p: Point) -> Point = p with y = p.x, x = 2"));
        accepted(&point("define h(p: Point, l: list of Point) -> list of Point = [p with x = 1, p] ++ l"));
        accepted(&point("define h(p: Point) -> integer = -p.x"));
        accepted(&point("term Line: Through(from: Point, to: Point)\ndefine h(l: Line) -> integer = (l with from = l.to with x = 0, y = 1).from.y"));
        accepted("term Digit: integer, 0..9\nterm Code: Key(d: Digit)\ndefine h(k: Code) -> Code = k with d = 12");
        accepted(&format!("{SHAPE}define h(s: Shape) -> integer = match s | Dot -> 0 | Box(n) -> n"));
        refused(&point("define h(p: Point) -> integer = p.z"), "`At` has no field `z`; its fields are x, y");
        refused(&point("term Size: Wide(w: integer)\ndefine h(p: Point) -> integer = p.w"), "`At` has no field `w`");
        refused("term Point: At(integer, integer)\ndefine h(p: Point) -> integer = p.x", "the values of `At` are not named");
        refused(&format!("{SHAPE}define h(s: Shape) -> integer = s.side"), "Shape has 2 cases, so take the value apart with `match`");
        refused(&format!("{SHAPE}define h(s: Shape) -> Shape = s with side = 1"), "Shape has 2 cases");
        refused(&point("define h(i: integer) -> integer = i.x"), "integer has no fields");
        refused(&point("define h(i: integer) -> integer = 1.x"), "integer has no fields");
        refused(&point("define h(l: list of Point) -> integer = l.x"), "list of Point has no fields");
        refused(&point("define h(p: Point) -> integer = p.0"), "expected a field name after `.`");
        refused("term Point: At(x: integer, integer)", "must name all of its values or none");
        refused("term Point: At(integer, y: integer)", "must name all of its values or none");
        refused("term Point: At(x: integer, x: integer)", "two fields called `x`");
        refused("term Point: At(if: integer, y: integer)", "`if` is a reserved word");
        refused(&point("define h(p: Point) -> Point = p with z = 1"), "`At` has no field `z`");
        refused(&point("define h(p: Point) -> Point = p with x = 1, x = 2"), "field `x` is given twice");
        refused(&point("define h(p: Point) -> Point = p with x = true"), "field `x` of `At` is integer but is given bool");
        refused(&point("define h(p: Point) -> Point = p with"), "expected a field name after `with`");
        refused(&point("define h(i: integer) -> integer = i with x = 1"), "integer has no fields");
        refused(&point("define h() -> Point = At(x: 1, y: 2)"), "given by position, not by field name");
        refused(&point("define h(p: Point) -> integer = match p | At(x: v, y: w) -> v"), "taken apart by position, not by field name");
        refused(&point("define h(with: integer) -> integer = with"), "`with` is a reserved word");
    }

    /// A value handed to a case or put in a field is used as the type of
    /// that field, as an argument is.
    #[test]
    fn a_field_takes_a_number_as_its_own_type() {
        accepted("term Level: Height(f32)\ndefine h() -> Level = Height(0.1)");
        accepted("term Level: Height(u8)\ndefine h() -> Level = Height(255)");
        accepted("term Level: Height(real)\ndefine h(n: integer) -> Level = Height(n)");
        accepted("term Level: Height(h: u8)\ndefine g(l: Level) -> Level = l with h = 7");
        refused("term Level: Height(u8)\ndefine h() -> Level = Height(256)", "value 1 of `Height` is u8 but is given integer");
        refused("term Level: Height(u8)\ndefine h(n: integer) -> Level = Height(n)", "going to a sized type is written");
        refused("term Level: Height(h: u8)\ndefine g(l: Level) -> Level = l with h = 300", "field `h` of `Height` is u8 but is given integer");
        refused("term Level: Height(integer)\ndefine h(x: real) -> Level = Height(x)", "floor, ceil, trunc or round");
    }

    #[test]
    fn the_bits_of_a_sized_real_go_to_and_from_an_integer() {
        accepted("define h(n: integer) -> f32 = f32_from_bits(n)");
        accepted("define h(n: integer) -> f64 = f64_from_bits(n)");
        accepted("define h(x: f32) -> f32 = f32_from_bits(bits(x) + 1)");
        accepted("term Force: f32, 0.0..9.0\ndefine h(x: Force) -> integer = bits(x)");
        accepted("define h(x: f64) -> natural = bits(x)");
        accepted("define h(x: f32) -> integer = bits(f64(x))");
        accepted("define h() -> integer = bits(f32(1.5))");
        // The bits are an Integer of any type for one, and a Number is checked by its value.
        accepted("define h(n: u32) -> f32 = f32_from_bits(n)");
        accepted("define h(n: number) -> f64 = f64_from_bits(n)");
        accepted("define h() -> f32 = f32_from_bits(1065353216)");
        refused("define h(x: f32) -> f32 = f32_from_bits(x)", "needs an Integer here but is given f32");
        refused("define h() -> f32 = f32_from_bits(1.0)", "needs an Integer here but is given real");
        refused("define h(x: real) -> f32 = f32_from_bits(x)", "needs an Integer here but is given real");
        refused("define h(t: text) -> f64 = f64_from_bits(t)", "`f64_from_bits` cannot be applied to (text)");
        refused("define h(n: integer) -> f32 = f32_from_bits(n, n)", "`f32_from_bits` cannot be applied to (integer, integer)");
        // Only a sized type has bits to give.
        refused("define h(n: integer) -> integer = bits(n)", "`bits` takes an f32 or an f64 but is given integer");
        refused("define h(x: real) -> integer = bits(x)", "is given real, which states no precision");
        refused("define h(x: number) -> integer = bits(x)", "is given number");
        refused("define h() -> integer = bits(1.5)", "is given real");
        refused("define h(t: text) -> integer = bits(t)", "`bits` cannot be applied to (text)");
        refused("define h(x: f32) -> f32 = bits(x)", "its body gives integer");
        refused("define f32_from_bits(n: integer) -> integer = n", "built-in function");
        refused("define f64_from_bits(n: integer) -> integer = n", "built-in function");
        refused("define bits(x: f32) -> integer = 0", "built-in function");
    }

    #[test]
    fn an_integer_is_of_any_size_and_meets_the_other_types() {
        accepted("define h(a: integer, b: integer) -> integer = a + b - a * b quot a rem b");
        accepted("define h(a: integer, b: integer) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b");
        accepted("define h(a: integer) -> integer = -a");
        accepted("define h(i: i64, t: text) -> integer = i * integer(t)");
        accepted("define h(a: integer) -> i64 = if -9223372036854775808 <= a and a <= 9223372036854775807 then i64(a) else 0");
        accepted("define h(a: integer, b: integer) -> text = text(abs(min(a, max(a, b))))");
        accepted("term Count: integer\nterm Dozen: integer, 0..12\nrequirement h(c: Count, d: Dozen) -> integer = c + d");
        accepted("term Low: integer, -5..-1\ndefine h(l: list of Low) -> integer = at(l, 0)");
        accepted("term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(n) -> n");
        accepted("term Box: Holds(integer)\ndefine h(b: Box) -> integer = match b | Holds(0) -> 1 | else -> 2");
        // An Integer works with any other Integer, sized or written, and the answer is an Integer.
        accepted("define h(a: integer, i: i64) -> integer = a + i");
        accepted("define h(a: integer) -> integer = a + 1");
        accepted("define h() -> integer = 1");
        accepted("define h() -> integer = 340282366920938463463374607431768211456");
        accepted("define h(a: integer) -> bool = a < 0");
        accepted("define h(a: integer, i: i64) -> bool = a == i");
        accepted("define h(a: integer, i: i64) -> integer = min(a, i)");
        accepted("define h(a: integer) -> f32 = f32(a)");
        accepted("define h(a: integer) -> f64 = f64(a)");
        accepted("term Count: integer, 0..99999999999999999999");
        refused("define h(a: integer, i: i64) -> i64 = a + i", "declared to give i64 but its body gives integer");
        refused("define h(a: integer) -> i64 = a", "going to a sized type is written, as i64(...)");
        // With a Real it gives a Real, which is no sized type until it is written as one.
        accepted("define h(a: integer, x: f32) -> real = a * x");
        refused("define h(a: integer, x: f32) -> f32 = a * x", "its body gives real");
        refused("define h(a: integer, i: integer) -> integer = a % i", "`%`");
        refused("define h(a: integer) -> integer = len(a)", "`len` cannot be applied to (integer)");
        refused("term Count: integer, 0.0..9.0", "not a value of integer");
        refused("term Count: integer, 9..0", "is empty");
    }

    #[test]
    fn an_f64_keeps_its_precision_and_meets_the_other_types() {
        accepted("define h(a: f64, b: f64) -> f64 = a + b - a * b / a");
        accepted("define h(a: f64, b: f64) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b");
        accepted("define h(a: f64) -> f64 = -a");
        accepted("define h(i: i64, x: f32) -> f64 = f64(i) + f64(x) + f64(1.5) + f64(2)");
        accepted("define h(a: f64) -> f32 = if abs(a) < 340282356779733661637539395458142568448 then f32(a) else 0.0");
        accepted("define h(i: i64, t: text) -> f32 = if len(t) > 0 then f32(t) else f32(i)");
        accepted("define h(a: f64, b: f64) -> f64 = abs(min(a, max(a, sqrt(b))))");
        accepted("define h(a: f64) -> integer = floor(a) + ceil(a) + trunc(a) + round(a)");
        accepted("define h(x: f32) -> integer = floor(x) + ceil(x) + trunc(x) + round(x)");
        accepted("term Ratio: f64\nterm Share: f64, 0.0..1.0\nrequirement h(r: Ratio, s: Share) -> f64 = r * s");
        accepted("define h(l: list of f64) -> f64 = at(l, 0) + at([f64(1)], 0)");
        accepted("term Box: Holds(f64)\ndefine h(b: Box) -> f64 = match b | Holds(d) -> d");
        // A written number beside an f64 is one, and an f32 moves up to it.
        accepted("define h(a: f64, x: f32) -> f64 = a + x");
        accepted("define h(a: f64) -> f64 = a + 1.5");
        accepted("define h() -> f64 = 1.5");
        accepted("define h(a: f64) -> bool = a < 0.0");
        accepted("define h(a: f64, x: f32) -> bool = a == x");
        accepted("define h(a: f64, x: f32) -> f64 = min(a, x)");
        accepted("define h(a: f64) -> f64 = f64(a)");
        accepted("define h(t: text) -> f64 = f64(t)");
        accepted("define h(a: f64) -> text = text(a)");
        accepted("term Ratio: f64, 0..1");
        // With an Integer it is a plain Real.
        accepted("define h(a: f64, i: i64) -> real = a + i");
        refused("define h(a: f64, i: i64) -> f64 = a + i", "declared to give f64 but its body gives real");
        refused("define h(a: f64, b: integer) -> f64 = a + b", "its body gives real");
        refused("define h(a: f64) -> f32 = a", "declared to give f32 but its body gives f64");
        refused("define h(a: f64, b: f64) -> f64 = a mod b", "`mod` takes Integers only, found f64 and f64");
        refused("define h(i: i64) -> f64 = f64(i, i)", "`f64` takes one value but is given 2");
        refused("term Ratio: f64, 1.0..0.5", "is empty");
    }

    #[test]
    fn an_example_is_given_values_of_the_types_it_is_for() {
        accepted("requirement h(a: integer) -> integer = a\nexample h(7) = integer(\"7\")");
        accepted("requirement h(a: f64) -> f64 = a\nexample h(1.5) = 1.5");
        accepted("requirement h(a: f32) -> f32 = a\nexample h(4) = 4");
        accepted("requirement h(a: u8) -> u8 = a\nexample h(255) = 255");
        accepted("requirement h(a: real) -> real = a\nexample h(1) = 1");
        accepted("requirement h(a: integer) -> integer = a\nexample h(99999999999999999999) = 99999999999999999999");
        // An Integer the type cannot hold is an argument to be rejected.
        accepted("requirement h(a: u8) -> u8 = a\nexample h(300) is rejected");
        accepted("requirement h(a: natural) -> natural = a\nexample h(-1) is rejected");
        refused("requirement h(a: u8) -> u8 = a\nexample h(1) = 300", "`h` gives u8 but the example expects integer");
        refused("requirement h(a: integer) -> integer = a\nexample h(1.5) = 1", "`a` is integer but the example gives real");
        refused("requirement h(a: integer) -> integer = a\nexample h(1) = 1.0", "`h` gives integer but the example expects real");
        refused("requirement h(a: f32) -> f32 = a\nexample h(16777217) = 1", "`a` is f32 but the example gives integer");
    }

    /// Hover and the outline show a term as it would be written.
    #[test]
    fn a_term_for_a_number_is_written_back_with_its_ends_and_its_tolerance() {
        let source = "term Dozen: integer, 0..12\nterm Share: f64, 0.0..1.5\nterm Count: integer\nterm Level: u8, 0..200\n\
                      term Far: integer, 0..99999999999999999999\nterm Yards: real, 0.0..200.0, within 0.01\nterm Part: number, within 10%";
        let written: Vec<String> = model(source).terms.iter().map(|t| t.declaration()).collect();
        assert_eq!(
            written,
            [
                "term Dozen: integer, 0..12",
                "term Share: f64, 0.0..1.5",
                "term Count: integer",
                "term Level: u8, 0..200",
                "term Far: integer, 0..99999999999999999999",
                "term Yards: real, 0.0..200.0, within 0.01",
                "term Part: number, within 10%",
            ]
        );
    }

    /// Hover and the outline show a term as it would be written.
    #[test]
    fn a_term_is_written_back_with_its_field_names() {
        let model = model("term State: Reading(words: list of text, line: integer) | Done");
        assert_eq!(model.terms[0].declaration(), "term State: Reading(words: list of text, line: integer) | Done");
    }

    // ---- the number model

    #[test]
    fn the_fourteen_names_are_the_types_and_the_older_ones_are_not() {
        accepted("define h(a: number, b: integer, c: natural, d: real) -> number = a + b + c + d");
        accepted("define h(a: i8, b: i16, c: i32, d: i64) -> i64 = a + b + c + d");
        accepted("define h(a: u8, b: u16, c: u32, d: u64) -> u64 = a + b + c + d");
        accepted("define h(a: f32, b: f64) -> f64 = a * b");
        for old in ["int", "big", "bigint"] {
            refused(&format!("define h(a: {old}) -> {old} = a"), "`integer`");
            refused(&format!("term Count: {old}, 0..9"), "must be a number");
        }
        refused("define h(a: float) -> real = a", "`real`");
        refused("define h(a: double) -> real = a", "`f64`");
    }

    /// The end of a range is a written number the type could take on.
    #[test]
    fn a_range_ends_at_numbers_of_its_type() {
        accepted("term Index: integer, 0..90\ndefine h(i: Index) -> integer = i + 1");
        accepted("term Count: natural, 1..12\ndefine h(c: Count) -> natural = c * 2");
        accepted("term Pixels: real, -4096..4096\ndefine h(p: Pixels) -> real = p * p");
        accepted("term Share: real, 0.0..1.5");
        accepted("term Level: u8, 0..200\ndefine h(l: Level) -> u8 = l");
        accepted("term Whole: u8, 0..255");
        accepted("term Force: f32, 0..4.5\ndefine h(x: Force) -> f32 = x");
        accepted("term Low: i8, -128..-1");
        refused("term Level: u8, 0..300", "ends at 300, which is not a value of u8");
        refused("term Level: u8, -1..5", "ends at -1");
        refused("term Count: natural, -1..5", "not a value of natural");
        refused("term Index: integer, 0.5..2", "ends at 0.5");
        refused("term Low: i8, -129..0", "not a value of i8");
        refused("term Flag: bool, 0..1", "cannot have a range");
        refused("term Word: text, -1..3 chars", "Integers from zero up");
        refused("term Word: text, 1.5..3 chars", "Integers from zero up");
        refused("term Share: real, 2..1", "is empty");
        // The ends of a term are held as values of its type.
        let model = model("term Force: f32, 0..0.1\nterm Far: integer, 0..18446744073709551616");
        assert!(model.terms[0].lo.as_ref().is_some_and(|v| v.same(&Value::F32(0.0))));
        assert!(model.terms[0].hi.as_ref().is_some_and(|v| v.same(&Value::F32(0.1))));
        assert!(model.terms[1].hi.as_ref().is_some_and(|v| v.same(&Value::Int(Int::Small(1).shifted(64)))));
    }

    #[test]
    fn a_written_number_takes_on_the_sized_type_it_meets() {
        is("f + 0.1", "f32");
        is("0.1 + f", "f32");
        is("f + 4", "f32");
        is("d * 1.5", "f64");
        is("b + 55", "u8");
        is("s + -5", "i8");
        is("-(-5) + s", "i8");
        is("m * 2", "i64");
        // One that cannot take the type on stays what it was written as,
        // and the two types meet as any two do.
        is("b + 300", "integer");
        is("b + -5", "integer");
        is("k + -5", "integer");
        is("f + 16777217", "real");
        is("d + 9007199254740993", "real");
        is("l * 1.5", "real");
        // Alone it is a plain Integer or a plain Real.
        is("7", "integer");
        is("-7", "integer");
        is("7.0", "real");
        is("1.5 * 2", "real");
        is("340282366920938463463374607431768211456", "integer");
        is("min(f, 0.5)", "f32");
        is("max(200, b)", "u8");
        is("[b, 7]", "list of u8");
        is("[b, 300]", "list of integer");
        is("[1, 2.5]", "list of real");
        is("if c then f else 0.1", "f32");
        is("if c then 1 else b", "u8");
        assert!(kind("f <= 4").is_ok() && kind("f == 0.1").is_ok());
    }

    /// Where a type is needed, a written number is one of it or the checker
    /// refuses: there is no meeting to fall back on.
    #[test]
    fn a_written_number_given_as_a_sized_type_must_be_one() {
        accepted("define h() -> u8 = 200");
        accepted("define h() -> f32 = 0.1");
        accepted("define h() -> f32 = 4");
        accepted("define h() -> f64 = 16777217");
        accepted("define h() -> i8 = -128");
        accepted("define h(x: f32) -> f32 = x + 0.1");
        accepted("define h(x: u8) -> u8 = x + 55");
        accepted("define h(x: u8) -> integer = x + 300");
        accepted("define h(c: bool) -> f32 = if c then 0.1 else 2");
        accepted("define h() -> list of u8 = [1, 2, 255]");
        accepted("define g(a: u8) -> u8 = a\ndefine h() -> u8 = g(200)");
        refused("define h() -> u8 = 300", "declared to give u8 but its body gives integer");
        refused("define h() -> u8 = -1", "its body gives integer");
        refused("define h() -> i32 = 1.5", "its body gives real");
        refused("define h() -> f32 = 16777217", "its body gives integer");
        refused("define h() -> f64 = 9007199254740993", "its body gives integer");
        refused("define h(x: u8) -> u8 = x + 300", "its body gives integer");
        refused("define h() -> list of u8 = [1, 256]", "its body gives list of integer");
        refused("define g(a: u8) -> u8 = a\ndefine h() -> u8 = g(300)", "`g` needs u8 for `a` but is given integer");
        // Only a number written there takes the type on: a name for one does not.
        refused("define h() -> u8 = let k = 5 in k", "going to a sized type is written");
        // Handed to the name of the type it is a matter for the value, and so a fault.
        accepted("define h() -> u8 = u8(300)");
    }

    /// The checker leaves each written number as the value of the type it
    /// met, made in one rounding from its digits.
    #[test]
    fn a_written_number_is_left_as_the_value_of_the_type_it_met() {
        let midway = "1.0000000596046447753906251";
        let left = |source: &str| match body(source) {
            Kind::Lit(v) => v,
            other => panic!("{source} leaves {other:?}"),
        };
        assert!(left(&format!("define h() -> f32 = {midway}")).same(&Value::F32(f32::from_bits(1065353217))));
        assert!(left(&format!("define h() -> f64 = {midway}")).same(&Value::F64(1.0 + 1.0 / 16777216.0)));
        assert!(left(&format!("define h() -> real = {midway}")).same(&Value::Real(1.0 + 1.0 / 16777216.0)));
        assert!(left("define h() -> f32 = 0.1").same(&Value::F32(0.1)));
        assert!(left("define h() -> real = 0.1").same(&Value::Real(0.1)));
        assert!(left("define h() -> u8 = 200").same(&Value::int(200)));
        assert!(left("define h() -> f32 = 4").same(&Value::F32(4.0)));
        assert!(left("define h() -> real = 5").same(&Value::Real(5.0)));
        assert!(left("define h() -> number = 5").same(&Value::int(5)));
        assert!(left("define h() -> f64 = -0.0").same(&Value::F64(-0.0)));
        assert!(left("define h() -> integer = -(-5)").same(&Value::int(5)));
        // Beside an f32 it is made straight from the digits too.
        let Kind::Bin(Op::Add, _, right) = body(&format!("define h(x: f32) -> f32 = x + {midway}")) else { panic!("not a sum") };
        assert!(matches!(right.kind, Kind::Lit(v) if v.same(&Value::F32(f32::from_bits(1065353217)))));
    }

    #[test]
    fn two_types_meet_at_the_nearest_type_above_both() {
        is("l + m", "i64");
        is("s * s2", "i16");
        is("b + w", "u16");
        is("w + q", "u64");
        is("f * d", "f64");
        is("d - f", "f64");
        is("m + q", "integer");
        is("b + s", "integer");
        is("m + i", "integer");
        is("b + k", "natural");
        is("k * i", "integer");
        is("f * i", "real");
        is("f + x", "real");
        is("d + x", "real");
        is("d * m", "real");
        is("x + k", "real");
        is("n + b", "number");
        is("n * x", "number");
        is("n - f", "number");
        // A Natural less a Natural may be below zero, and a sized type stays itself.
        is("k - k", "integer");
        is("b - b", "u8");
        is("k + k", "natural");
        is("-k", "integer");
        is("-b", "u8");
        is("-f", "f32");
        is("min(b, s)", "integer");
        is("max(f, d)", "f64");
        is("abs(s)", "i8");
        is("abs(x)", "real");
        is("if c then b else m", "integer");
        is("if c then f else d", "f64");
        is("[b, w, q]", "list of u64");
        is("[f, i]", "list of real");
        assert!(kind("b + t").is_err_and(|said| said.contains("`+` cannot combine u8 and text") && said.contains("text(...)")));
        assert!(kind("c * 2").is_err_and(|said| said.contains("cannot combine bool and integer")));
        assert!(kind("[b, t]").is_err_and(|said| said.contains("every item of a list must be the same type")));
    }

    #[test]
    fn division_gives_a_number_and_the_words_stay_among_integers() {
        is("i / i", "number");
        is("b / b", "number");
        is("m / q", "number");
        is("6 / 2", "number");
        is("x / i", "real");
        is("6.0 / 2", "real");
        is("f / f", "f32");
        is("f / d", "f64");
        is("n / n", "number");
        for word in ["div", "mod", "quot", "rem"] {
            is(&format!("i {word} i"), "integer");
            is(&format!("b {word} 2"), "u8");
            is(&format!("s {word} s2"), "i16");
            is(&format!("b {word} s"), "integer");
            is(&format!("k {word} k"), "natural");
            is(&format!("n {word} n"), "number");
            for reals in ["x {} x", "f {} f", "d {} 2", "i {} x", "i {} 2.5", "7.0 {} 2", "f {} i"] {
                let asked = reals.replace("{}", word);
                assert!(kind(&asked).is_err_and(|said| said.contains("takes Integers only") && said.contains(word)), "{asked}");
            }
        }
        // The words bind as `*` does.
        accepted("define h(a: integer, b: integer) -> integer = a + b div 2 * 3 mod 5");
        accepted("define h(a: integer, b: integer) -> integer = a div b + a mod b + a quot b + a rem b");
        // A quotient is an Integer only by its value, and never a sized one unwritten.
        accepted("define h(a: integer, b: integer) -> number = a / b");
        accepted("define h(a: integer, b: integer) -> integer = a / b");
        accepted("define h(a: integer, b: integer) -> real = a / b");
        accepted("define h(l: list of integer, n: natural) -> integer = at(l, n / 2)");
        accepted("define h(low: integer, high: integer) -> integer = floor((low + high) / 2)");
        refused("define h(a: u8, b: u8) -> u8 = a / b", "its body gives number");
        accepted("define h(a: u8, b: u8) -> u8 = u8(a / b)");
        refused("define h(a: integer, b: integer) -> integer = a % b", "`%`");
    }

    #[test]
    fn the_rounding_words_and_the_functions_give_integers() {
        for word in ["floor", "ceil", "trunc", "round"] {
            for of in ["x", "f", "d", "i", "b", "n", "2.5", "i / 2"] {
                is(&format!("{word}({of})"), "integer");
            }
            assert!(kind(&format!("{word}(t)")).is_err_and(|said| said.contains("cannot be applied to (text)")));
            assert!(kind(&format!("{word}(x, x)")).is_err());
        }
        is("len(t)", "integer");
        is("code(t)", "integer");
        is("bits(f)", "integer");
        is("bits(d)", "integer");
        is("sqrt(2)", "real");
        is("sqrt(x)", "real");
        is("sqrt(f)", "f32");
        is("sqrt(d)", "f64");
        is("sqrt(b)", "real");
        is("text(1.5)", "text");
        is("text(n)", "text");
        is("char(b)", "text");
        is("char_at(t, n)", "text");
        assert!(kind("char(x)").is_err_and(|said| said.contains("needs an Integer")));
        assert!(kind("at([1, 2], x)").is_err_and(|said| said.contains("needs an Integer")));
        // A rounded Real is an Integer, to be written as a sized type like any other.
        refused("define h(x: real) -> u8 = round(x)", "going to a sized type is written");
        accepted("define h(x: real) -> u8 = u8(round(x))");
        accepted("define h(x: real) -> natural = round(x)");
    }

    #[test]
    fn equality_is_refused_beside_a_plain_real() {
        for sign in ["==", "!="] {
            for sides in ["x {} x", "x {} i", "i {} x", "x {} d", "f {} x", "i {} 3.0", "x {} 3", "1.5 {} 1.5", "3 {} 3.0", "f * i {} f", "sqrt(x) * sqrt(x) {} x", "i / 2.0 {} i"] {
                let asked = sides.replace("{}", sign);
                assert!(kind(&asked).is_err_and(|said| said.contains("within") && said.contains(sign)), "{asked}");
            }
            for sides in ["i {} i", "i {} b", "s {} q", "f {} f", "f {} d", "d {} i", "f {} 0.1", "f {} 4", "d {} 0.5", "n {} 3", "n {} n", "n {} b", "i / i {} 3", "b {} 300", "t {} t", "c {} c"] {
                let asked = sides.replace("{}", sign);
                assert_eq!(kind(&asked).as_deref(), Ok("bool"), "{asked}");
            }
        }
        // The order of any two numbers may be asked.
        for sign in ["<", "<=", ">", ">="] {
            for sides in ["x {} x", "i {} x", "x {} 3", "f {} d", "n {} x", "b {} q", "1.5 {} 2"] {
                let asked = sides.replace("{}", sign);
                assert_eq!(kind(&asked).as_deref(), Ok("bool"), "{asked}");
            }
            assert!(kind(&format!("t {sign} t")).is_err_and(|said| said.contains("cannot combine text and text")));
            assert!(kind(&format!("i {sign} t")).is_err());
        }
        assert!(kind("i == t").is_err_and(|said| said.contains("cannot combine integer and text")));
        // A tolerance on its term does not let a Real be asked for equality.
        refused("term T: real, within 0.01\ndefine h(a: T, b: T) -> bool = a == b", "within");
    }

    #[test]
    fn a_number_moves_up_by_itself_and_down_only_among_the_plain_types() {
        let given = |from: &str, to: &str| format!("define h(a: {from}) -> {to} = a");
        for (from, to) in [
            ("u8", "u16"), ("u8", "u64"), ("u8", "natural"), ("u8", "integer"), ("u8", "number"), ("u8", "real"),
            ("i8", "i64"), ("i32", "integer"), ("i64", "number"), ("natural", "integer"), ("natural", "number"),
            ("integer", "number"), ("integer", "real"), ("real", "number"), ("f32", "f64"), ("f32", "real"),
            ("f32", "number"), ("f64", "real"), ("f64", "number"),
        ] {
            accepted(&given(from, to));
        }
        // Down among the plain types is left to the value.
        for (from, to) in [("number", "integer"), ("number", "natural"), ("integer", "natural"), ("i8", "natural"), ("i64", "natural"), ("number", "real")] {
            accepted(&given(from, to));
        }
        accepted("define h() -> natural = -1");
        accepted("define h(a: natural, b: natural) -> natural = a - b");
        // To a sized type is written.
        for (from, to) in [
            ("i64", "i32"), ("integer", "i64"), ("integer", "u8"), ("natural", "u64"), ("number", "u8"), ("u16", "u8"),
            ("u8", "i16"), ("u8", "i8"), ("i8", "u8"), ("f64", "f32"), ("real", "f64"), ("real", "f32"),
            ("number", "f64"), ("integer", "f32"),
        ] {
            refused(&given(from, to), &format!("going to a sized type is written, as {to}(...)"));
            accepted(&format!("define h(a: {from}) -> {to} = {to}(a)"));
        }
        refused("define h(a: i64, b: u64) -> i64 = a + b", "its body gives integer");
        refused("define h(speed: f32, count: integer) -> f32 = speed * count", "its body gives real");
        accepted("define h(speed: f32, count: integer) -> f32 = f32(speed * count)");
        // A Real is never used as an Integer: a rounding word says which is meant.
        for (from, to) in [("real", "integer"), ("f32", "integer"), ("f64", "natural"), ("real", "u8"), ("f32", "i64")] {
            refused(&given(from, to), "floor, ceil, trunc or round");
        }
        refused("define h() -> integer = 7.0", "floor, ceil, trunc or round");
        refused("define h(l: list of integer, x: real) -> integer = at(l, x)", "needs an Integer here but is given real");
        // The same holds of an argument.
        accepted("define g(a: integer) -> integer = a\ndefine h(b: u8, n: number) -> integer = g(b) + g(n)");
        refused("define g(a: u8) -> u8 = a\ndefine h(i: integer) -> u8 = g(i)", "`g` needs u8 for `a` but is given integer");
        refused("define g(a: integer) -> integer = a\ndefine h(x: real) -> integer = g(x)", "`g` needs integer for `a` but is given real");
    }

    /// What is done to a value on the way is left in the body, and nothing
    /// is where nothing needs doing.
    #[test]
    fn a_move_that_does_something_is_left_in_the_body() {
        assert!(matches!(body("define h(a: u8) -> integer = a"), Kind::Var(_)));
        assert!(matches!(body("define h(a: u8) -> u64 = a"), Kind::Var(_)));
        assert!(matches!(body("define h(a: real) -> number = a"), Kind::Var(_)));
        assert!(matches!(body("define h(a: number) -> integer = a"), Kind::Conv(Conv::Integer, _)));
        assert!(matches!(body("define h(a: integer) -> natural = a"), Kind::Conv(Conv::Natural, _)));
        assert!(matches!(body("define h(a: integer) -> real = a"), Kind::Conv(Conv::Real, _)));
        assert!(matches!(body("define h(a: f32) -> real = a"), Kind::Conv(Conv::Real, _)));
        assert!(matches!(body("define h(a: f32) -> f64 = a"), Kind::Conv(Conv::F64, _)));
        assert!(matches!(body("define h(a: f32) -> number = a"), Kind::Conv(Conv::Number, _)));
        assert!(matches!(body("define h() -> natural = -1"), Kind::Conv(Conv::Natural, _)));
        // In a sized type for an Integer the answer must still fit.
        assert!(matches!(body("define h(a: u8, b: u8) -> u8 = a + b"), Kind::Conv(Conv::Fit(Num::U8), _)));
        assert!(matches!(body("define h(a: i8, b: i16) -> i16 = a * b"), Kind::Conv(Conv::Fit(Num::I16), _)));
        assert!(matches!(body("define h(a: i8) -> i8 = -a"), Kind::Conv(Conv::Fit(Num::I8), _)));
        assert!(matches!(body("define h(a: i8) -> i8 = abs(a)"), Kind::Conv(Conv::Fit(Num::I8), _)));
        assert!(matches!(body("define h(a: i8, b: i8) -> i8 = a div b"), Kind::Conv(Conv::Fit(Num::I8), _)));
        assert!(matches!(body("define h(a: integer, b: integer) -> integer = a + b"), Kind::Bin(Op::Add, _, _)));
        assert!(matches!(body("define h(a: f32, b: f32) -> f32 = a + b"), Kind::Bin(Op::Add, _, _)));
        assert!(matches!(body("define h(a: u8, b: u8) -> number = a / b"), Kind::Bin(Op::Div, _, _)));
    }

    #[test]
    fn the_name_of_a_type_takes_a_number_to_it_or_reads_a_text() {
        for sized in ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"] {
            for of in ["i", "n", "b", "m", "k", "200", "300", "round(x)", "i / 2"] {
                is(&format!("{sized}({of})"), sized);
            }
            for of in ["x", "f", "d", "2.5", "i * 1.5"] {
                let asked = format!("{sized}({of})");
                assert!(kind(&asked).is_err_and(|said| said.contains("takes an Integer") && said.contains("floor, ceil, trunc or round")), "{asked}");
            }
            assert!(kind(&format!("{sized}(t)")).is_err_and(|said| said.contains("does not read a text")));
            assert!(kind(&format!("{sized}(c)")).is_err());
            assert!(kind(&format!("{sized}(i, i)")).is_err_and(|said| said.contains("takes one value")));
        }
        for sized in ["f32", "f64"] {
            for of in ["i", "n", "x", "f", "d", "b", "0.1", "16777217", "t", "\"1.5\""] {
                is(&format!("{sized}({of})"), sized);
            }
            assert!(kind(&format!("{sized}(c)")).is_err());
        }
        // The plain names read a text and are not written over a number.
        is("integer(t)", "integer");
        is("real(t)", "real");
        is("integer(\"12\") + 1", "integer");
        for of in ["i", "n", "x", "b", "7", "7.5"] {
            assert!(kind(&format!("integer({of})")).is_err_and(|said| said.contains("reads a text")), "integer({of})");
            assert!(kind(&format!("real({of})")).is_err_and(|said| said.contains("reads a text")), "real({of})");
        }
        for plain in ["number", "natural"] {
            for of in ["i", "x", "t", "7"] {
                assert!(kind(&format!("{plain}({of})")).is_err_and(|said| said.contains("is not written over a value")), "{plain}({of})");
            }
        }
        assert!(kind("integer(x)").is_err_and(|said| said.contains("floor, ceil, trunc or round")));
    }

    #[test]
    fn text_takes_one_number_of_any_type() {
        for of in ["i", "b", "x", "f", "d", "n", "7", "1.5", "i / 2"] {
            is(&format!("text({of})"), "text");
        }
        for (of, given) in [("t", "(text)"), ("c", "(bool)"), ("[1]", "(list of integer)"), ("i, i", "(integer, integer)")] {
            assert!(kind(&format!("text({of})")).is_err_and(|said| said.contains("`text` cannot be applied to") && said.contains(given)), "text({of})");
        }
        refused("define h(n: integer) -> text = \"n\" ++ n", "make a number a text with text(...)");
        refused("define h(n: integer) -> text = n", "make the number a text with text(...)");
        refused("define h(t: text) -> integer = t", "read the text with integer(...)");
        refused("define h(t: text) -> f32 = t", "read the text with f32(...)");
    }

    /// The names of the types and the words for division and closeness
    /// cannot be the name of anything.
    #[test]
    fn the_type_names_and_the_words_are_refused_as_names() {
        let types = crate::num::NUMS.map(|(name, _)| name);
        for word in types.into_iter().chain(["div", "mod", "quot", "rem", "within"]) {
            let about = "cannot be used as a name";
            refused(&format!("define h({word}: integer) -> integer = 1"), about);
            refused(&format!("define {word}(a: integer) -> integer = a"), about);
            refused(&format!("requirement {word}(a: integer) -> integer = a"), about);
            refused(&format!("term {word}: integer, 0..9"), about);
            refused(&format!("term Point: At({word}: integer)"), about);
            refused(&format!("define h() -> integer = let {word} = 1 in 2"), about);
            refused(&format!("property for all {word}: integer: true"), about);
            refused(&format!("define h(a: integer) -> integer = a\nexample {word}(1) = 1"), about);
        }
        refused("define h(real: integer) -> integer = real", "`real` is the name of a type");
        refused("define h(div: integer) -> integer = div", "`div` is a reserved word");
        // A type is still called, and a word still divides.
        accepted("define h(a: integer) -> u8 = u8(a mod 256)");
        // Other words that look like types are only names.
        accepted("define h(int: integer, big: integer, float: real) -> real = int + big + float");
        accepted("term big: integer, 0..9\ndefine h(a: big) -> integer = a");
    }

    #[test]
    fn the_older_names_are_free_and_the_new_ones_are_taken() {
        for old in ["to_text", "to_f32", "f32_of", "fits_f32", "to_f64", "to_big", "big_of", "to_int", "fits_int", "bits_of"] {
            refused(&format!("define h(n: integer) -> integer = {old}(n)"), &format!("`{old}` is not a requirement or a built-in function"));
            accepted(&format!("define {old}(n: integer) -> integer = n + 1\ndefine h(n: integer) -> integer = {old}(n)"));
        }
        accepted("define to_text(n: integer) -> text = text(n)");
        accepted("define fits_int(n: integer) -> bool = -9223372036854775808 <= n and n <= 9223372036854775807");
        for taken in BUILTINS {
            refused(&format!("define {taken}(n: integer) -> integer = n"), "is a built-in function and cannot be redefined");
            refused(&format!("requirement {taken}(n: integer) -> integer = n"), "is a built-in function and cannot be redefined");
        }
        for taken in ["text", "bits", "round", "floor", "f32_from_bits", "f64_from_bits", "sqrt", "abs"] {
            assert!(BUILTINS.contains(&taken), "{taken}");
        }
    }

    #[test]
    fn a_tolerance_is_stated_on_a_term_for_a_real_or_a_number() {
        accepted("term T: real, within 0.01");
        accepted("term T: real, 0..200, within 0.01");
        accepted("term T: real, within 0.1%");
        accepted("term T: real, within 5");
        accepted("term T: real, within 150%");
        accepted("term T: number, within 0.01");
        accepted("term T: number, 0..9, within 1%");
        accepted("term T: real, within 0.01\ndefine h(x: list of T) -> list of T = x");
        // A Real in a result with no tolerance is still a spec.
        accepted("requirement half(x: real) -> real = x / 2");
        for exact in ["integer", "natural, 0..9", "u8", "i64", "f32", "f64, 0.0..1.0", "text", "bool", "list of real"] {
            refused(&format!("term T: {exact}, within 1"), "only a term for a real or a number states a tolerance");
        }
        refused("term T: real, within 0", "must be above zero");
        refused("term T: real, within 0.0%", "must be above zero");
        refused("term T: real, within 0.000", "must be above zero");
        refused("term T: real, within -0.01", "one written number above zero");
        refused("define e() -> real = 0.01\nterm T: real, within e", "one written number above zero");
        refused("term T: real, within 1 / 100", "`/`");
        refused("term T: real, within 0.01, within 1%", "`,`");
        refused("term T: real, within 0.01, 0..200", "`,`");
        refused("define h(x: real, within 0.01) -> bool = true", "`within` is a reserved word");
        refused("define h(x: real) -> real, within 0.01 = x", "`,`");
        refused("define h() -> real = 5%", "`%`");
        let model = model("term Yards: real, 0..200, within 0.01\nterm Part: number, within 10%\nterm Bare: real");
        let stated = |at: usize| model.terms[at].tol.as_ref().map(|tol| (tol.amount.text.clone(), tol.share));
        assert_eq!(stated(0), Some(("0.01".to_string(), false)));
        assert_eq!(stated(1), Some(("10".to_string(), true)));
        assert_eq!(stated(2), None);
        // A parameter of the term carries the tolerance with it.
        let model = self::model("term Yards: real, within 0.5\nrequirement h(a: Yards) -> Yards = a");
        assert!(model.reqs[0].ret.tol.is_some() && model.reqs[0].params[0].1.tol.is_some());
    }

    #[test]
    fn within_compares_two_numbers_by_a_written_amount() {
        for sides in ["x within 0.01 of x", "x within 0.1% of x", "f within 0.5 of d", "i within 2 of b", "x within 0.5 of i", "n within 1 of 3", "1.5 within 150% of 2"] {
            is(sides, "bool");
        }
        // It binds as the comparisons do.
        is("x + 1 within 0.01 of x * 2", "bool");
        is("x within 1 of d and d within 5% of x", "bool");
        is("not x within 1 of d or c", "bool");
        accepted("term T: real, 0..9, within 0.01\nrequirement half(x: T) -> T = x / 2\nproperty for all x: T: half(x) within 0.01 of x / 2");
        assert!(kind("x within 0.01 of t").is_err_and(|said| said.contains("`within` compares two numbers") && said.contains("text")));
        assert!(kind("c within 1 of 2").is_err_and(|said| said.contains("compares two numbers")));
        assert!(kind("x within 0 of x").is_err_and(|said| said.contains("above zero")));
        assert!(kind("x within 0.0 of x").is_err_and(|said| said.contains("above zero")));
        assert!(kind("x within -1 of x").is_err_and(|said| said.contains("one written number above zero")));
        assert!(kind("x within i of x").is_err_and(|said| said.contains("one written number above zero")));
        assert!(kind("x within 0.01 x").is_err_and(|said| said.contains("expected `of`")));
        assert!(kind("x within 0.01").is_err());
        refused("define h(a: real, b: real) -> real = a within 1 of b", "its body gives bool");
        refused("define within(a: integer) -> integer = a", "`within` is a reserved word");
    }
}
