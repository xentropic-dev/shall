//! Resolves names, checks types, rules out recursion and gathers examples.
//! Its output, the `Model`, is what the evaluator runs.

use crate::ast::*;
use crate::doc::Table;
use crate::parse::parse_cell;

pub const BUILTINS: [&str; 19] = [
    "floor", "ceil", "trunc", "to_f32", "to_text", "min", "max", "abs", "sqrt", "len", "at", "char_at",
    "starts_with", "ends_with", "contains", "code", "char", "f32_of", "fits_f32",
];

pub struct Req {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub ret: Type,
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
        ("floor" | "ceil" | "trunc", [F32]) => Ok(Int),
        ("to_f32", [Int]) => Ok(F32),
        ("to_text", [Int]) => Ok(Text),
        ("min" | "max", [Int, Int]) => Ok(Int),
        ("min" | "max", [F32, F32]) => Ok(F32),
        ("abs", [Int]) => Ok(Int),
        ("abs" | "sqrt", [F32]) => Ok(F32),
        ("len", [Text | List(_)]) => Ok(Int),
        ("at", [List(item), Int]) => Ok((**item).clone()),
        ("code", [Text]) => Ok(Int),
        ("char", [Int]) => Ok(Text),
        ("f32_of", [Text]) => Ok(F32),
        ("fits_f32", [Text]) => Ok(Bool),
        ("char_at", [Text, Int]) => Ok(Text),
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
                    format!("term `{}` must be an int, f32, text, bool, a list or cases, not `{}`", t.name, t.base),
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
        (Base::Text | Base::List(_), Value::Int(l), Value::Int(h)) => 0 <= *l && l <= h,
        (Base::F32, _, _) => {
            return Err(Diag::new(
                t.line,
                format!("the range of f32 term `{}` must be written with decimal points, as in 0.0..100.0", t.name),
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
                b @ (Base::Int | Base::F32) => Ok(b),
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
                    let hint = if matches!((a, b), (Base::Int, Base::F32) | (Base::F32, Base::Int)) {
                        "; convert the int with to_f32, or write the number with a decimal point"
                    } else {
                        ""
                    };
                    err(format!("`{s}` cannot combine {a} and {b}{hint}"))
                };
                match op {
                    Op::Add | Op::Sub | Op::Mul | Op::Div => {
                        if a == b && matches!(a, Base::Int | Base::F32) { Ok(a.clone()) } else { Err(mismatch()) }
                    }
                    Op::Rem => {
                        if *a == Base::Int && *b == Base::Int {
                            Ok(Base::Int)
                        } else {
                            Err(err(format!("`%` needs two ints, found {a} and {b}")))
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
                        if a == b && matches!(a, Base::Int | Base::F32) { Ok(Base::Bool) } else { Err(mismatch()) }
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
            Kind::Match(subject, arms, otherwise) => {
                let Base::Case(term) = self.infer(subject, env)? else {
                    return Err(err("`match` needs a value of a term with cases".to_string()));
                };
                let mut result = Base::Any;
                let mut join = |branch: Base, line: usize| {
                    result = result.meet(&branch).ok_or_else(|| {
                        Diag::new(line, format!("the branches of `match` give different types: {result} and {branch}"))
                    })?;
                    Ok::<(), Diag>(())
                };
                let mut seen: Vec<&str> = Vec::new();
                for arm in arms {
                    let at = |msg: String| Diag::new(arm.line, msg);
                    let Some(case) = self.cases.find(&arm.case).filter(|c| *c.term == *term) else {
                        return Err(at(format!("`{}` is not a case of {term}", arm.case)));
                    };
                    if seen.contains(&arm.case.as_str()) {
                        return Err(at(format!("`{}` has two branches", arm.case)));
                    }
                    seen.push(&arm.case);
                    if arm.binds.len() != case.fields.len() {
                        return Err(at(format!(
                            "`{}` carries {} values but this branch names {}",
                            arm.case,
                            case.fields.len(),
                            arm.binds.len()
                        )));
                    }
                    let before = env.len();
                    env.extend(arm.binds.iter().cloned().zip(case.fields.iter().map(|f| f.base.clone())));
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
                            self.cases.of(&term).map(|c| c.name.as_str()).filter(|c| !seen.contains(c)).collect();
                        if !missing.is_empty() {
                            return Err(err(format!(
                                "this `match` has no branch for {}; add one, or a final `| else -> ...`",
                                missing.join(", ")
                            )));
                        }
                    }
                }
                Ok(result)
            }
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
            match fields {
                Ok(fields) => {
                    written.push(match c.fields.is_empty() {
                        true => c.name.clone(),
                        false => format!("{}({})", c.name, c.fields.join(", ")),
                    });
                    cases.all.push(CaseDef { name: c.name.clone(), term: t.name.clone(), fields, rank: ENDLESS });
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
                reqs.push(Req { name: r.name, params, ret, body: r.body, line: r.line, helper: r.helper })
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
        let float_hint = |want: &Base, got: &Base| {
            if *want == Base::F32 && *got == Base::Int { " (write it with a decimal point, as in 10.0)" } else { "" }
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
