//! Spelling: an area and a field whose misspelled words get a dotted wavy line once typing has
//! paused, a field that is not checked, and an area in Vietnamese.

use weft::{Theme, col, text_area, text_field};

use crate::kit::{View, caption, input, section, tag};
use crate::{Gallery, Page};

/// A field with the label it goes by under it.
fn labelled(t: &Theme, name: &str, field: View) -> View {
    col().gap(t.spacing.s1).child(field).child(tag(t, name))
}

pub fn spelling(s: &Gallery, t: &Theme) -> View {
    debug_assert_eq!(s.page, Page::Spelling);
    section(
        t,
        "Checked as you type",
        col()
            .gap(t.spacing.s3)
            .child(labelled(
                t,
                "text_area: checked by default, in English",
                input(
                    t,
                    text_area("note")
                        .min_rows(3)
                        .spell_lang("en")
                        .value(&s.note)
                        .on_change(|s: &mut Gallery, _, v| s.note = v.to_string()),
                ),
            ))
            .child(caption(
                t,
                "A word is marked 0.4 s after typing stops, and not while the caret is in it.",
            ))
            .child(labelled(
                t,
                "text_field with spellcheck(true)",
                input(
                    t,
                    text_field("spell-line")
                        .spellcheck(true)
                        .spell_lang("en")
                        .value(&s.spell_line)
                        .on_change(|s: &mut Gallery, _, v| s.spell_line = v.to_string()),
                ),
            ))
            .child(labelled(
                t,
                "text_field: not checked unless it asks",
                input(
                    t,
                    text_field("spell-off")
                        .value("Teh same typo, left alone")
                        .on_change(|_: &mut Gallery, _, _| {}),
                ),
            ))
            .child(labelled(
                t,
                "text_area with spell_lang(\"vi\"): tiếng Việt is right, tiêng is not",
                input(
                    t,
                    text_area("spell-vi")
                        .min_rows(2)
                        .spell_lang("vi")
                        .value(&s.spell_vi)
                        .on_change(|s: &mut Gallery, _, v| s.spell_vi = v.to_string()),
                ),
            )),
    )
}
