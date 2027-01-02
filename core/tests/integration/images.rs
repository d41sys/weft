//! Pictures: decoding PNG and JPEG away from the window's thread, the size and the place an
//! image takes, and the pixels that reach the display list.

use std::sync::Arc;
use std::time::Duration;

use weft_core::{
    Cx, El, ImageFit, Picture, PictureState, RgbaImage, Runtime, col, el, image, text,
};
use weft_gfx::{Cmd, ImageData, encode_png};

const WAIT: Duration = Duration::from_secs(10);

struct App {
    picture: Picture,
    fit: ImageFit,
    size: Option<(f32, f32)>,
}

fn view(s: &App, cx: &Cx) -> El<App> {
    let mut img = image::<App>(&s.picture)
        .key("img")
        .fit(s.fit)
        .label("A picture");
    if let Some((w, h)) = s.size {
        img = img.size(w, h);
    }
    col()
        .child(img)
        .child(text(format!("{:?}", cx.picture(&s.picture))).key("caption"))
}

/// Left half red, right half blue, 16 x 8, and one half-transparent pixel at the corner.
fn png_bytes() -> Vec<u8> {
    let (w, h) = (16u32, 8u32);
    let mut data = Vec::new();
    for _ in 0..h {
        for x in 0..w {
            data.extend_from_slice(if x < 8 {
                &[220, 30, 30, 255]
            } else {
                &[30, 30, 220, 255]
            });
        }
    }
    data[..4].copy_from_slice(&[200, 100, 50, 128]);
    encode_png(&RgbaImage {
        width: w,
        height: h,
        data,
        space: Default::default(),
    })
}

fn app(picture: Picture, size: Option<(f32, f32)>, fit: ImageFit) -> Runtime<App> {
    Runtime::new(App { picture, fit, size }, view, (300.0, 300.0), 1.0, false)
}

fn images<S>(rt: &mut Runtime<S>) -> Vec<(weft_core::Rect, Arc<ImageData>)> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Image { rect, image, .. } => Some((*rect, Arc::clone(image))),
            _ => None,
        })
        .collect()
}

#[test]
fn a_png_is_decoded_off_the_thread_and_shows_its_pixels_premultiplied() {
    let pic = Picture::from_bytes(png_bytes());
    let mut rt = app(pic.clone(), None, ImageFit::Contain);
    // Before it is decoded the box is empty, and says it is loading.
    assert_eq!(rt.picture_state(&pic), PictureState::Loading);
    assert!(images(&mut rt).is_empty());
    assert!(rt.wait_for_pictures(WAIT));
    assert_eq!(
        rt.picture_state(&pic),
        PictureState::Ready {
            width: 16,
            height: 8
        }
    );

    let shown = images(&mut rt);
    assert_eq!(shown.len(), 1);
    let (rect, data) = &shown[0];
    assert_eq!((data.width, data.height), (16, 8));
    // As large as it has pixels.
    assert_eq!((rect.w, rect.h), (16.0, 8.0));
    // Colours are premultiplied: the half-transparent pixel is half its colour.
    assert_eq!(&data.rgba[..4], &[100, 50, 25, 128]);
    assert_eq!(&data.rgba[4..8], &[220, 30, 30, 255]);
    let last = data.rgba.len() - 4;
    assert_eq!(&data.rgba[last..], &[30, 30, 220, 255]);
    // The view that asked about it ran again.
    assert_eq!(
        weft_text_of(&mut rt, "caption"),
        "Ready { width: 16, height: 8 }"
    );
}

#[test]
fn a_picture_a_view_only_asks_about_is_decoded_so_the_view_can_show_it_when_ready() {
    // A view that waits for its picture before it draws it: a placeholder while loading.
    fn wait_then_show(s: &App, cx: &Cx) -> El<App> {
        match cx.picture(&s.picture) {
            PictureState::Ready { .. } => col().child(image::<App>(&s.picture).key("img")),
            _ => col().child(el().key("placeholder").size(10.0, 10.0)),
        }
    }
    let pic = Picture::from_bytes(png_bytes());
    let state = App {
        picture: pic.clone(),
        fit: ImageFit::Contain,
        size: None,
    };
    let mut rt = Runtime::new(state, wait_then_show, (300.0, 300.0), 1.0, false);
    assert!(rt.rect_of("placeholder").is_some());
    assert!(rt.wait_for_pictures(WAIT));
    let _ = rt.frame();
    assert!(
        rt.rect_of("img").is_some(),
        "the view ran again once it was decoded"
    );
    assert_eq!(images(&mut rt).len(), 1);
}

#[test]
fn a_picture_a_view_only_asks_about_keeps_little_memory_and_is_decoded_again_when_shown() {
    #[derive(Default)]
    struct Asks {
        shown: bool,
    }
    thread_local! {
        static BIG: Picture = Picture::from_bytes(encode_png(&RgbaImage {
            width: 256,
            height: 256,
            data: vec![90; 256 * 256 * 4],
            space: Default::default(),
        }));
    }
    fn v(s: &Asks, cx: &Cx) -> El<Asks> {
        BIG.with(|p| {
            let caption = text(format!("{:?}", cx.picture(p))).key("caption");
            let col = col().child(caption);
            if s.shown {
                col.child(image::<Asks>(p).key("img").size(200.0, 200.0))
            } else {
                col
            }
        })
    }
    let whole = 256 * 256 * 4;
    let mut rt = Runtime::new(Asks::default(), v, (300.0, 300.0), 1.0, false);
    assert!(rt.wait_for_pictures(WAIT));
    let _ = rt.frame();
    let pic = BIG.with(Picture::clone);
    assert_eq!(
        rt.picture_state(&pic),
        PictureState::Ready {
            width: 256,
            height: 256
        },
        "the answer is still its size"
    );
    assert!(
        rt.picture_cache_bytes() < whole / 16,
        "only asked about, it holds {} bytes",
        rt.picture_cache_bytes()
    );

    rt.update(|s, _| s.shown = true);
    let _ = rt.frame();
    assert!(rt.wait_for_pictures(WAIT));
    let widths: Vec<u32> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Image { image, .. } => Some(image.width),
            _ => None,
        })
        .collect();
    assert_eq!(widths.len(), 1);
    assert!(
        widths[0] >= 200,
        "shown, it is decoded again at the size it is drawn, not {} px",
        widths[0]
    );
}

fn weft_text_of(rt: &mut Runtime<App>, key: &str) -> String {
    fn find(n: &serde_json::Value, key: &str) -> Option<String> {
        if n["key"] == key {
            return n["text"].as_str().map(str::to_string);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    find(&rt.tree(), key).unwrap()
}

#[test]
fn a_jpeg_is_decoded_too() {
    let bytes = include_bytes!("../fixtures/two_halves.jpg").to_vec();
    let pic = Picture::from_bytes(bytes);
    let mut rt = app(pic.clone(), None, ImageFit::Contain);
    assert!(rt.wait_for_pictures(WAIT));
    assert_eq!(
        rt.picture_state(&pic),
        PictureState::Ready {
            width: 16,
            height: 8
        }
    );
    let shown = images(&mut rt);
    let data = &shown[0].1;
    let px = |x: usize, y: usize| {
        let at = (y * 16 + x) * 4;
        [
            data.rgba[at],
            data.rgba[at + 1],
            data.rgba[at + 2],
            data.rgba[at + 3],
        ]
    };
    // Lossy, so near: red on the left, blue on the right, opaque.
    let (l, r) = (px(2, 4), px(13, 4));
    assert!(l[0] > 180 && l[1] < 70 && l[2] < 70 && l[3] == 255, "{l:?}");
    assert!(r[2] > 180 && r[0] < 70 && r[1] < 70 && r[3] == 255, "{r:?}");
}

#[test]
fn a_file_is_read_and_decoded_on_the_worker() {
    let path = std::env::temp_dir().join(format!("weft-image-{}.png", std::process::id()));
    std::fs::write(&path, png_bytes()).unwrap();
    let pic = Picture::from_file(&path);
    let mut rt = app(pic.clone(), None, ImageFit::Contain);
    assert!(rt.wait_for_pictures(WAIT));
    assert_eq!(
        rt.picture_state(&pic),
        PictureState::Ready {
            width: 16,
            height: 8
        }
    );
    std::fs::remove_file(&path).unwrap();

    let missing = Picture::from_file(path.with_extension("missing"));
    let mut rt = app(missing.clone(), None, ImageFit::Contain);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(
        matches!(rt.picture_state(&missing), PictureState::Failed(m) if m.contains("cannot read"))
    );
}

#[test]
fn what_is_not_a_picture_fails_with_a_reason_and_draws_a_quiet_box() {
    let pic = Picture::from_bytes(b"hello".to_vec());
    let mut rt = app(pic.clone(), Some((40.0, 40.0)), ImageFit::Contain);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(matches!(rt.picture_state(&pic), PictureState::Failed(_)));
    assert!(images(&mut rt).is_empty());
    assert_eq!(rt.rect_of("img").unwrap().w, 40.0);
    assert!(weft_text_of(&mut rt, "caption").starts_with("Failed"));

    let torn = png_bytes()[..60].to_vec();
    let pic = Picture::from_bytes(torn);
    let mut rt = app(pic.clone(), None, ImageFit::Contain);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(matches!(rt.picture_state(&pic), PictureState::Failed(_)));
}

#[test]
fn an_image_takes_its_proportions_from_a_width_or_a_height() {
    let pic = Picture::from_bytes(png_bytes());
    let mut rt = app(pic.clone(), None, ImageFit::Contain);
    assert!(rt.wait_for_pictures(WAIT));
    let r = rt.rect_of("img").unwrap();
    assert_eq!((r.w, r.h), (16.0, 8.0));
    // The view is the one that sets a size: a width alone, with the height from the shape.
    fn wide(s: &App, _: &Cx) -> El<App> {
        col().child(image::<App>(&s.picture).key("img").w(160.0))
    }
    let mut rt = Runtime::new(
        App {
            picture: pic.clone(),
            fit: ImageFit::Contain,
            size: None,
        },
        wide,
        (300.0, 300.0),
        1.0,
        false,
    );
    assert!(rt.wait_for_pictures(WAIT));
    let r = rt.rect_of("img").unwrap();
    assert_eq!((r.w, r.h), (160.0, 80.0));
}

#[test]
fn contain_cover_and_fill_place_the_picture_in_a_square_box() {
    let pic = Picture::from_bytes(png_bytes());
    let place = |fit| {
        let mut rt = app(pic.clone(), Some((100.0, 100.0)), fit);
        assert!(rt.wait_for_pictures(WAIT));
        let b = rt.rect_of("img").unwrap();
        let cmds = rt.frame().cmds.clone();
        let rect = cmds
            .iter()
            .find_map(|c| match c {
                Cmd::Image { rect, .. } => Some(*rect),
                _ => None,
            })
            .expect("the picture");
        let clipped = cmds
            .iter()
            .any(|c| matches!(c, Cmd::PushClip { rect, .. } if *rect == b));
        (b, rect, clipped)
    };
    let (b, r, clipped) = place(ImageFit::Contain);
    assert_eq!((b.w, b.h), (100.0, 100.0));
    assert_eq!(
        (r.x, r.y, r.w, r.h),
        (b.x, b.y + 25.0, 100.0, 50.0),
        "all of it, centred"
    );
    assert!(!clipped);

    let (b, r, clipped) = place(ImageFit::Cover);
    assert_eq!(
        (r.x, r.y, r.w, r.h),
        (b.x - 50.0, b.y, 200.0, 100.0),
        "fills, cut at the sides"
    );
    assert!(clipped, "the part outside the box is clipped");

    let (b, r, _) = place(ImageFit::Fill);
    assert_eq!((r.x, r.y, r.w, r.h), (b.x, b.y, 100.0, 100.0), "stretched");
}

#[test]
fn a_stretched_picture_is_decoded_with_enough_pixels_both_ways() {
    let picture = Picture::from_bytes(encode_png(&RgbaImage {
        width: 400,
        height: 100,
        data: vec![255; 400 * 100 * 4],
        space: Default::default(),
    }));
    let state = App {
        picture,
        fit: ImageFit::Fill,
        size: Some((40.0, 40.0)),
    };
    // First decoded for the window, which leaves fewer rows than the box has.
    let mut rt = Runtime::new(state, view, (80.0, 60.0), 1.0, false);
    for _ in 0..3 {
        assert!(rt.wait_for_pictures(WAIT));
    }
    let (_, data) = &images(&mut rt)[0];
    assert!(
        data.width >= 40 && data.height >= 40,
        "{} x {} px for a box of 40 x 40",
        data.width,
        data.height
    );
}

#[test]
fn saving_a_picture_over_a_file_never_writes_into_the_old_one() {
    use std::io::Read;

    let dir = std::env::temp_dir().join(format!("weft-save-over-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let to = dir.join("kept.png");
    std::fs::write(&to, b"the old file").unwrap();
    let mut old = std::fs::File::open(&to).unwrap();

    let mut rt = app(Picture::from_bytes(png_bytes()), None, ImageFit::Contain);
    rt.update(|s, a| a.save_picture(&s.picture));
    assert!(rt.answer_panel(vec![to.clone()]));
    assert_eq!(std::fs::read(&to).unwrap(), png_bytes());
    // The file that was there is whole to the end: a write cut short would have left it.
    let mut was = Vec::new();
    old.read_to_end(&mut was).unwrap();
    assert_eq!(was, b"the old file");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing else");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_picture_the_view_stops_showing_is_kept_until_the_cache_is_full_and_decoded_again_after() {
    #[derive(Default)]
    struct Toggle {
        shown: bool,
    }
    thread_local! {
        static PIC: Picture = Picture::from_bytes(png_bytes());
    }
    fn v(s: &Toggle, _: &Cx) -> El<Toggle> {
        col().child(if s.shown {
            PIC.with(|p| image::<Toggle>(p).key("img"))
        } else {
            el()
        })
    }
    let mut rt = Runtime::new(Toggle::default(), v, (200.0, 200.0), 1.0, false);
    let pic = PIC.with(Picture::clone);
    assert_eq!(rt.picture_state(&pic), PictureState::Loading);
    rt.update(|s, _| s.shown = true);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(matches!(rt.picture_state(&pic), PictureState::Ready { .. }));
    rt.update(|s, _| s.shown = false);
    rt.frame();
    assert!(
        matches!(rt.picture_state(&pic), PictureState::Ready { .. }),
        "kept while the cache has room"
    );
    rt.set_picture_cache_limit(0);
    assert_eq!(
        rt.picture_state(&pic),
        PictureState::Loading,
        "dropped when it has not"
    );
    rt.update(|s, _| s.shown = true);
    assert!(rt.wait_for_pictures(WAIT));
    assert!(matches!(rt.picture_state(&pic), PictureState::Ready { .. }));
}

/// A picture shown small, and large in an overlay once it is opened.
struct Enlarged {
    picture: Picture,
    open: bool,
}

fn enlarged(s: &Enlarged, _cx: &Cx) -> El<Enlarged> {
    col()
        .child(image::<Enlarged>(&s.picture).key("small").size(16.0, 8.0))
        .children(s.open.then(|| {
            weft_core::overlay()
                .key("large")
                .child(image::<Enlarged>(&s.picture).size(256.0, 128.0))
        }))
}

#[test]
fn a_picture_enlarged_in_an_overlay_is_decoded_again_at_that_size() {
    let picture = Picture::from_bytes(encode_png(&RgbaImage {
        width: 256,
        height: 128,
        data: [90, 120, 60, 255].repeat(256 * 128),
        space: Default::default(),
    }));
    let state = Enlarged {
        picture,
        open: false,
    };
    let mut rt = Runtime::new(state, enlarged, (300.0, 300.0), 1.0, false);
    assert!(rt.wait_for_pictures(WAIT));
    rt.advance(1000.0);
    let widest = |rt: &mut Runtime<Enlarged>| {
        let mut all = images(rt);
        all.sort_by(|a, b| a.0.w.total_cmp(&b.0.w));
        let (rect, image) = all.pop().expect("a picture is drawn");
        (rect.w, image.width)
    };
    assert_eq!(widest(&mut rt), (16.0, 16), "small, it keeps few pixels");

    rt.update(|s, _| s.open = true);
    assert!(rt.wait_for_pictures(WAIT));
    rt.advance(1000.0);
    assert_eq!(widest(&mut rt), (256.0, 256), "enlarged, it has them all");
}
