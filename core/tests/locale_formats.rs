//! How a few languages write numbers, dates and lists: each against what its speakers write.

use weft_core::{Date, Formats, ListKind};

fn f(tag: &str) -> Formats {
    let f = Formats::for_locale(tag);
    assert!(f.locale().is_some(), "{tag} has data");
    f
}

#[test]
fn numbers_are_grouped_and_pointed_as_each_language_does() {
    let n = |tag: &str, v: f64, d: usize| f(tag).number(v, d);
    assert_eq!(n("en-US", 1234567.891, 2), "1,234,567.89");
    assert_eq!(n("en-US", -1234.5, 1), "-1,234.5");
    assert_eq!(n("en-US", 999.0, 0), "999");
    assert_eq!(n("en-US", 1000.0, 0), "1,000");
    assert_eq!(n("de-DE", 1234567.891, 2), "1.234.567,89");
    assert_eq!(n("de-CH", 1234567.5, 1), "1’234’567.5");
    assert_eq!(n("fr-FR", 1234567.5, 1), "1\u{202f}234\u{202f}567,5");
    assert_eq!(n("ru-RU", 1234567.5, 1), "1\u{a0}234\u{a0}567,5");
    assert_eq!(n("vi-VN", 1234567.5, 1), "1.234.567,5");
    // Spanish and Polish do not group four digits; Spanish of Mexico counts as English does.
    assert_eq!(n("es-ES", 1234.0, 0), "1234");
    assert_eq!(n("es-ES", 12345.0, 0), "12.345");
    assert_eq!(n("es-MX", 1234.5, 1), "1,234.5");
    assert_eq!(n("pl-PL", 1234.0, 0), "1234");
    assert_eq!(n("pl-PL", 12345.0, 0), "12\u{a0}345");
    // India groups the last three, then twos.
    assert_eq!(n("en-IN", 12345678.0, 0), "1,23,45,678");
    assert_eq!(n("hi-IN", 1234.0, 0), "1,234");
    // Arabic writes its own digits and separators; the Gulf and the Maghreb vary.
    assert_eq!(n("ar-EG", 1234567.5, 1), "١٬٢٣٤٬٥٦٧٫٥");
    assert_eq!(n("ar-AE", 1234.5, 1), "1٬234٫5");
    assert_eq!(n("sv-SE", -5.0, 0), "\u{2212}5");
    // No sign on a negative zero, and a number that is not one is written as such.
    assert_eq!(n("en-US", -0.001, 1), "0.0");
    assert_eq!(n("en-US", f64::NAN, 1), "NaN");
    assert_eq!(n("en-US", f64::INFINITY, 1), "\u{221e}");
}

#[test]
fn a_percent_puts_its_sign_where_the_language_does() {
    assert_eq!(f("en-US").percent(0.256, 1), "25.6%");
    assert_eq!(f("de-DE").percent(0.5, 0), "50\u{a0}%");
    assert_eq!(f("fr-FR").percent(0.5, 0), "50\u{202f}%");
    assert_eq!(f("tr-TR").percent(0.5, 0), "%50");
    assert_eq!(f("ar-EG").percent(0.5, 0), "٥٠٪\u{61c}");
    assert_eq!(Formats::new().percent(0.5, 0), "50%");
}

#[test]
fn dates_are_in_the_order_and_with_the_month_names_of_the_language() {
    let d = Date::new(2026, 3, 9);
    assert_eq!(f("en-US").date(d), "3/9/2026");
    assert_eq!(f("en-GB").date(d), "09/03/2026");
    assert_eq!(f("de-DE").date(d), "9.3.2026");
    assert_eq!(f("ja-JP").date(d), "2026/3/9");
    assert_eq!(f("ko-KR").date(d), "2026. 3. 9.");
    assert_eq!(f("sv-SE").date(d), "2026-03-09");
    assert_eq!(f("fr-CA").date(d), "2026-03-09");
    assert_eq!(f("en-US").date_long(d), "March 9, 2026");
    assert_eq!(f("en-GB").date_long(d), "9 March 2026");
    assert_eq!(f("fr-FR").date_long(d), "9 mars 2026");
    assert_eq!(f("de-DE").date_long(d), "9. März 2026");
    assert_eq!(f("es-ES").date_long(d), "9 de marzo de 2026");
    assert_eq!(f("ru-RU").date_long(d), "9 марта 2026 г.");
    assert_eq!(f("vi-VN").date_long(d), "9 tháng 3, 2026");
    assert_eq!(f("ja-JP").date_long(d), "2026年3月9日");
    assert_eq!(f("tr-TR").date_long(d), "9 Mart 2026");
    // Thai counts years from the Buddhist era; Arabic writes its digits.
    assert_eq!(f("th-TH").date(d), "9/3/2569");
    assert_eq!(f("ar-EG").date_long(d), "٩ مارس ٢٠٢٦");
    assert_eq!(f("he-IL").date_long(d), "9 במרץ 2026");
    // A format with no language keeps the year-month-day of the toolkit.
    assert_eq!(Formats::new().date_long(d), "2026-03-09");
}

#[test]
fn lists_are_joined_as_each_language_joins_them() {
    let l = |tag: &str, items: &[&str], kind| f(tag).list(items, kind);
    let and = ListKind::And;
    let or = ListKind::Or;
    assert_eq!(l("en-US", &[], and), "");
    assert_eq!(l("en-US", &["a"], and), "a");
    assert_eq!(l("en-US", &["a", "b"], and), "a and b");
    assert_eq!(l("en-US", &["a", "b", "c"], and), "a, b, and c");
    assert_eq!(l("en-US", &["a", "b", "c", "d"], or), "a, b, c, or d");
    // British English leaves out the comma before the last.
    assert_eq!(l("en-GB", &["a", "b", "c"], and), "a, b and c");
    assert_eq!(l("de-DE", &["a", "b", "c"], and), "a, b und c");
    assert_eq!(l("fr-FR", &["a", "b", "c"], or), "a, b ou c");
    assert_eq!(l("vi-VN", &["táo", "lê", "cam"], and), "táo, lê và cam");
    assert_eq!(l("ja-JP", &["a", "b", "c"], and), "a、b、c");
    assert_eq!(l("ja-JP", &["a", "b"], or), "aまたはb");
    assert_eq!(l("zh-CN", &["a", "b", "c"], and), "a、b和c");
    assert_eq!(l("ar-EG", &["أ", "ب", "ج"], and), "أ، ب، وج");
    assert_eq!(l("ar-EG", &["أ", "ب"], and), "أ وب");
    assert_eq!(l("hi-IN", &["a", "b", "c"], and), "a, b, और c");
    // Spanish says e before the sound of i and u before the sound of o.
    assert_eq!(l("es-ES", &["Juan", "Isabel"], and), "Juan e Isabel");
    assert_eq!(
        l("es-ES", &["Juan", "Pedro", "Hilario"], and),
        "Juan, Pedro e Hilario"
    );
    assert_eq!(l("es-ES", &["Juan", "Hielo"], and), "Juan y Hielo");
    assert_eq!(l("es-ES", &["siete", "ocho"], or), "siete u ocho");
    assert_eq!(l("es-ES", &["uno", "dos"], or), "uno o dos");
    // With no language the list is English.
    assert_eq!(Formats::new().list(&["a", "b", "c"], and), "a, b, and c");
}

#[test]
fn a_hook_is_over_the_language() {
    let formats = Formats::for_locale("de-DE")
        .with_number(|v, _| format!("<{v}>"))
        .with_list(|items, _| items.join("|"));
    assert_eq!(formats.number(1.5, 1), "<1.5>");
    assert_eq!(formats.list(&["a", "b"], ListKind::And), "a|b");
    // What has no hook is still the language's.
    assert_eq!(formats.date_long(Date::new(2026, 3, 9)), "9. März 2026");
}

#[test]
fn the_first_preferred_language_with_data_is_the_one_followed() {
    assert_eq!(
        Formats::for_locales(&["sw-KE", "pt-BR", "en"])
            .locale()
            .as_deref(),
        Some("pt-BR")
    );
    assert_eq!(Formats::for_locales(&["sw"]).locale(), None);
    assert_eq!(Formats::for_locales::<&str>(&[]).locale(), None);
    assert_eq!(
        Formats::for_locale("iw-IL").locale().as_deref(),
        Some("he-IL")
    );
}
