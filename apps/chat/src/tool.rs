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
}
