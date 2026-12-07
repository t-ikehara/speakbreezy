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
use super::{replacements, vocabulary};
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
    /// Turned off, no key, or nothing to correct.
    Off,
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
}

/// The user's terms: the LLM's glossary, and what makes an English word
/// theirs rather than misheard.
pub struct Terms {
    pub glossary: Vec<String>,
    pub known: Known,
}

pub fn terms(app: &AppHandle) -> Terms {
    let custom_words = get_settings(app).custom_words;
    let mut glossary = vocabulary::all_terms(app, &custom_words);
    glossary.extend(replacements::text_rule_targets(app));
    let known = Known::new(glossary.iter().map(String::as_str));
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

pub fn config(app: &AppHandle, api_key: String) -> Config {
    let info = app.package_info();
    Config {
        base_url: BASE_URL.to_string(),
        api_key,
        model: MODEL.to_string(),
        timeout: TIMEOUT,
        user_agent: format!("{}/{}", info.name, info.version),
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
}

/// The request for a dictation, or why it isn't sent: correction off, no
/// key, or nothing suspicious.
pub fn request_for(app: &AppHandle, text: &str) -> Result<Request, Outcome> {
    let settings = get_settings(app);
    if !settings.llm_correction {
        return Err(Outcome::Off);
    }
    let key = api_key(&settings).ok_or(Outcome::Off)?;
    let terms = terms(app);
    should_send(&terms, text, false)?;
    Ok(Request {
        config: config(app, key),
        terms,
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
    fn correction_is_on_by_default() {
        assert!(crate::settings::get_default_settings().llm_correction);
    }
}
