//! What a person sees of the kit's feedback: a busy button, a copy button, a refused form.

use serde_json::Value;
use weft::{Cx, El, Runtime, col};
use weft_kit::{Button, CopyButton, Form, FormField, FormModel, SubmitButton, TextInput};

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

#[test]
fn a_busy_button_keeps_its_width_and_waits_before_its_spinner() {
    let view = |busy: &bool, cx: &Cx| {
        col()
            .size(300.0, 100.0)
            .pad(10.0)
            .align(weft::Align::Start)
            .child(Button::new("b", "Save changes").loading(*busy).build(cx))
    };
    let mut rt = Runtime::new(false, view, (300.0, 100.0), 1.0, false);
    rt.frame();
    let rest = rt.rect_of("b").unwrap();
    rt.update(|s, _| *s = true);
    rt.frame();
    rt.advance(0.1);
    let early = rt.rect_of("b:over").unwrap();
    rt.advance(1.0);
    let late = rt.rect_of("b:over").unwrap();
    // Until the wait is over the spinner is as it starts, still to grow in (and unseen).
    assert!(early.w < late.w * 0.85, "{early:?} {late:?}");
    assert_eq!(rt.rect_of("b").unwrap(), rest);
}

#[test]
fn a_copy_button_draws_its_check_in_and_goes_back() {
    let view = |copied: &bool, cx: &Cx| {
        col().size(100.0, 100.0).child(
            CopyButton::new("c", "Copy", "text", *copied)
                .on_copy(|s: &mut bool, _| *s = true)
                .build(cx),
        )
    };
    let mut rt = Runtime::new(false, view, (100.0, 100.0), 1.0, false);
    rt.frame();
    assert!(rt.press_key("c"));
    assert_eq!(rt.clipboard().as_deref(), Some("text"));
    rt.frame();
    rt.advance(0.05);
    let part = |rt: &mut Runtime<bool>| {
        find(&rt.tree(), "c:glyph:done").and_then(|n| n["trim_end"].as_f64())
    };
    let early = part(&mut rt).expect("the check is there");
    assert!(early > 0.0 && early < 1.0, "half drawn: {early}");
    rt.advance(1.0);
    assert!(part(&mut rt).unwrap_or(1.0) >= 1.0, "and ends whole");
    rt.update(|s, _| *s = false);
    rt.advance(1.0);
    assert!(rt.rect_of("c:glyph:done").is_none());
    assert!(rt.rect_of("c:glyph:copy").is_some());
}

#[derive(Default)]
struct Signup {
    form: FormModel,
    name: String,
}

fn signup(s: &Signup, cx: &Cx) -> El<Signup> {
    let name = TextInput::new("name", "Name", s.name.clone())
        .on_change(|s: &mut Signup, _, v| s.name = v)
        .build(cx);
    col().size(300.0, 300.0).child(
        Form::new("f", "Sign up")
            .bind(&s.form, |s: &mut Signup| &mut s.form)
            .field(
                FormField::new("name", "Name", name)
                    .validate(|s: &Signup| s.name.is_empty().then(|| "Enter a name".to_string())),
            )
            .submit(SubmitButton::new("send", "Send"))
            .build(cx),
    )
}

#[test]
fn a_refused_send_shakes_the_wrong_field_and_clearing_its_error_does_not() {
    let mut rt = Runtime::new(Signup::default(), signup, (300.0, 300.0), 1.0, false);
    rt.frame();
    let rest = rt.rect_of("name").unwrap().x;
    let send = |rt: &mut Runtime<Signup>| {
        assert!(rt.press_key("send"));
        rt.frame();
        let mut far = 0.0f32;
        for _ in 0..60 {
            rt.advance(1.0 / 120.0);
            far = far.max((rt.rect_of("name").unwrap().x - rest).abs());
        }
        rt.advance(1.0);
        far
    };
    assert!(send(&mut rt) > 2.0, "the first refusal shakes");
    assert!(send(&mut rt) > 2.0, "and so does the next");

    rt.update(|s, _| s.form.clear_error("name"));
    let mut far = 0.0f32;
    for _ in 0..60 {
        rt.advance(1.0 / 120.0);
        far = far.max((rt.rect_of("name").unwrap().x - rest).abs());
    }
    assert!(
        far < 0.5,
        "typing that clears the error shakes nothing: {far}"
    );
}
