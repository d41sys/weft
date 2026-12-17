//! Adversarial security regression tests: SVG bombs, image decoder bombs (PNG/JPEG/GIF/WebP/HEIC),
//! and secret-field hygiene (#76).

use weft_core::{
    Cx, EditCommand, Icon, Picture, PictureState, Runtime, col, list, text, text_area, text_field,
};

// ---- SVG hardening ----

#[test]
fn svg_entity_bomb_is_rejected() {
    let billion_laughs = r#"<?xml version="1.0"?>
<!DOCTYPE lolz [
  <!ENTITY lol "lol">
  <!ENTITY lol2 "&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;">
  <!ENTITY lol3 "&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;">
]>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><text>&lol3;</text></svg>"#;
    assert!(Icon::from_svg("bomb", billion_laughs).is_err());
}

#[test]
fn svg_use_expansion_bomb_is_rejected() {
    // Exponential `<use>` chain: 2^14 = 16,384 expanded leaf nodes (> MAX_TREE_NODES = 4,096).
    let mut svg =
        String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs>"##);
    svg.push_str(r##"<rect id="g0" width="1" height="1"/>"##);
    for i in 1..=14 {
        svg.push_str(&format!(
            r##"<g id="g{i}"><use href="#g{p}"/><use href="#g{p}"/></g>"##,
            p = i - 1
        ));
    }
    svg.push_str(r##"</defs><use href="#g14"/></svg>"##);
    assert!(Icon::from_svg("use-bomb", &svg).is_err());
}

#[test]
fn svg_deep_nesting_and_extreme_viewbox_are_rejected() {
    let deep = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{}{}</svg>"#,
        "<g>".repeat(60),
        "</g>".repeat(60)
    );
    assert!(Icon::from_svg("deep", &deep).is_err());

    let huge_vb = r#"<svg xmlns="http://www.w3.org/2000/svg" width="999999" height="999999"><rect width="1" height="1"/></svg>"#;
    assert!(Icon::from_svg("huge", huge_vb).is_err());
}

#[test]
fn svg_exponential_10x_use_bomb_is_rejected_before_usvg_in_milliseconds() {
    // 8 levels of 10x <use> (~2.3 KB, 81 <use> tags, nesting 3) -> 10^8 expanded nodes.
    let mut svg =
        String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs>"##);
    svg.push_str(r##"<rect id="g0" width="1" height="1"/>"##);
    for i in 1..=8 {
        svg.push_str(&format!(r##"<g id="g{i}">"##));
        for _ in 0..10 {
            svg.push_str(&format!(r##"<use href="#g{}"/>"##, i - 1));
        }
        svg.push_str("</g>");
    }
    svg.push_str(r##"</defs><use href="#g8"/></svg>"##);
    let t0 = std::time::Instant::now();
    let res = Icon::from_svg("use-bomb-10e8", &svg);
    let elapsed = t0.elapsed();
    assert!(res.is_err(), "10^8 <use> bomb must be rejected");
    assert!(
        elapsed.as_millis() < 100,
        "10^8 <use> bomb took {elapsed:?}; pre-parse guard must reject before usvg"
    );
}

#[test]
fn svg_namespaced_use_bypass_and_subnormal_viewbox_are_rejected() {
    // 300x namespace-prefixed <s:use> must not bypass MAX_USE_ELEMENTS (256).
    let mut ns_svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:s="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><rect id="r" width="1" height="1"/></defs>"##,
    );
    for _ in 0..300 {
        ns_svg.push_str(r##"<s:use href="#r"/>"##);
    }
    ns_svg.push_str("</svg>");
    assert!(Icon::from_svg("ns-use", &ns_svg).is_err());

    // Subnormal/tiny viewBox dimensions must be rejected so Icon::raster never gets Inf scale.
    let subnormal = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1e-38" height="1e-38"><rect width="1" height="1"/></svg>"#;
    assert!(Icon::from_svg("subnormal", subnormal).is_err());

    let tiny_vb = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1e-10 1e-10"><rect width="1" height="1"/></svg>"#;
    assert!(Icon::from_svg("tiny-vb", tiny_vb).is_err());
}

#[test]
fn valid_defs_and_use_svg_parses_and_rasterizes_cleanly() {
    let valid_href = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
        <defs><rect id="r" x="4" y="4" width="16" height="16" fill="black"/></defs>
        <use href="#r"/>
    </svg>"##;
    let icon = Icon::from_svg("valid-use", valid_href).expect("valid <defs>+<use> must parse");
    let bmp = icon.rasterize(24, 24).expect("rasterizes");
    assert!(bmp.rgba.chunks_exact(4).any(|px| px[3] == 255));

    let valid_xlink = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 24 24">
        <defs><symbol id='sym'><circle cx='12' cy='12' r='8' fill='black'/></symbol></defs>
        <use xlink:href='#sym'/>
    </svg>"##;
    let icon2 =
        Icon::from_svg("valid-xlink", valid_xlink).expect("valid xlink:href+<symbol> must parse");
    let bmp2 = icon2.rasterize(24, 24).expect("rasterizes");
    assert!(bmp2.rgba.chunks_exact(4).any(|px| px[3] == 255));
}

#[test]
fn resizable_text_area_with_non_finite_or_negative_bounds_never_panics_on_drag() {
    struct App {
        min: f32,
        max: f32,
    }

    for (min, max) in [
        (f32::NAN, f32::NAN),
        (60.0, f32::NAN),
        (f32::NEG_INFINITY, f32::INFINITY),
        (-100.0, -10.0),
        (-50.0, 100.0),
    ] {
        let mut rt = Runtime::new(
            App { min, max },
            |s: &App, _: &Cx| {
                col().child(
                    text_area("ta")
                        .w(200.0)
                        .value("hello\nworld")
                        .resizable(s.min, s.max),
                )
            },
            (300.0, 300.0),
            1.0,
            false,
        );
        let _ = rt.frame();
        if let Some(r) = rt.rect_of("ta/grip") {
            let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            rt.pointer_down(x, y);
            rt.pointer_move(x, y + 40.0);
            rt.pointer_move(x, f32::NAN);
            rt.pointer_move(x, f32::INFINITY);
            rt.pointer_up(x, y + 40.0);
        }
        let _ = rt.frame();
        let rect = rt.rect_of("ta").expect("text_area laid out");
        assert!(rect.h.is_finite() && rect.h >= 0.0);
    }
}

#[test]
fn virtual_list_with_non_finite_estimate_renders_finitely() {
    let mut rt = Runtime::new(
        (),
        |_: &(), _: &Cx| {
            col().h(200.0).scroll_y().child(
                list(
                    "items",
                    200,
                    |i| i,
                    |_: &(), _: &Cx, i| text(format!("row {i}")).h(24.0),
                )
                .estimate(|i| match i % 4 {
                    0 => f32::INFINITY,
                    1 => f32::NAN,
                    2 => f32::NEG_INFINITY,
                    _ => -10.0,
                }),
            )
        },
        (300.0, 200.0),
        1.0,
        false,
    );
    let _ = rt.frame();
    let rect = rt.rect_of("items").expect("list laid out");
    assert!(rect.h.is_finite() && rect.h >= 0.0);
}

// ---- Image decoding bombs (PNG / JPEG / GIF / WebP / HEIC) ----

fn wait_for_picture(pic: Picture) -> PictureState {
    struct App(Picture);
    let mut rt = Runtime::new(
        App(pic.clone()),
        |s: &App, _: &Cx| col().child(weft_core::image(&s.0).size(64.0, 64.0)),
        (200.0, 200.0),
        1.0,
        false,
    );
    for _ in 0..200 {
        let _ = rt.frame();
        let st = rt.picture_state(&pic);
        if !matches!(st, PictureState::Loading) {
            return st;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    rt.picture_state(&pic)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xedb8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_in = Vec::with_capacity(4 + data.len());
    crc_in.extend_from_slice(kind);
    crc_in.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
    out
}

#[test]
fn png_dimension_bomb_fails_before_allocating() {
    // Valid PNG signature + IHDR claiming 50,000 x 50,000 px (2.5 billion pixels).
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&50_000u32.to_be_bytes());
    ihdr.extend_from_slice(&50_000u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));

    assert!(matches!(
        wait_for_picture(Picture::from_bytes(png)),
        PictureState::Failed(_)
    ));
}

#[test]
fn jpeg_dimension_bomb_fails_safely() {
    // Minimal JPEG with SOF0 claiming 60,000 x 60,000 px.
    let jpeg: Vec<u8> = vec![
        0xFF, 0xD8, // SOI
        0xFF, 0xC0, // SOF0
        0x00, 0x0B, // length 11
        0x08, // precision 8
        0xEA, 0x60, // height = 60,000
        0xEA, 0x60, // width = 60,000
        0x01, // 1 component
        0x01, 0x11, 0x00, // component info
        0xFF, 0xD9, // EOI
    ];
    assert!(matches!(
        wait_for_picture(Picture::from_bytes(jpeg)),
        PictureState::Failed(_)
    ));
}

#[test]
fn gif_dimension_and_frame_count_bombs_are_bounded() {
    // 1. GIF header claiming 60,000 x 60,000 logical screen.
    let mut gif_dim = b"GIF89a".to_vec();
    gif_dim.extend_from_slice(&60_000u16.to_le_bytes());
    gif_dim.extend_from_slice(&60_000u16.to_le_bytes());
    gif_dim.extend_from_slice(&[0x00, 0x00, 0x00, 0x3B]);
    assert!(matches!(
        wait_for_picture(Picture::from_bytes(gif_dim)),
        PictureState::Failed(_)
    ));

    // 2. Valid 1x1 GIF with 600 frames (> MAX_FRAMES = 512) must degrade to still frame cleanly.
    let mut buf = Vec::new();
    {
        let mut enc = gif::Encoder::new(&mut buf, 1, 1, &[255, 0, 0, 0, 255, 0]).unwrap();
        for i in 0..600u16 {
            let mut f = gif::Frame::from_indexed_pixels(1, 1, vec![(i % 2) as u8], None);
            f.delay = 2;
            enc.write_frame(&f).unwrap();
        }
    }
    assert!(matches!(
        wait_for_picture(Picture::from_bytes(buf)),
        PictureState::Ready {
            width: 1,
            height: 1
        }
    ));
}

#[test]
fn webp_and_heic_malformed_bombs_fail_safely() {
    // Malformed WebP header claiming huge dimensions in VP8X.
    let mut webp = b"RIFF".to_vec();
    webp.extend_from_slice(&30u32.to_le_bytes());
    webp.extend_from_slice(b"WEBP");
    webp.extend_from_slice(b"VP8X");
    webp.extend_from_slice(&10u32.to_le_bytes());
    webp.extend_from_slice(&[0, 0, 0, 0, 0xFF, 0xFF, 0x01, 0xFF, 0xFF, 0x01]);
    assert!(matches!(
        wait_for_picture(Picture::from_bytes(webp)),
        PictureState::Failed(_)
    ));

    // Truncated/corrupt HEIC container must return Failed and never crash ImageIO.
    let heic = b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00mif1heic\xDE\xAD\xBE\xEF".to_vec();
    assert!(matches!(
        wait_for_picture(Picture::from_bytes(heic)),
        PictureState::Failed(_)
    ));
}

// ---- Secret-field hygiene (#76) ----

#[test]
fn secret_field_never_leaks_to_tree_a11y_trace_or_clipboard() {
    const CANARY: &str = "s3cr3t-canary-987654";

    struct Login {
        password: String,
    }

    let mut rt = Runtime::new(
        Login {
            password: CANARY.to_string(),
        },
        |s: &Login, _: &Cx| {
            col().child(
                text_field("pw")
                    .label("Password")
                    .value(&s.password)
                    .masked(true)
                    .on_change(|s: &mut Login, _, v| s.password = v.to_string()),
            )
        },
        (400.0, 200.0),
        1.0,
        false,
    );
    let trace_buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    struct BufWriter(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for BufWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    rt.trace_frames(Some(Box::new(BufWriter(trace_buf.clone()))));
    let _ = rt.frame();

    // 1. Focus and select all inside the secret field.
    assert!(rt.focus("pw"));
    assert!(rt.edit(EditCommand::SelectAll));
    assert!(
        !rt.can_edit(EditCommand::Copy),
        "secret field must block Copy"
    );
    assert!(
        !rt.can_edit(EditCommand::Cut),
        "secret field must block Cut"
    );
    let _ = rt.edit(EditCommand::Copy);
    let _ = rt.edit(EditCommand::Cut);
    assert_eq!(
        rt.clipboard(),
        None,
        "Copy/Cut on secret field must never touch clipboard"
    );
    assert_eq!(
        rt.state().password,
        CANARY,
        "Cut must not alter secret field"
    );
    let _ = rt.frame();

    // 2. `--tree` JSON dump must never contain the secret.
    let tree_json = serde_json::to_string(&rt.tree()).unwrap();
    assert!(
        !tree_json.contains(CANARY),
        "secret leaked into tree_json: {tree_json}"
    );
    assert!(tree_json.contains("\"masked\":true"));

    // 3. AccessKit tree must expose PasswordInput and never contain the secret.
    let update = rt.a11y_tree_update();
    let ak_debug = format!("{update:?}");
    assert!(
        !ak_debug.contains(CANARY),
        "secret leaked into AccessKit tree: {ak_debug}"
    );
    assert!(
        ak_debug.contains("PasswordInput"),
        "secret field must expose PasswordInput role"
    );

    // 4. `--trace` output must never contain the secret.
    let trace_text = String::from_utf8(trace_buf.lock().unwrap().clone()).unwrap();
    assert!(
        !trace_text.contains(CANARY),
        "secret leaked into frame trace: {trace_text}"
    );
}

// ---- Deterministic adversarial fuzz-corpus smoke test ----

fn next_rand(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn mutate_bytes(seed: &[u8], rng: &mut u64) -> Vec<u8> {
    let mut buf = seed.to_vec();
    let ops = (next_rand(rng) % 8) + 1;
    for _ in 0..ops {
        let kind = next_rand(rng) % 4;
        match kind {
            0 if !buf.is_empty() => {
                let i = (next_rand(rng) as usize) % buf.len();
                buf[i] ^= (next_rand(rng) & 0xff) as u8;
            }
            1 if buf.len() < 4096 => {
                let i = (next_rand(rng) as usize) % (buf.len() + 1);
                buf.insert(i, (next_rand(rng) & 0xff) as u8);
            }
            2 if buf.len() > 2 => {
                let i = (next_rand(rng) as usize) % buf.len();
                buf.remove(i);
            }
            _ => {
                let n = ((next_rand(rng) % 32) + 1) as usize;
                let b = (next_rand(rng) & 0xff) as u8;
                let max_add = 4096usize.saturating_sub(buf.len());
                buf.extend(std::iter::repeat_n(b, n.min(max_add)));
            }
        }
    }
    buf
}

#[test]
fn adversarial_fuzz_corpus_never_panics_for_images_svg_and_clipboard() {
    let mut rng = 0x5745_4654_F022_0001u64;

    let image_seeds: &[&[u8]] = &[
        b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00",
        b"\xff\xd8\xff\xc0\x00\x11\x08\x00\x10\x00\x10\x03\x01\x11\x00\xff\xd9",
        b"GIF89a\x02\x00\x02\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x00\x00\x00\x00\x00;",
        b"RIFF\x18\x00\x00\x00WEBPVP8X\n\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00",
        b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00mif1heic",
    ];
    for i in 0..256 {
        let raw = mutate_bytes(image_seeds[i % image_seeds.len()], &mut rng);
        let _ = Picture::validate_bytes(&raw);
    }

    let svg_seeds = [
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0 L24 24"/></svg>"#,
        r##"<svg viewBox="0 0 100 100"><defs><g id="a"><use href="#a"/></g></defs><use href="#a"/></svg>"##,
        r#"<!DOCTYPE svg><svg><text>&amp;&#x41;</text></svg>"#,
    ];
    for i in 0..128 {
        let raw = mutate_bytes(svg_seeds[i % svg_seeds.len()].as_bytes(), &mut rng);
        let s = String::from_utf8_lossy(&raw);
        if let Ok(icon) = Icon::from_svg("fuzz", &s) {
            let _ = icon.rasterize(16, 16);
        }
    }

    let clip_seeds = [
        "<p>Hello <b>world</b>&nbsp;&#x1f600;<script>alert(1)</script></p>",
        r"{\rtf1\ansi\deff0 {\fonttbl {\f0 Times;}} \f0\fs24 Hello {\b world} \'e9 \u8364?}",
        "<div><div><table><tr><td>a</td></tr></table></div>",
        r"{\rtf1{\*\destination {\u-10000\bin999999}}}",
    ];
    for i in 0..256 {
        let raw = mutate_bytes(clip_seeds[i % clip_seeds.len()].as_bytes(), &mut rng);
        let s = String::from_utf8_lossy(&raw);
        let _ = weft_platform::html_to_text(&s);
        let _ = weft_platform::rtf_to_text(&s);
    }
}
