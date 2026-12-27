//! Spelling: an area and a field whose misspelled words get a dotted wavy line once typing has
//! paused, a field that is not checked, and an area in Vietnamese.

use weft::{Theme, col, text_area, text_field};

use super::parts::{View, caption, input, section, tag};
use crate::App;

/// A field with the label it goes by under it.
fn labelled(t: &Theme, name: &str, field: View) -> View {
    col().gap(t.spacing.s1).child(field).child(tag(t, name))
}

pub fn spelling(s: &App, t: &Theme) -> View {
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
                        .value(&s.engine.note)
                        .on_change(|s: &mut App, _, v| s.engine.note = v.to_string()),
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
                        .value(&s.engine.spell_line)
                        .on_change(|s: &mut App, _, v| s.engine.spell_line = v.to_string()),
                ),
            ))
            .child(labelled(
                t,
                "text_field: not checked unless it asks",
                input(
                    t,
                    text_field("spell-off")
                        .value("Teh same typo, left alone")
                        .on_change(|_: &mut App, _, _| {}),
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
                        .value(&s.engine.spell_vi)
                        .on_change(|s: &mut App, _, v| s.engine.spell_vi = v.to_string()),
                ),
            )),
    )
}
