//! `min()`/`max()`/`clamp()` mixing `%` with other units resolve against the
//! containing block during layout, not against the viewport.

use weft_base::Size;
use weft_ui::Ui;

fn widths(ui: &mut Ui, selectors: &[&str]) -> Vec<f32> {
    ui.layout();
    selectors
        .iter()
        .map(|s| ui.rect(ui.query(s).expect(s)).size().w)
        .collect()
}

#[test]
fn percent_in_min_max_uses_the_containing_block() {
    let mut ui = Ui::new();
    ui.set_viewport(Size::new(1100.0, 760.0), 1.0);
    ui.add_sheet(
        "t",
        "body { margin: 0 }
         #box { width: 300px }
         #box div { height: 10px }
         .min { width: min(100%, 600px) }
         .max { width: max(100%, 400px) }
         .clamp { width: clamp(100px, 50% + 20px, 140px) }
         .nested { width: calc(min(100%, 200px) - (20px + 10%)) }
         .cap { max-width: min(100%, 50px - 10%) }
         .floor { width: max(0px - 50%, -10px) }",
    );
    let body = ui.body();
    ui.append_html(
        body,
        r#"<div id="box"><div class="min"></div><div class="max"></div><div class="clamp"></div><div class="nested"></div><div class="cap"></div><div class="floor"></div></div>"#,
    );
    let all = [".min", ".max", ".clamp", ".nested", ".cap", ".floor"];
    // Viewport 1100 px, container 300 px: the old viewport estimate picked 600 px for `.min`
    // and 300 px for `.max`. A negative result clamps to 0 for `width`.
    assert_eq!(
        widths(&mut ui, &all),
        [300.0, 400.0, 140.0, 150.0, 20.0, 0.0]
    );

    // The same values follow the container when it changes.
    let b = ui.query("#box").unwrap();
    ui.set_attr(b, "style", "width: 100px");
    assert_eq!(
        widths(&mut ui, &all),
        [100.0, 400.0, 100.0, 70.0, 40.0, 0.0]
    );
}
