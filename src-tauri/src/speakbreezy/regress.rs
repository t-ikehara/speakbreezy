//! The regression run (`--regress tests/expected.csv`): each test recording
//! goes through what a text-mode dictation does after recording (the model
//! with the app's settings, then the replacement rules and filler removal),
//! and the terms that come out exactly as written are counted. The count
//! rule is the one Phase 0 used (04-decisions, 2026-11-29): exact, and
//! ignoring case. Runs in the headless mode, so it never opens the mic.
//!
//! With `--llm` (or `--llm-always`), each case then goes through LLM
//! correction too, and the run also counts what was sent and the misfires:
//! changes the LLM made that the expected text doesn't have.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::correction::Pair;
use super::llm::{self, Outcome};

use tauri::{AppHandle, Manager};

use crate::cli::CliArgs;
use crate::managers::transcription::TranscriptionManager;
use crate::settings::get_settings;

/// One row of `expected.csv`: `id,text,terms,note`, terms split by `|`.
#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub id: String,
    pub text: String,
    pub terms: Vec<String>,
}

/// The cases, and the line numbers of rows that couldn't be read.
pub fn parse_expected(content: &str) -> (Vec<Case>, Vec<usize>) {
    let mut records = super::replacements::csv_records(content).into_iter();
    let mut cases = Vec::new();
    let mut skipped = Vec::new();
    let Some((_, Some(header))) = records.next() else {
        return (cases, skipped);
    };
    let col = |name: &str| header.iter().position(|h| h.trim() == name);
    let (Some(id_col), Some(text_col), Some(terms_col)) = (col("id"), col("text"), col("terms"))
    else {
        return (cases, skipped);
    };
    for (line, fields) in records {
        let Some(fields) = fields else {
            skipped.push(line);
            continue;
        };
        if fields.iter().all(|f| f.trim().is_empty()) {
            continue;
        }
        let get = |i: usize| fields.get(i).map(|f| f.trim().to_string());
        match (get(id_col), get(text_col), get(terms_col)) {
            (Some(id), Some(text), Some(terms)) if !id.is_empty() => cases.push(Case {
                id,
                text,
                terms: terms
                    .split('|')
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect(),
            }),
            _ => skipped.push(line),
        }
    }
    (cases, skipped)
}

/// Whether each term appears in `text`: exactly, and ignoring case.
pub fn score(text: &str, terms: &[String]) -> Vec<(bool, bool)> {
    let lower = text.to_lowercase();
    terms
        .iter()
        .map(|term| {
            (
                text.contains(term.as_str()),
                lower.contains(&term.to_lowercase()),
            )
        })
        .collect()
}

/// A WAV the app could have saved: 16 kHz mono 16-bit PCM.
fn read_recording(path: &Path) -> Result<Vec<f32>, String> {
    let reader = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    if spec.sample_rate != 16_000
        || spec.channels != 1
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
    {
        return Err(format!(
            "expected 16 kHz mono 16-bit PCM, got {} Hz / {} ch / {}-bit",
            spec.sample_rate, spec.channels, spec.bits_per_sample
        ));
    }
    crate::audio_toolkit::read_wav_samples(path).map_err(|e| e.to_string())
}

/// The LLM's misfires on one case: each applied pair whose right side, with
/// the characters next to it in the pasted text (`after`), the expected text
/// doesn't have, spaces and punctuation aside. So 「Componentsフォルダ」→
/// 「components」 in 「…フォルダにある」 is one: the expected text has no
/// 「componentsに」. At an end of the pasted text, the expected text must end
/// there too. Only applied pairs reach the paste, so nothing else it changed
/// can misfire.
pub fn misfires(expected: &str, after: &str, pairs: &[Pair]) -> usize {
    // Whisper and the expected text often differ in commas and stops.
    let squash = |s: &str| {
        s.chars()
            .filter(|c| !c.is_whitespace() && !"、。，！？,!?".contains(*c))
            .collect::<String>()
    };
    let (expected, after) = (squash(expected), squash(after));
    pairs
        .iter()
        .filter(|p| {
            let to = squash(&p.to);
            !after.match_indices(to.as_str()).any(|(at, _)| {
                // A neighbour another pair put in is judged with that pair.
                let (before_it, after_it) = (&after[..at], &after[at + to.len()..]);
                let others = || pairs.iter().filter(|o| o.to != p.to).map(|o| squash(&o.to));
                let left = (!others().any(|o| before_it.ends_with(&o)))
                    .then(|| before_it.chars().next_back())
                    .flatten();
                let right = (!others().any(|o| after_it.starts_with(&o)))
                    .then(|| after_it.chars().next())
                    .flatten();
                let seen = format!(
                    "{}{to}{}",
                    left.map(String::from).unwrap_or_default(),
                    right.map(String::from).unwrap_or_default()
                );
                // At an end of the pasted text, the expected text must end there too.
                match (before_it.is_empty(), after_it.is_empty()) {
                    (true, true) => expected == seen,
                    (true, false) => expected.starts_with(&seen),
                    (false, true) => expected.ends_with(&seen),
                    (false, false) => expected.contains(&seen),
                }
            })
        })
        .count()
}

/// What the LLM did with one case.
struct LlmRow {
    /// "sent", "not sent" or "failed: …".
    status: String,
    waited: Option<Duration>,
    misfires: usize,
}

struct Row {
    id: String,
    expected: String,
    text: Option<String>,
    error: Option<String>,
    exact: usize,
    ignore_case: usize,
    missed: Vec<String>,
    llm: Option<LlmRow>,
}

/// The middle of the waits, or zero for none.
fn median(waits: &mut [Duration]) -> Duration {
    waits.sort_unstable();
    waits.get(waits.len() / 2).copied().unwrap_or_default()
}

/// Runs the test set and prints the counts. Returns a process exit code
/// (0 ok, 1 runtime failure, 2 bad input).
pub fn run(app: &AppHandle, expected: &Path, args: &CliArgs) -> i32 {
    let content = match std::fs::read_to_string(expected) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: cannot read {}: {}", expected.display(), e);
            return 2;
        }
    };
    let (cases, skipped) = parse_expected(&content);
    if cases.is_empty() {
        eprintln!(
            "error: no test cases in {} (needs the columns id, text, terms)",
            expected.display()
        );
        return 2;
    }
    let audio_dir: PathBuf = args.audio_dir.clone().unwrap_or_else(|| {
        expected
            .parent()
            .unwrap_or(Path::new("."))
            .join("audio")
            .join("int")
    });

    let tm = app.state::<Arc<TranscriptionManager>>();
    let settings = get_settings(app);
    let model_id = args
        .model
        .clone()
        .unwrap_or_else(|| settings.selected_model.clone());
    if model_id.is_empty() {
        eprintln!("error: no model selected (pass --model or pick one in the app)");
        return 2;
    }
    let use_llm = args.llm || args.llm_always || args.llm_dry_run;
    // No config in a dry run: nothing is sent.
    let llm_setup = if use_llm {
        let config = if args.llm_dry_run {
            None
        } else {
            let key = settings
                .post_process_api_keys
                .get(llm::PROVIDER_ID)
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty());
            let Some(key) = key else {
                eprintln!("error: --llm needs the Anthropic API key in the app's LLM settings");
                return 2;
            };
            Some(llm::config(key))
        };
        Some((config, llm::terms(app)))
    } else {
        None
    };
    if let Err(e) = tm.load_model_with_device(&model_id, args.device_index) {
        eprintln!("error: load_model('{}') failed: {}", model_id, e);
        return 1;
    }

    let mut rows = Vec::new();
    for case in &cases {
        let wav = audio_dir.join(format!("{}.wav", case.id));
        let mut row = Row {
            id: case.id.clone(),
            expected: case.text.clone(),
            text: None,
            error: None,
            exact: 0,
            ignore_case: 0,
            missed: case.terms.clone(),
            llm: None,
        };
        let result = read_recording(&wav)
            .map_err(|e| format!("{}: {}", wav.display(), e))
            .and_then(|samples| {
                if !tm.is_model_loaded() {
                    tm.load_model_with_device(&model_id, args.device_index)
                        .map_err(|e| e.to_string())?;
                }
                tm.transcribe(samples).map_err(|e| e.to_string())
            });
        match result {
            Ok(raw) => {
                let mut text = super::replacements::apply_to_dictation(app, &raw);
                if let Some((config, terms)) = &llm_setup {
                    let llm_row = match (llm::should_send(terms, &text, args.llm_always), config) {
                        (Err(_), _) => LlmRow {
                            status: "not sent".into(),
                            waited: None,
                            misfires: 0,
                        },
                        (Ok(()), None) => {
                            let words: Vec<String> = super::suspicious::find(&text, &terms.known)
                                .into_iter()
                                .map(|s| s.word)
                                .collect();
                            LlmRow {
                                status: format!("would send: {}", words.join(", ")),
                                waited: None,
                                misfires: 0,
                            }
                        }
                        (Ok(()), Some(config)) => {
                            let started = Instant::now();
                            let (after, outcome) =
                                tauri::async_runtime::block_on(llm::send(config, terms, &text));
                            let waited = Some(started.elapsed());
                            let row = match &outcome {
                                Outcome::Corrected(c) => LlmRow {
                                    status: "sent".into(),
                                    waited,
                                    misfires: misfires(&case.text, &after, &c.pairs),
                                },
                                Outcome::Failed(why) => LlmRow {
                                    status: format!("failed: {why:?}"),
                                    waited,
                                    misfires: 0,
                                },
                                Outcome::Off | Outcome::NoKey | Outcome::NotSent => LlmRow {
                                    status: "not sent".into(),
                                    waited: None,
                                    misfires: 0,
                                },
                            };
                            text = after;
                            row
                        }
                    };
                    row.llm = Some(llm_row);
                }
                let hits = score(&text, &case.terms);
                row.exact = hits.iter().filter(|h| h.0).count();
                row.ignore_case = hits.iter().filter(|h| h.1).count();
                row.missed = case
                    .terms
                    .iter()
                    .zip(&hits)
                    .filter(|(_, h)| !h.1)
                    .map(|(t, _)| t.clone())
                    .collect();
                row.text = Some(text);
            }
            Err(e) => row.error = Some(e),
        }
        rows.push(row);
    }

    let hint_words = super::vocabulary::with_hint_words(app, &settings)
        .custom_words
        .len();
    let total: usize = cases.iter().map(|c| c.terms.len()).sum();
    let exact: usize = rows.iter().map(|r| r.exact).sum();
    let ignore_case: usize = rows.iter().map(|r| r.ignore_case).sum();
    let failed = rows.iter().filter(|r| r.error.is_some()).count();

    // What the LLM did, over the cases it saw.
    let llm_summary = use_llm.then(|| {
        let with = |status: &'static str| {
            rows.iter()
                .filter(move |r| r.llm.as_ref().is_some_and(|l| l.status.starts_with(status)))
        };
        let mut waits: Vec<Duration> = rows
            .iter()
            .filter_map(|r| r.llm.as_ref().and_then(|l| l.waited))
            .collect();
        let longest = waits.iter().max().copied().unwrap_or_default();
        let middle = median(&mut waits);
        let not_sent_terms: usize = with("not sent")
            .map(|r| r.exact)
            .sum::<usize>();
        let not_sent_total: usize = with("not sent")
            .filter_map(|r| cases.iter().find(|c| c.id == r.id))
            .map(|c| c.terms.len())
            .sum();
        serde_json::json!({
            "model": llm::MODEL,
            "always": args.llm_always,
            "sent": with("sent").count() + with("would send").count(),
            "not_sent": with("not sent").count(),
            "failed": with("failed").count(),
            "median_ms": middle.as_millis(),
            "max_ms": longest.as_millis(),
            "misfires": rows.iter().filter_map(|r| r.llm.as_ref()).map(|l| l.misfires).sum::<usize>(),
            "not_sent_exact": not_sent_terms,
            "not_sent_terms": not_sent_total,
        })
    });

    if args.json {
        let cases_json: Vec<_> = rows
            .iter()
            .map(|r| {
                serde_json::json!({
                    "id": r.id,
                    "expected": r.expected,
                    "text": r.text,
                    "error": r.error,
                    "exact": r.exact,
                    "ignore_case": r.ignore_case,
                    "missed": r.missed,
                    "llm": r.llm.as_ref().map(|l| serde_json::json!({
                        "status": l.status,
                        "ms": l.waited.map(|w| w.as_millis()),
                        "misfires": l.misfires,
                    })),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "model": model_id,
                "hint_words": hint_words,
                "terms": total,
                "exact": exact,
                "ignore_case": ignore_case,
                "failed": failed,
                "skipped_lines": skipped,
                "llm": llm_summary,
                "cases": cases_json,
            })
        );
    } else {
        println!(
            "model={} hint_words={} cases={}",
            model_id,
            hint_words,
            cases.len()
        );
        for r in &rows {
            match (&r.text, &r.error) {
                (_, Some(e)) => println!("{}  error: {}", r.id, e),
                (Some(text), None) => {
                    println!("{}  {}/{}  {}", r.id, r.exact, r.ignore_case, text);
                    if !r.missed.is_empty() {
                        println!("      missed: {}", r.missed.join(", "));
                    }
                    if let Some(l) = &r.llm {
                        let waited = l
                            .waited
                            .map(|w| format!(" {}ms", w.as_millis()))
                            .unwrap_or_default();
                        println!("      llm: {}{} misfires={}", l.status, waited, l.misfires);
                    }
                }
                (None, None) => {}
            }
        }
        println!(
            "terms: {}/{} exact, {}/{} ignoring case",
            exact, total, ignore_case, total
        );
        if let Some(s) = &llm_summary {
            println!(
                "llm: sent={} not_sent={} failed={} median={}ms max={}ms misfires={} not_sent_terms={}/{}",
                s["sent"], s["not_sent"], s["failed"], s["median_ms"], s["max_ms"],
                s["misfires"], s["not_sent_exact"], s["not_sent_terms"]
            );
        }
        if !skipped.is_empty() {
            println!("skipped lines in {}: {:?}", expected.display(), skipped);
        }
    }
    if failed > 0 {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(from: &str, to: &str) -> Pair {
        Pair {
            from: from.into(),
            to: to.into(),
            context_free: true,
        }
    }

    #[test]
    fn a_term_fixed_as_expected_is_no_misfire() {
        let expected = "useAuth のテストを直す";
        let after = "useAuthのテストを直す";
        assert_eq!(
            misfires(expected, after, &[pair("ユーズオース", "useAuth")]),
            0
        );
        // Spaces around a fixed word don't count.
        let after = "useAuth のテストを直す";
        assert_eq!(
            misfires(expected, after, &[pair("ユーズオース", "useAuth ")]),
            0
        );
    }

    #[test]
    fn an_ordinary_word_turned_english_is_a_misfire() {
        let expected = "テストが終わったら、レビューをお願いします。";
        let after = "testが終わったら、レビューをお願いします。";
        assert_eq!(misfires(expected, after, &[pair("テスト", "test")]), 1);
    }

    #[test]
    fn a_word_lost_along_with_a_term_is_a_misfire() {
        let expected = "srcのcomponentsフォルダにある";
        let lost = pair("Componentsフォルダ", "components");
        assert_eq!(misfires(expected, "Sourceのcomponentsにある", &[lost]), 1);
        let fixed = pair("Components", "components");
        let after = "Sourceのcomponentsフォルダにある";
        assert_eq!(misfires(expected, after, &[fixed]), 0);
        // Two fixed terms side by side are no misfire.
        let expected = "Docker Composeで立ち上げて";
        let pairs = [pair("ドッカー", "Docker"), pair("コンポーズ", "Compose")];
        assert_eq!(misfires(expected, "Docker Composeで立ち上げて", &pairs), 0);
        // Only the wrong one of two side by side is.
        let expected = "develop ブランチを最新にしてから";
        let pairs = [pair("Develop", "develop"), pair("Branch", "branch")];
        assert_eq!(
            misfires(expected, "develop branchを最新にしてから", &pairs),
            1
        );
        // A comma only one of them has doesn't count.
        let expected = "最新にしてから、feature/login を切って";
        let pairs = [pair("feature.com.login", "feature/login")];
        assert_eq!(
            misfires(expected, "最新にしてからfeature/loginを切って", &pairs),
            0
        );
        // A word lost at an end of the text is one too.
        let lost = [pair("タイプスクリプトファイル", "TypeScript")];
        assert_eq!(
            misfires("これはTypeScriptファイル。", "これはTypeScript。", &lost),
            1
        );
        let lost = [pair("エスアールシーコンポーネント", "components")];
        assert_eq!(
            misfires("srcのcomponentsを開く", "componentsを開く", &lost),
            1
        );
        let fixed = [pair("タイプスクリプト", "TypeScript")];
        assert_eq!(
            misfires("これはTypeScript。", "これはTypeScript", &fixed),
            0
        );
        assert_eq!(misfires("TypeScriptを使う", "TypeScriptを使う", &fixed), 0);
    }

    #[test]
    fn reads_cases_with_terms() {
        let csv = "id,text,terms,note\nT01,\"a, b\",useAuth|Authorization,\nT02,x,  lint | format ,note\n";
        let (cases, skipped) = parse_expected(csv);
        assert!(skipped.is_empty());
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].text, "a, b");
        assert_eq!(cases[0].terms, vec!["useAuth", "Authorization"]);
        assert_eq!(cases[1].terms, vec!["lint", "format"]);
    }

    #[test]
    fn skips_broken_rows_and_blank_lines() {
        let csv = "id,text,terms\nT01,ok,a\n\nT02,\"unclosed,b\n";
        let (cases, skipped) = parse_expected(csv);
        assert_eq!(cases.len(), 1);
        assert_eq!(skipped, vec![4]);
    }

    #[test]
    fn needs_the_columns() {
        let (cases, _) = parse_expected("id,text\nT01,x\n");
        assert!(cases.is_empty());
    }

    #[test]
    fn counts_exact_and_ignoring_case() {
        let terms = vec!["CLAUDE.md".to_string(), "Claude Code".to_string()];
        assert_eq!(
            score("claude.md を Claude Code で", &terms),
            vec![(false, true), (true, true)]
        );
        assert_eq!(score("クロードコード", &terms), vec![(false, false); 2]);
    }
}
