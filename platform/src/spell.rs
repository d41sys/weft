//! The system's spelling checker. It answers for plain text: which words are misspelled, and
//! what could be meant by one.
//!
//! The functions block until the system has answered, so they are for a thread of their own, not
//! for the one that draws (the core runs them in a worker; see its `Speller`). On a system with
//! no checker they find nothing and suggest nothing.

use std::ops::Range;

/// Foundation's `NSNotFound` sentinel (`NSIntegerMax`, i.e. `isize::MAX as usize`).
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
const NS_NOT_FOUND: usize = isize::MAX as usize;

/// Turns UTF-16 code-unit offsets into UTF-8 byte offsets in `text`.
///
/// Advances incrementally for monotonic queries and resets from the start when queried backwards
/// so out-of-order ranges never produce stale or inverted offsets.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
struct Units<'a> {
    text: &'a str,
    chars: std::str::CharIndices<'a>,
    /// The UTF-16 unit and the UTF-8 byte the next character starts at.
    unit: usize,
    byte: usize,
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
impl<'a> Units<'a> {
    fn new(text: &'a str) -> Units<'a> {
        Units {
            text,
            chars: text.char_indices(),
            unit: 0,
            byte: 0,
        }
    }

    /// The byte of the character that starts at `unit` or, inside a surrogate pair, after it.
    fn byte_of(&mut self, unit: usize) -> usize {
        if unit < self.unit {
            self.chars = self.text.char_indices();
            self.unit = 0;
            self.byte = 0;
        }
        while self.unit < unit {
            match self.chars.next() {
                Some((i, c)) => {
                    self.byte = i + c.len_utf8();
                    self.unit += c.len_utf16();
                }
                None => {
                    self.byte = self.text.len();
                    break;
                }
            }
        }
        self.byte
    }
}

/// Collects misspelled UTF-8 byte ranges in `text` from a checker returning UTF-16
/// `(location, length)` ranges starting at a given UTF-16 offset.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn collect_misspellings(
    text: &str,
    mut next_range: impl FnMut(usize) -> (usize, usize),
) -> Vec<Range<usize>> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let units = text.encode_utf16().count();
    let mut found = Vec::new();
    let mut at = 0usize;
    let mut bytes = Units::new(text);
    while at < units {
        let (location, length) = next_range(at);
        if length == 0 || location == NS_NOT_FOUND || location >= units {
            break;
        }
        let Some(end) = location.checked_add(length).map(|e| e.min(units)) else {
            break;
        };
        if end <= at {
            break;
        }
        let start = bytes.byte_of(location);
        let stop = bytes.byte_of(end);
        if stop > start {
            found.push(start..stop);
        }
        at = end;
    }
    found
}

/// The misspelled words of `text`, as byte ranges of it, in order. `language` is the system's
/// name for one (`"en"`, `"vi"`); empty lets the system choose from what it knows of the person's
/// settings.
pub fn spell_check(text: &str, language: &str) -> Vec<Range<usize>> {
    imp::check(text, language)
}

/// What the system suggests in the place of the misspelled `word`, best first.
pub fn spell_suggest(word: &str, language: &str) -> Vec<String> {
    imp::suggest(word, language)
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ops::Range;
    use std::sync::LazyLock;

    use objc2_app_kit::NSSpellChecker;
    use objc2_foundation::{NSRange, NSString};

    /// The checker keeps what a person tells it to ignore per document; this process is one.
    fn tag() -> isize {
        static TAG: LazyLock<isize> = LazyLock::new(NSSpellChecker::uniqueSpellDocumentTag);
        *TAG
    }

    fn language(name: &str) -> Option<objc2::rc::Retained<NSString>> {
        (!name.is_empty()).then(|| NSString::from_str(name))
    }

    pub fn check(text: &str, lang: &str) -> Vec<Range<usize>> {
        if text.trim().is_empty() {
            return Vec::new();
        }
        let checker = NSSpellChecker::sharedSpellChecker();
        let string = NSString::from_str(text);
        let lang = language(lang);
        super::collect_misspellings(text, |at| {
            // SAFETY: `string` and `lang` outlive the call; `wordCount` is allowed to be null.
            let r: NSRange = unsafe {
                checker.checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(
                    &string,
                    at as isize,
                    lang.as_deref(),
                    false,
                    tag(),
                    std::ptr::null_mut(),
                )
            };
            (r.location, r.length)
        })
    }

    pub fn suggest(word: &str, lang: &str) -> Vec<String> {
        if word.is_empty() {
            return Vec::new();
        }
        let checker = NSSpellChecker::sharedSpellChecker();
        let string = NSString::from_str(word);
        let range = NSRange::new(0, word.encode_utf16().count());
        checker
            .guessesForWordRange_inString_language_inSpellDocumentWithTag(
                range,
                &string,
                language(lang).as_deref(),
                tag(),
            )
            .map(|a| a.iter().map(|s| s.to_string()).collect())
            .unwrap_or_default()
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::ops::Range;

    pub fn check(_text: &str, _language: &str) -> Vec<Range<usize>> {
        Vec::new()
    }

    pub fn suggest(_word: &str, _language: &str) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_handles_monotonic_backwards_surrogates_and_eof() {
        // "😀aé": '😀' = 4 UTF-8 bytes / 2 UTF-16 units; 'a' = 1/1; 'é' = 2/1.
        let text = "😀aé";
        let mut u = Units::new(text);
        assert_eq!(u.byte_of(0), 0);
        // Inside the surrogate pair advances past '😀'.
        assert_eq!(u.byte_of(1), 4);
        assert_eq!(u.byte_of(2), 4);
        assert_eq!(u.byte_of(3), 5);
        assert_eq!(u.byte_of(4), 7);
        // Clamped beyond end.
        assert_eq!(u.byte_of(99), 7);
        // Backwards lookup resets instead of returning stale self.byte.
        assert_eq!(u.byte_of(3), 5);
        assert_eq!(u.byte_of(2), 4);
        assert_eq!(u.byte_of(0), 0);
    }

    #[test]
    fn collect_stops_on_ns_not_found_and_zero_length() {
        let mut calls = 0;
        let ranges = collect_misspellings("helo wrld", |at| {
            calls += 1;
            if at == 0 { (0, 4) } else { (NS_NOT_FOUND, 1) }
        });
        assert_eq!(ranges, vec![0..4]);
        assert_eq!(calls, 2);

        let empty_len = collect_misspellings("helo wrld", |_| (0, 0));
        assert!(empty_len.is_empty());

        let oob = collect_misspellings("helo", |_| (4, 2));
        assert!(oob.is_empty());
    }

    #[test]
    fn collect_breaks_on_overflow_and_non_progress() {
        // location + length overflows usize.
        let overflow = collect_misspellings("helo wrld", |_| (1, usize::MAX));
        assert!(overflow.is_empty());

        // Stuck / backwards range with end <= at must not loop forever.
        let mut calls = 0;
        let stuck = collect_misspellings("helo wrld", |at| {
            calls += 1;
            assert!(calls <= 3, "infinite loop detected");
            if at == 0 { (0, 4) } else { (1, 3) }
        });
        assert_eq!(stuck, vec![0..4]);
        assert_eq!(calls, 2);
    }

    #[test]
    fn collect_handles_out_of_order_advancing_range_and_clamps_end() {
        let text = "😀 abcde";
        // UTF-16 units: '😀' (0..2), ' ' (2..3), 'a' (3..4), 'b' (4..5), 'c' (5..6), 'd' (6..7), 'e' (7..8).
        let mut step = 0;
        let ranges = collect_misspellings(text, |at| {
            step += 1;
            match step {
                1 => {
                    assert_eq!(at, 0);
                    (3, 3) // "abc" -> units 3..6 -> bytes 5..8
                }
                2 => {
                    assert_eq!(at, 6);
                    // Starts before `at` (unit 4) but ends past `at` (clamped from 100 to 8).
                    (4, 100) // "bcde" -> units 4..8 -> bytes 6..10
                }
                _ => (NS_NOT_FOUND, 0),
            }
        });
        assert_eq!(ranges, vec![5..8, 6..10]);
        assert_eq!(&text[ranges[0].clone()], "abc");
        assert_eq!(&text[ranges[1].clone()], "bcde");
    }

    #[test]
    fn collect_skips_blank_text() {
        let mut called = false;
        let ranges = collect_misspellings("   \t\n  ", |_| {
            called = true;
            (0, 1)
        });
        assert!(ranges.is_empty());
        assert!(!called);
    }
}
