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

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    F32(f32),
    Text(String),
    Bool(bool),
    List(Rc<Vec<Value>>),
    /// One case of a term, with the values it carries.
    Case(Rc<str>, Rc<Vec<Value>>),
}

impl Value {
    /// The type of a literal. Lists and cases are typed by the checker instead.
    pub fn base(&self) -> Base {
        match self {
            Value::Int(_) => Base::Int,
            Value::F32(_) => Base::F32,
            Value::Text(_) => Base::Text,
            Value::Bool(_) => Base::Bool,
            Value::List(_) => Base::list(Base::Any),
            Value::Case(..) => Base::Any,
        }
    }

    /// Exact agreement: floats are compared by bit pattern, not numerically.
    pub fn same(&self, other: &Value) -> bool {
        let all = |a: &[Value], b: &[Value]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y));
        match (self, other) {
            (Value::F32(a), Value::F32(b)) => a.to_bits() == b.to_bits(),
            // The same list passed down a recursion is recognised without looking inside.
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b) || all(a, b),
            (Value::Case(m, a), Value::Case(n, b)) => m == n && (Rc::ptr_eq(a, b) || all(a, b)),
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
            Value::List(items) => (4u8, items.len()).hash(h),
            Value::Case(name, _) => (5u8, name).hash(h),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let joined = |items: &[Value]| items.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::F32(x) => write!(f, "{x:?}"),
            Value::Text(s) => write!(f, "{s:?}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::List(items) => write!(f, "[{}]", joined(items)),
            Value::Case(name, values) if values.is_empty() => write!(f, "{name}"),
            Value::Case(name, values) => write!(f, "{name}({})", joined(values)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Base {
    Int,
    F32,
    Text,
    Bool,
    List(Rc<Base>),
    /// A term with cases, by the term's name.
    Case(Rc<str>),
    /// What the items of `[]` are: not yet known, so it agrees with anything.
    Any,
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

    pub fn list(item: Base) -> Base {
        Base::List(Rc::new(item))
    }

    /// The one type both can be, or None if they disagree.
    pub fn meet(&self, other: &Base) -> Option<Base> {
        match (self, other) {
            (Base::Any, b) | (b, Base::Any) => Some(b.clone()),
            (Base::List(a), Base::List(b)) => a.meet(b).map(Base::list),
            (a, b) if a == b => Some(a.clone()),
            _ => None,
        }
    }

    pub fn fits(&self, want: &Base) -> bool {
        self.meet(want).is_some()
    }
}

impl fmt::Display for Base {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Base::Int => f.write_str("int"),
            Base::F32 => f.write_str("f32"),
            Base::Text => f.write_str("text"),
            Base::Bool => f.write_str("bool"),
            Base::List(item) => write!(f, "list of {item}"),
            Base::Case(term) => f.write_str(term),
            Base::Any => f.write_str("anything"),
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
    /// For a term with cases, the cases as written. The cases themselves are in `Cases`.
    pub cases: Option<String>,
}

/// One case of a term: `Add(Expr, Expr)`.
pub struct CaseDef {
    pub name: String,
    pub term: String,
    pub fields: Vec<Type>,
    /// How deep the smallest value of this case nests.
    pub rank: usize,
}

/// Every case of every term. A term may contain itself, so a type refers to
/// its cases by name and they are looked up here.
#[derive(Default)]
pub struct Cases {
    pub all: Vec<CaseDef>,
    /// For each term with cases, how deep its smallest value nests.
    pub ranks: Vec<(String, usize)>,
}

/// The rank of a term no value of which could ever be finished.
pub const ENDLESS: usize = usize::MAX;

impl Cases {
    pub fn find(&self, name: &str) -> Option<&CaseDef> {
        // Case names start with a capital, which nothing else that can be called does.
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        self.all.iter().find(|c| c.name == name)
    }

    pub fn of<'a>(&'a self, term: &'a str) -> impl Iterator<Item = &'a CaseDef> {
        self.all.iter().filter(move |c| c.term == term)
    }

    /// How deep the smallest value of a type nests: 0 unless it must hold a case.
    pub fn rank(&self, ty: &Type) -> usize {
        match &ty.base {
            Base::Case(term) => self.ranks.iter().find(|(t, _)| **t == **term).map_or(ENDLESS, |(_, r)| *r),
            // A list may be empty unless its term says otherwise.
            Base::List(_) => match (&ty.lo, &ty.elem) {
                (Some(Value::Int(lo)), Some(elem)) if *lo > 0 => self.rank(elem),
                _ => 0,
            },
            _ => 0,
        }
    }
}

impl Type {
    pub fn plain(base: Base) -> Type {
        let elem = match &base {
            Base::List(item) => Some(Box::new(Type::plain((**item).clone()))),
            _ => None,
        };
        Type { name: base.to_string(), base, lo: None, hi: None, line: 0, elem, alphabet: None, cases: None }
    }

    pub fn bounded(&self) -> bool {
        self.lo.is_some()
    }

    /// Whether a value of the right base type satisfies the term.
    pub fn admits(&self, v: &Value, cases: &Cases) -> bool {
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
            (Value::List(items), _, _) => {
                in_count(items.len())
                    && self.elem.as_ref().is_none_or(|elem| items.iter().all(|v| elem.admits(v, cases)))
            }
            (Value::Case(name, values), _, _) => cases.find(name).is_some_and(|case| {
                case.fields.len() == values.len() && case.fields.iter().zip(values.iter()).all(|(f, v)| f.admits(v, cases))
            }),
            _ => true,
        }
    }

    /// The type as written after the colon in a declaration.
    fn written(&self) -> String {
        if let Some(cases) = &self.cases {
            return cases.clone();
        }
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
        if self.cases.is_none() && (self.lo.is_some() || self.alphabet.is_some() || self.line > 0) {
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
    /// The body is the Python function of the same name in the file's python
    /// blocks. Only for checking Shall against its own requirements.
    Host,
    /// `match e | Case(a, b) -> ... | else -> ...`
    Match(Box<Expr>, Vec<Arm>, Option<Box<Expr>>),
}

/// One branch of a match: a case, a name for each of its values, and the result.
#[derive(Clone, Debug)]
pub struct Arm {
    pub case: String,
    pub binds: Vec<String>,
    pub body: Expr,
    pub line: usize,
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

pub struct CaseDecl {
    pub name: String,
    pub fields: Vec<String>,
}

pub struct TermDecl {
    pub name: String,
    /// A base type name, or "list of NAME". Empty for a term with cases.
    pub base: String,
    pub cases: Vec<CaseDecl>,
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
