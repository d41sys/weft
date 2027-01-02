//! [`PhoneField`]: a country's dialling code and a number grouped its way.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, El, Key, SelectOption, SelectState, icon, row, select_with, text,
};

use crate::input_shell::{InputShell, InputSize};
use crate::look::{Action, Press, Pressing, held, hover, pressable};
use crate::masked::mask::{InputMask, diff};
use crate::masked::shaped::{Refusal, Shaped, with_words};
use crate::popup_look::KitLook;

/// A country a number can be in: the app's id for it, its dialling code (digits), how its
/// numbers are grouped (a pattern of an [`InputMask`]) and, when the app gives one, its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Country {
    id: String,
    dial: String,
    pattern: String,
    name: Option<String>,
}

impl Country {
    /// A country `id` that is dialled `+dial` and groups its numbers as `pattern`.
    pub fn new(
        id: impl Into<String>,
        dial: impl Into<String>,
        pattern: impl Into<String>,
    ) -> Country {
        Country {
            id: id.into(),
            dial: dial.into(),
            pattern: pattern.into(),
            name: None,
        }
    }

    /// The name the list shows; its id without one.
    pub fn name(mut self, name: impl Into<String>) -> Country {
        self.name = Some(name.into());
        self
    }

    /// The app's id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The dialling code, without the plus.
    pub fn dial(&self) -> &str {
        &self.dial
    }

    fn mask(&self) -> InputMask {
        InputMask::new(&self.pattern)
    }

    /// `digits` as they are dialled from abroad: without the zero that leads a call at home,
    /// which the numbers of Italy, Côte d'Ivoire, Benin and the Congo keep.
    fn national<'a>(&self, digits: &'a str) -> &'a str {
        if matches!(self.dial.as_str(), "39" | "225" | "229" | "242") {
            digits
        } else {
            digits.trim_start_matches('0')
        }
    }
}

/// A starting table of dialling codes and groupings, by two letter code, without names. An app
/// gives its own list (with names) to [`PhoneField::countries`].
pub fn dial_codes() -> Vec<Country> {
    [
        ("US", "1", "(999) 999-9999"),
        ("CA", "1", "(999) 999-9999"),
        ("GB", "44", "9999 999999"),
        ("DE", "49", "999 9999999?9"),
        ("FR", "33", "9 99 99 99 99"),
        ("ES", "34", "999 999 999"),
        ("IT", "39", "999 999 999?9"),
        ("NL", "31", "9 99999999"),
        ("CH", "41", "99 999 99 99"),
        ("SE", "46", "99 999 99 99"),
        ("NO", "47", "999 99 999"),
        ("PL", "48", "999 999 999"),
        ("BR", "55", "99 99999-999?9"),
        ("MX", "52", "99 9999 9999"),
        ("AU", "61", "999 999 999"),
        ("SG", "65", "9999 9999"),
        ("JP", "81", "99 9999 999?9"),
        ("KR", "82", "99 9999 999?9"),
        ("VN", "84", "999 999 999"),
        ("CN", "86", "999 9999 9999"),
        ("IN", "91", "99999 99999"),
    ]
    .into_iter()
    .map(|(id, dial, pattern)| Country::new(id, dial, pattern))
    .collect()
}

/// The country a number written with `+` is in (the longest dialling code it starts with,
/// `preferred` among equals) and the digits after the code.
pub fn split_international<'a>(
    countries: &'a [Country],
    number: &str,
    preferred: &str,
) -> Option<(&'a Country, String)> {
    let rest = number.trim().strip_prefix('+')?;
    let digits: String = rest.chars().filter(char::is_ascii_digit).collect();
    let longest = countries
        .iter()
        .filter(|c| !c.dial.is_empty() && digits.starts_with(&c.dial))
        .map(|c| c.dial.len())
        .max()?;
    let mut found = countries
        .iter()
        .filter(|c| c.dial.len() == longest && digits.starts_with(&c.dial));
    let first = found.next()?;
    let country = if first.id == preferred {
        first
    } else {
        found.find(|c| c.id == preferred).unwrap_or(first)
    };
    Some((country, digits[longest..].to_string()))
}

/// What a [`PhoneField`] needs the app to keep.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhoneModel {
    country: String,
    number: String,
    open: bool,
    refusal: Refusal,
}

impl PhoneModel {
    /// An empty number in the country with this id.
    pub fn new(country: impl Into<String>) -> PhoneModel {
        PhoneModel {
            country: country.into(),
            ..PhoneModel::default()
        }
    }

    /// The id of the chosen country.
    pub fn country(&self) -> &str {
        &self.country
    }

    /// The national number as shown.
    pub fn number(&self) -> &str {
        &self.number
    }

    /// Sets the national number, which takes a refusal away.
    pub fn set_number(&mut self, number: impl Into<String>) {
        self.number = number.into();
        self.refusal.on = false;
    }

    /// Chooses a country of `countries` and groups the number its way. Digits that do not fit
    /// are kept, and the number is not whole while it has them.
    pub fn select(&mut self, countries: &[Country], id: &str) {
        let digits: String = self.number.chars().filter(char::is_ascii_digit).collect();
        if let Some(c) = countries.iter().find(|c| c.id == id) {
            self.country = id.to_string();
            let mask = c.mask();
            self.number = if digits.len() > mask.capacity() {
                digits
            } else {
                mask.apply(&digits)
            };
            self.refusal.on = false;
        }
    }

    fn chosen<'a>(&self, countries: &'a [Country]) -> Option<&'a Country> {
        countries
            .iter()
            .find(|c| c.id == self.country)
            .or_else(|| countries.first())
    }

    /// The whole number as it is dialled from abroad (`+` code, digits), when every place of
    /// the country's grouping is filled.
    pub fn international(&self, countries: &[Country]) -> Option<String> {
        let c = self.chosen(countries)?;
        let mask = c.mask();
        let digits: String = self.number.chars().filter(char::is_ascii_digit).collect();
        let digits = c.national(&digits);
        (digits.len() <= mask.capacity() && mask.complete(&mask.apply(digits)))
            .then(|| format!("+{}{digits}", c.dial))
    }

    /// Refuses the number unless it is whole; whether it is.
    pub fn submit(&mut self, countries: &[Country]) -> bool {
        let whole = self.international(countries).is_some();
        if !whole {
            self.refusal.refuse();
        }
        whole
    }

    /// Whether the field shows its refusal.
    pub fn refused(&self) -> bool {
        self.refusal.on
    }
}

/// A phone number: a button with the country's code that opens the list of countries, and the
/// number grouped its way. A pasted number that starts with `+` chooses its country. Keyed
/// `{key}`; the button is `{key}:country` and the field `{key}:input`.
pub struct PhoneField<S> {
    key: Key,
    label: String,
    country_label: String,
    countries: Vec<Country>,
    words: Option<String>,
    disabled: bool,
    on_submit: Option<Action<S>>,
    model: PhoneModel,
    get: Option<fn(&mut S) -> &mut PhoneModel>,
}

impl<S: 'static> PhoneField<S> {
    /// A field named `label`, its country button named `country_label`, with [`dial_codes`].
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        country_label: impl Into<String>,
    ) -> PhoneField<S> {
        PhoneField {
            key: key.into(),
            label: label.into(),
            country_label: country_label.into(),
            countries: dial_codes(),
            words: None,
            disabled: false,
            on_submit: None,
            model: PhoneModel::default(),
            get: None,
        }
    }

    /// The countries of the list, instead of the starting table.
    pub fn countries(mut self, countries: impl IntoIterator<Item = Country>) -> Self {
        self.countries = countries.into_iter().collect();
        self
    }

    /// Why the number is not accepted, shown while the model is refused.
    pub fn error(mut self, words: impl Into<String>) -> Self {
        self.words = Some(words.into());
        self
    }

    /// Takes no input when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs on Enter.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// The field shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &PhoneModel, get: fn(&mut S) -> &mut PhoneModel) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Builds the phone field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let field_key = format!("{key}:input");
        let size = InputSize::Medium;
        let chosen = self.model.chosen(&self.countries).cloned();
        let mask = chosen
            .as_ref()
            .map_or_else(|| InputMask::new("999999999999999"), Country::mask);
        let words = self.words.filter(|_| self.model.refusal.on);
        let focused = !self.disabled && cx.focus_within(&key);
        let countries = Rc::new(self.countries);

        let mut field = Shaped::new(
            field_key.clone(),
            self.label,
            mask.clone(),
            &self.model.number,
        );
        let digits_of = |t: &str| -> String { t.chars().filter(char::is_ascii_digit).collect() };
        // Digits that do not fit the country are all shown, never cut to look whole.
        if digits_of(&self.model.number).len() > mask.capacity() {
            field.text = self.model.number.clone();
        }
        field.template = mask.template('0');
        field.disabled = self.disabled;
        field.invalid = self.model.refusal.on;
        field.describe = words.clone();
        field.on_submit = self.on_submit;
        if let Some(get) = self.get {
            field.on_edit = Some(Rc::new(move |s, _, next| get(s).set_number(next)));
            let (countries, current, caret) = (
                Rc::clone(&countries),
                self.model.country.clone(),
                field_key.clone(),
            );
            let home = chosen.clone();
            field.intercept = Some(Rc::new(move |s, a, old, typed| {
                let digits = digits_of(typed);
                let had = digits_of(old);
                // The mask would cut digits that do not fit: they are edited as they are.
                if !typed.trim_start().starts_with('+')
                    && let Some(home) = &home
                    && had.len() > home.mask().capacity()
                {
                    if digits.len() > had.len() {
                        get(s).refusal.refuse();
                        return true;
                    }
                    let mask = home.mask();
                    let number = if digits.len() > mask.capacity() {
                        digits
                    } else {
                        mask.apply(&digits)
                    };
                    if number != typed {
                        a.set_caret(caret.as_str(), number.len());
                    }
                    get(s).set_number(number);
                    return true;
                }
                // The zero of a number as it is dialled at home is not part of it. One that a
                // deletion brought to the front stays, as it was not typed as that zero.
                if !typed.trim_start().starts_with('+')
                    && !diff(old, None, typed).inserted.is_empty()
                    && !had.starts_with('0')
                    && let Some(home) = &home
                    && home.national(&digits) != digits
                {
                    let mask = home.mask();
                    if home.national(&digits).len() > mask.capacity() {
                        get(s).refusal.refuse();
                        return true;
                    }
                    let number = mask.apply(home.national(&digits));
                    let at = if number == old { 0 } else { number.len() };
                    a.set_caret(caret.as_str(), at);
                    get(s).set_number(number);
                    return true;
                }
                // A whole international number pasted: its code chooses the country.
                if typed.len() < 8 {
                    return false;
                }
                let Some((country, rest)) = split_international(&countries, typed, &current) else {
                    return false;
                };
                let model = get(s);
                let mask = country.mask();
                let rest = country.national(&rest);
                if rest.len() > mask.capacity() {
                    // Too long: refused as a whole rather than cut short.
                    model.refusal.refuse();
                    return true;
                }
                model.country = country.id.clone();
                model.set_number(mask.apply(rest));
                a.set_caret(caret.as_str(), model.number.len());
                true
            }));
        }

        let code = chosen
            .as_ref()
            .map_or_else(String::new, |c| format!("{} +{}", c.id, c.dial));
        let nest = crate::look::Inset::of(t);
        let trigger = row()
            .h(size.resolved_height(t) - 2.0 * nest.gap)
            .align(Align::Center)
            .gap(t.spacing.s1)
            .pad_xy(t.spacing.s2, 0.0)
            .radius(nest.radius)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .press(t, Press::Standard)
            .child(
                text(code.clone())
                    .font_size(size.text_size(t))
                    .tabular_nums()
                    .color(c.text_body),
            )
            .child(
                icon(Builtin::ChevronDown)
                    .size(12.0)
                    .color(c.text_muted)
                    .el(),
            );
        let country_key = format!("{key}:country");
        // The button shows its own ring, so the frame draws none while it has the focus.
        let on_country = cx.focus_within(&country_key);
        let mut trigger = pressable(t, trigger, self.disabled)
            .key(country_key)
            .label(format!("{}, {code}", self.country_label))
            .disabled(self.disabled);
        // The list is the kit's select: it scrolls, and typing a name goes to it.
        if let (Some(get), false) = (self.get, self.disabled) {
            let entries = countries
                .iter()
                .map(|c| {
                    SelectOption::new(format!(
                        "{}  +{}",
                        c.name.as_deref().unwrap_or(&c.id),
                        c.dial
                    ))
                })
                .collect();
            let selected = countries
                .iter()
                .position(|x| chosen.as_ref().is_some_and(|c| c.id == x.id));
            let countries = Rc::clone(&countries);
            let open = self.model.open;
            trigger = select_with(
                cx,
                &KitLook,
                trigger,
                entries,
                SelectState::new(selected, open),
                move |s: &mut S, open| get(s).open = open,
                move |s: &mut S, i| {
                    if let Some(c) = countries.get(i) {
                        get(s).select(&countries, &c.id);
                    }
                },
            );
        }

        let cell = row()
            .h_full()
            .align(Align::Center)
            .pad_xy(nest.gap - 1.0, 0.0)
            .child(trigger);
        let shell = InputShell::new()
            .key(self.key)
            .size(size)
            .focused(focused)
            .inner_focus(on_country)
            .invalid(self.model.refusal.on)
            .disabled(self.disabled)
            .lead(cell)
            .child(field.build(cx))
            .build(cx)
            .w_full();
        with_words(
            cx,
            &key,
            shell,
            words.as_deref(),
            self.model.refusal.attempts,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_dialled_without_its_home_zero_and_never_cut_short() {
        let all = dial_codes();
        let mut phone = PhoneModel::new("VN");
        phone.set_number("0912 345 678");
        assert_eq!(phone.international(&all).as_deref(), Some("+84912345678"));
        phone.select(&all, "SG");
        assert_eq!(phone.international(&all), None, "nine digits do not fit");
        phone.select(&all, "VN");
        assert_eq!(phone.international(&all).as_deref(), Some("+84912345678"));
        // The zero of an Italian number is a part of it.
        let mut rome = PhoneModel::new("IT");
        rome.set_number("066 982 345");
        assert_eq!(rome.international(&all).as_deref(), Some("+39066982345"));
    }

    #[test]
    fn a_number_with_a_plus_finds_its_country() {
        let all = dial_codes();
        let id = |n: &str, p: &str| {
            split_international(&all, n, p).map(|(c, rest)| (c.id.clone(), rest))
        };
        assert_eq!(
            id("+44 7911 123456", "US"),
            Some(("GB".into(), "7911123456".into()))
        );
        assert_eq!(
            id("+1 (415) 555-0100", "CA"),
            Some(("CA".into(), "4155550100".into()))
        );
        assert_eq!(id("+1415", "GB").unwrap().0, "US");
        assert_eq!(id("07911", "GB"), None);
        assert_eq!(id("+999", "GB"), None);
    }

    #[test]
    fn a_change_of_country_regroups_and_a_whole_number_is_dialled_in_full() {
        let all = dial_codes();
        let mut phone = PhoneModel::new("US");
        phone.set_number("(415) 555-01");
        assert!(!phone.submit(&all));
        assert!(phone.refused());
        phone.select(&all, "ES");
        assert_eq!(phone.number(), "415 555 01");
        phone.set_number("612 345 678");
        assert!(!phone.refused());
        assert_eq!(phone.international(&all).as_deref(), Some("+34612345678"));
        assert_eq!(PhoneModel::new("US").international(&[]), None);
    }
}
