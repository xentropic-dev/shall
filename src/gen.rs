//! Invents inputs. Values are biased toward the places where implementations
//! disagree: range bounds, whole numbers, values one step either side of an
//! exact multiple, and text with characters wider than one byte.

use crate::ast::*;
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

fn int_value(ty: &Type, rng: &mut Rng) -> i64 {
    let (lo, hi) = match (&ty.lo, &ty.hi) {
        (Some(Value::Int(l)), Some(Value::Int(h))) => (*l, *h),
        _ => (-1_000_000, 1_000_000),
    };
    let v = match rng.below(10) {
        0 => lo,
        1 => hi,
        2 => lo.saturating_add(1),
        3 => hi.saturating_sub(1),
        4 => rng.pick(&[0, 1, -1, 2, 10]),
        5 | 6 if ty.bounded() => lo.saturating_add(rng.below(16) as i64),
        5 | 6 => rng.between(-20, 20),
        _ => rng.between(lo, hi),
    };
    v.clamp(lo, hi)
}

fn f32_value(ty: &Type, rng: &mut Rng) -> f32 {
    let (lo, hi) = match (&ty.lo, &ty.hi) {
        (Some(Value::F32(l)), Some(Value::F32(h))) => (*l, *h),
        _ => (-1.0e6, 1.0e6),
    };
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
            // Crowd toward the low end, where small magnitudes live.
            let u = rng.unit();
            spread(u * u * u * u)
        }
        _ => spread(rng.unit()),
    };
    v.clamp(lo, hi)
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
        (Some(Value::Int(l)), Some(Value::Int(h))) => (*l, *h),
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
        Base::Int => Value::Int(int_value(ty, rng)),
        Base::F32 => Value::F32(f32_value(ty, rng)),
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
    let of = |base: Base| -> Vec<usize> { (0..types.len()).filter(|i| types[*i].base == base).collect() };
    let (floats, ints) = (of(Base::F32), of(Base::Int));

    if floats.len() >= 2 && rng.chance(0.3) {
        let i = rng.pick(&floats);
        let others: Vec<usize> = floats.iter().copied().filter(|j| *j != i).collect();
        let Value::F32(b) = vals[rng.pick(&others)] else { return };
        let k = if !ints.is_empty() && rng.chance(0.5) {
            let Value::Int(n) = vals[rng.pick(&ints)] else { return };
            n + rng.below(2) as i64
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
        let Value::Int(b) = vals[rng.pick(&others)] else { return };
        let candidate = Value::Int(b.saturating_add(rng.between(-1, 1)));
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
        (Some(Value::Int(l)), Some(Value::Int(h))) => Some((*l, *h)),
        _ => None,
    };
    let broken = match (&ty.base, &ty.lo, &ty.hi) {
        (Base::Int, Some(Value::Int(l)), Some(Value::Int(h))) => Value::Int(match rng.below(4) {
            0 => l.saturating_sub(1),
            1 => h.saturating_add(1),
            2 => l.saturating_sub(2 + rng.below(100) as i64),
            _ => h.saturating_add(2 + rng.below(100) as i64),
        }),
        (Base::F32, Some(Value::F32(l)), Some(Value::F32(h))) => Value::F32(match rng.below(4) {
            0 => l.next_down(),
            1 => h.next_up(),
            2 => l - 1.0 - (rng.unit() * 100.0) as f32,
            _ => h + 1.0 + (rng.unit() * 100.0) as f32,
        }),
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
            (Base::Int, Some(Value::Int(l)), Some(Value::Int(h))) => {
                if *h as i128 - *l as i128 + 1 > limit as i128 {
                    return None;
                }
                (*l..=*h).map(Value::Int).collect()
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
            files.extend(specs("docs/reqs"));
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

    /// When every input can be listed, each one is listed exactly once.
    #[test]
    fn small_inputs_are_listed_in_full() {
        let range = |lo: i64, hi: i64| {
            let mut ty = Type::plain(Base::Int);
            (ty.lo, ty.hi) = (Some(Value::Int(lo)), Some(Value::Int(hi)));
            ty
        };
        let (a, b, flag) = (range(-2, 2), range(10, 12), Type::plain(Base::Bool));
        let all = enumerate(&[&a, &b, &flag], 1_000).expect("thirty inputs fit");
        assert_eq!(all.len(), 5 * 3 * 2);
        let mut seen: Vec<String> = all.iter().map(|row| format!("{row:?}")).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 30, "an input is listed twice");
        assert!(enumerate(&[&a, &b, &flag], 29).is_none(), "one over the limit");
        assert!(enumerate(&[&Type::plain(Base::Int)], 1_000).is_none(), "an unranged int cannot be listed");
    }
}
