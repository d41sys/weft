//! Icons: drawn at the exact device size on the pixel grid, tinted when drawn, kept by size.

use weft_core::{Builtin, Color, Cx, El, Icon, Runtime, col, el, icon, row, text};
use weft_gfx::{Cmd, DisplayList, ImageData};

/// One column of 1 unit at x = 10 in a 24 unit square: on the grid at every whole scale.
const BAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="10" y="0" width="1" height="24" fill="black"/></svg>"#;
/// The same bar as a stroke of width 1 centred on 10.5.
const LINE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><line x1="10.5" y1="0" x2="10.5" y2="24" stroke="#000" stroke-width="1"/></svg>"##;
const RED_SQUARE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="red"/></svg>"#;

const BLUE: Color = Color::new(0.1, 0.2, 0.9, 1.0);

fn alpha(img: &ImageData, x: u32, y: u32) -> u8 {
    img.rgba[((y * img.width + x) * 4 + 3) as usize]
}

fn rgba(img: &ImageData, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    [
        img.rgba[i],
        img.rgba[i + 1],
        img.rgba[i + 2],
        img.rgba[i + 3],
    ]
}

/// The image commands of a list.
fn images(list: &DisplayList) -> Vec<&Cmd> {
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Image { .. }))
        .collect()
}

// ---- Rasterising -------------------------------------------------------------------------

#[test]
fn a_bar_on_the_grid_is_whole_pixels_at_scale_1_2_and_3() {
    for src in [BAR, LINE] {
        let icon = Icon::from_svg("bar", src).expect("valid");
        for scale in 1u32..=3 {
            let side = 24 * scale;
            let img = icon.rasterize(side, side).expect("a bitmap");
            assert_eq!((img.width, img.height), (side, side));
            let (from, to) = (10 * scale, 11 * scale);
            for y in [0, side / 2, side - 1] {
                for x in 0..side {
                    let a = alpha(&img, x, y);
                    if (from..to).contains(&x) {
                        assert_eq!(a, 255, "scale {scale}: column {x} is covered fully");
                    } else {
                        assert_eq!(a, 0, "scale {scale}: column {x} is empty");
                    }
                }
            }
        }
    }
}

struct One {
    icon: Icon,
    at: f32,
}

fn one_view(s: &One, _: &Cx) -> El<One> {
    // A fractional pad: the box lands between device pixels at scale 2 and 3.
    row()
        .pad(s.at)
        .child(icon(s.icon.clone()).size(24.0).key("i").el())
}

#[test]
fn the_drawn_bitmap_is_the_box_in_device_pixels_with_its_corner_on_the_grid() {
    for scale in [1.0f32, 2.0, 3.0] {
        let one = One {
            icon: Icon::from_svg("bar", BAR).expect("valid"),
            at: 10.3,
        };
        let mut rt = Runtime::new(one, one_view, (200.0, 100.0), scale, false);
        let list = rt.frame().clone();
        let cmds = images(&list);
        assert_eq!(cmds.len(), 1);
        let Cmd::Image {
            rect,
            image,
            tint,
            exact,
            ..
        } = cmds[0]
        else {
            unreachable!()
        };
        let side = (24.0 * scale) as u32;
        assert_eq!((image.width, image.height), (side, side), "scale {scale}");
        assert!(*exact);
        assert!(tint.is_some());
        assert_eq!(rect.w * scale, side as f32);
        assert_eq!(rect.h * scale, side as f32);
        assert_eq!(
            (rect.x * scale).fract(),
            0.0,
            "x on the grid at scale {scale}"
        );
        assert_eq!(
            (rect.y * scale).fract(),
            0.0,
            "y on the grid at scale {scale}"
        );
        // The box is where layout put it, to within half a device pixel.
        let at = rt.rect_of("i").expect("placed");
        assert!((rect.x - at.x).abs() <= 0.5 / scale + 1e-4);
    }
}

#[test]
fn a_box_that_is_not_whole_device_pixels_rounds_to_whole_ones() {
    fn view(_: &(), _: &Cx) -> El<()> {
        row().child(icon(Builtin::Plus).size(16.7).el())
    }
    let mut rt = Runtime::new((), view, (100.0, 50.0), 2.0, false);
    let list = rt.frame().clone();
    let Cmd::Image { image, .. } = images(&list)[0] else {
        unreachable!()
    };
    assert_eq!((image.width, image.height), (33, 33));
}

#[test]
fn a_shape_that_is_not_square_is_fitted_and_centred() {
    let wide = Icon::from_svg(
        "wide",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="20" height="10" fill="black"/></svg>"#,
    )
    .expect("valid");
    let img = wide.rasterize(20, 20).expect("a bitmap");
    assert_eq!(alpha(&img, 10, 4), 0, "empty above the picture");
    assert_eq!(alpha(&img, 10, 5), 255);
    assert_eq!(alpha(&img, 10, 14), 255);
    assert_eq!(alpha(&img, 10, 15), 0, "empty below it");
    assert_eq!(alpha(&img, 0, 10), 255);
    assert_eq!(alpha(&img, 19, 10), 255);
}

// ---- Colour is applied when drawn --------------------------------------------------------

struct Tinted {
    hue: u32,
    size: f32,
}

fn tinted_view(s: &Tinted, _: &Cx) -> El<Tinted> {
    let c = Color::new((s.hue % 100) as f32 / 100.0, 0.4, 0.6, 1.0);
    row()
        .child(icon(Builtin::Check).size(s.size).color(c).el())
        .child(
            el().key("hue")
                .absolute()
                .size(1.0, 1.0)
                .on_press(|s: &mut Tinted| s.hue += 1),
        )
        .child(
            el().key("big")
                .absolute()
                .size(1.0, 1.0)
                .on_press(|s: &mut Tinted| s.size = 24.0),
        )
        .child(
            el().key("small")
                .absolute()
                .size(1.0, 1.0)
                .on_press(|s: &mut Tinted| s.size = 20.0),
        )
}

#[test]
fn changing_the_colour_a_hundred_times_rasterises_once_and_a_new_size_again() {
    let mut rt = Runtime::new(
        Tinted { hue: 0, size: 20.0 },
        tinted_view,
        (200.0, 100.0),
        2.0,
        false,
    );
    rt.frame();
    assert_eq!(rt.stats().icons_rasterised, 1);
    let mut tints = std::collections::HashSet::new();
    for _ in 1..=100 {
        assert!(rt.press_key("hue"));
        let list = rt.frame().clone();
        let Cmd::Image { tint, .. } = images(&list)[0] else {
            unreachable!()
        };
        tints.insert(tint.expect("tinted").r.to_bits());
    }
    assert!(tints.len() >= 90, "the colour changed on screen");
    assert_eq!(
        rt.stats().icons_rasterised,
        1,
        "no new bitmap for a new colour"
    );
    assert!(rt.stats().lists_built > 100);

    assert!(rt.press_key("big"));
    rt.frame();
    assert_eq!(rt.stats().icons_rasterised, 2, "a new size is a new bitmap");
    assert!(rt.press_key("small"));
    rt.frame();
    assert_eq!(rt.stats().icons_rasterised, 2, "the old size is still kept");
    // The display scale changes the device size too.
    rt.resize((200.0, 100.0), 3.0);
    rt.frame();
    assert_eq!(rt.stats().icons_rasterised, 3);
}

struct Fills {
    original: bool,
}

fn fills_view(s: &Fills, _: &Cx) -> El<Fills> {
    let i = icon(Icon::from_svg("red", RED_SQUARE).expect("valid")).size(40.0);
    let i = if s.original {
        i.original_colors()
    } else {
        i.color(BLUE)
    };
    row().pad(10.0).child(i.key("i").el())
}

#[test]
fn a_tinted_icon_is_the_tint_and_original_colors_keep_the_svgs_own() {
    for original in [false, true] {
        let mut rt = Runtime::new(Fills { original }, fills_view, (100.0, 100.0), 1.0, false);
        let list = rt.frame().clone();
        let Cmd::Image { image, tint, .. } = images(&list)[0] else {
            unreachable!()
        };
        // The bitmap is the same either way; the tint is what recolours it.
        assert_eq!(rgba(image, 20, 20), [255, 0, 0, 255]);
        assert_eq!(*tint, if original { None } else { Some(BLUE) });

        // And on screen, when there is a GPU to draw with.
        let pic = match rt.snapshot() {
            Ok(p) => p,
            Err(e) if std::env::var_os("WEFT_NO_GPU").is_some() => {
                eprintln!("SKIPPED picture check: WEFT_NO_GPU is set ({e})");
                continue;
            }
            Err(e) => panic!("no picture: {e}"),
        };
        let i = (30 * pic.width as usize + 30) * 4;
        let got = [pic.data[i], pic.data[i + 1], pic.data[i + 2]];
        let want = if original { [255, 0, 0] } else { [26, 51, 230] };
        for k in 0..3 {
            assert!(
                (i32::from(got[k]) - want[k]).abs() <= 2,
                "original {original}: pixel {got:?}, wanted {want:?}"
            );
        }
        // Outside the icon the window's own colour shows.
        let o = (5 * pic.width as usize + 5) * 4;
        assert_ne!(&pic.data[o..o + 3], &got[..]);
    }
}

#[test]
fn an_icon_with_no_colour_is_drawn_in_the_colour_text_has() {
    fn view(_: &(), _: &Cx) -> El<()> {
        col().child(icon(Builtin::Plus).el()).child(text("x"))
    }
    let mut rt = Runtime::new((), view, (100.0, 50.0), 1.0, true);
    let list = rt.frame().clone();
    let Cmd::Image { tint, .. } = images(&list)[0] else {
        unreachable!()
    };
    let Some(Cmd::Text { colors, .. }) = list.cmds.iter().find(|c| matches!(c, Cmd::Text { .. }))
    else {
        panic!("text is drawn")
    };
    assert_eq!(*tint, Some(colors[0]));
}

#[test]
fn cx_icon_takes_the_themes_body_text_colour() {
    struct S;
    fn view(_: &S, cx: &Cx) -> El<S> {
        row().child(cx.icon(Builtin::Search).el())
    }
    for dark in [false, true] {
        let mut rt = Runtime::new(S, view, (100.0, 50.0), 1.0, dark);
        let want = rt.theme().colors.text_body;
        let list = rt.frame().clone();
        let Cmd::Image { tint, .. } = images(&list)[0] else {
            unreachable!()
        };
        assert_eq!(*tint, Some(want));
    }
}

// ---- Bad input ---------------------------------------------------------------------------

#[test]
fn a_malformed_svg_is_an_error_not_a_panic() {
    for src in [
        "",
        "not svg at all",
        "<svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M\"></svg>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"0\" height=\"0\"/>",
        "\u{0}\u{1}<<<>>>",
    ] {
        let err = Icon::from_svg("bad", src).expect_err(src);
        assert!(
            err.to_string().contains("bad"),
            "the message names the icon: {err}"
        );
    }
}

#[test]
fn deep_nesting_and_long_sources_are_refused_quickly() {
    let deep = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\">{}{}</svg>",
        "<g>".repeat(5000),
        "</g>".repeat(5000)
    );
    assert!(Icon::from_svg("deep", &deep).is_err());
    let long = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\">{}</svg>",
        "<path d=\"M0 0\"/>".repeat(20_000)
    );
    assert!(Icon::from_svg("long", &long).is_err());
    // Entities that grow when read do not blow up either.
    let bomb = "<?xml version=\"1.0\"?><!DOCTYPE svg [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;\"><!ENTITY c \"&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;\"><!ENTITY d \"&c;&c;&c;&c;&c;&c;&c;&c;&c;&c;\">]><svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path id=\"&d;&d;&d;&d;\" d=\"M0 0\"/></svg>";
    let _ = Icon::from_svg("bomb", bomb);
}

#[test]
fn a_huge_drawing_or_box_makes_a_bounded_bitmap() {
    let huge = Icon::from_svg(
        "huge",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1e9" height="1e9" viewBox="0 0 1e9 1e9"><circle cx="5e8" cy="5e8" r="4e8" fill="black"/></svg>"#,
    );
    if let Ok(huge) = huge {
        let img = huge.rasterize(32, 32).expect("a bitmap");
        assert_eq!(rgba(&img, 16, 16)[3], 255);
    }
    let i = Icon::from_svg("bar", BAR).expect("valid");
    assert!(
        i.rasterize(100_000, 100_000).is_none(),
        "refused, not allocated"
    );
    assert!(i.rasterize(0, 10).is_none());

    // A box of a million px is drawn from a bitmap of at most 1024 on a side, stretched.
    struct Big;
    fn view(_: &Big, _: &Cx) -> El<Big> {
        el().child(icon(Builtin::Plus).size(1_000_000.0).el())
    }
    let mut rt = Runtime::new(Big, view, (100.0, 100.0), 3.0, false);
    let list = rt.frame().clone();
    let Cmd::Image { image, exact, .. } = images(&list)[0] else {
        unreachable!()
    };
    assert!(image.width <= 1024 && image.height <= 1024);
    assert!(!*exact, "a stretched bitmap is not texel for texel");
}

#[test]
fn the_cache_is_bounded_by_bytes() {
    struct Sizes(f32);
    fn view(s: &Sizes, _: &Cx) -> El<Sizes> {
        row()
            .child(icon(Builtin::Folder).size(s.0).el())
            .child(
                el().key("up")
                    .absolute()
                    .size(1.0, 1.0)
                    .on_press(|s: &mut Sizes| s.0 += 1.0),
            )
            .child(
                el().key("newest")
                    .absolute()
                    .size(1.0, 1.0)
                    .on_press(|s: &mut Sizes| s.0 = 269.0),
            )
            .child(
                el().key("oldest")
                    .absolute()
                    .size(1.0, 1.0)
                    .on_press(|s: &mut Sizes| s.0 = 150.0),
            )
    }
    let mut rt = Runtime::new(Sizes(150.0), view, (400.0, 400.0), 1.0, false);
    // 120 sizes of 150 to 270 px: some 15 MB of bitmaps, over four times the budget.
    rt.frame();
    for _ in 1..120 {
        assert!(rt.press_key("up"));
        rt.frame();
    }
    assert_eq!(rt.stats().icons_rasterised, 120);
    // The newest is still there: no new bitmap.
    assert!(rt.press_key("newest"));
    rt.frame();
    assert_eq!(rt.stats().icons_rasterised, 120);
    // The oldest has been let go.
    assert!(rt.press_key("oldest"));
    rt.frame();
    assert_eq!(rt.stats().icons_rasterised, 121);
}

// ---- The built-in set --------------------------------------------------------------------

#[test]
fn every_builtin_draws_something_inside_its_box_at_every_size() {
    assert!(Builtin::ALL.len() >= 24);
    let mut names: Vec<&str> = Builtin::ALL.iter().map(|b| b.name()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), Builtin::ALL.len(), "names are unique");
    for &b in Builtin::ALL {
        let icon = b.icon();
        assert_eq!(icon.name(), b.name());
        assert_eq!(icon.view_size(), (24.0, 24.0));
        for side in [12u32, 16, 20, 24, 32, 48] {
            let img = icon.rasterize(side, side).expect("a bitmap");
            let mut ink = 0u32;
            let mut edge = 0u32;
            for y in 0..side {
                for x in 0..side {
                    let a = u32::from(alpha(&img, x, y));
                    ink += a;
                    if x == 0 || y == 0 || x == side - 1 || y == side - 1 {
                        edge += a;
                    }
                }
            }
            let share = ink as f32 / 255.0 / (side * side) as f32;
            assert!(
                (0.03..0.7).contains(&share),
                "{} at {side}: {share:.3} of the box is covered",
                b.name()
            );
            // Anti-aliasing may leave a trace on the border ring; a stroke must not reach it.
            assert!(
                edge < 255,
                "{} at {side} touches the edge of its box",
                b.name()
            );
        }
    }
}

// ---- The tree ----------------------------------------------------------------------------

#[test]
fn an_icon_is_an_image_and_has_a_name_only_when_given_one() {
    fn view(_: &(), _: &Cx) -> El<()> {
        row()
            .child(icon(Builtin::Trash).key("plain").el())
            .child(icon(Builtin::Trash).key("named").label("Delete").el())
    }
    let mut rt = Runtime::new((), view, (100.0, 50.0), 1.0, false);
    let tree = rt.tree();
    let kids = tree["children"].as_array().expect("children");
    let (plain, named) = (&kids[0], &kids[1]);
    assert_eq!(plain["role"], "image");
    assert_eq!(plain["decorative"], true);
    assert!(plain.get("label").is_none());
    assert_eq!(named["role"], "image");
    assert_eq!(named["label"], "Delete");
    assert!(named.get("decorative").is_none());
    // The box is the size asked for and does not give way in a narrow row.
    assert_eq!(plain["bounds"]["w"], 14.0);
}

#[test]
fn an_icon_box_keeps_its_size_in_a_row_that_is_too_narrow() {
    fn view(_: &(), _: &Cx) -> El<()> {
        row()
            .w(20.0)
            .child(icon(Builtin::Plus).size(16.0).key("a").el())
            .child(icon(Builtin::Plus).size(16.0).key("b").el())
    }
    let mut rt = Runtime::new((), view, (100.0, 50.0), 1.0, false);
    assert_eq!(rt.rect_of("a").expect("placed").w, 16.0);
    assert_eq!(rt.rect_of("b").expect("placed").w, 16.0);
}

#[test]
fn on_screen_a_bar_on_the_grid_is_whole_pixels_even_from_a_fractional_corner() {
    for scale in [1.0f32, 2.0, 3.0] {
        let one = One {
            icon: Icon::from_svg("bar", BAR).expect("valid"),
            at: 10.3,
        };
        let mut rt = Runtime::new(one, one_view, (60.0, 60.0), scale, false);
        let list = rt.frame().clone();
        let Cmd::Image { rect, .. } = images(&list)[0] else {
            unreachable!()
        };
        let x0 = (rect.x * scale).round() as usize;
        let y = (rect.y * scale).round() as usize + 5;
        let pic = match rt.snapshot() {
            Ok(p) => p,
            Err(e) if std::env::var_os("WEFT_NO_GPU").is_some() => {
                eprintln!("SKIPPED picture check: WEFT_NO_GPU is set ({e})");
                return;
            }
            Err(e) => panic!("no picture: {e}"),
        };
        let at = |x: usize| {
            let i = (y * pic.width as usize + x) * 4;
            pic.data[i]
        };
        // The tint is the text colour of the light scheme, near black; the window is white.
        let (from, to) = (x0 + 10 * scale as usize, x0 + 11 * scale as usize);
        assert_eq!(at(from - 1), 255, "scale {scale}: left of the bar is paper");
        assert_eq!(at(to), 255, "scale {scale}: right of the bar is paper");
        for x in from..to {
            assert!(
                at(x) < 40,
                "scale {scale}: column {x} is full ink, got {}",
                at(x)
            );
        }
    }
}

#[test]
fn builtin_from_name_resolves_kebab_and_solar_slugs() {
    for &b in Builtin::ALL {
        assert_eq!(Builtin::from_name(b.name()), Some(b));
    }
    assert_eq!(Builtin::from_name("add"), Some(Builtin::Plus));
    assert_eq!(Builtin::from_name("x"), Some(Builtin::Close));
    assert_eq!(Builtin::from_name("magnifier"), Some(Builtin::Search));
    assert_eq!(Builtin::from_name("plane"), Some(Builtin::Send));
    assert_eq!(
        Builtin::from_name("danger-triangle"),
        Some(Builtin::Warning)
    );
    assert_eq!(
        Builtin::from_name("microphone-2"),
        Some(Builtin::Microphone)
    );
    assert_eq!(Builtin::from_name("volume-loud"), Some(Builtin::Volume));
    assert_eq!(Builtin::from_name("panel-left"), Some(Builtin::Sidebar));
    assert_eq!(Builtin::from_name("bolt"), Some(Builtin::Zap));
    assert_eq!(Builtin::from_name("global"), Some(Builtin::Globe));
    assert_eq!(Builtin::from_name("bot"), Some(Builtin::Bot));
    assert_eq!(Builtin::from_name("does-not-exist"), None);
}
