//! The app's own icons: given by name, they stand in for the built-ins and add new names.
//! Its own test binary, as the icons given are for the whole process.

use weft_core::{Builtin, Icon, named_icon, provide_icons, provided_icon};

const DOT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="6" fill="black"/></svg>"#;

#[test]
fn given_icons_replace_built_ins_add_names_and_clear() {
    let built = Builtin::Close.icon();
    let mine = Icon::from_svg("my-close", DOT).unwrap();
    let logo = Icon::from_svg("brand", DOT).unwrap();
    let back = Icon::from_svg("my-back", DOT).unwrap();
    provide_icons([
        ("close".to_string(), mine),
        ("brand".to_string(), logo),
        ("arrow-left".to_string(), back),
    ]);

    assert_eq!(
        Builtin::Close.icon().name(),
        "my-close",
        "the built-in is replaced"
    );
    assert_eq!(Builtin::Menu.icon().name(), "menu", "the rest stay");
    let arrow = Builtin::ArrowLeft.icon();
    assert_eq!(arrow.name(), "my-back");
    assert!(
        arrow.mirrors(),
        "an icon in place of a pointing built-in turns in RTL"
    );
    assert!(
        !Builtin::Close.icon().mirrors(),
        "one in place of a built-in that does not point does not"
    );
    assert_eq!(
        named_icon("brand").map(|i| i.name().to_string()).as_deref(),
        Some("brand")
    );
    assert_eq!(
        named_icon("menu").map(|i| i.name().to_string()).as_deref(),
        Some("menu")
    );
    assert!(named_icon("nothing-by-this-name").is_none());

    provide_icons(Vec::new());
    assert!(provided_icon("brand").is_none());
    assert_eq!(
        Builtin::Close.icon().name(),
        built.name(),
        "an empty list goes back"
    );
}
