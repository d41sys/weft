//! Captions from a WebVTT file: the cues, each with the seconds it shows from and to, and its
//! words. A cue's tags (`<b>`, `<c.yellow>`, `<00:01.000>`) are dropped and the character
//! references of the format (`&amp;`, `&lt;`, `&gt;`, `&nbsp;`, `&lrm;`, `&rlm;`) are read;
//! styling, positions and regions are not.

/// One caption.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cue {
    pub from: f64,
    pub to: f64,
    pub text: String,
}

/// The cues of `source`, in the order of the file. A line that is not a cue is skipped: a
/// caption file with a damaged cue still shows the rest.
pub(crate) fn parse(source: &str) -> Vec<Cue> {
    let source = source
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut cues = Vec::new();
    let mut block = Vec::new();
    for line in source.split('\n') {
        if line.trim().is_empty() {
            if let Some(cue) = parse_block(&block) {
                cues.push(cue);
            }
            block.clear();
        } else {
            block.push(line);
        }
    }
    if let Some(cue) = parse_block(&block) {
        cues.push(cue);
    }
    cues
}

/// True when `first` starts a `WEBVTT` header, `NOTE`, `STYLE`, or `REGION` block (W3C WebVTT
/// §4.1), which must be skipped even when later lines contain `-->`.
fn is_non_cue_block(first: &str) -> bool {
    let trimmed = first.trim();
    trimmed == "WEBVTT"
        || trimmed.starts_with("WEBVTT ")
        || trimmed.starts_with("WEBVTT\t")
        || trimmed == "NOTE"
        || trimmed.starts_with("NOTE ")
        || trimmed.starts_with("NOTE\t")
        || trimmed == "STYLE"
        || trimmed == "REGION"
}

fn parse_block(lines: &[&str]) -> Option<Cue> {
    let (&first, mut rest) = lines.split_first()?;
    if is_non_cue_block(first) {
        return None;
    }
    // An identifier may come before the timing line.
    let timing = if first.contains("-->") {
        first
    } else {
        let (&next, tail) = rest.split_first()?;
        rest = tail;
        next
    };
    let (from, after_arrow) = timing.split_once("-->")?;
    let to = after_arrow.split_whitespace().next().unwrap_or("");
    let (from, to) = (time(from.trim())?, time(to)?);
    let text = clean(&rest.join("\n"));
    (!text.is_empty() && to > from).then_some(Cue { from, to, text })
}

/// `hh:mm:ss.mmm` or `mm:ss.mmm`, in seconds (W3C WebVTT §6.1, plus `,` SRT fallback).
fn time(s: &str) -> Option<f64> {
    let (clock, millis) = s.split_once('.').or_else(|| s.split_once(','))?;
    if millis.is_empty() || !millis.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parts: Vec<&str> = clock.split(':').collect();
    let (has_hours, h_str, m_str, sec_str) = match parts.as_slice() {
        [m, sec] => (false, "0", *m, *sec),
        [h, m, sec] => (true, *h, *m, *sec),
        _ => return None,
    };
    let parse_digits = |part: &str| -> Option<u32> {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse::<u32>().ok()
    };
    let h = parse_digits(h_str)?;
    let m = parse_digits(m_str)?;
    let sec = parse_digits(sec_str)?;
    if sec >= 60 || (has_hours && m >= 60) {
        return None;
    }
    let frac = format!("0.{millis}").parse::<f64>().ok()?;
    if !frac.is_finite() {
        return None;
    }
    let total = f64::from(h) * 3600.0 + f64::from(m) * 60.0 + f64::from(sec) + frac;
    total.is_finite().then_some(total)
}

/// The words of a cue: tags dropped, W3C WebVTT §6.2 character references decoded in one pass.
fn clean(s: &str) -> String {
    let mut stripped = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            _ => stripped.push(c),
        }
    }
    let mut out = String::with_capacity(stripped.len());
    let mut rest = stripped.as_str();
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        let (replacement, len) = if after.starts_with("&lt;") {
            ("<", 4)
        } else if after.starts_with("&gt;") {
            (">", 4)
        } else if after.starts_with("&nbsp;") {
            ("\u{a0}", 6)
        } else if after.starts_with("&lrm;") {
            ("\u{200E}", 5)
        } else if after.starts_with("&rlm;") {
            ("\u{200F}", 5)
        } else if after.starts_with("&amp;") {
            ("&", 5)
        } else {
            ("&", 1)
        };
        out.push_str(replacement);
        rest = &after[len..];
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// The words to show at `position`: the cue that covers it, or `None` between cues. A cue
/// shows from its start up to, not including, its end.
pub(crate) fn at(cues: &[Cue], position: f64) -> Option<&str> {
    cues.iter()
        .find(|c| c.from <= position && position < c.to)
        .map(|c| c.text.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "\u{feff}WEBVTT\n\nNOTE a comment\n\n1\n00:00:01.000 --> 00:00:02.500 align:start\nHello <b>there</b>\nsecond &amp; last line\n\n00:03.000 --> 00:04.000\nShort form\n\n00:05.000 --> 00:04.000\nends before it starts\n\nnot a cue\n";

    #[test]
    fn cues_are_read_with_their_times_and_words() {
        let cues = parse(FILE);
        assert_eq!(
            cues,
            [
                Cue {
                    from: 1.0,
                    to: 2.5,
                    text: "Hello there\nsecond & last line".into()
                },
                Cue {
                    from: 3.0,
                    to: 4.0,
                    text: "Short form".into()
                },
            ]
        );
    }

    #[test]
    fn a_cue_shows_from_its_start_to_just_before_its_end() {
        let cues = parse(FILE);
        assert_eq!(at(&cues, 0.99), None);
        assert_eq!(at(&cues, 1.0), Some("Hello there\nsecond & last line"));
        assert_eq!(at(&cues, 2.49), Some("Hello there\nsecond & last line"));
        assert_eq!(at(&cues, 2.5), None);
        assert_eq!(at(&cues, 3.5), Some("Short form"));
    }

    #[test]
    fn hours_and_crlf_are_read() {
        let cues = parse("WEBVTT\r\n\r\n01:02:03.004 --> 01:02:04.000\r\nlate\r\n");
        assert_eq!(cues.len(), 1);
        assert!((cues[0].from - 3723.004).abs() < 1e-9);
    }

    #[test]
    fn skips_note_style_region_and_webvtt_blocks_containing_arrow() {
        let src = "\
WEBVTT
00:00:00.050 --> 00:00:00.100
not a cue in bare webvtt header

WEBVTT - header
00:00:00.100 --> 00:00:00.200
not a cue in webvtt header

WEBVTT\twith tab
00:00:00.200 --> 00:00:00.300
still header

NOTE
00:00:01.000 --> 00:00:02.000
commented out cue

NOTE inline comment
00:00:02.000 --> 00:00:03.000
commented out cue with text

NOTE\ttabbed comment
00:00:03.000 --> 00:00:04.000
commented out cue with tab

STYLE  
00:00:04.000 --> 00:00:05.000
::cue { color: yellow; }

REGION\t
00:00:05.000 --> 00:00:06.000
id:r1

NOTEBOOK
00:00:06.000 --> 00:00:07.000
valid cue with identifier starting like NOTE
";
        let cues = parse(src);
        assert_eq!(
            cues,
            [Cue {
                from: 6.0,
                to: 7.0,
                text: "valid cue with identifier starting like NOTE".into(),
            }]
        );
    }

    #[test]
    fn splits_blocks_on_whitespace_blank_lines_and_bare_cr() {
        let expected = [
            Cue {
                from: 1.0,
                to: 2.0,
                text: "first".into(),
            },
            Cue {
                from: 3.0,
                to: 4.0,
                text: "second".into(),
            },
        ];

        let ws_after_header = "WEBVTT\n  \n00:00:01.000 --> 00:00:02.000\nfirst\n \t \n00:00:03.000 --> 00:00:04.000\nsecond\n";
        assert_eq!(parse(ws_after_header), expected);

        let ws_between_cues = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nfirst\n  \n00:00:03.000 --> 00:00:04.000\nsecond\n";
        assert_eq!(parse(ws_between_cues), expected);

        let cr_only = "WEBVTT\r\r00:00:01.000 --> 00:00:02.000\rfirst\r\r00:00:03.000 --> 00:00:04.000\rsecond\r";
        assert_eq!(parse(cr_only), expected);
    }

    #[test]
    fn rejects_out_of_range_clocks_and_keeps_valid_formats() {
        assert_eq!(time("00:99:00.000"), None);
        assert_eq!(time("00:00:60.000"), None);
        assert_eq!(time("01:60:00.000"), None);
        assert_eq!(time("00:60.000"), None);
        assert_eq!(time("00:99:99.000"), None);
        assert_eq!(time("+00:01.000"), None);
        assert_eq!(time("-00:01.000"), None);
        assert_eq!(time("00:00:59.999"), Some(59.999));
        assert_eq!(time("00:59:59.500"), Some(3599.5));
        assert_eq!(time("75:30.000"), Some(4530.0));
        assert_eq!(time("00:01,250"), Some(1.25));
        assert_eq!(time("01:02:03,500"), Some(3723.5));

        let cues = parse(
            "WEBVTT\n\n00:99:00.000 --> 00:99:01.000\nbad\n\n00:00:01.000 --> 00:00:02.000\ngood\n",
        );
        assert_eq!(
            cues,
            [Cue {
                from: 1.0,
                to: 2.0,
                text: "good".into(),
            }]
        );
    }

    #[test]
    fn decodes_bidi_entities_without_double_unescaping() {
        assert_eq!(clean("&lrm;Hello&rlm;"), "\u{200E}Hello\u{200F}");
        assert_eq!(clean("&amp;lrm;"), "&lrm;");
        assert_eq!(clean("&amp;rlm;"), "&rlm;");
        assert_eq!(clean("&amp;lt;b&amp;gt;"), "&lt;b&gt;");
        assert_eq!(clean("&amp;amp;"), "&amp;");
        assert_eq!(clean("&lt;b&gt;"), "<b>");
        assert_eq!(clean("a&nbsp;b &amp; c"), "a\u{a0}b & c");
        assert_eq!(clean("a & b &&lt;"), "a & b &<");
    }

    #[test]
    fn at_returns_none_for_nan() {
        let cues = parse(FILE);
        assert_eq!(at(&cues, f64::NAN), None);
        assert_eq!(at(&cues, f64::INFINITY), None);
        assert_eq!(at(&cues, f64::NEG_INFINITY), None);
    }
}
