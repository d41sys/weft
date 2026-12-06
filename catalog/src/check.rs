//! What a check of a folder of catalogs against the code that reads them says.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::scan::{literals, looks_like_key};
use crate::{Catalog, ENGINE_ENGLISH, Message, Plural, plural_forms};

/// What is wrong with one key, or one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The file cannot be read or is not a catalog.
    Invalid(String),
    /// The language every other is checked against has no file.
    NoBase(String),
    /// The key is in the first language and not in this one.
    MissingKey,
    /// The key is in this language and not in the first.
    ExtraKey,
    /// The key is in the first language and nothing in the source says it.
    UnusedKey,
    /// The source says the key (as the first thing given to `.text(`, `.plural(`, `.format(` or
    /// `.message(`) and the first language has no such key.
    UndefinedKey {
        /// Source file referencing the key.
        file: String,
        /// 1-based line number in `file`.
        line: usize,
    },
    /// The `{name}`s of the text are not those of the first language's.
    Placeholders {
        /// Placeholder names present in the base language.
        expected: Vec<String>,
        /// Placeholder names found in this language.
        found: Vec<String>,
    },
    /// A `{` or `}` that is not a name or a doubled brace.
    BadBraces(String),
    /// A count in one language and a plain text in the other.
    Shape {
        /// `true` if the base language has plural forms and this language has plain text.
        expected_forms: bool,
    },
    /// The language has a form (`few`, ...) for a count and the text has none.
    MissingForm(Plural),
}

/// One thing that is wrong, in a file and, usually, a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Path to the catalog file or directory where the problem occurred.
    pub file: String,
    /// Message key associated with the problem, if any.
    pub key: Option<String>,
    /// Specific kind of problem detected.
    pub kind: Kind,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file)?;
        if let Kind::UndefinedKey { file, line } = &self.kind {
            // The place is in the source, not in a catalog.
            return write!(
                f,
                ": \"{}\" is said at {file}:{line} and is not in it",
                self.key.as_deref().unwrap_or("")
            );
        }
        if let Some(k) = &self.key {
            write!(f, ": \"{k}\"")?;
        }
        f.write_str(": ")?;
        match &self.kind {
            Kind::Invalid(why) => write!(f, "{why}"),
            Kind::NoBase(lang) => write!(
                f,
                "there is no file for {lang}, the language the others are checked against"
            ),
            Kind::MissingKey => {
                f.write_str("is missing (the first language or the toolkit has it)")
            }
            Kind::ExtraKey => f.write_str("is not in the first language's file"),
            Kind::UnusedKey => f.write_str(
                "is never said by the source (remove it, or name it with `Check::keep`)",
            ),
            Kind::UndefinedKey { .. } => unreachable!("written above"),
            Kind::Placeholders { expected, found } => write!(
                f,
                "has the names {{{}}} where the first language has {{{}}}",
                found.join(", "),
                expected.join(", ")
            ),
            Kind::BadBraces(why) => f.write_str(why),
            Kind::Shape {
                expected_forms: true,
            } => f.write_str("is a text; the first language has forms for a count"),
            Kind::Shape {
                expected_forms: false,
            } => f.write_str("has forms for a count; the first language has a text"),
            Kind::MissingForm(p) => {
                write!(f, "has no \"{}\" form, which its language needs", p.name())
            }
        }
    }
}

/// Every problem a check found.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Report {
    /// All problems found during the check.
    pub problems: Vec<Problem>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for p in &self.problems {
            writeln!(f, "{p}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Report {}

/// The catalogs of a check that found nothing wrong.
#[derive(Clone, Debug)]
pub struct Checked {
    /// Parsed catalogs that passed validation.
    pub catalogs: Vec<Catalog>,
    /// The file each catalog was read from.
    pub files: Vec<PathBuf>,
}

/// A check of a folder of catalogs, and of the source that says its keys.
#[derive(Clone, Debug)]
pub struct Check {
    dir: PathBuf,
    sources: Vec<PathBuf>,
    base: String,
    engine: bool,
    keep: Vec<String>,
}

impl Check {
    /// A check of the `*.json` files in `dir`, one for each language.
    pub fn new(dir: impl Into<PathBuf>) -> Check {
        Check {
            dir: dir.into(),
            sources: Vec::new(),
            base: "en".to_string(),
            engine: true,
            keep: Vec::new(),
        }
    }

    /// A folder whose `.rs` files (and those below it) say the keys. With none, keys are not
    /// checked against the code.
    pub fn source(mut self, dir: impl Into<PathBuf>) -> Check {
        self.sources.push(dir.into());
        self
    }

    /// The language the words are first written in and the others are checked against (`en`
    /// unless said).
    pub fn base_language(mut self, language: &str) -> Check {
        self.base = language.to_string();
        self
    }

    /// The words of the toolkit (`ENGINE_ENGLISH`) are not asked of the languages: an app that
    /// has no more than English has no need of them.
    pub fn without_engine_words(mut self) -> Check {
        self.engine = false;
        self
    }

    /// Keys that start with `prefix` are not reported unused: a key put together when it is said
    /// (`format!("day.{n}")`) is not a literal in the source.
    pub fn keep(mut self, prefix: &str) -> Check {
        self.keep.push(prefix.to_string());
        self
    }

    /// Reads the files and the source and says what does not match.
    pub fn run(&self) -> Result<Checked, Report> {
        let mut problems = Vec::new();
        let mut catalogs = Vec::new();
        let mut files = Vec::new();
        let names = |p: &Path| p.display().to_string().replace('\\', "/");

        let mut paths: Vec<PathBuf> = match std::fs::read_dir(&self.dir) {
            Ok(rd) => rd
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "json"))
                .collect(),
            Err(e) => {
                return Err(Report {
                    problems: vec![Problem {
                        file: names(&self.dir),
                        key: None,
                        kind: Kind::Invalid(format!("the folder cannot be read: {e}")),
                    }],
                });
            }
        };
        paths.sort();
        let mut base_invalid = false;
        for path in paths {
            let language = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let read = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|json| Catalog::parse(&language, &json).map_err(|e| e.0));
            match read {
                Ok(c) => {
                    catalogs.push(c);
                    files.push(path);
                }
                Err(why) => {
                    if language == self.base {
                        base_invalid = true;
                    }
                    problems.push(Problem {
                        file: names(&path),
                        key: None,
                        kind: Kind::Invalid(why),
                    });
                }
            }
        }
        let engine =
            Catalog::parse("en", ENGINE_ENGLISH).expect("the toolkit's words are a catalog");

        let Some(base_at) = catalogs.iter().position(|c| c.language == self.base) else {
            if !base_invalid {
                problems.push(Problem {
                    file: names(&self.dir),
                    key: None,
                    kind: Kind::NoBase(self.base.clone()),
                });
            }
            return Err(Report { problems });
        };
        // What every language says: the toolkit's keys (when enabled) and the first language's
        // keys, with the toolkit's schema authoritative for any toolkit key.
        let mut wanted: BTreeMap<String, Message> = BTreeMap::new();
        if self.engine {
            wanted.extend(engine.messages.iter().map(|(k, m)| (k.clone(), m.clone())));
        }
        for (k, m) in &catalogs[base_at].messages {
            let schema = engine.messages.get(k).unwrap_or(m);
            wanted.entry(k.clone()).or_insert_with(|| schema.clone());
        }

        for (c, path) in catalogs.iter().zip(&files) {
            let file = names(path);
            let own = c.language != self.base;
            for (key, m) in &c.messages {
                if let Err(why) = m.placeholders() {
                    problems.push(Problem {
                        file: file.clone(),
                        key: Some(key.clone()),
                        kind: Kind::BadBraces(why),
                    });
                    continue;
                }
                if !own {
                    if let Some(eng) = engine.messages.get(key) {
                        compare(&file, key, eng, m, &c.language, &mut problems);
                    }
                    continue;
                }
                let Some(want) = wanted.get(key).or_else(|| engine.messages.get(key)) else {
                    problems.push(Problem {
                        file: file.clone(),
                        key: Some(key.clone()),
                        kind: Kind::ExtraKey,
                    });
                    continue;
                };
                compare(&file, key, want, m, &c.language, &mut problems);
            }
            if own {
                for key in wanted.keys().filter(|k| !c.messages.contains_key(*k)) {
                    problems.push(Problem {
                        file: file.clone(),
                        key: Some(key.clone()),
                        kind: Kind::MissingKey,
                    });
                }
            } else {
                // The first language's own forms must be ones its language has words for.
                for (key, m) in &c.messages {
                    if let Some(eng) = engine.messages.get(key)
                        && (matches!(eng, Message::Text(_)) || m.placeholders().is_ok())
                    {
                        continue;
                    }
                    forms_present(&file, key, m, &c.language, &mut problems);
                }
            }
        }

        if !self.sources.is_empty() {
            self.check_source(
                &catalogs[base_at],
                &names(&files[base_at]),
                &engine,
                &mut problems,
            );
        }
        if problems.is_empty() {
            Ok(Checked { catalogs, files })
        } else {
            Err(Report { problems })
        }
    }

    fn check_source(
        &self,
        base: &Catalog,
        base_file: &str,
        engine: &Catalog,
        problems: &mut Vec<Problem>,
    ) {
        let mut said: BTreeSet<String> = BTreeSet::new();
        let mut files = Vec::new();
        for dir in &self.sources {
            rust_files(dir, &mut files);
        }
        files.sort();
        for path in files {
            let Ok(src) = std::fs::read_to_string(&path) else {
                continue;
            };
            let name = path.display().to_string().replace('\\', "/");
            for lit in literals(&src) {
                if !looks_like_key(&lit.text) {
                    continue;
                }
                said.insert(lit.text.clone());
                if lit.as_key
                    && !base.messages.contains_key(&lit.text)
                    && !engine.messages.contains_key(&lit.text)
                {
                    problems.push(Problem {
                        file: base_file.to_string(),
                        key: Some(lit.text),
                        kind: Kind::UndefinedKey {
                            file: name.clone(),
                            line: lit.line,
                        },
                    });
                }
            }
        }
        for key in base.messages.keys() {
            if !said.contains(key)
                && !engine.messages.contains_key(key)
                && !self.keep.iter().any(|p| key.starts_with(p.as_str()))
            {
                problems.push(Problem {
                    file: base_file.to_string(),
                    key: Some(key.clone()),
                    kind: Kind::UnusedKey,
                });
            }
        }
    }
}

/// `m` against the expected schema `want`, for `language`.
fn compare(
    file: &str,
    key: &str,
    want: &Message,
    m: &Message,
    language: &str,
    problems: &mut Vec<Problem>,
) {
    let mut push = |kind| {
        problems.push(Problem {
            file: file.to_string(),
            key: Some(key.to_string()),
            kind,
        })
    };
    match (want, m) {
        (Message::Text(_), Message::Forms(_)) => push(Kind::Shape {
            expected_forms: false,
        }),
        (Message::Forms(_), Message::Text(_)) => push(Kind::Shape {
            expected_forms: true,
        }),
        _ => {
            if let (Ok(expected), Ok(found)) = (want.placeholders(), m.placeholders()) {
                // A count may be left out of a form that is for one (`"one": "a file"`).
                let found_ok = match m {
                    Message::Forms(_) => {
                        let missing: Vec<&String> = expected.difference(&found).collect();
                        found.is_subset(&expected) && missing.iter().all(|n| n.as_str() == "count")
                    }
                    Message::Text(_) => expected == found,
                };
                if !found_ok {
                    push(Kind::Placeholders {
                        expected: expected.into_iter().collect(),
                        found: found.into_iter().collect(),
                    });
                }
            }
            forms_present(file, key, m, language, problems);
        }
    }
}

/// A count's text has a form for each the language has.
fn forms_present(file: &str, key: &str, m: &Message, language: &str, problems: &mut Vec<Problem>) {
    if let Message::Forms(forms) = m {
        for need in plural_forms(language) {
            if !forms.iter().any(|(p, _)| p == need) {
                problems.push(Problem {
                    file: file.to_string(),
                    key: Some(key.to_string()),
                    kind: Kind::MissingForm(*need),
                });
            }
        }
    }
}

/// Every `.rs` file in `dir` and below it, but not a `target` folder, a hidden one, or a symlink.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        // A file named as a source is a source.
        if dir.extension().is_some_and(|e| e == "rs") {
            out.push(dir.to_path_buf());
        }
        return;
    };
    for entry in rd.filter_map(Result::ok) {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name != "target" && !name.starts_with('.') {
                rust_files(&path, out);
            }
        } else if file_type.is_file() && path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}
