//! The data the rest of the tool passes around: values, types and syntax trees.

use std::fmt;

/// An error tied to a line of the Markdown file.
#[derive(Debug)]
pub struct Diag {
    pub line: usize,
    pub msg: String,
}

impl Diag {
    pub fn new(line: usize, msg: impl Into<String>) -> Diag {
        Diag { line, msg: msg.into() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    F32(f32),
    Text(String),
    Bool(bool),
}

impl Value {
    pub fn base(&self) -> Base {
        match self {
            Value::Int(_) => Base::Int,
            Value::F32(_) => Base::F32,
            Value::Text(_) => Base::Text,
            Value::Bool(_) => Base::Bool,
        }
    }

    /// Exact agreement: floats are compared by bit pattern, not numerically.
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::F32(a), Value::F32(b)) => a.to_bits() == b.to_bits(),
            _ => self == other,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::F32(x) => write!(f, "{x:?}"),
            Value::Text(s) => write!(f, "{s:?}"),
            Value::Bool(b) => write!(f, "{b}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Int,
    F32,
    Text,
    Bool,
}

impl Base {
    pub fn from_name(name: &str) -> Option<Base> {
        match name {
            "int" => Some(Base::Int),
            "f32" => Some(Base::F32),
            "text" => Some(Base::Text),
            "bool" => Some(Base::Bool),
            _ => None,
        }
    }
}

impl fmt::Display for Base {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Base::Int => "int",
            Base::F32 => "f32",
            Base::Text => "text",
            Base::Bool => "bool",
        })
    }
}

/// A base type, optionally narrowed by a term's range.
/// For text the range counts characters (Unicode scalar values).
#[derive(Clone, Debug)]
pub struct Type {
    pub name: String,
    pub base: Base,
    pub lo: Option<Value>,
    pub hi: Option<Value>,
    /// Where the term is declared; 0 for the built-in types.
    pub line: usize,
}

impl Type {
    pub fn plain(base: Base) -> Type {
        Type { name: base.to_string(), base, lo: None, hi: None, line: 0 }
    }

    /// The declaration as it would be written in a spec.
    pub fn declaration(&self) -> String {
        let base = self.base;
        match (&self.lo, &self.hi) {
            (Some(lo), Some(hi)) if base == Base::Text => format!("term {}: {base}, {lo}..{hi} chars", self.name),
            (Some(lo), Some(hi)) => format!("term {}: {base}, {lo}..{hi}", self.name),
            _ => format!("term {}: {base}", self.name),
        }
    }

    pub fn bounded(&self) -> bool {
        self.lo.is_some()
    }

    /// Whether a value of the right base type lies inside the range.
    pub fn admits(&self, v: &Value) -> bool {
        let (Some(lo), Some(hi)) = (&self.lo, &self.hi) else { return true };
        match (v, lo, hi) {
            (Value::Int(x), Value::Int(l), Value::Int(h)) => l <= x && x <= h,
            (Value::F32(x), Value::F32(l), Value::F32(h)) => l <= x && x <= h,
            (Value::Text(s), Value::Int(l), Value::Int(h)) => {
                let n = s.chars().count() as i64;
                *l <= n && n <= *h
            }
            _ => true,
        }
    }

    pub fn describe(&self) -> String {
        match (&self.lo, &self.hi) {
            (Some(lo), Some(hi)) if self.base == Base::Text => {
                format!("{} ({lo}..{hi} chars)", self.name)
            }
            (Some(lo), Some(hi)) => format!("{} ({lo}..{hi})", self.name),
            _ => self.name.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: Kind,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Lit(Value),
    Var(String),
    Call(String, Vec<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Let(String, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Implies,
}

impl Op {
    pub fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::Div => "/",
            Op::Concat => "++",
            Op::Eq => "==",
            Op::Ne => "!=",
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Gt => ">",
            Op::Ge => ">=",
            Op::And => "and",
            Op::Or => "or",
            Op::Implies => "implies",
        }
    }
}

// ---- what the parser produces, before names are resolved ----

pub struct TermDecl {
    pub name: String,
    pub base: String,
    pub range: Option<(Value, Value)>,
    pub line: usize,
}

pub struct ReqDecl {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub ret: String,
    pub body: Expr,
    pub line: usize,
}

pub enum Expect {
    Value(Expr),
    Rejected,
}

pub struct ExampleDecl {
    pub name: String,
    pub args: Vec<Expr>,
    pub expect: Expect,
    pub line: usize,
}

pub struct PropDecl {
    pub vars: Vec<(String, String)>,
    pub body: Expr,
    pub line: usize,
}

#[derive(Default)]
pub struct Spec {
    pub terms: Vec<TermDecl>,
    pub reqs: Vec<ReqDecl>,
    pub examples: Vec<ExampleDecl>,
    pub props: Vec<PropDecl>,
}
