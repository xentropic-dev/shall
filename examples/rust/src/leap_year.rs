use crate::Rejected;

fn check_year(year: i64) -> Result<(), Rejected> {
    if (1..=9999).contains(&year) { Ok(()) } else { Err(Rejected) }
}

pub fn leap_year(year: i64) -> Result<bool, Rejected> {
    check_year(year)?;
    Ok(year % 4 == 0 && (year % 100 != 0 || year % 400 == 0))
}

pub fn days_in_month(year: i64, month: i64) -> Result<i64, Rejected> {
    check_year(year)?;
    Ok(match month {
        2 if leap_year(year)? => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return Err(Rejected),
    })
}
