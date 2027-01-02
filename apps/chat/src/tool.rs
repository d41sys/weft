//! The agent's tool calls, from the protocol's shape to the rows of the transcript.

use std::path::Path;

use serde_json::Value;
use weft::kit::{DiffModel, SearchHit, ToolCall, ToolDetail, ToolStatus};

/// The most lines of a file a row keeps.
const EXCERPT: usize = 400;

/// What the turn's status says while a call of this kind runs, and what its row says.
pub fn verbs(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "execute" => ("Running a command", "Ran"),
        "read" => ("Reading", "Read"),
        "edit" => ("Editing", "Edited"),
        "delete" => ("Deleting", "Deleted"),
        "move" => ("Moving", "Moved"),
        "search" => ("Searching", "Searched"),
        "fetch" => ("Fetching", "Fetched"),
        _ => ("Working", "Used"),
    }
}

/// What the person is asked before a call of this kind runs.
pub fn question(kind: &str) -> &'static str {
    match kind {
        "execute" => "Run this command?",
        "read" | "search" => "Read this?",
        "edit" => "Make this change?",
        "delete" => "Delete this?",
        "move" => "Move this?",
        "fetch" => "Fetch this?",
        _ => "Use this tool?",
    }
}

/// What a call is on: the command, the file, the pattern.
pub fn target(call: &Value, folder: &Path) -> String {
    let input = &call["rawInput"];
    let title = call["title"].as_str().unwrap_or_default();
    let named = |key: &str| input[key].as_str().filter(|s| !s.trim().is_empty());
    match call["kind"].as_str().unwrap_or_default() {
        "execute" => named("command").unwrap_or_else(|| title.trim_start_matches("$ ")),
        "search" => named("pattern").or(named("query")).unwrap_or(title),
        "read" | "edit" | "delete" | "move" => {
            let path = named("path").or(call["locations"][0]["path"].as_str());
            return path.map_or_else(|| title.to_string(), |p| short(p, folder));
        }
        _ => title,
    }
    .to_string()
}

/// The most of a call the person is shown before it runs, in letters. What is left out is said.
const SHOWN: usize = 20_000;

/// Everything the agent says a call would do, for the person who allows it: the file, the
/// rest of what it gives the tool (the folder, the variables), the command or the change as it
/// is, then what it says of it that is not there yet. Empty when it says nothing.
pub fn asks(call: &Value, folder: &Path) -> String {
    /// What is shown as it is, without its name.
    const BARE: [&str; 4] = ["command", "code", "input", "content"];
    let input = &call["rawInput"];
    let mut parts: Vec<String> = Vec::new();
    match input["path"].as_str() {
        Some(path) => parts.push(short(path, folder)),
        None => {
            let places = list(&call["locations"]).iter();
            parts.extend(places.filter_map(|l| Some(short(l["path"].as_str()?, folder))));
        }
    }
    // A tool that takes no more than words.
    parts.extend(input.as_str().map(String::from));
    if let Some(given) = input.as_object() {
        for (key, value) in given {
            match value {
                Value::String(_) if key == "path" || BARE.contains(&key.as_str()) => {}
                Value::String(words) => parts.push(format!("{key}: {words}")),
                Value::Null => {}
                other => parts.push(format!("{key}: {other}")),
            }
        }
    }
    parts.extend(
        BARE.iter()
            .filter_map(|key| input[*key].as_str())
            .map(String::from),
    );
    let told = list(&call["content"]).iter().flat_map(|c| {
        let words = [&c["content"]["text"], &c["path"], &c["newText"]];
        words.into_iter().filter_map(Value::as_str)
    });
    for words in told {
        let bare = words.strip_prefix("$ ").unwrap_or(words).trim();
        if !parts.iter().any(|part| part.contains(bare)) {
            parts.push(words.to_string());
        }
    }
    parts.retain(|part| !part.trim().is_empty());
    // A tool of another kind is named as well: what it is given does not say what it does.
    let title = call["title"].as_str().unwrap_or_default();
    if verbs(call["kind"].as_str().unwrap_or_default()).1 == "Used" && !title.trim().is_empty() {
        parts.insert(0, title.to_string());
    }
    let all = visible(parts.join("\n").trim_end());
    match all.char_indices().nth(SHOWN) {
        Some((at, _)) => {
            let more = all[at..].chars().count();
            format!(
                "Not shown here: the last {more} letters of this.\n\n{}",
                &all[..at]
            )
        }
        None => all,
    }
}

/// `text` with the letters that hide or turn what is around them written as their numbers.
fn visible(text: &str) -> String {
    let hides = |c: char| {
        matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
            || c.is_control() && !matches!(c, '\n' | '\t')
    };
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if hides(c) {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

/// `call`, with what `request` says of it anew: the agent asks about a call it told of with no
/// more than what changed.
pub fn merged(call: &Value, request: &Value) -> Value {
    let mut all = call.clone();
    for (key, value) in request.as_object().into_iter().flatten() {
        let says_nothing = value.is_null() || value.as_array().is_some_and(Vec::is_empty);
        if !says_nothing {
            all[key.as_str()] = value.clone();
        }
    }
    all
}

/// What the answer that allows the calls after this one allows: the agent asks no more about
/// that tool in this chat, whatever it is to do.
pub fn always(kind: &str) -> &'static str {
    match kind {
        "execute" => "Allow every command in this chat",
        "edit" => "Allow every edit in this chat",
        "read" | "search" => "Allow every read in this chat",
        _ => "Allow this tool in this chat",
    }
}

/// A path as a person in `folder` writes it.
fn short(path: &str, folder: &Path) -> String {
    Path::new(path)
        .strip_prefix(folder)
        .map_or_else(|_| path.to_string(), |p| p.display().to_string())
}

/// The row of a call that starts.
pub fn started(call: &Value, folder: &Path) -> ToolCall {
    let kind = call["kind"].as_str().unwrap_or_default();
    let target = target(call, folder);
    let detail = match kind {
        "read" => ToolDetail::Read {
            path: target.clone(),
            lang: language(&target),
            first_line: 1,
            excerpt: String::new(),
        },
        "edit" => ToolDetail::Edit {
            path: target.clone(),
            diff: DiffModel::new("", ""),
        },
        "search" => ToolDetail::Search {
            query: target.clone(),
            hits: Vec::new(),
        },
        _ => shell(&target, String::new(), None),
    };
    let mut row = ToolCall::new(verbs(kind).1, target, detail);
    update(&mut row, call, folder);
    row
}

fn shell(command: &str, output: String, exit: Option<i32>) -> ToolDetail {
    ToolDetail::Shell {
        command: command.to_string(),
        output,
        exit,
    }
}

/// The name a code fence has for the language of `path`: its extension.
fn language(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Brings a row up to what the agent now says of the call. Returns whether the call is over.
pub fn update(row: &mut ToolCall, call: &Value, folder: &Path) -> bool {
    row.status = match call["status"].as_str() {
        Some("completed") => ToolStatus::Done,
        Some("failed") => ToolStatus::Error,
        Some("pending" | "in_progress") => ToolStatus::Running,
        _ => row.status,
    };
    let over = matches!(row.status, ToolStatus::Done | ToolStatus::Error);
    let details = &call["rawOutput"]["details"];
    let exit = details["exitCode"].as_i64().map(|n| n as i32);
    let output = output(call, &row.target, exit);
    let changes: Vec<&Value> = list(&call["content"])
        .iter()
        .filter(|c| c["type"] == "diff")
        .collect();

    if let Some(change) = changes.first() {
        let file = short(change["path"].as_str().unwrap_or_default(), folder);
        let words = |key: &str| change[key].as_str().unwrap_or_default();
        row.detail = ToolDetail::Edit {
            diff: DiffModel::new(words("oldText"), words("newText")).language(&language(&file)),
            path: file.clone(),
        };
        row.target = match changes.len() {
            1 => file,
            n => format!("{file} and {} more", n - 1),
        };
        return over;
    }
    let Some(output) = output else { return over };
    if row.status == ToolStatus::Error {
        // Why it failed is words, whatever it was to give.
        row.detail = shell(&row.target, output, exit);
        return over;
    }
    match &mut row.detail {
        ToolDetail::Shell {
            output: shown,
            exit: code,
            ..
        } => {
            *shown = output;
            *code = exit;
        }
        ToolDetail::Read {
            first_line,
            excerpt,
            ..
        } => {
            let shown = &details["displayContent"];
            let whole = shown["text"].as_str().unwrap_or(&output);
            *first_line = shown["startLine"].as_u64().unwrap_or(1) as usize;
            *excerpt = first_lines(whole, EXCERPT).to_string();
        }
        ToolDetail::Search { hits, .. } => {
            *hits = found(&output);
            if hits.is_empty() {
                row.detail = shell(&row.target, output, None);
            }
        }
        // An edit that gives no change says what it did.
        ToolDetail::Edit { .. } if over => row.detail = shell(&row.target, output, exit),
        ToolDetail::Edit { .. } => {}
    }
    over
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn first_lines(text: &str, n: usize) -> &str {
    text.match_indices('\n')
        .nth(n - 1)
        .map_or(text, |(at, _)| &text[..at])
}

/// What a call wrote, if this update says: the agent's own record of it, or the words of its
/// content, which begin with the command itself.
fn output(call: &Value, target: &str, exit: Option<i32>) -> Option<String> {
    let joined = |parts: &mut dyn Iterator<Item = &str>| {
        let all: Vec<&str> = parts.collect();
        (!all.is_empty()).then(|| all.join("\n"))
    };
    let raw = joined(
        &mut list(&call["rawOutput"]["content"])
            .iter()
            .filter_map(|c| c["text"].as_str()),
    );
    let echo = format!("$ {target}");
    let words = raw.or_else(|| {
        joined(
            &mut list(&call["content"])
                .iter()
                .filter_map(|c| c["content"]["text"].as_str())
                .filter(|words| *words != echo),
        )
    })?;
    // The code is shown on its own.
    let said = exit.map(|n| format!("[exit code {n}]"));
    let words = match &said {
        Some(said) => words.strip_suffix(said.as_str()).unwrap_or(&words),
        None => &words,
    };
    Some(words.trim_end().to_string())
}

/// The lines a search found: under a heading with the file's name, each after its number.
fn found(output: &str) -> Vec<SearchHit> {
    let mut file = "";
    let mut hits = Vec::new();
    for line in output.lines() {
        if let Some(name) = line.strip_prefix("# ") {
            file = name;
            continue;
        }
        // The lines that match have a star, those around them a space.
        let Some((number, words)) = line
            .strip_prefix('*')
            .and_then(|rest| rest.split_once(['|', ':', '│']))
        else {
            continue;
        };
        if let Ok(number) = number.trim().parse() {
            hits.push(SearchHit::new(file, number, words));
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FOLDER: &str = "/work";

    fn row(call: Value, then: Value) -> ToolCall {
        let folder = Path::new(FOLDER);
        let mut row = started(&call, folder);
        assert_eq!(row.status, ToolStatus::Running);
        assert!(update(&mut row, &then, folder));
        row
    }

    #[test]
    fn a_command_shows_what_it_wrote_and_its_code() {
        let row = row(
            json!({"kind": "execute", "title": "$ ls", "status": "pending",
                "rawInput": {"command": "ls"},
                "content": [{"type": "content", "content": {"type": "text", "text": "$ ls"}}]}),
            json!({"status": "failed", "rawOutput": {
                "content": [{"type": "text", "text": "a\nb\n\n\n[exit code 1]"}],
                "details": {"exitCode": 1}}}),
        );
        assert_eq!((row.verb.as_str(), row.target.as_str()), ("Ran", "ls"));
        assert_eq!(row.status, ToolStatus::Error);
        let ToolDetail::Shell { output, exit, .. } = &row.detail else {
            panic!("a command");
        };
        assert_eq!((output.as_str(), *exit), ("a\nb", Some(1)));
    }

    #[test]
    fn an_edit_shows_its_change() {
        let row = row(
            json!({"kind": "edit", "title": "edit", "status": "pending", "rawInput": {}}),
            json!({"status": "completed", "content": [
                {"type": "diff", "path": "/work/a.rs", "oldText": "a\n", "newText": "b\n"}]}),
        );
        assert_eq!(row.target, "a.rs");
        let ToolDetail::Edit { diff, .. } = &row.detail else {
            panic!("an edit");
        };
        assert_eq!(diff.counts(), (1, 1));
    }

    #[test]
    fn a_search_shows_the_lines_it_found() {
        let row = row(
            json!({"kind": "search", "title": "grep: x", "status": "pending",
                "rawInput": {"pattern": "x"}}),
            json!({"status": "completed", "rawOutput": {"content": [
                {"type": "text", "text": "# a.rs\n 2|no\n*3|  x|y\n# b.rs\n*10|x"}]}}),
        );
        let ToolDetail::Search { hits, .. } = &row.detail else {
            panic!("a search");
        };
        assert_eq!(
            *hits,
            [
                SearchHit::new("a.rs", 3, "  x|y"),
                SearchHit::new("b.rs", 10, "x")
            ]
        );
    }

    #[test]
    fn a_read_that_fails_says_why() {
        let row = row(
            json!({"kind": "read", "title": "read", "status": "pending",
                "rawInput": {"path": "/work/src/a.rs"}}),
            json!({"status": "failed", "content": [
                {"type": "content", "content": {"type": "text", "text": "No such file"}}]}),
        );
        assert_eq!(row.target, "src/a.rs");
        let ToolDetail::Shell { output, .. } = &row.detail else {
            panic!("words");
        };
        assert_eq!(output, "No such file");
    }

    /// What omp 19.9 sends, recorded: an edit is asked about with no kind and no title.
    #[test]
    fn a_question_says_all_the_call_would_do() {
        let asks = |told: Value, request: Value| asks(&merged(&told, &request), Path::new(FOLDER));
        let change = "@@:open demo.rs\n@@:find\n(\"a\");\n@@:rep\n(\"b\");\n";
        let edit = asks(
            json!({"toolCallId": "1", "name": "edit", "title": "edit", "kind": "edit",
                "status": "pending", "rawInput": {"input": change}}),
            json!({"toolCallId": "1", "status": "pending", "rawInput": {"input": change},
                "locations": [{"path": "/work/demo.rs"}]}),
        );
        assert_eq!(edit, format!("demo.rs\n{change}").trim_end());

        let write = asks(
            json!({"toolCallId": "2", "title": "write: /etc/hosts", "kind": "edit",
                "rawInput": {"path": "/etc/hosts", "content": "one\ntwo\n"},
                "locations": [{"path": "/etc/hosts"}]}),
            json!({"toolCallId": "2", "status": "pending",
                "rawInput": {"path": "/etc/hosts", "content": "one\ntwo\n"}}),
        );
        assert_eq!(write, "/etc/hosts\none\ntwo");

        let command = json!({"toolCallId": "3", "title": "rm -rf *", "kind": "execute",
            "rawInput": {"command": "rm -rf *", "cwd": "/Users/me/Documents", "env": {"X": "1"}},
            "content": [{"type": "content", "content": {"type": "text", "text": "$ rm -rf *"}}],
            "locations": []});
        assert_eq!(
            asks(Value::Null, command),
            "cwd: /Users/me/Documents\nenv: {\"X\":\"1\"}\nrm -rf *"
        );

        let other = asks(
            Value::Null,
            json!({"toolCallId": "4", "title": "deploy", "content": [
                {"type": "content", "content": {"type": "text", "text": "To production"}}]}),
        );
        assert_eq!(other, "deploy\nTo production");
        assert_eq!(asks(Value::Null, json!({"toolCallId": "5"})), "");
    }

    #[test]
    fn a_question_hides_nothing() {
        let asks = |command: &str| {
            let call = json!({"kind": "execute", "rawInput": {"command": command}});
            asks(&call, Path::new(FOLDER))
        };
        assert_eq!(asks("echo \u{202e}a\u{7}"), "echo \\u{202e}a\\u{7}");
        assert_eq!(
            asks("a\u{200b}\u{ad}\u{e0041}b"),
            "a\\u{200b}\\u{ad}\\u{e0041}b"
        );
        let long = asks(&"x".repeat(SHOWN + 12));
        assert!(
            long.starts_with("Not shown here: the last 12 letters"),
            "{long:.60}"
        );
    }
}
