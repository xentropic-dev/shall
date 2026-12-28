use crate::Rejected;

pub fn fizzbuzz(n: i64) -> Result<String, Rejected> {
    if !(1..=100).contains(&n) {
        return Err(Rejected);
    }
    Ok(match (n % 3, n % 5) {
        (0, 0) => "FizzBuzz".to_string(),
        (0, _) => "Fizz".to_string(),
        (_, 0) => "Buzz".to_string(),
        _ => n.to_string(),
    })
}
