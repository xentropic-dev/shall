//! Resolves names, checks types, rules out recursion and gathers examples.
//! Its output, the `Model`, is what the evaluator runs.

use crate::ast::*;
use crate::doc::Table;
use crate::parse::parse_cell;

pub const BUILTINS: [&str; 15] = [
    "floor", "ceil", "trunc", "to_f32", "to_text", "min", "max", "abs", "sqrt", "len", "at", "char_at",
    "starts_with", "ends_with", "contains",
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
    pub terms: Vec<Type>,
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
        ("at", [List(elem), Int]) => Ok(elem.base()),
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
        let Some(kind) = elem.base.scalar() else {
            return Err(Diag::new(line, "a list cannot hold lists"));
        };
        return Ok(Type {
            name: name.to_string(),
            base: Base::List(kind),
            lo: None,
            hi: None,
            line: 0,
            elem: Some(Box::new(elem)),
            alphabet: None,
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
                    format!("term `{}` must be an int, f32, text, bool or list, not `{}`", t.name, t.base),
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
    let ok = match (ty.base, lo, hi) {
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
}

impl Cx<'_> {
    fn infer(&self, e: &Expr, env: &mut Vec<(String, Base)>) -> Result<Base, Diag> {
        let err = |msg: String| Diag::new(e.line, msg);
        match &e.kind {
            Kind::Lit(v) => Ok(v.base()),
            Kind::Var(name) => env
                .iter()
                .rev()
                .find(|(k, _)| k == name)
                .map(|(_, b)| *b)
                .ok_or_else(|| err(format!("unknown name `{name}`"))),
            Kind::Call(name, args) => {
                let mut bases = Vec::new();
                for a in args {
                    bases.push(self.infer(a, env)?);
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
                    if *given != pty.base {
                        return Err(err(format!(
                            "`{name}` needs {} for `{pname}` but is given {given}",
                            pty.base
                        )));
                    }
                }
                Ok(req.ret.base)
            }
            Kind::List(items) => {
                let Some(first) = items.first() else {
                    return Err(err("an empty list cannot be written as `[]` yet".to_string()));
                };
                let base = self.infer(first, env)?;
                let Some(elem) = base.scalar() else {
                    return Err(err("a list cannot hold lists".to_string()));
                };
                for item in &items[1..] {
                    let other = self.infer(item, env)?;
                    if other != base {
                        return Err(err(format!("every item of a list must be the same type, found {base} and {other}")));
                    }
                }
                Ok(Base::List(elem))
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
                        if a == b && matches!(a, Base::Int | Base::F32) { Ok(a) } else { Err(mismatch()) }
                    }
                    Op::Rem => {
                        if a == Base::Int && b == Base::Int {
                            Ok(Base::Int)
                        } else {
                            Err(err(format!("`%` needs two ints, found {a} and {b}")))
                        }
                    }
                    Op::Concat => {
                        if a == b && matches!(a, Base::Text | Base::List(_)) {
                            Ok(a)
                        } else {
                            Err(err(format!(
                                "`++` joins two texts or two lists of the same kind, found {a} and {b}; convert an int with to_text"
                            )))
                        }
                    }
                    Op::Eq | Op::Ne => {
                        if a == b { Ok(Base::Bool) } else { Err(mismatch()) }
                    }
                    Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                        if a == b && matches!(a, Base::Int | Base::F32) { Ok(Base::Bool) } else { Err(mismatch()) }
                    }
                    Op::And | Op::Or | Op::Implies => {
                        if a == Base::Bool && b == Base::Bool {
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
                if a != b {
                    return Err(err(format!("the two branches of `if` give different types: {a} and {b}")));
                }
                Ok(a)
            }
            Kind::Let(name, value, body) => {
                let v = self.infer(value, env)?;
                env.push((name.clone(), v));
                let out = self.infer(body, env);
                env.pop();
                out
            }
        }
    }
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

    let mut terms: Vec<Type> = Vec::new();
    for t in &spec.terms {
        if Base::from_name(&t.name).is_some() || terms.iter().any(|x| x.name == t.name) {
            errs.push(Diag::new(t.line, format!("`{}` is already defined", t.name)));
            continue;
        }
        match term_type(t, &terms) {
            Ok(ty) => terms.push(ty),
            Err(d) => errs.push(d),
        }
    }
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

    let cx = Cx { reqs: &reqs };
    for r in &reqs {
        let mut env: Vec<(String, Base)> = r.params.iter().map(|(n, t)| (n.clone(), t.base)).collect();
        match cx.infer(&r.body, &mut env) {
            Ok(b) if b != r.ret.base => errs.push(Diag::new(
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
        let float_hint = |want: Base, got: Base| {
            if want == Base::F32 && got == Base::Int { " (write it with a decimal point, as in 10.0)" } else { "" }
        };
        for (arg, (pname, pty)) in ex.args.iter().zip(&req.params) {
            match cx.infer(arg, &mut Vec::new()) {
                Ok(b) if b != pty.base => {
                    errs.push(Diag::new(
                        ex.line,
                        format!("`{pname}` is {} but the example gives {b}{}", pty.base, float_hint(pty.base, b)),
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
                Ok(b) if b != req.ret.base => {
                    errs.push(Diag::new(
                        ex.line,
                        format!(
                            "`{}` gives {} but the example expects {b}{}",
                            req.name,
                            req.ret.base,
                            float_hint(req.ret.base, b)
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
        let mut env: Vec<(String, Base)> = vars.iter().map(|(n, t)| (n.clone(), t.base)).collect();
        match cx.infer(&p.body, &mut env) {
            Ok(Base::Bool) => props.push(Prop { vars, body: p.body, line: p.line }),
            Ok(b) => errs.push(Diag::new(p.line, format!("a property must be true or false, but this one gives {b}"))),
            Err(d) => errs.push(d),
        }
    }

    if errs.is_empty() {
        Ok(Model { terms, reqs, examples, props })
    } else {
        errs.sort_by_key(|d| d.line);
        Err(errs)
    }
}
