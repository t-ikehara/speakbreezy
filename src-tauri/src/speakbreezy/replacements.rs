//! Replacement rules in layers (project, then the user's, then the standard
//! ones bundled with the app) and Japanese filler removal, applied to a
//! transcription right after it comes back and before post-processing
//! (docs/speakbreezy/02-architecture.md, "置換ルールの適用規則").

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use log::{info, warn};
use once_cell::sync::Lazy;
use regex::{Captures, Regex};
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};

use crate::notices::{self, Notice, NoticeCode, NoticeSource};
use crate::settings::get_settings;

/// Where the user's rules live, under the app data folder.
const USER_RULES_FILE: &str = "user/replacements.csv";

/// The standard rules bundled with the app, and how the notice names them.
const STANDARD_RULES_FILE: &str = "resources/speakbreezy/standard/replacements.csv";
const STANDARD_RULES_LABEL: &str = "standard/replacements.csv";

/// Which dictation mode a rule applies to (the `mode` column).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Both,
    Text,
    Command,
}

impl Mode {
    fn covers(self, mode: Mode) -> bool {
        self == Mode::Both || self == mode
    }

    /// The modes left of `self` once `taken` is someone else's.
    fn without(self, taken: Mode) -> Option<Mode> {
        match (self, taken) {
            (_, Mode::Both) => None,
            (Mode::Both, Mode::Text) => Some(Mode::Command),
            (Mode::Both, Mode::Command) => Some(Mode::Text),
            (mode, taken) if mode == taken => None,
            (mode, _) => Some(mode),
        }
    }
}

/// One readable row of `replacements.csv`.
#[derive(Debug, Clone)]
pub struct Rule {
    /// `from` as written: a lower layer's rule with the same one loses.
    key: String,
    pattern: Regex,
    to: String,
    /// `regex` was false: `to` is inserted as written, `$1` and all.
    literal: bool,
    mode: Mode,
    /// A match inside one of these words is left alone.
    except: Vec<String>,
}

/// The rules a file holds, and the 1-based lines that couldn't be read.
#[derive(Debug, Default)]
pub struct Parsed {
    pub rules: Vec<Rule>,
    pub skipped: Vec<usize>,
}

/// Reads `replacements.csv` (RFC 4180, header row, optional BOM). Rows that
/// can't be read are skipped and their lines recorded; blank lines are ignored.
pub fn parse(content: &str) -> Parsed {
    let blank = |fields: &Option<Vec<String>>| {
        fields
            .as_ref()
            .is_some_and(|f| f.iter().all(|v| v.trim().is_empty()))
    };
    let mut records = csv_records(content)
        .into_iter()
        .filter(|(_, fields)| !blank(fields));
    let mut parsed = Parsed::default();
    let Some((header_line, header)) = records.next() else {
        return parsed;
    };
    let columns = header.map(|names| {
        let index = |name: &str| names.iter().position(|n| n.trim() == name);
        Columns {
            from: index("from"),
            to: index("to"),
            regex: index("regex"),
            mode: index("mode"),
            except: index("except"),
        }
    });
    // Without a `to` column every rule would delete what it matches.
    let Some(columns) = columns.filter(|c| c.from.is_some() && c.to.is_some()) else {
        parsed.skipped.push(header_line);
        parsed.skipped.extend(records.map(|(line, _)| line));
        return parsed;
    };
    for (line, fields) in records {
        match fields.and_then(|f| columns.rule(&f)) {
            Some(rule) => parsed.rules.push(rule),
            None => parsed.skipped.push(line),
        }
    }
    parsed
}

struct Columns {
    from: Option<usize>,
    to: Option<usize>,
    regex: Option<usize>,
    mode: Option<usize>,
    except: Option<usize>,
}

impl Columns {
    fn rule(&self, fields: &[String]) -> Option<Rule> {
        let get = |column: Option<usize>| {
            column
                .and_then(|i| fields.get(i))
                .map_or("", String::as_str)
        };
        let from = get(self.from);
        let to = get(self.to);
        // A line break in `to` would reach a terminal as Enter until the
        // newline task replaces it (03-roadmap.md).
        if from.trim().is_empty() || to.contains(['\r', '\n']) {
            return None;
        }
        let literal = match get(self.regex).trim().to_ascii_lowercase().as_str() {
            "" | "false" => true,
            "true" => false,
            _ => return None,
        };
        let mode = match get(self.mode).trim().to_ascii_lowercase().as_str() {
            "" | "both" => Mode::Both,
            "text" => Mode::Text,
            "command" => Mode::Command,
            _ => return None,
        };
        let source = if literal {
            regex::escape(from)
        } else {
            from.to_string()
        };
        let pattern = Regex::new(&source).ok()?;
        let except = get(self.except)
            .split('|')
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(String::from)
            .collect();
        Some(Rule {
            key: from.to_string(),
            pattern,
            to: to.to_string(),
            literal,
            mode,
            except,
        })
    }
}

/// Splits CSV text into records, each with the line it starts on. A record
/// that breaks RFC 4180 (an unclosed quote, a quote inside an unquoted field,
/// text after a closing quote) comes back as `None`.
pub(crate) fn csv_records(content: &str) -> Vec<(usize, Option<Vec<String>>)> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut chars = content.chars().peekable();
    let mut records = Vec::new();
    let mut line = 1;
    while chars.peek().is_some() {
        let start = line;
        let mut fields = Vec::new();
        let mut ok = true;
        loop {
            let mut field = String::new();
            let quoted = chars.peek() == Some(&'"');
            if quoted {
                chars.next();
                let mut closed = false;
                while let Some(c) = chars.next() {
                    if c == '"' {
                        if chars.peek() == Some(&'"') {
                            chars.next();
                            field.push('"');
                        } else {
                            closed = true;
                            break;
                        }
                    } else {
                        if c == '\n' {
                            line += 1;
                        }
                        field.push(c);
                    }
                }
                ok &= closed;
            }
            while let Some(&c) = chars.peek() {
                if matches!(c, ',' | '\n' | '\r') {
                    break;
                }
                // Text after a closing quote, or a quote in an unquoted field.
                if quoted || c == '"' {
                    ok = false;
                }
                field.push(c);
                chars.next();
            }
            fields.push(field);
            match chars.next() {
                Some(',') => continue,
                Some('\r') => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    line += 1;
                }
                Some('\n') => line += 1,
                _ => {}
            }
            break;
        }
        records.push((start, ok.then_some(fields)));
    }
    records
}

/// Applies, in order, the rules for `mode`.
pub fn apply<'a>(rules: impl IntoIterator<Item = &'a Rule>, text: &str, mode: Mode) -> String {
    rules
        .into_iter()
        .filter(|rule| rule.mode.covers(mode))
        .fold(text.to_string(), |text, rule| apply_rule(rule, &text))
}

/// The rules of every layer, highest first (project, user, standard), in the
/// order they apply: layer by layer, each in row order. Where a higher layer
/// has a rule with the same `from`, the higher one wins for the modes it
/// covers: a lower `both` rule under a higher `command` one is left for
/// text mode only.
pub fn merge_layers(layers: &[&[Rule]]) -> Vec<Rule> {
    let mut merged: Vec<Rule> = Vec::new();
    for layer in layers {
        let higher: Vec<(String, Mode)> = merged
            .iter()
            .map(|rule| (rule.key.clone(), rule.mode))
            .collect();
        for rule in layer.iter() {
            let left = higher
                .iter()
                .filter(|(key, _)| *key == rule.key)
                .try_fold(rule.mode, |mode, (_, taken)| mode.without(*taken));
            if let Some(mode) = left {
                merged.push(Rule {
                    mode,
                    ..rule.clone()
                });
            }
        }
    }
    merged
}

fn apply_rule(rule: &Rule, text: &str) -> String {
    let protected: Vec<Range<usize>> = rule
        .except
        .iter()
        .flat_map(|word| text.match_indices(word.as_str()))
        .map(|(start, word)| start..start + word.len())
        .collect();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for caps in rule.pattern.captures_iter(text) {
        let Some(m) = caps.get(0) else { continue };
        // An empty match (`^`, `x*`) would add text where nothing was said.
        if m.is_empty()
            || protected
                .iter()
                .any(|r| r.start <= m.start() && m.end() <= r.end)
        {
            continue;
        }
        out.push_str(&text[last..m.start()]);
        insert_replacement(rule, &caps, &mut out);
        last = m.end();
    }
    out.push_str(&text[last..]);
    out
}

fn insert_replacement(rule: &Rule, caps: &Captures, out: &mut String) {
    if rule.literal {
        out.push_str(&rule.to);
    } else {
        caps.expand(&rule.to, out);
    }
}

const SENTENCE_ENDS: [char; 7] = ['。', '．', '.', '！', '？', '!', '?'];
const COMMAS: [char; 3] = ['、', '，', ','];

/// One Japanese filler, whole: what comes before it (the start of the text,
/// punctuation or a space) and after it (a comma, a sentence end, a space or
/// the end) are captured, since the regex crate has no lookaround (HD-030).
static JAPANESE_FILLER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(^|[、。，．,.！？!?]\s*|\s+)(えー+っ?と?ー*|えっとー*|ええと|あのー+|あの|うーんと?|んー+と?)([、，,]\s*|[。．！？!?]\s*|\.(?:\s+|$)|\s+|$)",
    )
    .expect("the filler pattern is valid")
});

/// Removes Japanese fillers (「えーと」「あのー」…), which Handy's own filler
/// removal doesn't know (spike HD-021, HD-026).
pub fn remove_japanese_fillers(text: &str) -> String {
    let mut text = text.to_string();
    // Fillers in a row share the punctuation between them, so a pass takes
    // every other one.
    loop {
        let len = text.len();
        let next = JAPANESE_FILLER
            .replace_all(&text, |c: &Captures| {
                let (before, filler, after) = (&c[1], &c[2], &c[3]);
                // Bare 「あの」 is a word ("that"); only 「あの、」 is a filler.
                if filler == "あの" && !after.starts_with(COMMAS) {
                    return c[0].to_string();
                }
                let before_ends = before.starts_with(SENTENCE_ENDS);
                if after.starts_with(SENTENCE_ENDS) {
                    // At the start or after a sentence, 「えー。」 goes with its
                    // full stop; after a comma (「…です、えー。」) the stop stays.
                    return if before.is_empty() || before_ends {
                        before.to_string()
                    } else {
                        after.to_string()
                    };
                }
                let at_end = c.get(0).is_some_and(|m| m.end() == len);
                if at_end && !before_ends {
                    // 「…です、えーと、」: the comma before it goes too.
                    return String::new();
                }
                before.to_string()
            })
            .into_owned();
        if next == text {
            return text;
        }
        text = next;
    }
}

/// What a text-mode dictation pastes: the rules of every layer, then filler
/// removal when the Remove Filler Words setting is on.
pub fn apply_to_dictation(app: &AppHandle, text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let layers = layer_rules(app);
    let slices: Vec<&[Rule]> = layers.iter().map(|rules| rules.as_slice()).collect();
    let replaced = apply(&merge_layers(&slices), text, Mode::Text);
    let filler_removal = get_settings(app).filler_word_removal_enabled;
    finish(replaced, filler_removal)
}

/// Filler removal, then nothing at all if removing fillers left only
/// punctuation and spaces. A rule's own output (`/`, `→`) is kept.
fn finish(text: String, filler_removal: bool) -> String {
    if !filler_removal {
        return text;
    }
    let removed = remove_japanese_fillers(&text);
    let only_punctuation = removed
        .chars()
        .all(|c| SENTENCE_ENDS.contains(&c) || COMMAS.contains(&c) || c.is_whitespace());
    if removed != text && only_punctuation {
        String::new()
    } else {
        removed
    }
}

/// Set once the missing standard file has been logged.
static STANDARD_MISSING: AtomicBool = AtomicBool::new(false);

/// A layer's file, as the notice names it.
struct LayerFile {
    label: &'static str,
    path: PathBuf,
}

/// The layers' files, highest first. The project layer joins in front when a
/// project can be chosen (03-roadmap.md, Phase 2).
fn layer_files(app: &AppHandle) -> Vec<LayerFile> {
    let mut files = Vec::new();
    match crate::portable::resolve_app_data(app, USER_RULES_FILE) {
        Ok(path) => files.push(LayerFile {
            label: USER_RULES_FILE,
            path,
        }),
        Err(e) => warn!("No app data folder for replacement rules: {e}"),
    }
    match app
        .path()
        .resolve(STANDARD_RULES_FILE, BaseDirectory::Resource)
    {
        Ok(path) => {
            if !path.exists() && !STANDARD_MISSING.swap(true, Ordering::Relaxed) {
                warn!(
                    "The bundled standard replacement rules are missing: {}",
                    path.display()
                );
            }
            files.push(LayerFile {
                label: STANDARD_RULES_LABEL,
                path,
            });
        }
        Err(e) => warn!("No resource folder for the standard replacement rules: {e}"),
    }
    files
}

/// Each layer's rules, highest first. Reading the files reports skipped
/// lines, or clears that report once none are left.
fn layer_rules(app: &AppHandle) -> Vec<Arc<Vec<Rule>>> {
    let mut problems = Vec::new();
    let rules = layer_files(app)
        .iter()
        .map(|file| {
            let (rules, problem) = file_rules(file);
            problems.extend(problem);
            rules
        })
        .collect();
    report(app, (!problems.is_empty()).then(|| problems.join(" / ")));
    rules
}

/// A file's rules as they were when read.
struct Cache {
    stamp: Option<(Option<SystemTime>, u64)>,
    rules: Arc<Vec<Rule>>,
    problem: Option<String>,
}

static CACHE: Lazy<Mutex<HashMap<PathBuf, Cache>>> = Lazy::new(|| Mutex::new(HashMap::new()));

/// The detail of the notice last raised, so a file that keeps failing to
/// open doesn't pop the same notice on every dictation.
static REPORTED: Mutex<Option<String>> = Mutex::new(None);

fn report(app: &AppHandle, problem: Option<String>) {
    let mut reported = REPORTED.lock().unwrap_or_else(PoisonError::into_inner);
    if *reported == problem {
        return;
    }
    match &problem {
        Some(detail) => {
            warn!("Replacement rules skipped: {detail}");
            notices::raise_without_overlay(
                app,
                Notice::new(NoticeCode::ReplacementsSkipped, NoticeSource::Rules)
                    .with_detail(detail.clone()),
            );
        }
        None => notices::clear(app, NoticeSource::Rules),
    }
    *reported = problem;
}

/// The rules in one layer's file, read again only when the file changed, and
/// what to tell the user about it. A missing file has no rules.
fn file_rules(file: &LayerFile) -> (Arc<Vec<Rule>>, Option<String>) {
    let stamp = fs::metadata(&file.path)
        .ok()
        .map(|meta| (meta.modified().ok(), meta.len()));
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(cached) = cache.get(&file.path) {
        if cached.stamp == stamp {
            return (Arc::clone(&cached.rules), cached.problem.clone());
        }
    }
    let (rules, problem) = match stamp.map(|_| fs::read(&file.path)) {
        None => (Vec::new(), None),
        Some(Ok(bytes)) => rules_from_bytes(file.label, bytes),
        Some(Err(e)) => {
            // A file being saved can fail to open: keep the rules read before
            // and try again on the next dictation.
            let problem = Some(format!("{}: {e}", file.label));
            let rules = cache
                .get(&file.path)
                .map_or_else(Arc::default, |cached| Arc::clone(&cached.rules));
            return (rules, problem);
        }
    };
    info!(
        "Loaded {} replacement rule(s) from {}",
        rules.len(),
        file.path.display()
    );
    let rules = Arc::new(rules);
    cache.insert(
        file.path.clone(),
        Cache {
            stamp,
            rules: Arc::clone(&rules),
            problem: problem.clone(),
        },
    );
    (rules, problem)
}

/// The rules in a file's bytes, and what to tell the user if any were skipped.
fn rules_from_bytes(name: &str, bytes: Vec<u8>) -> (Vec<Rule>, Option<String>) {
    let content = match String::from_utf8(bytes) {
        Ok(content) => content,
        Err(e) => return (Vec::new(), Some(format!("{name}: {e}"))),
    };
    let parsed = parse(&content);
    let problem = (!parsed.skipped.is_empty()).then(|| skipped_detail(name, &parsed.skipped));
    (parsed.rules, problem)
}

/// `replacements.csv (2): 3, 7` — how many lines were skipped, and which.
fn skipped_detail(name: &str, lines: &[usize]) -> String {
    let list: Vec<String> = lines.iter().map(usize::to_string).collect();
    format!("{name} ({}): {}", lines.len(), list.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "from,to,regex,mode,except,note\n";

    fn rules(rows: &str) -> Vec<Rule> {
        let parsed = parse(&format!("{HEADER}{rows}"));
        assert!(parsed.skipped.is_empty(), "skipped {:?}", parsed.skipped);
        parsed.rules
    }

    fn text_mode(rows: &str, text: &str) -> String {
        apply(&rules(rows), text, Mode::Text)
    }

    #[test]
    fn literal_rule_replaces_every_match() {
        assert_eq!(
            text_mode("ギットハブ,GitHub,false,both,,\n", "ギットハブとギットハブ"),
            "GitHubとGitHub"
        );
    }

    #[test]
    fn literal_rule_takes_dollar_signs_and_metacharacters_as_written() {
        assert_eq!(text_mode("a.b,$1x,,,,\n", "a.b axb"), "$1x axb");
    }

    #[test]
    fn regex_rule_uses_rust_regex_syntax_and_groups() {
        assert_eq!(
            text_mode(
                "\"^(えー+|えっと|あのー)[、,]?\\s*\",,true,text,,文頭のフィラー削除\n",
                "えっと、明日やります"
            ),
            "明日やります"
        );
        assert_eq!(text_mode("\"(\\d+)時\",$1:00,true,,,\n", "3時に"), "3:00に");
    }

    #[test]
    fn except_takes_several_words() {
        let rows = "ギット,Git,false,both,ギットハブ|ギットラボ,\n";
        assert_eq!(
            text_mode(rows, "ギットとギットハブとギットラボ"),
            "Gitとギットハブとギットラボ"
        );
    }

    #[test]
    fn except_leaves_only_protected_matches_alone() {
        let rows = "ギット,Git,false,both,ギットハブ,\n";
        assert_eq!(text_mode(rows, "ギットとギットハブ"), "Gitとギットハブ");
        let regex = "\"ク[ラロ]ウド\",Claude,true,both,クラウドサービス,\n";
        assert_eq!(
            text_mode(regex, "クロウドとクラウドサービス"),
            "Claudeとクラウドサービス"
        );
    }

    #[test]
    fn rules_apply_in_row_order() {
        let rows = "クロードコード,Claude Code,,,,\nClaude,Claude!,,,,\n";
        assert_eq!(text_mode(rows, "クロードコード"), "Claude! Code");
    }

    #[test]
    fn a_higher_layer_wins_on_the_same_from() {
        let project = rules("クロード,Claude P,,,,\n");
        let user = rules("クロード,Claude U,,,,\nギット,Git,,,,\n");
        let standard = rules("クロード,Claude S,,,,\nパイソン,Python,,,,\n");
        let merged = merge_layers(&[&project, &user, &standard]);
        assert_eq!(merged.len(), 3);
        assert_eq!(
            apply(&merged, "クロードとギットとパイソン", Mode::Text),
            "Claude PとGitとPython"
        );
        // Without the project layer, the user's rule wins over the standard one.
        let merged = merge_layers(&[&user, &standard]);
        assert_eq!(apply(&merged, "クロード", Mode::Text), "Claude U");
    }

    #[test]
    fn the_same_from_is_compared_as_written() {
        // Spaces count, as they do in the pattern; kana and kanji are distinct.
        let user = rules("\" クロード \",Claude U,,,,\n");
        let standard = rules("クロード,Claude S,,,,\nくろーど,Claude K,,,,\n");
        let merged = merge_layers(&[&user, &standard]);
        assert_eq!(merged.len(), 3);
        assert_eq!(apply(&merged, "クロード", Mode::Text), "Claude S");
    }

    #[test]
    fn layers_apply_project_then_user_then_standard() {
        let project = rules("a,b,,,,\n");
        let user = rules("b,c,,,,\n");
        let standard = rules("c,d,,,,\n");
        // Each layer sees the text the one above it left.
        assert_eq!(
            apply(
                &merge_layers(&[&project, &user, &standard]),
                "a",
                Mode::Text
            ),
            "d"
        );
        assert_eq!(
            apply(
                &merge_layers(&[&standard, &user, &project]),
                "a",
                Mode::Text
            ),
            "b"
        );
    }

    #[test]
    fn rows_in_one_layer_keep_their_order_and_duplicates() {
        let user = rules("x,y,,,,\nx,z,,,,\ny,w,,,,\n");
        let merged = merge_layers(&[&user]);
        assert_eq!(merged.len(), 3);
        assert_eq!(apply(&merged, "x", Mode::Text), "w");
    }

    #[test]
    fn mode_and_except_work_across_layers() {
        let user = rules("ギット,Git,,command,,\n");
        let standard = rules("ギット,ギット!,,both,,\nサーバー,Server,,,テストサーバー,\n");
        let merged = merge_layers(&[&user, &standard]);
        // The user's command-only rule takes command mode; text mode keeps
        // the standard one.
        assert_eq!(apply(&merged, "ギット", Mode::Text), "ギット!");
        assert_eq!(apply(&merged, "ギット", Mode::Command), "Git");
        assert_eq!(
            apply(&merged, "テストサーバーとサーバー", Mode::Text),
            "テストサーバーとServer"
        );
    }

    #[test]
    fn a_higher_rule_takes_only_its_own_modes() {
        let both = rules("x,B,,both,,\n");
        let text = rules("x,T,,text,,\n");
        let command = rules("x,C,,command,,\n");
        // A text rule above a both rule: the lower one is left for command mode.
        let merged = merge_layers(&[&text, &both]);
        assert_eq!(apply(&merged, "x", Mode::Text), "T");
        assert_eq!(apply(&merged, "x", Mode::Command), "B");
        // Text and command above it take every mode.
        let merged = merge_layers(&[&text, &command, &both]);
        assert_eq!(merged.len(), 2);
        // A both rule above takes everything below it.
        let merged = merge_layers(&[&both, &text, &command]);
        assert_eq!(merged.len(), 1);
        // A lower rule for another mode stays as it is.
        let merged = merge_layers(&[&command, &text]);
        assert_eq!(apply(&merged, "x", Mode::Text), "T");
    }

    fn temp_file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("speakbreezy-rules-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("replacements.csv")
    }

    #[test]
    fn a_missing_file_has_no_rules_and_nothing_to_report() {
        let file = LayerFile {
            label: "user/replacements.csv",
            path: temp_file("missing"),
        };
        let (rules, problem) = file_rules(&file);
        assert!(rules.is_empty());
        assert!(problem.is_none());
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let path = temp_file("changed");
        let file = LayerFile {
            label: "user/replacements.csv",
            path: path.clone(),
        };
        fs::write(&path, format!("{HEADER}a,b,,,,\n")).unwrap();
        assert_eq!(file_rules(&file).0.len(), 1);
        fs::write(&path, format!("{HEADER}a,b,,,,\nc,d,,,,\n")).unwrap();
        assert_eq!(file_rules(&file).0.len(), 2);
    }

    #[test]
    fn an_unreadable_file_is_reported_with_its_layer() {
        let path = temp_file("unreadable");
        let file = LayerFile {
            label: "standard/replacements.csv",
            path: path.clone(),
        };
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        let (rules, problem) = file_rules(&file);
        assert!(rules.is_empty());
        assert!(problem.unwrap().starts_with("standard/replacements.csv: "));
    }

    #[test]
    fn mode_column_picks_the_rules_for_a_mode() {
        let rows = "a,T,,text,,\nb,C,,command,,\nc,B,,both,,\nd,E,,,,\n";
        let parsed = rules(rows);
        assert_eq!(apply(&parsed, "abcd", Mode::Text), "TbBE");
        assert_eq!(apply(&parsed, "abcd", Mode::Command), "aCBE");
    }

    #[test]
    fn unreadable_rows_are_skipped_and_counted() {
        let content = concat!(
            "from,to,regex,mode,except,note\n",
            "ok,OK,,,,\n",
            ",empty from,,,,\n",
            "bad,regex,maybe,,,\n",
            "bad,mode,,always,,\n",
            "(unclosed,x,true,,,\n",
            "\n",
            "fine,FINE,,,,\n",
            "\"broken\"x,y,,,,\n",
            "\"multi\nline\",ML,,,,\n",
            "\"unclosed quote,z,,,,\n",
        );
        let parsed = parse(content);
        assert_eq!(parsed.skipped, vec![3, 4, 5, 6, 9, 12]);
        assert_eq!(
            apply(&parsed.rules, "ok fine multi\nline", Mode::Text),
            "OK FINE ML"
        );
        assert_eq!(
            skipped_detail("replacements.csv", &parsed.skipped),
            "replacements.csv (6): 3, 4, 5, 6, 9, 12"
        );
    }

    #[test]
    fn invalid_regex_is_skipped() {
        let parsed = parse(&format!("{HEADER}\"(\",x,true,,,\nok,OK,,,,\n"));
        assert_eq!(parsed.skipped, vec![2]);
        assert_eq!(parsed.rules.len(), 1);
    }

    #[test]
    fn bom_crlf_quotes_and_column_order_are_read() {
        let content = "\u{feff}note,to,from\r\n,\"say \"\"hi\"\"\",\"a,b\"\r\n";
        let parsed = parse(content);
        assert!(parsed.skipped.is_empty());
        assert_eq!(apply(&parsed.rules, "a,b", Mode::Text), "say \"hi\"");
    }

    #[test]
    fn a_file_without_a_from_column_is_skipped_whole() {
        let parsed = parse("source,target\na,b\nc,d\n");
        assert!(parsed.rules.is_empty());
        assert_eq!(parsed.skipped, vec![1, 2, 3]);
    }

    #[test]
    fn an_empty_file_has_no_rules() {
        let parsed = parse("");
        assert!(parsed.rules.is_empty() && parsed.skipped.is_empty());
    }

    #[test]
    fn a_file_without_a_to_column_is_skipped_whole() {
        let parsed = parse("from,regex\na,false\n");
        assert!(parsed.rules.is_empty());
        assert_eq!(parsed.skipped, vec![1, 2]);
    }

    #[test]
    fn whitespace_lines_are_blank_and_a_whitespace_from_is_skipped() {
        let parsed = parse(&format!("{HEADER} \n\t\n\" \",X,,,,\nok,OK,,,,\n"));
        assert_eq!(parsed.skipped, vec![4]);
        assert_eq!(
            apply(&parsed.rules, "Claude Code ok", Mode::Text),
            "Claude Code OK"
        );
    }

    #[test]
    fn a_line_break_in_to_is_skipped() {
        let parsed = parse(&format!("{HEADER}a,\"x\ny\",,,,\nb,\"x\r\",,,,\n"));
        assert_eq!(parsed.skipped, vec![2, 4]);
    }

    #[test]
    fn an_empty_match_adds_nothing() {
        let rows = "^,メモ:,true,,,\nx*,y,true,,,\n";
        assert_eq!(text_mode(rows, ""), "");
        assert_eq!(text_mode(rows, "abc"), "abc");
        assert_eq!(text_mode(rows, "axxb"), "ayb");
    }

    #[test]
    fn reading_a_file_reports_the_skipped_lines() {
        let bytes = format!("{HEADER}a,A,,,,\nb,B,,never,,\n").into_bytes();
        let (rules, problem) = rules_from_bytes("replacements.csv", bytes);
        assert_eq!(rules.len(), 1);
        assert_eq!(problem.as_deref(), Some("replacements.csv (1): 3"));

        let clean = format!("{HEADER}a,A,,,,\n").into_bytes();
        assert_eq!(rules_from_bytes("replacements.csv", clean).1, None);
    }

    #[test]
    fn a_file_that_is_not_utf8_gives_no_rules_and_a_report() {
        let bytes = b"from,to\n\x83\x4e,x\n".to_vec();
        let (rules, problem) = rules_from_bytes("replacements.csv", bytes);
        assert!(rules.is_empty());
        assert!(problem.unwrap().starts_with("replacements.csv: "));
    }

    #[test]
    fn japanese_fillers_are_removed() {
        for (input, expected) in [
            ("えーと、明日やります", "明日やります"),
            ("えー、あのー、本題です", "本題です"),
            ("それは、えっと、テストです", "それは、テストです"),
            ("終わりです。うーん", "終わりです。"),
            ("あの、すみません", "すみません"),
            ("ええと これは", "これは"),
            ("えーっと、明日やります", "明日やります"),
            ("えっとー、明日", "明日"),
            ("えーとー 明日", "明日"),
            ("うーんと、明日", "明日"),
            ("んー、明日", "明日"),
            ("えー。本題です", "本題です"),
            ("えー。えー。本題です", "本題です"),
            ("そうです、えー。次に", "そうです。次に"),
            ("そうです。えーと。次に", "そうです。次に"),
            ("えー。", ""),
            ("そうです、えー", "そうです"),
            ("そうです。えー", "そうです。"),
            (".env に、えーと、書く", ".env に、書く"),
            ("、えー、本題", "、本題"),
            ("えー。 次に", "次に"),
            ("えー. Next", "Next"),
            ("そうです、えー。 次に", "そうです。 次に"),
            ("そうです、えーと、", "そうです"),
            ("そうです。えーと、", "そうです。"),
            ("そうです。 えー。 次に", "そうです。 次に"),
        ] {
            assert_eq!(remove_japanese_fillers(input), expected, "{input}");
        }
    }

    #[test]
    fn words_that_look_like_fillers_are_kept() {
        for text in [
            "あの本を読んだ",
            "あの 本",
            "ええ、そうです",
            "エーと書く",
            "考えーと",
            "うーんと思った",
            "えーと.envに書く",
            "Install the package",
        ] {
            assert_eq!(remove_japanese_fillers(text), text);
        }
    }

    #[test]
    fn only_punctuation_left_pastes_nothing() {
        assert_eq!(finish("えー。".to_string(), true), "");
        assert_eq!(finish("えー。".to_string(), false), "えー。");
        assert_eq!(finish("えーと、OK".to_string(), true), "OK");
        // A rule's own output without letters is pasted.
        assert_eq!(finish("/".to_string(), true), "/");
        assert_eq!(finish("→".to_string(), false), "→");
        // Even beside a filler.
        assert_eq!(finish("えーと、/".to_string(), true), "/");
        assert_eq!(finish("→、えー".to_string(), true), "→");
        assert_eq!(finish("えー。 えーと、".to_string(), true), "");
    }
}
