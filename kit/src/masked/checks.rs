//! What can be told about a number or an address without asking anyone: checksums, lengths,
//! prefixes. Pure functions.

use std::net::{Ipv4Addr, Ipv6Addr};

use crate::masked::mask::InputMask;

/// Whether the digits of `number` (spaces aside) pass the check digit test card numbers carry
/// (doubling every second digit from the right).
pub fn luhn(number: &str) -> bool {
    let mut sum = 0u32;
    let mut n = 0usize;
    for c in number.chars().rev().filter(|c| !c.is_whitespace()) {
        let Some(mut d) = c.to_digit(10) else {
            return false;
        };
        if n % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum = (sum + d) % 10;
        n += 1;
    }
    n > 1 && sum == 0
}

/// Whether `text` is a month and two digits of a year (`MM/YY`), not before the month of
/// `today` (a full year and a month) when that is given.
pub fn expiry_ok(text: &str, today: Option<(u32, u32)>) -> bool {
    let digits: Vec<u32> = text
        .chars()
        .filter(|&c| c != '/')
        .map_while(|c| c.to_digit(10))
        .collect();
    let [m1, m2, y1, y2] = digits[..] else {
        return false;
    };
    let month = m1 * 10 + m2;
    let year = 2000 + y1 * 10 + y2;
    (1..=12).contains(&month) && today.is_none_or(|t| (year, month) >= t)
}

/// A kind of card: how its numbers start, how long they are, how they are grouped and how long
/// their security code is. The id is the app's handle on it (for a mark and a name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardKind {
    id: String,
    starts: Vec<(String, String)>,
    lengths: Vec<usize>,
    groups: Vec<usize>,
    code_len: usize,
}

impl CardKind {
    /// A kind with 16 digits in fours and a code of three, starting with nothing yet.
    pub fn new(id: impl Into<String>) -> CardKind {
        CardKind {
            id: id.into(),
            starts: Vec::new(),
            lengths: vec![16],
            groups: vec![4, 4, 4, 4],
            code_len: 3,
        }
    }

    /// Numbers that start with `digits` are of this kind.
    pub fn prefix(self, digits: &str) -> CardKind {
        self.range(digits, digits)
    }

    /// Numbers whose first digits are from `first` to `last` (of one length) are of this kind.
    pub fn range(mut self, first: &str, last: &str) -> CardKind {
        self.starts.push((first.into(), last.into()));
        self
    }

    /// The lengths a number may have, the usual one first.
    pub fn lengths(mut self, lengths: impl IntoIterator<Item = usize>) -> CardKind {
        self.lengths = lengths.into_iter().filter(|&n| n <= 32).collect();
        self
    }

    /// The digits of each group as written; digits past them go in fours.
    pub fn groups(mut self, groups: impl IntoIterator<Item = usize>) -> CardKind {
        self.groups = groups.into_iter().filter(|&n| n > 0).collect();
        self
    }

    /// How many digits the security code has.
    pub fn code_len(mut self, n: usize) -> CardKind {
        self.code_len = n.min(8);
        self
    }

    /// The app's handle on this kind.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// How long the security code is.
    pub fn code_length(&self) -> usize {
        self.code_len
    }

    fn longest(&self) -> usize {
        self.lengths.iter().copied().max().unwrap_or(19)
    }

    /// The shape a number of this kind is typed in.
    pub fn number_mask(&self) -> InputMask {
        let mut pattern = String::new();
        let mut left = self.longest();
        let mut groups = self.groups.iter().copied();
        while left > 0 {
            let n = groups.next().unwrap_or(4).min(left);
            if !pattern.is_empty() {
                pattern.push(' ');
            }
            pattern.extend(std::iter::repeat_n('9', n));
            left -= n;
        }
        InputMask::new(&pattern)
    }

    /// Whether `number` has a length of this kind and passes [`luhn`].
    pub fn accepts(&self, number: &str) -> bool {
        let n = number.chars().filter(char::is_ascii_digit).count();
        self.lengths.contains(&n) && luhn(number)
    }

    pub(crate) fn usual_length(&self) -> usize {
        self.lengths.first().copied().unwrap_or(16)
    }

    /// Whether nothing more is expected: the longest length, or the usual one with a good
    /// check digit.
    pub(crate) fn full(&self, number: &str) -> bool {
        let n = number.chars().filter(char::is_ascii_digit).count();
        n >= self.longest() || (Some(&n) == self.lengths.first() && luhn(number))
    }

    fn matched(&self, digits: &str) -> Option<usize> {
        self.starts
            .iter()
            .filter(|(a, b)| {
                digits
                    .get(..a.len())
                    .is_some_and(|d| d >= a.as_str() && d <= b.as_str())
            })
            .map(|(a, _)| a.len())
            .max()
    }
}

/// A starting table of card kinds with neutral ids (`kind-3` .. `kind-6`, after their first
/// digit); an app gives its own with [`CardField::kinds`](crate::CardField::kinds).
pub fn card_kinds() -> Vec<CardKind> {
    vec![
        CardKind::new("kind-3")
            .prefix("34")
            .prefix("37")
            .lengths([15])
            .groups([4, 6, 5])
            .code_len(4),
        CardKind::new("kind-4").prefix("4").lengths([16, 13, 19]),
        CardKind::new("kind-5")
            .range("51", "55")
            .range("2221", "2720"),
        CardKind::new("kind-6")
            .prefix("6011")
            .prefix("65")
            .range("644", "649")
            .lengths([16, 19]),
    ]
}

/// The kind `number` starts as: the one with the longest start that fits.
pub fn card_kind<'a>(kinds: &'a [CardKind], number: &str) -> Option<&'a CardKind> {
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    kinds
        .iter()
        .filter_map(|k| k.matched(&digits).map(|n| (n, k)))
        .max_by_key(|(n, _)| *n)
        .map(|(_, k)| k)
}

/// A card whose kind no table says: any length from 12 to 19 in fours, a code of three.
pub(crate) fn unknown_kind() -> CardKind {
    CardKind::new("").lengths([16, 12, 13, 14, 15, 17, 18, 19])
}

/// How long the account number of each country is, by its two letters: a starting table an app
/// can replace with [`IbanField::lengths`](crate::IbanField::lengths).
pub const IBAN_LENGTHS: &[(&str, usize)] = &[
    ("AD", 24),
    ("AE", 23),
    ("AT", 20),
    ("BE", 16),
    ("BG", 22),
    ("BH", 22),
    ("BR", 29),
    ("CH", 21),
    ("CY", 28),
    ("CZ", 24),
    ("DE", 22),
    ("DK", 18),
    ("EE", 20),
    ("EG", 29),
    ("ES", 24),
    ("FI", 18),
    ("FR", 27),
    ("GB", 22),
    ("GI", 23),
    ("GR", 27),
    ("HR", 21),
    ("HU", 28),
    ("IE", 22),
    ("IL", 23),
    ("IS", 26),
    ("IT", 27),
    ("JO", 30),
    ("KW", 30),
    ("LB", 28),
    ("LI", 21),
    ("LT", 20),
    ("LU", 20),
    ("LV", 21),
    ("MC", 27),
    ("MT", 31),
    ("MU", 30),
    ("NL", 18),
    ("NO", 15),
    ("PL", 28),
    ("PT", 25),
    ("QA", 29),
    ("RO", 24),
    ("SA", 24),
    ("SE", 24),
    ("SI", 19),
    ("SK", 24),
    ("SM", 27),
    ("TN", 24),
    ("TR", 26),
    ("UA", 29),
    ("VA", 22),
];

/// Whether `text` (spaces aside, either case) is an international bank account number: two
/// letters of a country, two check digits, the length that country has in `lengths` (any
/// length from 15 to 34 for a country not in it) and a remainder of 1 by 97.
pub fn iban_ok<C: AsRef<str>>(text: &str, lengths: &[(C, usize)]) -> bool {
    let chars: Vec<char> = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if !(15..=34).contains(&chars.len())
        || !chars.iter().all(char::is_ascii_alphanumeric)
        || !chars[..2].iter().all(char::is_ascii_alphabetic)
        || !chars[2..4].iter().all(char::is_ascii_digit)
    {
        return false;
    }
    let country: String = chars[..2].iter().collect();
    if lengths
        .iter()
        .any(|(c, n)| c.as_ref() == country && *n != chars.len())
    {
        return false;
    }
    chars[4..].iter().chain(&chars[..4]).fold(0u32, |rem, c| {
        let v = c.to_digit(36).unwrap_or(0);
        (rem * if v > 9 { 100 } else { 10 } + v) % 97
    }) == 1
}

/// Which network addresses a field takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AddressKind {
    /// Either of the two.
    #[default]
    Any,
    /// Four numbers with dots.
    V4,
    /// Groups of hex digits with colons.
    V6,
}

/// The version of the address `text` holds (`4` or `6`) when it is a whole address of `kind`,
/// with a prefix length (`/24`) only when `prefix` allows one.
pub fn address_version(text: &str, kind: AddressKind, prefix: bool) -> Option<u8> {
    let (host, bits) = match text.split_once('/') {
        Some((h, b)) if prefix => (h, Some(b)),
        Some(_) => return None,
        None => (text, None),
    };
    let (version, most) = if kind != AddressKind::V6 && host.parse::<Ipv4Addr>().is_ok() {
        (4, 32)
    } else if kind != AddressKind::V4 && host.parse::<Ipv6Addr>().is_ok() {
        (6, 128)
    } else {
        return None;
    };
    let fits = bits.is_none_or(|b| {
        !b.is_empty()
            && b.bytes().all(|c| c.is_ascii_digit())
            && b.parse::<u16>().is_ok_and(|n| n <= most)
    });
    fits.then_some(version)
}

/// The character a field of addresses of `kind` takes for `c`, or `None` for one it leaves out.
pub(crate) fn address_char(c: char, kind: AddressKind, prefix: bool) -> Option<char> {
    let ok = match c {
        '0'..='9' | '.' => true,
        'a'..='f' | 'A'..='F' | ':' => kind != AddressKind::V4,
        '/' => prefix,
        // The decimal key of a keypad in many places.
        ',' => return Some('.'),
        _ => false,
    };
    ok.then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_digits_of_card_numbers() {
        for good in [
            "4111 1111 1111 1111",
            "4012888888881881",
            "378282246310005",
            "5555555555554444",
        ] {
            assert!(luhn(good), "{good}");
        }
        for bad in [
            "4111 1111 1111 1112",
            "1234567812345678",
            "0",
            "",
            "4111a111",
        ] {
            assert!(!luhn(bad), "{bad}");
        }
    }

    #[test]
    fn the_kind_is_found_from_the_longest_start() {
        let kinds = card_kinds();
        let id = |n: &str| card_kind(&kinds, n).map(CardKind::id);
        assert_eq!(id("4"), Some("kind-4"));
        assert_eq!(id("37"), Some("kind-3"));
        assert_eq!(id("2221"), Some("kind-5"));
        assert_eq!(id("2220"), None);
        assert_eq!(id("6"), None);
        assert_eq!(id(""), None);
        assert_eq!(
            kinds[0].number_mask().apply("378282246310005"),
            "3782 822463 10005"
        );
        assert!(kinds[1].full("4111111111111111"));
        assert!(
            !kinds[1].full("4111111111111112"),
            "a longer number may follow"
        );
        assert!(kinds[1].accepts("4111 1111 1111 1111"));
        assert!(!kinds[1].accepts("4111"));
        let own = [CardKind::new("house").prefix("99")];
        assert_eq!(card_kind(&own, "991").map(CardKind::id), Some("house"));
    }

    #[test]
    fn an_expiry_needs_a_month_that_is_not_past() {
        let today = Some((2026, 12));
        assert!(expiry_ok("12/26", today));
        assert!(expiry_ok("01/27", today));
        assert!(!expiry_ok("11/26", today));
        assert!(!expiry_ok("13/30", None));
        assert!(!expiry_ok("00/30", None));
        assert!(!expiry_ok("1/30", None));
        assert!(!expiry_ok("", None));
    }

    #[test]
    fn account_numbers_pass_their_remainder_and_length() {
        for good in [
            "GB82 WEST 1234 5698 7654 32",
            "DE89370400440532013000",
            "fr1420041010050500013m02606",
            "NO9386011117947",
        ] {
            assert!(iban_ok(good, IBAN_LENGTHS), "{good}");
        }
        for bad in [
            "GB82 WEST 1234 5698 7654 33",
            "DE8937040044053201300",
            "XX00 0000 0000 000",
            "",
            "GB82",
        ] {
            assert!(!iban_ok(bad, IBAN_LENGTHS), "{bad}");
        }
    }

    #[test]
    fn network_addresses_of_both_versions() {
        let any = AddressKind::Any;
        assert_eq!(address_version("192.168.0.1", any, false), Some(4));
        assert_eq!(address_version("10.0.0.0/8", any, true), Some(4));
        assert_eq!(address_version("2001:db8::1/64", any, true), Some(6));
        assert_eq!(address_version("::", any, false), Some(6));
        for bad in [
            "",
            "256.0.0.1",
            "1.2.3",
            "10.0.0.0/33",
            "10.0.0.0/",
            "::1/129",
            "1.2.3.4/+8",
        ] {
            assert_eq!(address_version(bad, any, true), None, "{bad}");
        }
        assert_eq!(address_version("10.0.0.0/8", any, false), None);
        assert_eq!(address_version("::1", AddressKind::V4, false), None);
        assert_eq!(address_version("1.1.1.1", AddressKind::V6, false), None);
    }
}
