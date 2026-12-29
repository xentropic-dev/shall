//! Whether an answer matches the right one. `shall match` asks this of every
//! reply, and an example asks it of its two sides. It goes by the type of
//! the answer: docs/reqs/tolerance.req.md says how.

use crate::ast::{Base, Cases, Type, Value};
use crate::num::{self, Content, Num};

#[derive(Debug, PartialEq)]
pub enum Verdict {
    /// The right answer is not a value of the type, so this is no question.
    Misfit,
    /// The right answer holds a Real whose term states no tolerance. The
    /// text names the term.
    Unmatchable(String),
    Different,
    Same,
}

/// What stands in the way of matching a right answer, if anything does.
/// A misfit anywhere outranks a Real that cannot be matched.
fn standing(ty: &Type, cases: &Cases, right: &Value) -> Option<Verdict> {
    let worst = |found: &mut Option<Verdict>, next: Option<Verdict>| match next {
        Some(Verdict::Misfit) => *found = Some(Verdict::Misfit),
        Some(other) if found.is_none() => *found = Some(other),
        _ => {}
    };
    match (&ty.base, right) {
        (Base::Num(k), _) => match num::content(right) {
            Some(Content::Whole(n)) if k.holds(n) => None,
            Some(Content::Part(d)) if k.holds_real(d) => match k {
                Num::Real | Num::Number if ty.tol.is_none() => Some(Verdict::Unmatchable(format!(
                    "`{}` is a Real with no tolerance, so no answer can be matched to it; state one on a term, as in `term Close: {k}, within 0.01`",
                    ty.name
                ))),
                _ => None,
            },
            _ => Some(Verdict::Misfit),
        },
        (Base::Text, Value::Text(_)) | (Base::Bool, Value::Bool(_)) => None,
        (Base::List(_), Value::List(items)) => {
            let plain;
            let item = match (&ty.elem, &ty.base) {
                (Some(item), _) => &**item,
                (None, Base::List(base)) => {
                    plain = Type::plain((**base).clone());
                    &plain
                }
                _ => return Some(Verdict::Misfit),
            };
            let mut found = None;
            for each in items.iter() {
                worst(&mut found, standing(item, cases, each));
            }
            found
        }
        (Base::Case(term), Value::Case(name, values)) => {
            let Some(case) = cases.find(name).filter(|c| *c.term == **term && c.fields.len() == values.len()) else {
                return Some(Verdict::Misfit);
            };
            let mut found = None;
            for (field, value) in case.fields.iter().zip(values.iter()) {
                worst(&mut found, standing(field, cases, value));
            }
            found
        }
        _ => Some(Verdict::Misfit),
    }
}

/// Whether the answer given is the right one, part by part. The right
/// answer is known to be a value of the type that can be matched.
fn same(ty: &Type, cases: &Cases, right: &Value, given: &Value) -> bool {
    match (&ty.base, right, given) {
        (Base::Num(k), _, _) => match (k, num::content(right), num::content(given)) {
            // A sized type for a Real: the same bits. A number of 32 bits is
            // the Real equal to it, so its bits are those of that Real.
            (Num::F32 | Num::F64, Some(Content::Part(r)), Some(Content::Part(g))) => r.to_bits() == g.to_bits(),
            (Num::F32 | Num::F64, _, _) => false,
            // An Integer: the same number, however it arrived.
            (_, Some(Content::Whole(_)), Some(_)) => num::order(right, given).is_some_and(|o| o.is_eq()),
            // A plain Real: within the tolerance, with the right answer on the right.
            (_, Some(Content::Part(_)), Some(_)) => ty.tol.as_ref().is_some_and(|tol| tol.holds(given, right)),
            _ => false,
        },
        (Base::Text, Value::Text(r), Value::Text(g)) => r == g,
        (Base::Bool, Value::Bool(r), Value::Bool(g)) => r == g,
        (Base::List(base), Value::List(r), Value::List(g)) => {
            let plain;
            let item = match &ty.elem {
                Some(item) => &**item,
                None => {
                    plain = Type::plain((**base).clone());
                    &plain
                }
            };
            r.len() == g.len() && r.iter().zip(g.iter()).all(|(r, g)| same(item, cases, r, g))
        }
        (Base::Case(_), Value::Case(name, r), Value::Case(other, g)) => {
            name == other
                && r.len() == g.len()
                && cases.find(name).is_some_and(|case| {
                    case.fields.iter().zip(r.iter().zip(g.iter())).all(|(field, (r, g))| same(field, cases, r, g))
                })
        }
        _ => false,
    }
}

/// By the type of the answer, do these two match? `right` is the answer the
/// spec gives, or the one written in an example. A number in either may be
/// held as an Integer or as a Real of any sort: it is taken as the number
/// it is.
pub fn judge(ty: &Type, cases: &Cases, right: &Value, given: &Value) -> Verdict {
    match standing(ty, cases, right) {
        Some(stop) => stop,
        None if same(ty, cases, right, given) => Verdict::Same,
        None => Verdict::Different,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Tol;
    use crate::num::{Int, Written};
    use std::rc::Rc;

    fn of(kind: Num, tolerance: Option<(&str, bool)>) -> Type {
        let mut ty = Type::plain(Base::Num(kind));
        ty.name = "Close".to_string();
        ty.tol = tolerance.map(|(amount, share)| Tol { amount: Written { negative: false, text: amount.to_string() }, share });
        ty
    }

    fn verdict(ty: &Type, right: Value, given: Value) -> Verdict {
        judge(ty, &Cases::default(), &right, &given)
    }

    #[test]
    fn a_plain_real_is_matched_within_its_tolerance_or_not_at_all() {
        let close = of(Num::Real, Some(("0.01", false)));
        assert_eq!(verdict(&close, Value::Real(5.0), Value::Real(5.01)), Verdict::Same);
        assert_eq!(verdict(&close, Value::Real(5.0), Value::Real(5.02)), Verdict::Different);
        assert_eq!(verdict(&close, Value::Real(5.0), Value::int(5)), Verdict::Same, "5 is the number 5.0");
        assert_eq!(verdict(&close, Value::Real(0.0), Value::Real(-0.0)), Verdict::Same);
        assert_eq!(verdict(&close, Value::int(5), Value::int(5)), Verdict::Misfit, "an Integer is no Real");
        let share = of(Num::Real, Some(("10", true)));
        assert_eq!(verdict(&share, Value::Real(220.0), Value::Real(200.0)), Verdict::Same);
        assert_eq!(verdict(&share, Value::Real(200.0), Value::Real(221.0)), Verdict::Different);
        let bare = of(Num::Real, None);
        assert!(matches!(verdict(&bare, Value::Real(5.0), Value::Real(5.0)), Verdict::Unmatchable(why) if why.contains("Close")));
    }

    #[test]
    fn a_sized_type_is_matched_by_its_bits_and_an_integer_by_its_number() {
        let double = of(Num::F64, None);
        assert_eq!(verdict(&double, Value::F64(0.1), Value::F64(0.1)), Verdict::Same);
        assert_eq!(verdict(&double, Value::F64(0.0), Value::F64(-0.0)), Verdict::Different);
        assert_eq!(verdict(&double, Value::F64(5.0), Value::int(5)), Verdict::Different);
        let single = of(Num::F32, None);
        assert_eq!(verdict(&single, Value::F32(0.1), Value::F32(0.1)), Verdict::Same);
        assert_eq!(verdict(&single, Value::Real(1.5), Value::Real(1.5)), Verdict::Same);
        assert_eq!(verdict(&single, Value::Real(0.1), Value::Real(0.1)), Verdict::Misfit, "32 bits do not hold it");
        let integer = of(Num::Integer, None);
        assert_eq!(verdict(&integer, Value::int(3), Value::Real(3.0)), Verdict::Same);
        assert_eq!(verdict(&integer, Value::int(3), Value::Real(3.5)), Verdict::Different);
        assert_eq!(verdict(&integer, Value::Real(3.0), Value::int(3)), Verdict::Misfit);
        assert_eq!(verdict(&of(Num::U8, None), Value::int(300), Value::int(300)), Verdict::Misfit);
        let huge = Value::Int(Int::Small(1).shifted(80));
        assert_eq!(verdict(&integer, huge.clone(), huge), Verdict::Same);
    }

    #[test]
    fn a_number_goes_by_what_the_right_answer_turns_out_to_be() {
        let bare = of(Num::Number, None);
        assert_eq!(verdict(&bare, Value::int(3), Value::Real(3.0)), Verdict::Same);
        assert!(matches!(verdict(&bare, Value::Real(3.0), Value::Real(3.0)), Verdict::Unmatchable(_)));
        let close = of(Num::Number, Some(("0.5", false)));
        assert_eq!(verdict(&close, Value::Real(3.0), Value::Real(3.5)), Verdict::Same);
        assert_eq!(verdict(&close, Value::int(3), Value::Real(3.5)), Verdict::Different);
    }

    #[test]
    fn a_list_is_matched_item_by_item() {
        let close = of(Num::Real, Some(("0.5", false)));
        let mut list = Type::plain(Base::list(close.base.clone()));
        list.elem = Some(Box::new(close));
        let reals = |xs: &[f64]| Value::List(Rc::new(xs.iter().map(|x| Value::Real(*x)).collect()));
        assert_eq!(verdict(&list, reals(&[1.0, 2.0]), reals(&[1.5, 1.5])), Verdict::Same);
        assert_eq!(verdict(&list, reals(&[1.0, 2.0]), reals(&[1.5, 1.0])), Verdict::Different);
        assert_eq!(verdict(&list, reals(&[1.0, 2.0]), reals(&[1.0])), Verdict::Different);
        assert_eq!(verdict(&list, reals(&[]), reals(&[])), Verdict::Same);
        assert_eq!(verdict(&list, reals(&[1.0]), Value::Real(1.0)), Verdict::Different);
        let mut bare = Type::plain(Base::list(Base::Num(Num::Real)));
        bare.elem = Some(Box::new(of(Num::Real, None)));
        assert!(matches!(verdict(&bare, reals(&[1.0]), reals(&[1.0])), Verdict::Unmatchable(_)));
        assert_eq!(verdict(&bare, reals(&[]), reals(&[])), Verdict::Same, "it holds no Real");
        let mixed = Value::List(Rc::new(vec![Value::Real(1.0), Value::Text("x".to_string())]));
        assert_eq!(verdict(&bare, mixed.clone(), mixed), Verdict::Misfit, "a misfit outranks a Real that cannot be matched");
    }
}
