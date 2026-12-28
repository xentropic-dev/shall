//! The data the rest of the tool passes around: values, types and syntax trees.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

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

/// What a list can hold. Lists of lists are not supported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elem {
    Int,
    F32,
    Text,
    Bool,
}

impl Elem {
    pub fn base(self) -> Base {
        match self {
            Elem::Int => Base::Int,
            Elem::F32 => Base::F32,
            Elem::Text => Base::Text,
            Elem::Bool => Base::Bool,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    F32(f32),
    Text(String),
    Bool(bool),
    List(Elem, Rc<Vec<Value>>),
}

impl Value {
    pub fn base(&self) -> Base {
        match self {
            Value::Int(_) => Base::Int,
            Value::F32(_) => Base::F32,
            Value::Text(_) => Base::Text,
            Value::Bool(_) => Base::Bool,
            Value::List(elem, _) => Base::List(*elem),
        }
    }

    /// Exact agreement: floats are compared by bit pattern, not numerically.
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::F32(a), Value::F32(b)) => a.to_bits() == b.to_bits(),
            (Value::List(_, a), Value::List(_, b)) => {
                // The same list passed down a recursion is recognised without looking inside.
                Rc::ptr_eq(a, b) || (a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.same(y)))
            }
            _ => self == other,
        }
    }

    /// Hashes consistently with `same`.
    pub fn hash_into<H: Hasher>(&self, h: &mut H) {
        match self {
            Value::Int(n) => (0u8, n).hash(h),
            Value::F32(x) => (1u8, x.to_bits()).hash(h),
            Value::Text(s) => (2u8, s).hash(h),
            Value::Bool(b) => (3u8, b).hash(h),
            // Only the length: hashing a long list on every call would cost more
            // than the lookup saves, and one question rarely involves many lists
            // of the same length.
            Value::List(_, items) => (4u8, items.len()).hash(h),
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
            Value::List(_, items) => {
                let parts: Vec<String> = items.iter().map(|v| v.to_string()).collect();
                write!(f, "[{}]", parts.join(", "))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Int,
    F32,
    Text,
    Bool,
    List(Elem),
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

    /// This type as a list element, unless it is itself a list.
    pub fn scalar(self) -> Option<Elem> {
        match self {
            Base::Int => Some(Elem::Int),
            Base::F32 => Some(Elem::F32),
            Base::Text => Some(Elem::Text),
            Base::Bool => Some(Elem::Bool),
            Base::List(_) => None,
        }
    }
}

impl fmt::Display for Base {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Base::Int => f.write_str("int"),
            Base::F32 => f.write_str("f32"),
            Base::Text => f.write_str("text"),
            Base::Bool => f.write_str("bool"),
            Base::List(elem) => write!(f, "list of {}", elem.base()),
        }
    }
}

/// A base type, optionally narrowed by a term.
#[derive(Clone, Debug)]
pub struct Type {
    pub name: String,
    pub base: Base,
    /// The range of a number, the character count of a text or the item count of a list.
    pub lo: Option<Value>,
    pub hi: Option<Value>,
    /// Where the term is declared; 0 for the built-in types.
    pub line: usize,
    /// For a list, the type of each item.
    pub elem: Option<Box<Type>>,
    /// For a text, the only characters allowed.
    pub alphabet: Option<String>,
}

impl Type {
    pub fn plain(base: Base) -> Type {
        let elem = match base {
            Base::List(e) => Some(Box::new(Type::plain(e.base()))),
            _ => None,
        };
        Type { name: base.to_string(), base, lo: None, hi: None, line: 0, elem, alphabet: None }
    }

    pub fn bounded(&self) -> bool {
        self.lo.is_some()
    }

    /// Whether a value of the right base type satisfies the term.
    pub fn admits(&self, v: &Value) -> bool {
        let in_count = |n: usize| match (&self.lo, &self.hi) {
            (Some(Value::Int(l)), Some(Value::Int(h))) => *l <= n as i64 && n as i64 <= *h,
            _ => true,
        };
        match (v, &self.lo, &self.hi) {
            (Value::Int(x), Some(Value::Int(l)), Some(Value::Int(h))) => l <= x && x <= h,
            (Value::F32(x), Some(Value::F32(l)), Some(Value::F32(h))) => l <= x && x <= h,
            (Value::Text(s), _, _) => {
                in_count(s.chars().count())
                    && self.alphabet.as_ref().is_none_or(|allowed| s.chars().all(|c| allowed.contains(c)))
            }
            (Value::List(_, items), _, _) => {
                in_count(items.len()) && self.elem.as_ref().is_none_or(|elem| items.iter().all(|v| elem.admits(v)))
            }
            _ => true,
        }
    }

    /// The type as written after the colon in a declaration.
    fn written(&self) -> String {
        let kind = match (&self.base, &self.elem) {
            (Base::List(_), Some(elem)) => format!("list of {}", elem.name),
            _ => self.base.to_string(),
        };
        let unit = match self.base {
            Base::Text => " chars",
            Base::List(_) => " items",
            _ => "",
        };
        let range = match (&self.lo, &self.hi) {
            (Some(lo), Some(hi)) => format!(", {lo}..{hi}{unit}"),
            _ => String::new(),
        };
        let alphabet = self.alphabet.as_ref().map(|a| format!(" of {a:?}")).unwrap_or_default();
        format!("{kind}{range}{alphabet}")
    }

    /// The declaration as it would be written in a spec.
    pub fn declaration(&self) -> String {
        format!("term {}: {}", self.name, self.written())
    }

    pub fn describe(&self) -> String {
        if self.lo.is_some() || self.alphabet.is_some() || self.line > 0 {
            format!("{} ({})", self.name, self.written())
        } else {
            self.name.clone()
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
    List(Vec<Expr>),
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
    Rem,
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
            Op::Rem => "%",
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
    /// A base type name, or "list of NAME".
    pub base: String,
    pub range: Option<(Value, Value)>,
    pub alphabet: Option<String>,
    pub line: usize,
}

pub struct ReqDecl {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub ret: String,
    pub body: Expr,
    pub line: usize,
    /// Written with `define`: usable in the spec, not asked of implementations.
    pub helper: bool,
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
