#![no_main]

use libfuzzer_sys::fuzz_target;
use weft_core::Theme;
use weft_kit::{
    parse_css_color, parse_el_tree, parse_inline_style, parse_scoped_css, resolve_el_css,
};

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let theme = Theme::light();

    let sheet_opt = parse_scoped_css(&text).ok();
    let _ = parse_inline_style(&text);
    let _ = parse_css_color(&text, &theme);

    if let Ok(root) = parse_el_tree(&text) {
        let sheets: Vec<_> = sheet_opt.iter().collect();
        let _ = resolve_el_css(
            root.tag.as_str(),
            root.id.as_deref(),
            &root.classes,
            root.style.as_deref(),
            &sheets,
            &theme,
        );
    }

    if let Some((css_part, el_part)) = text.split_once('\0').or_else(|| text.split_once('\n')) {
        let sheet = parse_scoped_css(css_part).ok();
        if let Ok(root) = parse_el_tree(el_part) {
            let sheets: Vec<_> = sheet.iter().collect();
            let _ = resolve_el_css(
                root.tag.as_str(),
                root.id.as_deref(),
                &root.classes,
                root.style.as_deref(),
                &sheets,
                &theme,
            );
        }
    }
});
