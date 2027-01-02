//! [`InputMask`]: the shape of what is typed. Pure text work: no element, no window.

/// One place of a mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Digit,
    Letter,
    Any,
    Literal(char),
}

impl Place {
    fn takes(self, c: char) -> bool {
        match self {
            Place::Digit => c.is_ascii_digit(),
            Place::Letter => c.is_alphabetic(),
            Place::Any => c.is_alphanumeric(),
            Place::Literal(_) => false,
        }
    }
}

/// The shape of a shaped field. In a pattern `9` takes a digit, `a` a letter, `*` a letter or a
/// digit, every other character is a literal written by the field itself, `\` makes the next
/// character a literal, and the places after a `?` are optional.
///
/// Text in the shape has one character for each place from the first on: the characters in the
/// places are the *raw* text, the literals are written only between them (and after the last one
/// once every place is filled), so deleting never leaves a stray literal behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputMask {
    places: Vec<Place>,
    /// How many of the places that take a character must be filled.
    required: usize,
    upper: bool,
}

impl InputMask {
    /// The mask a pattern describes.
    pub fn new(pattern: &str) -> InputMask {
        let mut places = Vec::new();
        let mut required = None;
        let mut slots = 0;
        let mut chars = pattern.chars();
        while let Some(c) = chars.next() {
            let place = match c {
                '9' => Place::Digit,
                'a' => Place::Letter,
                '*' => Place::Any,
                '?' => {
                    required.get_or_insert(slots);
                    continue;
                }
                '\\' => Place::Literal(chars.next().unwrap_or('\\')),
                c => Place::Literal(c),
            };
            if !matches!(place, Place::Literal(_)) {
                slots += 1;
            }
            places.push(place);
        }
        InputMask {
            places,
            required: required.unwrap_or(slots),
            upper: false,
        }
    }

    /// Letters are written in upper case.
    pub fn uppercase(mut self) -> InputMask {
        self.upper = true;
        self
    }

    /// How many characters the mask takes.
    pub fn capacity(&self) -> usize {
        self.places
            .iter()
            .filter(|p| !matches!(p, Place::Literal(_)))
            .count()
    }

    /// The pattern with `blank` in every place that takes a character.
    pub fn template(&self, blank: char) -> String {
        self.places
            .iter()
            .map(|p| match p {
                Place::Literal(c) => *c,
                _ => blank,
            })
            .collect()
    }

    /// `raw` in the shape of the mask. Literals that are already in `raw` are taken as they
    /// stand, so applying the mask to its own result changes nothing; characters that fit no
    /// place are left out.
    pub fn apply(&self, raw: &str) -> String {
        let mut slots = Vec::new();
        self.accept(&mut slots, raw);
        self.write(&slots)
    }

    /// The characters of `text` that are in places, without the literals.
    pub fn strip(&self, text: &str) -> String {
        let mut slots = Vec::new();
        self.accept(&mut slots, text);
        slots.into_iter().collect()
    }

    /// Whether every place that is not optional is filled.
    pub fn complete(&self, text: &str) -> bool {
        let n = self.strip(text).chars().count();
        n >= self.required && n > 0
    }

    /// What a person's edit comes to: `old` is the shaped text the field had, `selection` its
    /// selection in bytes when it is known, and `typed` the text the field has after the edit.
    /// Returns the shaped text and the byte the caret goes to.
    pub fn edit(
        &self,
        old: &str,
        selection: Option<(usize, usize)>,
        typed: &str,
    ) -> (String, usize) {
        let change = diff(old, selection, typed);
        // `old` is in the shape, so its n-th character stands in the n-th place.
        let mut before = Vec::new();
        let mut after = Vec::new();
        let mut cut = 0;
        for ((at, c), place) in old.char_indices().zip(&self.places) {
            if matches!(place, Place::Literal(_)) {
                continue;
            }
            if at < change.start {
                before.push(c);
            } else if at < change.end {
                cut += 1;
            } else {
                after.push(c);
            }
        }
        let mut slots = before;
        let start = slots.len();
        self.accept_from(&mut slots, change.inserted);
        let added = slots.len() - start;
        let mut took_past = false;
        if change.inserted.is_empty() {
            // Only literals went (Backspace or Delete over one): take the character past them.
            if cut == 0 && change.end > change.start {
                if change.forward {
                    if !after.is_empty() {
                        after.remove(0);
                    }
                } else {
                    took_past = slots.pop().is_some();
                }
            }
        }
        // What is after the edit moves as one. Where that would bring a character to a place
        // not of its kind, one typed character takes the next one's place, and any other edit
        // is refused, as those after it would be lost.
        let moves = self.takes_from(slots.len(), &after);
        if !moves
            && cut == 0
            && added == 1
            && after
                .get(1..)
                .is_some_and(|rest| self.takes_from(slots.len(), rest))
        {
            after.remove(0);
        } else if !moves
            || (!change.inserted.is_empty()
                && cut == 0
                && (added == 0
                    || (change.inserted.chars().count() == 1
                        && start + after.len() == self.capacity())))
        {
            // The text stays as it is.
            return (old.to_string(), change.start);
        }
        let caret = slots.len();
        for c in after {
            if self.slot(slots.len()).is_some_and(|p| p.takes(c)) {
                slots.push(c);
            }
        }
        let text = self.write(&slots);
        // After a deletion the caret stays where the deletion was, when the text up to there
        // is as it was.
        let stays = change.inserted.is_empty()
            && !took_past
            && old.get(..change.start) == text.get(..change.start);
        let caret = if stays {
            change.start
        } else {
            self.caret(&text, caret)
        };
        (text, caret)
    }

    /// Whether each character of `tail`, put from the `n`-th place on, comes to a place that
    /// takes it, or past the last.
    fn takes_from(&self, n: usize, tail: &[char]) -> bool {
        tail.iter()
            .enumerate()
            .all(|(i, &c)| self.slot(n + i).is_none_or(|p| p.takes(c)))
    }

    /// The `n`-th place that takes a character.
    fn slot(&self, n: usize) -> Option<Place> {
        self.places
            .iter()
            .copied()
            .filter(|p| !matches!(p, Place::Literal(_)))
            .nth(n)
    }

    fn case(&self, c: char) -> char {
        if self.upper {
            c.to_uppercase().next().unwrap_or(c)
        } else {
            c
        }
    }

    /// Adds to `slots` what `text` holds for them when it starts where `slots` ends: literals
    /// written in `text` are passed over.
    fn accept_from(&self, slots: &mut Vec<char>, text: &str) {
        let mut at = if slots.is_empty() {
            0
        } else {
            let mut seen = 0;
            self.places
                .iter()
                .position(|p| {
                    seen += usize::from(!matches!(p, Place::Literal(_)));
                    seen == slots.len()
                })
                .map_or(self.places.len(), |i| i + 1)
        };
        for c in text.chars() {
            while let Some(&place) = self.places.get(at) {
                if let Place::Literal(l) = place {
                    at += 1;
                    if c == l {
                        break;
                    }
                    continue;
                }
                if place.takes(c) {
                    slots.push(self.case(c));
                    at += 1;
                }
                break;
            }
        }
    }

    fn accept(&self, slots: &mut Vec<char>, text: &str) {
        slots.clear();
        self.accept_from(slots, text);
    }

    fn write(&self, slots: &[char]) -> String {
        let mut out = String::new();
        let mut literals = String::new();
        let mut next = slots.iter().copied();
        let mut written = 0;
        for place in &self.places {
            if let Place::Literal(l) = place {
                literals.push(*l);
                continue;
            }
            let Some(c) = next.next() else {
                return out;
            };
            out.push_str(&literals);
            literals.clear();
            out.push(c);
            written += 1;
        }
        if written > 0 {
            out.push_str(&literals);
        }
        out
    }

    /// The byte of `text` after its `n`-th character in a place.
    fn caret(&self, text: &str, n: usize) -> usize {
        if n >= self.capacity() {
            return text.len();
        }
        let mut seen = 0;
        for ((at, c), place) in text.char_indices().zip(&self.places) {
            let literal = matches!(place, Place::Literal(_));
            if n == 0 && !literal {
                return at;
            }
            seen += usize::from(!literal);
            if n > 0 && seen == n {
                return at + c.len_utf8();
            }
        }
        text.len()
    }
}

/// One change of a text: the bytes `start..end` of the old one gave way to `inserted`.
pub(crate) struct Change<'a> {
    pub start: usize,
    pub end: usize,
    pub inserted: &'a str,
    /// Text was taken from after the caret (Delete).
    pub forward: bool,
}

/// The change that made `old` into `new`. The selection `old` had decides where it happened
/// when the two texts allow more than one place (deleting one of two equal characters).
pub(crate) fn diff<'a>(old: &str, selection: Option<(usize, usize)>, new: &'a str) -> Change<'a> {
    let change = |start, end, inserted, forward| Change {
        start,
        end,
        inserted,
        forward,
    };
    if let Some((x, y)) = selection {
        let (a, b) = (x.min(y), x.max(y));
        if let (Some(head), Some(tail)) = (old.get(..a), old.get(b..))
            && new.len() >= a + tail.len()
            && (a < b || new.len() > old.len())
            && new.starts_with(head)
            && new.ends_with(tail)
            && let Some(inserted) = new.get(a..new.len() - tail.len())
        {
            return change(a, b, inserted, false);
        }
        if a == b && new.len() < old.len() {
            let k = old.len() - new.len();
            let gone = |from: usize, to: usize| {
                old.get(..from).zip(old.get(to..)).is_some_and(|(h, t)| {
                    new.len() == h.len() + t.len() && new.starts_with(h) && new.ends_with(t)
                })
            };
            if a >= k && gone(a - k, a) {
                return change(a - k, a, "", false);
            }
            if a + k <= old.len() && gone(a, a + k) {
                return change(a, a + k, "", true);
            }
        }
    }
    let mut start: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let room = old.len().min(new.len()) - start;
    let mut tail = 0;
    for (a, b) in old.chars().rev().zip(new.chars().rev()) {
        if a != b || tail + a.len_utf8() > room {
            break;
        }
        tail += a.len_utf8();
    }
    start = start.min(new.len() - tail);
    change(
        start,
        old.len() - tail,
        &new[start..new.len() - tail],
        false,
    )
}

/// What an edit of a field that only takes some characters comes to: the text with the others
/// left out, and the byte the caret goes to.
pub(crate) fn kept(
    old: &str,
    selection: Option<(usize, usize)>,
    typed: &str,
    keep: impl Fn(char) -> Option<char>,
) -> (String, usize) {
    let change = diff(old, selection, typed);
    let upto = change.start + change.inserted.len();
    let caret = typed
        .get(..upto)
        .unwrap_or(typed)
        .chars()
        .filter_map(&keep)
        .map(char::len_utf8)
        .sum();
    (typed.chars().filter_map(&keep).collect(), caret)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The field after `keys` are typed one at a time at the caret; `<` is Backspace and `>`
    /// Delete. The text and caret are written with a `|`.
    fn press(mask: &InputMask, field: &str, keys: &str) -> String {
        let caret = field.find('|').unwrap_or(field.len());
        let mut text = field.replace('|', "");
        let mut at = caret.min(text.len());
        for key in keys.chars() {
            let mut typed = text.clone();
            match key {
                '<' if at > 0 => {
                    typed.remove(at - 1);
                }
                '>' if at < text.len() => {
                    typed.remove(at);
                }
                '<' | '>' => {}
                c => typed.insert(at, c),
            }
            (text, at) = mask.edit(&text, Some((at, at)), &typed);
        }
        format!("{}|{}", &text[..at], &text[at..])
    }

    fn date() -> InputMask {
        InputMask::new("99/99/9999")
    }

    #[test]
    fn typing_writes_the_literals_and_the_caret_follows() {
        assert_eq!(press(&date(), "", "1"), "1|");
        assert_eq!(press(&date(), "", "12"), "12|");
        assert_eq!(press(&date(), "", "123"), "12/3|");
        assert_eq!(press(&date(), "", "12/3"), "12/3|");
        assert_eq!(press(&date(), "", "23122026"), "23/12/2026|");
        assert_eq!(press(&date(), "", "1x2"), "12|", "a letter is not taken");
        assert_eq!(press(&date(), "", "231220269"), "23/12/2026|", "full");
    }

    #[test]
    fn backspace_and_delete_go_over_a_literal() {
        assert_eq!(press(&date(), "12/3|", "<"), "12|");
        assert_eq!(press(&date(), "12/|34", "<"), "1|3/4");
        assert_eq!(press(&date(), "12|/34", ">"), "12|/4");
        assert_eq!(press(&date(), "1|2/34", "<"), "|23/4");
        assert_eq!(press(&date(), "12/34|", "<<<<"), "|");
    }

    #[test]
    fn an_edit_in_the_middle_keeps_the_caret_where_it_was_made() {
        assert_eq!(press(&date(), "12|/34", "5"), "12/5|3/4");
        assert_eq!(press(&date(), "1|2/34", "0"), "10|/23/4");
        assert_eq!(press(&date(), "11/1|1/11", "<"), "11/|11/1");
        assert_eq!(
            press(&date(), "1|2/12/2026", "5"),
            "1|2/12/2026",
            "a full field takes no more"
        );
    }

    #[test]
    fn a_paste_takes_the_text_with_or_without_its_literals() {
        let phone = InputMask::new("+1 (999) 999-9999");
        for pasted in [
            "5551234567",
            "(555) 123-4567",
            "+1 (555) 123-4567",
            "1 555.123.4567",
        ] {
            let (text, caret) = phone.edit("", Some((0, 0)), pasted);
            assert_eq!(text, "+1 (555) 123-4567", "{pasted}");
            assert_eq!(caret, text.len());
        }
        // Over a selection.
        let (text, caret) = date().edit("11/11/2026", Some((0, 5)), "23.12/2026");
        assert_eq!((text.as_str(), caret), ("23/12/2026", 5));
    }

    #[test]
    fn a_selection_is_replaced_or_removed() {
        let (text, caret) = date().edit("12/34/56", Some((1, 5)), "15/56");
        assert_eq!((text.as_str(), caret), ("15/56", 2));
        let (text, _) = date().edit("12/34", Some((0, 5)), "7");
        assert_eq!(text, "7");
    }

    #[test]
    fn a_digit_is_corrected_in_a_mixed_mask_without_losing_what_is_after_it() {
        let iban = InputMask::new("aa99 aaaa 9999");
        let old = "GB82 WEST 1234";
        // Backspace after "GB8" would move "2" and the letters to places not of their kind.
        let (text, caret) = iban.edit(old, Some((3, 3)), "GB2 WEST 1234");
        assert_eq!((text.as_str(), caret), (old, 2));
        // The digit typed there takes the place of the one to correct.
        let (text, caret) = iban.edit(old, Some((2, 2)), "GB782 WEST 1234");
        assert_eq!((text.as_str(), caret), ("GB72 WEST 1234", 3));
    }

    #[test]
    fn apply_strip_complete_and_the_optional_tail() {
        let zip = InputMask::new("99999?-9999");
        assert_eq!(zip.apply("123456"), "12345-6");
        assert_eq!(zip.apply("12345-6"), "12345-6");
        assert_eq!(zip.strip("12345-6789"), "123456789");
        assert!(zip.complete("12345") && zip.complete("12345-6789"));
        assert!(!zip.complete("1234"));
        assert_eq!(zip.template('_'), "_____-____");
        let plate = InputMask::new("aa-99 **").uppercase();
        assert_eq!(plate.apply("ab12x9"), "AB-12 X9");
        assert_eq!(plate.apply("12ab"), "AB", "what fits no place is left out");
        assert_eq!(InputMask::new("(99)").apply("12"), "(12)");
        assert_eq!(InputMask::new("").apply("abc"), "");
        assert!(!InputMask::new("").complete(""));
        assert_eq!(InputMask::new("\\9-9").apply("5"), "9-5");
    }

    #[test]
    fn a_selection_that_does_not_fit_the_texts_is_not_trusted() {
        let (text, caret) = date().edit("12/3", Some((40, 2)), "12/34");
        assert_eq!((text.as_str(), caret), ("12/34", 5));
        let (text, _) = InputMask::new("aaaa").edit("é", Some((1, 1)), "éa");
        assert_eq!(text, "éa");
    }

    #[test]
    fn a_field_of_some_characters_keeps_the_caret_past_what_it_left_out() {
        let digits = |c: char| c.is_ascii_digit().then_some(c);
        assert_eq!(kept("12", Some((1, 1)), "1x2", digits), ("12".into(), 1));
        assert_eq!(kept("12", Some((1, 1)), "132", digits), ("132".into(), 2));
    }
}
