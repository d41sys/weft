//! Captions from a WebVTT file: the cues, each with the seconds it shows from and to, and its
//! words. A cue's tags (`<b>`, `<c.yellow>`, `<00:01.000>`) are dropped and the character
//! references of the format (`&amp;`, `&lt;`, `&gt;`, `&nbsp;`) are read; styling, positions and
//! regions are not.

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
    let source = source.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut cues = Vec::new();
    for block in source.split("\n\n") {
        let mut lines = block.lines().skip_while(|l| l.trim().is_empty());
        let Some(mut first) = lines.next() else {
            continue;
        };
        // An identifier may come before the timing line.
        if !first.contains("-->") {
            match lines.next() {
                Some(next) => first = next,
                None => continue,
            }
        }
        let Some((from, rest)) = first.split_once("-->") else {
            continue;
        };
        let to = rest.split_whitespace().next().unwrap_or("");
        let (Some(from), Some(to)) = (time(from.trim()), time(to)) else {
            continue;
        };
        let text = lines.collect::<Vec<_>>().join("\n");
        let text = clean(&text);
        if !text.is_empty() && to > from {
            cues.push(Cue { from, to, text });
        }
    }
    cues
}

/// `hh:mm:ss.mmm` or `mm:ss.mmm`, in seconds.
fn time(s: &str) -> Option<f64> {
    let (clock, millis) = s.split_once('.').or_else(|| s.split_once(','))?;
    if millis.is_empty() || !millis.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parts: Vec<&str> = clock.split(':').collect();
    let (h, m, sec) = match parts.as_slice() {
        [m, s] => ("0", *m, *s),
        [h, m, s] => (*h, *m, *s),
        _ => return None,
    };
    let n = |s: &str| s.parse::<u32>().ok();
    let frac = format!("0.{millis}").parse::<f64>().ok()?;
    Some(f64::from(n(h)?) * 3600.0 + f64::from(n(m)?) * 60.0 + f64::from(n(sec)?) + frac)
}

/// The words of a cue: tags dropped, references read.
fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            _ => out.push(c),
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", "\u{a0}")
        .replace("&amp;", "&")
        .trim()
        .to_string()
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
}
