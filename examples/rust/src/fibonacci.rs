use crate::Rejected;

/// Iterative, where the spec is recursive.
pub fn fibonacci(n: i64) -> Result<i64, Rejected> {
    if !(0..=90).contains(&n) {
        return Err(Rejected);
    }
    let (mut a, mut b) = (0i64, 1i64);
    for _ in 0..n {
        (a, b) = (b, a + b);
    }
    Ok(a)
}
