//! Resolves names, checks types, rules out recursion and gathers examples.
//! Its output, the `Model`, is what the evaluator runs.

use crate::ast::*;
use crate::doc::Table;
use crate::parse::parse_cell;

pub const BUILTINS: [&str; 27] = [
    "floor", "ceil", "trunc", "to_f32", "to_text", "min", "max", "abs", "sqrt", "len", "at", "char_at", "slice",
    "starts_with", "ends_with", "contains", "code", "char", "f32_of", "fits_f32", "f32_from_bits", "bits_of",
    "to_big", "big_of", "to_int", "fits_int", "to_f64",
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

fn builtin_sig(name: &str, args: &[Base]) -> Option<Result<Base, String>> {
    use Base::*;
    Some(match (name, args) {
        ("floor" | "ceil" | "trunc", [F32 | F64]) => Ok(Int),
        ("to_f32", [Int | F64]) => Ok(F32),
        ("to_text", [Int | Big]) => Ok(Text),
        ("min" | "max", [Int, Int]) => Ok(Int),
        ("min" | "max", [F32, F32]) => Ok(F32),
        ("min" | "max", [Big, Big]) => Ok(Big),
        ("min" | "max", [F64, F64]) => Ok(F64),
        ("abs", [Int]) => Ok(Int),
        ("abs", [Big]) => Ok(Big),
        ("abs" | "sqrt", [F32]) => Ok(F32),
        ("abs" | "sqrt", [F64]) => Ok(F64),
        // A big is made from an int or read from digits, and an f64 from an int or an f32.
        ("to_big", [Int]) => Ok(Big),
        ("big_of", [Text]) => Ok(Big),
        ("to_int", [Big]) => Ok(Int),
        ("fits_int", [Big]) => Ok(Bool),
        ("to_f64", [Int | F32]) => Ok(F64),
        ("len", [Text | List(_)]) => Ok(Int),
        ("at", [List(item), Int]) => Ok((**item).clone()),
        ("code", [Text]) => Ok(Int),
        ("char", [Int]) => Ok(Text),
        ("f32_of", [Text]) => Ok(F32),
        ("fits_f32", [Text | F64]) => Ok(Bool),
        // An f32 and the 32 bits it is kept as, read as one number.
        ("f32_from_bits", [Int]) => Ok(F32),
        ("bits_of", [F32]) => Ok(Int),
        ("char_at", [Text, Int]) => Ok(Text),
        // The type of what is sliced, without the limits of its term.
        ("slice", [Text, Int, Int]) => Ok(Text),
        ("slice", [List(item), Int, Int]) => Ok(List(item.clone())),
        ("starts_with" | "ends_with" | "contains", [Text, Text]) => Ok(Bool),
        (n, _) if BUILTINS.contains(&n) => {
            let given: Vec<String> = args.iter().map(|b| b.to_string()).collect();
            Err(format!("`{n}` cannot be applied to ({})", given.join(", ")))
        }
        _ => return None,
    })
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
        });
    }
    if let Some(base) = Base::from_name(name) {
        return Ok(Type::plain(base));
    }
    terms
        .iter()
        .find(|t| t.name == name)
        .cloned()
        .ok_or_else(|| Diag::new(line, format!("unknown type `{name}`; declare it with `term {name}: ...` first")))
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
                    format!("term `{}` must be an int, f32, big, f64, text, bool, a list or cases, not `{}`", t.name, t.base),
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

    let Some((lo, hi)) = &t.range else { return Ok(ty) };
    let ok = match (&ty.base, lo, hi) {
        (Base::Int, Value::Int(l), Value::Int(h)) => l <= h,
        (Base::F32, Value::F32(l), Value::F32(h)) => l <= h,
        // The ends of a big's range are ints, and those of an f64's are f32s.
        (Base::Big, Value::Int(l), Value::Int(h)) => l <= h,
        (Base::F64, Value::F32(l), Value::F32(h)) => l <= h,
        (Base::Text | Base::List(_), Value::Int(l), Value::Int(h)) => 0 <= *l && l <= h,
        (Base::F32 | Base::F64, _, _) => {
            return Err(Diag::new(
                t.line,
                format!("the range of {} term `{}` must be written with decimal points, as in 0.0..100.0", ty.base, t.name),
            ))
        }
        (Base::Bool, _, _) => return Err(Diag::new(t.line, format!("bool term `{}` cannot have a range", t.name))),
        _ => {
            return Err(Diag::new(t.line, format!("the range of term `{}` must be whole numbers", t.name)))
        }
    };
    if !ok {
        return Err(Diag::new(t.line, format!("the range of term `{}` is empty or negative", t.name)));
    }
    ty.lo = Some(lo.clone());
    ty.hi = Some(hi.clone());
    Ok(ty)
}

struct Cx<'a> {
    reqs: &'a [Req],
    cases: &'a Cases,
}

impl Cx<'_> {
    fn infer(&self, e: &Expr, env: &mut Vec<(String, Base)>) -> Result<Base, Diag> {
        let err = |msg: String| Diag::new(e.line, msg);
        match &e.kind {
            Kind::Host => Ok(Base::Any),
            Kind::Lit(v) => Ok(v.base()),
            Kind::Var(name) => env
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
                }),
            Kind::Call(name, args) => {
                let mut bases = Vec::new();
                for a in args {
                    bases.push(self.infer(a, env)?);
                }
                if let Some(case) = self.cases.find(name) {
                    if bases.len() != case.fields.len() {
                        return Err(err(format!("`{name}` carries {} values but is given {}", case.fields.len(), bases.len())));
                    }
                    for (i, (given, field)) in bases.iter().zip(&case.fields).enumerate() {
                        if !given.fits(&field.base) {
                            return Err(err(format!("value {} of `{name}` is {} but is given {given}", i + 1, field.base)));
                        }
                    }
                    return Ok(Base::Case(case.term.as_str().into()));
                }
                if let Some(sig) = builtin_sig(name, &bases) {
                    return sig.map_err(err);
                }
                let Some(req) = self.reqs.iter().find(|r| r.name == *name) else {
                    return Err(err(format!("`{name}` is not a requirement or a built-in function")));
                };
                if bases.len() != req.params.len() {
                    return Err(err(format!(
                        "`{name}` takes {} arguments but is given {}",
                        req.params.len(),
                        bases.len()
                    )));
                }
                for (given, (pname, pty)) in bases.iter().zip(&req.params) {
                    if !given.fits(&pty.base) {
                        return Err(err(format!(
                            "`{name}` needs {} for `{pname}` but is given {given}",
                            pty.base
                        )));
                    }
                }
                Ok(req.ret.base.clone())
            }
            Kind::List(items) => {
                let mut item = Base::Any;
                for e in items {
                    let other = self.infer(e, env)?;
                    item = item.meet(&other).ok_or_else(|| {
                        err(format!("every item of a list must be the same type, found {item} and {other}"))
                    })?;
                }
                Ok(Base::list(item))
            }
            Kind::Neg(inner) => match self.infer(inner, env)? {
                b @ (Base::Int | Base::F32 | Base::Big | Base::F64) => Ok(b),
                b => Err(err(format!("cannot negate {b}"))),
            },
            Kind::Not(inner) => match self.infer(inner, env)? {
                Base::Bool => Ok(Base::Bool),
                b => Err(err(format!("`not` needs a bool, found {b}"))),
            },
            Kind::Bin(op, l, r) => {
                let (a, b) = (self.infer(l, env)?, self.infer(r, env)?);
                let s = op.symbol();
                let (a, b) = (&a, &b);
                let mismatch = || {
                    let hint = match (a, b) {
                        (Base::Int, Base::F32) | (Base::F32, Base::Int) => {
                            "; convert the int with to_f32, or write the number with a decimal point"
                        }
                        (Base::Int, Base::Big) | (Base::Big, Base::Int) => "; convert the int with to_big",
                        (Base::Int | Base::F32, Base::F64) | (Base::F64, Base::Int | Base::F32) => {
                            "; convert the other with to_f64"
                        }
                        _ => "",
                    };
                    err(format!("`{s}` cannot combine {a} and {b}{hint}"))
                };
                let number = |t: &Base| matches!(t, Base::Int | Base::F32 | Base::Big | Base::F64);
                match op {
                    Op::Add | Op::Sub | Op::Mul | Op::Div => {
                        if a == b && number(a) { Ok(a.clone()) } else { Err(mismatch()) }
                    }
                    Op::Rem => {
                        if a == b && matches!(a, Base::Int | Base::Big) {
                            Ok(a.clone())
                        } else {
                            Err(err(format!("`%` needs two ints or two bigs, found {a} and {b}")))
                        }
                    }
                    Op::Concat => {
                        if let Some(both) = a.meet(b).filter(|t| matches!(t, Base::Text | Base::List(_))) {
                            Ok(both)
                        } else {
                            Err(err(format!(
                                "`++` joins two texts or two lists of the same kind, found {a} and {b}; convert an int with to_text"
                            )))
                        }
                    }
                    Op::Eq | Op::Ne => {
                        if a.fits(b) { Ok(Base::Bool) } else { Err(mismatch()) }
                    }
                    Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                        if a == b && number(a) { Ok(Base::Bool) } else { Err(mismatch()) }
                    }
                    Op::And | Op::Or | Op::Implies => {
                        if *a == Base::Bool && *b == Base::Bool {
                            Ok(Base::Bool)
                        } else {
                            Err(err(format!("`{s}` needs two bools, found {a} and {b}")))
                        }
                    }
                }
            }
            Kind::If(c, t, f) => {
                let cond = self.infer(c, env)?;
                if cond != Base::Bool {
                    return Err(err(format!("the condition of `if` must be a bool, found {cond}")));
                }
                let (a, b) = (self.infer(t, env)?, self.infer(f, env)?);
                a.meet(&b).ok_or_else(|| err(format!("the two branches of `if` give different types: {a} and {b}")))
            }
            Kind::Let(name, value, body) => {
                let v = self.infer(value, env)?;
                env.push((name.clone(), v));
                let out = self.infer(body, env);
                env.pop();
                out
            }
            Kind::LetCase(pat, value, otherwise, body) => {
                let given = self.infer(value, env)?;
                let Base::Case(term) = &given else {
                    return Err(err(format!("a `let` takes a case apart, but this value is {given}, which has no cases")));
                };
                let mut named = Vec::new();
                self.pattern(pat, &given, &mut named, e.line)?;
                let before = env.len();
                env.extend(named);
                let kept = self.infer(body, env);
                env.truncate(before);
                let kept = kept?;
                match otherwise {
                    Some(other) => {
                        let other = self.infer(other, env)?;
                        kept.meet(&other).ok_or_else(|| {
                            err(format!("the two ways out of this `let` give different types: {kept} and {other}"))
                        })
                    }
                    None if pat.plain() && self.cases.only(term).is_some() => Ok(kept),
                    None => Err(err(
                        "this pattern does not fit every value; say what to give when it does not, with `else` before `in`"
                            .to_string(),
                    )),
                }
            }
            Kind::Field(value, field) => {
                let given = self.infer(value, env)?;
                let (case, at) = self.field(&given, field).map_err(err)?;
                Ok(case.fields[at].base.clone())
            }
            Kind::With(value, fields) => {
                let given = self.infer(value, env)?;
                for (i, (field, new)) in fields.iter().enumerate() {
                    let (case, at) = self.field(&given, field).map_err(err)?;
                    if fields[..i].iter().any(|(earlier, _)| earlier == field) {
                        return Err(err(format!("field `{field}` is given twice")));
                    }
                    let (new, want) = (self.infer(new, env)?, &case.fields[at].base);
                    if !new.fits(want) {
                        return Err(err(format!("field `{field}` of `{}` is {want} but is given {new}", case.name)));
                    }
                }
                Ok(given)
            }
            Kind::Match(subject, arms, otherwise) => {
                let given = self.infer(subject, env)?;
                let Base::Case(term) = &given else {
                    return Err(err("`match` needs a value of a term with cases".to_string()));
                };
                let mut result = Base::Any;
                let mut join = |branch: Base, line: usize| {
                    result = result.meet(&branch).ok_or_else(|| {
                        Diag::new(line, format!("the branches of `match` give different types: {result} and {branch}"))
                    })?;
                    Ok::<(), Diag>(())
                };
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
                        self.pattern(pat, &given, &mut named, arm.line)?;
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
                    let branch = self.infer(&arm.body, env);
                    env.truncate(before);
                    join(branch?, arm.line)?;
                }
                match otherwise {
                    Some(e) => {
                        let branch = self.infer(e, env)?;
                        join(branch, e.line)?;
                    }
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
                Ok(result)
            }
        }
    }

    /// Checks a pattern against the type of the value it is tried on, and
    /// collects the names it gives.
    fn pattern(&self, pat: &Pat, want: &Base, named: &mut Vec<(String, Base)>, line: usize) -> Result<(), Diag> {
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
            Pat::Lit(Value::F32(_)) => err("a pattern cannot hold an f32; name the value and compare it instead".to_string()),
            // No number written in a spec is a big or an f64, so none can be written here.
            Pat::Lit(_) if matches!(want, Base::Big | Base::F64) => {
                err(format!("a pattern cannot hold {}; name the value and compare it instead", match want {
                    Base::Big => "a big",
                    _ => "an f64",
                }))
            }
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
/// given the types of the names it may mention.
pub fn type_of(e: &Expr, env: &mut Vec<(String, Base)>) -> Result<Base, Diag> {
    let cases = Cases::default();
    Cx { reqs: &[], cases: &cases }.infer(e, env)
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
    for r in &reqs {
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
            match cx.infer(cond, &mut env) {
                Ok(Base::Bool) => {}
                Ok(b) => errs.push(Diag::new(cond.line, format!("the condition after `where` must be a bool, found {b}"))),
                Err(d) => errs.push(d),
            }
        }
        match cx.infer(&r.body, &mut env) {
            Ok(b) if !b.fits(&r.ret.base) => errs.push(Diag::new(
                r.line,
                format!("`{}` is declared to give {} but its body gives {b}", r.name, r.ret.base),
            )),
            Ok(_) => {}
            Err(d) => errs.push(d),
        }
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
        let float_hint = |want: &Base, got: &Base| match (want, got) {
            (Base::F32, Base::Int) => " (write it with a decimal point, as in 10.0)",
            (Base::Big, Base::Int) => " (make it a big, as in to_big(10))",
            (Base::F64, Base::Int | Base::F32) => " (make it an f64, as in to_f64(10.5))",
            _ => "",
        };
        for (arg, (pname, pty)) in ex.args.iter().zip(&req.params) {
            match cx.infer(arg, &mut Vec::new()) {
                Ok(b) if !b.fits(&pty.base) => {
                    errs.push(Diag::new(
                        ex.line,
                        format!("`{pname}` is {} but the example gives {b}{}", pty.base, float_hint(&pty.base, &b)),
                    ));
                    continue 'examples;
                }
                Ok(_) => {}
                Err(d) => {
                    errs.push(d);
                    continue 'examples;
                }
            }
        }
        if let Expect::Value(e) = &ex.expect {
            match cx.infer(e, &mut Vec::new()) {
                Ok(b) if !b.fits(&req.ret.base) => {
                    errs.push(Diag::new(
                        ex.line,
                        format!(
                            "`{}` gives {} but the example expects {b}{}",
                            req.name,
                            req.ret.base,
                            float_hint(&req.ret.base, &b)
                        ),
                    ));
                    continue;
                }
                Ok(_) => {}
                Err(d) => {
                    errs.push(d);
                    continue;
                }
            }
        }
        examples.push(Example { req: idx, args: ex.args, expect: ex.expect, line: ex.line });
    }

    let mut props = Vec::new();
    for p in spec.props {
        let Some(vars) = resolve_all(&p.vars, p.line, &mut errs) else { continue };
        let mut env: Vec<(String, Base)> = vars.iter().map(|(n, t)| (n.clone(), t.base.clone())).collect();
        match cx.infer(&p.body, &mut env) {
            Ok(Base::Bool) => props.push(Prop { vars, body: p.body, line: p.line }),
            Ok(b) => errs.push(Diag::new(p.line, format!("a property must be true or false, but this one gives {b}"))),
            Err(d) => errs.push(d),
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

    #[test]
    fn slice_takes_a_text_or_a_list_and_two_ints() {
        accepted("define h(t: text) -> text = slice(t, 0, 1)");
        accepted("define h(l: list of list of text) -> list of list of text = slice(l, 0, 1)");
        accepted("term Word: text, 1..3 chars\ndefine h(w: Word) -> text = slice(w, 0, 1)");
        accepted("define h(i: int) -> list of text = slice([], 0, i)");
        refused("define h(i: int) -> int = slice(i, 0, 1)", "`slice` cannot be applied to (int, int, int)");
        refused("define h(t: text) -> text = slice(t, 0)", "`slice` cannot be applied");
        refused("define h(t: text) -> text = slice(t, 0.0, 1)", "`slice` cannot be applied to (text, f32, int)");
        refused("define h(t: text) -> list of text = slice(t, 0, 1)", "its body gives text");
        refused("define h(l: list of int) -> list of text = slice(l, 0, 1)", "its body gives list of int");
        refused("define slice(t: text) -> text = t", "built-in function");
    }

    #[test]
    fn a_condition_is_a_bool_on_a_definition() {
        accepted("define h(a: int) -> int where a > 0 = a");
        accepted("define h() -> int where true = 1");
        accepted("define h(a: int) -> int where a <= 0 or h(a - 1) >= 0 = a");
        accepted("define h(a: int) -> int where let c = a + 1 in c > 0 = a");
        refused("requirement h(a: int) -> int where a > 0 = a", "only a `define` may have a `where`");
        refused("define h(a: int) -> int where a + 1 = a", "the condition after `where` must be a bool, found int");
        refused("define h(a: int) -> int where q > 0 = a", "unknown name `q`");
        refused("define h(a: int) -> int where a > 0 where a < 9 = a", "expected `=`, found `where`");
        refused("define h(a: int) -> int where = a", "expected a value");
        refused("define h(a: int) -> int = a where a > 0", "found `where`");
        refused("define h(where: int) -> int = where", "`where` is a reserved word");
    }

    const SHAPES: &str = "term Shape: Dot | Box(int) | Pair(Shape, Shape)\nterm Both: Two(Shape, Shape)\nterm Mark: Flag(text, bool)\nterm Level: Height(f32)\n";

    fn shapes(definition: &str) -> String {
        format!("{SHAPES}{definition}")
    }

    #[test]
    fn patterns_may_nest_hold_literals_and_share_a_branch() {
        accepted(&shapes("define h(s: Shape) -> int = match s | Dot -> 0 | Box(k) -> k | Pair(l, r) -> 2"));
        accepted(&shapes("define h(s: Shape) -> int = match s | Pair(Pair(_, Dot), Box(k)) -> k | else -> 2"));
        accepted(&shapes("define h(s: Shape) -> int = match s | Dot | Box(_) -> 1 | Pair(_, _) -> 2"));
        accepted(&shapes("define h(s: Shape) -> int = match s | Box(0) -> 1 | Box(-1) -> 2 | Box(0) -> 3 | else -> 4"));
        accepted(&shapes("define h(m: Mark) -> int = match m | Flag(\"a\", true) -> 1 | Flag(_, false) -> 2 | Flag(_, _) -> 3"));
        accepted(&shapes("define h(s: Shape) -> int = match s | Box(_k) -> _k | else -> 2"));
        accepted(&shapes("define h(s: Shape) -> int = match s | Dot -> 0 | Box(_) -> 1 | Pair(_, _) -> 2 | else -> 3"));
    }

    #[test]
    fn a_match_is_refused_for_what_its_patterns_get_wrong() {
        let refuse = |arms: &str, about: &str| refused(&shapes(&format!("define h(s: Shape) -> int = match s {arms}")), about);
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
        refuse("| Box(Dot) -> 1 | else -> 2", "this pattern is the case `Dot`, where the value is int");
        refuse("| Pair(0, _) -> 1 | else -> 2", "this pattern is 0, where the value is Shape");
        refuse("| Box(\"a\") -> 1 | else -> 2", "this pattern is \"a\", where the value is int");
        refuse("| Box(K) -> K | else -> 2", "`K` is not a case");
        refuse("| Box([]) -> 1 | else -> 2", "a pattern cannot hold a list");
        refuse("| Box(_, _) -> 1 | else -> 2", "`Box` carries 1 values but this pattern has 2");
        refuse("| Dot(_) -> 1 | else -> 2", "`Dot` carries 0 values but this pattern has 1");
        refuse("| Pair(Flag(_, _), _) -> 1 | else -> 2", "`Flag` is not a case of Shape");
        refuse("| Flag(_, _) -> 1 | else -> 2", "`Flag` is not a case of Shape");
        refuse("| else -> 1 | Dot -> 2", "expected");
        refuse("| box(k) -> 1 | else -> 2", "`box` is not a case");
        refuse("| Box(k) -> k | else -> _", "`_` stands for any value in a pattern");
        refused(&shapes("define h(v: Level) -> int = match v | Height(1.5) -> 1 | else -> 2"), "a pattern cannot hold an f32");
        refused(&shapes("define h(i: int) -> int = match i | 0 -> 1 | else -> 2"), "`match` needs a value of a term with cases");
    }

    #[test]
    fn a_let_takes_one_case_apart() {
        accepted(&shapes("define h(s: Shape) -> int = let Box(k) = s else 1 in k"));
        accepted(&shapes("define h(s: Shape) -> int = let Pair(Box(1), _) = s else 1 in 2"));
        accepted(&shapes("define h(b: Both) -> Shape = let Two(l, _) = b in l"));
        accepted(&shapes("define h(b: Both) -> Shape = let Two(l, _) = b else Dot in l"));
        accepted(&shapes("define h(s: Shape) -> int = match s | Pair(l, _) -> let Box(k) = l else 1 in k | else -> 2"));
        refused(&shapes("define h(s: Shape) -> int = let Box(k) = s in k"), "this pattern does not fit every value");
        refused(&shapes("define h(b: Both) -> int = let Two(Dot, _) = b in 1"), "this pattern does not fit every value");
        refused(&shapes("define h(b: Both) -> Shape = let Two(l, l) = b in l"), "`l` is named twice");
        refused(&shapes("define h(s: Shape) -> int = let t = s else 1 in 2"), "takes no `else`");
        refused(&shapes("define h(s: Shape) -> int = let Box(k) = s else \"a\" in k"), "give different types: int and text");
        refused(&shapes("define h(i: int) -> int = let Box(k) = i else 1 in k"), "this value is int, which has no cases");
        refused(&shapes("define h(b: Both) -> int = let Box(k) = b else 1 in k"), "`Box` is not a case of Both");
        refused(&shapes("define h(s: Shape) -> int = let Box(k) = s else k in 1"), "unknown name `k`");
        refused("define h(i: int) -> int = let _ = i in 2", "`_` stands for any value in a pattern and cannot be used as a name");
        refused("define h(_: int) -> int = 2", "cannot be used as a name");
        refused("define _(i: int) -> int = 2", "cannot be used as a name");
    }

    const POINT: &str = "term Point: At(x: int, y: int)\n";
    const SHAPE: &str = "term Shape: Dot | Box(side: int)\n";

    #[test]
    fn fields_are_read_and_copied_on_a_term_with_one_case() {
        let point = |rest: &str| format!("{POINT}{rest}");
        accepted(&point("define h(p: Point) -> int = p.x + p.y"));
        accepted(&point("define h(p: Point) -> int = p . x + p .y + p. x"));
        accepted(&point("define h(x: Point) -> int = x.x"));
        accepted(&point("define o() -> Point = At(1, 2)\ndefine h() -> int = o().y + At(3, 4).x + (o()).x"));
        accepted(&point("define h(p: Point) -> Point = p with y = p.x"));
        accepted(&point("define h(p: Point) -> Point = p with y = p.x, x = 2"));
        accepted(&point("define h(p: Point, l: list of Point) -> list of Point = [p with x = 1, p] ++ l"));
        accepted(&point("define h(p: Point) -> int = -p.x"));
        accepted(&point("term Line: Through(from: Point, to: Point)\ndefine h(l: Line) -> int = (l with from = l.to with x = 0, y = 1).from.y"));
        accepted("term Digit: int, 0..9\nterm Code: Key(d: Digit)\ndefine h(k: Code) -> Code = k with d = 12");
        accepted(&format!("{SHAPE}define h(s: Shape) -> int = match s | Dot -> 0 | Box(n) -> n"));
        refused(&point("define h(p: Point) -> int = p.z"), "`At` has no field `z`; its fields are x, y");
        refused(&point("term Size: Wide(w: int)\ndefine h(p: Point) -> int = p.w"), "`At` has no field `w`");
        refused("term Point: At(int, int)\ndefine h(p: Point) -> int = p.x", "the values of `At` are not named");
        refused(&format!("{SHAPE}define h(s: Shape) -> int = s.side"), "Shape has 2 cases, so take the value apart with `match`");
        refused(&format!("{SHAPE}define h(s: Shape) -> Shape = s with side = 1"), "Shape has 2 cases");
        refused(&point("define h(i: int) -> int = i.x"), "int has no fields");
        refused(&point("define h(i: int) -> int = 1.x"), "int has no fields");
        refused(&point("define h(l: list of Point) -> int = l.x"), "list of Point has no fields");
        refused(&point("define h(p: Point) -> int = p.0"), "expected a field name after `.`");
        refused("term Point: At(x: int, int)", "must name all of its values or none");
        refused("term Point: At(int, y: int)", "must name all of its values or none");
        refused("term Point: At(x: int, x: int)", "two fields called `x`");
        refused("term Point: At(if: int, y: int)", "`if` is a reserved word");
        refused(&point("define h(p: Point) -> Point = p with z = 1"), "`At` has no field `z`");
        refused(&point("define h(p: Point) -> Point = p with x = 1, x = 2"), "field `x` is given twice");
        refused(&point("define h(p: Point) -> Point = p with x = true"), "field `x` of `At` is int but is given bool");
        refused(&point("define h(p: Point) -> Point = p with"), "expected a field name after `with`");
        refused(&point("define h(i: int) -> int = i with x = 1"), "int has no fields");
        refused(&point("define h() -> Point = At(x: 1, y: 2)"), "given by position, not by field name");
        refused(&point("define h(p: Point) -> int = match p | At(x: v, y: w) -> v"), "taken apart by position, not by field name");
        refused(&point("define h(with: int) -> int = with"), "`with` is a reserved word");
    }

    #[test]
    fn the_bits_of_an_f32_go_to_and_from_an_int() {
        accepted("define h(n: int) -> f32 = f32_from_bits(n)");
        accepted("define h(x: f32) -> f32 = f32_from_bits(bits_of(x) + 1)");
        accepted("term Force: f32, 0.0..9.0\ndefine h(x: Force) -> int = bits_of(x)");
        refused("define h(x: f32) -> f32 = f32_from_bits(x)", "`f32_from_bits` cannot be applied to (f32)");
        refused("define h() -> f32 = f32_from_bits(1.0)", "`f32_from_bits` cannot be applied to (f32)");
        refused("define h(n: int) -> f32 = f32_from_bits(n, n)", "`f32_from_bits` cannot be applied to (int, int)");
        refused("define h(n: int) -> int = bits_of(n)", "`bits_of` cannot be applied to (int)");
        refused("define h(x: f32) -> int = bits_of(to_f64(x))", "`bits_of` cannot be applied to (f64)");
        refused("define h(n: int) -> f32 = f32_from_bits(to_big(n))", "`f32_from_bits` cannot be applied to (big)");
        refused("define h(x: f32) -> f32 = bits_of(x)", "its body gives int");
        refused("define f32_from_bits(n: int) -> int = n", "built-in function");
        refused("define bits_of(x: f32) -> int = 0", "built-in function");
    }

    #[test]
    fn a_big_is_a_type_of_its_own_and_never_mixed() {
        accepted("define h(a: big, b: big) -> big = a + b - a * b / a % b");
        accepted("define h(a: big, b: big) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b");
        accepted("define h(a: big) -> big = -a");
        accepted("define h(i: int, t: text) -> big = to_big(i) * big_of(t)");
        accepted("define h(a: big) -> int = if fits_int(a) then to_int(a) else 0");
        accepted("define h(a: big, b: big) -> text = to_text(abs(min(a, max(a, b))))");
        accepted("term Count: big\nterm Dozen: big, 0..12\nrequirement h(c: Count, d: Dozen) -> big = c + d");
        accepted("term Low: big, -5..-1\ndefine h(l: list of Low) -> big = at(l, 0)");
        accepted("term Box: Holds(big)\ndefine h(b: Box) -> big = match b | Holds(n) -> n");
        // A parameter may still be called big: the word is a type only where a type is written.
        accepted("define h(big: int) -> int = big + 1");
        refused("define h(a: big, i: int) -> big = a + i", "`+` cannot combine big and int; convert the int with to_big");
        refused("define h(a: big) -> big = a + 1", "`+` cannot combine big and int");
        refused("define h(a: big, x: f32) -> big = a * x", "`*` cannot combine big and f32");
        refused("define h(a: big, i: int) -> big = a % i", "`%` needs two ints or two bigs, found big and int");
        refused("define h() -> big = 1", "declared to give big but its body gives int");
        refused("define h(a: big) -> int = a", "declared to give int but its body gives big");
        refused("define h(a: big) -> bool = a < 0", "`<` cannot combine big and int");
        refused("define h(a: big, i: int) -> bool = a == i", "`==` cannot combine big and int");
        refused("define h(a: big, i: int) -> big = min(a, i)", "`min` cannot be applied to (big, int)");
        refused("define h(a: big) -> big = to_big(a)", "`to_big` cannot be applied to (big)");
        refused("define h(x: f32) -> big = to_big(x)", "`to_big` cannot be applied to (f32)");
        refused("define h(i: int) -> big = big_of(i)", "`big_of` cannot be applied to (int)");
        refused("define h(i: int) -> int = to_int(i)", "`to_int` cannot be applied to (int)");
        refused("define h(i: int) -> bool = fits_int(i)", "`fits_int` cannot be applied to (int)");
        refused("define h(a: big) -> int = len(a)", "`len` cannot be applied to (big)");
        refused("define h(a: big) -> f32 = to_f32(a)", "`to_f32` cannot be applied to (big)");
        refused("define h(a: big) -> f64 = to_f64(a)", "`to_f64` cannot be applied to (big)");
        refused("term Count: big, 0..99999999999999999999", "is too large");
        refused("term Count: big, 0.0..9.0", "the range of term `Count` must be whole numbers");
        refused("term Count: big, 9..0", "empty or negative");
        refused("term Box: Holds(big)\ndefine h(b: Box) -> int = match b | Holds(0) -> 1 | else -> 2", "a pattern cannot hold a big");
        refused("define to_big(i: int) -> int = i", "built-in function");
        refused("define fits_int(i: int) -> bool = true", "built-in function");
        refused("term big: int", "`big` is already defined");
    }

    #[test]
    fn an_f64_is_a_type_of_its_own_and_never_mixed() {
        accepted("define h(a: f64, b: f64) -> f64 = a + b - a * b / a");
        accepted("define h(a: f64, b: f64) -> bool = a < b or a <= b or a > b or a >= b or a == b or a != b");
        accepted("define h(a: f64) -> f64 = -a");
        accepted("define h(i: int, x: f32) -> f64 = to_f64(i) + to_f64(x) + to_f64(1.5) + to_f64(2)");
        accepted("define h(a: f64) -> f32 = if fits_f32(a) then to_f32(a) else 0.0");
        accepted("define h(i: int, t: text) -> f32 = if fits_f32(t) then f32_of(t) else to_f32(i)");
        accepted("define h(a: f64, b: f64) -> f64 = abs(min(a, max(a, sqrt(b))))");
        accepted("define h(a: f64) -> int = floor(a) + ceil(a) + trunc(a)");
        accepted("define h(x: f32) -> int = floor(x) + ceil(x) + trunc(x)");
        accepted("term Ratio: f64\nterm Share: f64, 0.0..1.0\nrequirement h(r: Ratio, s: Share) -> f64 = r * s");
        accepted("define h(l: list of f64) -> f64 = at(l, 0) + at([to_f64(1)], 0)");
        accepted("term Box: Holds(f64)\ndefine h(b: Box) -> f64 = match b | Holds(d) -> d");
        refused("define h(a: f64, x: f32) -> f64 = a + x", "`+` cannot combine f64 and f32; convert the other with to_f64");
        refused("define h(a: f64, i: int) -> f64 = a + i", "`+` cannot combine f64 and int");
        refused("define h(a: f64) -> f64 = a + 1.5", "`+` cannot combine f64 and f32");
        refused("define h(a: f64, b: big) -> f64 = a + b", "`+` cannot combine f64 and big");
        refused("define h() -> f64 = 1.5", "declared to give f64 but its body gives f32");
        refused("define h(a: f64) -> f32 = a", "declared to give f32 but its body gives f64");
        refused("define h(a: f64) -> bool = a < 0.0", "`<` cannot combine f64 and f32");
        refused("define h(a: f64, x: f32) -> bool = a == x", "`==` cannot combine f64 and f32");
        refused("define h(a: f64, x: f32) -> f64 = min(a, x)", "`min` cannot be applied to (f64, f32)");
        refused("define h(a: f64, b: f64) -> f64 = a % b", "`%` needs two ints or two bigs, found f64 and f64");
        refused("define h(a: f64) -> f64 = to_f64(a)", "`to_f64` cannot be applied to (f64)");
        refused("define h(t: text) -> f64 = to_f64(t)", "`to_f64` cannot be applied to (text)");
        refused("define h(i: int) -> f64 = to_f64(i, i)", "`to_f64` cannot be applied to (int, int)");
        refused("define h(x: f32) -> f32 = to_f32(x)", "`to_f32` cannot be applied to (f32)");
        refused("define h(i: int) -> bool = fits_f32(i)", "`fits_f32` cannot be applied to (int)");
        refused("define h(x: f32) -> bool = fits_f32(x)", "`fits_f32` cannot be applied to (f32)");
        refused("define h(a: f64) -> text = to_text(a)", "`to_text` cannot be applied to (f64)");
        refused("term Ratio: f64, 0..1", "the range of f64 term `Ratio` must be written with decimal points");
        refused("term Ratio: f64, 1.0..0.5", "empty or negative");
        refused("term Box: Holds(f64)\ndefine h(b: Box) -> int = match b | Holds(1.5) -> 1 | else -> 2", "a pattern cannot hold an f32");
        refused("term Box: Holds(f64)\ndefine h(b: Box) -> int = match b | Holds(1) -> 1 | else -> 2", "a pattern cannot hold an f64");
        refused("define to_f64(i: int) -> int = i", "built-in function");
    }

    /// An example has to make its bigs and f64s, and is told how.
    #[test]
    fn an_example_of_the_wrong_kind_of_number_says_how_to_make_the_right_one() {
        accepted("requirement h(a: big) -> big = a\nexample h(to_big(7)) = big_of(\"7\")");
        accepted("requirement h(a: f64) -> f64 = a\nexample h(to_f64(1.5)) = to_f64(1.5)");
        refused("requirement h(a: big) -> big = a\nexample h(7) = to_big(7)", "`a` is big but the example gives int (make it a big, as in to_big(10))");
        refused("requirement h(a: f64) -> f64 = a\nexample h(to_f64(1.5)) = 1.5", "gives f64 but the example expects f32 (make it an f64");
    }

    /// Hover and the outline show a term as it would be written.
    #[test]
    fn a_ranged_big_or_f64_is_written_back_with_its_ends() {
        let spec = parse_spec("term Dozen: big, 0..12\nterm Share: f64, 0.0..1.5\nterm Count: big").expect("parses");
        let model = check(spec, &[]).expect("checks");
        let written: Vec<String> = model.terms.iter().map(|t| t.declaration()).collect();
        assert_eq!(written, ["term Dozen: big, 0..12", "term Share: f64, 0.0..1.5", "term Count: big"]);
    }

    /// Hover and the outline show a term as it would be written.
    #[test]
    fn a_term_is_written_back_with_its_field_names() {
        let spec = parse_spec("term State: Reading(words: list of text, line: int) | Done").expect("parses");
        let model = check(spec, &[]).expect("checks");
        assert_eq!(model.terms[0].declaration(), "term State: Reading(words: list of text, line: int) | Done");
    }
}
