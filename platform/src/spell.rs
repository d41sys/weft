//! The system's spelling checker. It answers for plain text: which words are misspelled, and
//! what could be meant by one.
//!
//! The functions block until the system has answered, so they are for a thread of their own, not
//! for the one that draws (the core runs them in a worker; see its `Speller`). On a system with
//! no checker they find nothing and suggest nothing.

use std::ops::Range;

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
        // SAFETY: a plain call that hands out a number.
        static TAG: LazyLock<isize> =
            LazyLock::new(|| unsafe { NSSpellChecker::uniqueSpellDocumentTag() });
        *TAG
    }

    fn language(name: &str) -> Option<objc2::rc::Retained<NSString>> {
        (!name.is_empty()).then(|| NSString::from_str(name))
    }

    /// Turns places counted in UTF-16 units, asked for in rising order, into bytes.
    struct Units<'a> {
        chars: std::str::CharIndices<'a>,
        len: usize,
        /// The UTF-16 unit and the byte the next character starts at.
        unit: usize,
        byte: usize,
    }

    impl<'a> Units<'a> {
        fn new(text: &'a str) -> Units<'a> {
            Units {
                chars: text.char_indices(),
                len: text.len(),
                unit: 0,
                byte: 0,
            }
        }

        /// The byte of the character that starts at `unit` or, inside a surrogate pair, after it.
        fn byte_of(&mut self, unit: usize) -> usize {
            while self.unit < unit {
                match self.chars.next() {
                    Some((i, c)) => {
                        self.byte = i + c.len_utf8();
                        self.unit += c.len_utf16();
                    }
                    None => {
                        self.byte = self.len;
                        break;
                    }
                }
            }
            self.byte
        }
    }

    pub fn check(text: &str, lang: &str) -> Vec<Range<usize>> {
        if text.trim().is_empty() {
            return Vec::new();
        }
        // SAFETY: the shared checker is always there; the string and language outlive each call
        // and the pointer for the word count is null, which the method allows.
        let checker = unsafe { NSSpellChecker::sharedSpellChecker() };
        let string = NSString::from_str(text);
        let lang = language(lang);
        let units = text.encode_utf16().count();
        let mut found = Vec::new();
        let mut at = 0usize;
        let mut bytes = Units::new(text);
        while at < units {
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
            if r.length == 0 || r.location == usize::MAX || r.location >= units {
                break;
            }
            let end = r.location + r.length;
            let (start, stop) = (bytes.byte_of(r.location), bytes.byte_of(end));
            if stop > start {
                found.push(start..stop);
            }
            at = end;
        }
        found
    }

    pub fn suggest(word: &str, lang: &str) -> Vec<String> {
        if word.is_empty() {
            return Vec::new();
        }
        // SAFETY: as in `check`; the range is the whole of `string`.
        unsafe {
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
