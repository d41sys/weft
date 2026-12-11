//! The Popconfirm panel is the kit's popover: its surface, its room inside, the mark on the
//! title's first line and the card's compact actions at the end of the row.

#![forbid(unsafe_code)]

mod common;

use common::rect;
use weft::{Cx, El, Rect, Runtime, Theme, col};
use weft_gfx::{Cmd, Paint};
use weft_kit::foundations::Inset;
use weft_kit::{Button, ButtonSize, Popconfirm};

struct Ui {
    open: bool,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut root = col().w_full().h_full().pad(160.0).child(
        Button::new("anchor", "Revoke key")
            .on_press(|s: &mut Ui, _| s.open = true)
            .build(cx),
    );
    if s.open {
        root = root.child(
            Popconfirm::new("pc", "anchor", "Revoke the production key?")
                .description("Clients using it get 401 at once.")
                .confirm_label("Revoke")
                .on_cancel(|s: &mut Ui, _| s.open = false)
                .build(cx),
        );
    }
    root
}

fn open(dark: bool) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui { open: true }, view, (720.0, 480.0), 1.0, false);
    rt.set_theme(if dark { Theme::dark() } else { Theme::light() });
    rt.frame();
    rt.advance(1.0);
    rt.frame();
    rt
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

fn same(a: Rect, b: Rect) -> bool {
    near(a.x, b.x) && near(a.y, b.y) && near(a.w, b.w) && near(a.h, b.h)
}

#[test]
fn popconfirm_is_drawn_on_the_popover_surface() {
    for dark in [false, true] {
        let mut rt = open(dark);
        let t = rt.theme().clone();
        let radius = Inset::of(&t).outer();
        let line = if dark {
            t.colors.line_strong
        } else {
            t.colors.line
        };
        let panel = rect(&mut rt, "pc");
        let cmds = rt.frame().cmds.clone();
        assert!(
            cmds.iter().any(
                |c| matches!(c, Cmd::Rect { rect, radii, paint: Paint::Solid(fill) }
                if same(*rect, panel) && near(radii.tl, radius) && near(radii.br, radius)
                    && *fill == t.colors.raised)
            ),
            "dark={dark}: the raised fill at the overlay radius {radius}"
        );
        assert!(
            cmds.iter().any(
                |c| matches!(c, Cmd::Border { rect, radii, widths, colors, .. }
                if same(*rect, panel) && near(radii.tl, radius) && near(widths.top, 1.0)
                    && colors.top == line)
            ),
            "dark={dark}: a 1 px overlay line round it at the overlay radius"
        );
    }
}

#[test]
fn popconfirm_insets_mark_and_actions_follow_the_tokens() {
    for dark in [false, true] {
        let mut rt = open(dark);
        let t = rt.theme().clone();
        // The popover's room inside its 1 px line.
        let pad = 1.0 + t.spacing.s4;
        let panel = rect(&mut rt, "pc");
        let lead = rect(&mut rt, "pc:leading");
        let icon = rect(&mut rt, "pc:icon");
        let title = rect(&mut rt, "pc:title");
        let desc = rect(&mut rt, "pc:description");
        let cancel = rect(&mut rt, "pc:cancel");
        let confirm = rect(&mut rt, "pc:confirm");

        // That room on every side.
        assert!(near(lead.x - panel.x, pad), "dark={dark}: start inset");
        assert!(near(title.y - panel.y, pad), "dark={dark}: top inset");
        assert!(
            near(panel.x + panel.w - (confirm.x + confirm.w), pad),
            "dark={dark}: end inset"
        );
        assert!(
            near(panel.y + panel.h - (confirm.y + confirm.h), pad),
            "dark={dark}: bottom inset"
        );

        // The mark sits on the middle of the title's first line.
        assert!(near(title.h, t.text.md.line), "dark={dark}: one title line");
        assert!(
            near(icon.y + icon.h / 2.0, title.y + t.text.md.line / 2.0),
            "dark={dark}: icon {icon:?} centred on the title's line {title:?}"
        );
        assert!(
            near(title.x - (lead.x + lead.w), t.spacing.s2),
            "dark={dark}: mark to title"
        );
        assert!(
            near(desc.x, title.x),
            "dark={dark}: description under the title"
        );

        // The actions: compact, a small step apart, at the end, below the words by the body gap.
        let h = ButtonSize::Compact.height();
        assert!(
            near(cancel.h, h) && near(confirm.h, h),
            "dark={dark}: compact"
        );
        assert!(near(cancel.y, confirm.y), "dark={dark}: one row");
        assert!(
            near(confirm.x - (cancel.x + cancel.w), t.spacing.s2),
            "dark={dark}: gap"
        );
        assert!(
            near(cancel.y - (desc.y + desc.h), t.spacing.s3),
            "dark={dark}: words to actions"
        );
    }
}
