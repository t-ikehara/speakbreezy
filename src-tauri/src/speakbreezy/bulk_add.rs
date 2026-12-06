//! Adding many vocabulary words and replacement rules at once: Settings ›
//! Replacement rules › Add in bulk (docs/speakbreezy/02-architecture.md,
//! "手で足す・直らなかった語から直す"). Rows are only ever appended to the
//! user's CSV files; the rows already there are left as they are.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use log::info;
use serde::Serialize;
use specta::Type;
use tauri::AppHandle;

use super::replacements::{self, csv_records, USER_RULES_FILE};
use super::vocabulary::{self, USER_FILE as USER_VOCABULARY_FILE};
use crate::settings::get_settings;

/// The longest side of a line, in characters (upstream's custom words stop at 50).
const MAX_CHARS: usize = 50;
/// More words than this on a side is a sentence or code, not a term.
const MAX_WORDS: usize = 3;
/// Characters code uses and terms don't. Vocabulary goes to the LLM, which
/// must never get code (docs/speakbreezy/AGENTS.md).
const CODE_CHARS: [char; 10] = ['{', '}', '(', ')', ';', '<', '>', '=', '`', '"'];
/// What joins a misheard form to the right one. A tab comes from pasting two
/// spreadsheet columns.
const JOINS: [&str; 3] = ["→", "->", "\t"];

const VOCABULARY_HEADER: [&str; 4] = ["term", "hint", "count", "note"];
const RULES_HEADER: [&str; 6] = ["from", "to", "regex", "mode", "except", "note"];

/// One line someone added.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Term(String),
    /// A misheard form and the right one.
    Rule {
        from: String,
        to: String,
    },
}

/// Why a line wasn't added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Rejection {
    TooLong,
    ControlCharacter,
    Code,
    TooManyWords,
    /// An empty side, more than one arrow, or the same text on both sides.
    Malformed,
}

/// Reads one line: `None` when it's blank.
pub fn read_line(raw: &str) -> Option<Result<Line, Rejection>> {
    if raw.trim().is_empty() {
        return None;
    }
    let joins: Vec<(usize, &str)> = JOINS
        .iter()
        .flat_map(|join| raw.match_indices(join))
        .collect();
    let line = match joins.as_slice() {
        [] => side(raw).map(Line::Term),
        [(at, join)] => {
            let (from, to) = (&raw[..*at], &raw[at + join.len()..]);
            match (side(from), side(to)) {
                (Ok(from), Ok(to)) if from == to => Err(Rejection::Malformed),
                (Ok(from), Ok(to)) => Ok(Line::Rule { from, to }),
                (Err(e), _) | (_, Err(e)) => Err(e),
            }
        }
        _ => Err(Rejection::Malformed),
    };
    Some(line)
}

fn side(raw: &str) -> Result<String, Rejection> {
    let text = raw.trim();
    if text.is_empty() {
        Err(Rejection::Malformed)
    } else if text.chars().any(char::is_control) {
        Err(Rejection::ControlCharacter)
    } else if text.chars().count() > MAX_CHARS {
        Err(Rejection::TooLong)
    } else if text.contains(CODE_CHARS) {
        Err(Rejection::Code)
    } else if text.split_whitespace().count() > MAX_WORDS {
        Err(Rejection::TooManyWords)
    } else {
        Ok(text.to_string())
    }
}

/// What a paste adds, given what's already in the user's files.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// Each new term, and whether it's the right side of a rule.
    pub terms: Vec<(String, bool)>,
    pub rules: Vec<(String, String)>,
    /// Lines that added nothing new.
    pub already: usize,
    /// 1-based lines, and why.
    pub rejected: Vec<(usize, Rejection)>,
}

/// Plans a paste. A rule whose `from` the user already has is left out:
/// their own row wins. A term or rule repeated in the paste is added once.
pub fn plan(input: &str, terms: &HashSet<String>, froms: &HashSet<String>) -> Plan {
    let mut terms = terms.clone();
    let mut froms = froms.clone();
    let mut plan = Plan::default();
    for (i, raw) in input.lines().enumerate() {
        match read_line(raw) {
            None => {}
            Some(Err(why)) => plan.rejected.push((i + 1, why)),
            Some(Ok(Line::Term(term))) => {
                if terms.insert(term.clone()) {
                    plan.terms.push((term, false));
                } else {
                    plan.already += 1;
                }
            }
            Some(Ok(Line::Rule { from, to })) => {
                let new_rule = froms.insert(from.clone());
                let new_term = terms.insert(to.clone());
                if new_rule {
                    plan.rules.push((from, to.clone()));
                }
                if new_term {
                    plan.terms.push((to, true));
                }
                if !new_rule && !new_term {
                    plan.already += 1;
                }
            }
        }
    }
    plan
}

/// A CSV field, quoted when it has to be (RFC 4180).
fn field(value: &str) -> String {
    if value.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// Where rows will go in a CSV file, worked out before anything is written.
#[derive(Debug)]
struct Target {
    path: PathBuf,
    columns: Vec<String>,
    /// Written first: the header of a new file, or a line break the file
    /// didn't end with.
    lead: String,
    newline: &'static str,
}

/// Reads how a file lays out its rows. A missing or blank file gets
/// `header`. Fails when the file can't be read as UTF-8 or its header lacks
/// one of `required`, so nothing is appended that it would read wrong.
fn target(path: &Path, header: &[&str], required: &[&str]) -> Result<Target, String> {
    let content = match fs::read(path) {
        Ok(bytes) => {
            String::from_utf8(bytes).map_err(|_| format!("{} isn't UTF-8", path.display()))?
        }
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let first = csv_records(&content)
        .into_iter()
        .find(|(_, fields)| !matches!(fields, Some(f) if f.iter().all(|v| v.trim().is_empty())));
    let Some((_, fields)) = first else {
        let mut lead = String::new();
        if !content.is_empty() && !content.ends_with('\n') {
            lead.push_str(newline);
        }
        lead.push_str(&header.join(","));
        lead.push_str(newline);
        return Ok(Target {
            path: path.to_path_buf(),
            columns: header.iter().map(|c| c.to_string()).collect(),
            lead,
            newline,
        });
    };
    let columns: Vec<String> = fields
        .ok_or_else(|| format!("{}: the header can't be read", path.display()))?
        .iter()
        .map(|c| c.trim().to_string())
        .collect();
    if let Some(missing) = required.iter().find(|r| !columns.iter().any(|c| c == *r)) {
        return Err(format!(
            "{}: the header has no {missing} column",
            path.display()
        ));
    }
    let lead = if content.ends_with('\n') {
        String::new()
    } else {
        newline.to_string()
    };
    Ok(Target {
        path: path.to_path_buf(),
        columns,
        lead,
        newline,
    })
}

/// Appends rows, each given as column → value; other columns stay empty.
fn append(target: &Target, rows: &[Vec<(&str, &str)>]) -> Result<(), String> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut out = target.lead.clone();
    for row in rows {
        let values: Vec<String> = target
            .columns
            .iter()
            .map(|column| {
                let value = row.iter().find(|(c, _)| c == column).map_or("", |(_, v)| v);
                field(value)
            })
            .collect();
        out.push_str(&values.join(","));
        out.push_str(target.newline);
    }
    let error = |e: std::io::Error| format!("{}: {e}", target.path.display());
    if let Some(dir) = target.path.parent() {
        fs::create_dir_all(dir).map_err(error)?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&target.path)
        .and_then(|mut file| file.write_all(out.as_bytes()))
        .map_err(error)
}

/// The text of a file, or empty when there's none.
fn read_text(path: &Path) -> Result<String, String> {
    match fs::read(path) {
        Ok(bytes) => {
            String::from_utf8(bytes).map_err(|_| format!("{} isn't UTF-8", path.display()))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// A rejected line, for the settings page.
#[derive(Debug, Clone, Serialize, Type)]
pub struct RejectedLine {
    pub line: u32,
    pub reason: Rejection,
}

/// What adding in bulk did.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BulkAddResult {
    pub added_terms: u32,
    pub added_rules: u32,
    pub already: u32,
    pub rejected: Vec<RejectedLine>,
    /// Hint words that won't fit the speech model's room, after adding.
    pub hints_over_cap: u32,
}

/// One bulk add at a time: each reads the files, then appends.
static WRITING: Mutex<()> = Mutex::new(());

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Adds each line of `text` to the user's vocabulary and, for a line joined
/// by an arrow, the user's replacement rules (text mode only, so a command
/// mode macro's spoken form is never rewritten). With `as_hints`, the terms
/// on lines of their own become `hint=true`.
#[tauri::command]
#[specta::specta]
pub fn bulk_add_vocabulary(
    app: AppHandle,
    text: String,
    as_hints: bool,
) -> Result<BulkAddResult, String> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let resolve =
        |relative| crate::portable::resolve_app_data(&app, relative).map_err(|e| e.to_string());
    let vocabulary_path = resolve(USER_VOCABULARY_FILE)?;
    let rules_path = resolve(USER_RULES_FILE)?;

    let custom_words = get_settings(&app).custom_words;
    let mut terms: HashSet<String> = vocabulary::parse(&read_text(&vocabulary_path)?)
        .0
        .into_iter()
        .map(|t| t.term)
        .collect();
    terms.extend(custom_words.iter().map(|w| w.trim().to_string()));
    let froms: HashSet<String> = replacements::parse(&read_text(&rules_path)?)
        .rules
        .iter()
        .map(|r| r.from().to_string())
        .collect();

    let plan = plan(&text, &terms, &froms);
    let mut required_terms = vec!["term"];
    if as_hints {
        required_terms.push("hint");
    }
    // Both files are checked before either is written.
    let vocabulary_target = target(&vocabulary_path, &VOCABULARY_HEADER, &required_terms)?;
    let rules_target = target(&rules_path, &RULES_HEADER, &["from", "to", "mode"])?;
    let rule_rows: Vec<Vec<(&str, &str)>> = plan
        .rules
        .iter()
        .map(|(from, to)| {
            vec![
                ("from", from.as_str()),
                ("to", to.as_str()),
                ("regex", "false"),
                ("mode", "text"),
            ]
        })
        .collect();
    let term_rows: Vec<Vec<(&str, &str)>> = plan
        .terms
        .iter()
        .map(|(term, from_rule)| {
            let hint = if as_hints && !from_rule { "true" } else { "" };
            vec![("term", term.as_str()), ("hint", hint)]
        })
        .collect();
    append(&rules_target, &rule_rows)?;
    append(&vocabulary_target, &term_rows)?;
    info!(
        "Added in bulk: {} term(s), {} rule(s); {} already there, {} rejected",
        plan.terms.len(),
        plan.rules.len(),
        plan.already,
        plan.rejected.len()
    );

    Ok(BulkAddResult {
        added_terms: count(plan.terms.len()),
        added_rules: count(plan.rules.len()),
        already: count(plan.already),
        rejected: plan
            .rejected
            .iter()
            .map(|(line, reason)| RejectedLine {
                line: count(*line),
                reason: *reason,
            })
            .collect(),
        hints_over_cap: count(vocabulary::hint_words_past_cap(&app, &custom_words)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> HashSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_line_is_a_term_or_a_rule_joined_by_an_arrow_or_a_tab() {
        assert_eq!(
            read_line("  useAuth "),
            Some(Ok(Line::Term("useAuth".into())))
        );
        let rule = Some(Ok(Line::Rule {
            from: "ユーズオース".into(),
            to: "useAuth".into(),
        }));
        assert_eq!(read_line("ユーズオース → useAuth"), rule);
        assert_eq!(read_line("ユーズオース->useAuth"), rule);
        assert_eq!(read_line("ユーズオース\tuseAuth"), rule);
        assert_eq!(read_line("   "), None);
    }

    #[test]
    fn terms_people_say_pass() {
        for term in [
            "Claude Code",
            "Tailwind CSS",
            "package.json",
            "feature/login",
            "Header.tsx",
            "GitHub Actions",
        ] {
            assert_eq!(read_line(term), Some(Ok(Line::Term(term.into()))), "{term}");
        }
    }

    #[test]
    fn long_lines_code_and_sentences_are_rejected() {
        let long = "あ".repeat(MAX_CHARS + 1);
        assert_eq!(read_line(&long), Some(Err(Rejection::TooLong)));
        assert_eq!(
            read_line(&"a".repeat(MAX_CHARS)).map(|r| r.is_ok()),
            Some(true)
        );
        assert_eq!(read_line("fn main() {"), Some(Err(Rejection::Code)));
        assert_eq!(read_line("const a = 1;"), Some(Err(Rejection::Code)));
        assert_eq!(
            read_line("this is a whole sentence"),
            Some(Err(Rejection::TooManyWords))
        );
        assert_eq!(read_line("a\u{7}b"), Some(Err(Rejection::ControlCharacter)));
        // The long side of a rule counts too.
        assert_eq!(
            read_line(&format!("ユーズ → {long}")),
            Some(Err(Rejection::TooLong))
        );
    }

    #[test]
    fn a_rule_needs_two_different_sides_and_one_arrow() {
        assert_eq!(read_line("→ useAuth"), Some(Err(Rejection::Malformed)));
        assert_eq!(read_line("ユーズ →"), Some(Err(Rejection::Malformed)));
        assert_eq!(read_line("a → b → c"), Some(Err(Rejection::Malformed)));
        assert_eq!(
            read_line("useAuth → useAuth"),
            Some(Err(Rejection::Malformed))
        );
    }

    #[test]
    fn the_plan_skips_what_is_there_and_counts_each_line_once() {
        let input = "useAuth\n\nTailwind CSS\nユーズオース → useAuth\nクラウドコード → Claude Code\nTailwind CSS\nfn x() {}\n";
        let plan = plan(input, &set(&["useAuth"]), &set(&[]));
        assert_eq!(
            plan.terms,
            vec![
                ("Tailwind CSS".to_string(), false),
                ("Claude Code".to_string(), true),
            ]
        );
        assert_eq!(
            plan.rules,
            vec![
                ("ユーズオース".to_string(), "useAuth".to_string()),
                ("クラウドコード".to_string(), "Claude Code".to_string()),
            ]
        );
        // `useAuth` on line 1, and `Tailwind CSS` again on line 6.
        assert_eq!(plan.already, 2);
        assert_eq!(plan.rejected, vec![(7, Rejection::Code)]);
    }

    #[test]
    fn the_users_own_rule_for_a_misheard_form_wins() {
        let plan = plan(
            "ユーズオース → useAuthHook",
            &set(&[]),
            &set(&["ユーズオース"]),
        );
        assert!(plan.rules.is_empty());
        assert_eq!(plan.terms, vec![("useAuthHook".to_string(), true)]);
    }

    fn write(dir: &tempfile::TempDir, name: &str, content: &str) -> PathBuf {
        let path = dir.path().join(name);
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn a_missing_file_is_created_with_its_header() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("user").join("vocabulary.csv");
        let target = target(&path, &VOCABULARY_HEADER, &["term"]).unwrap();
        append(&target, &[vec![("term", "useAuth"), ("hint", "true")]]).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "term,hint,count,note\nuseAuth,true,,\n"
        );
    }

    #[test]
    fn rows_follow_the_files_own_columns_and_line_endings_and_keep_what_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let existing = "\u{feff}note,term\r\n\"a, b\",既存";
        let path = write(&dir, "vocabulary.csv", existing);
        let target = target(&path, &VOCABULARY_HEADER, &["term"]).unwrap();
        append(&target, &[vec![("term", "x,y"), ("hint", "")]]).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(written, format!("{existing}\r\n,\"x,y\"\r\n"));
        let (terms, skipped) = vocabulary::parse(&written);
        assert!(skipped.is_empty());
        assert_eq!(
            terms.iter().map(|t| t.term.as_str()).collect::<Vec<_>>(),
            ["既存", "x,y"]
        );
    }

    #[test]
    fn a_file_without_a_needed_column_or_not_utf8_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "replacements.csv", "from,to\na,b\n");
        let err = target(&path, &RULES_HEADER, &["from", "to", "mode"]).unwrap_err();
        assert!(err.contains("mode"), "{err}");
        let path = dir.path().join("bad.csv");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(target(&path, &RULES_HEADER, &["from"]).is_err());
        assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe]);
    }

    #[test]
    fn added_rules_are_read_back_for_text_mode_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("replacements.csv");
        let target = target(&path, &RULES_HEADER, &["from", "to", "mode"]).unwrap();
        append(
            &target,
            &[vec![
                ("from", "ユーズオース"),
                ("to", "useAuth"),
                ("regex", "false"),
                ("mode", "text"),
            ]],
        )
        .unwrap();
        let parsed = replacements::parse(&fs::read_to_string(&path).unwrap());
        assert!(parsed.skipped.is_empty());
        let text = replacements::apply(
            &parsed.rules,
            "ユーズオースを使う",
            replacements::Mode::Text,
        );
        assert_eq!(text, "useAuthを使う");
        let command =
            replacements::apply(&parsed.rules, "ユーズオース", replacements::Mode::Command);
        assert_eq!(command, "ユーズオース");
    }
}
