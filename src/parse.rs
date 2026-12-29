//! Recursive-descent parser. Every item starts with a keyword, so one token of
//! lookahead is enough.

use crate::ast::*;
use crate::lex::{lex, Tok, Token};
use crate::num::{Int, Num, Written};

const RESERVED: [&str; 26] = [
    "term", "requirement", "define", "example", "property", "for", "all", "if", "then", "else", "let", "in",
    "and", "or", "not", "implies", "is", "rejected", "match", "where", "with", "div", "mod", "quot", "rem", "within",
];

pub fn is_reserved(word: &str) -> bool {
    RESERVED.contains(&word) || word == "true" || word == "false" || word == "chars"
}

type R<T> = Result<T, Diag>;

struct Parser {
    toks: Vec<Token>,
    i: usize,
}

/// Parses every spec block of a document. `src` has the same line count as the
/// Markdown file, with everything outside spec blocks blanked out.
pub fn parse_spec(src: &str) -> R<Spec> {
    let mut p = Parser { toks: lex(src, 1)?, i: 0 };
    let mut spec = Spec::default();
    while *p.peek() != Tok::Eof {
        let line = p.line();
        let word = p.ident("`term`, `requirement`, `define`, `example` or `property`")?;
        match word.as_str() {
            "term" => spec.terms.push(p.term(line)?),
            "requirement" => spec.reqs.push(p.requirement(line, false)?),
            "define" => spec.reqs.push(p.requirement(line, true)?),
            "example" => spec.examples.push(p.example(line)?),
            "property" => spec.props.push(p.property(line)?),
            other => {
                return Err(Diag::new(
                    line,
                    format!("expected `term`, `requirement`, `define`, `example` or `property`, found `{other}`"),
                ))
            }
        }
    }
    Ok(spec)
}

/// Parses one table cell as a single expression.
pub fn parse_cell(src: &str, line: usize) -> R<Expr> {
    let mut p = Parser { toks: lex(src, line)?, i: 0 };
    let e = p.expr()?;
    if *p.peek() != Tok::Eof {
        return Err(Diag::new(line, format!("could not read `{}` as a value", src.trim())));
    }
    Ok(e)
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].tok
    }

    fn line(&self) -> usize {
        self.toks[self.i].line
    }

    fn describe(&self) -> String {
        match self.peek() {
            Tok::Ident(s) => format!("`{s}`"),
            Tok::Int(n) | Tok::Real(n) => n.clone(),
            Tok::Str(s) => format!("{s:?}"),
            Tok::Sym(s) => format!("`{s}`"),
            Tok::Eof => "the end of the spec".to_string(),
        }
    }

    fn fail<T>(&self, wanted: &str) -> R<T> {
        Err(Diag::new(self.line(), format!("expected {wanted}, found {}", self.describe())))
    }

    fn ident(&mut self, wanted: &str) -> R<String> {
        if let Tok::Ident(s) = self.peek() {
            let s = s.clone();
            self.i += 1;
            Ok(s)
        } else {
            self.fail(wanted)
        }
    }

    fn name(&mut self, wanted: &str) -> R<String> {
        let line = self.line();
        let s = self.ident(wanted)?;
        if is_reserved(&s) {
            return Err(Diag::new(line, format!("`{s}` is a reserved word and cannot be used as a name")));
        }
        if s == "_" {
            return Err(Diag::new(line, "`_` stands for any value in a pattern and cannot be used as a name".to_string()));
        }
        if Num::from_name(&s).is_some() {
            return Err(Diag::new(line, format!("`{s}` is the name of a type and cannot be used as a name")));
        }
        Ok(s)
    }

    fn sym(&mut self, s: &'static str) -> R<()> {
        if *self.peek() == Tok::Sym(s) {
            self.i += 1;
            Ok(())
        } else {
            self.fail(&format!("`{s}`"))
        }
    }

    fn eat_sym(&mut self, s: &'static str) -> bool {
        let hit = *self.peek() == Tok::Sym(s);
        if hit {
            self.i += 1;
        }
        hit
    }

    fn starts_with_capital(&self) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s.starts_with(|c: char| c.is_ascii_uppercase()))
    }

    /// Whether the next two tokens are a name and the given symbol.
    fn name_then(&self, s: &'static str) -> bool {
        matches!(self.peek(), Tok::Ident(_)) && self.toks.get(self.i + 1).is_some_and(|t| t.tok == Tok::Sym(s))
    }

    fn eat_word(&mut self, w: &str) -> bool {
        let hit = matches!(self.peek(), Tok::Ident(s) if s == w);
        if hit {
            self.i += 1;
        }
        hit
    }

    fn word(&mut self, w: &str) -> R<()> {
        if self.eat_word(w) {
            Ok(())
        } else {
            self.fail(&format!("`{w}`"))
        }
    }

    // term Force: f32, 0.0..100.0
    // term Row: text, 6..6 chars of ".#"
    // term Grid: list of Row, 1..6 items
    fn term(&mut self, line: usize) -> R<TermDecl> {
        let name = self.name("a term name")?;
        self.sym(":")?;
        // term Token: Name(text) | Int(int)      A case starts with a capital.
        let leading = self.eat_sym("|");
        if leading || self.starts_with_capital() {
            let mut cases = Vec::new();
            loop {
                let case_line = self.line();
                let case = self.name("a case name")?;
                let (mut fields, mut names) = (Vec::new(), Vec::new());
                if self.eat_sym("(") {
                    loop {
                        // term State: Reading(fence: Fence, line: int)      A value may be named.
                        if self.name_then(":") {
                            names.push(self.name("a field name")?);
                            self.sym(":")?;
                        }
                        fields.push(self.type_ref("a type or term name")?);
                        if self.eat_sym(")") {
                            break;
                        }
                        self.sym(",")?;
                    }
                }
                if !names.is_empty() && names.len() != fields.len() {
                    return Err(Diag::new(case_line, format!("case `{case}` must name all of its values or none of them")));
                }
                cases.push(CaseDecl { name: case, fields, names });
                if !self.eat_sym("|") {
                    return Ok(TermDecl { name, base: String::new(), cases, range: None, alphabet: None, tol: None, line });
                }
            }
        }
        let base = self.type_ref("a type: number, integer, real, text, bool, a list, or cases")?;
        let mut range = None;
        let mut tol = None;
        // term Speed: real, 0..90, within 0.01      The tolerance comes last.
        if self.eat_sym(",") && self.eat_word("within") {
            tol = Some(self.tolerance()?);
        } else if self.toks[self.i - 1].tok == Tok::Sym(",") {
            let lo = self.bound()?;
            self.sym("..")?;
            let hi = self.bound()?;
            if !self.eat_word("chars") {
                self.eat_word("items");
            }
            range = Some((lo, hi));
        }
        let mut alphabet = None;
        if self.eat_word("of") {
            let Tok::Str(allowed) = self.peek().clone() else {
                return self.fail("the allowed characters, in quotes");
            };
            self.i += 1;
            alphabet = Some(allowed);
        }
        if tol.is_none() && range.is_some() && self.eat_sym(",") {
            self.word("within")?;
            tol = Some(self.tolerance()?);
        }
        Ok(TermDecl { name, base, cases: Vec::new(), range, alphabet, tol, line })
    }

    /// What follows `within`: one written number above zero, and perhaps `%`.
    fn tolerance(&mut self) -> R<Tol> {
        let line = self.line();
        let text = match self.peek() {
            Tok::Int(n) | Tok::Real(n) => n.clone(),
            _ => return self.fail("how close, as one written number above zero"),
        };
        self.i += 1;
        let amount = Written { negative: false, text };
        if amount.is_zero() {
            return Err(Diag::new(line, "a tolerance must be above zero; a sized type such as f64 is compared exactly".to_string()));
        }
        Ok(Tol { amount, share: self.eat_sym("%") })
    }

    /// A type name, or `list of NAME`.
    fn type_ref(&mut self, wanted: &str) -> R<String> {
        let name = self.ident(wanted)?;
        if name == "list" && matches!(self.peek(), Tok::Ident(s) if s == "of") {
            self.i += 1;
            let inner = self.type_ref("the type of the list's items")?;
            return Ok(format!("list of {inner}"));
        }
        Ok(name)
    }

    fn bound(&mut self) -> R<Written> {
        let negative = self.eat_sym("-");
        let text = match self.peek() {
            Tok::Int(n) | Tok::Real(n) => n.clone(),
            _ => return self.fail("a number"),
        };
        self.i += 1;
        Ok(Written { negative, text })
    }

    fn typed_names(&mut self, what: &str) -> R<Vec<(String, String)>> {
        let mut out = Vec::new();
        loop {
            let n = self.name(what)?;
            self.sym(":")?;
            let t = self.type_ref("a type or term name")?;
            out.push((n, t));
            if !self.eat_sym(",") {
                return Ok(out);
            }
        }
    }

    // requirement slam_distance(force: Force, mass: Mass) -> Tiles = floor(force / mass)
    fn requirement(&mut self, line: usize, helper: bool) -> R<ReqDecl> {
        let name = self.name("a requirement name")?;
        self.sym("(")?;
        let params = if *self.peek() == Tok::Sym(")") { Vec::new() } else { self.typed_names("a parameter name")? };
        self.sym(")")?;
        self.sym("->")?;
        let ret = self.type_ref("a result type")?;
        // define digit_at(digits: text, place: int) -> int where place < len(digits) = ...
        let cond = if self.eat_word("where") { Some(self.expr()?) } else { None };
        // requirement tokens(source: Source) -> Lexed in python
        let body = if self.eat_word("in") {
            self.word("python")?;
            Expr { kind: Kind::Host, line }
        } else {
            self.sym("=")?;
            self.expr()?
        };
        Ok(ReqDecl { name, params, ret, cond, body, line, helper })
    }

    // example greet("world") = "Hello, world!"
    // example greet("") is rejected
    fn example(&mut self, line: usize) -> R<ExampleDecl> {
        let name = self.name("a requirement name")?;
        self.sym("(")?;
        let args = self.args()?;
        let expect = if self.eat_word("is") {
            self.word("rejected")?;
            Expect::Rejected
        } else {
            self.sym("=")?;
            Expect::Value(self.expr()?)
        };
        Ok(ExampleDecl { name, args, expect, line })
    }

    // property for all force: Force, mass: Mass: slam_distance(force, mass) >= 0
    fn property(&mut self, line: usize) -> R<PropDecl> {
        self.word("for")?;
        self.word("all")?;
        let vars = self.typed_names("a variable name")?;
        self.sym(":")?;
        let body = self.expr()?;
        Ok(PropDecl { vars, body, line })
    }

    /// Arguments after an opening parenthesis, through the closing one.
    fn args(&mut self) -> R<Vec<Expr>> {
        let mut args = Vec::new();
        if self.eat_sym(")") {
            return Ok(args);
        }
        loop {
            args.push(self.expr()?);
            if self.eat_sym(")") {
                return Ok(args);
            }
            self.sym(",")?;
        }
    }

    fn expr(&mut self) -> R<Expr> {
        let line = self.line();
        if self.eat_word("if") {
            let c = self.expr()?;
            self.word("then")?;
            let t = self.expr()?;
            self.word("else")?;
            let f = self.expr()?;
            return Ok(Expr { kind: Kind::If(c.into(), t.into(), f.into()), line });
        }
        if self.eat_word("let") {
            // let Box(side) = shape else 0 in side      A capital starts a case to take apart.
            if self.starts_with_capital() {
                let pat = self.pattern()?;
                self.sym("=")?;
                let value = self.expr()?;
                let otherwise = if self.eat_word("else") { Some(Box::new(self.expr()?)) } else { None };
                self.word("in")?;
                let body = self.expr()?;
                return Ok(Expr { kind: Kind::LetCase(pat, value.into(), otherwise, body.into()), line });
            }
            let name = self.name("a name, or a case to take apart")?;
            self.sym("=")?;
            let value = self.expr()?;
            if matches!(self.peek(), Tok::Ident(s) if s == "else") {
                return Err(Diag::new(
                    self.line(),
                    format!("`let {name} = ...` always gives `{name}` a value, so it takes no `else`"),
                ));
            }
            self.word("in")?;
            let body = self.expr()?;
            return Ok(Expr { kind: Kind::Let(name, value.into(), body.into()), line });
        }
        if self.eat_word("match") {
            let subject = self.expr()?;
            let mut arms = Vec::new();
            let mut otherwise = None;
            while self.eat_sym("|") {
                let arm_line = self.line();
                if self.eat_word("else") {
                    self.sym("->")?;
                    otherwise = Some(Box::new(self.expr()?));
                    break;
                }
                // | Dot | Box(_) -> ...      Patterns that share a branch.
                let mut pats = vec![self.pattern()?];
                while self.eat_sym("|") {
                    if matches!(self.peek(), Tok::Ident(s) if s == "else") {
                        return self.fail("a pattern; `else` is a branch of its own");
                    }
                    pats.push(self.pattern()?);
                }
                self.sym("->")?;
                let body = self.expr()?;
                arms.push(Arm { pats, body, line: arm_line });
            }
            if arms.is_empty() && otherwise.is_none() {
                return self.fail("`|` and the first case of the match");
            }
            return Ok(Expr { kind: Kind::Match(subject.into(), arms, otherwise), line });
        }
        self.binary(0)
    }

    /// What a branch of a `match` starts with, or what a `let` takes apart:
    /// `_`, a name, an Integer, a text, a bool, or a case holding more patterns.
    fn pattern(&mut self) -> R<Pat> {
        const WANTED: &str = "a pattern: a case, a name, `_`, an Integer, a text, true or false";
        let line = self.line();
        let negative = self.eat_sym("-");
        let pat = match self.peek().clone() {
            Tok::Int(n) => {
                let n = Int::parse(&n).unwrap_or(Int::Small(0));
                Pat::Lit(Value::Int(if negative { n.neg() } else { n }))
            }
            // The checker turns this away: a Real in a pattern would be an equality.
            Tok::Real(x) => Pat::Lit(Value::Real(x.parse().unwrap_or(0.0))),
            _ if negative => return self.fail("a number"),
            Tok::Str(s) => Pat::Lit(Value::Text(s)),
            Tok::Ident(s) if s == "true" => Pat::Lit(Value::Bool(true)),
            Tok::Ident(s) if s == "false" => Pat::Lit(Value::Bool(false)),
            Tok::Ident(s) if s == "_" => Pat::Any,
            Tok::Ident(s) if is_reserved(&s) => return self.fail(WANTED),
            Tok::Ident(s) if self.starts_with_capital() => {
                self.i += 1;
                let mut inner = Vec::new();
                if self.eat_sym("(") {
                    loop {
                        if self.name_then(":") {
                            return Err(Diag::new(
                                self.line(),
                                format!("the values of `{s}` are taken apart by position, not by field name"),
                            ));
                        }
                        inner.push(self.pattern()?);
                        if self.eat_sym(")") {
                            break;
                        }
                        self.sym(",")?;
                    }
                }
                return Ok(Pat::Case(s, inner));
            }
            Tok::Ident(s) => {
                self.i += 1;
                if *self.peek() == Tok::Sym("(") {
                    return Err(Diag::new(line, format!("`{s}` is not a case: a case starts with a capital letter")));
                }
                return Ok(Pat::Name(s));
            }
            Tok::Sym("[") => return Err(Diag::new(line, "a pattern cannot hold a list".to_string())),
            _ => return self.fail(WANTED),
        };
        self.i += 1;
        Ok(pat)
    }

    /// (operator, precedence, right-associative)
    fn peek_op(&self) -> Option<(Op, u8, bool)> {
        Some(match self.peek() {
            Tok::Ident(s) if s == "implies" => (Op::Implies, 1, true),
            Tok::Ident(s) if s == "or" => (Op::Or, 2, false),
            Tok::Ident(s) if s == "and" => (Op::And, 3, false),
            Tok::Sym("==") => (Op::Eq, 5, false),
            Tok::Sym("!=") => (Op::Ne, 5, false),
            Tok::Sym("<") => (Op::Lt, 5, false),
            Tok::Sym("<=") => (Op::Le, 5, false),
            Tok::Sym(">") => (Op::Gt, 5, false),
            Tok::Sym(">=") => (Op::Ge, 5, false),
            Tok::Sym("++") => (Op::Concat, 6, false),
            Tok::Sym("+") => (Op::Add, 7, false),
            Tok::Sym("-") => (Op::Sub, 7, false),
            Tok::Sym("*") => (Op::Mul, 8, false),
            Tok::Sym("/") => (Op::Div, 8, false),
            Tok::Ident(s) if s == "div" => (Op::FloorDiv, 8, false),
            Tok::Ident(s) if s == "mod" => (Op::Mod, 8, false),
            Tok::Ident(s) if s == "quot" => (Op::Quot, 8, false),
            Tok::Ident(s) if s == "rem" => (Op::Rem, 8, false),
            _ => return None,
        })
    }

    fn binary(&mut self, min: u8) -> R<Expr> {
        let mut lhs = self.unary()?;
        loop {
            // a + 1 within 0.01 of b * 2      Binds as the comparisons do.
            if min <= 5 && matches!(self.peek(), Tok::Ident(s) if s == "within") {
                let line = self.line();
                self.i += 1;
                let tol = self.tolerance()?;
                self.word("of")?;
                let rhs = self.binary(6)?;
                lhs = Expr { kind: Kind::Within(lhs.into(), tol, rhs.into()), line };
                continue;
            }
            let Some((op, prec, right)) = self.peek_op() else { break };
            if prec < min {
                break;
            }
            let line = self.line();
            self.i += 1;
            let rhs = self.binary(if right { prec } else { prec + 1 })?;
            lhs = Expr { kind: Kind::Bin(op, lhs.into(), rhs.into()), line };
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> R<Expr> {
        let line = self.line();
        if self.eat_word("not") {
            // Binds looser than comparisons, tighter than `and`.
            let e = self.binary(4)?;
            return Ok(Expr { kind: Kind::Not(e.into()), line });
        }
        if self.eat_sym("-") {
            let e = self.unary()?;
            // A minus sign in front of a written number is part of it.
            let kind = match e.kind {
                Kind::Num(w) => Kind::Num(Written { negative: !w.negative, text: w.text }),
                _ => Kind::Neg(e.into()),
            };
            return Ok(Expr { kind, line });
        }
        self.postfix()
    }

    /// A value followed by any number of `.field`, then perhaps one
    /// `with field = x, ...`. Both bind more tightly than any operator.
    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            let line = self.line();
            if self.eat_sym(".") {
                let field = self.name("a field name after `.`")?;
                e = Expr { kind: Kind::Field(e.into(), field), line };
            } else if self.eat_word("with") {
                let mut fields = Vec::new();
                loop {
                    let field = self.name("a field name after `with`")?;
                    self.sym("=")?;
                    // Each new value reaches as far right as it can.
                    fields.push((field, self.expr()?));
                    // After a comma, a name and an `=` are the next field.
                    // Any other comma belongs to whatever this copy sits in.
                    if *self.peek() == Tok::Sym(",") && self.toks.get(self.i + 1).is_some_and(|t| matches!(t.tok, Tok::Ident(_)))
                        && self.toks.get(self.i + 2).is_some_and(|t| t.tok == Tok::Sym("="))
                    {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                return Ok(Expr { kind: Kind::With(e.into(), fields), line });
            } else {
                return Ok(e);
            }
        }
    }

    fn primary(&mut self) -> R<Expr> {
        let line = self.line();
        let kind = match self.peek().clone() {
            Tok::Int(text) | Tok::Real(text) => Kind::Num(Written { negative: false, text }),
            Tok::Str(s) => Kind::Lit(Value::Text(s)),
            Tok::Sym("(") => {
                self.i += 1;
                let e = self.expr()?;
                self.sym(")")?;
                return Ok(e);
            }
            Tok::Sym("[") => {
                self.i += 1;
                let mut items = Vec::new();
                while !self.eat_sym("]") {
                    if !items.is_empty() {
                        self.sym(",")?;
                    }
                    items.push(self.expr()?);
                }
                return Ok(Expr { kind: Kind::List(items), line });
            }
            Tok::Ident(s) if s == "true" => Kind::Lit(Value::Bool(true)),
            Tok::Ident(s) if s == "false" => Kind::Lit(Value::Bool(false)),
            Tok::Ident(s) if is_reserved(&s) => return self.fail("a value"),
            Tok::Ident(s) if s == "_" => {
                return Err(Diag::new(line, "`_` stands for any value in a pattern; it is not a value itself".to_string()))
            }
            Tok::Ident(s) => {
                self.i += 1;
                if self.eat_sym("(") {
                    if self.name_then(":") {
                        return Err(Diag::new(
                            self.line(),
                            format!("the values of `{s}` are given by position, not by field name"),
                        ));
                    }
                    let args = self.args()?;
                    return Ok(Expr { kind: Kind::Call(s, args), line });
                }
                return Ok(Expr { kind: Kind::Var(s), line });
            }
            _ => return self.fail("a value"),
        };
        self.i += 1;
        Ok(Expr { kind, line })
    }
}
