//! [`CardField`]: a card's number, expiry and security code in one row.

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, FIELD_TEXT_INSET, Key, Role, col, row, text};

use crate::input_shell::{InputShell, InputSize};
use crate::look::{Action, Handler, Travel, switch_in};
use crate::masked::checks::{CardKind, card_kind, card_kinds, expiry_ok, unknown_kind};
use crate::masked::mask::InputMask;
use crate::masked::shaped::{Refusal, Shaped, with_words};

/// A part of a [`CardField`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardPart {
    /// The card number.
    Number,
    /// The month and year it runs out.
    Expiry,
    /// The security code.
    Code,
}

/// What a [`CardField`] needs the app to keep.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardModel {
    number: String,
    expiry: String,
    code: String,
    wrong: Option<CardPart>,
    refusal: Refusal,
}

impl CardModel {
    /// An empty card.
    pub fn new() -> CardModel {
        CardModel::default()
    }

    /// The number as shown, in groups.
    pub fn number(&self) -> &str {
        &self.number
    }

    /// The digits of the number.
    pub fn digits(&self) -> String {
        self.number.chars().filter(char::is_ascii_digit).collect()
    }

    /// The expiry as shown (`MM/YY`).
    pub fn expiry(&self) -> &str {
        &self.expiry
    }

    /// The security code.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Sets one part, which takes a refusal away.
    pub fn set(&mut self, part: CardPart, text: impl Into<String>) {
        *match part {
            CardPart::Number => &mut self.number,
            CardPart::Expiry => &mut self.expiry,
            CardPart::Code => &mut self.code,
        } = text.into();
        self.wrong = None;
    }

    /// The first part that is not right: the number's length and check digit for its kind in
    /// `kinds`, the expiry's month (not before `today`, a year and a month), the code's length.
    pub fn check(&self, kinds: &[CardKind], today: Option<(u32, u32)>) -> Result<(), CardPart> {
        let unknown = unknown_kind();
        let kind = card_kind(kinds, &self.number).unwrap_or(&unknown);
        if !kind.accepts(&self.number) {
            Err(CardPart::Number)
        } else if !expiry_ok(&self.expiry, today) {
            Err(CardPart::Expiry)
        } else if self.code.len() != kind.code_length() {
            Err(CardPart::Code)
        } else {
            Ok(())
        }
    }

    /// [`check`](CardModel::check), and a refusal of the wrong part when there is one.
    pub fn submit(&mut self, kinds: &[CardKind], today: Option<(u32, u32)>) -> bool {
        match self.check(kinds, today) {
            Ok(()) => true,
            Err(part) => {
                self.wrong = Some(part);
                self.refusal.refuse();
                false
            }
        }
    }

    /// The part that was refused, until something is typed.
    pub fn refused(&self) -> Option<CardPart> {
        self.wrong
    }
}

/// The words of a [`CardField`].
#[derive(Clone, Debug)]
pub struct CardLabels {
    /// The name of the row for tools.
    pub group: String,
    /// The name of the number.
    pub number: String,
    /// The name of the expiry.
    pub expiry: String,
    /// The name of the security code.
    pub code: String,
    /// The template of the expiry, five characters (`"MM/YY"`).
    pub expiry_template: String,
    /// Said when the number is refused.
    pub bad_number: String,
    /// Said when the expiry is refused.
    pub bad_expiry: String,
    /// Said when the code is refused.
    pub bad_code: String,
}

type Mark<S> = Rc<dyn Fn(&str) -> Option<El<S>>>;

/// A card in one row: the number grouped by the kind its first digits say (with the app's mark
/// for it), the expiry and the security code. A part that is full hands the focus to the next
/// and Backspace in an empty one hands it back. Keyed `{key}`; its fields are `{key}:number`,
/// `{key}:expiry` and `{key}:code`.
pub struct CardField<S> {
    key: Key,
    labels: CardLabels,
    kinds: Vec<CardKind>,
    today: Option<(u32, u32)>,
    mark: Option<Mark<S>>,
    disabled: bool,
    on_submit: Option<Action<S>>,
    model: CardModel,
    get: Option<fn(&mut S) -> &mut CardModel>,
}

impl<S: 'static> CardField<S> {
    /// A card field with the kinds of [`card_kinds`](crate::card_kinds).
    pub fn new(key: impl Into<Key>, labels: CardLabels) -> CardField<S> {
        CardField {
            key: key.into(),
            labels,
            kinds: card_kinds(),
            today: None,
            mark: None,
            disabled: false,
            on_submit: None,
            model: CardModel::default(),
            get: None,
        }
    }

    /// The kinds of card, instead of the starting table.
    pub fn kinds(mut self, kinds: impl IntoIterator<Item = CardKind>) -> Self {
        self.kinds = kinds.into_iter().collect();
        self
    }

    /// This year and month, so that an expiry before them is marked wrong as it is typed.
    pub fn today(mut self, year: u32, month: u32) -> Self {
        self.today = Some((year, month));
        self
    }

    /// The mark of each kind by its id (a picture with a name of its own, about 28 × 18 px).
    pub fn mark(mut self, mark: impl Fn(&str) -> Option<El<S>> + 'static) -> Self {
        self.mark = Some(Rc::new(mark));
        self
    }

    /// Takes no input when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs on Enter in any of the three.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// The field shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &CardModel, get: fn(&mut S) -> &mut CardModel) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Builds the card field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let [number_key, expiry_key, code_key] =
            ["number", "expiry", "code"].map(|part| format!("{key}:{part}"));
        let kinds = Rc::new(self.kinds);
        let unknown = unknown_kind();
        let kind = card_kind(&kinds, &self.model.number).unwrap_or(&unknown);
        let number_mask = kind.number_mask();
        let usual = number_mask.apply(&"0".repeat(kind.usual_length()));
        let wrong = self.model.wrong;
        let digits = self.model.digits();
        let expiry_full = self.model.expiry.len() == 5;
        let bad_number =
            wrong == Some(CardPart::Number) || (kind.full(&digits) && !kind.accepts(&digits));
        let bad_expiry = wrong == Some(CardPart::Expiry)
            || (expiry_full && !expiry_ok(&self.model.expiry, self.today));
        let bad_code = wrong == Some(CardPart::Code);
        let words = wrong.map(|part| match part {
            CardPart::Number => self.labels.bad_number.clone(),
            CardPart::Expiry => self.labels.bad_expiry.clone(),
            CardPart::Code => self.labels.bad_code.clone(),
        });

        let part = |key: &str, label: String, mask: InputMask, text: &str, bad: bool| {
            let mut field = Shaped::<S>::new(key.to_string(), label, mask, text);
            field.disabled = self.disabled;
            field.invalid = bad;
            field.ink = bad.then_some(c.danger);
            field.describe = words.clone().filter(|_| bad);
            field.on_submit = self.on_submit.clone();
            field
        };

        let mut number = part(
            &number_key,
            self.labels.number,
            number_mask,
            &self.model.number,
            bad_number,
        );
        number.template = usual;
        let mut expiry = part(
            &expiry_key,
            self.labels.expiry,
            InputMask::new("99/99"),
            &self.model.expiry,
            bad_expiry,
        );
        expiry.template = self.labels.expiry_template;
        let mut code = part(
            &code_key,
            self.labels.code,
            InputMask::new(&"9".repeat(kind.code_length())),
            &self.model.code,
            bad_code,
        );
        code.template = "0".repeat(kind.code_length());

        if let Some(get) = self.get {
            let (table, old, caret, next) = (
                Rc::clone(&kinds),
                self.model.number.clone(),
                number_key.clone(),
                expiry_key.clone(),
            );
            number.on_edit = Some(Rc::new(move |s, a, typed: String| {
                let unknown = unknown_kind();
                let kind = card_kind(&table, &typed).unwrap_or(&unknown);
                // The grouping the new digits call for, at once.
                let shaped = kind.number_mask().apply(&typed);
                let at_end = typed.starts_with(&old) && typed.len() > old.len();
                if at_end {
                    a.set_caret(caret.as_str(), shaped.len());
                    if kind.full(&shaped) {
                        a.focus(next.clone());
                    }
                }
                get(s).set(CardPart::Number, shaped);
            }));

            let (today, next, was) = (self.today, code_key.clone(), self.model.expiry.len());
            let take: Handler<S, String> = Rc::new(move |s, a, typed: String| {
                if typed.len() == 5 && was < 5 && expiry_ok(&typed, today) {
                    a.focus(next.clone());
                }
                get(s).set(CardPart::Expiry, typed);
            });
            let (fixed, caret) = (Rc::clone(&take), expiry_key.clone());
            expiry.intercept = Some(Rc::new(move |s, a, old, typed| {
                let Some(digits) = whole_month(old, typed) else {
                    return false;
                };
                let shaped = InputMask::new("99/99").apply(&digits);
                a.set_caret(caret.as_str(), shaped.len());
                fixed(s, a, shaped);
                true
            }));
            expiry.on_edit = Some(take);
            code.on_edit = Some(Rc::new(move |s, _, typed| {
                get(s).set(CardPart::Code, typed)
            }));
        }

        // Backspace in an empty part goes back to the end of the one before.
        let back = |to: String, at: usize| -> Action<S> {
            Rc::new(move |_, a: &mut Act| {
                a.focus(to.clone());
                a.set_caret(to.as_str(), at);
            })
        };
        expiry.on_empty_back = Some(back(number_key.clone(), self.model.number.len()));
        code.on_empty_back = Some(back(expiry_key.clone(), self.model.expiry.len()));

        let size = InputSize::Medium;
        // The mark's box sits at the inset, so the picture is as far from the start edge as
        // from the top.
        let mut slot = row()
            .size(36.0, size.action().resolved_height(t))
            .shrink(0.0)
            .center();
        let mark = self.mark.as_ref().and_then(|f| f(kind.id()));
        let shown = mark.is_some();
        let picture = mark.unwrap_or_else(|| {
            // No kind yet: the outline of a card.
            row()
                .size(22.0, 15.0)
                .radius(t.radii.small / 2.0)
                .border(1.5, c.text_faint)
                .a11y_hidden(true)
        });
        slot = slot.child(switch_in(
            format!("{key}:mark:{}", if shown { kind.id() } else { "" }),
            Travel::Icon,
            t,
            picture,
        ));

        let line = || {
            row()
                .size(1.0, 16.0)
                .shrink(0.0)
                .align_self(Align::Center)
                .fill(c.line)
        };
        // As wide as the longer of the template and its digits, so each short part has the
        // same room on both sides of its words at any text size.
        let cell = |part: Shaped<S>| {
            let digits = "0".repeat(part.template.chars().count());
            let sizer = [part.template.clone(), digits].into_iter().fold(
                col().pad_xy(FIELD_TEXT_INSET + 1.0, 0.0).a11y_hidden(true),
                |sizer, words| {
                    sizer.child(
                        text(words)
                            .font_size(size.text_size(t))
                            .tabular_nums()
                            .color(Color::TRANSPARENT)
                            .max_lines(1),
                    )
                },
            );
            row()
                .h_full()
                .shrink(0.0)
                .align(Align::Center)
                .child(sizer)
                .child(
                    row()
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .child(part.build(cx)),
                )
        };
        let focused = !self.disabled && cx.focus_within(&key);
        let shell = InputShell::new()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.group)
            .size(size)
            .focused(focused)
            .invalid(wrong.is_some())
            .disabled(self.disabled)
            .gap(t.spacing.s2)
            // The last part brings its own inset, the one of `cell` below.
            .pad_x(0.0, size.pad_x() - (FIELD_TEXT_INSET + 1.0))
            .leading(slot)
            .child(number.build(cx))
            .child(line())
            .child(cell(expiry))
            .child(line())
            .child(cell(code))
            .build(cx)
            .w_full()
            .fill(if self.disabled {
                Color::TRANSPARENT
            } else {
                c.raised
            });
        with_words(
            cx,
            &key,
            shell,
            words.as_deref(),
            self.model.refusal.attempts,
        )
    }
}

/// The digits of an expiry when what was typed means more than its digits say: a month of one
/// digit (`3` or `1/`), or a pasted year of four.
fn whole_month(old: &str, typed: &str) -> Option<String> {
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if let Some((month, year)) = typed.split_once('/') {
        let (month, year) = (month.trim(), year.trim());
        if !(1..=2).contains(&month.len()) || !digits(month) || !digits(year) {
            return None;
        }
        if month.len() == 2 && year.len() != 4 {
            return None;
        }
        let year = if year.len() == 4 { &year[2..] } else { year };
        return Some(format!("{month:0>2}{year}"));
    }
    (old.is_empty() && typed.len() == 1 && digits(typed) && typed > "1")
        .then(|| format!("0{typed}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_month_of_one_digit_is_filled_and_a_long_year_cut() {
        assert_eq!(whole_month("", "3").as_deref(), Some("03"));
        assert_eq!(whole_month("1", "1/").as_deref(), Some("01"));
        assert_eq!(whole_month("", "4/2030").as_deref(), Some("0430"));
        assert_eq!(whole_month("", "12/2027").as_deref(), Some("1227"));
        assert_eq!(whole_month("", "1"), None);
        assert_eq!(whole_month("12", "12/"), None);
        assert_eq!(whole_month("0", "03"), None);
    }

    #[test]
    fn the_first_wrong_part_is_the_one_refused() {
        let kinds = card_kinds();
        let mut card = CardModel::new();
        assert!(!card.submit(&kinds, None));
        assert_eq!(card.refused(), Some(CardPart::Number));
        card.set(CardPart::Number, "4111 1111 1111 1111");
        assert_eq!(card.refused(), None, "typing takes the refusal away");
        assert_eq!(card.check(&kinds, None), Err(CardPart::Expiry));
        card.set(CardPart::Expiry, "04/27");
        assert_eq!(card.check(&kinds, Some((2027, 5))), Err(CardPart::Expiry));
        card.set(CardPart::Code, "12");
        assert_eq!(card.check(&kinds, None), Err(CardPart::Code));
        card.set(CardPart::Code, "123");
        assert_eq!(card.check(&kinds, Some((2026, 12))), Ok(()));
    }
}
