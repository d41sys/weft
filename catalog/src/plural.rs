//! The forms a phrase takes for a count, by the rules of a language (CLDR's plural categories).

/// The form of a phrase a count takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Plural {
    /// CLDR `zero` plural category.
    Zero,
    /// CLDR `one` plural category.
    One,
    /// CLDR `two` plural category.
    Two,
    /// CLDR `few` plural category.
    Few,
    /// CLDR `many` plural category.
    Many,
    /// CLDR `other` fallback plural category.
    Other,
}

impl Plural {
    /// The name the JSON of a catalog gives the form.
    pub fn name(self) -> &'static str {
        match self {
            Plural::Zero => "zero",
            Plural::One => "one",
            Plural::Two => "two",
            Plural::Few => "few",
            Plural::Many => "many",
            Plural::Other => "other",
        }
    }

    /// The form that has this name.
    pub fn from_name(name: &str) -> Option<Plural> {
        Some(match name {
            "zero" => Plural::Zero,
            "one" => Plural::One,
            "two" => Plural::Two,
            "few" => Plural::Few,
            "many" => Plural::Many,
            "other" => Plural::Other,
            _ => return None,
        })
    }
}

/// The primary subtag of a BCP 47 tag, in lower case.
pub fn primary(language: &str) -> String {
    language
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// The forms `language` (a BCP 47 tag; only its primary subtag counts) has words for: a phrase of
/// that language needs one text for each. A language this does not know counts as English does.
pub fn plural_forms(language: &str) -> &'static [Plural] {
    use Plural::*;
    match primary(language).as_str() {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" | "lo" | "my" | "km" => &[Other],
        "fr" | "hy" | "kab" => &[One, Many, Other],
        "ar" => &[Zero, One, Two, Few, Many, Other],
        "he" | "iw" => &[One, Two, Other],
        "ru" | "uk" | "be" | "pl" | "cs" | "sk" => &[One, Few, Many, Other],
        _ => &[One, Other],
    }
}

/// The form `count` takes in `language`. A language this does not know is taken to count as
/// English does.
pub fn plural_of(language: &str, count: f64) -> Plural {
    if !count.is_finite() {
        return Plural::Other;
    }
    let lang = primary(language);
    let n = count.abs();
    let whole = n.fract() == 0.0;
    // IEEE-754 `%` (`fmod`) is exact for finite integer `n` and integer divisors, avoiding
    // saturation to `u64::MAX` for large counts such as `1e20` or `f64::MAX`.
    let m100 = (n % 100.0) as u64;
    let m10 = m100 % 10;
    match lang.as_str() {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" | "lo" | "my" | "km" => Plural::Other,
        "fr" | "hy" | "kab" => {
            if n < 2.0 {
                Plural::One
            } else if whole && n % 1_000_000.0 == 0.0 {
                Plural::Many
            } else {
                Plural::Other
            }
        }
        "ar" => {
            if !whole {
                Plural::Other
            } else if n == 0.0 {
                Plural::Zero
            } else if n == 1.0 {
                Plural::One
            } else if n == 2.0 {
                Plural::Two
            } else if (3..=10).contains(&m100) {
                Plural::Few
            } else if (11..=99).contains(&m100) {
                Plural::Many
            } else {
                Plural::Other
            }
        }
        "he" | "iw" => {
            if n == 1.0 {
                Plural::One
            } else if n == 2.0 {
                Plural::Two
            } else {
                Plural::Other
            }
        }
        "ru" | "uk" | "be" => {
            if !whole {
                Plural::Other
            } else if m10 == 1 && m100 != 11 {
                Plural::One
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                Plural::Few
            } else {
                Plural::Many
            }
        }
        "pl" => {
            if !whole {
                Plural::Other
            } else if n == 1.0 {
                Plural::One
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                Plural::Few
            } else {
                Plural::Many
            }
        }
        "cs" | "sk" => {
            if !whole {
                Plural::Many
            } else if n == 1.0 {
                Plural::One
            } else if (2.0..=4.0).contains(&n) {
                Plural::Few
            } else {
                Plural::Other
            }
        }
        _ => {
            if n == 1.0 {
                Plural::One
            } else {
                Plural::Other
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_pick_their_forms() {
        use Plural::*;
        assert_eq!(plural_of("en", 1.0), One);
        assert_eq!(plural_of("en", 0.0), Other);
        assert_eq!(plural_of("fr", 0.0), One);
        assert_eq!(plural_of("fr", 1_000_000.0), Many);
        assert_eq!(plural_of("vi", 1.0), Other);
        assert_eq!(plural_of("ru", 21.0), One);
        assert_eq!(plural_of("ru", 22.0), Few);
        assert_eq!(plural_of("ru", 11.0), Many);
        assert_eq!(plural_of("ar", 0.0), Zero);
        assert_eq!(plural_of("ar", 2.0), Two);
        assert_eq!(plural_of("ar-EG", 5.0), Few);
        assert_eq!(plural_of("ar", 11.0), Many);
        assert_eq!(plural_of("ar", 100.0), Other);
        assert_eq!(plural_of("he", 2.0), Two);
    }

    #[test]
    fn non_finite_counts_return_other_for_every_locale() {
        for lang in [
            "en", "fr", "hy", "kab", "ar", "he", "iw", "ru", "uk", "be", "pl", "cs", "sk", "ja",
            "vi",
        ] {
            for count in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(
                    plural_of(lang, count),
                    Plural::Other,
                    "{lang} {count:?} should be Other"
                );
            }
        }
    }

    #[test]
    fn huge_finite_floats_use_exact_remainders_without_u64_saturation() {
        use Plural::*;

        // 1e20 is exact in IEEE-754 f64 (ends in ...00, divisible by 1_000_000).
        assert_eq!(plural_of("ar", 1e20), Other);
        assert_eq!(plural_of("ar", -1e20), Other);
        assert_eq!(plural_of("fr", 1e20), Many);
        assert_eq!(plural_of("ru", 1e20), Many);
        assert_eq!(plural_of("pl", 1e20), Many);
        assert_eq!(plural_of("cs", 1e20), Other);
        assert_eq!(plural_of("sk", 1e20), Other);
        assert_eq!(plural_of("en", 1e20), Other);

        // 2^65 = 36_893_488_147_419_103_232 (> u64::MAX, exact last two digits 32).
        let pow65 = 2.0_f64.powi(65);
        assert_eq!(plural_of("ru", pow65), Few);
        assert_eq!(plural_of("pl", pow65), Few);
        assert_eq!(plural_of("ar", pow65), Many);
        assert_eq!(plural_of("fr", pow65), Other);
        assert_eq!(plural_of("cs", pow65), Other);
        assert_eq!(plural_of("en", pow65), Other);

        // f64::MAX = 2^1024 - 2^971 (exact last two digits 68, not divisible by 5).
        assert_eq!(plural_of("ar", f64::MAX), Many);
        assert_eq!(plural_of("ru", f64::MAX), Many);
        assert_eq!(plural_of("pl", f64::MAX), Many);
        assert_eq!(plural_of("fr", f64::MAX), Other);
        assert_eq!(plural_of("cs", f64::MAX), Other);
        assert_eq!(plural_of("sk", f64::MAX), Other);
        assert_eq!(plural_of("en", f64::MAX), Other);
        assert_eq!(plural_of("ar", -f64::MAX), Many);
    }

    #[test]
    fn every_form_a_count_takes_is_one_the_language_has_words_for() {
        for lang in [
            "en", "fr", "ru", "pl", "cs", "sk", "ar", "he", "vi", "ja", "de",
        ] {
            let forms = plural_forms(lang);
            for n in [
                0.0,
                -0.0,
                1.0,
                2.0,
                3.0,
                5.0,
                11.0,
                21.0,
                22.0,
                100.0,
                1.5,
                1_000_000.0,
                1e20,
                2.0_f64.powi(65),
                f64::MAX,
                -f64::MAX,
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
            ] {
                let f = plural_of(lang, n);
                assert!(forms.contains(&f), "{lang} {n} is {f:?}");
            }
        }
    }

    #[test]
    fn a_form_has_its_name_back() {
        for f in [
            Plural::Zero,
            Plural::One,
            Plural::Two,
            Plural::Few,
            Plural::Many,
            Plural::Other,
        ] {
            assert_eq!(Plural::from_name(f.name()), Some(f));
        }
        assert_eq!(Plural::from_name("some"), None);
    }
}
