//! Reading the layered CSV files (replacements.csv, vocabulary.csv): where
//! each layer's file is, reading it again only when it changed, and one
//! notice for the lines any of them couldn't read
//! (docs/speakbreezy/02-architecture.md, "保存場所").

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use log::{info, warn};
use once_cell::sync::Lazy;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};

use crate::notices::{self, Notice, NoticeCode, NoticeSource};

/// A layer's file, and how the notice names it.
pub struct LayerFile {
    pub label: &'static str,
    pub path: PathBuf,
    /// Bundled with the app: its items can be turned off one by one.
    pub standard: bool,
}

/// A standard file bundled with the app: its path under the resources and
/// how the notice names it.
pub type StandardFile = (&'static str, &'static str);

/// The user's file (`user/<name>` in the app data folder), then the standard
/// ones bundled with the app (one per genre that is on), highest first.
pub fn layer_files(
    app: &AppHandle,
    user: &'static str,
    standard: &[StandardFile],
    missing_logged: &AtomicBool,
) -> Vec<LayerFile> {
    let mut files = Vec::new();
    match crate::portable::resolve_app_data(app, user) {
        Ok(path) => files.push(LayerFile {
            label: user,
            path,
            standard: false,
        }),
        Err(e) => warn!("No app data folder for {user}: {e}"),
    }
    files.extend(
        standard
            .iter()
            .filter_map(|file| standard_file(app, file, missing_logged)),
    );
    files
}

/// Where a bundled standard file is, logging once when one is missing.
pub fn standard_file(
    app: &AppHandle,
    &(resource, label): &StandardFile,
    missing_logged: &AtomicBool,
) -> Option<LayerFile> {
    match app.path().resolve(resource, BaseDirectory::Resource) {
        Ok(path) => {
            if !path.exists() && !missing_logged.swap(true, Ordering::Relaxed) {
                warn!("A bundled standard file is missing: {}", path.display());
            }
            Some(LayerFile {
                label,
                path,
                standard: true,
            })
        }
        Err(e) => {
            warn!("No resource folder for {label}: {e}");
            None
        }
    }
}

/// A file's contents as they were when read.
pub struct Cached<T> {
    stamp: Option<(Option<SystemTime>, u64)>,
    items: Arc<Vec<T>>,
    problem: Option<String>,
}

pub type Cache<T> = Lazy<Mutex<HashMap<PathBuf, Cached<T>>>>;

/// What a file holds, read again only when it changed, and what to tell the
/// user about it. A missing file holds nothing. `parse` returns the items and
/// the 1-based lines it couldn't read.
pub fn read_cached<T>(
    cache: &Mutex<HashMap<PathBuf, Cached<T>>>,
    file: &LayerFile,
    parse: impl Fn(&str) -> (Vec<T>, Vec<usize>),
) -> (Arc<Vec<T>>, Option<String>) {
    let stamp = fs::metadata(&file.path)
        .ok()
        .map(|meta| (meta.modified().ok(), meta.len()));
    let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(cached) = cache.get(&file.path) {
        if cached.stamp == stamp {
            return (Arc::clone(&cached.items), cached.problem.clone());
        }
    }
    let (items, problem) = match stamp.map(|_| fs::read(&file.path)) {
        None => (Vec::new(), None),
        Some(Ok(bytes)) => match String::from_utf8(bytes) {
            Ok(content) => {
                let (items, skipped) = parse(&content);
                let problem = (!skipped.is_empty()).then(|| skipped_detail(file.label, &skipped));
                (items, problem)
            }
            Err(e) => (Vec::new(), Some(format!("{}: {e}", file.label))),
        },
        Some(Err(e)) => {
            // A file being saved can fail to open: keep what was read before
            // and try again next time.
            let problem = Some(format!("{}: {e}", file.label));
            let items = cache
                .get(&file.path)
                .map_or_else(Arc::default, |cached| Arc::clone(&cached.items));
            return (items, problem);
        }
    };
    info!("Loaded {} row(s) from {}", items.len(), file.path.display());
    let items = Arc::new(items);
    cache.insert(
        file.path.clone(),
        Cached {
            stamp,
            items: Arc::clone(&items),
            problem: problem.clone(),
        },
    );
    (items, problem)
}

/// `user/replacements.csv (2): 3, 7` — how many lines were skipped, and which.
pub fn skipped_detail(label: &str, lines: &[usize]) -> String {
    let list: Vec<String> = lines.iter().map(usize::to_string).collect();
    format!("{label} ({}): {}", lines.len(), list.join(", "))
}

/// Where a file goes in the notice: replacement rules, then vocabulary; in
/// each, the layers highest first (project, user, standard).
fn order(label: &str) -> (bool, usize) {
    let layer = ["projects/", "user/", "standard/"]
        .iter()
        .position(|prefix| label.starts_with(prefix))
        .unwrap_or(3);
    (label.ends_with("vocabulary.csv"), layer)
}

/// Each file's current problem, and the notice last raised for them all.
#[derive(Default)]
struct Reported {
    /// In `order`.
    by_file: Vec<(&'static str, String)>,
    shown: Option<String>,
}

static REPORTED: Lazy<Mutex<Reported>> = Lazy::new(Mutex::default);

/// Records what reading these files found, and raises one notice for every
/// file with a problem, or clears it once none have. The same notice isn't
/// raised again, so a file that keeps failing to open doesn't pop up on every
/// dictation.
pub fn report_files(app: &AppHandle, results: &[(&'static str, Option<String>)]) {
    let mut reported = REPORTED.lock().unwrap_or_else(PoisonError::into_inner);
    for (label, problem) in results {
        let at = reported.by_file.iter().position(|(l, _)| l == label);
        match (problem, at) {
            (Some(detail), Some(i)) => reported.by_file[i].1 = detail.clone(),
            (Some(detail), None) => reported.by_file.push((label, detail.clone())),
            (None, Some(i)) => {
                reported.by_file.remove(i);
            }
            (None, None) => {}
        }
    }
    reported.by_file.sort_by_key(|(label, _)| order(label));
    let combined = (!reported.by_file.is_empty()).then(|| {
        reported
            .by_file
            .iter()
            .map(|(_, detail)| detail.as_str())
            .collect::<Vec<_>>()
            .join(" / ")
    });
    if reported.shown == combined {
        return;
    }
    match &combined {
        Some(detail) => {
            warn!("Rows skipped: {detail}");
            notices::raise_without_overlay(
                app,
                Notice::new(NoticeCode::ReplacementsSkipped, NoticeSource::Rules)
                    .with_detail(detail.clone()),
            );
        }
        None => notices::clear(app, NoticeSource::Rules),
    }
    reported.shown = combined;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(content: &str) -> (Vec<String>, Vec<usize>) {
        let mut items = Vec::new();
        let mut skipped = Vec::new();
        for (i, line) in content.lines().enumerate() {
            if line == "bad" {
                skipped.push(i + 1);
            } else {
                items.push(line.to_string());
            }
        }
        (items, skipped)
    }

    fn temp_file() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.csv");
        (dir, path)
    }

    static TEST_CACHE: Cache<String> = Lazy::new(Mutex::default);

    #[test]
    fn the_notice_lists_rules_then_vocabulary_by_layer() {
        let mut labels = vec![
            "standard/vocabulary.csv",
            "user/vocabulary.csv",
            "standard/replacements.csv",
            "user/replacements.csv",
        ];
        labels.sort_by_key(|l| order(l));
        assert_eq!(
            labels,
            vec![
                "user/replacements.csv",
                "standard/replacements.csv",
                "user/vocabulary.csv",
                "standard/vocabulary.csv",
            ]
        );
    }

    #[test]
    fn a_missing_file_holds_nothing() {
        let (_dir, path) = temp_file();
        let file = LayerFile {
            label: "user/file.csv",
            path,
            standard: false,
        };
        let (items, problem) = read_cached(&TEST_CACHE, &file, lines);
        assert!(items.is_empty());
        assert!(problem.is_none());
    }

    #[test]
    fn a_changed_file_is_read_again_and_skipped_lines_are_reported() {
        let (_dir, path) = temp_file();
        let file = LayerFile {
            label: "user/file.csv",
            path: path.clone(),
            standard: false,
        };
        fs::write(&path, "a\n").unwrap();
        assert_eq!(read_cached(&TEST_CACHE, &file, lines).0.len(), 1);
        fs::write(&path, "a\nbad\nb\n").unwrap();
        let (items, problem) = read_cached(&TEST_CACHE, &file, lines);
        assert_eq!(items.len(), 2);
        assert_eq!(problem.as_deref(), Some("user/file.csv (1): 2"));
    }

    #[test]
    fn a_file_that_is_not_utf8_is_reported_with_its_label() {
        let (_dir, path) = temp_file();
        let file = LayerFile {
            label: "standard/file.csv",
            path: path.clone(),
            standard: false,
        };
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        let (items, problem) = read_cached(&TEST_CACHE, &file, lines);
        assert!(items.is_empty());
        assert!(problem.unwrap().starts_with("standard/file.csv: "));
    }
}
