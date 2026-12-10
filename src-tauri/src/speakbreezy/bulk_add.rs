//! Adding many vocabulary words and replacement rules at once: Settings ›
//! Replacement rules › Add in bulk (docs/speakbreezy/02-architecture.md,
//! "手で足す・直らなかった語から直す"). Rows are only ever appended to the
//! user's CSV files; the rows already there are left as they are.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use log::info;
use serde::Serialize;
use specta::Type;
use tauri::AppHandle;

use super::replacements::{self, csv_records, Mode, USER_RULES_FILE};
use super::vocabulary::{self, USER_FILE as USER_VOCABULARY_FILE};
use crate::settings::get_settings;

/// The longest side of a line, in characters (upstream's custom words stop at 50).
const MAX_CHARS: usize = 50;
/// More words than this on a side is a sentence or code, not a term.
const MAX_WORDS: usize = 3;
/// Characters code uses and terms don't. Vocabulary goes to the LLM, which
/// must never get code (docs/speakbreezy/AGENTS.md).
const CODE_CHARS: [char; 10] = ['{', '}', '(', ')', ';', '<', '>', '=', '`', '"'];
/// A side with more ASCII symbols than this, making up more than
/// `MAX_SYMBOL_SHARE` of it, is a pattern or code (`*/**/*.ts`, `a&&b`), not a
/// term (`C++`, `@tauri-apps/api`).
const MAX_SYMBOLS: usize = 2;
const MAX_SYMBOL_SHARE: f64 = 0.3;
/// Symbols names and paths are made of (`--dry-run`, `~/.zshrc`,
/// `__init__.py`): not counted.
const NAME_SYMBOLS: [char; 5] = ['-', '_', '.', '/', '~'];
/// Sentence punctuation: a term doesn't end a sentence.
const SENTENCE_CHARS: [char; 4] = ['。', '、', '！', '？'];
/// How common API keys and tokens start. Vocabulary goes to the LLM, so a
/// pasted secret must not join it. Only shapes that names don't take are
/// checked: a random key without one of these starts gets through
/// (docs/speakbreezy/04-decisions.md).
const SECRET_PREFIXES: [&str; 22] = [
    "sk-",
    "sk_",
    "rk_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xox",
    "AKIA",
    "ASIA",
    "AIza",
    "GOCSPX-",
    "hf_",
    "npm_",
    "pypi-",
    "SG.",
    "shpat_",
    "dop_v1_",
    "eyJ",
];
/// A secret is at least this long, and has a digit after its start; shorter
/// words, or words of letters only (`npm_package_version`), are names.
const MIN_SECRET_CHARS: usize = 16;
/// Hex digits this many in a row are a token or a hash, not a name.
const MIN_HEX_RUN: usize = 32;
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
    Secret,
    Code,
    Sentence,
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

/// Characters that show nothing (Unicode format characters: zero-width,
/// direction marks, tags, the BOM): a term holding one wouldn't match what's
/// said, and tags can hide text from the person reading it.
pub(crate) fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0000}'..='\u{E007F}'
    )
}

fn all_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// `8-4-4-4-12` hex digits anywhere in the word, the shape of many API keys.
fn has_uuid(word: &str) -> bool {
    let parts: Vec<&str> = word.split('-').collect();
    parts.windows(5).any(|run| {
        run.iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(part, len)| all_hex(part, len))
    })
}

/// A password in a URL: `scheme://user:password@host`.
fn has_url_password(word: &str) -> bool {
    word.split_once("://").is_some_and(|(_, rest)| {
        let authority = rest.split('/').next().unwrap_or("");
        authority
            .rsplit_once('@')
            .is_some_and(|(credentials, _)| credentials.contains(':'))
    })
}

/// A bot token: digits, a colon, then a long run (`123456789:AAH…`).
fn is_bot_token(word: &str) -> bool {
    word.split_once(':').is_some_and(|(id, key)| {
        (8..=10).contains(&id.len())
            && id.chars().all(|c| c.is_ascii_digit())
            && key.len() >= 30
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    })
}

fn looks_secret(word: &str) -> bool {
    let known_start = word.chars().count() >= MIN_SECRET_CHARS
        && SECRET_PREFIXES.iter().any(|prefix| {
            word.strip_prefix(prefix)
                .is_some_and(|rest| rest.chars().any(|c| c.is_ascii_digit()))
        });
    let hex_run = word
        .split(|c: char| !c.is_ascii_hexdigit())
        .any(|run| run.len() >= MIN_HEX_RUN);
    known_start || hex_run || has_uuid(word) || has_url_password(word) || is_bot_token(word)
}

fn too_many_symbols(text: &str) -> bool {
    let chars = text.chars().filter(|c| !c.is_whitespace()).count();
    let symbols = text
        .chars()
        .filter(|c| c.is_ascii_punctuation() && !NAME_SYMBOLS.contains(c))
        .count();
    symbols > MAX_SYMBOLS && symbols as f64 > chars as f64 * MAX_SYMBOL_SHARE
}

fn side(raw: &str) -> Result<String, Rejection> {
    let text = raw.trim();
    if text.is_empty() {
        Err(Rejection::Malformed)
    } else if text.chars().any(|c| c.is_control() || invisible(c)) {
        Err(Rejection::ControlCharacter)
    } else if text.chars().count() > MAX_CHARS {
        Err(Rejection::TooLong)
    } else if text.split_whitespace().any(looks_secret) {
        Err(Rejection::Secret)
    } else if text.contains(CODE_CHARS) || too_many_symbols(text) {
        Err(Rejection::Code)
    } else if text.contains(SENTENCE_CHARS) {
        Err(Rejection::Sentence)
    } else if text.split_whitespace().count() > MAX_WORDS {
        Err(Rejection::TooManyWords)
    } else {
        Ok(text.to_string())
    }
}

/// Whether `text` passes as a term: what a paste would take. LLM correction
/// sends only such terms from the user's files, which can be edited by hand.
pub fn is_term(text: &str) -> bool {
    side(text).is_ok()
}

/// What a paste adds, given what's already in the user's files.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// Each new term, and whether it's the right side of a rule.
    pub terms: Vec<(String, bool)>,
    pub rules: Vec<(String, String)>,
    /// Lines that added nothing new.
    pub already: usize,
    /// 1-based lines whose rule wasn't added: the user already corrects that
    /// misheard form to something else.
    pub kept_rules: Vec<usize>,
    /// 1-based lines, and why.
    pub rejected: Vec<(usize, Rejection)>,
}

/// Plans a paste. `rules` maps each misheard form the user already corrects
/// in text mode to its right form: their own row wins over a pasted one. A
/// term or rule repeated in the paste is added once. A term that is the right
/// side of a rule anywhere in the paste counts as one, whatever the order.
pub fn plan(input: &str, terms: &HashSet<String>, rules: &HashMap<String, String>) -> Plan {
    let lines: Vec<Option<Result<Line, Rejection>>> = input.lines().map(read_line).collect();
    let right_sides: HashSet<&str> = lines
        .iter()
        .filter_map(|line| match line {
            Some(Ok(Line::Rule { to, .. })) => Some(to.as_str()),
            _ => None,
        })
        .collect();
    let mut terms = terms.clone();
    let mut rules = rules.clone();
    let mut plan = Plan::default();
    for (i, line) in lines.iter().cloned().enumerate() {
        match line {
            None => {}
            Some(Err(why)) => plan.rejected.push((i + 1, why)),
            Some(Ok(Line::Term(term))) => {
                if terms.insert(term.clone()) {
                    let from_rule = right_sides.contains(term.as_str());
                    plan.terms.push((term, from_rule));
                } else {
                    plan.already += 1;
                }
            }
            Some(Ok(Line::Rule { from, to })) => {
                let (new_rule, kept) = match rules.get(&from) {
                    None => (true, false),
                    Some(existing) => (false, *existing != to),
                };
                let new_term = terms.insert(to.clone());
                if new_rule {
                    rules.insert(from.clone(), to.clone());
                    plan.rules.push((from, to.clone()));
                }
                if kept {
                    plan.kept_rules.push(i + 1);
                }
                if new_term {
                    plan.terms.push((to, true));
                }
                if !new_rule && !new_term && !kept {
                    plan.already += 1;
                }
            }
        }
    }
    plan
}

/// Whether a paste has a line for a rule, so the rules file matters.
fn has_rule_lines(input: &str) -> bool {
    input
        .lines()
        .any(|raw| matches!(read_line(raw), Some(Ok(Line::Rule { .. }))))
}

type Row<'a> = Vec<(&'static str, &'a str)>;

/// The rows for the rules file: text mode only, so a command mode macro's
/// spoken form is never rewritten.
fn rule_rows(plan: &Plan) -> Vec<Row<'_>> {
    plan.rules
        .iter()
        .map(|(from, to)| {
            vec![
                ("from", from.as_str()),
                ("to", to.as_str()),
                ("regex", "false"),
                ("mode", "text"),
            ]
        })
        .collect()
}

/// The rows for the vocabulary file. With `as_hints`, the terms on lines of
/// their own become `hint=true`; a rule's right side never does.
fn term_rows(plan: &Plan, as_hints: bool) -> Vec<Row<'_>> {
    plan.terms
        .iter()
        .map(|(term, from_rule)| {
            let hint = if as_hints && !from_rule { "true" } else { "" };
            vec![("term", term.as_str()), ("hint", hint)]
        })
        .collect()
}

/// Why nothing was added. The settings page words it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum BulkAddError {
    /// The file isn't UTF-8 (saved by Excel as Shift-JIS, say).
    NotUtf8 {
        file: String,
    },
    /// The file's header has no `column`.
    MissingColumn {
        file: String,
        column: String,
    },
    /// The file's last row opens a quote it never closes, so appended rows
    /// would be read as part of it.
    UnclosedQuote {
        file: String,
    },
    Unreadable {
        file: String,
        detail: String,
    },
    Unwritable {
        file: String,
        detail: String,
    },
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// A CSV field, quoted when it has to be (RFC 4180).
pub(crate) fn field(value: &str) -> String {
    if value.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

/// Where rows will go in a CSV file, worked out before anything is written.
#[derive(Debug)]
struct Target {
    columns: Vec<String>,
    /// Written first: the header of a new file, or a line break the file
    /// didn't end with.
    lead: String,
    newline: &'static str,
}

/// The text of a file, or empty when there's none.
fn read_text(path: &Path) -> Result<String, BulkAddError> {
    match fs::read(path) {
        Ok(bytes) => {
            String::from_utf8(bytes).map_err(|_| BulkAddError::NotUtf8 { file: shown(path) })
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(BulkAddError::Unreadable {
            file: shown(path),
            detail: e.to_string(),
        }),
    }
}

/// Whether the text ends inside a quoted field (RFC 4180), so rows appended
/// after it would be read as part of that field. A stray quote elsewhere
/// breaks only its own row.
pub(crate) fn ends_inside_quote(content: &str) -> bool {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut quoted = false;
    let mut field_start = true;
    let mut chars = content.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                } else {
                    quoted = false;
                }
            }
        } else if matches!(c, ',' | '\n' | '\r') {
            field_start = true;
            continue;
        } else if c == '"' && field_start {
            quoted = true;
        }
        field_start = false;
    }
    quoted
}

/// Reads how a file lays out its rows. A missing or blank file gets
/// `header`. Fails when the file can't be read as UTF-8, its header lacks one
/// of `required`, or it ends inside a quote, so nothing is appended that it
/// would read wrong.
fn target(path: &Path, header: &[&str], required: &[&str]) -> Result<Target, BulkAddError> {
    let content = read_text(path)?;
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    if ends_inside_quote(&content) {
        return Err(BulkAddError::UnclosedQuote { file: shown(path) });
    }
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
            columns: header.iter().map(|c| c.to_string()).collect(),
            lead,
            newline,
        });
    };
    let columns: Vec<String> = fields
        .ok_or_else(|| BulkAddError::MissingColumn {
            file: shown(path),
            column: required.first().unwrap_or(&"").to_string(),
        })?
        .iter()
        .map(|c| c.trim().to_string())
        .collect();
    if let Some(missing) = required.iter().find(|r| !columns.iter().any(|c| c == *r)) {
        return Err(BulkAddError::MissingColumn {
            file: shown(path),
            column: missing.to_string(),
        });
    }
    let lead = if content.ends_with('\n') {
        String::new()
    } else {
        newline.to_string()
    };
    Ok(Target {
        columns,
        lead,
        newline,
    })
}

/// The text appended for `rows`, each given as column → value; other columns
/// stay empty.
fn render(target: &Target, rows: &[Row]) -> String {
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
    out
}

/// A file opened for appending, with what goes in it.
struct Pending {
    path: PathBuf,
    file: File,
    text: String,
}

fn unwritable(path: &Path) -> impl Fn(std::io::Error) -> BulkAddError + '_ {
    move |e| BulkAddError::Unwritable {
        file: shown(path),
        detail: e.to_string(),
    }
}

/// What goes at the end of `path` for `rows`; nothing when there are none,
/// so a file the paste doesn't touch is never read or checked.
fn stage(
    path: &Path,
    header: &[&str],
    required: &[&str],
    rows: &[Row],
) -> Result<Option<(PathBuf, String)>, BulkAddError> {
    if rows.is_empty() {
        return Ok(None);
    }
    let target = target(path, header, required)?;
    Ok(Some((path.to_path_buf(), render(&target, rows))))
}

/// Appends to each file. Every file is checked, then opened, before any is
/// written, so one that can't be (read-only, say) stops the add with
/// nothing written.
fn write_all(staged: Vec<(PathBuf, String)>) -> Result<(), BulkAddError> {
    let mut pending = Vec::new();
    for (path, text) in staged {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(unwritable(&path))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(unwritable(&path))?;
        pending.push(Pending { path, file, text });
    }
    for Pending {
        path,
        mut file,
        text,
    } in pending
    {
        file.write_all(text.as_bytes()).map_err(unwritable(&path))?;
    }
    Ok(())
}

/// Adds a planned paste to the two files.
fn add(
    vocabulary_path: &Path,
    rules_path: &Path,
    plan: &Plan,
    as_hints: bool,
) -> Result<(), BulkAddError> {
    let rule_rows = rule_rows(plan);
    let term_rows = term_rows(plan, as_hints);
    let mut required_terms = vec!["term"];
    if term_rows.iter().any(|row| row.contains(&("hint", "true"))) {
        required_terms.push("hint");
    }
    let rules = stage(
        rules_path,
        &RULES_HEADER,
        &["from", "to", "mode"],
        &rule_rows,
    )?;
    let terms = stage(
        vocabulary_path,
        &VOCABULARY_HEADER,
        &required_terms,
        &term_rows,
    )?;
    write_all(rules.into_iter().chain(terms).collect())
}

/// The terms the user has: their vocabulary file's and the settings' custom
/// words.
fn known_terms(vocabulary: &str, custom_words: &[String]) -> HashSet<String> {
    let mut terms: HashSet<String> = vocabulary::parse(vocabulary)
        .0
        .into_iter()
        .map(|t| t.term)
        .collect();
    terms.extend(vocabulary::custom_word_terms(custom_words).map(|t| t.term));
    terms
}

/// The misheard forms the user's rules correct in text mode, and to what.
fn text_rules(content: &str) -> HashMap<String, String> {
    replacements::parse(content)
        .rules
        .iter()
        .filter(|r| r.covers(Mode::Text))
        .map(|r| (r.from().to_string(), r.to().to_string()))
        .collect()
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
    /// Lines whose rule wasn't added, as the user corrects that form already.
    pub kept_rules: Vec<u32>,
    pub rejected: Vec<RejectedLine>,
    /// Hint words the user chose by hand that won't fit the speech model's
    /// room, after adding.
    pub hints_over_cap: u32,
}

/// One bulk add at a time: each reads the files, then appends.
static WRITING: Mutex<()> = Mutex::new(());

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Plans `text` against the two files and appends what's new to them.
pub(crate) fn add_at(
    vocabulary_path: &Path,
    rules_path: &Path,
    custom_words: &[String],
    text: &str,
    as_hints: bool,
) -> Result<Plan, BulkAddError> {
    let terms = known_terms(&read_text(vocabulary_path)?, custom_words);
    let rules = if has_rule_lines(text) {
        text_rules(&read_text(rules_path)?)
    } else {
        HashMap::new()
    };
    let plan = plan(text, &terms, &rules);
    add(vocabulary_path, rules_path, &plan, as_hints)?;
    info!(
        "Added in bulk: {} term(s), {} rule(s); {} already there, {} rule(s) kept, {} rejected",
        plan.terms.len(),
        plan.rules.len(),
        plan.already,
        plan.kept_rules.len(),
        plan.rejected.len()
    );
    Ok(plan)
}

fn result_of(plan: &Plan, hints_over_cap: usize) -> BulkAddResult {
    BulkAddResult {
        added_terms: count(plan.terms.len()),
        added_rules: count(plan.rules.len()),
        already: count(plan.already),
        kept_rules: plan.kept_rules.iter().map(|line| count(*line)).collect(),
        rejected: plan
            .rejected
            .iter()
            .map(|(line, reason)| RejectedLine {
                line: count(*line),
                reason: *reason,
            })
            .collect(),
        hints_over_cap: count(hints_over_cap),
    }
}

/// Adds each line of `text` to the user's files, as `bulk_add_vocabulary`
/// does, and returns the plan with the result.
pub(crate) fn add_text(
    app: &AppHandle,
    text: &str,
    as_hints: bool,
) -> Result<(Plan, BulkAddResult), BulkAddError> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let resolve = |relative: &str| {
        crate::portable::resolve_app_data(app, relative).map_err(|e| BulkAddError::Unreadable {
            file: relative.to_string(),
            detail: e.to_string(),
        })
    };
    let vocabulary_path = resolve(USER_VOCABULARY_FILE)?;
    let rules_path = resolve(USER_RULES_FILE)?;
    let custom_words = get_settings(app).custom_words;
    let plan = add_at(&vocabulary_path, &rules_path, &custom_words, text, as_hints)?;
    let result = result_of(&plan, vocabulary::manual_hints_past_cap(app, &custom_words));
    Ok((plan, result))
}

/// Adds each line of `text` to the user's vocabulary and, for a line joined
/// by an arrow, the user's replacement rules (text mode only). With
/// `as_hints`, the terms on lines of their own become `hint=true`.
#[tauri::command]
#[specta::specta]
pub fn bulk_add_vocabulary(
    app: AppHandle,
    text: String,
    as_hints: bool,
) -> Result<BulkAddResult, BulkAddError> {
    add_text(&app, &text, as_hints).map(|(_, result)| result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speakbreezy::vocabulary::{manual_hints, merge_layers, Term};

    fn set(items: &[&str]) -> HashSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn map(items: &[(&str, &str)]) -> HashMap<String, String> {
        items
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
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
            "C++",
            "C#",
            "@tauri-apps/api",
            "--force",
            "--dry-run",
            "~/.zshrc",
            "__init__.py",
            "C++/CLI",
            "whisper-large-v3-turbo",
            "Whisper-Large-v3-Turbo",
            "Qwen2.5-Coder-32B-Instruct",
            "Llama-3.1-8B-Instruct",
            "OAuth2AuthorizationCode",
            "S3BucketNotification",
            "XMLHttpRequestHandler",
            "GitHubActionsWorkflow",
            "npm_package_version",
            "npm_package_devDependencies_typescript",
            "src/components/SettingsPage",
            "docs/speakbreezy/02-architecture.md",
            "db/migrate/20240101120000_create_users.rb",
            "autoscaling/v2beta2",
            "Float32BufferAttribute",
            "ISO8601DateFormatter",
            "Ed25519PrivateKey",
            "D3D12CreateDevice",
            "HTTPSConnectionPool",
            "NSURLSessionDataTask",
            "https://example.com/docs",
            "localhost:3000",
            "sk-learn",
            "sk-learn-pipeline",
            "AKIA",
        ] {
            assert_eq!(read_line(term), Some(Ok(Line::Term(term.into()))), "{term}");
        }
    }

    #[test]
    fn long_lines_code_secrets_and_sentences_are_rejected() {
        let long = "あ".repeat(MAX_CHARS + 1);
        assert_eq!(read_line(&long), Some(Err(Rejection::TooLong)));
        assert_eq!(
            read_line(&"x".repeat(MAX_CHARS)).map(|r| r.is_ok()),
            Some(true)
        );
        assert_eq!(read_line("fn main() {"), Some(Err(Rejection::Code)));
        assert_eq!(read_line("const a = 1;"), Some(Err(Rejection::Code)));
        for pattern in ["*/**/*.ts", "a&&b||c", "[a-z]+$"] {
            assert_eq!(read_line(pattern), Some(Err(Rejection::Code)), "{pattern}");
        }
        for secret in [
            "sk-proj-Ab3dE5gH7jK9mN1pQ3sT",
            "ghp_0123456789abcdefghijklmnopqrstuvwxyz",
            "key AKIAIOSFODNN7EXAMPLE",
            "0123456789abcdef0123456789abcdef",
            "hf_AbCdEfGhIjKlMnOpQrSt12",
            "npm_aB3dE5gH7jK9mN1pQ3sT5vW7xY9zA1bC3dE5",
            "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",
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9",
            "123e4567-e89b-12d3-a456-426614174000",
            "sess-123e4567-e89b-12d3-a456-426614174000",
            "postgres://admin:S3cr3tP4ss@db.example.com/app",
            "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw",
        ] {
            assert_eq!(read_line(secret), Some(Err(Rejection::Secret)), "{secret}");
        }
        for hidden in [
            "use\u{200B}Auth",
            "use\u{202E}Auth",
            "use\u{2066}Auth",
            "use\u{E0041}Auth",
        ] {
            assert_eq!(
                read_line(hidden),
                Some(Err(Rejection::ControlCharacter)),
                "{hidden:?}"
            );
        }
        assert_eq!(
            read_line("これは長い文です。"),
            Some(Err(Rejection::Sentence))
        );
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
        let plan = plan(input, &set(&["useAuth"]), &map(&[]));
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
        assert!(plan.kept_rules.is_empty());
        assert_eq!(plan.rejected, vec![(7, Rejection::Code)]);
    }

    #[test]
    fn the_users_own_rule_for_a_misheard_form_wins_and_is_reported() {
        let rules = map(&[("ユーズオース", "useAuthHook")]);
        let plan = plan(
            "ユーズオース → useAuth\nユーズオース → useAuthHook",
            &set(&["useAuthHook"]),
            &rules,
        );
        assert!(plan.rules.is_empty());
        assert_eq!(plan.terms, vec![("useAuth".to_string(), true)]);
        // Line 1 asks for another right form; line 2 is the user's own rule.
        assert_eq!(plan.kept_rules, vec![1]);
        assert_eq!(plan.already, 1);
    }

    #[test]
    fn a_rule_for_command_mode_only_doesnt_block_one_for_text() {
        let content = "from,to,mode\nユーズオース,ゆーずおーす,command\nクロード,Claude,both\n";
        let rules = text_rules(content);
        assert_eq!(rules, map(&[("クロード", "Claude")]));
    }

    #[test]
    fn only_chosen_words_on_their_own_lines_become_hints_and_rules_are_text_mode() {
        let plan = plan("Tailwind CSS\nユーズオース → useAuth", &set(&[]), &map(&[]));
        let terms = term_rows(&plan, true);
        assert_eq!(
            terms,
            vec![
                vec![("term", "Tailwind CSS"), ("hint", "true")],
                vec![("term", "useAuth"), ("hint", "")],
            ]
        );
        assert!(term_rows(&plan, false)
            .iter()
            .all(|row| row.contains(&("hint", ""))));
        assert_eq!(
            rule_rows(&plan),
            vec![vec![
                ("from", "ユーズオース"),
                ("to", "useAuth"),
                ("regex", "false"),
                ("mode", "text"),
            ]]
        );
    }

    #[test]
    fn a_rules_right_side_is_never_a_hint_whatever_the_order() {
        for input in ["useAuth\nユーズ → useAuth", "ユーズ → useAuth\nuseAuth"] {
            let plan = plan(input, &set(&[]), &map(&[]));
            assert_eq!(
                term_rows(&plan, true),
                vec![vec![("term", "useAuth"), ("hint", "")]],
                "{input}"
            );
        }
    }

    #[test]
    fn custom_words_count_as_terms_the_user_has() {
        let custom = vec![" Tailwind ".to_string(), "  ".to_string()];
        let terms = known_terms("term\nuseAuth\n", &custom);
        assert_eq!(terms, set(&["useAuth", "Tailwind"]));
        let plan = plan("Tailwind\nuseAuth\nVite", &terms, &map(&[]));
        assert_eq!(plan.terms, vec![("Vite".to_string(), false)]);
        assert_eq!(plan.already, 2);
    }

    #[test]
    fn manual_hints_are_the_users_and_custom_words_not_the_standard_layer() {
        let term = |term: &str, hint: Option<bool>| Term {
            term: term.into(),
            hint,
            count: None,
        };
        let mut user = vec![term("useAuth", Some(true)), term("Tailwind", None)];
        user.extend(vocabulary::custom_word_terms(&["Vite".to_string()]));
        let standard = vec![term("GitHub", Some(true))];
        let merged = merge_layers(&[&user, &standard]);
        assert_eq!(manual_hints(&merged, 0), vec!["useAuth", "Vite"]);
    }

    #[test]
    fn only_a_quote_left_open_at_the_end_stops_appending() {
        assert!(ends_inside_quote("term\n\"broken\n"));
        assert!(ends_inside_quote("\u{feff}\"a,\nb"));
        assert!(!ends_inside_quote("term\nsay \"hi\"\n"));
        assert!(!ends_inside_quote("term\n\"a\"x\n"));
        assert!(!ends_inside_quote("term\n\"a, \"\"b\"\"\"\n"));
        assert!(!ends_inside_quote(""));
    }

    fn write(dir: &tempfile::TempDir, name: &str, content: &str) -> PathBuf {
        let path = dir.path().join(name);
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn missing_files_are_created_with_their_headers() {
        let dir = tempfile::tempdir().unwrap();
        let vocabulary = dir.path().join("user").join("vocabulary.csv");
        let rules = dir.path().join("user").join("replacements.csv");
        let plan = plan("useAuth\nユーズ → useState", &set(&[]), &map(&[]));
        add(&vocabulary, &rules, &plan, true).unwrap();
        assert_eq!(
            fs::read_to_string(&vocabulary).unwrap(),
            "term,hint,count,note\nuseAuth,true,,\nuseState,,,\n"
        );
        assert_eq!(
            fs::read_to_string(&rules).unwrap(),
            "from,to,regex,mode,except,note\nユーズ,useState,false,text,,\n"
        );
    }

    #[test]
    fn rows_follow_the_files_own_columns_and_line_endings_and_keep_what_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let existing = "\u{feff}note,term\r\n\"a, b\",既存";
        let path = write(&dir, "vocabulary.csv", existing);
        let target = target(&path, &VOCABULARY_HEADER, &["term"]).unwrap();
        let text = render(&target, &[vec![("term", "x,y"), ("hint", "")]]);
        fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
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
    fn a_file_without_a_needed_column_not_utf8_or_with_an_open_quote_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "replacements.csv", "from,to\na,b\n");
        let err = target(&path, &RULES_HEADER, &["from", "to", "mode"]).unwrap_err();
        assert!(matches!(err, BulkAddError::MissingColumn { ref column, .. } if column == "mode"));
        let path = dir.path().join("bad.csv");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(matches!(
            target(&path, &RULES_HEADER, &["from"]),
            Err(BulkAddError::NotUtf8 { .. })
        ));
        assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe]);
        let path = write(&dir, "open.csv", "term,hint\n\"broken\n");
        assert!(matches!(
            target(&path, &VOCABULARY_HEADER, &["term"]),
            Err(BulkAddError::UnclosedQuote { .. })
        ));
    }

    #[test]
    fn a_paste_of_words_never_touches_the_rules_file() {
        let dir = tempfile::tempdir().unwrap();
        let vocabulary = dir.path().join("vocabulary.csv");
        // A rules file this add couldn't append to.
        let rules = write(&dir, "replacements.csv", "from,to\na,b\n");
        let text = "useAuth";
        assert!(!has_rule_lines(text));
        let plan = plan(text, &set(&[]), &map(&[]));
        add(&vocabulary, &rules, &plan, false).unwrap();
        assert_eq!(fs::read_to_string(&rules).unwrap(), "from,to\na,b\n");
        assert_eq!(
            fs::read_to_string(&vocabulary).unwrap(),
            "term,hint,count,note\nuseAuth,,,\n"
        );
    }

    #[test]
    fn a_hint_column_is_needed_only_for_a_hint() {
        let dir = tempfile::tempdir().unwrap();
        let vocabulary = write(&dir, "vocabulary.csv", "term\n既存\n");
        let rules = dir.path().join("replacements.csv");
        let plan_rule = plan("ユーズ → useAuth", &set(&[]), &map(&[]));
        add(&vocabulary, &rules, &plan_rule, true).unwrap();
        assert_eq!(
            fs::read_to_string(&vocabulary).unwrap(),
            "term\n既存\nuseAuth\n"
        );
        let plan_word = plan("Tailwind", &set(&[]), &map(&[]));
        let err = add(&vocabulary, &rules, &plan_word, true).unwrap_err();
        assert!(matches!(err, BulkAddError::MissingColumn { ref column, .. } if column == "hint"));
    }

    #[test]
    fn rows_added_after_a_stray_quote_on_the_last_line_are_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let existing = "term\nsay \"hi\"\n";
        let vocabulary = write(&dir, "vocabulary.csv", existing);
        let rules = dir.path().join("replacements.csv");
        let plan = plan("useAuth", &set(&[]), &map(&[]));
        add(&vocabulary, &rules, &plan, false).unwrap();
        let written = fs::read_to_string(&vocabulary).unwrap();
        assert_eq!(written, format!("{existing}useAuth\n"));
        let (terms, skipped) = vocabulary::parse(&written);
        assert_eq!(skipped.len(), 1, "only the stray quote's own row");
        assert_eq!(
            terms.iter().map(|t| t.term.as_str()).collect::<Vec<_>>(),
            ["useAuth"]
        );
    }

    #[test]
    fn a_file_that_fails_its_check_stops_the_add_before_any_file_is_touched() {
        let dir = tempfile::tempdir().unwrap();
        let vocabulary = write(&dir, "vocabulary.csv", "note\nx\n");
        let rules = dir.path().join("user").join("replacements.csv");
        let plan = plan("ユーズ → useAuth", &set(&[]), &map(&[]));
        let err = add(&vocabulary, &rules, &plan, false).unwrap_err();
        assert!(matches!(err, BulkAddError::MissingColumn { ref column, .. } if column == "term"));
        assert!(!rules.exists());
        assert!(!rules.parent().unwrap().exists());
        assert_eq!(fs::read_to_string(&vocabulary).unwrap(), "note\nx\n");
    }

    #[test]
    fn nothing_is_written_when_one_file_cant_be_appended_to() {
        let dir = tempfile::tempdir().unwrap();
        let vocabulary = write(&dir, "vocabulary.csv", "term,hint\n");
        let mut permissions = fs::metadata(&vocabulary).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&vocabulary, permissions.clone()).unwrap();
        let rules = dir.path().join("replacements.csv");
        let plan = plan("ユーズ → useAuth", &set(&[]), &map(&[]));
        let err = add(&vocabulary, &rules, &plan, false).unwrap_err();
        assert!(matches!(err, BulkAddError::Unwritable { .. }), "{err:?}");
        // The rules file was opened (and so created) but nothing went in it.
        assert_eq!(fs::read_to_string(&rules).unwrap_or_default(), "");
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&vocabulary, permissions).unwrap();
    }

    #[test]
    fn added_rules_are_read_back_for_text_mode_only() {
        let dir = tempfile::tempdir().unwrap();
        let vocabulary = dir.path().join("vocabulary.csv");
        let path = dir.path().join("replacements.csv");
        let plan = plan("ユーズオース → useAuth", &set(&[]), &map(&[]));
        add(&vocabulary, &path, &plan, false).unwrap();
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
