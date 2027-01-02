//! What the app says: the chat's words, and times.

use std::rc::Rc;

use weft::kit::{AgentChatWords, ContextWords, DiffLabels, ToolCallWords};

/// Every word the chat shows or tells tools.
pub fn chat() -> AgentChatWords {
    AgentChatWords {
        transcript: "Conversation".into(),
        composer: "Message".into(),
        placeholder: "Ask anything, or type / for commands".into(),
        send: "Send".into(),
        stop: "Stop".into(),
        stop_key: "esc".into(),
        queued: "Queued".into(),
        remove: "Remove".into(),
        suggestions: "Commands".into(),
        no_match: "No matching command".into(),
        attach: "Attach files".into(),
        allow_once: "Allow once".into(),
        always_allow: "Allow this tool in this chat".into(),
        deny: "Deny".into(),
        rest: "Show the rest".into(),
        retry: "Try again".into(),
        latest: "Jump to latest".into(),
        sessions: "Chats".into(),
        new_session: "New chat".into(),
        plan: "Plan".into(),
        user: "You said".into(),
        reply: "Answer".into(),
        replied: "Answer ready".into(),
        tool: ToolCallWords {
            waiting: "Waiting for you".into(),
            running: "Running".into(),
            done: "Done".into(),
            failed: "Failed".into(),
            cancelled: "Cancelled".into(),
            exit: "exit".into(),
            copy: "Copy output".into(),
            earlier: Rc::new(|n| match n {
                1 => "1 earlier line".into(),
                n => format!("{n} earlier lines"),
            }),
            diff: DiffLabels {
                added: "Added".into(),
                removed: "Removed".into(),
                unchanged: "Unchanged".into(),
                comment: Rc::new(|n| format!("{n} comments")),
                folded: Rc::new(|n| match n {
                    1 => "1 unchanged line".into(),
                    n => format!("{n} unchanged lines"),
                }),
            },
            ..ToolCallWords::default()
        },
        context: ContextWords::default(),
    }
}

/// How long something has run, to the second: `4s`, `1m 20s`.
pub fn lasted(seconds: f64) -> String {
    match seconds.max(0.0) as u64 {
        s if s < 60 => format!("{s}s"),
        s => format!("{}m {}s", s / 60, s % 60),
    }
}

/// How long something took: `0.4s`, then as `lasted`.
pub fn took(seconds: f64) -> String {
    if seconds < 10.0 {
        format!("{:.1}s", seconds.max(0.0))
    } else {
        lasted(seconds)
    }
}

/// How long ago something was, as short as it is said: `now`, `5m`, `2h`, `3d`.
pub fn ago(seconds: i64) -> String {
    match seconds {
        s if s < 60 => "now".into(),
        s if s < 3_600 => format!("{}m", s / 60),
        s if s < 86_400 => format!("{}h", s / 3_600),
        s => format!("{}d", s / 86_400),
    }
}

/// A conversation's title as it can be shown: the agent may put a picture of its own font before
/// it, which no other font has.
pub fn title(said: &str) -> String {
    let own = |c| matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..);
    said.split(|c: char| c.is_control() || c.is_whitespace() || own(c))
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A title for a conversation that has none yet: the start of its first message.
pub fn first_words(message: &str) -> String {
    let line = title(message.trim().lines().next().unwrap_or_default());
    match line.char_indices().nth(60) {
        Some((at, _)) => format!("{}…", line[..at].trim_end()),
        None => line,
    }
}

/// The seconds since 1970 of a time as the agent writes it (`2027-01-01T18:45:32.672Z`).
pub fn seconds(time: &str) -> Option<i64> {
    let (date, clock) = time.strip_suffix('Z')?.split_once('T')?;
    let numbers = |s: &str, by: char| -> Option<[i64; 3]> {
        let all: Option<Vec<i64>> = s.split(by).map(|n| n.parse().ok()).collect();
        all?.try_into().ok()
    };
    let [year, month, day] = numbers(date, '-')?;
    let [hour, minute, second] = numbers(clock.split('.').next()?, ':')?;
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=60).contains(&second)
    {
        return None;
    }
    // Years that begin in March have the day that is sometimes there at their end.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    Some((days - 719_468) * 86_400 + hour * 3_600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read() {
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds("2000-02-29T12:00:01.5Z"), Some(951_825_601));
        assert_eq!(seconds("2027-01-01T18:45:32.672Z"), Some(1_798_829_132));
        for bad in [
            "",
            "Z",
            "2027-01-01",
            "2027-13-01T00:00:00Z",
            "a-b-cT0:0:0Z",
            "2027-01-9223372036854775807T00:00:00Z",
            "2027-01-00T00:00:00Z",
            "2027-01-01T24:00:00Z",
            "2027-01-01T00:-1:00Z",
            "2027-01-01T00:00:9223372036854775807Z",
        ] {
            assert_eq!(seconds(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_title_is_plain_words() {
        assert_eq!(title("\u{f11e7} Fix:  the\ttest\n"), "Fix: the test");
        assert_eq!(title("\u{e0a0}main"), "main");
        assert_eq!(first_words("  Hi there\nmore"), "Hi there");
        assert_eq!(first_words(&"é".repeat(80)).chars().count(), 61);
    }

    #[test]
    fn times_are_short() {
        assert_eq!(lasted(59.9), "59s");
        assert_eq!(lasted(80.0), "1m 20s");
        assert_eq!(took(0.42), "0.4s");
        assert_eq!((ago(-5), ago(7_200)), ("now".into(), "2h".into()));
    }
}
