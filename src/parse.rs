//! Recursive-descent parser. Every item starts with a keyword, so one token of
//! lookahead is enough.

use crate::ast::*;
use crate::lex::{lex, Tok, Token};

const RESERVED: [&str; 19] = [
    "term", "requirement", "define", "example", "property", "for", "all", "if", "then", "else", "let", "in",
    "and", "or", "not", "implies", "is", "rejected", "match",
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
            Tok::Int(n) => n.to_string(),
            Tok::Float(x) => format!("{x:?}"),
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
        if leading || matches!(self.peek(), Tok::Ident(s) if s.starts_with(|c: char| c.is_ascii_uppercase())) {
            let mut cases = Vec::new();
            loop {
                let case = self.name("a case name")?;
                let mut fields = Vec::new();
                if self.eat_sym("(") {
                    loop {
                        fields.push(self.type_ref("a type or term name")?);
                        if self.eat_sym(")") {
                            break;
                        }
                        self.sym(",")?;
                    }
                }
                cases.push(CaseDecl { name: case, fields });
                if !self.eat_sym("|") {
                    return Ok(TermDecl { name, base: String::new(), cases, range: None, alphabet: None, line });
                }
            }
        }
        let base = self.type_ref("a type: int, f32, text, bool, a list, or cases")?;
        let mut range = None;
        if self.eat_sym(",") {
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
        Ok(TermDecl { name, base, cases: Vec::new(), range, alphabet, line })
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

    fn bound(&mut self) -> R<Value> {
        let negative = self.eat_sym("-");
        let v = match self.peek() {
            Tok::Int(n) => Value::Int(if negative { -*n } else { *n }),
            Tok::Float(x) => Value::F32(if negative { -*x } else { *x }),
            _ => return self.fail("a number"),
        };
        self.i += 1;
        Ok(v)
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
        // requirement tokens(source: Source) -> Lexed in python
        let body = if self.eat_word("in") {
            self.word("python")?;
            Expr { kind: Kind::Host, line }
        } else {
            self.sym("=")?;
            self.expr()?
        };
        Ok(ReqDecl { name, params, ret, body, line, helper })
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
            let name = self.name("a name")?;
            self.sym("=")?;
            let value = self.expr()?;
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
                let case = self.name("a case name or `else`")?;
                let mut binds = Vec::new();
                if self.eat_sym("(") {
                    loop {
                        binds.push(self.name("a name for this value")?);
                        if self.eat_sym(")") {
                            break;
                        }
                        self.sym(",")?;
                    }
                }
                self.sym("->")?;
                let body = self.expr()?;
                arms.push(Arm { case, binds, body, line: arm_line });
            }
            if arms.is_empty() && otherwise.is_none() {
                return self.fail("`|` and the first case of the match");
            }
            return Ok(Expr { kind: Kind::Match(subject.into(), arms, otherwise), line });
        }
        self.binary(0)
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
            Tok::Sym("%") => (Op::Rem, 8, false),
            _ => return None,
        })
    }

    fn binary(&mut self, min: u8) -> R<Expr> {
        let mut lhs = self.unary()?;
        while let Some((op, prec, right)) = self.peek_op() {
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
            let kind = match e.kind {
                Kind::Lit(Value::Int(n)) => Kind::Lit(Value::Int(-n)),
                Kind::Lit(Value::F32(x)) => Kind::Lit(Value::F32(-x)),
                _ => Kind::Neg(e.into()),
            };
            return Ok(Expr { kind, line });
        }
        self.primary()
    }

    fn primary(&mut self) -> R<Expr> {
        let line = self.line();
        let kind = match self.peek().clone() {
            Tok::Int(n) => Kind::Lit(Value::Int(n)),
            Tok::Float(x) => Kind::Lit(Value::F32(x)),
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
            Tok::Ident(s) => {
                self.i += 1;
                if self.eat_sym("(") {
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
