//! DocumentMeta: the window's title, file and badge follow the meta, and are sent only when they
//! change.

use std::path::PathBuf;

use weft::{AppRequest, Cx, El, Runtime, col};
use weft_kit::DocumentMeta;

#[derive(Default)]
struct Doc {
    meta: DocumentMeta,
    applied: DocumentMeta,
}

fn view(_: &Doc, _: &Cx) -> El<Doc> {
    col().size(200.0, 100.0)
}

fn sync(rt: &mut Runtime<Doc>, meta: DocumentMeta) {
    rt.update(|s, a| {
        s.meta = meta;
        s.meta.apply(&mut s.applied, a);
    });
}

#[test]
fn the_window_follows_the_meta_and_hears_only_changes() {
    let mut rt = Runtime::new(Doc::default(), view, (200.0, 100.0), 1.0, false);
    rt.frame();
    let report = DocumentMeta::new("Report.md")
        .file("/tmp/Report.md")
        .badge("3");
    sync(&mut rt, report.clone());
    assert_eq!(rt.title(), Some("Report.md"));
    assert_eq!(
        rt.window_options().represented_file,
        Some(PathBuf::from("/tmp/Report.md"))
    );
    assert!(!rt.window_options().edited);
    assert!(matches!(
        rt.take_app_requests().as_slice(),
        [AppRequest::Badge(Some(b))] if b == "3"
    ));

    // The same meta again sends nothing.
    sync(&mut rt, report.clone());
    assert!(rt.take_app_requests().is_empty());

    // An edit marks the file; the badge is taken off.
    sync(&mut rt, report.edited(true).badge(""));
    assert!(rt.window_options().edited);
    assert!(matches!(
        rt.take_app_requests().as_slice(),
        [AppRequest::Badge(None)]
    ));
    assert_eq!(rt.title(), Some("Report.md"));
}
