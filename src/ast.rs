//! The data the rest of the tool passes around: values, types and syntax trees.

use crate::num::{self, Int, Num, Written};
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
    /// An Integer, of any size. Every type for an Integer holds one this way.
    Int(Int),
    /// A plain Real, worked out in 64 bits.
    Real(f64),
    F32(f32),
    F64(f64),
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
            Value::Int(_) => Base::Num(Num::Integer),
            Value::Real(_) => Base::Num(Num::Real),
            Value::F32(_) => Base::Num(Num::F32),
            Value::F64(_) => Base::Num(Num::F64),
            Value::Text(_) => Base::Text,
            Value::Bool(_) => Base::Bool,
            Value::List(_) => Base::list(Base::Any),
            Value::Case(..) => Base::Any,
        }
    }

    pub fn int(n: i64) -> Value {
        Value::Int(Int::Small(n))
    }

    pub fn count(n: usize) -> Value {
        Value::Int(Int::from_usize(n))
    }

    /// Exact agreement: a Real is compared by its bits, not as a number.
    pub fn same(&self, other: &Value) -> bool {
        let all = |a: &[Value], b: &[Value]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y));
        match (self, other) {
            (Value::F32(a), Value::F32(b)) => a.to_bits() == b.to_bits(),
            (Value::F64(a), Value::F64(b)) | (Value::Real(a), Value::Real(b)) => a.to_bits() == b.to_bits(),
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
            Value::Real(x) => (6u8, x.to_bits()).hash(h),
            Value::F64(x) => (7u8, x.to_bits()).hash(h),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let joined = |items: &[Value]| items.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::F32(x) => write!(f, "{x:?}"),
            Value::F64(x) | Value::Real(x) => write!(f, "{x:?}"),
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
    /// One of the fourteen types for a number.
    Num(Num),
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
            "text" => Some(Base::Text),
            "bool" => Some(Base::Bool),
            _ => Num::from_name(name).map(Base::Num),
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

    pub const INTEGER: Base = Base::Num(Num::Integer);

    /// The type for a number this is, if it is one.
    pub fn num(&self) -> Option<Num> {
        match self {
            Base::Num(k) => Some(*k),
            _ => None,
        }
    }
}

/// How close is close enough: an amount, or so many hundredths of the
/// number on the right.
#[derive(Clone, Debug, PartialEq)]
pub struct Tol {
    pub amount: Written,
    pub share: bool,
}

impl Tol {
    /// Whether `left` is within the tolerance of `right`. Both are numbers.
    pub fn holds(&self, left: &Value, right: &Value) -> bool {
        match (num::Ratio::of(left), num::Ratio::of(right)) {
            (Some(l), Some(r)) => num::near(&l, &self.amount.ratio(), self.share, &r),
            _ => false,
        }
    }
}

impl fmt::Display for Tol {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "within {}{}", self.amount, if self.share { "%" } else { "" })
    }
}

impl fmt::Display for Base {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Base::Num(k) => f.write_str(k.name()),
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
    /// For a Real or a Number, how close an answer must be to match.
    pub tol: Option<Tol>,
}

/// One case of a term: `Add(Expr, Expr)`.
pub struct CaseDef {
    pub name: String,
    pub term: String,
    pub fields: Vec<Type>,
    /// The name of each value, if the case names them. Empty if it does not.
    pub names: Vec<String>,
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

    /// The one case of a term, if it has exactly one. Only then does a value
    /// of the term have fields that can be read with a dot.
    pub fn only(&self, term: &str) -> Option<&CaseDef> {
        let mut found = self.all.iter().filter(|c| c.term == term);
        found.next().filter(|_| found.next().is_none())
    }

    /// How deep the smallest value of a type nests: 0 unless it must hold a case.
    pub fn rank(&self, ty: &Type) -> usize {
        match &ty.base {
            Base::Case(term) => self.ranks.iter().find(|(t, _)| **t == **term).map_or(ENDLESS, |(_, r)| *r),
            // A list may be empty unless its term says otherwise.
            Base::List(_) => match (&ty.lo, &ty.elem) {
                (Some(Value::Int(lo)), Some(elem)) if !lo.is_zero() => self.rank(elem),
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
        Type { name: base.to_string(), base, lo: None, hi: None, line: 0, elem, alphabet: None, cases: None, tol: None }
    }

    pub fn bounded(&self) -> bool {
        self.lo.is_some()
    }

    /// Whether a value belongs to the type: it is the right sort of value,
    /// and within what the term says.
    pub fn admits(&self, v: &Value, cases: &Cases) -> bool {
        let in_count = |n: usize| match (&self.lo, &self.hi) {
            (Some(Value::Int(l)), Some(Value::Int(h))) => *l <= Int::from_usize(n) && Int::from_usize(n) <= *h,
            _ => true,
        };
        let in_range = || match (&self.lo, &self.hi) {
            (Some(l), Some(h)) => num::order(l, v).is_some_and(|o| o.is_le()) && num::order(v, h).is_some_and(|o| o.is_le()),
            _ => true,
        };
        match (v, &self.base) {
            (Value::Int(n), Base::Num(k)) => k.holds(n) && in_range(),
            (Value::Real(d), Base::Num(Num::Real | Num::Number)) => d.is_finite() && in_range(),
            (Value::F32(x), Base::Num(Num::F32)) => x.is_finite() && in_range(),
            (Value::F64(d), Base::Num(Num::F64)) => d.is_finite() && in_range(),
            (Value::Text(s), Base::Text) => {
                in_count(s.chars().count())
                    && self.alphabet.as_ref().is_none_or(|allowed| s.chars().all(|c| allowed.contains(c)))
            }
            (Value::List(items), Base::List(_) | Base::Any) => {
                in_count(items.len())
                    && self.elem.as_ref().is_none_or(|elem| items.iter().all(|v| elem.admits(v, cases)))
            }
            (Value::Case(name, values), Base::Case(term)) => cases.find(name).is_some_and(|case| {
                *case.term == **term
                    && case.fields.len() == values.len()
                    && case.fields.iter().zip(values.iter()).all(|(f, v)| f.admits(v, cases))
            }),
            (Value::Bool(_), Base::Bool) => true,
            (_, Base::Any) => true,
            _ => false,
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
        let tol = self.tol.as_ref().map(|t| format!(", {t}")).unwrap_or_default();
        format!("{kind}{range}{alphabet}{tol}")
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
    /// A number as written, which has yet to meet a type. The checker
    /// settles each one, so none is left when a body is worked out.
    Num(Written),
    /// `left within 0.5 of right`, or `within 10% of`.
    Within(Box<Expr>, Tol, Box<Expr>),
    /// A move between types that the checker found, to be done to the value.
    Conv(Conv, Box<Expr>),
    Var(String),
    Call(String, Vec<Expr>),
    List(Vec<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Let(String, Box<Expr>, Box<Expr>),
    /// `let Case(a, b) = value else otherwise in body`. The `else` may be
    /// left out when the pattern cannot fail.
    LetCase(Pat, Box<Expr>, Option<Box<Expr>>, Box<Expr>),
    /// `value.field`
    Field(Box<Expr>, String),
    /// `value with field = x, other = y`
    With(Box<Expr>, Vec<(String, Expr)>),
    /// The body is the Python function of the same name in the file's python
    /// blocks. Only for checking Shall against its own requirements.
    Host,
    /// `match e | Case(a, b) -> ... | else -> ...`
    Match(Box<Expr>, Vec<Arm>, Option<Box<Expr>>),
}

/// What is done to a number when it is used as another type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Conv {
    /// As the plain Real equal to it. A fault when an Integer has none.
    Real,
    /// A number of 32 bits as the same number in 64.
    F64,
    /// As a Number: an Integer stays one and a Real of either size is a Real.
    Number,
    /// A Number as an Integer. A fault when it turns out to be a Real.
    Integer,
    /// As a Natural. A fault when it is a Real or is below zero.
    Natural,
    /// The answer of a sized type for an Integer, which must fit it.
    Fit(Num),
}

/// The shape a value must have for a branch to be taken.
#[derive(Clone, Debug)]
pub enum Pat {
    /// `_`: fits anything and names nothing.
    Any,
    /// Fits anything and names it.
    Name(String),
    /// An Integer, a text or a bool: fits the value equal to it.
    Lit(Value),
    /// A case, with a pattern for each value it carries.
    Case(String, Vec<Pat>),
}

impl Pat {
    /// Whether the pattern looks inside nothing: a case with a name or an
    /// underscore for each value. Such a pattern fits every value of its case.
    pub fn plain(&self) -> bool {
        matches!(self, Pat::Case(_, inner) if inner.iter().all(|p| matches!(p, Pat::Any | Pat::Name(_))))
    }

    /// Every name the pattern gives, in the order written.
    pub fn names<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Pat::Name(name) => out.push(name),
            Pat::Case(_, inner) => inner.iter().for_each(|p| p.names(out)),
            Pat::Any | Pat::Lit(_) => {}
        }
    }
}

/// One branch of a match: the patterns that share it, and the result.
#[derive(Clone, Debug)]
pub struct Arm {
    pub pats: Vec<Pat>,
    pub body: Expr,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    /// `/`, the true quotient.
    Div,
    /// `div` and `mod` round down; `quot` and `rem` round toward zero.
    FloorDiv,
    Mod,
    Quot,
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
            Op::FloorDiv => "div",
            Op::Mod => "mod",
            Op::Quot => "quot",
            Op::Rem => "rem",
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
    /// The type of each value the case carries, as written.
    pub fields: Vec<String>,
    /// The name of each value, when the case names them: all or none.
    pub names: Vec<String>,
}

pub struct TermDecl {
    pub name: String,
    /// A base type name, or "list of NAME". Empty for a term with cases.
    pub base: String,
    pub cases: Vec<CaseDecl>,
    pub range: Option<(Written, Written)>,
    pub alphabet: Option<String>,
    pub tol: Option<Tol>,
    pub line: usize,
}

pub struct ReqDecl {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub ret: String,
    /// The condition after `where`, which every call must keep.
    pub cond: Option<Expr>,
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
