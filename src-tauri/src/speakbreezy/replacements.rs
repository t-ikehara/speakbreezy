//! Replacement rules in layers (project, then the user's, then the standard
//! ones bundled with the app) and Japanese filler removal, applied to a
//! transcription right after it comes back and before post-processing
//! (docs/speakbreezy/02-architecture.md, "置換ルールの適用規則").

use std::ops::Range;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use once_cell::sync::Lazy;
use regex::{Captures, Regex};
use tauri::AppHandle;

use super::layer_file::{
    layer_files, read_cached, report_files, standard_file, Cache, StandardFile,
};
use super::standard;
use crate::settings::get_settings;

/// Where the user's rules live, under the app data folder.
pub(crate) const USER_RULES_FILE: &str = "user/replacements.csv";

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
    /// The 1-based line of the file the rule was read from.
    line: usize,
}

impl Rule {
    /// `from` as written.
    pub fn from(&self) -> &str {
        &self.key
    }

    /// `to` as written.
    pub fn to(&self) -> &str {
        &self.to
    }

    /// Whether the rule applies in `mode`.
    pub fn covers(&self, mode: Mode) -> bool {
        self.mode.covers(mode)
    }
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
            Some(rule) => parsed.rules.push(Rule { line, ..rule }),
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
            line: 0,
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

/// Applies, in order, the rules for `mode`. Dictations go through
/// [`apply_traced`]; command mode will use this (Phase 3).
#[cfg(test)]
pub fn apply<'a>(rules: impl IntoIterator<Item = &'a Rule>, text: &str, mode: Mode) -> String {
    rules
        .into_iter()
        .filter(|rule| rule.mode.covers(mode))
        .fold(text.to_string(), |text, rule| apply_rule(rule, &text).0)
}

/// What one match of a rule changed: the text it matched and what it wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub before: String,
    pub after: String,
}

/// A rule that matched in a dictation, for the apply log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The layer file, as its notice names it (`user/replacements.csv`).
    pub file: &'static str,
    pub line: usize,
    pub from: String,
    pub to: String,
    pub changes: Vec<Change>,
}

/// What the rules and filler removal did to a dictation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trace {
    pub hits: Vec<Hit>,
    /// The fillers removed, as they were said.
    pub fillers: Vec<String>,
}

/// [`apply`] for text mode over labelled layers, noting each rule that
/// matched.
pub fn apply_traced(layers: &[(&'static str, &[Rule])], text: &str) -> (String, Vec<Hit>) {
    let slices: Vec<&[Rule]> = layers.iter().map(|(_, rules)| *rules).collect();
    let mut hits = Vec::new();
    let mut text = text.to_string();
    for (layer, rule) in merge_indexed(&slices) {
        if !rule.mode.covers(Mode::Text) {
            continue;
        }
        let (next, changes) = apply_rule(&rule, &text);
        if !changes.is_empty() {
            hits.push(Hit {
                file: layers[layer].0,
                line: rule.line,
                from: rule.key.clone(),
                to: rule.to.clone(),
                changes,
            });
        }
        text = next;
    }
    (text, hits)
}

/// The rules of every layer, highest first (project, user, standard), in the
/// order they apply: layer by layer, each in row order. Where a higher layer
/// has a rule with the same `from`, the higher one wins for the modes it
/// covers: a lower `both` rule under a higher `command` one is left for
/// text mode only.
pub fn merge_layers(layers: &[&[Rule]]) -> Vec<Rule> {
    merge_indexed(layers)
        .into_iter()
        .map(|(_, rule)| rule)
        .collect()
}

/// [`merge_layers`], each rule with the index of its layer.
fn merge_indexed(layers: &[&[Rule]]) -> Vec<(usize, Rule)> {
    let mut merged: Vec<(usize, Rule)> = Vec::new();
    for (index, layer) in layers.iter().enumerate() {
        let higher: Vec<(String, Mode)> = merged
            .iter()
            .map(|(_, rule)| (rule.key.clone(), rule.mode))
            .collect();
        for rule in layer.iter() {
            let left = higher
                .iter()
                .filter(|(key, _)| *key == rule.key)
                .try_fold(rule.mode, |mode, (_, taken)| mode.without(*taken));
            if let Some(mode) = left {
                merged.push((
                    index,
                    Rule {
                        mode,
                        ..rule.clone()
                    },
                ));
            }
        }
    }
    merged
}

/// The text with every match of `rule` replaced, and what each changed.
fn apply_rule(rule: &Rule, text: &str) -> (String, Vec<Change>) {
    let protected: Vec<Range<usize>> = rule
        .except
        .iter()
        .flat_map(|word| text.match_indices(word.as_str()))
        .map(|(start, word)| start..start + word.len())
        .collect();
    let mut out = String::with_capacity(text.len());
    let mut changes = Vec::new();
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
        let at = out.len();
        insert_replacement(rule, &caps, &mut out);
        changes.push(Change {
            before: m.as_str().to_string(),
            after: out[at..].to_string(),
        });
        last = m.end();
    }
    out.push_str(&text[last..]);
    (out, changes)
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
/// removal doesn't know (spike HD-021, HD-026), adding each to `removed`.
fn remove_fillers_noted(text: &str, removed: &mut Vec<String>) -> String {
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
                removed.push(filler.to_string());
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
    apply_to_dictation_traced(app, text).0
}

/// [`apply_to_dictation`], and what each rule and filler removal did.
pub fn apply_to_dictation_traced(app: &AppHandle, text: &str) -> (String, Trace) {
    if text.is_empty() {
        return (String::new(), Trace::default());
    }
    let layers = layer_rules(app);
    let labelled: Vec<(&'static str, &[Rule])> = layers
        .iter()
        .map(|(label, rules)| (*label, rules.as_slice()))
        .collect();
    let (replaced, hits) = apply_traced(&labelled, text);
    let filler_removal = get_settings(app).filler_word_removal_enabled;
    let mut fillers = Vec::new();
    let text = finish(replaced, filler_removal, &mut fillers);
    (text, Trace { hits, fillers })
}

/// What the text-mode rules of every layer write: words the user wants
/// written that way. A regex rule's `to` may hold `$1`, so it is left out.
pub fn text_rule_targets(app: &AppHandle) -> Vec<String> {
    let layers = layer_rules(app);
    let slices: Vec<&[Rule]> = layers.iter().map(|(_, rules)| rules.as_slice()).collect();
    merge_layers(&slices)
        .into_iter()
        .filter(|rule| rule.literal && rule.covers(Mode::Text) && !rule.to.trim().is_empty())
        .map(|rule| rule.to)
        .collect()
}

/// Filler removal, then nothing at all if removing fillers left only
/// punctuation and spaces. A rule's own output (`/`, `→`) is kept.
fn finish(text: String, filler_removal: bool, fillers: &mut Vec<String>) -> String {
    if !filler_removal {
        return text;
    }
    let removed = remove_fillers_noted(&text, fillers);
    let only_punctuation = removed
        .chars()
        .all(|c| SENTENCE_ENDS.contains(&c) || COMMAS.contains(&c) || c.is_whitespace());
    if removed != text && only_punctuation {
        String::new()
    } else {
        removed
    }
}

/// Set once a missing standard file has been logged.
static STANDARD_MISSING: AtomicBool = AtomicBool::new(false);

static CACHE: Cache<Rule> = Lazy::new(Mutex::default);

fn parse_rules(content: &str) -> (Vec<Rule>, Vec<usize>) {
    let parsed = parse(content);
    (parsed.rules, parsed.skipped)
}

/// Each layer's rules with its label, highest first. Reading the files
/// reports skipped lines, or clears that report once none are left.
fn layer_rules(app: &AppHandle) -> Vec<(&'static str, Arc<Vec<Rule>>)> {
    let settings = get_settings(app);
    let files = layer_files(
        app,
        USER_RULES_FILE,
        &standard::rule_files(&settings),
        &STANDARD_MISSING,
    );
    let mut results = Vec::new();
    let rules = files
        .iter()
        .map(|file| {
            let (rules, problem) = read_cached(&CACHE, file, parse_rules);
            results.push((file.label, problem));
            (file.label, standard::rules_on(file, rules, &settings))
        })
        .collect();
    let off = standard::off_labels(&settings, |g| g.rules);
    results.extend(off.into_iter().map(|label| (label, None)));
    report_files(app, &results);
    rules
}

/// Every rule of a bundled standard file, on or off, for the list in
/// Settings, and what is wrong with the file if it can't be read whole.
pub(crate) fn standard_rules(
    app: &AppHandle,
    file: &StandardFile,
) -> (Arc<Vec<Rule>>, Option<String>) {
    match standard_file(app, file, &STANDARD_MISSING) {
        Some(file) if file.path.exists() => read_cached(&CACHE, &file, parse_rules),
        Some(file) => (Arc::default(), Some(format!("{}: not found", file.label))),
        None => (
            Arc::default(),
            Some(format!("{}: no resource folder", file.1)),
        ),
    }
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

    fn remove_japanese_fillers(text: &str) -> String {
        remove_fillers_noted(text, &mut Vec::new())
    }

    #[test]
    fn the_trace_names_each_rule_that_matched_by_file_and_line() {
        let user = rules("ユーザー,user,,,,\nクロード,Claude U,,,,\n");
        let standard = rules("クロード,Claude S,,,,\nギットハブ,GitHub,,,,\nパイソン,Python,,,,\n");
        let (text, hits) = apply_traced(
            &[
                ("user/replacements.csv", &user),
                ("standard/ai/replacements.csv", &standard),
            ],
            "クロードでギットハブとギットハブを開く",
        );
        assert_eq!(text, "Claude UでGitHubとGitHubを開く");
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert_eq!(
            (hits[0].file, hits[0].line, hits[0].to.as_str()),
            ("user/replacements.csv", 3, "Claude U")
        );
        // The standard クロード lost to the user's, so only its GitHub row shows.
        assert_eq!(
            (hits[1].file, hits[1].line, hits[1].changes.len()),
            ("standard/ai/replacements.csv", 3, 2)
        );
        assert_eq!(hits[1].changes[0].before, "ギットハブ");
        assert_eq!(hits[1].changes[0].after, "GitHub");
    }

    #[test]
    fn a_command_mode_rule_is_not_traced_in_a_dictation() {
        let user = rules("ギット,git,false,command,,\n");
        let (text, hits) = apply_traced(&[("user/replacements.csv", &user)], "ギットで");
        assert_eq!(text, "ギットで");
        assert!(hits.is_empty());
    }

    #[test]
    fn the_fillers_removed_are_noted() {
        let mut removed = Vec::new();
        let text = finish(
            "えーと、それで、あのー、直す".to_string(),
            true,
            &mut removed,
        );
        assert_eq!(text, "それで、直す");
        assert_eq!(removed, ["えーと", "あのー"]);
        let mut none = Vec::new();
        finish("えーと、直す".to_string(), false, &mut none);
        assert!(none.is_empty());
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
            super::super::layer_file::skipped_detail("replacements.csv", &parsed.skipped),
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
    fn reading_a_file_gives_the_rules_and_the_skipped_lines() {
        let (rules, skipped) = parse_rules(&format!("{HEADER}a,A,,,,\nb,B,,never,,\n"));
        assert_eq!(rules.len(), 1);
        assert_eq!(skipped, vec![3]);
        assert!(parse_rules(&format!("{HEADER}a,A,,,,\n")).1.is_empty());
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
        assert_eq!(finish("えー。".to_string(), true, &mut Vec::new()), "");
        assert_eq!(
            finish("えー。".to_string(), false, &mut Vec::new()),
            "えー。"
        );
        assert_eq!(
            finish("えーと、OK".to_string(), true, &mut Vec::new()),
            "OK"
        );
        // A rule's own output without letters is pasted.
        assert_eq!(finish("/".to_string(), true, &mut Vec::new()), "/");
        assert_eq!(finish("→".to_string(), false, &mut Vec::new()), "→");
        // Even beside a filler.
        assert_eq!(finish("えーと、/".to_string(), true, &mut Vec::new()), "/");
        assert_eq!(finish("→、えー".to_string(), true, &mut Vec::new()), "→");
        assert_eq!(
            finish("えー。 えーと、".to_string(), true, &mut Vec::new()),
            ""
        );
    }
}
