//! Numbers: the fourteen types, Integers of any size, and the exact work
//! between Integers and Reals. docs/reqs/numbers.req.md says what each gives.

use crate::ast::{Conv, Value};
use crate::big::Big;
use std::cmp::Ordering;
use std::fmt;

/// A type for a number. The first four are the plain types; the rest state
/// a size or a precision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Num {
    Number,
    Integer,
    Natural,
    Real,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
}

pub const NUMS: [(&str, Num); 14] = [
    ("number", Num::Number),
    ("integer", Num::Integer),
    ("natural", Num::Natural),
    ("real", Num::Real),
    ("i8", Num::I8),
    ("i16", Num::I16),
    ("i32", Num::I32),
    ("i64", Num::I64),
    ("u8", Num::U8),
    ("u16", Num::U16),
    ("u32", Num::U32),
    ("u64", Num::U64),
    ("f32", Num::F32),
    ("f64", Num::F64),
];

impl Num {
    pub fn from_name(name: &str) -> Option<Num> {
        NUMS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn name(self) -> &'static str {
        NUMS.iter().find(|(_, k)| *k == self).map_or("number", |(n, _)| n)
    }

    /// How many bits a sized type for an Integer has; 0 for every other type.
    pub fn width(self) -> u32 {
        match self {
            Num::I8 | Num::U8 => 8,
            Num::I16 | Num::U16 => 16,
            Num::I32 | Num::U32 => 32,
            Num::I64 | Num::U64 => 64,
            _ => 0,
        }
    }

    /// Whether the type can hold a number below zero.
    pub fn signed(self) -> bool {
        !matches!(self, Num::Natural | Num::U8 | Num::U16 | Num::U32 | Num::U64)
    }

    /// A type for a Real: plain, or of 32 or 64 bits.
    pub fn is_real(self) -> bool {
        matches!(self, Num::Real | Num::F32 | Num::F64)
    }

    /// A type for an Integer: plain or sized.
    pub fn is_whole(self) -> bool {
        !self.is_real() && self != Num::Number
    }

    pub fn is_sized(self) -> bool {
        self.width() > 0 || matches!(self, Num::F32 | Num::F64)
    }

    /// The smallest and the largest Integer a sized type holds.
    pub fn ends(self) -> Option<(Int, Int)> {
        let w = self.width();
        if w == 0 {
            return None;
        }
        Some(match (self.signed(), w) {
            (true, 64) => (Int::Small(i64::MIN), Int::Small(i64::MAX)),
            (true, _) => (Int::Small(-(1i64 << (w - 1))), Int::Small((1i64 << (w - 1)) - 1)),
            (false, 64) => (Int::Small(0), Int::from_u64(u64::MAX)),
            (false, _) => (Int::Small(0), Int::Small((1i64 << w) - 1)),
        })
    }

    /// Whether an Integer belongs to the type. It never belongs to a type for a Real.
    pub fn holds(self, n: &Int) -> bool {
        match self {
            Num::Number | Num::Integer => true,
            Num::Natural => !n.is_negative(),
            Num::Real | Num::F32 | Num::F64 => false,
            _ => match (n, self.signed(), self.width()) {
                (Int::Small(_), true, 64) => true,
                (Int::Small(n), true, w) => -(1i64 << (w - 1)) <= *n && *n < (1i64 << (w - 1)),
                (Int::Small(n), false, 64) => *n >= 0,
                (Int::Small(n), false, w) => 0 <= *n && *n < (1i64 << w),
                (large, false, 64) => !large.is_negative() && *large <= Int::from_u64(u64::MAX),
                _ => false,
            },
        }
    }

    /// Whether a Real belongs to the type. It never belongs to a type for an Integer.
    pub fn holds_real(self, d: f64) -> bool {
        match self {
            Num::Number | Num::Real | Num::F64 => d.is_finite(),
            Num::F32 => d.is_finite() && (d as f32) as f64 == d,
            _ => false,
        }
    }

    /// Where two types meet: both move up the tree until they do.
    pub fn meet(self, other: Num) -> Num {
        let (x, y) = (self, other);
        if x == y {
            x
        } else if x == Num::Number || y == Num::Number {
            Num::Number
        } else if x.is_real() && y.is_real() {
            if x == Num::Real || y == Num::Real { Num::Real } else { Num::F64 }
        } else if x.is_real() || y.is_real() {
            Num::Real
        } else if x.width() > 0 && y.width() > 0 && x.signed() == y.signed() {
            if x.width() > y.width() { x } else { y }
        } else if !x.signed() && !y.signed() {
            Num::Natural
        } else {
            Num::Integer
        }
    }

    /// Whether a value of this type may be used where `need` is needed
    /// without writing a conversion. Down among the plain types it is then
    /// checked by the value.
    pub fn usable(self, need: Num) -> bool {
        let k = self;
        k == need
            || need == Num::Number
            || need == Num::Real
            || ((need == Num::Integer || need == Num::Natural) && !k.is_real())
            || (need.width() > k.width() && k.width() > 0 && k.signed() == need.signed())
            || (need == Num::F64 && k == Num::F32)
    }

    /// Whether a value of this type is already held the way `need` is, and
    /// is sure to belong to it: up the tree among Integers.
    pub fn held_as(self, need: Num) -> bool {
        let k = self;
        k == need
            || (k.is_whole() && (need == Num::Integer || need == Num::Number))
            || (k.is_whole() && !k.signed() && need == Num::Natural)
            || (need.width() > k.width() && k.width() > 0 && k.signed() == need.signed())
            || (k == Num::Real && need == Num::Number)
    }
}

impl fmt::Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// An Integer of any size. One that fits 64 bits is kept as a machine
/// number and never as a `Large`, so equal Integers are kept alike and may
/// be compared and hashed as they stand.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Int {
    Small(i64),
    Large(Box<Big>),
}

impl Int {
    pub fn from_big(n: Big) -> Int {
        match n.to_int() {
            Some(i) => Int::Small(i),
            None => Int::Large(Box::new(n)),
        }
    }

    pub fn from_u64(n: u64) -> Int {
        match i64::try_from(n) {
            Ok(i) => Int::Small(i),
            Err(_) => Int::from_big(Big::from_int((n >> 1) as i64).shifted(1).plus(&Big::from_int((n & 1) as i64))),
        }
    }

    pub fn from_usize(n: usize) -> Int {
        Int::from_u64(n as u64)
    }

    pub fn big(&self) -> Big {
        match self {
            Int::Small(n) => Big::from_int(*n),
            Int::Large(n) => (**n).clone(),
        }
    }

    pub fn small(&self) -> Option<i64> {
        match self {
            Int::Small(n) => Some(*n),
            Int::Large(_) => None,
        }
    }

    /// A position or a count, when it is one a machine can hold.
    pub fn to_usize(&self) -> Option<usize> {
        self.small().and_then(|n| usize::try_from(n).ok())
    }

    /// The Integer as 64 bits without a sign, when it is that.
    pub fn to_u64(&self) -> Option<u64> {
        match self {
            Int::Small(n) => u64::try_from(*n).ok(),
            Int::Large(n) => n.to_string().parse().ok(),
        }
    }

    /// Digits, with at most a minus sign in front.
    pub fn parse(text: &str) -> Option<Int> {
        if text.len() < 19 {
            if let Ok(n) = text.parse::<i64>() {
                // The machine's reader takes a plus sign, which is not a digit.
                return (!text.starts_with('+')).then_some(Int::Small(n));
            }
        }
        Big::from_signed(text).map(Int::from_big)
    }

    pub fn is_zero(&self) -> bool {
        matches!(self, Int::Small(0))
    }

    pub fn is_negative(&self) -> bool {
        match self {
            Int::Small(n) => *n < 0,
            Int::Large(n) => n.is_negative(),
        }
    }

    pub fn neg(&self) -> Int {
        match self {
            Int::Small(n) => match n.checked_neg() {
                Some(m) => Int::Small(m),
                None => Int::from_big(Big::from_int(*n).opposite()),
            },
            Int::Large(n) => Int::from_big(n.opposite()),
        }
    }

    pub fn abs(&self) -> Int {
        if self.is_negative() { self.neg() } else { self.clone() }
    }

    pub fn add(&self, other: &Int) -> Int {
        if let (Int::Small(a), Int::Small(b)) = (self, other) {
            if let Some(n) = a.checked_add(*b) {
                return Int::Small(n);
            }
        }
        Int::from_big(self.big().plus(&other.big()))
    }

    pub fn sub(&self, other: &Int) -> Int {
        if let (Int::Small(a), Int::Small(b)) = (self, other) {
            if let Some(n) = a.checked_sub(*b) {
                return Int::Small(n);
            }
        }
        Int::from_big(self.big().minus(&other.big()))
    }

    pub fn mul(&self, other: &Int) -> Int {
        if let (Int::Small(a), Int::Small(b)) = (self, other) {
            if let Some(n) = a.checked_mul(*b) {
                return Int::Small(n);
            }
        }
        Int::from_big(self.big().times(&other.big()))
    }

    /// The quotient rounded toward zero, and what is left, which takes the
    /// sign of this number. None when dividing by zero.
    pub fn quot_rem(&self, other: &Int) -> Option<(Int, Int)> {
        if other.is_zero() {
            return None;
        }
        if let (Int::Small(a), Int::Small(b)) = (self, other) {
            if let (Some(q), Some(r)) = (a.checked_div(*b), a.checked_rem(*b)) {
                return Some((Int::Small(q), Int::Small(r)));
            }
        }
        let (q, r) = self.big().over(&other.big())?;
        Some((Int::from_big(q), Int::from_big(r)))
    }

    /// The quotient rounded down, and what is left, which takes the sign of
    /// the other number. None when dividing by zero.
    pub fn div_mod(&self, other: &Int) -> Option<(Int, Int)> {
        let (q, r) = self.quot_rem(other)?;
        if !r.is_zero() && r.is_negative() != other.is_negative() {
            Some((q.sub(&Int::Small(1)), r.add(other)))
        } else {
            Some((q, r))
        }
    }

    /// This number times two to a power.
    pub fn shifted(&self, bits: u64) -> Int {
        if let Int::Small(n) = self {
            if bits < 62 && n.unsigned_abs() < (1u64 << (62 - bits)) {
                return Int::Small(n << bits);
            }
        }
        Int::from_big(self.big().shifted(bits))
    }
}

impl Ord for Int {
    fn cmp(&self, other: &Int) -> Ordering {
        match (self, other) {
            (Int::Small(a), Int::Small(b)) => a.cmp(b),
            // A large one is past every small one, on its own side of zero.
            (Int::Small(_), Int::Large(b)) => if b.is_negative() { Ordering::Greater } else { Ordering::Less },
            (Int::Large(a), Int::Small(_)) => if a.is_negative() { Ordering::Less } else { Ordering::Greater },
            (Int::Large(a), Int::Large(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for Int {
    fn partial_cmp(&self, other: &Int) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Int {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Int::Small(n) => write!(f, "{n}"),
            Int::Large(n) => write!(f, "{n}"),
        }
    }
}

// ---- between Integers and Reals

const TWO_53: u64 = 1 << 53;

/// Two to a power as a Real: an infinity past the last one, zero before the first.
fn two_to(e: i64) -> f64 {
    if e > 1023 {
        f64::INFINITY
    } else if e >= -1022 {
        f64::from_bits(((e + 1023) as u64) << 52)
    } else if e >= -1074 {
        f64::from_bits(1u64 << (e + 1074))
    } else {
        0.0
    }
}

/// The number of `digits` binary digits nearest to p over q, in one
/// rounding, a half going to the even neighbour. `least` is the smallest
/// power of two such numbers are counted in. An infinity when it is too
/// large for a Real. `q` is not zero.
fn nearest(p: &Int, q: &Int, digits: i64, least: i64) -> f64 {
    if p.is_zero() {
        return 0.0;
    }
    let negative = p.is_negative() != q.is_negative();
    let (a, b) = (p.big().abs(), q.big().abs());
    let scaled = |e: i64| if e >= 0 { (a.clone(), b.shifted(e as u64)) } else { (a.shifted((-e) as u64), b.clone()) };
    // The quotient is between 2^(e + digits - 1) and 2^(e + digits + 1).
    let mut e = a.bit_length() as i64 - b.bit_length() as i64 - digits;
    let (top, bottom) = scaled(e + digits);
    if top >= bottom {
        e += 1;
    }
    let e = e.max(least);
    let (top, bottom) = scaled(e);
    let (mut count, left) = top.over(&bottom).expect("not zero");
    let twice = left.shifted(1);
    if twice > bottom || (twice == bottom && count.is_odd()) {
        count = count.plus(&Big::from_int(1));
    }
    let size = count.to_int().expect("at most 53 binary digits") as f64 * two_to(e);
    if negative { -size } else { size }
}

/// The Real nearest to the true quotient of two Integers, in one rounding.
/// An infinity when it is too large to hold. `q` is not zero.
pub fn quotient(p: &Int, q: &Int) -> f64 {
    if let (Int::Small(a), Int::Small(b)) = (p, q) {
        // Both are Reals exactly, so one division rounds once.
        if a.unsigned_abs() <= TWO_53 && b.unsigned_abs() <= TWO_53 {
            return *a as f64 / *b as f64;
        }
    }
    nearest(p, q, 53, -1074)
}

/// The Real nearest to an Integer. An infinity when it is too large.
pub fn nearest_real(n: &Int) -> f64 {
    match n {
        // The machine rounds once, a half to even.
        Int::Small(n) => *n as f64,
        _ => nearest(n, &Int::Small(1), 53, -1074),
    }
}

/// The number of 32 bits nearest to an Integer, in one rounding, as the
/// Real it is equal to. Past the largest such number when there is none.
pub fn nearest_single(n: &Int) -> f64 {
    match n {
        Int::Small(n) => (*n as f32) as f64,
        _ => nearest(n, &Int::Small(1), 24, -149),
    }
}

/// An integral Real as an Integer.
pub fn whole(d: f64) -> Int {
    if d.abs() < 9.0e18 {
        return Int::Small(d as i64);
    }
    let bits = d.to_bits();
    let count = ((bits & ((1 << 52) - 1)) | (1 << 52)) as i64;
    let power = ((bits >> 52) & 0x7ff) - 1075;
    let size = Int::Small(count).shifted(power);
    if d < 0.0 { size.neg() } else { size }
}

/// The Real equal to an Integer, when there is one.
pub fn exact_real(n: &Int) -> Option<f64> {
    match n {
        Int::Small(n) => {
            let d = *n as f64;
            (d as i128 == *n as i128).then_some(d)
        }
        _ => {
            let d = nearest_real(n);
            (d.is_finite() && whole(d) == *n).then_some(d)
        }
    }
}

/// How an Integer stands to a Real, with no rounding.
pub fn order_int_real(n: &Int, d: f64) -> Ordering {
    let toward_zero = d.trunc();
    n.cmp(&whole(toward_zero)).then(if d > toward_zero {
        Ordering::Less
    } else if d < toward_zero {
        Ordering::Greater
    } else {
        Ordering::Equal
    })
}

/// A number as exactly what it is.
pub enum Content<'a> {
    Whole(&'a Int),
    Part(f64),
}

pub fn content(v: &Value) -> Option<Content<'_>> {
    match v {
        Value::Int(n) => Some(Content::Whole(n)),
        Value::Real(d) | Value::F64(d) => Some(Content::Part(*d)),
        Value::F32(x) => Some(Content::Part(*x as f64)),
        _ => None,
    }
}

/// How two numbers stand to each other, with no rounding. None when one is
/// not a number.
pub fn order(a: &Value, b: &Value) -> Option<Ordering> {
    Some(match (content(a)?, content(b)?) {
        (Content::Whole(p), Content::Whole(q)) => p.cmp(q),
        (Content::Whole(p), Content::Part(q)) => order_int_real(p, q),
        (Content::Part(p), Content::Whole(q)) => order_int_real(q, p).reverse(),
        (Content::Part(p), Content::Part(q)) => p.partial_cmp(&q)?,
    })
}

// ---- moving between types

/// A number used as another type. None when that is a fault.
pub fn convert(c: Conv, v: Value) -> Option<Value> {
    match (c, v) {
        (Conv::Real, Value::Int(n)) => exact_real(&n).map(Value::Real),
        (Conv::Real | Conv::Number, Value::F32(x)) => Some(Value::Real(x as f64)),
        (Conv::Real | Conv::Number, Value::F64(d)) => Some(Value::Real(d)),
        (Conv::Real | Conv::Number, v @ Value::Real(_)) => Some(v),
        (Conv::Number | Conv::Integer, v @ Value::Int(_)) => Some(v),
        (Conv::F64, Value::F32(x)) => Some(Value::F64(x as f64)),
        (Conv::F64, v @ Value::F64(_)) => Some(v),
        (Conv::Natural, Value::Int(n)) => (!n.is_negative()).then_some(Value::Int(n)),
        (Conv::Fit(k), Value::Int(n)) => k.holds(&n).then_some(Value::Int(n)),
        _ => None,
    }
}

/// What the name of a type gives for what it is handed: a number taken to
/// a sized type, or a text read as a number. None when that is a fault.
pub fn moved(k: Num, v: &Value) -> Option<Value> {
    match (k, v) {
        (Num::F32, Value::Int(n)) => Some(nearest_single(n)).filter(|d| d.abs() <= f32::MAX as f64).map(|d| Value::F32(d as f32)),
        (Num::F32, Value::Real(d) | Value::F64(d)) => Some(*d as f32).filter(|x| x.is_finite()).map(Value::F32),
        (Num::F32, Value::F32(_)) | (Num::F64, Value::F64(_)) => Some(v.clone()),
        (Num::F64, Value::Int(n)) => Some(nearest_real(n)).filter(|d| d.is_finite()).map(Value::F64),
        (Num::F64, Value::Real(d)) => Some(Value::F64(*d)),
        (Num::F64, Value::F32(x)) => Some(Value::F64(*x as f64)),
        (Num::F32, Value::Text(t)) => read_single(t).map(Value::F32),
        (Num::F64, Value::Text(t)) => read_real(t).map(Value::F64),
        (Num::Real, Value::Text(t)) => read_real(t).map(Value::Real),
        (Num::Integer, Value::Text(t)) => read_integer(t).map(Value::Int),
        (k, Value::Int(n)) if k.width() > 0 => k.holds(n).then(|| v.clone()),
        _ => None,
    }
}

/// The text of a number: an Integer in digits, a Real in the fewest digits
/// that read back as it at its own precision.
pub fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::Int(n) => Some(n.to_string()),
        Value::Real(d) | Value::F64(d) => Some(real_text(*d)),
        Value::F32(x) => Some(single_text(*x)),
        _ => None,
    }
}

/// `floor`, `ceil`, `trunc` or `round` of a number: an Integer of whatever size.
pub fn rounded(word: &str, v: &Value) -> Option<Value> {
    let d = match v {
        Value::Int(_) => return Some(v.clone()),
        Value::Real(d) | Value::F64(d) => *d,
        Value::F32(x) => *x as f64,
        _ => return None,
    };
    let d = match word {
        "floor" => d.floor(),
        "ceil" => d.ceil(),
        "trunc" => d.trunc(),
        // A half goes away from zero, which is how the machine rounds too.
        _ => d.round(),
    };
    d.is_finite().then(|| Value::Int(whole(d)))
}

// ---- closeness

/// One Integer over another, which is above zero.
#[derive(Clone, Debug, PartialEq)]
pub struct Ratio {
    pub top: Int,
    pub bottom: Int,
}

impl Ratio {
    pub fn of_int(n: &Int) -> Ratio {
        Ratio { top: n.clone(), bottom: Int::Small(1) }
    }

    /// A Real is an Integer over a power of two.
    pub fn of_real(d: f64) -> Ratio {
        if d == 0.0 {
            return Ratio { top: Int::Small(0), bottom: Int::Small(1) };
        }
        let bits = d.to_bits();
        let (fraction, field) = (bits & ((1 << 52) - 1), ((bits >> 52) & 0x7ff) as i64);
        let (mut count, mut power) = if field == 0 { (fraction, -1074) } else { (fraction | (1 << 52), field - 1075) };
        let spare = count.trailing_zeros();
        count >>= spare;
        power += spare as i64;
        let count = Int::Small(if d < 0.0 { -(count as i64) } else { count as i64 });
        if power >= 0 {
            Ratio { top: count.shifted(power as u64), bottom: Int::Small(1) }
        } else {
            Ratio { top: count, bottom: Int::Small(1).shifted((-power) as u64) }
        }
    }

    pub fn of(v: &Value) -> Option<Ratio> {
        Some(match content(v)? {
            Content::Whole(n) => Ratio::of_int(n),
            Content::Part(d) => Ratio::of_real(d),
        })
    }

    pub fn is_zero(&self) -> bool {
        self.top.is_zero()
    }
}

/// Whether `l` is no further from `r` than the amount, or than that many
/// hundredths of the size of `r`. Nothing is rounded.
pub fn near(l: &Ratio, amount: &Ratio, share: bool, r: &Ratio) -> bool {
    // The two are `apart` over the product of their bottoms.
    let apart = l.top.mul(&r.bottom).sub(&r.top.mul(&l.bottom)).abs();
    if share {
        apart.mul(&Int::Small(100)).mul(&amount.bottom) <= amount.top.mul(&r.top.abs()).mul(&l.bottom)
    } else {
        apart.mul(&amount.bottom) <= amount.top.mul(&l.bottom).mul(&r.bottom)
    }
}

// ---- numbers and text

/// A Real in the fewest digits that read back as it, with no exponent and
/// a digit on each side of the point.
pub fn real_text(d: f64) -> String {
    let digits = format!("{d}");
    if digits.contains('.') { digits } else { digits + ".0" }
}

/// The same for a number of 32 bits, at its own precision.
pub fn single_text(x: f32) -> String {
    let digits = format!("{x}");
    if digits.contains('.') { digits } else { digits + ".0" }
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Digits, or digits, a point and digits, with at most a minus sign in front.
fn is_real_text(t: &str) -> bool {
    let size = t.strip_prefix('-').unwrap_or(t);
    match size.split_once('.') {
        Some((before, after)) => all_digits(before) && all_digits(after),
        None => all_digits(size),
    }
}

/// The Integer written in a text.
pub fn read_integer(t: &str) -> Option<Int> {
    all_digits(t.strip_prefix('-').unwrap_or(t)).then(|| Int::parse(t)).flatten()
}

/// The Real nearest to what a text says, in one step from the digits.
pub fn read_real(t: &str) -> Option<f64> {
    if !is_real_text(t) {
        return None;
    }
    t.parse::<f64>().ok().filter(|d| d.is_finite())
}

/// The number of 32 bits nearest to what a text says, in one step.
pub fn read_single(t: &str) -> Option<f32> {
    if !is_real_text(t) {
        return None;
    }
    t.parse::<f32>().ok().filter(|x| x.is_finite())
}

/// A number written out in a spec, with the minus signs in front of it.
/// The digits are kept, so that it can take on a type in one rounding.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub negative: bool,
    /// Digits, or digits, a point and digits.
    pub text: String,
}

impl Written {
    pub fn is_real(&self) -> bool {
        self.text.contains('.')
    }

    /// The plain type it has before it meets any other.
    pub fn own_kind(&self) -> Num {
        if self.is_real() { Num::Real } else { Num::Integer }
    }

    /// The Integer it is, when written without a point.
    pub fn integer(&self) -> Option<Int> {
        if self.is_real() {
            return None;
        }
        let n = Int::parse(&self.text)?;
        Some(if self.negative { n.neg() } else { n })
    }

    pub fn is_zero(&self) -> bool {
        self.text.bytes().all(|b| b == b'0' || b == b'.')
    }

    fn real(&self) -> f64 {
        let size = self.text.parse::<f64>().unwrap_or(f64::INFINITY);
        if self.negative { -size } else { size }
    }

    fn single(&self) -> f32 {
        let size = self.text.parse::<f32>().unwrap_or(f32::INFINITY);
        if self.negative { -size } else { size }
    }

    /// What it is when it meets no sized type: an Integer, or the Real
    /// nearest to what was written.
    pub fn own(&self) -> Value {
        match self.integer() {
            Some(n) => Value::Int(n),
            None => Value::Real(self.real()),
        }
    }

    /// The value it has once it takes on a sized type, if it can: an
    /// Integer one that fits, or one a type for a Real holds exactly, and
    /// a Real the nearest number of a type for a Real.
    pub fn takes_on(&self, k: Num) -> Option<Value> {
        match (k, self.integer()) {
            (Num::F32, None) => Some(self.single()).filter(|x| x.is_finite()).map(Value::F32),
            (Num::F64, None) => Some(self.real()).filter(|d| d.is_finite()).map(Value::F64),
            // A zero written with a minus sign is the zero below zero of a
            // sized type for a Real.
            (Num::F32, Some(n)) if n.is_zero() => Some(Value::F32(if self.negative { -0.0 } else { 0.0 })),
            (Num::F64, Some(n)) if n.is_zero() => Some(Value::F64(if self.negative { -0.0 } else { 0.0 })),
            (Num::F32, Some(n)) => exact_real(&n).filter(|d| (*d as f32) as f64 == *d).map(|d| Value::F32(d as f32)),
            (Num::F64, Some(n)) => exact_real(&n).map(Value::F64),
            (_, Some(n)) if k.width() > 0 && k.holds(&n) => Some(Value::Int(n)),
            _ => None,
        }
    }

    /// The end of a range on a term of some type: the number of that type
    /// nearest to what was written. None when the type could not take it.
    pub fn as_end(&self, k: Num) -> Option<Value> {
        match (k, self.integer()) {
            (Num::F32, _) => Some(self.single()).filter(|x| x.is_finite()).map(Value::F32),
            (Num::F64, _) => Some(self.real()).filter(|d| d.is_finite()).map(Value::F64),
            (Num::Real, _) => Some(self.real()).filter(|d| d.is_finite()).map(Value::Real),
            (Num::Number, _) => Some(self.own()),
            (_, Some(n)) if k.holds(&n) => Some(Value::Int(n)),
            _ => None,
        }
    }

    /// The amount of a tolerance, taken exactly.
    pub fn ratio(&self) -> Ratio {
        match self.integer() {
            Some(n) => Ratio::of_int(&n),
            None => Ratio::of_real(self.real()),
        }
    }
}

impl fmt::Display for Written {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", if self.negative { "-" } else { "" }, self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(text: &str) -> Int {
        Int::parse(text).unwrap_or_else(|| panic!("{text} is not an Integer"))
    }

    #[test]
    fn an_integer_is_small_until_it_cannot_be() {
        let most = Int::Small(i64::MAX);
        assert_eq!(most.add(&Int::Small(1)).to_string(), "9223372036854775808");
        assert_eq!(most.add(&Int::Small(1)).sub(&Int::Small(1)), most, "it comes back small");
        assert_eq!(Int::Small(i64::MIN).neg().to_string(), "9223372036854775808");
        assert_eq!(Int::Small(i64::MIN).abs().neg(), Int::Small(i64::MIN));
        assert_eq!(int("4294967296").mul(&int("4294967296")).to_string(), "18446744073709551616");
        assert_eq!(int("18446744073709551616").quot_rem(&int("4294967296")), Some((int("4294967296"), Int::Small(0))));
        assert_eq!(Int::Small(i64::MIN).quot_rem(&Int::Small(-1)).map(|(q, _)| q.to_string()).as_deref(), Some("9223372036854775808"));
        assert_eq!(Int::from_u64(u64::MAX).to_string(), "18446744073709551615");
        assert!(int("-18446744073709551616") < Int::Small(i64::MIN) && int("18446744073709551616") > most);
        assert_eq!(Int::parse("+5"), None);
        assert_eq!(Int::parse("-0"), Some(Int::Small(0)));
        assert_eq!(Int::Small(3).shifted(70).to_string(), "3541774862152233910272");
    }

    #[test]
    fn division_rounds_down_or_toward_zero() {
        let both = |a: i64, b: i64| {
            let (a, b) = (Int::Small(a), Int::Small(b));
            let ((d, m), (q, r)) = (a.div_mod(&b).expect("not zero"), a.quot_rem(&b).expect("not zero"));
            [d, m, q, r].map(|n| n.small().expect("small"))
        };
        assert_eq!(both(-7, 2), [-4, 1, -3, -1]);
        assert_eq!(both(7, -2), [-4, -1, -3, 1]);
        assert_eq!(both(-7, -2), [3, -1, 3, -1]);
        assert_eq!(both(7, 2), [3, 1, 3, 1]);
        assert_eq!(both(6, -2), [-3, 0, -3, 0]);
        assert_eq!(Int::Small(7).div_mod(&Int::Small(0)), None);
        let (d, m) = int("-36893488147419103233").div_mod(&int("18446744073709551616")).expect("not zero");
        assert_eq!((d.to_string(), m.to_string()), ("-3".to_string(), "18446744073709551615".to_string()));
    }

    #[test]
    fn the_types_meet_up_the_tree() {
        use Num::*;
        assert_eq!(I32.meet(I64), I64);
        assert_eq!(F32.meet(F64), F64);
        assert_eq!(I64.meet(U64), Integer);
        assert_eq!(U8.meet(Natural), Natural);
        assert_eq!(U8.meet(U64), U64);
        assert_eq!(F32.meet(Integer), Real);
        assert_eq!(F32.meet(Real), Real);
        assert_eq!(Number.meet(F32), Number);
        assert!(U8.usable(U16) && U8.usable(Natural) && U8.usable(Number) && F32.usable(F64) && F32.usable(Real));
        assert!(Integer.usable(Real) && Number.usable(Integer) && I8.usable(Natural));
        assert!(!U8.usable(I16) && !I64.usable(I32) && !Real.usable(F64) && !Real.usable(Integer) && !Integer.usable(U8));
        assert!(U8.holds(&Int::Small(255)) && !U8.holds(&Int::Small(256)) && !I8.holds(&Int::Small(128)));
        assert!(U64.holds(&int("18446744073709551615")) && !U64.holds(&int("18446744073709551616")) && !I64.holds(&int("9223372036854775808")));
        assert!(F32.holds_real(1.5) && !F32.holds_real(0.1) && F64.holds_real(0.1) && !Integer.holds_real(2.0));
    }

    #[test]
    fn an_inexact_quotient_is_rounded_once() {
        assert_eq!(quotient(&Int::Small(7), &Int::Small(2)), 3.5);
        assert_eq!(quotient(&Int::Small(1), &Int::Small(10)), 0.1);
        // 2^100 over 3 is 6004799503160661 and a third, times 2^46.
        assert_eq!(quotient(&Int::Small(1).shifted(100), &Int::Small(3)), 6004799503160661.0 * 70368744177664.0);
        // Made into Reals first, the two would round twice.
        let (p, q) = (int("9007199254740993").mul(&int("9007199254740993")), int("9007199254740993"));
        assert_eq!(quotient(&p.sub(&Int::Small(1)), &q), 9007199254740992.0);
        assert_eq!(quotient(&int("-9007199254740993"), &Int::Small(1)), -9007199254740992.0);
        assert_eq!(quotient(&int("9007199254740995"), &Int::Small(1)), 9007199254740996.0);
        assert_eq!(quotient(&Int::Small(1), &Int::Small(1).shifted(1074)), 5e-324);
        assert_eq!(quotient(&Int::Small(1), &Int::Small(1).shifted(1075)), 0.0, "half the smallest goes to the even one");
        assert_eq!(quotient(&Int::Small(3), &Int::Small(1).shifted(1075)), 1e-323);
        assert!(quotient(&Int::Small(1).shifted(1024), &Int::Small(1)).is_infinite());
        assert_eq!(quotient(&Int::Small(1).shifted(1024), &Int::Small(2)), 8.98846567431158e307);
        assert_eq!(nearest_single(&Int::Small(16777217)), 16777216.0);
        assert_eq!(nearest_single(&Int::Small(16777219)), 16777220.0);
        // Rounded to 64 bits and again to 32, this one would go down.
        assert_eq!(nearest_single(&int("1152921573326323713")), f32::from_bits(1568669697) as f64);
        assert_eq!(nearest_single(&Int::Small(1).shifted(100).add(&Int::Small(1))), 1.2676506002282294e30);
        assert!(nearest_single(&Int::Small(1).shifted(128)) > f32::MAX as f64);
    }

    #[test]
    fn an_integer_and_a_real_are_compared_as_they_are() {
        assert_eq!(exact_real(&int("9007199254740992")), Some(9007199254740992.0));
        assert_eq!(exact_real(&int("9007199254740993")), None);
        assert_eq!(exact_real(&int("9007199254740994")), Some(9007199254740994.0));
        assert_eq!(exact_real(&Int::Small(i64::MAX)), None);
        assert_eq!(exact_real(&Int::Small(1).shifted(200)), Some(1.6069380442589903e60));
        assert_eq!(exact_real(&Int::Small(1).shifted(200).add(&Int::Small(1))), None);
        assert_eq!(exact_real(&Int::Small(1).shifted(1024)), None);
        assert_eq!(whole(1.6069380442589903e60), Int::Small(1).shifted(200));
        assert_eq!(whole(-9223372036854775808.0), Int::Small(i64::MIN));
        assert_eq!(order_int_real(&int("9007199254740993"), 9007199254740992.0), Ordering::Greater);
        assert_eq!(order_int_real(&Int::Small(2), 2.5), Ordering::Less);
        assert_eq!(order_int_real(&Int::Small(-2), -2.5), Ordering::Greater);
        assert_eq!(order_int_real(&Int::Small(-3), -2.5), Ordering::Less);
        assert_eq!(order_int_real(&Int::Small(3), 3.0), Ordering::Equal);
        assert_eq!(order_int_real(&Int::Small(1).shifted(200), 1.6069380442589903e60), Ordering::Equal);
        assert_eq!(order_int_real(&Int::Small(5), 1e300), Ordering::Less);
        assert_eq!(order_int_real(&Int::Small(5), -1e300), Ordering::Greater);
    }

    #[test]
    fn closeness_is_worked_out_in_full() {
        let within = |l: f64, amount: &str, share: bool, r: f64| {
            let amount = Written { negative: false, text: amount.to_string() }.ratio();
            near(&Ratio::of_real(l), &amount, share, &Ratio::of_real(r))
        };
        // The Real nearest to 5.01 is a little below it and the one nearest to 0.01 a little above.
        assert!(within(5.01, "0.01", false, 5.0));
        assert!(!within(5.02, "0.01", false, 5.0));
        assert!(within(1.5, "0.5", false, 1.0), "a difference equal to the amount is within it");
        assert!(!within(1.5f64.next_up(), "0.5", false, 1.0));
        assert!(within(220.0, "10", true, 200.0) && within(-220.0, "10", true, -200.0));
        assert!(!within(220.5, "10", true, 200.0));
        assert!(within(200.0, "10", true, 220.0) && !within(200.0, "10", true, 223.0));
        assert!(within(0.0, "10", true, 0.0) && !within(5e-324, "10", true, 0.0));
        assert!(within(-0.0, "1", false, 0.0));
        assert_eq!(Ratio::of_real(0.75), Ratio { top: Int::Small(3), bottom: Int::Small(4) });
        assert_eq!(Ratio::of_real(-6.0), Ratio { top: Int::Small(-6), bottom: Int::Small(1) });
    }

    #[test]
    fn a_real_is_written_in_the_fewest_digits_and_read_back() {
        assert_eq!(real_text(5.0), "5.0");
        assert_eq!(real_text(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(real_text(-0.0), "-0.0");
        assert_eq!(real_text(1e23), "100000000000000000000000.0");
        assert_eq!(real_text(0.000001), "0.000001");
        assert_eq!(single_text(0.1), "0.1");
        assert_eq!(real_text(0.1f32 as f64), "0.10000000149011612");
        assert_eq!(single_text(1.0 / 3.0), "0.33333334");
        assert_eq!(read_real("02.50"), Some(2.5));
        assert!(read_real("-0").is_some_and(|d| d == 0.0 && d.is_sign_negative()));
        for wrong in [".5", "1.", "1.2.5", "", "-", "1 ", "1-2", "1e5", "+1", "inf", "--1"] {
            assert_eq!(read_real(wrong), None, "{wrong:?}");
            assert_eq!(read_single(wrong), None, "{wrong:?}");
        }
        for wrong in ["", "-", "--1", "1.5", "1.0", " 1", "1 2", "1-", "+1"] {
            assert_eq!(read_integer(wrong), None, "{wrong:?}");
        }
        assert_eq!(read_integer("-0012"), Some(Int::Small(-12)));
        assert_eq!(read_integer("18446744073709551616").map(|n| n.to_string()).as_deref(), Some("18446744073709551616"));
        // One step from the digits, not the nearest Real rounded again.
        let midway = "1.0000000596046447753906251";
        assert_eq!(read_single(midway), Some(f32::from_bits(1065353217)));
        assert_eq!(read_real(midway).map(|d| d as f32), Some(1.0));
    }

    #[test]
    fn a_written_number_takes_on_the_sized_type_it_meets_if_it_can() {
        let written = |text: &str| Written { negative: false, text: text.to_string() };
        assert_eq!(written("200").takes_on(Num::U8), Some(Value::Int(Int::Small(200))));
        assert_eq!(written("300").takes_on(Num::U8), None);
        assert_eq!(written("4").takes_on(Num::F32), Some(Value::F32(4.0)));
        assert_eq!(written("16777217").takes_on(Num::F32), None);
        assert_eq!(written("16777217").takes_on(Num::F64), Some(Value::F64(16777217.0)));
        assert_eq!(written("9007199254740993").takes_on(Num::F64), None);
        assert_eq!(written("0.1").takes_on(Num::F32), Some(Value::F32(0.1)));
        assert_eq!(written("1.0000000596046447753906251").takes_on(Num::F32), Some(Value::F32(1.0000001)));
        assert_eq!(written("1.5").takes_on(Num::I32), None);
        assert_eq!(written("5").takes_on(Num::Integer), None);
        assert_eq!(written("1.5").takes_on(Num::Real), None);
        assert_eq!(Written { negative: true, text: "5".to_string() }.takes_on(Num::I8), Some(Value::Int(Int::Small(-5))));
        assert_eq!(Written { negative: true, text: "5".to_string() }.takes_on(Num::U8), None);
        assert!(matches!(Written { negative: true, text: "0.0".to_string() }.own(), Value::Real(d) if d == 0.0 && d.is_sign_negative()));
    }
}
