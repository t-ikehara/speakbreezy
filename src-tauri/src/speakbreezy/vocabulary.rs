//! The vocabulary in layers (project, then the user's, then the standard one
//! bundled with the app) and the hint words chosen from it for the speech
//! model (docs/speakbreezy/02-architecture.md, "ヒント語の選び方").
//!
//! The words in Settings › Replacement rules › Vocabulary (upstream's custom
//! words) count as the user's layer with `hint=true`, after its CSV rows.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use log::info;
use once_cell::sync::Lazy;
use tauri::AppHandle;

use super::layer_file::{
    layer_files, read_cached, report_files, standard_file, Cache, StandardFile,
};
use super::replacements::csv_records;
use super::standard;
use crate::settings::{get_settings, AppSettings};

pub(crate) const USER_FILE: &str = "user/vocabulary.csv";

/// Whisper's room for the vocabulary, in tokens (spike HD-022). transcribe-cpp
/// keeps the words that fit, front first, and drops the rest (HD-023).
pub const WHISPER_TOKEN_CAP: usize = 223;

/// One readable row of `vocabulary.csv`.
#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub term: String,
    /// `true`: always a hint word. `false`: never. `None`: by `count`.
    pub hint: Option<bool>,
    pub count: Option<u32>,
}

/// Reads `vocabulary.csv` (`term,hint,count,note`; RFC 4180, header row,
/// optional BOM). Returns the terms and the 1-based lines that couldn't be
/// read; blank lines are ignored.
pub fn parse(content: &str) -> (Vec<Term>, Vec<usize>) {
    let blank = |fields: &Option<Vec<String>>| {
        fields
            .as_ref()
            .is_some_and(|f| f.iter().all(|v| v.trim().is_empty()))
    };
    let mut records = csv_records(content)
        .into_iter()
        .filter(|(_, fields)| !blank(fields));
    let mut terms = Vec::new();
    let mut skipped = Vec::new();
    let Some((header_line, header)) = records.next() else {
        return (terms, skipped);
    };
    let column = |name: &str| {
        header
            .as_ref()
            .and_then(|names| names.iter().position(|n| n.trim() == name))
    };
    let (Some(term_col), hint_col, count_col) = (column("term"), column("hint"), column("count"))
    else {
        skipped.push(header_line);
        skipped.extend(records.map(|(line, _)| line));
        return (terms, skipped);
    };
    for (line, fields) in records {
        match fields.and_then(|f| row(&f, term_col, hint_col, count_col)) {
            Some(term) => terms.push(term),
            None => skipped.push(line),
        }
    }
    (terms, skipped)
}

fn row(
    fields: &[String],
    term_col: usize,
    hint_col: Option<usize>,
    count_col: Option<usize>,
) -> Option<Term> {
    let get = |column: Option<usize>| column.and_then(|i| fields.get(i)).map_or("", |v| v.trim());
    let term = get(Some(term_col));
    // A line break would split the word in the model's prompt.
    if term.is_empty() || term.contains(['\r', '\n']) {
        return None;
    }
    let hint = match get(hint_col).to_ascii_lowercase().as_str() {
        "" => None,
        "true" => Some(true),
        "false" => Some(false),
        _ => return None,
    };
    let count = match get(count_col) {
        "" => None,
        n => Some(n.parse::<u32>().ok()?),
    };
    Some(Term {
        term: term.to_string(),
        hint,
        count,
    })
}

/// The layers' terms, highest first (project, user, standard), with each term
/// once: the highest layer's row for it wins, and within a layer the first.
/// A blank `hint` says nothing, so it doesn't hide a lower row's `true` or
/// `false`: the first row that sets one decides it, and the term then belongs
/// to that row's layer. Each comes with the index of its layer.
pub fn merge_layers(layers: &[&[Term]]) -> Vec<(usize, Term)> {
    let mut at: HashMap<String, usize> = HashMap::new();
    // A term moved to a lower row leaves `None` where it was.
    let mut merged: Vec<Option<(usize, Term)>> = Vec::new();
    for (layer, terms) in layers.iter().enumerate() {
        for term in terms.iter() {
            let taken = match at.get(&term.term) {
                None => Some(term.clone()),
                Some(&i) => {
                    let blank = matches!(&merged[i], Some((_, first)) if first.hint.is_none());
                    if blank && term.hint.is_some() {
                        merged[i].take().map(|(_, mut first)| {
                            first.hint = term.hint;
                            first
                        })
                    } else {
                        None
                    }
                }
            };
            if let Some(t) = taken {
                at.insert(t.term.clone(), merged.len());
                merged.push(Some((layer, t)));
            }
        }
    }
    merged.into_iter().flatten().collect()
}

/// The hint words, in the order they go to the model:
/// 1. `hint=true`, layer by layer (project, user, standard)
/// 2. `hint` blank, by `count`, most first — the project layer only
/// 3. `hint=false` never
///
/// `project` is the index of the project layer in `merged`, if there is one.
pub fn select_hints(merged: &[(usize, Term)], project: Option<usize>) -> Vec<String> {
    let mut chosen: Vec<&(usize, Term)> = merged
        .iter()
        .filter(|(_, t)| t.hint == Some(true))
        .collect();
    // A term may take its `true` from a lower layer than its first row.
    chosen.sort_by_key(|(layer, _)| *layer);
    let mut hints: Vec<String> = chosen.into_iter().map(|(_, t)| t.term.clone()).collect();
    let mut counted: Vec<&Term> = merged
        .iter()
        .filter(|(layer, t)| Some(*layer) == project && t.hint.is_none())
        .map(|(_, t)| t)
        .collect();
    // Stable: equal counts keep their row order.
    counted.sort_by_key(|t| std::cmp::Reverse(t.count.unwrap_or(0)));
    hints.extend(counted.into_iter().map(|t| t.term.clone()));
    hints
}

/// A rough count of Whisper tokens for a term: a run of ASCII letters and
/// digits per 4 characters, other ASCII 1 each, other characters 2 each (most
/// kana and kanji are 1–3 byte-level tokens). Only for the log; the model's
/// tokenizer decides what fits.
pub fn estimate_tokens(term: &str) -> usize {
    let mut tokens = 0;
    let mut run: usize = 0;
    for c in term.chars() {
        if c.is_ascii_alphanumeric() {
            run += 1;
            continue;
        }
        tokens += run.div_ceil(4);
        run = 0;
        tokens += if c.is_ascii() { 1 } else { 2 };
    }
    tokens + run.div_ceil(4)
}

/// The words past the cap, by the estimate: each word after the first costs
/// its tokens plus 1 for the ", " that joins them, plus 1 for the leading space.
pub fn past_cap(hints: &[String], cap: usize) -> &[String] {
    let mut used = 1;
    for (i, term) in hints.iter().enumerate() {
        used += estimate_tokens(term) + usize::from(i > 0);
        if used > cap {
            return &hints[i..];
        }
    }
    &[]
}

/// Set once a missing standard file has been logged.
static STANDARD_MISSING: AtomicBool = AtomicBool::new(false);

static CACHE: Cache<Term> = Lazy::new(Mutex::default);

/// The settings' custom words as terms of the user's layer, `hint=true`.
pub fn custom_word_terms(custom_words: &[String]) -> impl Iterator<Item = Term> + '_ {
    custom_words.iter().filter_map(|w| {
        let term = w.trim();
        (!term.is_empty()).then(|| Term {
            term: term.to_string(),
            hint: Some(true),
            count: None,
        })
    })
}

/// Each layer's terms, highest first, and the index of the user's layer. The
/// settings' custom words join the user's layer as `hint=true`, after its rows.
fn layer_terms(app: &AppHandle, custom_words: &[String]) -> (Vec<Arc<Vec<Term>>>, usize) {
    let settings = get_settings(app);
    let files = layer_files(
        app,
        USER_FILE,
        &standard::vocabulary_files(&settings),
        &STANDARD_MISSING,
    );
    let mut results = Vec::new();
    let mut layers: Vec<Arc<Vec<Term>>> = files
        .iter()
        .map(|file| {
            let (terms, problem) = read_cached(&CACHE, file, parse);
            results.push((file.label, problem));
            standard::terms_on(file, terms, &settings)
        })
        .collect();
    let off = standard::off_labels(&settings, |g| g.vocabulary);
    results.extend(off.into_iter().map(|label| (label, None)));
    report_files(app, &results);
    let words = custom_word_terms(custom_words);
    let user = match files.iter().position(|f| f.label == USER_FILE) {
        Some(user) => {
            let mut with_words = layers[user].as_ref().clone();
            with_words.extend(words);
            layers[user] = Arc::new(with_words);
            user
        }
        None => {
            layers.insert(0, Arc::new(words.collect()));
            0
        }
    };
    (layers, user)
}

/// Every term of a bundled standard file, on or off, for the list in
/// Settings, and what is wrong with the file if it can't be read whole.
pub(crate) fn standard_terms(
    app: &AppHandle,
    file: &StandardFile,
) -> (Arc<Vec<Term>>, Option<String>) {
    match standard_file(app, file, &STANDARD_MISSING) {
        Some(file) if file.path.exists() => read_cached(&CACHE, &file, parse),
        Some(file) => (Arc::default(), Some(format!("{}: not found", file.label))),
        None => (
            Arc::default(),
            Some(format!("{}: no resource folder", file.1)),
        ),
    }
}

fn merged_layers(app: &AppHandle, custom_words: &[String]) -> (Vec<(usize, Term)>, usize) {
    let (layers, user) = layer_terms(app, custom_words);
    let slices: Vec<&[Term]> = layers.iter().map(|t| t.as_slice()).collect();
    (merge_layers(&slices), user)
}

/// Every term of every layer, with the custom words: the LLM's glossary.
pub fn all_terms(app: &AppHandle, custom_words: &[String]) -> Vec<String> {
    merged_layers(app, custom_words)
        .0
        .into_iter()
        .map(|(_, t)| t.term)
        .collect()
}

fn hint_words(app: &AppHandle, custom_words: &[String]) -> Vec<String> {
    select_hints(&merged_layers(app, custom_words).0, None)
}

/// The hint words the user chose by hand (`hint=true` in their own layer or a
/// custom word), in order.
pub fn manual_hints(merged: &[(usize, Term)], user: usize) -> Vec<String> {
    merged
        .iter()
        .filter(|(layer, t)| *layer == user && t.hint == Some(true))
        .map(|(_, t)| t.term.clone())
        .collect()
}

/// How many of the hint words the user chose by hand don't fit Whisper's
/// room, by the estimate.
pub fn manual_hints_past_cap(app: &AppHandle, custom_words: &[String]) -> usize {
    let (merged, user) = merged_layers(app, custom_words);
    past_cap(&manual_hints(&merged, user), WHISPER_TOKEN_CAP).len()
}

/// The hint words a transcription gets, and those past Whisper's room by the
/// estimate, for the apply log.
pub fn hint_report(app: &AppHandle, custom_words: &[String]) -> (Vec<String>, Vec<String>) {
    let hints = hint_words(app, custom_words);
    let dropped = past_cap(&hints, WHISPER_TOKEN_CAP).to_vec();
    (hints, dropped)
}

/// `settings` with its custom words replaced by the hint words, for one
/// transcription.
pub fn with_hint_words(app: &AppHandle, settings: &AppSettings) -> AppSettings {
    let hints = hint_words(app, &settings.custom_words);
    let dropped = past_cap(&hints, WHISPER_TOKEN_CAP);
    if dropped.is_empty() {
        info!("Hint words: {}", hints.len());
    } else {
        info!(
            "Hint words: {}; about {} may not fit Whisper's {} tokens: {}",
            hints.len(),
            dropped.len(),
            WHISPER_TOKEN_CAP,
            dropped.join(", ")
        );
    }
    let mut settings = settings.clone();
    settings.custom_words = hints;
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "term,hint,count,note\n";

    fn terms(rows: &str) -> Vec<Term> {
        let (terms, skipped) = parse(&format!("{HEADER}{rows}"));
        assert!(skipped.is_empty(), "skipped {skipped:?}");
        terms
    }

    #[test]
    fn reads_the_example_in_the_docs() {
        let parsed = terms(
            "useAuth,true,,Reactフック\npackage.json,,42,\nSuperwhisper,false,,製品名（LLM補正だけで拾う）\n",
        );
        assert_eq!(
            parsed,
            vec![
                Term {
                    term: "useAuth".into(),
                    hint: Some(true),
                    count: None
                },
                Term {
                    term: "package.json".into(),
                    hint: None,
                    count: Some(42)
                },
                Term {
                    term: "Superwhisper".into(),
                    hint: Some(false),
                    count: None
                },
            ]
        );
    }

    #[test]
    fn unreadable_rows_are_skipped_and_counted() {
        let content = concat!(
            "term,hint,count,note\n",
            "ok,,,\n",
            ",true,,\n",
            "bad,maybe,,\n",
            "bad,,many,\n",
            "\n",
            "\"two\nlines\",,,\n",
            "fine,TRUE,7,\n",
        );
        let (parsed, skipped) = parse(content);
        assert_eq!(skipped, vec![3, 4, 5, 7]);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].hint, Some(true));
    }

    #[test]
    fn a_file_without_a_term_column_is_skipped_whole() {
        let (parsed, skipped) = parse("word,hint\na,true\n");
        assert!(parsed.is_empty());
        assert_eq!(skipped, vec![1, 2]);
    }

    #[test]
    fn the_hint_and_count_columns_are_optional() {
        let (parsed, skipped) = parse("note,term\nx,useAuth\n");
        assert!(skipped.is_empty());
        assert_eq!(parsed[0].hint, None);
    }

    #[test]
    fn a_higher_layer_wins_for_the_same_term() {
        let project = terms("Claude,false,,\n");
        let user = terms("Claude,true,,\nGit,true,,\nGit,false,,\n");
        let standard = terms("Git,false,,\nRedis,true,,\n");
        let merged = merge_layers(&[&project, &user, &standard]);
        let names: Vec<_> = merged
            .iter()
            .map(|(l, t)| (*l, t.term.as_str(), t.hint))
            .collect();
        assert_eq!(
            names,
            vec![
                (0, "Claude", Some(false)),
                (1, "Git", Some(true)),
                (2, "Redis", Some(true)),
            ]
        );
    }

    #[test]
    fn hints_are_true_terms_by_layer_then_project_terms_by_count() {
        let project =
            terms("p-true,true,,\np-few,,3,\np-none,,,\np-many,,40,\np-false,false,99,\n");
        let user = terms("u-true,true,,\nu-blank,,100,\n");
        let standard = terms("s-true,true,,\ns-blank,,500,\n");
        let merged = merge_layers(&[&project, &user, &standard]);
        assert_eq!(
            select_hints(&merged, Some(0)),
            vec!["p-true", "u-true", "s-true", "p-many", "p-few", "p-none"]
        );
        // Without a project layer, only the hint=true terms.
        let merged = merge_layers(&[&user, &standard]);
        assert_eq!(select_hints(&merged, None), vec!["u-true", "s-true"]);
    }

    #[test]
    fn equal_counts_keep_their_row_order() {
        let project = terms("b,,5,\na,,5,\nc,,9,\n");
        let merged = merge_layers(&[&project]);
        assert_eq!(select_hints(&merged, Some(0)), vec!["c", "b", "a"]);
    }

    #[test]
    fn a_lower_true_term_hidden_by_a_higher_false_is_not_a_hint() {
        let user = terms("Superwhisper,false,,\n");
        let standard = terms("Superwhisper,true,,\n");
        let merged = merge_layers(&[&user, &standard]);
        assert!(select_hints(&merged, None).is_empty());
    }

    #[test]
    fn a_blank_hint_above_does_not_hide_a_lower_true_or_false() {
        // A note-only row in the user's layer keeps the standard true.
        let user = terms("GitHub,,,メモ\nSuperwhisper,,,\n");
        let standard = terms("Redis,true,,\nGitHub,true,,\nSuperwhisper,false,,\n");
        let merged = merge_layers(&[&user, &standard]);
        assert_eq!(select_hints(&merged, None), vec!["Redis", "GitHub"]);
        // A counted project row keeps the user's true, in the user's place.
        let project = terms("p,true,,\nuseAuth,,3,\nq,,9,\n");
        let user = terms("u,true,,\nuseAuth,true,,\n");
        let merged = merge_layers(&[&project, &user]);
        assert_eq!(
            select_hints(&merged, Some(0)),
            vec!["p", "u", "useAuth", "q"]
        );
        // Within one layer too: a blank CSV row and a true custom word.
        let user = terms("Claude,,,\nClaude,true,,\n");
        assert_eq!(select_hints(&merge_layers(&[&user]), None), vec!["Claude"]);
    }

    #[test]
    fn the_first_row_that_sets_a_hint_decides_and_later_rows_are_ignored() {
        // Blank, blank, then true three layers down.
        let project = terms("x,,5,\n");
        let user = terms("x,,,\n");
        let standard = terms("x,true,,\n");
        let merged = merge_layers(&[&project, &user, &standard]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].0, 2);
        assert_eq!(merged[0].1.hint, Some(true));
        // The count stays the first row's.
        assert_eq!(merged[0].1.count, Some(5));
        // Blank, true, then false: the true decides.
        let project = terms("y,,,\n");
        let user = terms("y,true,,\n");
        let standard = terms("y,false,,\n");
        let merged = merge_layers(&[&project, &user, &standard]);
        assert_eq!(select_hints(&merged, Some(0)), vec!["y"]);
        // Two blanks in one layer, then true.
        let user = terms("z,,,\nz,,,\nz,true,,\n");
        let merged = merge_layers(&[&user]);
        assert_eq!(merged.len(), 1);
        assert_eq!(select_hints(&merged, None), vec!["z"]);
    }

    #[test]
    fn token_estimates() {
        assert_eq!(estimate_tokens("useAuth"), 2);
        assert_eq!(estimate_tokens("package.json"), 4);
        assert_eq!(estimate_tokens("GitHub Actions"), 5);
        assert_eq!(estimate_tokens("クロード"), 8);
    }

    #[test]
    fn words_past_the_cap_are_the_tail() {
        let hints: Vec<String> = ["abcd", "abcd", "abcd"].map(String::from).to_vec();
        // 1 (space) + 1, then +1+1 each: 2, 4, 6.
        assert!(past_cap(&hints, 6).is_empty());
        assert_eq!(past_cap(&hints, 5), &hints[2..]);
        assert_eq!(past_cap(&hints, 1), &hints[..]);
    }
}
