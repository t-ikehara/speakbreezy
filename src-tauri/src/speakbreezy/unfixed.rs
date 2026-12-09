//! Words the LLM left as they were (docs/speakbreezy/02-architecture.md,
//! "手で足す・直らなかった語から直す"): a suspicious word in what was sent
//! that is still in what came back goes to `learned/unfixed.csv` with how
//! often and when it was last left. The settings page lists them, most often
//! first, and turns one into a rule and a vocabulary word the way adding in
//! bulk does. Only words, counts and dates are kept, never the sentences.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use chrono::{Local, NaiveDate};
use log::{info, warn};
use serde::Serialize;
use specta::Type;
use tauri::AppHandle;

use super::bulk_add::{self, field, BulkAddError, BulkAddResult, Plan};
use super::learned::{
    column, filled_records, read_intact, recordable, replace, resolve, LearnedError, DATE,
    KEEP_DAYS,
};
use super::llm;
use super::suspicious::{self, Known};

const UNFIXED_FILE: &str = "learned/unfixed.csv";
const HEADER: [&str; 3] = ["word", "count", "last"];

/// A word the LLM left, as recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfixed {
    pub word: String,
    pub count: u32,
    pub last: NaiveDate,
}

/// The suspicious words of `sent` still in `corrected`, each once.
pub fn left_words(sent: &str, corrected: &str, known: &Known) -> Vec<String> {
    let before: HashSet<String> = suspicious::find(sent, known)
        .into_iter()
        .map(|s| s.word)
        .collect();
    let mut seen = HashSet::new();
    suspicious::find(corrected, known)
        .into_iter()
        .map(|s| s.word)
        .filter(|w| before.contains(w) && recordable(w) && seen.insert(w.clone()))
        .collect()
}

/// Adds one dictation's words to `rows`, and drops words not left for
/// `KEEP_DAYS`.
pub fn count(rows: &mut Vec<Unfixed>, words: &[String], today: NaiveDate) {
    for word in words {
        match rows.iter_mut().find(|r| r.word == *word) {
            Some(row) => {
                row.count = row.count.saturating_add(1);
                row.last = today;
            }
            None => rows.push(Unfixed {
                word: word.clone(),
                count: 1,
                last: today,
            }),
        }
    }
    prune(rows, today);
}

fn prune(rows: &mut Vec<Unfixed>, today: NaiveDate) {
    rows.retain(|r| (today - r.last).num_days() <= KEEP_DAYS);
}

/// Reads `unfixed.csv`: its rows and how many couldn't be read. Rows for the
/// same word are merged.
pub fn parse(content: &str) -> (Vec<Unfixed>, usize) {
    let mut records = filled_records(content);
    let Some((_, Some(header))) = records.next() else {
        return (Vec::new(), records.count());
    };
    let at = |name| column(&header, name);
    let (Some(word), Some(count), Some(last)) = (at("word"), at("count"), at("last")) else {
        return (Vec::new(), records.count());
    };
    let mut rows: Vec<Unfixed> = Vec::new();
    let mut skipped = 0;
    for (_, fields) in records {
        let row = fields.and_then(|f| {
            let get = |i: usize| f.get(i).map_or("", |v| v.trim());
            let word = get(word);
            if !recordable(word) {
                return None;
            }
            Some(Unfixed {
                word: word.to_string(),
                count: get(count).parse().ok().filter(|&n| n > 0)?,
                last: NaiveDate::parse_from_str(get(last), DATE).ok()?,
            })
        });
        match row {
            Some(row) => match rows.iter_mut().find(|r| r.word == row.word) {
                Some(r) => {
                    r.count = r.count.saturating_add(row.count);
                    r.last = r.last.max(row.last);
                }
                None => rows.push(row),
            },
            None => skipped += 1,
        }
    }
    (rows, skipped)
}

pub fn render(rows: &[Unfixed]) -> String {
    let mut out = HEADER.join(",");
    out.push('\n');
    for r in rows {
        out.push_str(&format!(
            "{},{},{}\n",
            field(&r.word),
            r.count,
            r.last.format(DATE)
        ));
    }
    out
}

/// The record's rows, expired ones dropped, and how many couldn't be read.
/// A file whose header or quotes are broken is left alone.
fn load(path: &Path, today: NaiveDate) -> Result<(Vec<Unfixed>, usize), LearnedError> {
    let (mut rows, skipped) = parse(&read_intact(path, &HEADER)?);
    prune(&mut rows, today);
    Ok((rows, skipped))
}

/// Records `words`; the file isn't touched when there are none.
fn record_at(path: &Path, words: &[String], today: NaiveDate) -> Result<usize, LearnedError> {
    if words.is_empty() {
        return Ok(0);
    }
    let (mut rows, _) = load(path, today)?;
    count(&mut rows, words, today);
    replace(path, &render(&rows))?;
    Ok(rows.len())
}

fn remove_at(path: &Path, word: &str, today: NaiveDate) -> Result<(), LearnedError> {
    let (mut rows, _) = load(path, today)?;
    rows.retain(|r| r.word != word);
    replace(path, &render(&rows))
}

/// One word in the settings list.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UnfixedEntry {
    pub word: String,
    pub count: u32,
    pub last: String,
}

/// The settings list, most often left first, and how many rows couldn't be
/// read.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UnfixedList {
    pub entries: Vec<UnfixedEntry>,
    pub skipped: u32,
}

fn list_at(path: &Path, today: NaiveDate) -> Result<UnfixedList, LearnedError> {
    let (mut rows, skipped) = load(path, today)?;
    rows.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then(b.last.cmp(&a.last))
            .then(a.word.cmp(&b.word))
    });
    Ok(UnfixedList {
        entries: rows
            .into_iter()
            .map(|r| UnfixedEntry {
                word: r.word,
                count: r.count,
                last: r.last.format(DATE).to_string(),
            })
            .collect(),
        skipped: u32::try_from(skipped).unwrap_or(u32::MAX),
    })
}

/// The line adding in bulk gets for a word and how it should be written: a
/// rule and its right side, or only the word when it's written as heard. A
/// line break would make it more than one line, so it's made a control
/// character, which adding in bulk turns away.
pub fn line_for(word: &str, spelling: &str) -> String {
    let spelling = spelling.trim();
    let line = if spelling == word {
        word.to_string()
    } else {
        format!("{word} → {spelling}")
    };
    line.replace(['\r', '\n'], "\u{0}")
}

/// Whether a word is done with once its line was added: nothing turned
/// away, and no rule of the user's that corrects it another way.
pub fn settled(plan: &Plan) -> bool {
    plan.rejected.is_empty() && plan.kept_rules.is_empty()
}

/// Adds `word` as `spelling` says through `add` (adding in bulk, which
/// returns its plan with anything else), then takes it off the list at
/// `path` when that settles it. Returns what `add` did and whether the word
/// is still listed.
fn register_at<T>(
    path: &Path,
    word: &str,
    spelling: &str,
    today: NaiveDate,
    add: impl FnOnce(&str) -> Result<(Plan, T), BulkAddError>,
) -> Result<((Plan, T), bool), BulkAddError> {
    let added = add(&line_for(word, spelling))?;
    let mut listed = true;
    if settled(&added.0) {
        match remove_at(path, word, today) {
            Ok(()) => listed = false,
            Err(e) => warn!("Unfixed words: registered but still listed: {e:?}"),
        }
    }
    Ok((added, listed))
}

/// What registering a word did.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Registered {
    pub result: BulkAddResult,
    /// Still in the list: something was turned away or kept, or the list
    /// couldn't be rewritten.
    pub listed: bool,
}

/// One change to the record at a time.
static WRITING: Mutex<()> = Mutex::new(());

/// Records the words the LLM left in `corrected`. Only counts are logged:
/// the words are what was said.
pub fn record(app: &AppHandle, sent: &str, corrected: &str) {
    let words = left_words(sent, corrected, &llm::terms(app).known);
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let today = Local::now().date_naive();
    match resolve(app, UNFIXED_FILE).and_then(|path| record_at(&path, &words, today)) {
        Ok(rows) => info!(
            "Unfixed words: {} word(s) left this time, {} recorded",
            words.len(),
            rows
        ),
        Err(e) => warn!("Unfixed words: not recorded: {e:?}"),
    }
}

#[tauri::command]
#[specta::specta]
pub fn unfixed_words(app: AppHandle) -> Result<UnfixedList, LearnedError> {
    list_at(&resolve(&app, UNFIXED_FILE)?, Local::now().date_naive())
}

/// Adds a word as `spelling` says, the way adding in bulk does, and takes it
/// off the list when that settles it.
#[tauri::command]
#[specta::specta]
pub fn register_unfixed_word(
    app: AppHandle,
    word: String,
    spelling: String,
) -> Result<Registered, BulkAddError> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let path = crate::portable::resolve_app_data(&app, UNFIXED_FILE).map_err(|e| {
        BulkAddError::Unreadable {
            file: UNFIXED_FILE.to_string(),
            detail: e.to_string(),
        }
    })?;
    let ((_, result), listed) =
        register_at(&path, &word, &spelling, Local::now().date_naive(), |line| {
            bulk_add::add_text(&app, line, false)
        })?;
    info!("Unfixed words: a word was registered");
    Ok(Registered { result, listed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speakbreezy::bulk_add::{add_at, Rejection};
    use crate::speakbreezy::replacements::{self, Mode};
    use crate::speakbreezy::vocabulary;
    use std::fs;

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap() + chrono::Days::new(n.into())
    }

    fn known(terms: &[&str]) -> Known {
        Known::new(terms.iter().copied())
    }

    fn words(items: &[&str]) -> Vec<String> {
        items.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn a_suspicious_word_the_llm_left_counts_and_one_it_fixed_does_not() {
        let sent = "ユーズオースとズスタンドを直す";
        let corrected = "useAuthとズスタンドを直す";
        assert_eq!(
            left_words(sent, corrected, &known(&["useAuth"])),
            ["ズスタンド"]
        );
    }

    #[test]
    fn a_word_left_twice_in_one_dictation_counts_once() {
        let sent = "ズスタンドからズスタンドへ";
        assert_eq!(left_words(sent, sent, &known(&[])), ["ズスタンド"]);
    }

    #[test]
    fn what_the_llm_put_in_is_not_counted() {
        // `Zustand` isn't the user's, but it wasn't in what was sent.
        let sent = "ズスタンドに入れる";
        let corrected = "Zustandに入れる";
        assert!(left_words(sent, corrected, &known(&[])).is_empty());
    }

    #[test]
    fn ordinary_words_and_the_users_terms_are_not_counted() {
        let sent = "テストをサーバーで回すuseAuth";
        assert!(left_words(sent, sent, &known(&["useAuth"])).is_empty());
    }

    #[test]
    fn english_words_and_symbol_readings_left_count() {
        let sent = "lintをスラッシュで切る Lint";
        let left = left_words(sent, sent, &known(&["lint"]));
        assert_eq!(left, ["スラッシュ", "Lint"]);
    }

    #[test]
    fn long_words_and_control_characters_are_not_recorded() {
        let long = "ア".repeat(31);
        let sent = format!("{long}を直す");
        assert!(left_words(&sent, &sent, &known(&[])).is_empty());
        assert!(!recordable("a\u{200B}b"));
    }

    #[test]
    fn counts_add_up_and_words_not_left_for_three_months_go() {
        let mut rows = Vec::new();
        count(&mut rows, &words(&["ズスタンド"]), day(0));
        count(&mut rows, &words(&["ズスタンド", "ヴィテスト"]), day(1));
        assert_eq!(rows[0].count, 2);
        assert_eq!(rows[0].last, day(1));
        assert_eq!(rows[1].count, 1);
        count(
            &mut rows,
            &words(&["ヴィテスト"]),
            day(1 + KEEP_DAYS as u32 + 1),
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].word, "ヴィテスト");
        assert_eq!(rows[0].count, 2);
    }

    #[test]
    fn the_record_keeps_words_counts_and_dates_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("learned").join("unfixed.csv");
        let sent = "明日の会議でズスタンドの話をします";
        let left = left_words(sent, sent, &known(&[]));
        record_at(&path, &left, day(0)).unwrap();
        record_at(&path, &left, day(2)).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text, "word,count,last\nズスタンド,2,2026-12-03\n");
        assert!(!text.contains("会議"));
    }

    #[test]
    fn nothing_left_never_touches_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("learned").join("unfixed.csv");
        record_at(&path, &[], day(0)).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn the_list_is_most_often_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("unfixed.csv");
        record_at(&path, &words(&["ヴィテスト"]), day(0)).unwrap();
        record_at(&path, &words(&["ズスタンド"]), day(1)).unwrap();
        record_at(&path, &words(&["ズスタンド"]), day(2)).unwrap();
        let list = list_at(&path, day(2)).unwrap();
        let order: Vec<(&str, u32)> = list
            .entries
            .iter()
            .map(|e| (e.word.as_str(), e.count))
            .collect();
        assert_eq!(order, [("ズスタンド", 2), ("ヴィテスト", 1)]);
        assert_eq!(list.entries[0].last, "2026-12-03");
    }

    #[test]
    fn unreadable_rows_are_counted_and_a_broken_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("unfixed.csv");
        fs::write(
            &path,
            "\nword,count,last\nズスタンド,2,2026-12-01\nヴィテスト,x,2026-12-01\nズスタンド,1,2026-12-02\n",
        )
        .unwrap();
        let list = list_at(&path, day(2)).unwrap();
        assert_eq!(list.skipped, 1);
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].count, 3);
        assert_eq!(list.entries[0].last, "2026-12-02");

        for broken in [
            "wrd,count,last\nズスタンド,2,2026-12-01\n",
            "word,count,last\nズスタンド,2,2026-12-01\n\"ヴィテスト,1\n",
        ] {
            fs::write(&path, broken).unwrap();
            assert!(matches!(
                record_at(&path, &words(&["ヴィテスト"]), day(2)),
                Err(LearnedError::Damaged { .. })
            ));
            assert_eq!(fs::read_to_string(&path).unwrap(), broken);
        }
    }

    #[test]
    fn a_spelling_makes_a_rule_and_the_same_spelling_only_a_word() {
        assert_eq!(line_for("ズスタンド", " Zustand "), "ズスタンド → Zustand");
        assert_eq!(line_for("Zustand", "Zustand"), "Zustand");
        assert_eq!(
            line_for("ズスタンド", "Supa\nbase"),
            "ズスタンド → Supa\u{0}base"
        );
    }

    /// Registers `word` as `spelling` in the user's files under `dir`, the
    /// way the command does, and returns the plan and the list after.
    fn register(dir: &tempfile::TempDir, word: &str, spelling: &str) -> (Plan, UnfixedList) {
        let user = dir.path().join("user");
        let unfixed = dir.path().join("learned").join("unfixed.csv");
        let ((plan, ()), listed) = register_at(&unfixed, word, spelling, day(0), |line| {
            let plan = add_at(
                &user.join("vocabulary.csv"),
                &user.join("replacements.csv"),
                &[],
                line,
                false,
            )?;
            Ok((plan, ()))
        })
        .unwrap();
        let list = list_at(&unfixed, day(0)).unwrap();
        assert_eq!(listed, list.entries.iter().any(|e| e.word == word));
        (plan, list)
    }

    #[test]
    fn registering_a_word_makes_a_text_rule_and_a_vocabulary_word_and_leaves_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let unfixed = dir.path().join("learned").join("unfixed.csv");
        record_at(&unfixed, &words(&["ズスタンド", "ヴィテスト"]), day(0)).unwrap();

        let (plan, list) = register(&dir, "ズスタンド", "Zustand");
        assert_eq!(plan.rules, [("ズスタンド".into(), "Zustand".into())]);
        assert_eq!(plan.terms, [("Zustand".into(), true)]);
        let words: Vec<&str> = list.entries.iter().map(|e| e.word.as_str()).collect();
        assert_eq!(words, ["ヴィテスト"]);

        let user = dir.path().join("user");
        let rules =
            replacements::parse(&fs::read_to_string(user.join("replacements.csv")).unwrap());
        assert_eq!(rules.rules.len(), 1);
        assert!(rules.rules[0].covers(Mode::Text));
        assert!(!rules.rules[0].covers(Mode::Command));
        assert_eq!(
            replacements::apply(&rules.rules, "ズスタンドに入れる", Mode::Text),
            "Zustandに入れる"
        );
        let (terms, _) =
            vocabulary::parse(&fs::read_to_string(user.join("vocabulary.csv")).unwrap());
        assert_eq!(terms.len(), 1);
        assert_eq!(terms[0].term, "Zustand");
    }

    #[test]
    fn a_word_written_as_heard_becomes_a_vocabulary_word_only() {
        let dir = tempfile::tempdir().unwrap();
        let unfixed = dir.path().join("learned").join("unfixed.csv");
        record_at(&unfixed, &words(&["Zustand"]), day(0)).unwrap();
        let (plan, list) = register(&dir, "Zustand", "Zustand");
        assert!(plan.rules.is_empty());
        assert_eq!(plan.terms, [("Zustand".into(), false)]);
        assert!(list.entries.is_empty());
        assert!(!dir.path().join("user").join("replacements.csv").exists());
    }

    #[test]
    fn a_spelling_turned_away_keeps_the_word_listed_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let unfixed = dir.path().join("learned").join("unfixed.csv");
        record_at(&unfixed, &words(&["ズスタンド"]), day(0)).unwrap();
        for spelling in ["fn x() {}", "Supa\nbase", ""] {
            let (plan, list) = register(&dir, "ズスタンド", spelling);
            assert_eq!(plan.rejected.len(), 1, "{spelling:?}");
            assert!(matches!(
                plan.rejected[0].1,
                Rejection::Code | Rejection::ControlCharacter | Rejection::Malformed
            ));
            assert_eq!(list.entries.len(), 1);
        }
        assert!(!dir.path().join("user").exists());
    }

    #[test]
    fn a_word_the_user_already_corrects_another_way_stays_listed() {
        let dir = tempfile::tempdir().unwrap();
        let user = dir.path().join("user");
        fs::create_dir_all(&user).unwrap();
        fs::write(
            user.join("replacements.csv"),
            "from,to,regex,mode,except,note\nズスタンド,ZuStand,false,text,,\n",
        )
        .unwrap();
        let unfixed = dir.path().join("learned").join("unfixed.csv");
        record_at(&unfixed, &words(&["ズスタンド"]), day(0)).unwrap();
        let (plan, list) = register(&dir, "ズスタンド", "Zustand");
        assert_eq!(plan.kept_rules, [1]);
        assert_eq!(list.entries.len(), 1);
        // The user's rule is kept, but the right side still joins the
        // vocabulary, as adding in bulk does; the page says so.
        assert!(plan.rules.is_empty());
        assert_eq!(plan.terms, [("Zustand".into(), true)]);
        let (terms, _) =
            vocabulary::parse(&fs::read_to_string(user.join("vocabulary.csv")).unwrap());
        assert_eq!(terms.len(), 1);
    }

    #[test]
    fn a_word_written_as_heard_leaves_the_list_even_with_a_rule_for_it() {
        // Written as heard, the line is a word, not a rule: the user's rule
        // isn't looked at, and the word joins the vocabulary as written.
        let dir = tempfile::tempdir().unwrap();
        let user = dir.path().join("user");
        fs::create_dir_all(&user).unwrap();
        fs::write(
            user.join("replacements.csv"),
            "from,to,regex,mode,except,note\nズスタンド,ZuStand,false,text,,\n",
        )
        .unwrap();
        let unfixed = dir.path().join("learned").join("unfixed.csv");
        record_at(&unfixed, &words(&["ズスタンド"]), day(0)).unwrap();
        let (plan, list) = register(&dir, "ズスタンド", "ズスタンド");
        assert_eq!(plan.terms, [("ズスタンド".into(), false)]);
        assert!(list.entries.is_empty());
    }
}
