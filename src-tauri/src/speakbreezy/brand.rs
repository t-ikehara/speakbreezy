//! The app's name as it introduces itself to outside services, read from
//! `productName` and `version` in `tauri.conf.json` (the one place the name is
//! written). Read at build time, so code without an `AppHandle` (upstream's
//! LLM client, tests) has it too.

use once_cell::sync::Lazy;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Conf {
    product_name: String,
    version: String,
}

static CONF: Lazy<Option<Conf>> =
    Lazy::new(|| serde_json::from_str(include_str!("../../tauri.conf.json")).ok());

/// The display name, such as `SpeakBreezy`.
pub fn name() -> &'static str {
    CONF.as_ref().map_or("app", |c| c.product_name.as_str())
}

/// The User-Agent for requests to outside services: `<name>/<version>`.
pub fn user_agent() -> &'static str {
    static UA: Lazy<String> = Lazy::new(|| match CONF.as_ref() {
        Some(c) => format!("{}/{}", c.product_name, c.version),
        None => name().to_string(),
    });
    UA.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_comes_from_tauri_conf() {
        assert!(
            CONF.is_some(),
            "tauri.conf.json has productName and version"
        );
        assert_ne!(name(), "app");
        assert!(!name().contains("Handy"));
        assert!(user_agent().starts_with(&format!("{}/", name())));
    }
}
