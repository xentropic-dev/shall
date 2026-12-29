//! Whole numbers of any size: a sign and a size. The arithmetic is done the
//! way it is on paper, which is fast enough for the numbers a spec meets.

use std::cmp::Ordering;
use std::fmt;

/// Each place of a size holds nine decimal digits.
const PLACE: u64 = 1_000_000_000;

/// The size is kept lowest place first, with no zeros at the top, so zero is
/// no places at all. Zero is never negative. Two equal numbers are therefore
/// always kept the same way, and may be compared and hashed as they stand.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Big {
    negative: bool,
    size: Vec<u32>,
}

fn trimmed(mut size: Vec<u32>) -> Vec<u32> {
    while size.last() == Some(&0) {
        size.pop();
    }
    size
}

fn order(a: &[u32], b: &[u32]) -> Ordering {
    // Neither has zeros at the top, so the longer is the larger.
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn sum(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut carry = 0;
    for i in 0..a.len().max(b.len()) {
        let column = *a.get(i).unwrap_or(&0) as u64 + *b.get(i).unwrap_or(&0) as u64 + carry;
        out.push((column % PLACE) as u32);
        carry = column / PLACE;
    }
    if carry > 0 {
        out.push(carry as u32);
    }
    out
}

/// `a` less `b`, for a `b` that is not the larger.
fn difference(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0;
    for (i, place) in a.iter().enumerate() {
        let take = *b.get(i).unwrap_or(&0) as u64 + borrow;
        let have = *place as u64;
        borrow = (have < take) as u64;
        out.push((have + borrow * PLACE - take) as u32);
    }
    trimmed(out)
}

fn times_small(a: &[u32], by: u64) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = 0;
    for place in a {
        let column = *place as u64 * by + carry;
        out.push((column % PLACE) as u32);
        carry = column / PLACE;
    }
    // What is carried past the last place can be more than one place holds.
    while carry > 0 {
        out.push((carry % PLACE) as u32);
        carry /= PLACE;
    }
    trimmed(out)
}

/// A size divided by a small number, rounded down. `by` is at most 2^32.
fn divided_small(a: &[u32], by: u64) -> Vec<u32> {
    let mut out = vec![0u32; a.len()];
    let mut left = 0u64;
    for i in (0..a.len()).rev() {
        let column = left * PLACE + a[i] as u64;
        out[i] = (column / by) as u32;
        left = column % by;
    }
    trimmed(out)
}

fn product(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = vec![0u32; a.len() + b.len()];
    for (i, x) in a.iter().enumerate() {
        let mut carry = 0;
        for (j, y) in b.iter().enumerate() {
            let column = out[i + j] as u64 + *x as u64 * *y as u64 + carry;
            out[i + j] = (column % PLACE) as u32;
            carry = column / PLACE;
        }
        out[i + b.len()] = carry as u32;
    }
    trimmed(out)
}

/// Long division of sizes: the quotient and what is left over. `b` is not zero.
fn shared(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let mut quotient = vec![0u32; a.len()];
    let mut left: Vec<u32> = Vec::new();
    for i in (0..a.len()).rev() {
        // What is left moves up a place and the next place of `a` joins it.
        left.insert(0, a[i]);
        left = trimmed(left);
        // How often `b` goes into that: the largest count whose product is not more.
        let (mut low, mut high) = (0, PLACE - 1);
        while low < high {
            let middle = (low + high).div_ceil(2);
            match order(&times_small(b, middle), &left) {
                Ordering::Greater => high = middle - 1,
                _ => low = middle,
            }
        }
        left = difference(&left, &times_small(b, low));
        quotient[i] = low as u32;
    }
    (trimmed(quotient), left)
}

impl Big {
    fn new(negative: bool, size: Vec<u32>) -> Big {
        let size = trimmed(size);
        Big { negative: negative && !size.is_empty(), size }
    }

    pub fn from_int(n: i64) -> Big {
        let mut size = Vec::new();
        let mut rest = n.unsigned_abs();
        while rest > 0 {
            size.push((rest % PLACE) as u32);
            rest /= PLACE;
        }
        Big::new(n < 0, size)
    }

    /// The number written in a text of digits: one or more of 0 to 9 and nothing else.
    pub fn from_digits(text: &str) -> Option<Big> {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // Nine digits to a place, counted from the end.
        let digits = text.as_bytes();
        let size = digits.rchunks(9).map(|chunk| chunk.iter().fold(0, |n, d| n * 10 + (d - b'0') as u32)).collect();
        Some(Big::new(false, size))
    }

    /// As `from_digits`, with a minus sign allowed in front. This is how a
    /// big is written on the wire and on the command line, not in a spec.
    pub fn from_signed(text: &str) -> Option<Big> {
        match text.strip_prefix('-') {
            Some(digits) => Big::from_digits(digits).map(|n| n.opposite()),
            None => Big::from_digits(text),
        }
    }

    /// The int equal to this number, if there is one.
    pub fn to_int(&self) -> Option<i64> {
        // Three places reach past any int, and fit an i128 with room to spare.
        if self.size.len() > 3 {
            return None;
        }
        let size = self.size.iter().rev().fold(0i128, |n, place| n * PLACE as i128 + *place as i128);
        i64::try_from(if self.negative { -size } else { size }).ok()
    }

    pub fn is_zero(&self) -> bool {
        self.size.is_empty()
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    pub fn is_odd(&self) -> bool {
        self.size.first().is_some_and(|place| place % 2 == 1)
    }

    /// How many binary digits the size takes: 0 for zero, 1 for one, 2 for two and three.
    pub fn bit_length(&self) -> u64 {
        let mut rest = self.size.clone();
        let mut bits = 0;
        loop {
            // Two places are below 2^60, so they fit one machine number.
            if rest.len() <= 2 {
                let top = rest.iter().rev().fold(0u64, |n, place| n * PLACE + *place as u64);
                return bits + (64 - top.leading_zeros() as u64);
            }
            rest = divided_small(&rest, 1 << 32);
            bits += 32;
        }
    }

    /// This number times two to the power `bits`.
    pub fn shifted(&self, bits: u64) -> Big {
        let mut size = self.size.clone();
        let mut left = bits;
        while left > 0 {
            let step = left.min(32);
            size = times_small(&size, 1 << step);
            left -= step;
        }
        Big::new(self.negative, size)
    }

    pub fn opposite(&self) -> Big {
        Big::new(!self.negative, self.size.clone())
    }

    pub fn abs(&self) -> Big {
        Big::new(false, self.size.clone())
    }

    pub fn plus(&self, other: &Big) -> Big {
        if self.negative == other.negative {
            return Big::new(self.negative, sum(&self.size, &other.size));
        }
        // On different sides of zero: the difference, on the side of the larger size.
        match order(&self.size, &other.size) {
            Ordering::Less => Big::new(other.negative, difference(&other.size, &self.size)),
            _ => Big::new(self.negative, difference(&self.size, &other.size)),
        }
    }

    pub fn minus(&self, other: &Big) -> Big {
        self.plus(&other.opposite())
    }

    pub fn times(&self, other: &Big) -> Big {
        Big::new(self.negative != other.negative, product(&self.size, &other.size))
    }

    /// The quotient, rounded toward zero, and the remainder, which takes the
    /// sign of `self`. None when dividing by zero.
    pub fn over(&self, other: &Big) -> Option<(Big, Big)> {
        if other.is_zero() {
            return None;
        }
        let (quotient, left) = shared(&self.size, &other.size);
        Some((Big::new(self.negative != other.negative, quotient), Big::new(self.negative, left)))
    }
}

impl Ord for Big {
    fn cmp(&self, other: &Big) -> Ordering {
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => order(&self.size, &other.size),
            (true, true) => order(&other.size, &self.size),
        }
    }
}

impl PartialOrd for Big {
    fn partial_cmp(&self, other: &Big) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Big {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Some((top, rest)) = self.size.split_last() else { return f.write_str("0") };
        if self.negative {
            f.write_str("-")?;
        }
        write!(f, "{top}")?;
        rest.iter().rev().try_for_each(|place| write!(f, "{place:09}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(text: &str) -> Big {
        Big::from_signed(text).unwrap_or_else(|| panic!("{text} is not a number"))
    }

    #[test]
    fn a_big_is_read_and_written_in_digits() {
        for text in ["0", "7", "-7", "999999999", "1000000000", "-1000000000", "18446744073709551616", "-100000000000000000000000000000"] {
            assert_eq!(big(text).to_string(), text);
        }
        assert_eq!(big("007").to_string(), "7");
        assert_eq!(big("000").to_string(), "0");
        assert_eq!(big("-0"), big("0"), "there is one zero");
        assert_eq!(big("-0").to_string(), "0");
        assert_eq!(big("0000000001000000000000000000").to_string(), "1000000000000000000");
        for text in ["", "-", "1.5", " 1", "1 ", "+1", "1a", "١"] {
            assert_eq!(Big::from_digits(text), None, "{text:?}");
        }
        assert_eq!(Big::from_digits("-1"), None, "a spec writes the minus sign outside");
        assert_eq!(Big::from_signed("--1"), None);
    }

    #[test]
    fn a_big_goes_to_and_from_an_int() {
        for n in [0, 1, -1, 999_999_999, 1_000_000_000, -1_000_000_001, i64::MAX, i64::MIN, i64::MIN + 1] {
            assert_eq!(Big::from_int(n).to_string(), n.to_string());
            assert_eq!(Big::from_int(n).to_int(), Some(n));
        }
        assert_eq!(big("9223372036854775807").to_int(), Some(i64::MAX));
        assert_eq!(big("9223372036854775808").to_int(), None);
        assert_eq!(big("-9223372036854775808").to_int(), Some(i64::MIN));
        assert_eq!(big("-9223372036854775809").to_int(), None);
        assert_eq!(big("1000000000000000000000000000").to_int(), None);
        assert_eq!(big("-340282366920938463463374607431768211456").to_int(), None);
    }

    #[test]
    fn sums_differences_and_products_have_no_limit() {
        let sum = |a: &str, b: &str| big(a).plus(&big(b)).to_string();
        assert_eq!(sum("9223372036854775807", "1"), "9223372036854775808");
        assert_eq!(sum("999999999999999999", "1"), "1000000000000000000");
        assert_eq!(sum("5", "-7"), "-2");
        assert_eq!(sum("-5", "7"), "2");
        assert_eq!(sum("-5", "-7"), "-12");
        assert_eq!(sum("18446744073709551616", "-18446744073709551616"), "0");
        assert_eq!(big("1").minus(&big("18446744073709551616")).to_string(), "-18446744073709551615");
        assert_eq!(big("1000000000000000000").minus(&big("1")).to_string(), "999999999999999999");
        let times = |a: &str, b: &str| big(a).times(&big(b)).to_string();
        assert_eq!(times("4294967296", "4294967296"), "18446744073709551616");
        assert_eq!(times("-99999999999999999999", "99999999999999999999"), "-9999999999999999999800000000000000000001");
        assert_eq!(times("-5", "0"), "0");
        assert_eq!(
            times("340282366920938463463374607431768211456", "340282366920938463463374607431768211456"),
            "115792089237316195423570985008687907853269984665640564039457584007913129639936"
        );
    }

    #[test]
    fn division_rounds_toward_zero_and_the_remainder_takes_the_sign_of_the_left() {
        let over = |a: &str, b: &str| big(a).over(&big(b)).map(|(q, r)| (q.to_string(), r.to_string()));
        let gives = |q: &str, r: &str| Some((q.to_string(), r.to_string()));
        assert_eq!(over("7", "2"), gives("3", "1"));
        assert_eq!(over("-7", "2"), gives("-3", "-1"));
        assert_eq!(over("7", "-2"), gives("-3", "1"));
        assert_eq!(over("-7", "-2"), gives("3", "-1"));
        assert_eq!(over("-6", "7"), gives("0", "-6"));
        assert_eq!(over("0", "-7"), gives("0", "0"));
        assert_eq!(over("7", "0"), None);
        assert_eq!(over("0", "0"), None);
        assert_eq!(over("10000000000000000000", "9999999999"), gives("1000000000", "1000000000"));
        assert_eq!(
            over("340282366920938463463374607431768211456", "3"),
            gives("113427455640312821154458202477256070485", "1")
        );
        assert_eq!(over("340282366920938463463374607431768211456", "-18446744073709551615"), gives("-18446744073709551617", "1"));
        assert_eq!(over("999999999999999999999999999", "1000000000000000000000000000"), gives("0", "999999999999999999999999999"));
    }

    /// Against the processor's own arithmetic, wherever 128 bits hold the answer.
    #[test]
    fn arithmetic_agrees_with_the_processors_where_it_reaches() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut draw = || {
            // Lengths from one bit to 63, either sign, so both short and long numbers meet.
            let n = (next() >> (next() % 63 + 1)) as i128;
            if next() % 2 == 0 { -n } else { n }
        };
        for _ in 0..20_000 {
            let (a, b, c) = (draw(), draw(), draw());
            let (x, y, z) = (big(&a.to_string()), big(&b.to_string()), big(&c.to_string()));
            assert_eq!(x.plus(&y).to_string(), (a + b).to_string());
            assert_eq!(x.minus(&y).to_string(), (a - b).to_string());
            assert_eq!(x.times(&y).to_string(), (a * b).to_string());
            assert_eq!(x.cmp(&y), a.cmp(&b));
            assert_eq!(x == y, a == b);
            // A product of two divided by a third: up to 126 bits over up to 63.
            if c != 0 {
                let (q, r) = x.times(&y).over(&z).expect("not zero");
                assert_eq!(q.to_string(), (a * b / c).to_string(), "{a} * {b} / {c}");
                assert_eq!(r.to_string(), (a * b % c).to_string(), "{a} * {b} % {c}");
                assert_eq!(q.times(&z).plus(&r), x.times(&y));
            }
            if a * b != 0 {
                let (q, r) = z.over(&x.times(&y)).expect("not zero");
                assert_eq!((q.to_string(), r.to_string()), ((c / (a * b)).to_string(), (c % (a * b)).to_string()));
            }
        }
    }
}
