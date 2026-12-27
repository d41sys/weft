//! [`UnitInput`]: a number with a unit that can be switched.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, Role, Theme, row, text};

use crate::input_shell::InputSize;
use crate::look::{Inset, Press, Pressing, Travel, held, hover, pressable, scaled, switch_in};
use crate::number_input::{NumberEvent, NumberInput, NumberModel, snap_and_clamp};

/// A unit a [`UnitInput`] can be in: the app's id for it, what is shown, and the numbers it
/// takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    id: String,
    label: String,
    min: f64,
    max: f64,
    step: f64,
    decimals: usize,
}

impl Unit {
    /// A unit `id` shown as `label`, taking whole numbers from 0 up in steps of one.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Unit {
        Unit {
            id: id.into(),
            label: label.into(),
            min: 0.0,
            max: 1e12,
            step: 1.0,
            decimals: 0,
        }
    }

    /// The least and the most it takes.
    pub fn range(mut self, min: f64, max: f64) -> Unit {
        self.min = min.min(max);
        self.max = max.max(min);
        self
    }

    /// What one step adds.
    pub fn step(mut self, step: f64) -> Unit {
        self.step = step;
        self
    }

    /// How many places it is written with.
    pub fn decimals(mut self, decimals: usize) -> Unit {
        self.decimals = decimals;
        self
    }

    /// The app's id.
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// What a [`UnitInput`] needs the app to keep.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitModel {
    number: NumberModel,
    unit: String,
}

/// What converts a value from one unit's id to another's.
pub type UnitConvert = Rc<dyn Fn(f64, &str, &str) -> f64>;

impl UnitModel {
    /// `value` in the unit with the id `unit`.
    pub fn new(value: f64, unit: impl Into<String>) -> UnitModel {
        UnitModel {
            number: NumberModel::new(value),
            unit: unit.into(),
        }
    }

    /// The value.
    pub fn value(&self) -> f64 {
        self.number.value()
    }

    /// The id of its unit.
    pub fn unit(&self) -> &str {
        &self.unit
    }

    /// Moves to the unit after this one in `units` (round to the first), the value converted by
    /// `convert` and kept within what the new unit takes. A text being typed is dropped.
    pub fn switch(&mut self, units: &[Unit], convert: Option<&UnitConvert>) {
        let at = units.iter().position(|u| u.id == self.unit);
        let Some(next) = units.get(at.map_or(0, |i| (i + 1) % units.len().max(1))) else {
            return;
        };
        let v = self.number.value();
        let v = convert.map_or(v, |f| f(v, &self.unit, &next.id));
        let v = if v.is_finite() { v } else { next.min };
        self.number
            .set(snap_and_clamp(v, next.min, next.max, next.decimals));
        self.unit = next.id.clone();
    }
}

type Changed<S> = Rc<dyn Fn(&mut S, &mut Act, f64, &str)>;

/// The box of the unit at the end of the field, the same for a button and for quiet words, so
/// the units of stacked fields are on one line.
fn unit_box<S>(t: &Theme, size: InputSize) -> El<S> {
    row()
        .h(size.action().resolved_height(t))
        .w(scaled(t, 40.0))
        .shrink(0.0)
        .center()
}

fn unit_words<S>(t: &Theme, words: String) -> El<S> {
    text(words)
        .font_size(t.text.xs.size)
        .weight(t.text.weight.medium)
        .color(t.colors.text_muted)
}

/// A number field with its unit at the end. With more than one unit the unit is a button that
/// goes to the next one, converting the value by the app's [`UnitInput::convert`]; with one it
/// is quiet words ([`UnitInput::percent`]). Keyed `{key}`; the field is `{key}:field` and the
/// switch `{key}:unit`.
pub struct UnitInput<S> {
    key: Key,
    label: String,
    units: Vec<Unit>,
    switch_label: Option<String>,
    convert: Option<UnitConvert>,
    size: InputSize,
    disabled: bool,
    on_change: Option<Changed<S>>,
    model: UnitModel,
    get: Option<fn(&mut S) -> &mut UnitModel>,
}

impl<S: 'static> UnitInput<S> {
    /// A field named `label` whose value is in one of `units`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        units: impl IntoIterator<Item = Unit>,
    ) -> UnitInput<S> {
        let units: Vec<Unit> = units.into_iter().collect();
        let first = units.first().map_or(String::new(), |u| u.id.clone());
        UnitInput {
            key: key.into(),
            label: label.into(),
            units,
            switch_label: None,
            convert: None,
            size: InputSize::Medium,
            disabled: false,
            on_change: None,
            model: UnitModel::new(0.0, first),
            get: None,
        }
    }

    /// A percentage from 0 to 100.
    pub fn percent(key: impl Into<Key>, label: impl Into<String>) -> UnitInput<S> {
        UnitInput::new(key, label, [Unit::new("percent", "%").range(0.0, 100.0)])
    }

    /// The name of the unit button for tools; the field's name without one.
    pub fn switch_label(mut self, words: impl Into<String>) -> Self {
        self.switch_label = Some(words.into());
        self
    }

    /// The value in the new unit, from the value, the old unit's id and the new one's.
    pub fn convert(mut self, f: impl Fn(f64, &str, &str) -> f64 + 'static) -> Self {
        self.convert = Some(Rc::new(f));
        self
    }

    /// Sets the height ([`InputSize::Medium`] unless told otherwise).
    pub fn size(mut self, size: InputSize) -> Self {
        self.size = size;
        self
    }

    /// Takes no input when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs with each new value and its unit's id (a commit, a step, a switch of unit).
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f64, &str) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// The field shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &UnitModel, get: fn(&mut S) -> &mut UnitModel) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Builds the unit field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let unit = self
            .units
            .iter()
            .find(|u| u.id == self.model.unit)
            .or_else(|| self.units.first())
            .cloned()
            .unwrap_or_else(|| Unit::new("", ""));
        let mut field = NumberInput::new(self.key, self.label.clone())
            .range(unit.min, unit.max)
            .step(unit.step)
            .decimals(unit.decimals)
            .value(self.model.value())
            .draft(self.model.number.draft())
            .value_text(format!(
                "{} {}",
                cx.number(self.model.value(), unit.decimals),
                unit.label
            ))
            .size(self.size)
            .disabled(self.disabled);
        let (get, changed) = (self.get, self.on_change);
        if let Some(get) = get {
            let (changed, id) = (changed.clone(), unit.id.clone());
            field = field.on_event(move |s, a, ev: NumberEvent| {
                get(s).number.apply(ev.clone());
                if let (Some(f), NumberEvent::Commit(v) | NumberEvent::Step(v)) = (&changed, ev) {
                    f(s, a, v, &id);
                }
            });
        }
        if self.units.len() < 2 {
            let words = unit_box(t, self.size).child(unit_words(t, unit.label));
            return field.trailing(words).build(cx);
        }
        let nest = Inset::of(t);
        let name = self.switch_label.unwrap_or(self.label);
        let mut switch = unit_box(t, self.size)
            .key(format!("{key}:unit"))
            .role(Role::Button)
            .label(format!("{name}, {}", unit.label))
            .radius(nest.radius)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .press(t, Press::Compact)
            .child(switch_in(
                format!("{key}:unit:{}", unit.id),
                Travel::Swap,
                t,
                row().align(Align::Center).child(unit_words(t, unit.label)),
            ));
        switch = pressable(t, switch, self.disabled).disabled(self.disabled);
        if let (Some(get), false) = (get, self.disabled) {
            let (units, convert) = (Rc::new(self.units), self.convert);
            switch = switch.on_press_with(move |s, a| {
                let model = get(s);
                model.switch(&units, convert.as_ref());
                let (v, id) = (model.value(), model.unit.clone());
                if let Some(f) = &changed {
                    f(s, a, v, &id);
                }
            });
        }
        field.trailing(switch).build(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_converts_within_the_new_unit_and_goes_round() {
        let units = [
            Unit::new("px", "px"),
            Unit::new("rem", "rem").decimals(2).range(0.0, 10.0),
        ];
        let convert: UnitConvert =
            Rc::new(|v, from, _| if from == "px" { v / 16.0 } else { v * 16.0 });
        let mut model = UnitModel::new(24.0, "px");
        model.switch(&units, Some(&convert));
        assert_eq!((model.value(), model.unit()), (1.5, "rem"));
        model.switch(&units, Some(&convert));
        assert_eq!((model.value(), model.unit()), (24.0, "px"));
        model.number.set(1000.0);
        model.switch(&units, Some(&convert));
        assert_eq!(model.value(), 10.0, "kept within the unit");
        let nan: UnitConvert = Rc::new(|_, _, _| f64::NAN);
        model.switch(&units, Some(&nan));
        assert_eq!(model.value(), 0.0);
        model.switch(&[], None);
        assert_eq!(model.unit(), "px");
    }
}
