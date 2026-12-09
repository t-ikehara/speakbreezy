//! What in a dictation may be a misheard technical term, left after the
//! replacement rules: a katakana run that isn't an ordinary loanword, an
//! English word that is neither an ordinary word nor one the user has, and a
//! spoken symbol (docs/speakbreezy/02-architecture.md, "LLM 補正に送るか、
//! どう直させるか"). A dictation with none of these is pasted without asking
//! the LLM.

use std::collections::{HashMap, HashSet};

use once_cell::sync::Lazy;

/// Spoken symbols, almost never in an ordinary sentence. Common words that
/// can name a symbol (プラス, ドル, パーセント) are left out.
const SYMBOL_READINGS: [&str; 15] = [
    "スラッシュ",
    "バックスラッシュ",
    "ドット",
    "ハイフン",
    "アンダーバー",
    "アンダースコア",
    "コロン",
    "セミコロン",
    "アットマーク",
    "アスタリスク",
    "ダブルクォート",
    "シングルクォート",
    "バッククォート",
    "チルダ",
    "イコール",
];

/// Characters that may join two parts of an English word (`package.json`,
/// `feature/login`, `C++`).
const WORD_JOINERS: [char; 7] = ['.', '/', '-', '_', '+', '#', '@'];

fn word_list(text: &'static str) -> HashSet<&'static str> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(str::split_whitespace)
        .collect()
}

static LOANWORDS: Lazy<HashSet<&'static str>> =
    Lazy::new(|| word_list(include_str!("words/loanwords.txt")));

static ENGLISH: Lazy<HashSet<String>> = Lazy::new(|| {
    word_list(include_str!("words/english.txt"))
        .into_iter()
        .map(str::to_lowercase)
        .collect()
});

/// Why a word may be misheard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Katakana,
    English,
    Symbol,
}

/// A word that may be misheard, as it appears in the dictation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suspect {
    pub word: String,
    pub kind: Kind,
}

/// The terms the user has (vocabulary words and the right sides of their
/// replacement rules), for telling an English word they use from a misheard
/// one.
#[derive(Debug, Default)]
pub struct Known {
    exact: HashSet<String>,
    /// Lowercase form to the term, for a term heard in the wrong case.
    lower: HashMap<String, String>,
}

impl Known {
    pub fn new<'a>(terms: impl IntoIterator<Item = &'a str>) -> Self {
        let mut known = Known::default();
        for term in terms {
            let term = term.trim();
            if term.is_empty() {
                continue;
            }
            // A term of several words also covers each word (`Claude Code`).
            for part in std::iter::once(term).chain(term.split_whitespace()) {
                known.exact.insert(part.to_string());
                known
                    .lower
                    .entry(part.to_lowercase())
                    .or_insert_with(|| part.to_string());
            }
        }
        known
    }
}

fn is_katakana(c: char) -> bool {
    matches!(c, '\u{30A1}'..='\u{30FA}' | 'ー')
}

/// Whether a run is ordinary loanwords end to end. A trailing ー on a word is
/// optional either way.
fn is_loanwords(run: &[char]) -> bool {
    let known = |word: &[char]| {
        let word: String = word.iter().collect();
        LOANWORDS.contains(word.as_str())
            || word
                .strip_suffix('ー')
                .is_some_and(|w| LOANWORDS.contains(w))
            || LOANWORDS.contains(format!("{word}ー").as_str())
    };
    // ok[i]: run[..i] splits into known words of two characters or more.
    let mut ok = vec![false; run.len() + 1];
    ok[0] = true;
    for end in 2..=run.len() {
        ok[end] = (0..=end - 2).any(|start| ok[start] && known(&run[start..end]));
    }
    ok[run.len()]
}

/// Whether `word` holds a katakana run made of ordinary loanwords end to end
/// (テスト, テストを, ユニット テスト, クラウド・サーバー). Spaces and 「・」
/// end a run like any other character.
pub fn has_ordinary_loanword(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    chars
        .split(|&c| !is_katakana(c))
        .any(|run| run.len() >= 2 && is_loanwords(run))
}

fn katakana_suspects(text: &str, found: &mut Vec<Suspect>) {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !is_katakana(chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && is_katakana(chars[i]) {
            i += 1;
        }
        let run = &chars[start..i];
        // One character is a counter or a particle (ヶ月, ケ所), not a word.
        if run.len() < 2 {
            continue;
        }
        let word: String = run.iter().collect();
        if SYMBOL_READINGS.iter().any(|s| word.contains(s)) {
            found.push(Suspect {
                word,
                kind: Kind::Symbol,
            });
        } else if !is_loanwords(run) {
            found.push(Suspect {
                word,
                kind: Kind::Katakana,
            });
        }
    }
}

/// English words: ASCII letters and digits with `WORD_JOINERS` inside. A
/// word keeps a closing `+` or `#` (`C++`, `C#`), not other joiners.
fn english_words(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || WORD_JOINERS.contains(&c)))
        .map(|raw| {
            raw.trim_start_matches(|c: char| !c.is_ascii_alphanumeric())
                .trim_end_matches(['.', '/', '-', '_', '@'])
        })
        .filter(|word| word.bytes().any(|b| b.is_ascii_alphabetic()))
        .collect()
}

/// Whether a word is written as an ordinary word: all small or all capitals,
/// or Capitalized when it opens the dictation. Inside a Japanese sentence a
/// capital start marks a name, which the vocabulary spells (`Any` for `any`).
fn ordinary_case(word: &str, opens: bool) -> bool {
    let mut letters = word.chars().filter(char::is_ascii_alphabetic);
    let Some(first) = letters.next() else {
        return true;
    };
    let rest: Vec<char> = letters.collect();
    let small_rest = rest.iter().all(char::is_ascii_lowercase);
    (first.is_ascii_lowercase() && small_rest)
        || (first.is_ascii_uppercase() && rest.iter().all(char::is_ascii_uppercase))
        || (opens && small_rest)
}

fn english_suspects(text: &str, known: &Known, found: &mut Vec<Suspect>) {
    let opening = text.trim_start();
    for word in english_words(text) {
        if known.exact.contains(word) {
            continue;
        }
        let lower = word.to_lowercase();
        // A term the user has, heard in another case (`Lint` for `lint`).
        let wrong_case = known.lower.contains_key(&lower);
        // A word with a joiner is a file, path or name: only the user's terms
        // vouch for it, not its parts (`feature.com.login`).
        let joined = word.contains(WORD_JOINERS);
        let opens = opening.starts_with(word);
        let ordinary = !joined && ENGLISH.contains(&lower) && ordinary_case(word, opens);
        if wrong_case || !ordinary {
            found.push(Suspect {
                word: word.to_string(),
                kind: Kind::English,
            });
        }
    }
}

/// The words in `text` that may be misheard, in the order they appear by
/// kind: katakana and symbols, then English.
pub fn find(text: &str, known: &Known) -> Vec<Suspect> {
    let mut found = Vec::new();
    katakana_suspects(text, &mut found);
    english_suspects(text, known, &mut found);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(terms: &[&str]) -> Known {
        Known::new(terms.iter().copied())
    }

    fn words(text: &str, terms: &[&str]) -> Vec<String> {
        find(text, &known(terms))
            .into_iter()
            .map(|s| s.word)
            .collect()
    }

    #[test]
    fn ordinary_sentences_have_nothing_to_send() {
        let terms = ["GitHub", "useAuth"];
        for text in [
            "クラウドのストレージに、今週のデータをまとめてアップロードしておきます。",
            "テストが終わったら、レビューをお願いしてもいいですか。",
            "資料のフォーマットが崩れているので、あとで直します。",
            "サーバーの再起動は、夜のメンテナンスの時間に行います。",
            "来週のミーティングの議題を、チャットに共有しておきました。",
            "スケジュールが少し遅れているので、リリースは来月にずらします。",
            "エラーのログを確認してから、ユーザーに連絡します。",
            "新しいデザインのプレビューを、ブラウザで確認してください。",
            "GitHub のイシューに、テストの手順を書いておきました。",
            "ログイン画面の useAuth を直したので、テストをもう一度回してください。",
            "3ヶ月後に OK をもらえたら、API の URL を送ります。",
        ] {
            assert_eq!(words(text, &terms), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn compounds_and_a_dropped_long_vowel_are_ordinary() {
        assert!(words("テストケースとサーバの設定", &[]).is_empty());
        assert!(words("ブラウザーのタブ", &[]).is_empty());
    }

    #[test]
    fn misheard_katakana_is_suspect() {
        let found = find("ユーズオースを使ってクロードコードで開く", &known(&[]));
        assert_eq!(
            found,
            vec![
                Suspect {
                    word: "ユーズオース".into(),
                    kind: Kind::Katakana
                },
                Suspect {
                    word: "クロードコード".into(),
                    kind: Kind::Katakana
                },
            ]
        );
    }

    #[test]
    fn spoken_symbols_are_suspect() {
        let found = find("フィーチャースラッシュログイン", &known(&[]));
        assert_eq!(found[0].kind, Kind::Symbol);
        assert_eq!(found[0].word, "フィーチャースラッシュログイン");
    }

    #[test]
    fn english_words_the_user_does_not_have_are_suspect() {
        let terms = ["lint", "Claude Code", "package.json"];
        assert_eq!(
            words(
                "Lint と Claude Code と package.json と feature.com.login",
                &terms
            ),
            vec!["Lint", "feature.com.login"]
        );
        assert_eq!(words("Postgres を入れる", &terms), vec!["Postgres"]);
        // An ordinary word in an odd case.
        assert_eq!(words("tHe server", &terms), vec!["tHe"]);
        // Capitalized inside a sentence: a name the vocabulary would spell.
        assert_eq!(
            words("型付きに置き換えて Any を使わない", &terms),
            vec!["Any"]
        );
        assert!(words("Server の設定", &terms).is_empty());
    }

    #[test]
    fn english_words_are_split_at_spaces_and_japanese() {
        assert_eq!(
            english_words("C++ と C# と a.b/c と v2 と 5432 と x-"),
            vec!["C++", "C#", "a.b/c", "v2", "x"]
        );
    }
}
