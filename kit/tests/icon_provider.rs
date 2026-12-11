//! IconProvider: the app's icons replace built-ins by name and add new ones. Its own binary,
//! as the icons it installs are for the whole process.

use weft::{Builtin, Icon};
use weft_kit::IconProvider;

const DOT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="6" fill="black"/></svg>"#;

#[test]
fn an_installed_provider_replaces_and_adds_icons_and_an_empty_one_goes_back() {
    IconProvider::new()
        .replace(
            Builtin::Search,
            Icon::from_svg("brand-search", DOT).unwrap(),
        )
        .icon("logo", Icon::from_svg("logo", DOT).unwrap())
        .install();
    assert_eq!(Builtin::Search.icon().name(), "brand-search");
    assert_eq!(
        IconProvider::get("search").map(|i| i.name().to_string()),
        Some("brand-search".to_string())
    );
    assert!(IconProvider::get("logo").is_some());
    assert!(
        IconProvider::get("home").is_some(),
        "built-ins are still found"
    );

    IconProvider::new().install();
    assert_eq!(Builtin::Search.icon().name(), "search");
    assert!(IconProvider::get("logo").is_none());
}
