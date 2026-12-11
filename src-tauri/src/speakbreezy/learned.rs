//! Learning from the LLM's corrections, for now only recording them
//! (docs/speakbreezy/02-architecture.md, "自動で覚える"): each term pair the
//! LLM applied goes to `learned/corrections.csv` with how often it was seen,
//! and whether it would become a replacement rule is judged from that record.
//! No rule is made yet. The record keeps pairs, counts and dates, never the
//! sentences they came from.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use chrono::{Local, NaiveDate};
use log::{info, warn};
use serde::Serialize;
use specta::Type;
use tauri::AppHandle;

use super::bulk_add::{ends_inside_quote, field, invisible};
use super::correction::{Correction, Pair};
use super::replacements::{self, csv_records, Rule};
use super::suspicious;

/// The record of the LLM's corrections, under the app data folder.
const CORRECTIONS_FILE: &str = "learned/corrections.csv";
/// Pairs the user removed: never learned again, and never expiring.
const REMOVED_FILE: &str = "learned/removed.csv";
/// The user's macros and prefixes, whose spoken forms aren't learned.
const COMMANDS_FILE: &str = "user/commands.csv";
const PREFIXES_FILE: &str = "user/prefixes.csv";

/// The longest side of a pair, in characters (仮: 30).
const MAX_CHARS: usize = 30;
/// How many times a correction is seen before it's a candidate (仮: 2).
const TIMES_NEEDED: u32 = 2;
/// A pair not seen for this long is dropped, as history is (U-08: 3 months).
pub(crate) const KEEP_DAYS: i64 = 90;

const CORRECTIONS_HEADER: [&str; 6] = ["from", "to", "count", "unfixed", "context_free", "last"];
const REMOVED_HEADER: [&str; 3] = ["from", "to", "removed"];
pub(crate) const DATE: &str = "%Y-%m-%d";

/// The pairs the user removed, as (from, to).
type Removed = HashSet<(String, String)>;

/// One correction the LLM made, as recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Learned {
    pub from: String,
    pub to: String,
    pub count: u32,
    /// Dictations where `from` went to the LLM and came back unchanged
    /// somewhere, counted once `from` is in the record.
    pub unfixed: u32,
    /// The LLM said every time that this holds whatever the sentence.
    pub context_free: bool,
    pub last: NaiveDate,
}

/// Whether a correction would become a replacement rule, or the first reason
/// it wouldn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Candidate,
    /// `from` is an ordinary loanword (テスト).
    Loanword,
    /// `from` overlaps a macro's or a prefix's spoken form.
    Phrase,
    /// The same `from` was corrected to more than one `to`.
    Ambiguous,
    /// The same `from` went to the LLM and wasn't corrected.
    Unfixed,
    /// The LLM didn't always say it holds whatever the sentence.
    DependsOnContext,
    /// Seen fewer than `TIMES_NEEDED` times.
    NotYet,
}

/// Whether a side of a pair can be recorded: not empty, not too long, and
/// no line break, control or invisible character.
pub(crate) fn recordable(word: &str) -> bool {
    !word.trim().is_empty()
        && word.chars().count() <= MAX_CHARS
        && !word
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') || invisible(c))
}

fn recordable_pair(from: &str, to: &str) -> bool {
    recordable(from) && recordable(to) && from != to
}

/// Whether a pair, trimmed, can go in the record from this dictation.
fn fits(sent: &str, corrected: &str, from: &str, to: &str) -> bool {
    recordable_pair(from, to) && sent.contains(from) && corrected.contains(to)
}

/// The pairs, trimmed and each once, that [`learn`] takes from this
/// dictation unless the user removed them: for the apply log.
pub fn learnable(sent: &str, corrected: &str, pairs: &[Pair]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for p in pairs {
        let (from, to) = (p.from.trim(), p.to.trim());
        if fits(sent, corrected, from, to) && !out.iter().any(|(f, t)| f == from && t == to) {
            out.push((from.to_string(), to.to_string()));
        }
    }
    out
}

/// Whether `from` is still in `corrected` outside the terms the LLM put in.
fn left_unfixed(from: &str, corrected: &str, pairs: &[Pair]) -> bool {
    let mut tos: Vec<&str> = pairs
        .iter()
        .map(|p| p.to.trim())
        .filter(|to| !to.is_empty())
        .collect();
    tos.sort_by_key(|to| std::cmp::Reverse(to.len()));
    let rest = tos
        .iter()
        .fold(corrected.to_string(), |text, to| text.replace(to, "\u{0}"));
    rest.contains(from)
}

/// Drops pairs not seen for `KEEP_DAYS` and pairs the user removed.
fn prune(rows: &mut Vec<Learned>, removed: &Removed, today: NaiveDate) {
    rows.retain(|r| {
        (today - r.last).num_days() <= KEEP_DAYS
            && !removed.contains(&(r.from.clone(), r.to.clone()))
    });
}

/// Adds what one corrected dictation taught to `rows`: the pairs applied to
/// `sent` to make `corrected`, and a not-fixed count for each recorded
/// `from` left in `corrected`. Returns how many pairs were turned away.
pub fn learn(
    rows: &mut Vec<Learned>,
    removed: &Removed,
    sent: &str,
    corrected: &str,
    pairs: &[Pair],
    today: NaiveDate,
) -> usize {
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    let mut turned_away = 0;
    for p in pairs {
        let (from, to) = (p.from.trim(), p.to.trim());
        if !fits(sent, corrected, from, to) {
            turned_away += 1;
            continue;
        }
        if removed.contains(&(from.to_string(), to.to_string())) || !seen.insert((from, to)) {
            continue;
        }
        match rows.iter_mut().find(|r| r.from == from && r.to == to) {
            Some(row) => {
                row.count = row.count.saturating_add(1);
                row.context_free &= p.context_free;
                row.last = today;
            }
            None => rows.push(Learned {
                from: from.to_string(),
                to: to.to_string(),
                count: 1,
                unfixed: 0,
                context_free: p.context_free,
                last: today,
            }),
        }
    }
    let froms: HashSet<String> = rows.iter().map(|r| r.from.clone()).collect();
    for from in froms {
        if sent.contains(&from) && left_unfixed(&from, corrected, pairs) {
            for row in rows.iter_mut().filter(|r| r.from == from) {
                row.unfixed = row.unfixed.saturating_add(1);
                row.last = today;
            }
        }
    }
    prune(rows, removed, today);
    turned_away
}

/// Each row's status, given the pairs the user removed and the spoken forms
/// of the user's macros and prefixes. A removed pair still counts as the
/// same `from` corrected another way.
pub fn judge(rows: &[Learned], removed: &Removed, phrases: &[String]) -> Vec<Status> {
    rows.iter()
        .map(|row| {
            let same_from = || rows.iter().filter(|r| r.from == row.from);
            let removed_other = || removed.iter().any(|(f, t)| *f == row.from && *t != row.to);
            if suspicious::has_ordinary_loanword(&row.from) {
                Status::Loanword
            } else if phrases
                .iter()
                .any(|p| row.from.contains(p.as_str()) || p.contains(row.from.as_str()))
            {
                Status::Phrase
            } else if same_from().any(|r| r.to != row.to) || removed_other() {
                Status::Ambiguous
            } else if same_from().any(|r| r.unfixed > 0) {
                Status::Unfixed
            } else if !row.context_free {
                Status::DependsOnContext
            } else if row.count < TIMES_NEEDED {
                Status::NotYet
            } else {
                Status::Candidate
            }
        })
        .collect()
}

/// The replacement rules the candidates would be, read back the way the
/// rules files are: literal and for text mode only, as commands are spoken
/// in katakana.
pub fn candidate_rules(rows: &[Learned], removed: &Removed, phrases: &[String]) -> Vec<Rule> {
    let mut csv = String::from("from,to,regex,mode,except,note\n");
    for (row, status) in rows.iter().zip(judge(rows, removed, phrases)) {
        if status == Status::Candidate {
            csv.push_str(&format!(
                "{},{},false,text,,\n",
                field(&row.from),
                field(&row.to)
            ));
        }
    }
    replacements::parse(&csv).rules
}

/// A CSV file's records, blank lines left out, so the first is the header.
pub(crate) fn filled_records(content: &str) -> impl Iterator<Item = (usize, Option<Vec<String>>)> {
    csv_records(content)
        .into_iter()
        .filter(|(_, f)| !matches!(f, Some(f) if f.iter().all(|v| v.trim().is_empty())))
}

/// The columns of a file's header, by name.
pub(crate) fn column(header: &[String], name: &str) -> Option<usize> {
    header.iter().position(|c| c.trim() == name)
}

/// Reads `corrections.csv`: its rows and how many couldn't be read. Rows for
/// the same pair are merged.
pub fn parse_corrections(content: &str) -> (Vec<Learned>, usize) {
    let mut records = filled_records(content);
    let Some((_, Some(header))) = records.next() else {
        return (Vec::new(), records.count());
    };
    let at = |name| column(&header, name);
    let (Some(from), Some(to), Some(count), Some(last)) =
        (at("from"), at("to"), at("count"), at("last"))
    else {
        return (Vec::new(), records.count());
    };
    let (unfixed, context_free) = (at("unfixed"), at("context_free"));
    let mut rows: Vec<Learned> = Vec::new();
    let mut skipped = 0;
    for (_, fields) in records {
        let row = fields.and_then(|f| {
            let get = |i: Option<usize>| i.and_then(|i| f.get(i)).map_or("", |v| v.trim());
            let (from, to) = (get(Some(from)), get(Some(to)));
            if !recordable_pair(from, to) {
                return None;
            }
            let context_free = match get(context_free).to_ascii_lowercase().as_str() {
                "true" => true,
                "" | "false" => false,
                _ => return None,
            };
            let unfixed = match get(unfixed) {
                "" => 0,
                n => n.parse().ok()?,
            };
            Some(Learned {
                from: from.to_string(),
                to: to.to_string(),
                count: get(Some(count)).parse().ok().filter(|&n| n > 0)?,
                unfixed,
                context_free,
                last: NaiveDate::parse_from_str(get(Some(last)), DATE).ok()?,
            })
        });
        match row {
            Some(row) => match rows
                .iter_mut()
                .find(|r| r.from == row.from && r.to == row.to)
            {
                Some(r) => {
                    r.count = r.count.saturating_add(row.count);
                    r.unfixed = r.unfixed.saturating_add(row.unfixed);
                    r.context_free &= row.context_free;
                    r.last = r.last.max(row.last);
                }
                None => rows.push(row),
            },
            None => skipped += 1,
        }
    }
    (rows, skipped)
}

/// Reads `removed.csv`: the pairs and how many rows couldn't be read.
pub fn parse_removed(content: &str) -> (Removed, usize) {
    let mut records = filled_records(content);
    let Some((_, Some(header))) = records.next() else {
        return (HashSet::new(), records.count());
    };
    let (Some(from), Some(to)) = (column(&header, "from"), column(&header, "to")) else {
        return (HashSet::new(), records.count());
    };
    let mut pairs = HashSet::new();
    let mut skipped = 0;
    for (_, fields) in records {
        let pair = fields.and_then(|f| {
            let from = f.get(from)?.trim();
            let to = f.get(to)?.trim();
            (!from.is_empty() && !to.is_empty()).then(|| (from.to_string(), to.to_string()))
        });
        match pair {
            Some(pair) => {
                pairs.insert(pair);
            }
            None => skipped += 1,
        }
    }
    (pairs, skipped)
}

/// The spoken forms in one column of a CSV file, split at `|`.
fn spoken_forms(content: &str, name: &str) -> Vec<String> {
    let mut records = filled_records(content);
    let Some((_, Some(header))) = records.next() else {
        return Vec::new();
    };
    let Some(at) = column(&header, name) else {
        return Vec::new();
    };
    records
        .filter_map(|(_, fields)| fields?.get(at).cloned())
        .flat_map(|v| {
            v.split('|')
                .map(|p| p.trim().to_string())
                .collect::<Vec<_>>()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

pub fn render_corrections(rows: &[Learned]) -> String {
    let mut out = CORRECTIONS_HEADER.join(",");
    out.push('\n');
    for r in rows {
        out.push_str(&format!(
            "{},{},{},{},{},{}\n",
            field(&r.from),
            field(&r.to),
            r.count,
            r.unfixed,
            r.context_free,
            r.last.format(DATE)
        ));
    }
    out
}

/// Why the record couldn't be read or changed. The settings page words it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum LearnedError {
    NotUtf8 {
        file: String,
    },
    /// The file's last row opens a quote it never closes, so a row appended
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
    /// The file's header or a quote is broken: writing it again would drop
    /// what it holds, so it's left alone.
    Damaged {
        file: String,
    },
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// The text of a file, or empty when there's none.
pub(crate) fn read_text(path: &Path) -> Result<String, LearnedError> {
    match fs::read(path) {
        Ok(bytes) => {
            String::from_utf8(bytes).map_err(|_| LearnedError::NotUtf8 { file: shown(path) })
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(LearnedError::Unreadable {
            file: shown(path),
            detail: e.to_string(),
        }),
    }
}

fn unwritable(path: &Path) -> impl Fn(std::io::Error) -> LearnedError + '_ {
    move |e| LearnedError::Unwritable {
        file: shown(path),
        detail: e.to_string(),
    }
}

/// Replaces a file's contents through a temporary file, so a failed write
/// leaves the old record whole.
pub(crate) fn replace(path: &Path, text: &str) -> Result<(), LearnedError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(unwritable(path))?;
    }
    let temp = path.with_extension("csv.tmp");
    fs::write(&temp, text).map_err(unwritable(path))?;
    fs::rename(&temp, path).map_err(unwritable(path))
}

/// Appends a removed pair, with the header when the file is new.
fn append_removed(path: &Path, from: &str, to: &str, today: NaiveDate) -> Result<(), LearnedError> {
    let content = read_text(path)?;
    if ends_inside_quote(&content) {
        return Err(LearnedError::UnclosedQuote { file: shown(path) });
    }
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut text = String::new();
    if content.trim().is_empty() {
        if !content.is_empty() && !content.ends_with('\n') {
            text.push_str(newline);
        }
        text.push_str(&REMOVED_HEADER.join(","));
        text.push_str(newline);
    } else if !content.ends_with('\n') {
        text.push_str(newline);
    }
    text.push_str(&format!(
        "{},{},{}{newline}",
        field(from),
        field(to),
        today.format(DATE)
    ));
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(unwritable(path))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(unwritable(path))?;
    file.write_all(text.as_bytes()).map_err(unwritable(path))
}

/// Whether a file can be read as a whole: empty, or a header with `names`
/// and no quote left open at the end.
fn intact(content: &str, names: &[&str]) -> bool {
    if content.trim().is_empty() {
        return true;
    }
    let header = filled_records(content).next();
    !ends_inside_quote(content)
        && matches!(header, Some((_, Some(h))) if names.iter().all(|n| column(&h, n).is_some()))
}

/// The text of a file that must be read whole.
pub(crate) fn read_intact(path: &Path, names: &[&str]) -> Result<String, LearnedError> {
    let content = read_text(path)?;
    if intact(&content, names) {
        Ok(content)
    } else {
        Err(LearnedError::Damaged { file: shown(path) })
    }
}

/// Where the record is.
struct Files {
    corrections: PathBuf,
    removed: PathBuf,
}

/// The record's rows (expired and removed ones dropped), the removed pairs,
/// and how many rows couldn't be read.
fn load(files: &Files, today: NaiveDate) -> Result<(Vec<Learned>, Removed, usize), LearnedError> {
    let (removed, skipped_removed) = parse_removed(&read_intact(&files.removed, &["from", "to"])?);
    let (mut rows, skipped) = parse_corrections(&read_intact(
        &files.corrections,
        &["from", "to", "count", "last"],
    )?);
    prune(&mut rows, &removed, today);
    Ok((rows, removed, skipped + skipped_removed))
}

/// What recording one dictation did, for the log.
#[derive(Debug, PartialEq, Eq)]
struct Recorded {
    rows: usize,
    candidates: usize,
    turned_away: usize,
    skipped: usize,
}

fn record_at(
    files: &Files,
    phrases: &[String],
    sent: &str,
    correction: &Correction,
    today: NaiveDate,
) -> Result<Recorded, LearnedError> {
    let (mut rows, removed, skipped) = load(files, today)?;
    let turned_away = learn(
        &mut rows,
        &removed,
        sent,
        &correction.text,
        &correction.pairs,
        today,
    );
    replace(&files.corrections, &render_corrections(&rows))?;
    Ok(Recorded {
        rows: rows.len(),
        candidates: candidate_rules(&rows, &removed, phrases).len(),
        turned_away,
        skipped,
    })
}

fn remove_at(files: &Files, from: &str, to: &str, today: NaiveDate) -> Result<(), LearnedError> {
    // Removed first: if the record can't be rewritten, the pair still isn't
    // listed or learned again.
    append_removed(&files.removed, from, to, today)?;
    let (rows, _, _) = load(files, today)?;
    replace(&files.corrections, &render_corrections(&rows))
}

/// One correction in the settings list.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LearnedEntry {
    pub from: String,
    pub to: String,
    pub count: u32,
    pub last: String,
    pub status: Status,
}

/// The settings list, most recent first, and how many rows couldn't be read.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LearnedList {
    pub entries: Vec<LearnedEntry>,
    /// The pairs the user removed, for the apply log.
    pub removed: Vec<RemovedPair>,
    pub skipped: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Type)]
pub struct RemovedPair {
    pub from: String,
    pub to: String,
}

fn list_at(
    files: &Files,
    phrases: &[String],
    today: NaiveDate,
) -> Result<LearnedList, LearnedError> {
    let (rows, removed, skipped) = load(files, today)?;
    let mut entries: Vec<LearnedEntry> = rows
        .iter()
        .zip(judge(&rows, &removed, phrases))
        .map(|(r, status)| LearnedEntry {
            from: r.from.clone(),
            to: r.to.clone(),
            count: r.count,
            last: r.last.format(DATE).to_string(),
            status,
        })
        .collect();
    entries.sort_by(|a, b| b.last.cmp(&a.last));
    let mut removed: Vec<RemovedPair> = removed
        .into_iter()
        .map(|(from, to)| RemovedPair { from, to })
        .collect();
    removed.sort();
    Ok(LearnedList {
        entries,
        removed,
        skipped: u32::try_from(skipped).unwrap_or(u32::MAX),
    })
}

/// One change to the record at a time.
static WRITING: Mutex<()> = Mutex::new(());

pub(crate) fn resolve(app: &AppHandle, relative: &str) -> Result<PathBuf, LearnedError> {
    crate::portable::resolve_app_data(app, relative).map_err(|e| LearnedError::Unreadable {
        file: relative.to_string(),
        detail: e.to_string(),
    })
}

fn files(app: &AppHandle) -> Result<Files, LearnedError> {
    Ok(Files {
        corrections: resolve(app, CORRECTIONS_FILE)?,
        removed: resolve(app, REMOVED_FILE)?,
    })
}

/// The spoken forms of the user's macros and prefixes; none for a file
/// that isn't there. When one can't be read, an empty form, which every
/// `from` holds, so that nothing is a candidate.
fn phrases(app: &AppHandle) -> Vec<String> {
    let mut forms = Vec::new();
    for (file, name) in [(COMMANDS_FILE, "phrases"), (PREFIXES_FILE, "spoken")] {
        match resolve(app, file).and_then(|path| read_intact(&path, &[name])) {
            Ok(content) => forms.extend(spoken_forms(&content, name)),
            Err(e) => {
                warn!(
                    "Learned corrections: {file} can't be read, so nothing is a candidate: {e:?}"
                );
                return vec![String::new()];
            }
        }
    }
    forms
}

/// Records what the LLM corrected in `sent`. Only counts are logged: the
/// words are what was said.
pub fn record(app: &AppHandle, sent: &str, correction: &Correction) {
    let phrases = phrases(app);
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let today = Local::now().date_naive();
    let result = files(app).and_then(|files| record_at(&files, &phrases, sent, correction, today));
    match result {
        Ok(done) => info!(
            "Learned corrections: {} pair(s) recorded, {} candidate(s), {} pair(s) turned away, {} unreadable row(s)",
            done.rows, done.candidates, done.turned_away, done.skipped
        ),
        Err(e) => warn!("Learned corrections: not recorded: {e:?}"),
    }
}

#[tauri::command]
#[specta::specta]
pub fn learned_corrections(app: AppHandle) -> Result<LearnedList, LearnedError> {
    let today = Local::now().date_naive();
    list_at(&files(&app)?, &phrases(&app), today)
}

/// Removes a learned pair: it leaves the list and is never learned again.
#[tauri::command]
#[specta::specta]
pub fn remove_learned_correction(
    app: AppHandle,
    from: String,
    to: String,
) -> Result<(), LearnedError> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    remove_at(&files(&app)?, &from, &to, Local::now().date_naive())?;
    info!("Learned corrections: a pair was removed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speakbreezy::replacements::Mode;

    fn pair(from: &str, to: &str, context_free: bool) -> Pair {
        Pair {
            from: from.into(),
            to: to.into(),
            context_free,
        }
    }

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap() + chrono::Days::new(n.into())
    }

    /// Learns one dictation into `rows`.
    fn teach(
        rows: &mut Vec<Learned>,
        sent: &str,
        corrected: &str,
        pairs: &[Pair],
        today: NaiveDate,
    ) -> usize {
        learn(rows, &HashSet::new(), sent, corrected, pairs, today)
    }

    fn statuses(rows: &[Learned]) -> Vec<(String, Status)> {
        rows.iter()
            .zip(judge(rows, &Removed::new(), &[]))
            .map(|(r, s)| (format!("{}→{}", r.from, r.to), s))
            .collect()
    }

    const SAID: &str = "ユーズオースを直す";
    const FIXED: &str = "useAuthを直す";

    #[test]
    fn the_same_correction_twice_is_a_candidate_and_once_is_not() {
        let p = [pair("ユーズオース", "useAuth", true)];
        let mut rows = Vec::new();
        teach(&mut rows, SAID, FIXED, &p, day(0));
        assert_eq!(judge(&rows, &Removed::new(), &[]), [Status::NotYet]);
        // The same pair twice in one dictation is still one time.
        teach(
            &mut rows,
            SAID,
            FIXED,
            &[p[0].clone(), p[0].clone()],
            day(1),
        );
        assert_eq!(rows[0].count, 2);
        assert_eq!(judge(&rows, &Removed::new(), &[]), [Status::Candidate]);
        assert_eq!(rows[0].last, day(1));
    }

    #[test]
    fn a_from_corrected_to_another_to_is_not_a_candidate() {
        let mut rows = Vec::new();
        for n in 0..2 {
            teach(
                &mut rows,
                SAID,
                FIXED,
                &[pair("ユーズオース", "useAuth", true)],
                day(n),
            );
        }
        teach(
            &mut rows,
            SAID,
            "UseAuthを直す",
            &[pair("ユーズオース", "UseAuth", true)],
            day(2),
        );
        assert_eq!(
            judge(&rows, &Removed::new(), &[]),
            [Status::Ambiguous, Status::Ambiguous]
        );
    }

    #[test]
    fn a_from_sent_and_left_as_it_was_is_not_a_candidate() {
        let mut rows = Vec::new();
        for n in 0..2 {
            teach(
                &mut rows,
                "ビューを足す",
                "viewを足す",
                &[pair("ビュー", "view", true)],
                day(n),
            );
        }
        assert_eq!(judge(&rows, &Removed::new(), &[]), [Status::Candidate]);
        // Sent with 「レビュー」, which the LLM rightly left alone.
        teach(&mut rows, "レビューを頼む", "レビューを頼む", &[], day(2));
        assert_eq!(rows[0].unfixed, 1);
        assert_eq!(judge(&rows, &Removed::new(), &[]), [Status::Unfixed]);
    }

    #[test]
    fn a_from_inside_the_term_put_in_is_not_left_unfixed() {
        // `to` holds `from`: what the LLM put in doesn't count as left.
        let p = [pair("Next", "Next.js", true)];
        let mut rows = Vec::new();
        for n in 0..2 {
            teach(&mut rows, "Nextで作る", "Next.jsで作る", &p, day(n));
        }
        assert_eq!(rows[0].unfixed, 0, "{rows:?}");
        assert_eq!(judge(&rows, &Removed::new(), &[]), [Status::Candidate]);
        // Left as said next to the term put in, it counts.
        teach(
            &mut rows,
            "NextとNextで作る",
            "Next.jsとNextで作る",
            &p,
            day(2),
        );
        assert_eq!(rows[0].unfixed, 1);
    }

    #[test]
    fn an_ordinary_loanword_is_not_a_candidate() {
        let mut rows = Vec::new();
        for n in 0..2 {
            teach(
                &mut rows,
                "テストを回す",
                "testを回す",
                &[pair("テスト", "test", true)],
                day(n),
            );
        }
        assert_eq!(judge(&rows, &Removed::new(), &[]), [Status::Loanword]);
        // Inside a longer `from`, past a space, a 「・」 or a particle.
        for from in [
            "ユニット テスト",
            "クラウド・サーバー",
            "テストを",
            "ギットのテスト",
        ] {
            assert!(suspicious::has_ordinary_loanword(from), "{from}");
        }
        for from in ["ユーズオース", "フィックスコミット", "Next"] {
            assert!(!suspicious::has_ordinary_loanword(from), "{from}");
        }
    }

    #[test]
    fn a_correction_the_llm_tied_to_its_sentence_once_is_not_a_candidate() {
        let mut rows = Vec::new();
        teach(
            &mut rows,
            SAID,
            FIXED,
            &[pair("ユーズオース", "useAuth", true)],
            day(0),
        );
        teach(
            &mut rows,
            SAID,
            FIXED,
            &[pair("ユーズオース", "useAuth", false)],
            day(1),
        );
        teach(
            &mut rows,
            SAID,
            FIXED,
            &[pair("ユーズオース", "useAuth", true)],
            day(2),
        );
        assert_eq!(
            judge(&rows, &Removed::new(), &[]),
            [Status::DependsOnContext]
        );
    }

    #[test]
    fn spoken_forms_of_macros_and_prefixes_are_not_candidates() {
        let commands = "id,phrases,command,command_pwsh,confirm,danger\nstatus,ステータス|状態確認,git status,,auto,false\n";
        let prefixes = "spoken,prefix\nフィックス,[fix]\n";
        let mut phrases = spoken_forms(commands, "phrases");
        phrases.extend(spoken_forms(prefixes, "spoken"));
        assert_eq!(phrases, ["ステータス", "状態確認", "フィックス"]);
        // A blank line before the header, as an editor may leave.
        let spaced = format!("\n\r\n{commands}");
        assert!(intact(&spaced, &["phrases"]));
        assert_eq!(spoken_forms(&spaced, "phrases"), ["ステータス", "状態確認"]);
        let mut rows = Vec::new();
        for n in 0..2 {
            teach(
                &mut rows,
                "状態確認して",
                "statusして",
                &[pair("状態確認", "status", true)],
                day(n),
            );
            teach(
                &mut rows,
                "フィックスコミット",
                "fix commit",
                &[pair("フィックスコミット", "fix commit", true)],
                day(n),
            );
        }
        assert_eq!(
            judge(&rows, &Removed::new(), &phrases),
            [Status::Phrase, Status::Phrase]
        );
        assert_eq!(
            judge(&rows, &Removed::new(), &[]),
            [Status::Candidate, Status::Candidate]
        );
        // A `from` inside a spoken form, and a spoken-form file that can't be
        // read (an empty form): nothing is a candidate.
        let part = vec![row("状態", "state", 2)];
        assert_eq!(judge(&part, &Removed::new(), &phrases), [Status::Phrase]);
        assert_eq!(
            judge(&part, &Removed::new(), &[String::new()]),
            [Status::Phrase]
        );
    }

    fn row(from: &str, to: &str, count: u32) -> Learned {
        Learned {
            from: from.into(),
            to: to.into(),
            count,
            unfixed: 0,
            context_free: true,
            last: day(0),
        }
    }

    #[test]
    fn a_removed_pair_still_makes_its_from_ambiguous() {
        let rows = vec![row("ユーズオース", "useAuth", 3)];
        let removed: Removed = [("ユーズオース".to_string(), "UseAuth".to_string())].into();
        assert_eq!(judge(&rows, &removed, &[]), [Status::Ambiguous]);
        let same: Removed = [("ギット".to_string(), "Git".to_string())].into();
        assert_eq!(judge(&rows, &same, &[]), [Status::Candidate]);
    }

    #[test]
    fn candidates_are_literal_rules_for_text_mode_only() {
        let mut rows = Vec::new();
        for n in 0..2 {
            teach(
                &mut rows,
                "ユーズオース,ドット",
                "useAuth.,ドット",
                &[pair("ユーズオース", "useAuth.", true)],
                day(n),
            );
        }
        teach(
            &mut rows,
            "クラウドコード",
            "Claude Code",
            &[pair("クラウドコード", "Claude Code", true)],
            day(2),
        );
        let rules = candidate_rules(&rows, &Removed::new(), &[]);
        assert_eq!(rules.len(), 1);
        assert_eq!(
            (rules[0].from(), rules[0].to()),
            ("ユーズオース", "useAuth.")
        );
        assert!(rules[0].covers(Mode::Text));
        assert!(!rules[0].covers(Mode::Command));
        assert_eq!(
            replacements::apply(&rules, "ユーズオースだ", Mode::Text),
            "useAuth.だ"
        );
    }

    #[test]
    fn long_pairs_and_pairs_with_line_breaks_or_control_characters_are_dropped() {
        let long = "ア".repeat(MAX_CHARS + 1);
        let fits = "ア".repeat(MAX_CHARS);
        let sent = format!("{long} {fits} ユーズ\nオース ユーズ\u{1b}オース ユーズ\u{2028}オース ユーズ\u{200b}オース ギット");
        let corrected = format!("{sent} x y\nz Git");
        let pairs = [
            pair(&long, "x", true),
            pair("ユーズ\nオース", "useAuth", true),
            pair("ユーズ\u{1b}オース", "useAuth", true),
            pair("ユーズ\u{2028}オース", "useAuth", true),
            pair("ユーズ\u{200b}オース", "useAuth", true),
            pair("ギット", "y\nz", true),
            pair("ギット", "ギット", true),
            pair("ギット", &long, true),
            pair(&fits, "x", true),
        ];
        let corrected = format!("{corrected} {long}");
        let mut rows = Vec::new();
        assert_eq!(teach(&mut rows, &sent, &corrected, &pairs, day(0)), 8);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].from, fits);
    }

    #[test]
    fn a_pair_whose_sides_are_not_in_the_text_is_dropped() {
        let mut rows = Vec::new();
        let pairs = [
            pair("ユーズオース", "useAuth", true),
            pair("ギット", "Git", true),
        ];
        assert_eq!(
            teach(&mut rows, "ギットを使う", "gitを使う", &pairs, day(0)),
            2
        );
        assert!(rows.is_empty());
        // The apply log names the same pairs as the record takes.
        assert!(learnable("ギットを使う", "gitを使う", &pairs).is_empty());
        let spaced = [pair(" ギット ", "Git", true), pair("ギット", "Git", true)];
        assert_eq!(
            learnable("ギットを使う", "Gitを使う", &spaced),
            [("ギット".to_string(), "Git".to_string())]
        );
    }

    fn files(dir: &tempfile::TempDir) -> Files {
        Files {
            corrections: dir.path().join("learned").join("corrections.csv"),
            removed: dir.path().join("learned").join("removed.csv"),
        }
    }

    fn corrected(text: &str, pairs: &[Pair]) -> Correction {
        Correction {
            text: text.into(),
            pairs: pairs.to_vec(),
            rejected: Vec::new(),
        }
    }

    #[test]
    fn the_record_holds_pairs_counts_and_dates_but_no_sentence() {
        let dir = tempfile::tempdir().unwrap();
        let files = files(&dir);
        let sent = "明日の会議でユーズオースの直しを説明します";
        let fixed = "明日の会議でuseAuthの直しを説明します";
        let c = corrected(fixed, &[pair("ユーズオース", "useAuth", true)]);
        record_at(&files, &[], sent, &c, day(0)).unwrap();
        record_at(&files, &[], sent, &c, day(3)).unwrap();
        let text = fs::read_to_string(&files.corrections).unwrap();
        assert_eq!(
            text,
            "from,to,count,unfixed,context_free,last\nユーズオース,useAuth,2,0,true,2026-12-04\n"
        );
        assert!(!text.contains("会議") && !text.contains("説明"));
    }

    #[test]
    fn old_pairs_go_after_three_months_and_removed_pairs_stay() {
        let dir = tempfile::tempdir().unwrap();
        let files = files(&dir);
        let c = corrected(FIXED, &[pair("ユーズオース", "useAuth", true)]);
        record_at(&files, &[], SAID, &c, day(0)).unwrap();
        let g = corrected("Gitを使う", &[pair("ギット", "Git", true)]);
        record_at(&files, &[], "ギットを使う", &g, day(0)).unwrap();
        remove_at(&files, "ギット", "Git", day(0)).unwrap();

        let kept = list_at(&files, &[], day(KEEP_DAYS as u32)).unwrap();
        assert_eq!(kept.entries.len(), 1);
        let other = corrected("srcを開く", &[pair("エスアールシー", "src", true)]);
        record_at(
            &files,
            &[],
            "エスアールシーを開く",
            &other,
            day(KEEP_DAYS as u32 + 1),
        )
        .unwrap();
        let text = fs::read_to_string(&files.corrections).unwrap();
        assert!(!text.contains("ユーズオース"), "{text}");
        assert!(text.contains("エスアールシー"));
        let removed = fs::read_to_string(&files.removed).unwrap();
        assert_eq!(removed, "from,to,removed\nギット,Git,2026-12-01\n");
        // Long after, the removed pair is still not learned again.
        let later = day(KEEP_DAYS as u32 * 3);
        for n in 0..2 {
            record_at(
                &files,
                &[],
                "ギットを使う",
                &g,
                later + chrono::Days::new(n),
            )
            .unwrap();
        }
        assert!(list_at(&files, &[], later)
            .unwrap()
            .entries
            .iter()
            .all(|e| e.from != "ギット"));
    }

    #[test]
    fn a_removed_pair_leaves_the_list_and_is_not_learned_again() {
        let dir = tempfile::tempdir().unwrap();
        let files = files(&dir);
        let c = corrected(FIXED, &[pair("ユーズオース", "useAuth", true)]);
        record_at(&files, &[], SAID, &c, day(0)).unwrap();
        record_at(&files, &[], SAID, &c, day(1)).unwrap();
        assert_eq!(
            list_at(&files, &[], day(1)).unwrap().entries[0].status,
            Status::Candidate
        );
        remove_at(&files, "ユーズオース", "useAuth", day(1)).unwrap();
        let list = list_at(&files, &[], day(1)).unwrap();
        assert!(list.entries.is_empty());
        assert_eq!(
            list.removed,
            [RemovedPair {
                from: "ユーズオース".into(),
                to: "useAuth".into()
            }]
        );
        for n in 2..5 {
            record_at(&files, &[], SAID, &c, day(n)).unwrap();
        }
        assert!(list_at(&files, &[], day(5)).unwrap().entries.is_empty());
        assert!(!fs::read_to_string(&files.corrections)
            .unwrap()
            .contains("ユーズオース"));
    }

    #[test]
    fn unreadable_rows_are_counted_and_skipped() {
        let content = "from,to,count,unfixed,context_free,last\n\
            ユーズオース,useAuth,2,0,true,2026-12-01\n\
            ギット,Git,zero,0,true,2026-12-01\n\
            ギット,Git,1,0,maybe,2026-12-01\n\
            ギット,Git,1,0,true,yesterday\n\
            ギット,ギット,1,0,true,2026-12-01\n\
            \"ギット,Git,1,0,true,2026-12-01\n";
        let (rows, skipped) = parse_corrections(content);
        assert_eq!(rows.len(), 1);
        assert_eq!(skipped, 5);
        let (removed, skipped) = parse_removed("from,to,removed\nギット,Git,\n,Git,\n");
        assert_eq!(removed.len(), 1);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn a_record_with_a_broken_header_or_quote_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let files = files(&dir);
        fs::create_dir_all(files.corrections.parent().unwrap()).unwrap();
        let c = corrected(FIXED, &[pair("ユーズオース", "useAuth", true)]);
        for broken in [
            "frm,to,count,unfixed,context_free,last\nギット,Git,1,0,true,2026-12-01\n",
            "from,to,count,unfixed,context_free,last\nギット,Git,1,0,true,2026-12-01\n\"ギット,Git\n",
        ] {
            fs::write(&files.corrections, broken).unwrap();
            assert!(matches!(
                record_at(&files, &[], SAID, &c, day(0)),
                Err(LearnedError::Damaged { .. })
            ));
            assert_eq!(fs::read_to_string(&files.corrections).unwrap(), broken);
        }
        // A removed list that can't be read stops recording, so nothing
        // removed is learned again.
        fs::remove_file(&files.corrections).unwrap();
        fs::write(&files.removed, "frm,to\nユーズオース,useAuth\n").unwrap();
        assert!(matches!(
            record_at(&files, &[], SAID, &c, day(0)),
            Err(LearnedError::Damaged { .. })
        ));
        assert!(!files.corrections.exists());
    }

    #[test]
    fn a_record_that_is_not_utf8_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let files = files(&dir);
        fs::create_dir_all(files.corrections.parent().unwrap()).unwrap();
        fs::write(&files.corrections, [0xff, 0xfe, 0x00]).unwrap();
        let c = corrected(FIXED, &[pair("ユーズオース", "useAuth", true)]);
        assert!(matches!(
            record_at(&files, &[], SAID, &c, day(0)),
            Err(LearnedError::NotUtf8 { .. })
        ));
        assert_eq!(fs::read(&files.corrections).unwrap(), [0xff, 0xfe, 0x00]);
    }

    #[test]
    fn statuses_are_named_for_each_pair() {
        let mut rows = Vec::new();
        teach(
            &mut rows,
            SAID,
            FIXED,
            &[pair("ユーズオース", "useAuth", true)],
            day(0),
        );
        assert_eq!(
            statuses(&rows),
            [("ユーズオース→useAuth".to_string(), Status::NotYet)]
        );
    }
}
