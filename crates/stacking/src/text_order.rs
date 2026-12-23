//! Natural text order of names (Swift: `String.localizedStandardCompare`, which the Swift code uses to sort file names and master labels).

use std::cmp::Ordering;

/// Compares like Finder does: case-insensitive and numeric (`frame2` before `frame10`). Strings that differ only in case or
/// in the way a number is written get a stable order of their own (the raw text decides), like Foundation's forced ordering.
///
/// Deviation from Foundation: no ICU collation, so accented letters sort by their code point and not next to their base
/// letter; for file names of astrophotography frames that never matters.
pub fn localized_standard_compare(left: &str, right: &str) -> Ordering {
    let (mut left_chars, mut right_chars) = (left.chars().peekable(), right.chars().peekable());
    loop {
        match (left_chars.peek().copied(), right_chars.peek().copied()) {
            (None, None) => break,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                let (a_run, b_run) = (take_digits(&mut left_chars), take_digits(&mut right_chars));
                let order = compare_numbers(&a_run, &b_run);
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(a), Some(b)) => {
                left_chars.next();
                right_chars.next();
                let order = a.to_lowercase().cmp(b.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
    left.cmp(right)
}

fn take_digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut digits = String::new();
    while let Some(c) = chars.peek().copied().filter(char::is_ascii_digit) {
        digits.push(c);
        chars.next();
    }
    digits
}

/// Numeric comparison of two digit runs of any length (leading zeros do not count).
fn compare_numbers(left: &str, right: &str) -> Ordering {
    let (left, right) = (left.trim_start_matches('0'), right.trim_start_matches('0'));
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_compare_by_value() {
        assert_eq!(
            localized_standard_compare("frame2", "frame10"),
            Ordering::Less
        );
        assert_eq!(
            localized_standard_compare("frame10", "frame2"),
            Ordering::Greater
        );
        assert_eq!(localized_standard_compare("a007", "a7"), Ordering::Less); // same value: the raw text breaks the tie
    }

    #[test]
    fn case_does_not_decide_unless_nothing_else_does() {
        assert_eq!(
            localized_standard_compare("Light", "dark"),
            Ordering::Greater
        );
        assert_eq!(localized_standard_compare("a", "B"), Ordering::Less);
        assert_ne!(localized_standard_compare("CL", "cl"), Ordering::Equal);
        assert_eq!(localized_standard_compare("cl", "cl"), Ordering::Equal);
    }

    #[test]
    fn a_digit_against_a_letter_compares_as_a_character_not_as_a_number() {
        // Only two digits meet as a number: against a letter the digit is an ordinary character, which sorts before it.
        assert_eq!(localized_standard_compare("1", "a"), Ordering::Less);
        assert_eq!(localized_standard_compare("a", "1"), Ordering::Greater);
        assert_eq!(localized_standard_compare("x1", "xa"), Ordering::Less);
    }

    #[test]
    fn a_prefix_comes_first() {
        assert_eq!(localized_standard_compare("L", "L2"), Ordering::Less);
    }
}
