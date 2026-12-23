//! The codes a camera reads: the standards' worked examples, what is refused, and what the
//! components put on the screen. The symbols themselves are also read back by an independent
//! reader outside of this repository.

use accesskit::Role as AkRole;
use weft::{Color, ColorExt, Cx, El, Runtime, col};
use weft_gfx::{Cmd, Paint};
use weft_kit::{
    Barcode, BarcodeKind, BarcodeLabel, Bars, CodeError, DataMatrixShape, Ecc, Matrix, MatrixCode,
    MatrixKind, Pdf417, QrCode, aztec, barcode, code128_values, data_matrix, data_matrix_codewords,
    isbn13, issn13, micro_qr, micro_qr_codewords, msi_check, pdf417, pdf417_codewords, qr,
    qr_codewords, qr_format_bits,
};

/// The modules of a row of bars, `1` for dark.
fn modules(b: &Bars) -> String {
    let mut out = vec!['0'; b.width as usize];
    for bar in &b.bars {
        out[bar.x as usize..(bar.x + bar.width) as usize].fill('1');
    }
    out.into_iter().collect()
}

fn printed(b: &Bars) -> Vec<&str> {
    b.texts.iter().map(|t| t.text.as_str()).collect()
}

#[test]
fn qr_matches_the_standard_examples() {
    // ISO/IEC 18004, Annex I: "01234567" as 1-M.
    let (data, check) = qr_codewords("01234567", Ecc::M).unwrap();
    assert_eq!(
        data,
        [
            0x10, 0x20, 0x0c, 0x56, 0x61, 0x80, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11,
            0xec, 0x11
        ]
    );
    assert_eq!(
        check,
        [0xa5, 0x24, 0xd4, 0xc1, 0xed, 0x36, 0xc7, 0x87, 0x2c, 0x55]
    );
    // The same annex for Micro QR: "01234567" as M2-L.
    let (data, check) = micro_qr_codewords("01234567", Ecc::L).unwrap();
    assert_eq!(data, [0x40, 0x18, 0xac, 0xc3, 0x00]);
    assert_eq!(check, [0x86, 0x0d, 0x22, 0xae, 0x30]);
    // Table C.1: format information of level M with mask 5, and of level L with mask 4.
    assert_eq!(qr_format_bits(Ecc::M, 5), 0b100_0000_1100_1110);
    assert_eq!(qr_format_bits(Ecc::L, 4), 0b110_0110_0010_1111);
}

#[test]
fn data_matrix_matches_the_standard_example() {
    // ISO/IEC 16022, Annex O: "123456" in 10 by 10.
    let (data, check) = data_matrix_codewords("123456", DataMatrixShape::Square).unwrap();
    assert_eq!(data, [142, 164, 186]);
    assert_eq!(check, [114, 25, 5, 88, 102]);
}

#[test]
fn pdf417_text_and_descriptor() {
    // ISO/IEC 15438: the text compaction of "PDF417".
    let (data, check) = pdf417_codewords("PDF417", Pdf417::default()).unwrap();
    assert_eq!(&data[1..5], [453, 178, 121, 239]);
    assert_eq!(usize::from(data[0]), data.len());
    assert_eq!(check.len(), 8);
    // Capitals after small letters latch through Mixed: ll a b, ml al C D, pad.
    let (data, _) = pdf417_codewords("abCD", Pdf417::default()).unwrap();
    assert_eq!(&data[1..5], [810, 58, 842, 119]);
}

#[test]
fn code128_check_characters() {
    // Start B, P J J, to set C for none of it: the check is the weighted sum modulo 103.
    let v = code128_values("PJJ123C").unwrap();
    assert_eq!(v[0], 104);
    let sum: usize = v[..v.len() - 2]
        .iter()
        .enumerate()
        .map(|(i, &x)| i.max(1) * usize::from(x))
        .sum();
    assert_eq!(usize::from(v[v.len() - 2]), sum % 103);
    // Six digits go two to a character in set C.
    assert_eq!(
        code128_values("123456").unwrap(),
        [105, 12, 34, 56, 44, 106]
    );
}

#[test]
fn trade_numbers_take_and_verify_their_check_digit() {
    let b = barcode("400638133393", BarcodeKind::Ean13, None).unwrap();
    assert_eq!(printed(&b), ["4", "006381", "333931"]);
    assert_eq!(b.width, 95);
    let m = modules(&b);
    assert!(m.starts_with("101") && m.ends_with("101") && &m[45..50] == "01010");
    assert_eq!(
        barcode("4006381333932", BarcodeKind::Ean13, None),
        Err(CodeError::CheckDigit)
    );
    let b = barcode("03600029145", BarcodeKind::UpcA, None).unwrap();
    assert_eq!(printed(&b), ["0", "36000", "29145", "2"]);
    let b = barcode("425261", BarcodeKind::UpcE, None).unwrap();
    assert_eq!(printed(&b), ["0", "425261", "4"]);
    assert_eq!(b.width, 51);
    let b = barcode("9638507", BarcodeKind::Ean8, None).unwrap();
    assert_eq!(printed(&b), ["9638", "5074"]);
    let with = barcode("400638133393", BarcodeKind::Ean13, Some("52495")).unwrap();
    assert_eq!(with.width, 95 + 9 + 47);
    assert_eq!(printed(&with).last(), Some(&"52495"));
}

#[test]
fn book_and_serial_numbers() {
    assert_eq!(isbn13("978-3-16-148410-0").unwrap(), "9783161484100");
    assert_eq!(isbn13("0-306-40615-2").unwrap(), "9780306406157");
    assert_eq!(isbn13("0-306-40615-3"), Err(CodeError::CheckDigit));
    assert_eq!(issn13("0317-8471", "00").unwrap(), "9770317847001");
    assert_eq!(msi_check("1234567"), Ok(4));
}

#[test]
fn narrow_and_wide_codes() {
    // Code 93 of "TEST93" has the check characters "+" and "6": start, six, two, stop, bar.
    let b = barcode("TEST93", BarcodeKind::Code93, None).unwrap();
    assert_eq!(b.width, 9 * 10 + 1);
    let m = modules(&b);
    assert_eq!(&m[9 * 7..9 * 9], "101110110100100010");
}

#[test]
fn what_cannot_be_encoded_says_why() {
    use BarcodeKind::*;
    let err = |v: &str, k| barcode(v, k, None).unwrap_err();
    assert_eq!(err("abc", Code39), CodeError::Character { at: 0, ch: 'a' });
    assert_eq!(err("AB*", Code39), CodeError::Character { at: 2, ch: '*' });
    assert_eq!(err("é", Code128), CodeError::Character { at: 0, ch: 'é' });
    assert_eq!(err("123", Itf), CodeError::Length);
    assert_eq!(err("2", Pharmacode), CodeError::Length);
    assert_eq!(err("", Code128), CodeError::Length);
    assert_eq!(err("(01)09506000134353", Gs1128), CodeError::CheckDigit);
    assert_eq!(err("(01)123", Gs1128), CodeError::Length);
    assert_eq!(err(&"9".repeat(100_000), Code128), CodeError::TooLong);
    assert_eq!(barcode("1234", Code128, Some("12")), Err(CodeError::Length));
    let huge = "x".repeat(100_000);
    assert_eq!(qr(&huge, Ecc::L), Err(CodeError::TooLong));
    assert_eq!(micro_qr(&huge, Ecc::L), Err(CodeError::TooLong));
    assert_eq!(micro_qr("1", Ecc::H), Err(CodeError::TooLong));
    assert_eq!(
        data_matrix(&huge, DataMatrixShape::Square),
        Err(CodeError::TooLong)
    );
    assert_eq!(aztec(&huge), Err(CodeError::TooLong));
    assert_eq!(pdf417(&huge, Pdf417::default()), Err(CodeError::TooLong));
    let narrow = Pdf417 {
        columns: Some(1),
        rows: Some(3),
        level: Some(8),
    };
    assert_eq!(pdf417("abc", narrow), Err(CodeError::TooLong));
    for empty in [
        micro_qr("", Ecc::L),
        data_matrix("", DataMatrixShape::Square),
        aztec(""),
        pdf417("", Pdf417::default()),
    ] {
        assert_eq!(empty, Err(CodeError::Length));
    }
}

#[test]
fn every_size_encodes_up_to_its_limit() {
    // The documented capacities of the largest symbols, and one more than each.
    type Encode = fn(&str) -> Result<Matrix, CodeError>;
    let cases: [(Encode, &str, usize, usize); 6] = [
        (|v| qr(v, Ecc::L), "1", 7089, 177),
        (|v| qr(v, Ecc::H), "a", 1273, 177),
        (|v| micro_qr(v, Ecc::L), "1", 35, 17),
        (|v| data_matrix(v, DataMatrixShape::Square), "1", 3116, 144),
        (|v| data_matrix(v, DataMatrixShape::Rectangle), "1", 98, 48),
        (aztec, "1", 3832, 151),
    ];
    for (encode, ch, most, width) in cases {
        assert_eq!(
            encode(&ch.repeat(most)).map(|m| m.width()),
            Ok(width),
            "{most}"
        );
        assert_eq!(
            encode(&ch.repeat(most + 1)),
            Err(CodeError::TooLong),
            "{most}"
        );
    }
    let all = Pdf417 {
        level: Some(0),
        ..Pdf417::default()
    };
    assert!(pdf417(&"1".repeat(2710), all).is_ok());
    assert!(pdf417(&"1".repeat(2711), all).is_err());
    // Every version of QR, by way of a value that just needs it.
    let mut sizes = std::collections::BTreeSet::new();
    for n in (1..2900).step_by(7) {
        sizes.insert(qr(&"a".repeat(n), Ecc::L).unwrap().width());
    }
    assert!(sizes.len() >= 38);
}

/// The system's reader has no Pharmacode and reports no add-on, so these two are held to the
/// published definitions.
#[test]
fn add_ons_and_pharmacode_match_their_reference_vectors() {
    let addon = |digits: &str| {
        let b = barcode("400638133393", BarcodeKind::Ean13, Some(digits)).unwrap();
        modules(&b)[95 + 9..].to_string()
    };
    // The five digits of a price of 24.95 in US dollars: parity set G L G L L.
    assert_eq!(
        addon("52495"),
        "10110111001010010011010011101010001011010110001"
    );
    // Two digits, 12 (both L) and 53 (L then G, as 53 leaves 1 over four).
    assert_eq!(addon("12"), "10110011001010010011");
    assert_eq!(addon("53"), "10110110001010100001");
    // Pharmacode runs from two narrow bars (3) to sixteen wide ones (131070).
    let pharma = |v: &str| modules(&barcode(v, BarcodeKind::Pharmacode, None).unwrap());
    assert_eq!(pharma("3"), "1001");
    assert_eq!(pharma("131070"), ["111"; 16].join("00"));
}

struct Ui;

fn view(_: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .gap(8.0)
        .child(
            QrCode::new("qr", "Ticket code", "TICKET-4821")
                .caption("4821")
                .build(cx),
        )
        .child(
            QrCode::new("pale", "Pale code", "x")
                .colors(Color::hex(0xdddddd), Color::WHITE)
                .build(cx),
        )
        .child(
            QrCode::new("bad", "Too much", "x".repeat(4000))
                .fallback(|e| weft::text(format!("{e:?}")).key("why"))
                .build(cx),
        )
        .child(
            MatrixCode::new("dm", "Part code", "PART-1")
                .kind(MatrixKind::DataMatrix(DataMatrixShape::Rectangle))
                .build(cx),
        )
        .child(
            Barcode::new("ean", "Product code", "400638133393")
                .kind(BarcodeKind::Ean13)
                .build(cx),
        )
        .child(
            BarcodeLabel::new(
                "label",
                "Oat biscuits",
                "2.40",
                Barcode::new("sku", "Stock code", "SKU-77"),
            )
            .build(cx),
        )
}

#[test]
fn components_are_named_images_with_a_refusal_slot() {
    let mut rt = Runtime::new(Ui, view, (800.0, 900.0), 1.0, false);
    let update = rt.a11y_tree_update();
    for name in ["Ticket code", "Part code", "Product code", "Stock code"] {
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, n)| n.role() == AkRole::Image && n.label() == Some(name)),
            "{name} is not a named image"
        );
    }
    let tree = rt.tree().to_string();
    assert!(tree.contains("TooLong"));
    assert!(tree.contains("006381"));
    assert!(tree.contains("4821"));
    // The pale colours were refused: every code is filled in black.
    let inks: Vec<Color> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Path { fill: Some(f), .. } => match f.paint {
                Paint::Solid(c) => Some(c),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert!(inks.len() >= 5, "{inks:?}");
    assert!(inks.iter().all(|&c| c == Color::BLACK), "{inks:?}");
}
