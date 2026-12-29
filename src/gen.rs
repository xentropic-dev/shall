//! Invents inputs. Values are biased toward the places where implementations
//! disagree: range bounds, whole numbers, values one step either side of an
//! exact multiple, and text with characters wider than one byte.

use crate::ast::*;
use crate::num::{self, Int, Num};
use std::rc::Rc;

/// SplitMix64: small, fast and reproducible from a seed.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }

    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        let span = (hi as i128 - lo as i128 + 1) as u128;
        (lo as i128 + (self.next() as u128 % span) as i128) as i64
    }

    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len() as u64) as usize]
    }
}

fn small(n: i64) -> Int {
    Int::Small(n)
}

/// An Integer anywhere from `lo` to `hi`, however far apart they are.
fn spread(lo: &Int, hi: &Int, rng: &mut Rng) -> Int {
    let span = hi.sub(lo).add(&small(1));
    if let Some(n) = span.small() {
        return lo.add(&small(rng.between(0, n - 1)));
    }
    let mut far = Int::from_u64(rng.next());
    while far < span {
        far = far.shifted(64).add(&Int::from_u64(rng.next()));
    }
    let left = far.div_mod(&span).map_or(small(0), |(_, left)| left);
    lo.add(&left)
}

fn clamped(n: Int, lo: &Int, hi: &Int) -> Int {
    if n < *lo {
        lo.clone()
    } else if n > *hi {
        hi.clone()
    } else {
        n
    }
}

/// The two ends of every sized type for an Integer, where an implementation
/// that holds a number in fewer bits than it needs goes wrong.
fn an_end(rng: &mut Rng) -> Int {
    let k = rng.pick(&[Num::I8, Num::I16, Num::I32, Num::I64, Num::U8, Num::U16, Num::U32, Num::U64]);
    let (lo, hi) = k.ends().unwrap_or((small(0), small(0)));
    if k.signed() && rng.chance(0.5) { lo } else { hi }
}

/// An Integer of a type. With a range, or in a sized type: the two ends and
/// the numbers next to them, zero and the numbers around it, and the rest
/// spread between. Without: mostly small numbers, some at the ends of each
/// sized type and a step past them, some around the last Integer that 64
/// bits of precision count without a gap, and a few of many digits.
fn int_value(k: Num, ty: &Type, rng: &mut Rng) -> Int {
    let range = match (&ty.lo, &ty.hi) {
        (Some(Value::Int(l)), Some(Value::Int(h))) => Some((l.clone(), h.clone())),
        _ => k.ends(),
    };
    if let Some((lo, hi)) = range {
        let v = match rng.below(10) {
            0 => lo.clone(),
            1 => hi.clone(),
            2 => lo.add(&small(1)),
            3 => hi.sub(&small(1)),
            4 => small(rng.pick(&[0, 1, -1, 2, 10])),
            5 | 6 if ty.bounded() => lo.add(&small(rng.below(16) as i64)),
            5 | 6 => small(rng.between(-20, 20)),
            7 if !ty.bounded() => small(rng.between(-1_000_000, 1_000_000)),
            // As likely to be of few bits as of many.
            8 if !ty.bounded() => {
                let bits = 1 + rng.below(k.width() as u64);
                let size = Int::from_u64(rng.next() >> (64 - bits));
                if k.signed() && rng.chance(0.5) { size.neg() } else { size }
            }
            _ => spread(&lo, &hi, rng),
        };
        return clamped(v, &lo, &hi);
    }
    let near = small(rng.between(-3, 3));
    let v = match rng.below(12) {
        0 | 1 => small(rng.pick(&[0, 1, -1, 2, 10])),
        2..=4 => small(rng.between(-20, 20)),
        5 => small(rng.between(-1_000_000, 1_000_000)),
        6 | 7 => an_end(rng).add(&near),
        8 => {
            let limit = small(1 << 53).add(&near);
            if rng.chance(0.5) { limit.neg() } else { limit }
        }
        9 => small(rng.between(-1000, 1000)),
        10 => small(rng.next() as i64),
        // Up to four numbers of 64 bits multiplied together: some eighty digits.
        _ => (0..1 + rng.below(4)).fold(small(1), |n, _| n.mul(&small(rng.next() as i64))),
    };
    if k == Num::Natural { v.abs() } else { v }
}

/// The ends of a term's range as Reals, when it has one.
fn real_ends(ty: &Type) -> Option<(f64, f64)> {
    let end = |v: &Value| match num::content(v)? {
        num::Content::Whole(n) => Some(num::nearest_real(n)),
        num::Content::Part(d) => Some(d),
    };
    Some((end(ty.lo.as_ref()?)?, end(ty.hi.as_ref()?)?))
}

/// A Real: ones with nothing after the point, those and a half, the two
/// ends of the range when there is one, numbers spread between, and some
/// moved to the next Real above or below. Without a range, a few very
/// large and very small ones.
fn real_value(ty: &Type, rng: &mut Rng) -> f64 {
    let ends = real_ends(ty);
    let (lo, hi) = ends.unwrap_or((-1.0e6, 1.0e6));
    let spread = |u: f64| lo + (hi - lo) * u;
    let whole = |rng: &mut Rng| {
        let (a, b) = (lo.ceil().max(-9.0e15) as i64, hi.floor().min(9.0e15) as i64);
        if a <= b { rng.between(a, b) as f64 } else { lo }
    };
    let v = match rng.below(13) {
        0 => lo,
        1 => hi,
        2 => lo.next_up(),
        3 => hi.next_down(),
        4 => rng.pick(&[0.0, 1.0, 0.5, 2.0, 10.0, 0.1]),
        5 | 6 => whole(rng),
        7 => whole(rng) + 0.5,
        8 => {
            // Crowd toward the low end, where small magnitudes live.
            let u = rng.unit();
            spread(u * u * u * u)
        }
        9 if ends.is_none() => rng.pick(&[1.0e15, -1.0e15, 9007199254740992.0, 1.0e100, -1.0e100, 1.0e300, 1.0e-100, -1.0e-100, 1.0e-300]),
        _ => spread(rng.unit()),
    };
    let v = match rng.below(8) {
        0 => v.next_up(),
        1 => v.next_down(),
        _ => v,
    };
    // A plain Real has one zero worth offering.
    if v.is_finite() && v != 0.0 {
        if ends.is_some() { v.clamp(lo, hi) } else { v }
    } else if lo <= 0.0 && 0.0 <= hi { 0.0 } else { lo }
}

/// As for a Real, with the largest and the smallest numbers 64 bits hold
/// and both zeros among them when the term leaves them in.
fn f64_value(ty: &Type, rng: &mut Rng) -> f64 {
    if !ty.bounded() && rng.below(12) == 0 {
        return rng.pick(&[f64::MAX, -f64::MAX, 5e-324, -5e-324, f64::MIN_POSITIVE, 0.0, -0.0]);
    }
    let v = real_value(ty, rng);
    if v == 0.0 && rng.chance(0.3) && ty.admits(&Value::F64(-0.0), &Cases::default()) { -0.0 } else { v }
}

/// As for a Real, at 32 bits of precision.
fn f32_value(ty: &Type, rng: &mut Rng) -> f32 {
    let ends = real_ends(ty);
    let (lo, hi) = ends.map_or((-1.0e6, 1.0e6), |(l, h)| (l as f32, h as f32));
    if ends.is_none() && rng.below(12) == 0 {
        return rng.pick(&[f32::MAX, -f32::MAX, 1.0e-45, -1.0e-45, f32::MIN_POSITIVE, 16777216.0, 0.0, -0.0]);
    }
    let spread = |u: f64| (lo as f64 + (hi as f64 - lo as f64) * u) as f32;
    let whole = |rng: &mut Rng| {
        let (a, b) = (lo.ceil() as i64, hi.floor() as i64);
        if a <= b { rng.between(a, b) as f32 } else { lo }
    };
    let v = match rng.below(12) {
        0 => lo,
        1 => hi,
        2 => lo.next_up(),
        3 => hi.next_down(),
        4 => rng.pick(&[0.0, 1.0, 0.5, 2.0, 10.0, 0.1]),
        5 | 6 => whole(rng),
        7 => whole(rng) + 0.5,
        8 => {
            let u = rng.unit();
            spread(u * u * u * u)
        }
        _ => spread(rng.unit()),
    };
    let v = if v.is_finite() { v.clamp(lo, hi) } else { lo };
    if v == 0.0 && rng.chance(0.3) && lo.to_bits() != 0 && lo <= 0.0 { -0.0 } else { v }
}

/// A Number: an Integer about half the time and a Real the other half. A
/// Real that happens to be whole is offered as a Real.
fn number_value(ty: &Type, rng: &mut Rng) -> Value {
    let whole = rng.chance(0.5);
    let Some((lo, hi)) = real_ends(ty) else {
        return if whole { Value::Int(int_value(Num::Integer, ty, rng)) } else { Value::Real(real_value(ty, rng)) };
    };
    let (first, last) = (num::whole(lo.ceil()), num::whole(hi.floor()));
    if whole && first <= last {
        let n = match rng.below(4) {
            0 => first.clone(),
            1 => last.clone(),
            _ => spread(&first, &last, rng),
        };
        return Value::Int(n);
    }
    Value::Real(real_value(ty, rng))
}

const ASCII: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789     '\"\\-_.,!?<>&";
// Each is one character but two to four bytes in UTF-8, and the last two are
// two units in UTF-16. They catch length checks that count bytes.
const WIDE: [char; 9] = ['é', 'ü', 'ñ', 'ß', 'Ж', '日', '本', '😀', '🐉'];

fn text_of_len(n: i64, rng: &mut Rng) -> String {
    let ascii: Vec<char> = ASCII.chars().collect();
    (0..n.max(0)).map(|_| if rng.below(100) < 12 { rng.pick(&WIDE) } else { rng.pick(&ascii) }).collect()
}

/// How strongly the text generated for one argument leans toward the first
/// character of its alphabet. Without a leaning, a grid drawn from "." and
/// "#" would always be about half walls; with one, most grids are mostly
/// open and some are evenly mixed. The spec's author picks which character
/// is common by listing it first.
#[derive(Clone, Copy)]
struct Mood {
    strength: f64,
}

fn mood(rng: &mut Rng) -> Mood {
    Mood { strength: rng.pick(&[0.0, 0.5, 0.75, 0.9]) }
}

fn text_from(allowed: &str, n: i64, mood: Mood, rng: &mut Rng) -> String {
    let chars: Vec<char> = allowed.chars().collect();
    (0..n.max(0)).map(|_| if rng.chance(mood.strength) { chars[0] } else { rng.pick(&chars) }).collect()
}

/// A count inside a term's range, leaning toward its ends.
fn count_in(ty: &Type, default_hi: i64, rng: &mut Rng) -> i64 {
    let (lo, hi) = match (&ty.lo, &ty.hi) {
        (Some(Value::Int(l)), Some(Value::Int(h))) => (l.small().unwrap_or(0), h.small().unwrap_or(i64::MAX >> 8)),
        _ => (0, default_hi),
    };
    match rng.below(6) {
        0 => lo,
        1 => hi,
        2 => (lo + 1).min(hi),
        _ => rng.between(lo, hi),
    }
}

fn text_value(ty: &Type, mood: Mood, rng: &mut Rng) -> String {
    let n = count_in(ty, 40, rng);
    match &ty.alphabet {
        Some(allowed) => text_from(allowed, n, mood, rng),
        None => text_of_len(n, rng),
    }
}

fn list_value(ty: &Type, item: &Base, n: i64, mood: Mood, rng: &mut Rng, cases: &Cases, fuel: usize) -> Value {
    let plain = Type::plain(item.clone());
    let item = ty.elem.as_deref().unwrap_or(&plain);
    // Not enough depth left to hold even one item: the list stays empty.
    let n = if cases.rank(item) > fuel { 0 } else { n.max(0) };
    Value::List(Rc::new((0..n).map(|_| value(item, mood, rng, cases, fuel)).collect()))
}

/// How deep generated values of terms with cases nest, unless a term needs more.
const DEPTH: usize = 4;

/// `fuel` is how much deeper cases may still nest. A term that contains
/// itself would otherwise have no reason to stop.
fn value(ty: &Type, mood: Mood, rng: &mut Rng, cases: &Cases, fuel: usize) -> Value {
    match &ty.base {
        Base::Num(Num::Number) => number_value(ty, rng),
        Base::Num(Num::Real) => Value::Real(real_value(ty, rng)),
        Base::Num(Num::F32) => Value::F32(f32_value(ty, rng)),
        Base::Num(Num::F64) => Value::F64(f64_value(ty, rng)),
        Base::Num(k) => Value::Int(int_value(*k, ty, rng)),
        Base::Text => Value::Text(text_value(ty, mood, rng)),
        Base::Bool => Value::Bool(rng.below(2) == 1),
        Base::List(item) => {
            let n = count_in(ty, 8, rng);
            list_value(ty, item, n, mood, rng, cases, fuel)
        }
        Base::Case(term) => {
            let fuel = fuel.max(cases.rank(ty));
            let fitting: Vec<&CaseDef> = cases.of(term).filter(|c| c.rank < fuel).collect();
            let case = fitting[rng.below(fitting.len() as u64) as usize];
            let values = case.fields.iter().map(|f| value(f, mood, rng, cases, fuel - 1)).collect();
            Value::Case(case.name.as_str().into(), Rc::new(values))
        }
        Base::Any => Value::List(Rc::new(Vec::new())),
    }
}

/// Makes some arguments depend on others, because the interesting inputs are
/// often relationships: a force that is exactly, or one step away from, a
/// whole multiple of a mass is where rounding decides the answer.
fn relate(types: &[&Type], vals: &mut [Value], rng: &mut Rng, cases: &Cases) {
    let of = |wanted: fn(Num) -> bool| -> Vec<usize> {
        (0..types.len()).filter(|i| types[*i].base.num().is_some_and(wanted)).collect()
    };
    let (floats, ints) = (of(|k| k == Num::F32), of(Num::is_whole));

    if floats.len() >= 2 && rng.chance(0.3) {
        let i = rng.pick(&floats);
        let others: Vec<usize> = floats.iter().copied().filter(|j| *j != i).collect();
        let Value::F32(b) = vals[rng.pick(&others)] else { return };
        let k = if !ints.is_empty() && rng.chance(0.5) {
            let Value::Int(Int::Small(n)) = vals[rng.pick(&ints)] else { return };
            n.saturating_add(rng.below(2) as i64)
        } else {
            1 + rng.below(12) as i64
        };
        let exact = (k as f64 * b as f64) as f32;
        let candidate = match rng.below(3) {
            0 => exact,
            1 => exact.next_down(),
            _ => exact.next_up(),
        };
        if candidate.is_finite() && types[i].admits(&Value::F32(candidate), cases) {
            vals[i] = Value::F32(candidate);
        }
    }

    if ints.len() >= 2 && rng.chance(0.2) {
        let i = rng.pick(&ints);
        let others: Vec<usize> = ints.iter().copied().filter(|j| *j != i).collect();
        let Value::Int(b) = &vals[rng.pick(&others)] else { return };
        let candidate = Value::Int(b.add(&small(rng.between(-1, 1))));
        if types[i].admits(&candidate, cases) {
            vals[i] = candidate;
        }
    }
}

/// One set of arguments, all satisfying their terms.
pub fn args(types: &[&Type], rng: &mut Rng, cases: &Cases) -> Vec<Value> {
    let mut vals: Vec<Value> = types
        .iter()
        .map(|t| {
            let m = mood(rng);
            value(t, m, rng, cases, DEPTH)
        })
        .collect();
    relate(types, &mut vals, rng, cases);
    vals
}

/// A wrong count for a term whose valid counts are `lo..=hi`.
fn wrong_count(lo: i64, hi: i64, rng: &mut Rng) -> i64 {
    if lo > 0 && rng.chance(0.5) { lo - 1 } else { hi + 1 + rng.below(3) as i64 }
}

/// A value that breaks a term: just outside its range, the wrong length, a
/// character that is not allowed, or a list holding one bad item. None if
/// the type accepts everything.
pub fn outside(ty: &Type, rng: &mut Rng, cases: &Cases) -> Option<Value> {
    let m = mood(rng);
    let count = match (&ty.lo, &ty.hi) {
        (Some(Value::Int(l)), Some(Value::Int(h))) => l.small().zip(h.small()),
        _ => None,
    };
    let broken = match (&ty.base, &ty.lo, &ty.hi) {
        // Past either end of the range, or of the type when it has ends of
        // its own. A plain Integer with no range has nothing outside it.
        (Base::Num(k), _, _) if k.is_whole() => {
            let (lo, hi) = match (&ty.lo, &ty.hi) {
                (Some(Value::Int(l)), Some(Value::Int(h))) => (Some(l.clone()), Some(h.clone())),
                _ => match k.ends() {
                    Some((l, h)) => (Some(l), Some(h)),
                    None => ((*k == Num::Natural).then(|| small(0)), None),
                },
            };
            let far = small(2 + rng.below(100) as i64);
            let below = |by: &Int| lo.as_ref().map(|l| l.sub(by));
            let above = |by: &Int| hi.as_ref().map(|h| h.add(by));
            let tries = match rng.below(4) {
                0 => [below(&small(1)), above(&small(1))],
                1 => [above(&small(1)), below(&small(1))],
                2 => [below(&far), above(&far)],
                _ => [above(&far), below(&far)],
            };
            Value::Int(tries.into_iter().flatten().next()?)
        }
        (Base::Num(k), Some(_), Some(_)) => {
            let (low, high) = real_ends(ty)?;
            let d = match rng.below(4) {
                0 => low.next_down(),
                1 => high.next_up(),
                2 => low - 1.0 - rng.unit() * 100.0,
                _ => high + 1.0 + rng.unit() * 100.0,
            };
            match k {
                Num::F32 => {
                    let x = match rng.below(2) {
                        0 => (low as f32).next_down(),
                        _ => (high as f32).next_up(),
                    };
                    Value::F32(if rng.chance(0.5) && (d as f32).is_finite() { d as f32 } else { x })
                }
                Num::F64 => Value::F64(d),
                _ => Value::Real(d),
            }
        }
        (Base::Text, _, _) => {
            let bad_char =
                ty.alphabet.as_ref().and_then(|allowed| ['x', '?', ' ', '0'].into_iter().find(|c| !allowed.contains(*c)));
            let by_char = bad_char.is_some() && (count.is_none() || rng.chance(0.5));
            if by_char {
                // The right length, with one character that is not allowed.
                let mut chars: Vec<char> = text_value(ty, m, rng).chars().collect();
                if chars.is_empty() {
                    return None;
                }
                let at = rng.below(chars.len() as u64) as usize;
                chars[at] = bad_char?;
                Value::Text(chars.into_iter().collect())
            } else {
                let (lo, hi) = count?;
                let n = wrong_count(lo, hi, rng);
                Value::Text(match &ty.alphabet {
                    Some(allowed) => text_from(allowed, n, m, rng),
                    None => text_of_len(n, rng),
                })
            }
        }
        (Base::List(elem), _, _) => {
            let bad_item = ty.elem.as_deref().and_then(|item| outside(item, rng, cases));
            let by_item = bad_item.is_some() && (count.is_none() || rng.chance(0.5));
            if by_item {
                // The right number of items, with one that breaks its own term.
                let n = count_in(ty, 8, rng);
                let Value::List(items) = list_value(ty, elem, n, m, rng, cases, DEPTH) else { unreachable!() };
                if items.is_empty() {
                    return None;
                }
                let mut items = (*items).clone();
                let at = rng.below(items.len() as u64) as usize;
                items[at] = bad_item?;
                Value::List(Rc::new(items))
            } else {
                let (lo, hi) = count?;
                list_value(ty, elem, wrong_count(lo, hi, rng), m, rng, cases, DEPTH)
            }
        }
        _ => return None,
    };
    // Guard against a "broken" value that happens to be valid.
    (!ty.admits(&broken, cases)).then_some(broken)
}

/// Every combination of valid arguments, when the types are small enough to list.
pub fn enumerate(types: &[&Type], limit: u64) -> Option<Vec<Vec<Value>>> {
    let mut domains: Vec<Vec<Value>> = Vec::new();
    let mut total: u64 = 1;
    for t in types {
        let domain: Vec<Value> = match (&t.base, &t.lo, &t.hi) {
            (Base::Bool, _, _) => vec![Value::Bool(false), Value::Bool(true)],
            (Base::Num(k), _, _) if k.is_whole() => {
                let (l, h) = match (&t.lo, &t.hi) {
                    (Some(Value::Int(l)), Some(Value::Int(h))) => (l.clone(), h.clone()),
                    _ => k.ends()?,
                };
                // Few enough to list, so few enough to count on a machine.
                let (l, h) = (l.small()?, h.small()?);
                if h as i128 - l as i128 + 1 > limit as i128 {
                    return None;
                }
                (l..=h).map(Value::int).collect()
            }
            _ => return None,
        };
        total = total.checked_mul(domain.len() as u64)?;
        if total > limit {
            return None;
        }
        domains.push(domain);
    }
    let mut out: Vec<Vec<Value>> = vec![Vec::new()];
    for domain in &domains {
        out = out
            .into_iter()
            .flat_map(|prefix| {
                domain.iter().map(move |v| {
                    let mut row = prefix.clone();
                    row.push(v.clone());
                    row
                })
            })
            .collect();
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `*.req.md` file under a folder of the repository.
    fn specs(folder: &str) -> Vec<std::path::PathBuf> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
        let mut found: Vec<_> = std::fs::read_dir(root)
            .expect("the folder exists")
            .map(|entry| entry.expect("readable").path())
            .filter(|path| path.to_string_lossy().ends_with(".req.md"))
            .collect();
        found.sort();
        found
    }

    /// The generator's two promises, tried on every term used by a
    /// requirement in the repository's own spec files: a generated value
    /// satisfies its term, and a value made to break a term breaks it.
    #[test]
    fn generated_values_satisfy_their_terms_and_broken_ones_do_not() {
        let mut files = specs("examples");
        files.extend(specs("tests/fixtures"));
        if cfg!(feature = "bootstrap") {
            // The files that say what a number is must check. Any other that
            // does not check yet has no terms to try.
            let said = |file: &std::path::Path| ["numbers", "conversions", "tolerance"].iter().any(|name| file.ends_with(format!("{name}.req.md")));
            let checks = |file: &std::path::PathBuf| said(file) || crate::analyze(&std::fs::read_to_string(file).expect("readable")).model.is_some();
            files.extend(specs("docs/reqs").into_iter().filter(checks));
        }
        let (mut made, mut broken) = (0, 0);
        for file in files {
            let text = std::fs::read_to_string(&file).expect("readable");
            let model = crate::analyze(&text).model.unwrap_or_else(|| panic!("{} does not check", file.display()));
            let mut rng = Rng::new(7);
            for req in &model.reqs {
                let types: Vec<&Type> = req.params.iter().map(|(_, t)| t).collect();
                for _ in 0..2_000 {
                    for (value, ty) in args(&types, &mut rng, &model.cases).iter().zip(&types) {
                        assert!(ty.admits(value, &model.cases), "{}: {value} is outside {}", req.name, ty.describe());
                        made += 1;
                    }
                    for ty in &types {
                        if let Some(value) = outside(ty, &mut rng, &model.cases) {
                            assert!(!ty.admits(&value, &model.cases), "{}: {value} is inside {}", req.name, ty.describe());
                            broken += 1;
                        }
                    }
                }
            }
        }
        assert!(made > 10_000 && broken > 1_000, "only {made} made and {broken} broken");
    }

    fn of(kind: Num) -> Type {
        Type::plain(Base::Num(kind))
    }

    fn ranged(kind: Num, lo: Value, hi: Value) -> Type {
        let mut ty = of(kind);
        (ty.lo, ty.hi) = (Some(lo), Some(hi));
        ty
    }

    fn between(kind: Num, lo: i64, hi: i64) -> Type {
        ranged(kind, Value::int(lo), Value::int(hi))
    }

    /// So many values made up for a type, each of which belongs to it.
    fn made(ty: &Type, many: usize, seed: u64) -> Vec<Value> {
        let (cases, mut rng) = (Cases::default(), Rng::new(seed));
        (0..many)
            .map(|_| {
                let v = value(ty, mood(&mut rng), &mut rng, &cases, DEPTH);
                assert!(ty.admits(&v, &cases), "{v} is outside {}", ty.describe());
                v
            })
            .collect()
    }

    fn integers(ty: &Type, many: usize) -> Vec<Int> {
        let whole = |v: Value| match v {
            Value::Int(n) => n,
            other => panic!("{other} is not an Integer"),
        };
        made(ty, many, 5).into_iter().map(whole).collect()
    }

    fn reals(ty: &Type, many: usize) -> Vec<f64> {
        let part = |v: Value| match v {
            Value::Real(x) | Value::F64(x) => x,
            Value::F32(x) => x as f64,
            other => panic!("{other} is not a Real"),
        };
        made(ty, many, 5).into_iter().map(part).collect()
    }

    fn count<T>(all: &[T], which: impl Fn(&T) -> bool) -> usize {
        all.iter().filter(|x| which(x)).count()
    }

    /// When every input can be listed, each one is listed exactly once.
    #[test]
    fn small_inputs_are_listed_in_full() {
        let (a, b, flag) = (between(Num::Integer, -2, 2), between(Num::Natural, 10, 12), Type::plain(Base::Bool));
        let all = enumerate(&[&a, &b, &flag], 1_000).expect("thirty inputs fit");
        assert_eq!(all.len(), 5 * 3 * 2);
        let mut seen: Vec<String> = all.iter().map(|row| format!("{row:?}")).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 30, "an input is listed twice");
        assert!(all.iter().all(|row| a.admits(&row[0], &Cases::default()) && b.admits(&row[1], &Cases::default())));
        assert!(enumerate(&[&a, &b, &flag], 29).is_none(), "one over the limit");
        for kind in [Num::Integer, Num::Natural, Num::Number, Num::Real, Num::F32, Num::F64] {
            assert!(enumerate(&[&of(kind)], 1_000).is_none(), "{kind} without a range cannot be listed");
        }
        assert!(enumerate(&[&ranged(Num::Real, Value::Real(0.0), Value::Real(1.0))], 1_000).is_none(), "a Real cannot be listed");
        assert!(enumerate(&[&ranged(Num::Number, Value::int(0), Value::int(3))], 1_000).is_none(), "a Number may be a Real");
        assert!(enumerate(&[&Type::plain(Base::Text)], 1_000).is_none());
    }

    /// An Integer with a range is listed from end to end, as Integers.
    #[test]
    fn a_ranged_integer_is_listed_in_full() {
        let dozen = between(Num::Integer, -1, 12);
        let all = enumerate(&[&dozen, &Type::plain(Base::Bool)], 1_000).expect("twenty-eight inputs fit");
        assert_eq!(all.len(), 14 * 2);
        assert!(all.iter().all(|row| matches!(row[0], Value::Int(_))));
        assert_eq!(all[0][0].to_string(), "-1");
        assert_eq!(all[27][0].to_string(), "12");
        // A range past 64 bits has too many values, or ends that cannot be counted to.
        let two_64 = Int::Small(1).shifted(64);
        let far = ranged(Num::Integer, Value::Int(two_64.clone()), Value::Int(two_64.add(&Int::Small(3))));
        assert!(enumerate(&[&far], 1_000).is_none());
        assert!(enumerate(&[&between(Num::Integer, i64::MIN, i64::MAX)], 200_000).is_none());
    }

    /// A sized type for an Integer has ends of its own, so a small one is
    /// listed without a range.
    #[test]
    fn a_small_sized_type_is_listed_in_full() {
        let all = enumerate(&[&of(Num::U8)], 1_000).expect("256 inputs fit");
        assert_eq!(all.len(), 256);
        assert_eq!((all[0][0].to_string(), all[255][0].to_string()), ("0".to_string(), "255".to_string()));
        let all = enumerate(&[&of(Num::I8)], 1_000).expect("256 inputs fit");
        assert_eq!((all[0][0].to_string(), all[255][0].to_string()), ("-128".to_string(), "127".to_string()));
        assert_eq!(enumerate(&[&of(Num::U16)], 200_000).map(|all| all.len()), Some(65_536));
        assert_eq!(enumerate(&[&of(Num::U8), &of(Num::I8)], 200_000).map(|all| all.len()), Some(65_536));
        assert!(enumerate(&[&of(Num::U8)], 255).is_none());
        assert!(enumerate(&[&of(Num::U8), &of(Num::U16)], 200_000).is_none());
        for kind in [Num::I32, Num::U32, Num::I64, Num::U64] {
            assert!(enumerate(&[&of(kind)], 200_000).is_none(), "{kind}");
        }
        // A range on one narrows it.
        assert_eq!(enumerate(&[&between(Num::U64, 5, 9)], 1_000).map(|all| all.len()), Some(5));
    }

    /// An Integer without a range: mostly small, with the ends of the sized
    /// types and a step past them, numbers around the last Integer 64 bits
    /// of precision count without a gap, and a few of many digits.
    #[test]
    fn integers_are_made_up_small_at_the_ends_of_sized_types_and_past_64_bits() {
        let all = integers(&of(Num::Integer), 4_000);
        let (most, least) = (Int::Small(i64::MAX), Int::Small(i64::MIN));
        let near = |n: &Int, centre: &Int| n.sub(centre).abs() <= Int::Small(3);
        let ends: Vec<Int> = [Num::I8, Num::I16, Num::I32, Num::I64, Num::U8, Num::U16, Num::U32, Num::U64]
            .iter()
            .filter_map(|k| k.ends())
            .flat_map(|(lo, hi)| [lo, hi])
            .filter(|end| !end.is_zero())
            .collect();
        let small = count(&all, |n| n.abs() <= Int::Small(20));
        let unit = count(&all, |n| n.abs() <= Int::Small(1));
        let at_end = count(&all, |n| ends.contains(n));
        let by_end = count(&all, |n| ends.iter().any(|end| near(n, end)));
        let above = count(&all, |n| *n > most);
        let below = count(&all, |n| *n < least);
        let limit = Int::Small(1 << 53);
        let by_limit = count(&all, |n| near(&n.abs(), &limit));
        let long = count(&all, |n| n.to_string().len() > 30);
        assert!(small > 1_200 && unit > 300, "{small} small, {unit} of zero, one and minus one");
        assert!(at_end > 40 && by_end > 400, "{at_end} at an end of a sized type, {by_end} by one");
        assert!(above > 100 && below > 60, "{above} above 64 bits, {below} below");
        assert!(by_limit > 150 && long > 100, "{by_limit} by 2^53, {long} of many digits");
        for end in &ends {
            assert!(all.iter().any(|n| near(n, end)), "nothing by {end}");
        }
        assert!(all.contains(&most.add(&Int::Small(1))) || all.contains(&Int::from_u64(u64::MAX).add(&Int::Small(1))), "a step past the end of 64 bits");
        assert!(all.iter().any(|n| n.is_negative()) && all.contains(&Int::Small(0)));
    }

    /// A Natural is made up as an Integer is, and is never below zero.
    #[test]
    fn naturals_are_never_below_zero() {
        let all = integers(&of(Num::Natural), 4_000);
        assert!(all.iter().all(|n| !n.is_negative()));
        assert!(count(&all, |n| n.is_zero()) > 50);
        assert!(count(&all, |n| *n <= Int::Small(20)) > 1_200);
        assert!(count(&all, |n| *n > Int::from_u64(u64::MAX)) > 100, "some are past 64 bits");
        let all = integers(&between(Num::Natural, 0, 5), 500);
        assert!(all.iter().all(|n| !n.is_negative()) && all.contains(&Int::Small(0)) && all.contains(&Int::Small(5)));
        let unsigned = integers(&of(Num::U64), 2_000);
        assert!(unsigned.iter().all(|n| !n.is_negative()));
    }

    /// With a range: its two ends and the numbers next to them often, zero
    /// when it is inside, and the rest spread over the range.
    #[test]
    fn ranged_integers_lean_on_their_ends() {
        let all = integers(&between(Num::Integer, -1_000, 5_000), 2_000);
        for (n, least) in [(-1_000, 150), (5_000, 150), (-999, 150), (4_999, 150), (0, 20)] {
            let found = count(&all, |m| *m == Int::Small(n));
            assert!(found > least, "{n} was made up {found} times");
        }
        assert!(count(&all, |n| Int::Small(100) < *n && *n < Int::Small(4_900)) > 200, "the rest are spread between");
        // Zero is not offered when the range leaves it out.
        let all = integers(&between(Num::Integer, 10, 5_000), 2_000);
        assert!(all.iter().all(|n| Int::Small(10) <= *n && *n <= Int::Small(5_000)));
        // A range may be of any length, and its values are spread over all of it.
        let (lo, hi) = (Int::Small(1).shifted(70).neg(), Int::Small(1).shifted(80));
        let far = ranged(Num::Integer, Value::Int(lo.clone()), Value::Int(hi.clone()));
        let all = integers(&far, 2_000);
        assert!(all.contains(&lo) && all.contains(&hi) && all.contains(&hi.sub(&Int::Small(1))));
        assert!(count(&all, |n| *n > Int::Small(1).shifted(79)) > 50 && count(&all, |n| *n > Int::Small(i64::MAX)) > 200);
        // A range of one value has one value.
        assert!(integers(&between(Num::Integer, 7, 7), 100).iter().all(|n| *n == Int::Small(7)));
    }

    /// A sized type for an Integer: its two ends and the numbers next to
    /// them, zero, one and minus one, and the rest spread over the type.
    #[test]
    fn sized_integers_reach_the_ends_of_their_type() {
        for kind in [Num::I8, Num::I16, Num::I32, Num::I64, Num::U8, Num::U16, Num::U32, Num::U64] {
            let (lo, hi) = kind.ends().expect("a sized type has ends");
            let all = integers(&of(kind), 2_000);
            assert!(all.iter().all(|n| kind.holds(n)));
            let one = Int::Small(1);
            for (edge, least) in [(lo.clone(), 100), (hi.clone(), 100), (lo.add(&one), 100), (hi.sub(&one), 100), (Int::Small(0), 20), (one.clone(), 20)] {
                let found = count(&all, |n| *n == edge);
                assert!(found > least, "{kind}: {edge} was made up {found} times");
            }
            assert_eq!(all.contains(&Int::Small(-1)), kind.signed(), "{kind}");
            let middle = count(&all, |n| lo.add(&Int::Small(3)) < *n && *n < hi.sub(&Int::Small(3)) && n.abs() > Int::Small(20));
            assert!(middle > 100, "{kind}: only {middle} away from the ends and from zero");
        }
        // A term on a sized type keeps to its range.
        let level = integers(&between(Num::U8, 0, 200), 1_000);
        assert!(level.iter().all(|n| *n <= Int::Small(200)) && level.contains(&Int::Small(200)) && level.contains(&Int::Small(199)));
    }

    /// A Real: whole ones, those and a half, the ends of its range, numbers
    /// between, and the next Real above or below. Never an infinity and
    /// never not a number.
    #[test]
    fn reals_are_made_up_finite_whole_halved_and_between() {
        let plain = of(Num::Real);
        let all = reals(&plain, 4_000);
        assert!(all.iter().all(|x| x.is_finite()));
        assert!(all.iter().all(|x| *x != 0.0 || x.is_sign_positive()), "a plain Real has one zero worth offering");
        let whole = count(&all, |x| x.fract() == 0.0);
        let halves = count(&all, |x| x.fract().abs() == 0.5);
        let between = count(&all, |x| x.fract() != 0.0 && x.fract().abs() != 0.5);
        let beside = count(&all, |x| x.fract() != 0.0 && (x.next_up().fract() == 0.0 || x.next_down().fract() == 0.0));
        let tiny = count(&all, |x| *x != 0.0 && x.abs() <= 1.0e-99);
        assert!(whole > 800 && halves > 150 && between > 800, "{whole} whole, {halves} and a half, {between} between");
        assert!(beside > 50 && tiny > 30, "{beside} beside a whole one, {tiny} very small");
        assert!(all.iter().any(|x| *x < 0.0) && all.contains(&0.0) && all.contains(&0.1));
        // With a range, the ends and the Reals next to them, and nothing outside.
        let share = ranged(Num::Real, Value::Real(0.0), Value::Real(1.5));
        let all = reals(&share, 2_000);
        assert!(all.iter().all(|x| (0.0..=1.5).contains(x)));
        for edge in [0.0, 1.5, 1.5f64.next_down(), 5e-324, 1.0, 0.5] {
            assert!(all.contains(&edge), "{edge:?} was never made up");
        }
        assert!(count(&all, |x| x.fract() != 0.0 && *x != 0.5 && *x != 1.5) > 500);
        // A range written with Integers is a range of Reals.
        let pixels = ranged(Num::Real, Value::Real(-4096.0), Value::Real(4096.0));
        let all = made(&pixels, 2_000, 5);
        assert!(all.iter().all(|v| matches!(v, Value::Real(x) if x.abs() <= 4096.0)));
        assert!(all.iter().any(|v| v.same(&Value::Real(-4096.0))) && all.iter().any(|v| v.same(&Value::Real(4096.0))));
    }

    /// Without a range a few Reals are very large, as a few are very small.
    #[test]
    fn reals_without_a_range_are_sometimes_very_large() {
        for kind in [Num::Real, Num::Number] {
            let all = made(&of(kind), 4_000, 5);
            let large = count(&all, |v| matches!(v, Value::Real(x) if x.abs() >= 1.0e15));
            assert!(large > 20, "{kind}: {large} very large");
            assert!(all.iter().any(|v| matches!(v, Value::Real(x) if x.abs() >= 1.0e100)), "{kind}");
        }
    }

    /// Some generated f64s are not f32s, and all are inside their term. The
    /// largest and the smallest numbers 64 bits hold are among them, and
    /// both zeros.
    #[test]
    fn f64s_are_generated_inside_their_term_and_between_f32s() {
        for ty in [of(Num::F64), ranged(Num::F64, Value::F64(0.0), Value::F64(1.5))] {
            let all = made(&ty, 2_000, 5);
            assert!(all.iter().all(|v| matches!(v, Value::F64(x) if x.is_finite())));
            let between = count(&all, |v| matches!(v, Value::F64(x) if *x as f32 as f64 != *x));
            let whole = count(&all, |v| matches!(v, Value::F64(x) if x.fract() == 0.0));
            assert!(between > 100 && whole > 100, "{between} {whole}");
        }
        let all = made(&of(Num::F64), 4_000, 5);
        for edge in [f64::MAX, -f64::MAX, 5e-324, -5e-324, f64::MIN_POSITIVE, 0.0, -0.0] {
            assert!(all.iter().any(|v| v.same(&Value::F64(edge))), "{edge:?} was never made up");
        }
        // The zero below zero is offered only where the term lets it in.
        let from_zero = made(&ranged(Num::F64, Value::F64(0.0), Value::F64(1.5)), 2_000, 5);
        assert!(from_zero.iter().any(|v| v.same(&Value::F64(0.0))));
        let above = made(&ranged(Num::F64, Value::F64(0.5), Value::F64(1.5)), 2_000, 5);
        assert!(above.iter().all(|v| matches!(v, Value::F64(x) if (0.5..=1.5).contains(x))));
    }

    /// An f32 is made up at its own precision: every value is exactly a
    /// number of 32 bits, with the largest and the smallest and both zeros.
    #[test]
    fn f32s_are_made_up_at_their_own_precision() {
        let all = made(&of(Num::F32), 4_000, 5);
        assert!(all.iter().all(|v| matches!(v, Value::F32(x) if x.is_finite())), "every one is held in 32 bits");
        for edge in [f32::MAX, -f32::MAX, f32::from_bits(1), -f32::from_bits(1), f32::MIN_POSITIVE, 16777216.0, 0.0, -0.0, 0.1, 0.5] {
            assert!(all.iter().any(|v| v.same(&Value::F32(edge))), "{edge:?} was never made up");
        }
        let singles = reals(&of(Num::F32), 4_000);
        let whole = count(&singles, |x| x.fract() == 0.0);
        let halves = count(&singles, |x| x.fract().abs() == 0.5);
        let between = count(&singles, |x| x.fract() != 0.0 && x.fract().abs() != 0.5);
        assert!(whole > 800 && halves > 150 && between > 800, "{whole} whole, {halves} and a half, {between} between");
        // In a range, the ends are the f32s nearest to those written.
        let force = ranged(Num::F32, Value::F32(0.0), Value::F32(0.1));
        let all = made(&force, 2_000, 5);
        assert!(all.iter().all(|v| matches!(v, Value::F32(x) if (0.0..=0.1f32).contains(x))));
        for edge in [0.0, 0.1f32, 0.1f32.next_down(), f32::from_bits(1)] {
            assert!(all.iter().any(|v| v.same(&Value::F32(edge))), "{edge:?} was never made up");
        }
        // An f32 that depends on another is still one of its term.
        let (cases, mut rng) = (Cases::default(), Rng::new(9));
        let mass = ranged(Num::F32, Value::F32(1.0), Value::F32(50.0));
        let times = ranged(Num::Integer, Value::int(0), Value::int(9));
        for _ in 0..2_000 {
            let row = args(&[&force, &mass, &times, &mass], &mut rng, &cases);
            assert!(matches!(row[0], Value::F32(_)) && force.admits(&row[0], &cases) && mass.admits(&row[1], &cases) && mass.admits(&row[3], &cases));
        }
    }

    /// A Number: an Integer about half the time and a Real the other half.
    /// A Real that happens to be whole is offered as a Real.
    #[test]
    fn a_number_is_an_integer_about_half_the_time_and_a_real_the_other_half() {
        let all = made(&of(Num::Number), 2_000, 5);
        let whole = count(&all, |v| matches!(v, Value::Int(_)));
        let parts = count(&all, |v| matches!(v, Value::Real(_)));
        assert_eq!(whole + parts, 2_000, "a Number is an Integer or a plain Real");
        assert!((800..=1_200).contains(&whole), "{whole} Integers of 2000");
        assert!(count(&all, |v| matches!(v, Value::Real(x) if x.fract() == 0.0)) > 100, "whole Reals stay Reals");
        assert!(all.iter().all(|v| !matches!(v, Value::Real(x) if !x.is_finite())));
        assert!(all.iter().any(|v| matches!(v, Value::Int(n) if *n > Int::Small(i64::MAX))), "an Integer past 64 bits");
        // Both are offered within a few hundred tries, whatever the seed.
        for seed in 0..20 {
            let few = made(&of(Num::Number), 200, seed);
            let whole = count(&few, |v| matches!(v, Value::Int(_)));
            assert!((50..=150).contains(&whole), "seed {seed}: {whole} Integers of 200");
        }
        // With a range, both sorts keep to it.
        let ty = ranged(Num::Number, Value::int(0), Value::int(10));
        let all = made(&ty, 2_000, 5);
        let whole = count(&all, |v| matches!(v, Value::Int(_)));
        assert!((800..=1_200).contains(&whole), "{whole} Integers of 2000");
        assert!(all.iter().any(|v| v.same(&Value::int(0))) && all.iter().any(|v| v.same(&Value::int(10))));
        assert!(all.iter().any(|v| v.same(&Value::Real(10.0))) && all.iter().any(|v| matches!(v, Value::Real(x) if x.fract() != 0.0)));
        // A range with no Integer in it gives Reals only.
        let narrow = ranged(Num::Number, Value::Real(0.25), Value::Real(0.75));
        assert!(made(&narrow, 500, 5).iter().all(|v| matches!(v, Value::Real(x) if (0.25..=0.75).contains(x))));
    }

    /// A value made to break a type breaks it, and a type that admits every
    /// number of its sort has nothing outside it.
    #[test]
    fn a_type_or_a_range_can_be_broken_just_outside_it() {
        let (cases, mut rng) = (Cases::default(), Rng::new(5));
        // Now and then a value meant to be outside is not, and none is given.
        let broken = |ty: &Type, rng: &mut Rng| -> Vec<Value> {
            let all: Vec<Value> = (0..300).filter_map(|_| outside(ty, rng, &cases)).collect();
            assert!(all.len() > 200, "{} has an outside, but only {} were made", ty.describe(), all.len());
            for v in &all {
                assert!(!ty.admits(v, &cases), "{v} is inside {}", ty.describe());
            }
            all
        };
        let has = |all: &[Value], want: Value| all.iter().any(|v| v.same(&want));
        // One step outside a range, also where the range ends where 64 bits do.
        let ends = between(Num::Integer, i64::MIN, i64::MAX);
        let all = broken(&ends, &mut rng);
        assert!(has(&all, Value::Int(Int::Small(i64::MAX).add(&Int::Small(1)))) && has(&all, Value::Int(Int::Small(i64::MIN).sub(&Int::Small(1)))));
        let all = broken(&between(Num::Integer, 0, 9), &mut rng);
        assert!(has(&all, Value::int(-1)) && has(&all, Value::int(10)) && all.iter().any(|v| matches!(v, Value::Int(n) if *n > Int::Small(11))));
        // A sized type has ends of its own, and a Natural has one.
        let all = broken(&of(Num::U8), &mut rng);
        assert!(has(&all, Value::int(-1)) && has(&all, Value::int(256)));
        let all = broken(&of(Num::I8), &mut rng);
        assert!(has(&all, Value::int(-129)) && has(&all, Value::int(128)));
        let all = broken(&of(Num::U64), &mut rng);
        assert!(has(&all, Value::int(-1)) && has(&all, Value::Int(Int::Small(1).shifted(64))));
        let all = broken(&of(Num::I64), &mut rng);
        assert!(all.iter().all(|v| matches!(v, Value::Int(n) if n.small().is_none())), "only past 64 bits");
        let all = broken(&of(Num::Natural), &mut rng);
        assert!(has(&all, Value::int(-1)) && all.iter().all(|v| matches!(v, Value::Int(n) if n.is_negative())));
        let all = broken(&between(Num::U8, 0, 200), &mut rng);
        assert!(has(&all, Value::int(201)) && has(&all, Value::int(-1)));
        // The Reals next to the ends of a range are tried, in the type's own sort of value.
        let share = ranged(Num::F64, Value::F64(0.0), Value::F64(1.0));
        let all = broken(&share, &mut rng);
        assert!(has(&all, Value::F64(-5e-324)) && has(&all, Value::F64(1.0f64.next_up())) && all.iter().all(|v| matches!(v, Value::F64(x) if x.is_finite())));
        let all = broken(&ranged(Num::Real, Value::Real(0.0), Value::Real(1.0)), &mut rng);
        assert!(has(&all, Value::Real(-5e-324)) && has(&all, Value::Real(1.0f64.next_up())));
        let all = broken(&ranged(Num::F32, Value::F32(0.0), Value::F32(1.0)), &mut rng);
        assert!(has(&all, Value::F32(-f32::from_bits(1))) && has(&all, Value::F32(1.0f32.next_up())));
        let all = broken(&ranged(Num::Number, Value::int(0), Value::int(9)), &mut rng);
        assert!(all.iter().all(|v| matches!(v, Value::Real(x) if *x < 0.0 || *x > 9.0)));
        for kind in [Num::Integer, Num::Number, Num::Real, Num::F32, Num::F64] {
            assert!(outside(&of(kind), &mut rng, &cases).is_none(), "{kind} admits every number of its sort");
        }
        assert!(outside(&Type::plain(Base::Bool), &mut rng, &cases).is_none());
        // A list is broken by one item that breaks its own type.
        let mut levels = Type::plain(Base::list(Base::Num(Num::U8)));
        levels.elem = Some(Box::new(of(Num::U8)));
        let all: Vec<Value> = (0..300).filter_map(|_| outside(&levels, &mut rng, &cases)).collect();
        assert!(all.len() > 100 && all.iter().all(|v| !levels.admits(v, &cases)));
    }

    /// Every argument made up for a requirement belongs to the type of its
    /// parameter, for each of the fourteen types.
    #[test]
    fn arguments_of_every_type_for_a_number_belong_to_it() {
        let (cases, mut rng) = (Cases::default(), Rng::new(3));
        let types: Vec<Type> = crate::num::NUMS.iter().map(|(_, kind)| of(*kind)).collect();
        let each: Vec<&Type> = types.iter().collect();
        for _ in 0..3_000 {
            for (value, ty) in args(&each, &mut rng, &cases).iter().zip(&each) {
                assert!(ty.admits(value, &cases), "{value} is outside {}", ty.describe());
            }
        }
    }
}
