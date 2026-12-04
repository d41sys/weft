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
    let lang = primary(language);
    let whole = count.fract() == 0.0;
    let n = count.abs();
    let i = n as u64;
    let (m10, m100) = (i % 10, i % 100);
    match lang.as_str() {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" | "lo" | "my" | "km" => Plural::Other,
        "fr" | "hy" | "kab" => {
            if n < 2.0 {
                Plural::One
            } else if whole && i != 0 && i.is_multiple_of(1_000_000) {
                Plural::Many
            } else {
                Plural::Other
            }
        }
        "ar" => {
            if !whole {
                Plural::Other
            } else if i == 0 {
                Plural::Zero
            } else if i == 1 {
                Plural::One
            } else if i == 2 {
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
            } else if i == 1 {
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
            } else if i == 1 {
                Plural::One
            } else if (2..=4).contains(&i) {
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
    fn every_form_a_count_takes_is_one_the_language_has_words_for() {
        for lang in ["en", "fr", "ru", "pl", "cs", "ar", "he", "vi", "ja", "de"] {
            let forms = plural_forms(lang);
            for n in [
                0.0,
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
