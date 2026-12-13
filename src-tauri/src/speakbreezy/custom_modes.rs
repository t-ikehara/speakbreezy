//! Custom modes: upstream's post-processing prompts, shown as SpeakBreezy's
//! "カスタムモード" page and tray submenu. The key, the prompt list and the
//! selected prompt are upstream's; this module fixes the LLM to the one LLM
//! correction uses and adds the trial modes once.

use crate::settings::{AppSettings, LLMPrompt};
use crate::speakbreezy::llm;

/// Where the transcript goes in a prompt. Without it upstream sends the
/// prompt alone, so the transcript never reaches the LLM.
pub const SLOT: &str = "${output}";

/// Upstream's built-in prompt, dropped when it is the only one left untouched.
const UPSTREAM_DEFAULT_ID: &str = "default_improve_transcriptions";

/// The trial modes added once: `(id, name, prompt)`.
const TRIAL_MODES: [(&str, &str, &str); 2] = [
    (
        "speakbreezy_tidy",
        "整える",
        "次の文は音声入力で書き起こしたものです。句読点を整え、はっきりした言い直しとフィラー（えー、あの など）だけを直してください。言い回しや順番は変えず、足したり削ったりしないでください。直した文だけを出してください。\n\n文：${output}",
    ),
    (
        "speakbreezy_summary",
        "要点をまとめる",
        "次の文は音声入力で書き起こしたものです。話した内容を、要点ごとの短い箇条書きにまとめてください。話していないことを足したり推測したりしないでください。箇条書きだけを出してください。\n\n文：${output}",
    ),
];

/// Points post-processing at the LLM correction's provider and model. The
/// page offers no other choice, so a store written by upstream's page is
/// moved over. Returns whether anything changed.
pub fn fix_llm(settings: &mut AppSettings) -> bool {
    let mut changed = false;
    if settings.post_process_provider_id != llm::PROVIDER_ID {
        settings.post_process_provider_id = llm::PROVIDER_ID.to_string();
        changed = true;
    }
    if settings
        .post_process_models
        .get(llm::PROVIDER_ID)
        .map(String::as_str)
        != Some(llm::MODEL)
    {
        settings
            .post_process_models
            .insert(llm::PROVIDER_ID.to_string(), llm::MODEL.to_string());
        changed = true;
    }
    changed
}

/// Adds the trial modes the first time this version reads the settings, and
/// selects the first one. Prompts already there stay, except upstream's
/// built-in one when it is the only prompt and unchanged. A trial mode whose
/// name is already taken is skipped. Returns whether anything changed.
pub fn add_trial_modes(settings: &mut AppSettings) -> bool {
    if settings.custom_modes_seeded {
        return false;
    }
    settings.custom_modes_seeded = true;

    let upstream_default = crate::settings::get_default_settings().post_process_prompts;
    let untouched = match (
        settings.post_process_prompts.as_slice(),
        upstream_default.as_slice(),
    ) {
        ([mine], [theirs]) => {
            mine.id == UPSTREAM_DEFAULT_ID
                && mine.id == theirs.id
                && mine.name == theirs.name
                && mine.prompt == theirs.prompt
        }
        _ => false,
    };
    if untouched {
        settings.post_process_prompts.clear();
    }

    let mut first = None;
    for (id, name, prompt) in TRIAL_MODES {
        let taken = settings
            .post_process_prompts
            .iter()
            .any(|p| p.id == id || p.name == name);
        if !taken {
            settings.post_process_prompts.push(LLMPrompt {
                id: id.to_string(),
                name: name.to_string(),
                prompt: prompt.to_string(),
            });
        }
        if first.is_none() {
            first = settings
                .post_process_prompts
                .iter()
                .find(|p| p.id == id || p.name == name)
                .map(|p| p.id.clone());
        }
    }
    if first.is_some() {
        settings.post_process_selected_prompt_id = first;
    }
    true
}

/// Prefix of the tray items that pick a mode; the prompt id follows.
pub const TRAY_ID_PREFIX: &str = "custom_mode_select:";

/// What the tray submenu shows: `(id, name)` of each mode, and the selected id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayModes {
    pub modes: Vec<(String, String)>,
    pub selected: Option<String>,
}

/// The tray submenu's contents, or `None` while the custom mode key is off.
pub fn tray_modes(settings: &AppSettings) -> Option<TrayModes> {
    if !settings.post_process_enabled || settings.post_process_prompts.is_empty() {
        return None;
    }
    Some(TrayModes {
        modes: settings
            .post_process_prompts
            .iter()
            .map(|p| (p.id.clone(), p.name.clone()))
            .collect(),
        selected: settings.post_process_selected_prompt_id.clone(),
    })
}

/// The tray submenu: one check item per mode, labelled with the selected one.
pub fn tray_submenu(
    app: &tauri::AppHandle,
    title: &str,
    modes: &TrayModes,
) -> tauri::Result<tauri::menu::Submenu<tauri::Wry>> {
    use tauri::menu::{CheckMenuItem, Submenu};
    let selected_name = modes
        .modes
        .iter()
        .find(|(id, _)| Some(id) == modes.selected.as_ref())
        .map(|(_, name)| name.as_str());
    let label = match selected_name {
        Some(name) => format!("{title} ({name})"),
        None => title.to_string(),
    };
    let submenu = Submenu::with_id(app, "custom_mode_submenu", &label, true)?;
    for (id, name) in &modes.modes {
        let checked = Some(id) == modes.selected.as_ref();
        let item = CheckMenuItem::with_id(
            app,
            format!("{TRAY_ID_PREFIX}{id}"),
            name,
            true,
            checked,
            None::<&str>,
        )?;
        submenu.append(&item)?;
    }
    Ok(submenu)
}

/// Puts a mode removed by mistake back where it was, under its old id, and
/// selects it again if it was selected.
#[tauri::command]
#[specta::specta]
pub fn restore_custom_mode(
    app: tauri::AppHandle,
    index: u32,
    mode: LLMPrompt,
    select: bool,
) -> Result<(), String> {
    let mut settings = crate::settings::get_settings(&app);
    restore(&mut settings, index as usize, mode, select)?;
    crate::settings::write_settings(&app, settings);
    crate::tray::update_tray_menu(&app);
    Ok(())
}

fn restore(
    settings: &mut AppSettings,
    index: usize,
    mode: LLMPrompt,
    select: bool,
) -> Result<(), String> {
    if settings
        .post_process_prompts
        .iter()
        .any(|p| p.id == mode.id)
    {
        return Err(format!("Prompt with id '{}' already exists", mode.id));
    }
    // No `check_prompt`: a mode saved before the check existed has to come back too.
    let index = index.min(settings.post_process_prompts.len());
    if select {
        settings.post_process_selected_prompt_id = Some(mode.id.clone());
    }
    settings.post_process_prompts.insert(index, mode);
    Ok(())
}

/// Refuses a prompt the transcript would not reach, or one with no name.
pub fn check_prompt(name: &str, prompt: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("A custom mode needs a name".into());
    }
    if !prompt.contains(SLOT) {
        return Err(format!("A custom mode's prompt needs {SLOT}"));
    }
    Ok(())
}

/// Why a custom mode is not sent, or `None` to send it. Without a key the
/// request could only fail, and without the slot only the prompt would go,
/// so the LLM's reply would be pasted with nothing of what was said in it.
pub fn send_problem(api_key: &str, prompt: &str) -> Option<&'static str> {
    if api_key.trim().is_empty() {
        Some("no API key")
    } else if !prompt.contains(SLOT) {
        Some("the prompt has no ${output}")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> AppSettings {
        crate::settings::get_default_settings()
    }

    fn names(s: &AppSettings) -> Vec<&str> {
        s.post_process_prompts
            .iter()
            .map(|p| p.name.as_str())
            .collect()
    }

    #[test]
    fn trial_modes_replace_the_untouched_upstream_prompt() {
        let mut s = fresh();
        assert!(add_trial_modes(&mut s));
        assert_eq!(names(&s), ["整える", "要点をまとめる"]);
        assert_eq!(
            s.post_process_selected_prompt_id.as_deref(),
            Some("speakbreezy_tidy")
        );
    }

    #[test]
    fn trial_modes_are_added_once() {
        let mut s = fresh();
        add_trial_modes(&mut s);
        s.post_process_prompts.remove(1);
        s.post_process_selected_prompt_id = None;
        assert!(!add_trial_modes(&mut s));
        assert_eq!(names(&s), ["整える"]);
        assert_eq!(s.post_process_selected_prompt_id, None);
    }

    #[test]
    fn prompts_the_user_made_stay() {
        let mut s = fresh();
        s.post_process_prompts.push(LLMPrompt {
            id: "prompt_1".into(),
            name: "git".into(),
            prompt: "${output}".into(),
        });
        s.post_process_selected_prompt_id = Some("prompt_1".into());
        add_trial_modes(&mut s);
        assert_eq!(
            names(&s),
            ["Improve Transcriptions", "git", "整える", "要点をまとめる"]
        );
        assert_eq!(
            s.post_process_selected_prompt_id.as_deref(),
            Some("speakbreezy_tidy")
        );
    }

    #[test]
    fn a_taken_name_is_not_added_again() {
        let mut s = fresh();
        s.post_process_prompts = vec![LLMPrompt {
            id: "prompt_2".into(),
            name: "整える".into(),
            prompt: "mine ${output}".into(),
        }];
        add_trial_modes(&mut s);
        assert_eq!(names(&s), ["整える", "要点をまとめる"]);
        assert_eq!(s.post_process_prompts[0].prompt, "mine ${output}");
        assert_eq!(
            s.post_process_selected_prompt_id.as_deref(),
            Some("prompt_2")
        );
    }

    #[test]
    fn every_trial_mode_sends_the_transcript() {
        for (_, name, prompt) in TRIAL_MODES {
            assert!(check_prompt(name, prompt).is_ok(), "{name}");
        }
    }

    #[test]
    fn llm_is_fixed_to_the_correction_model() {
        let mut s = fresh();
        assert!(fix_llm(&mut s));
        assert_eq!(s.post_process_provider_id, "anthropic");
        assert_eq!(s.post_process_models["anthropic"], llm::MODEL);
        assert!(!fix_llm(&mut s));
    }

    #[test]
    fn a_removed_mode_goes_back_where_it_was() {
        let mut s = fresh();
        add_trial_modes(&mut s);
        let tidy = s.post_process_prompts.remove(0);
        s.post_process_selected_prompt_id = Some("speakbreezy_summary".into());
        restore(&mut s, 0, tidy.clone(), true).unwrap();
        assert_eq!(names(&s), ["整える", "要点をまとめる"]);
        assert_eq!(
            s.post_process_selected_prompt_id.as_deref(),
            Some("speakbreezy_tidy")
        );
        assert!(restore(&mut s, 0, tidy, false).is_err());
    }

    #[test]
    fn an_old_mode_without_the_slot_goes_back_too() {
        let mut s = fresh();
        let old = LLMPrompt {
            id: "prompt_3".into(),
            name: "old".into(),
            prompt: "要約して".into(),
        };
        restore(&mut s, 9, old, false).unwrap();
        assert_eq!(s.post_process_prompts.last().unwrap().id, "prompt_3");
    }

    #[test]
    fn nothing_is_sent_without_a_key_or_the_slot() {
        assert!(send_problem("", "文：${output}").is_some());
        assert!(send_problem(" ", "文：${output}").is_some());
        assert!(send_problem("k", "要約して").is_some());
        assert_eq!(send_problem("k", "文：${output}"), None);
    }

    #[test]
    fn tray_lists_modes_only_while_the_key_is_on() {
        let mut s = fresh();
        add_trial_modes(&mut s);
        assert_eq!(tray_modes(&s), None);
        s.post_process_enabled = true;
        let modes = tray_modes(&s).unwrap();
        assert_eq!(modes.modes.len(), 2);
        assert_eq!(modes.selected.as_deref(), Some("speakbreezy_tidy"));
    }

    #[test]
    fn prompts_without_the_transcript_or_a_name_are_refused() {
        assert!(check_prompt("a", "要約して").is_err());
        assert!(check_prompt(" ", "${output}").is_err());
        assert!(check_prompt("a", "文：${output}").is_ok());
    }
}
