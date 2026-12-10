//! The standard list bundled with the app: replacement rules and vocabulary
//! by genre, each genre and each item of which the user can turn off
//! (docs/speakbreezy/02-architecture.md, "標準リスト"). What is off lives in
//! the settings, so it outlasts an update that changes the bundled files.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;

use super::layer_file::{report_files, LayerFile, StandardFile};
use super::replacements::{self, Rule};
use super::vocabulary::{self, Term};
use crate::settings::{self, AppSettings};

/// A genre of the standard list, in the order its files are applied.
pub struct Genre {
    pub id: &'static str,
    pub rules: StandardFile,
    pub vocabulary: StandardFile,
}

macro_rules! genre {
    ($id:literal) => {
        Genre {
            id: $id,
            rules: (
                concat!("resources/speakbreezy/standard/", $id, "/replacements.csv"),
                concat!("standard/", $id, "/replacements.csv"),
            ),
            vocabulary: (
                concat!("resources/speakbreezy/standard/", $id, "/vocabulary.csv"),
                concat!("standard/", $id, "/vocabulary.csv"),
            ),
        }
    };
}

/// Development basics, the web front end, servers and databases, AI tools.
pub const GENRES: [Genre; 4] = [
    genre!("basics"),
    genre!("web"),
    genre!("server"),
    genre!("ai"),
];

/// What of the standard list is turned off. Only what is off is kept, so a
/// genre or an item an update adds starts on.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Type)]
#[serde(default)]
pub struct StandardListSettings {
    pub off_genres: Vec<String>,
    /// Rules by `from` as written.
    pub off_rules: Vec<String>,
    pub off_terms: Vec<String>,
}

impl StandardListSettings {
    pub fn genre_on(&self, id: &str) -> bool {
        !self.off_genres.iter().any(|g| g == id)
    }

    pub fn rule_on(&self, from: &str) -> bool {
        !self.off_rules.iter().any(|r| r == from)
    }

    pub fn term_on(&self, term: &str) -> bool {
        !self.off_terms.iter().any(|t| t == term)
    }
}

/// The standard rule files of the genres that are on.
pub fn rule_files(settings: &AppSettings) -> Vec<StandardFile> {
    on_genres(settings).map(|g| g.rules).collect()
}

/// The standard vocabulary files of the genres that are on.
pub fn vocabulary_files(settings: &AppSettings) -> Vec<StandardFile> {
    on_genres(settings).map(|g| g.vocabulary).collect()
}

/// The standard files of the genres that are off: not read, so whatever was
/// reported about them is cleared.
pub fn off_labels(settings: &AppSettings, file: fn(&Genre) -> StandardFile) -> Vec<&'static str> {
    GENRES
        .iter()
        .filter(|g| !settings.standard_list.genre_on(g.id))
        .map(|g| file(g).1)
        .collect()
}

fn on_genres(settings: &AppSettings) -> impl Iterator<Item = &'static Genre> + '_ {
    GENRES
        .iter()
        .filter(|g| settings.standard_list.genre_on(g.id))
}

/// A standard file's rules without the ones turned off; a user's file as read.
pub fn rules_on(file: &LayerFile, rules: Arc<Vec<Rule>>, settings: &AppSettings) -> Arc<Vec<Rule>> {
    let list = &settings.standard_list;
    without_off(file, rules, |r| list.rule_on(r.from()))
}

/// A standard file's terms without the ones turned off; a user's file as read.
pub fn terms_on(file: &LayerFile, terms: Arc<Vec<Term>>, settings: &AppSettings) -> Arc<Vec<Term>> {
    let list = &settings.standard_list;
    without_off(file, terms, |t| list.term_on(&t.term))
}

fn without_off<T: Clone>(
    file: &LayerFile,
    items: Arc<Vec<T>>,
    on: impl Fn(&T) -> bool,
) -> Arc<Vec<T>> {
    if !file.standard || items.iter().all(&on) {
        return items;
    }
    Arc::new(items.iter().filter(|item| on(item)).cloned().collect())
}

/// Turns `key` on (takes it off the list) or off (puts it on the list once).
fn set_on(off: &mut Vec<String>, key: &str, on: bool) {
    if on {
        off.retain(|k| k != key);
    } else if !off.iter().any(|k| k == key) {
        off.push(key.to_string());
    }
}

/// A rule of the standard list, and whether it is on.
#[derive(Serialize, Debug, Clone, Type)]
pub struct StandardRule {
    pub from: String,
    pub to: String,
    pub on: bool,
}

/// A term of the standard list, and whether it is on.
#[derive(Serialize, Debug, Clone, Type)]
pub struct StandardTerm {
    pub term: String,
    pub on: bool,
}

/// A genre and everything in it, on or off.
#[derive(Serialize, Debug, Clone, Type)]
pub struct StandardGenre {
    pub id: String,
    pub on: bool,
    pub rules: Vec<StandardRule>,
    pub terms: Vec<StandardTerm>,
}

/// The whole standard list, for Settings and the first-run setup, and what
/// is wrong with any bundled file that couldn't be read whole.
#[derive(Serialize, Debug, Clone, Type)]
pub struct StandardList {
    pub genres: Vec<StandardGenre>,
    pub problems: Vec<String>,
}

fn list(app: &AppHandle) -> StandardList {
    let settings = settings::get_settings(app);
    let list = &settings.standard_list;
    let mut problems = Vec::new();
    let genres = GENRES
        .iter()
        .map(|genre| {
            let (rules, problem) = replacements::standard_rules(app, &genre.rules);
            problems.extend(problem);
            let rules = rules
                .iter()
                .map(|r| StandardRule {
                    from: r.from().to_string(),
                    to: r.to().to_string(),
                    on: list.rule_on(r.from()),
                })
                .collect();
            let (terms, problem) = vocabulary::standard_terms(app, &genre.vocabulary);
            problems.extend(problem);
            let terms = terms
                .iter()
                .map(|t| StandardTerm {
                    term: t.term.clone(),
                    on: list.term_on(&t.term),
                })
                .collect();
            StandardGenre {
                id: genre.id.to_string(),
                on: list.genre_on(genre.id),
                rules,
                terms,
            }
        })
        .collect();
    StandardList { genres, problems }
}

/// What turning something on or off changes.
#[derive(Deserialize, Debug, Clone, Copy, Type)]
#[serde(rename_all = "camelCase")]
pub enum StandardItemKind {
    Genre,
    Rule,
    Term,
}

/// Turns a genre, rule or term on or off. Only what the bundled list holds
/// can be turned off; anything can be turned back on, so an item an update
/// took away doesn't stay on the list.
fn set(
    standard: &mut StandardListSettings,
    known: &StandardList,
    kind: StandardItemKind,
    key: &str,
    on: bool,
) -> Result<(), String> {
    let exists = match kind {
        StandardItemKind::Genre => known.genres.iter().any(|g| g.id == key),
        StandardItemKind::Rule => known
            .genres
            .iter()
            .any(|g| g.rules.iter().any(|r| r.from == key)),
        StandardItemKind::Term => known
            .genres
            .iter()
            .any(|g| g.terms.iter().any(|t| t.term == key)),
    };
    if !on && !exists {
        return Err(format!("Not in the standard list: {kind:?}"));
    }
    let off = match kind {
        StandardItemKind::Genre => &mut standard.off_genres,
        StandardItemKind::Rule => &mut standard.off_rules,
        StandardItemKind::Term => &mut standard.off_terms,
    };
    set_on(off, key, on);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn standard_list(app: AppHandle) -> StandardList {
    list(&app)
}

#[tauri::command]
#[specta::specta]
pub fn set_standard_item(
    app: AppHandle,
    kind: StandardItemKind,
    key: String,
    on: bool,
) -> Result<StandardList, String> {
    let known = list(&app);
    let mut settings = settings::get_settings(&app);
    set(&mut settings.standard_list, &known, kind, &key, on)?;
    let custom_words = settings.custom_words.clone();
    let mut off = off_labels(&settings, |g| g.rules);
    off.extend(off_labels(&settings, |g| g.vocabulary));
    settings::write_settings(&app, settings);
    // Clears what was reported about the files just turned off in one go,
    // then reads the layers as a dictation would, so the notice matches now.
    let cleared: Vec<_> = off.into_iter().map(|label| (label, None)).collect();
    report_files(&app, &cleared);
    replacements::text_rule_targets(&app);
    vocabulary::all_terms(&app, &custom_words);
    Ok(list(&app))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::speakbreezy::replacements::{apply, merge_layers, Mode};

    fn bundled(file: &StandardFile) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(file.0)
    }

    fn read(file: &StandardFile) -> String {
        std::fs::read_to_string(bundled(file)).unwrap()
    }

    fn all_rules() -> Vec<Rule> {
        GENRES
            .iter()
            .flat_map(|g| {
                let parsed = replacements::parse(&read(&g.rules));
                assert!(
                    parsed.skipped.is_empty(),
                    "{}: {:?}",
                    g.rules.1,
                    parsed.skipped
                );
                parsed.rules
            })
            .collect()
    }

    fn all_terms() -> Vec<Term> {
        GENRES
            .iter()
            .flat_map(|g| {
                let (terms, skipped) = vocabulary::parse(&read(&g.vocabulary));
                assert!(skipped.is_empty(), "{}: {skipped:?}", g.vocabulary.1);
                terms
            })
            .collect()
    }

    fn standard_file() -> LayerFile {
        LayerFile {
            label: "standard/x/replacements.csv",
            path: PathBuf::new(),
            standard: true,
        }
    }

    fn settings_with(standard_list: StandardListSettings) -> AppSettings {
        let mut settings = settings::get_default_settings();
        settings.standard_list = standard_list;
        settings
    }

    fn text(rules: &[Rule], heard: &str) -> String {
        apply(&merge_layers(&[rules]), heard, Mode::Text)
    }

    #[test]
    fn every_bundled_file_is_read_whole() {
        assert!(!all_rules().is_empty());
        assert!(!all_terms().is_empty());
    }

    #[test]
    fn the_misheard_terms_of_the_test_set_are_fixed() {
        // How Whisper wrote them in the test set (spike HD-067, HD-091).
        let rules = all_rules();
        for (heard, written) in [
            ("クロードコードで", "Claude Codeで"),
            ("cloud.md を読み込んで", "CLAUDE.md を読み込んで"),
            (
                "package.json の スクリプツ に",
                "package.json の scripts に",
            ),
            (
                "src の コンポーネンツ フォルダ",
                "src の components フォルダ",
            ),
            ("Node20 を使う", "Node 20 を使う"),
            ("Text-SM を Text-Base に", "text-sm を text-base に"),
        ] {
            assert_eq!(text(&rules, heard), written);
        }
    }

    #[test]
    fn ordinary_sentences_are_left_alone() {
        // The test set's ordinary sentences (tests/expected.csv, N01–N10).
        let rules = all_rules();
        let content = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/expected.csv"),
        )
        .unwrap();
        let ordinary: Vec<String> = replacements::csv_records(&content)
            .into_iter()
            .filter_map(|(_, fields)| fields)
            .filter(|fields| fields.first().is_some_and(|id| id.starts_with('N')))
            .filter_map(|fields| fields.get(1).cloned())
            .collect();
        assert_eq!(ordinary.len(), 10);
        for sentence in ordinary {
            assert_eq!(text(&rules, &sentence), sentence);
        }
    }

    #[test]
    fn every_rule_is_text_mode_and_every_term_is_from_the_test_set() {
        assert!(all_rules().iter().all(|r| !r.covers(Mode::Command)));
        let content = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/expected.csv"),
        )
        .unwrap();
        // The `terms` column, plus GitHub from the ordinary sentence N09.
        let mut test_terms: Vec<String> = replacements::csv_records(&content)
            .into_iter()
            .skip(1)
            .filter_map(|(_, fields)| fields?.get(2).cloned())
            .flat_map(|terms| terms.split('|').map(str::to_string).collect::<Vec<_>>())
            .filter(|t| !t.is_empty())
            .collect();
        test_terms.push("GitHub".into());
        for term in all_terms() {
            assert!(test_terms.contains(&term.term), "{}", term.term);
        }
        assert!(!test_terms.iter().any(|t| t == "Docker"));
    }

    #[test]
    fn the_rules_leave_command_mode_and_icloud_alone() {
        // Macros are said in katakana (Phase 3), so the standard rules are
        // text mode only, like the learned ones.
        let rules = all_rules();
        let merged = merge_layers(&[&rules]);
        assert_eq!(
            apply(&merged, "クロードコード", Mode::Command),
            "クロードコード"
        );
        assert_eq!(text(&rules, "icloud.md を開いて"), "icloud.md を開いて");
    }

    #[test]
    fn ordinary_loanwords_are_not_rewritten() {
        let rules = all_rules();
        for word in [
            "フォーマット",
            "テスト",
            "スクリプト",
            "コンポーネント",
            "クラウド",
        ] {
            assert_eq!(text(&rules, word), word);
        }
    }

    #[test]
    fn everything_is_on_by_default() {
        let settings = settings::get_default_settings();
        assert_eq!(settings.standard_list, StandardListSettings::default());
        assert_eq!(rule_files(&settings).len(), GENRES.len());
        assert_eq!(vocabulary_files(&settings).len(), GENRES.len());
    }

    #[test]
    fn a_genre_turned_off_drops_its_files() {
        let settings = settings_with(StandardListSettings {
            off_genres: vec!["ai".into()],
            ..Default::default()
        });
        let rules = rule_files(&settings);
        assert_eq!(rules.len(), GENRES.len() - 1);
        assert!(rules
            .iter()
            .all(|(_, label)| !label.starts_with("standard/ai/")));
        let terms = vocabulary_files(&settings);
        assert!(terms
            .iter()
            .all(|(_, label)| !label.starts_with("standard/ai/")));
        assert_eq!(
            off_labels(&settings, |g| g.rules),
            vec!["standard/ai/replacements.csv"]
        );
        assert_eq!(
            off_labels(&settings, |g| g.vocabulary),
            vec!["standard/ai/vocabulary.csv"]
        );
    }

    #[test]
    fn an_item_turned_off_is_dropped_from_the_standard_layer_only() {
        let parsed = replacements::parse(
            "from,to,regex,mode,except,note\nクロードコード,Claude Code,,,,\nスクリプツ,scripts,,,,\n",
        );
        let rules = Arc::new(parsed.rules);
        let settings = settings_with(StandardListSettings {
            off_rules: vec!["クロードコード".into()],
            ..Default::default()
        });
        let kept = rules_on(&standard_file(), Arc::clone(&rules), &settings);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].from(), "スクリプツ");
        // The user's own rule with the same `from` stays.
        let user = LayerFile {
            standard: false,
            ..standard_file()
        };
        assert_eq!(rules_on(&user, rules, &settings).len(), 2);

        let (terms, _) = vocabulary::parse("term,hint,count,note\nGitHub,,,\nRedis,,,\n");
        let settings = settings_with(StandardListSettings {
            off_terms: vec!["Redis".into()],
            ..Default::default()
        });
        let kept = terms_on(&standard_file(), Arc::new(terms), &settings);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].term, "GitHub");
    }

    fn known() -> StandardList {
        StandardList {
            genres: vec![StandardGenre {
                id: "ai".into(),
                on: true,
                rules: vec![StandardRule {
                    from: "クロードコード".into(),
                    to: "Claude Code".into(),
                    on: true,
                }],
                terms: vec![StandardTerm {
                    term: "Claude Code".into(),
                    on: true,
                }],
            }],
            problems: Vec::new(),
        }
    }

    #[test]
    fn turning_off_and_on_keeps_each_key_once() {
        let mut list = StandardListSettings::default();
        let known = known();
        set(&mut list, &known, StandardItemKind::Genre, "ai", false).unwrap();
        set(&mut list, &known, StandardItemKind::Genre, "ai", false).unwrap();
        set(
            &mut list,
            &known,
            StandardItemKind::Rule,
            "クロードコード",
            false,
        )
        .unwrap();
        set(
            &mut list,
            &known,
            StandardItemKind::Term,
            "Claude Code",
            false,
        )
        .unwrap();
        assert_eq!(list.off_genres, vec!["ai"]);
        assert_eq!(list.off_rules, vec!["クロードコード"]);
        assert_eq!(list.off_terms, vec!["Claude Code"]);
        set(&mut list, &known, StandardItemKind::Genre, "ai", true).unwrap();
        assert!(list.genre_on("ai"));
        // The rule stays off when its genre comes back on.
        assert!(!list.rule_on("クロードコード"));
    }

    #[test]
    fn only_what_the_list_holds_can_be_turned_off() {
        let mut list = StandardListSettings::default();
        let known = known();
        assert!(set(&mut list, &known, StandardItemKind::Genre, "games", false).is_err());
        assert!(set(
            &mut list,
            &known,
            StandardItemKind::Rule,
            "スクリプツ",
            false
        )
        .is_err());
        assert_eq!(list, StandardListSettings::default());
        // Something an update took away can still be turned back on.
        list.off_terms.push("Gone".into());
        set(&mut list, &known, StandardItemKind::Term, "Gone", true).unwrap();
        assert!(list.off_terms.is_empty());
    }

    #[test]
    fn what_is_off_survives_reading_the_settings_again() {
        let settings = settings_with(StandardListSettings {
            off_genres: vec!["web".into()],
            off_rules: vec!["Text-SM".into()],
            off_terms: vec!["Redis".into()],
        });
        let json = serde_json::to_string(&settings).unwrap();
        let read: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(read.standard_list, settings.standard_list);
        // Settings written before the standard list existed read as all on.
        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old.as_object_mut().unwrap().remove("standard_list");
        let read: AppSettings = serde_json::from_value(old).unwrap();
        assert_eq!(read.standard_list, StandardListSettings::default());
    }
}
