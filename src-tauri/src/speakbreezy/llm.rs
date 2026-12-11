//! Where a text-mode dictation meets LLM correction: after the replacement
//! rules, it goes to the LLM only when something suspicious is left
//! (`suspicious`), and comes back corrected or as it was (`correction`).
//! The key is the Anthropic one in the post-processing settings; nothing
//! else of upstream's post-processing is used.

use std::time::Duration;

use log::info;
use tauri::AppHandle;

use super::correction::{self, Config, Correction, Failure};
use super::suspicious::{self, Known};
use super::{bulk_add, replacements, vocabulary};
use crate::settings::{self, get_settings};

/// The model (04-decisions.md: Anthropic, a light model).
pub const MODEL: &str = "claude-haiku-5-5";
const BASE_URL: &str = "https://api.anthropic.com/v1";
/// Upstream's Anthropic provider, whose API key field holds the key.
pub const PROVIDER_ID: &str = "anthropic";
/// How long a dictation waits for the LLM (04-decisions.md, 仮: 3 seconds).
pub const TIMEOUT: Duration = Duration::from_secs(3);

/// What happened to a dictation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Turned off, or nothing to correct.
    Off,
    /// Turned on, but no API key is set.
    NoKey,
    /// Nothing suspicious was left: pasted without asking.
    NotSent,
    Corrected(Correction),
    Failed(Failure),
}

impl Outcome {
    /// Whether to tell the user correction didn't happen. Being offline is
    /// expected, so it isn't reported every time.
    pub fn should_notify(&self) -> bool {
        matches!(self, Outcome::Failed(f) if !matches!(f, Failure::Network(_)))
    }

    /// What the LLM answered, the only dictations learned from: one that
    /// wasn't sent, or got no usable answer, teaches nothing.
    pub fn answered(&self) -> Option<&Correction> {
        match self {
            Outcome::Corrected(c) => Some(c),
            _ => None,
        }
    }
}

/// The user's terms: the LLM's glossary, and what makes an English word
/// theirs rather than misheard.
pub struct Terms {
    pub glossary: Vec<String>,
    pub known: Known,
}

pub fn terms(app: &AppHandle) -> Terms {
    let custom_words = get_settings(app).custom_words;
    let mut words = vocabulary::all_terms(app, &custom_words);
    words.extend(replacements::text_rule_targets(app));
    terms_from(words)
}

/// Every word counts as the user's, but only what passes as a term goes to
/// the LLM: a hand-edited file can hold code, a key or a sentence, which the
/// rules for adding in bulk turn away.
fn terms_from(words: Vec<String>) -> Terms {
    let known = Known::new(words.iter().map(String::as_str));
    let total = words.len();
    let glossary: Vec<String> = words.into_iter().filter(|w| bulk_add::is_term(w)).collect();
    if glossary.len() < total {
        info!(
            "LLM correction: {} word(s) left out of the glossary",
            total - glossary.len()
        );
    }
    Terms { glossary, known }
}

/// The API key, if one is set.
fn api_key(settings: &settings::AppSettings) -> Option<String> {
    settings
        .post_process_api_keys
        .get(PROVIDER_ID)
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
}

pub fn config(api_key: String) -> Config {
    Config {
        base_url: BASE_URL.to_string(),
        api_key,
        model: MODEL.to_string(),
        timeout: TIMEOUT,
        user_agent: super::brand::user_agent().to_string(),
    }
}

/// Whether `text` goes to the LLM: when something in it looks misheard, or
/// always with `force` (the regression CLI's always-send setting).
pub fn should_send(terms: &Terms, text: &str, force: bool) -> Result<(), Outcome> {
    if text.trim().is_empty() {
        return Err(Outcome::Off);
    }
    let suspects = suspicious::find(text, &terms.known);
    if suspects.is_empty() && !force {
        info!("LLM correction: nothing suspicious, not sent");
        return Err(Outcome::NotSent);
    }
    // The words are what was said, so only their number is logged.
    info!(
        "LLM correction: {} suspicious word(s), sending",
        suspects.len()
    );
    Ok(())
}

/// Asks the LLM; the dictation as it was when that fails.
pub async fn send(config: &Config, terms: &Terms, text: &str) -> (String, Outcome) {
    match correction::correct(config, &terms.glossary, text).await {
        Ok(c) => (c.text.clone(), Outcome::Corrected(c)),
        Err(why) => (text.to_string(), Outcome::Failed(why)),
    }
}

/// What a dictation needs to be sent.
pub struct Request {
    pub config: Config,
    pub terms: Terms,
    /// What looked misheard, for the apply log.
    pub suspects: Vec<String>,
}

/// The request for a dictation, or why it isn't sent: correction off, no
/// key, or nothing suspicious.
pub fn request_for(app: &AppHandle, text: &str) -> Result<Request, Outcome> {
    let settings = get_settings(app);
    if !settings.llm_correction {
        return Err(Outcome::Off);
    }
    let key = api_key(&settings).ok_or(Outcome::NoKey)?;
    let terms = terms(app);
    should_send(&terms, text, false)?;
    let suspects = suspicious::find(text, &terms.known)
        .into_iter()
        .map(|s| s.word)
        .collect();
    Ok(Request {
        config: config(key),
        terms,
        suspects,
    })
}

#[tauri::command]
#[specta::specta]
pub fn change_llm_correction_setting(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut settings = get_settings(&app);
    settings.llm_correction = enabled;
    settings::write_settings(&app, settings);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        // A port just closed: nothing listens there, so a send is refused.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        Config {
            base_url,
            api_key: "k".into(),
            model: MODEL.into(),
            // Windows takes about 2 seconds to report a refused connection.
            timeout: Duration::from_secs(5),
            user_agent: "test".into(),
        }
    }

    fn terms(words: &[&str]) -> Terms {
        Terms {
            glossary: words.iter().map(|w| w.to_string()).collect(),
            known: Known::new(words.iter().copied()),
        }
    }

    #[test]
    fn a_dictation_with_nothing_suspicious_is_not_sent_unless_forced() {
        let terms = terms(&["useAuth"]);
        let text = "ログイン画面の useAuth を直したので、テストをもう一度回してください。";
        assert_eq!(should_send(&terms, text, false), Err(Outcome::NotSent));
        assert_eq!(should_send(&terms, text, true), Ok(()));
        assert_eq!(should_send(&terms, "ユーズオースを直す", false), Ok(()));
        assert_eq!(should_send(&terms, "  ", true), Err(Outcome::Off));
    }

    #[tokio::test]
    async fn offline_pastes_the_dictation_as_it_was_without_a_notice() {
        let (text, outcome) = send(&config(), &terms(&[]), "ユーズオースを直す").await;
        assert_eq!(text, "ユーズオースを直す");
        assert!(
            matches!(outcome, Outcome::Failed(Failure::Network(_))),
            "{outcome:?}"
        );
        assert!(!outcome.should_notify());
        assert!(Outcome::Failed(Failure::Timeout).should_notify());
    }

    #[test]
    fn only_an_answered_dictation_is_learned_from() {
        let c = Correction {
            text: "useAuthを直す".into(),
            pairs: Vec::new(),
            rejected: Vec::new(),
        };
        assert_eq!(Outcome::Corrected(c.clone()).answered(), Some(&c));
        for outcome in [
            Outcome::Off,
            Outcome::NoKey,
            Outcome::NotSent,
            Outcome::Failed(Failure::Timeout),
            Outcome::Failed(Failure::Network("offline".into())),
            Outcome::Failed(Failure::Malformed("prose")),
        ] {
            assert_eq!(outcome.answered(), None, "{outcome:?}");
        }
    }

    #[tokio::test]
    async fn an_unusable_reply_pastes_the_dictation_as_it_was_with_a_notice() {
        use super::correction::tests::serve;
        // Prose instead of the fixed shape.
        let reply = serde_json::json!({ "stop_reason": "end_turn",
            "content": [{ "type": "text", "text": "直しました" }] })
        .to_string();
        let (url, _request) = serve("200 OK", reply, Duration::ZERO).await;
        let config = Config {
            base_url: url,
            ..config()
        };
        let (text, outcome) = send(&config, &terms(&[]), "ユーズオースを直す").await;
        assert_eq!(text, "ユーズオースを直す");
        assert!(
            matches!(outcome, Outcome::Failed(Failure::Malformed(_))),
            "{outcome:?}"
        );
        assert!(outcome.should_notify());
        assert!(Outcome::Failed(Failure::Request("body")).should_notify());
    }

    #[test]
    fn only_words_that_pass_as_terms_go_to_the_llm() {
        let words = [
            "useAuth",
            "Claude Code",
            "山田太郎\nyamada@example.com",
            "fn main() { println!(\"x\"); }",
            "どうぞよろしくお願いいたします。今後ともご指導のほどお願い申し上げます。",
        ];
        let terms = terms_from(words.iter().map(|w| w.to_string()).collect());
        assert_eq!(terms.glossary, ["useAuth", "Claude Code"]);
        let prompt = correction::system_prompt(&terms.glossary);
        assert!(!prompt.contains("example.com"));
    }

    #[test]
    fn correction_is_on_by_default() {
        assert!(crate::settings::get_default_settings().llm_correction);
    }
}
