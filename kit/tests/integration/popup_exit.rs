//! A popup that closes fades out: its overlay stays, leaving, with its panel in it, until its
//! exit ends, and is gone after.

use crate::common;

use common::key;
use serde_json::Value;
use weft::{Cx, El, Runtime, col};
use weft_kit::{
    Composer, ComposerModel, DatePicker, DatePickerModel, DateValue, MultiSelect,
    MultiSelectLabels, MultiSelectModel, MultiSelectOption, Suggestion, Trigger,
};

struct Ui {
    dp: DatePickerModel,
    ms: MultiSelectModel,
    composer: ComposerModel,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(640.0, 640.0)
        .pad(12.0)
        .gap(12.0)
        .child(DatePicker::new("dp", "Date", &s.dp, |st: &mut Ui| &mut st.dp).build(cx))
        .child(
            MultiSelect::new(
                "ms",
                MultiSelectLabels {
                    name: "Tags".into(),
                    ..MultiSelectLabels::default()
                },
                [
                    MultiSelectOption::new("rust", "Rust"),
                    MultiSelectOption::new("gpu", "GPU"),
                ],
                Vec::<String>::new(),
            )
            .bind(&s.ms, |st: &mut Ui| &mut st.ms)
            .build(cx),
        )
        .child(
            Composer::new("chat", "Message", "Send")
                .suggestions("Suggestions", "No match", [Trigger::new('@')], |_| {
                    vec![Suggestion::new("Ada"), Suggestion::new("Grace")]
                })
                .bind(&s.composer, |st: &mut Ui| &mut st.composer)
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            dp: DatePickerModel::new(DateValue::new(2026, 12, 4)),
            ms: MultiSelectModel::new(),
            composer: ComposerModel::new(),
        },
        view,
        (640.0, 640.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

/// Closes the open popup keyed `popup`, whose panel holds the element keyed `inside`, and
/// checks it leaves with its panel and is gone once its exit ends.
fn fades_out(
    rt: &mut Runtime<Ui>,
    popup: &str,
    inside: &str,
    close: impl FnOnce(&mut Runtime<Ui>),
) {
    rt.advance(1.0);
    let tree = rt.tree();
    let open = find(&tree, popup).unwrap_or_else(|| panic!("{popup} is open"));
    assert!(open.get("leaving").is_none());

    close(rt);
    rt.advance(0.0);
    let tree = rt.tree();
    let ghost = find(&tree, popup).unwrap_or_else(|| panic!("{popup} stays while it fades"));
    assert_eq!(ghost["leaving"], true, "{popup} is leaving");
    assert!(
        find(ghost, inside).is_some(),
        "{popup} keeps {inside} while it fades"
    );
    assert!(rt.is_animating());

    rt.advance(1.0);
    let tree = rt.tree();
    assert!(
        find(&tree, popup).is_none(),
        "{popup} is gone after its exit"
    );
}

#[test]
fn a_date_picker_calendar_fades_out_when_it_closes() {
    let mut rt = runtime();
    rt.update(|s, _| s.dp.toggle());
    fades_out(&mut rt, "dp:ov", "dp:cal", |rt| {
        rt.update(|s, _| s.dp.toggle())
    });
}

#[test]
fn a_multi_select_list_fades_out_when_it_closes() {
    let mut rt = runtime();
    rt.update(|s, _| s.ms.open());
    fades_out(&mut rt, "ms:ov", "ms:search", |rt| {
        rt.update(|s, _| s.ms.close())
    });
}

#[test]
fn a_suggestion_list_fades_out_when_it_closes() {
    let mut rt = runtime();
    rt.focus("chat:field");
    rt.type_text("@");
    fades_out(
        &mut rt,
        "chat:field:suggest:popup",
        "chat:field:suggest:0",
        |rt| assert!(key(rt, "Escape")),
    );
}
