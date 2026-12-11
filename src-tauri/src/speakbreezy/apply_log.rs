//! The apply log: what each step of a dictation did (the rules, the LLM, the
//! hint words, the paste), kept with its history entry and gone with it
//! (docs/speakbreezy/02-architecture.md, "適用ログと回帰テスト").

use std::time::Duration;

use serde::{Deserialize, Serialize};
use specta::Type;

use super::correction::{Failure, Rejection};
use super::focus::PasteReport;
use super::llm::Outcome;
use super::replacements::Trace;
use crate::clipboard::PasteOutcome;

/// Bumped when the shape changes in a way an older log can't be read as.
const VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ApplyLog {
    pub version: u32,
    /// What the model heard, before the rules and the LLM.
    pub heard: String,
    pub rules: Vec<RuleHit>,
    /// The fillers removed, as they were said.
    pub fillers: Vec<String>,
    pub llm: LlmLog,
    pub hints: HintLog,
    /// The LLM's pairs that go to the learned record (unless removed).
    pub learned: Vec<LoggedPair>,
    /// The suspicious words the LLM left as they were (counted as unfixed).
    pub unfixed: Vec<String>,
    pub paste: PasteLog,
    pub timings: Timings,
}

/// A rule that matched: where it is and what each match changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RuleHit {
    /// The layer file, as its notice names it (`user/replacements.csv`).
    pub file: String,
    pub line: u32,
    pub from: String,
    pub to: String,
    pub changes: Vec<LoggedChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct LoggedChange {
    pub before: String,
    pub after: String,
}

/// Whether the dictation went to the LLM, and what came of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LlmLog {
    /// LLM correction is off, or there was nothing to send.
    #[default]
    Off,
    NoKey,
    /// Upstream's post-processing key was used instead.
    PostProcess,
    /// Nothing suspicious was left.
    NotSent,
    Sent {
        suspects: Vec<String>,
        result: LlmResult,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LlmResult {
    Corrected {
        applied: Vec<LoggedPair>,
        rejected: Vec<RejectedPair>,
    },
    Failed {
        reason: FailureKind,
        /// The HTTP status, for `status`.
        status: Option<u16>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct LoggedPair {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RejectedPair {
    pub from: String,
    pub to: String,
    pub reason: RejectionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RejectionKind {
    NotATerm,
    NotInReply,
    NoPlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    Timeout,
    Network,
    Request,
    Status,
    Refused,
    Truncated,
    Malformed,
}

/// The hint words the transcription got.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HintLog {
    pub words: Vec<String>,
    /// Past Whisper's room by the estimate, so likely cut off.
    pub dropped: Vec<String>,
    /// Those of `words` the model wrote in what it heard.
    pub in_text: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PasteLog {
    /// Not pasted yet: the log is written once the paste is done.
    #[default]
    Pending,
    /// `joined` line breaks became spaces.
    Pasted {
        process: Option<String>,
        joined: u32,
    },
    /// The focus moved since recording started, so it was copied instead.
    Copied {
        started: Option<String>,
        now: Option<String>,
    },
    /// The paste method is "none": not pasted.
    Skipped,
    /// Handed to the user's script.
    Script,
    /// The window runs as administrator and drops the keys.
    Blocked,
    Failed,
    /// Nothing was left to paste.
    Nothing,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Timings {
    pub transcribe_ms: u32,
    pub llm_ms: Option<u32>,
    /// From the end of the recording to the paste.
    pub total_ms: Option<u32>,
}

impl ApplyLog {
    /// The log as it stands before anything is recorded from the dictation
    /// (that waits for the user's hook, which a cancel can stop).
    pub fn before_recording(&self) -> ApplyLog {
        ApplyLog {
            learned: Vec::new(),
            unfixed: Vec::new(),
            ..self.clone()
        }
    }
}

/// What a dictation went through up to the paste.
pub struct Steps<'a> {
    pub heard: &'a str,
    pub trace: Trace,
    pub post_process: bool,
    pub outcome: &'a Outcome,
    pub suspects: Vec<String>,
    pub hints: (Vec<String>, Vec<String>),
    pub learned: Vec<(String, String)>,
    pub unfixed: Vec<String>,
    pub transcribe: Duration,
    pub llm: Option<Duration>,
}

fn ms(d: Duration) -> u32 {
    u32::try_from(d.as_millis()).unwrap_or(u32::MAX)
}

fn llm_log(post_process: bool, outcome: &Outcome, suspects: Vec<String>) -> LlmLog {
    if post_process {
        return LlmLog::PostProcess;
    }
    let result = match outcome {
        Outcome::Off => return LlmLog::Off,
        Outcome::NoKey => return LlmLog::NoKey,
        Outcome::NotSent => return LlmLog::NotSent,
        Outcome::Corrected(c) => LlmResult::Corrected {
            applied: c
                .pairs
                .iter()
                .map(|p| LoggedPair {
                    from: p.from.clone(),
                    to: p.to.clone(),
                })
                .collect(),
            rejected: c
                .rejected
                .iter()
                .map(|(p, why)| RejectedPair {
                    from: p.from.clone(),
                    to: p.to.clone(),
                    reason: match why {
                        Rejection::NotATerm => RejectionKind::NotATerm,
                        Rejection::NotInReply => RejectionKind::NotInReply,
                        Rejection::NoPlace => RejectionKind::NoPlace,
                    },
                })
                .collect(),
        },
        // Only the kind: a network error's text can hold the URL or more.
        Outcome::Failed(why) => {
            let (reason, status) = match why {
                Failure::Timeout => (FailureKind::Timeout, None),
                Failure::Network(_) => (FailureKind::Network, None),
                Failure::Request(_) => (FailureKind::Request, None),
                Failure::Status(code) => (FailureKind::Status, Some(*code)),
                Failure::Refused => (FailureKind::Refused, None),
                Failure::Truncated => (FailureKind::Truncated, None),
                Failure::Malformed(_) => (FailureKind::Malformed, None),
            };
            LlmResult::Failed { reason, status }
        }
    };
    LlmLog::Sent { suspects, result }
}

/// Whether `word` is in `text`; ASCII case aside, as a model may write a
/// hint word in another case.
fn written(text: &str, word: &str) -> bool {
    !word.is_empty() && text.to_lowercase().contains(&word.to_lowercase())
}

/// The log of a dictation up to the paste; the paste is filled in after.
pub fn build(steps: Steps) -> ApplyLog {
    let (words, dropped) = steps.hints;
    let in_text = words
        .iter()
        .filter(|w| written(steps.heard, w))
        .cloned()
        .collect();
    ApplyLog {
        version: VERSION,
        heard: steps.heard.to_string(),
        rules: steps
            .trace
            .hits
            .into_iter()
            .map(|hit| RuleHit {
                file: hit.file.to_string(),
                line: u32::try_from(hit.line).unwrap_or(u32::MAX),
                from: hit.from,
                to: hit.to,
                changes: hit
                    .changes
                    .into_iter()
                    .map(|c| LoggedChange {
                        before: c.before,
                        after: c.after,
                    })
                    .collect(),
            })
            .collect(),
        fillers: steps.trace.fillers,
        llm: llm_log(steps.post_process, steps.outcome, steps.suspects),
        hints: HintLog {
            words,
            dropped,
            in_text,
        },
        learned: steps
            .learned
            .into_iter()
            .map(|(from, to)| LoggedPair { from, to })
            .collect(),
        unfixed: steps.unfixed,
        paste: PasteLog::Pending,
        timings: Timings {
            transcribe_ms: ms(steps.transcribe),
            llm_ms: steps.llm.map(ms),
            total_ms: None,
        },
    }
}

/// What the paste did, from its result and the focus check's report.
pub fn paste_log(result: &Result<PasteOutcome, String>, report: Option<PasteReport>) -> PasteLog {
    match (result, report) {
        (Ok(PasteOutcome::Blocked), _) => PasteLog::Blocked,
        (Err(_), _) => PasteLog::Failed,
        (Ok(_), Some(PasteReport::CopiedInstead { started, now })) => {
            PasteLog::Copied { started, now }
        }
        (Ok(_), Some(PasteReport::NotPasted { script: false })) => PasteLog::Skipped,
        (Ok(_), Some(PasteReport::NotPasted { script: true })) => PasteLog::Script,
        (Ok(PasteOutcome::CopiedInstead), _) => PasteLog::Copied {
            started: None,
            now: None,
        },
        (Ok(PasteOutcome::Pasted), Some(PasteReport::Pasted { process, joined })) => {
            PasteLog::Pasted {
                process,
                joined: u32::try_from(joined).unwrap_or(u32::MAX),
            }
        }
        (Ok(PasteOutcome::Pasted), None) => PasteLog::Pasted {
            process: None,
            joined: 0,
        },
    }
}

/// The log as stored in the history database.
pub fn to_json(log: &ApplyLog) -> Option<String> {
    serde_json::to_string(log).ok()
}

/// A stored log, or `None` if it isn't one this version can read.
pub fn from_json(json: &str) -> Option<ApplyLog> {
    serde_json::from_str::<ApplyLog>(json)
        .ok()
        .filter(|log| log.version == VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speakbreezy::correction::{Correction, Pair as LlmPair};
    use crate::speakbreezy::replacements::{Change as RuleChange, Hit};

    fn trace() -> Trace {
        Trace {
            hits: vec![Hit {
                file: "standard/ai/replacements.csv",
                line: 2,
                from: "クロードコード".into(),
                to: "Claude Code".into(),
                changes: vec![RuleChange {
                    before: "クロードコード".into(),
                    after: "Claude Code".into(),
                }],
            }],
            fillers: vec!["えー".into()],
        }
    }

    fn steps(outcome: &Outcome) -> Steps<'_> {
        Steps {
            heard: "えー、クロードコードでpackage.jsonのユーズオースを見て",
            trace: trace(),
            post_process: false,
            outcome,
            suspects: vec!["ユーズオース".into()],
            hints: (
                vec!["Package.json".into(), "useAuth".into()],
                vec!["Zustand".into()],
            ),
            learned: vec![("ユーズオース".into(), "useAuth".into())],
            unfixed: Vec::new(),
            transcribe: Duration::from_millis(700),
            llm: Some(Duration::from_millis(1400)),
        }
    }

    #[test]
    fn a_corrected_dictation_logs_each_step() {
        let outcome = Outcome::Corrected(Correction {
            text: "Claude Codeでpackage.jsonのuseAuthを見て".into(),
            pairs: vec![LlmPair {
                from: "ユーズオース".into(),
                to: "useAuth".into(),
                context_free: true,
            }],
            rejected: vec![(
                LlmPair {
                    from: "見て".into(),
                    to: "確認して".into(),
                    context_free: false,
                },
                Rejection::NotATerm,
            )],
        });
        let log = build(steps(&outcome));
        assert_eq!(
            log.heard,
            "えー、クロードコードでpackage.jsonのユーズオースを見て"
        );
        assert_eq!(log.rules[0].file, "standard/ai/replacements.csv");
        assert_eq!(log.rules[0].line, 2);
        assert_eq!(log.fillers, ["えー"]);
        assert_eq!(
            log.llm,
            LlmLog::Sent {
                suspects: vec!["ユーズオース".into()],
                result: LlmResult::Corrected {
                    applied: vec![LoggedPair {
                        from: "ユーズオース".into(),
                        to: "useAuth".into()
                    }],
                    rejected: vec![RejectedPair {
                        from: "見て".into(),
                        to: "確認して".into(),
                        reason: RejectionKind::NotATerm
                    }],
                }
            }
        );
        // Case aside: the model may write a hint word another way.
        assert_eq!(log.hints.in_text, ["Package.json"]);
        assert_eq!(log.hints.dropped, ["Zustand"]);
        assert_eq!(log.timings.transcribe_ms, 700);
        assert_eq!(log.timings.llm_ms, Some(1400));
        assert_eq!(log.paste, PasteLog::Pending);
        // Written before the hook: nothing recorded yet.
        let early = log.before_recording();
        assert!(early.learned.is_empty() && early.unfixed.is_empty());
        assert_eq!(early.rules, log.rules);
    }

    #[test]
    fn why_the_llm_was_not_used_is_logged() {
        assert_eq!(build(steps(&Outcome::Off)).llm, LlmLog::Off);
        assert_eq!(build(steps(&Outcome::NoKey)).llm, LlmLog::NoKey);
        assert_eq!(build(steps(&Outcome::NotSent)).llm, LlmLog::NotSent);
        let post = Steps {
            post_process: true,
            ..steps(&Outcome::Off)
        };
        assert_eq!(build(post).llm, LlmLog::PostProcess);
    }

    #[test]
    fn a_failure_keeps_only_its_kind() {
        let outcome = Outcome::Failed(Failure::Network("https://example.test/secret".into()));
        let log = build(steps(&outcome));
        assert_eq!(
            log.llm,
            LlmLog::Sent {
                suspects: vec!["ユーズオース".into()],
                result: LlmResult::Failed {
                    reason: FailureKind::Network,
                    status: None
                }
            }
        );
        let json = to_json(&log).unwrap();
        assert!(!json.contains("example.test"), "{json}");
        let status = build(steps(&Outcome::Failed(Failure::Status(401))));
        assert!(matches!(
            status.llm,
            LlmLog::Sent {
                result: LlmResult::Failed {
                    reason: FailureKind::Status,
                    status: Some(401)
                },
                ..
            }
        ));
    }

    #[test]
    fn the_paste_is_logged_from_its_result() {
        let pasted = Some(PasteReport::Pasted {
            process: Some("WindowsTerminal.exe".into()),
            joined: 2,
        });
        assert_eq!(
            paste_log(&Ok(PasteOutcome::Pasted), pasted),
            PasteLog::Pasted {
                process: Some("WindowsTerminal.exe".into()),
                joined: 2
            }
        );
        let copied = Some(PasteReport::CopiedInstead {
            started: Some("Code.exe".into()),
            now: Some("msedge.exe".into()),
        });
        assert_eq!(
            paste_log(&Ok(PasteOutcome::CopiedInstead), copied),
            PasteLog::Copied {
                started: Some("Code.exe".into()),
                now: Some("msedge.exe".into())
            }
        );
        assert_eq!(
            paste_log(&Ok(PasteOutcome::Blocked), None),
            PasteLog::Blocked
        );
        let script = Some(PasteReport::NotPasted { script: true });
        assert_eq!(
            paste_log(&Ok(PasteOutcome::Pasted), script),
            PasteLog::Script
        );
        let none = Some(PasteReport::NotPasted { script: false });
        assert_eq!(
            paste_log(&Ok(PasteOutcome::Pasted), none),
            PasteLog::Skipped
        );
        assert_eq!(paste_log(&Err("no".into()), None), PasteLog::Failed);
    }

    #[test]
    fn a_stored_log_reads_back_and_other_versions_are_left_out() {
        let log = build(steps(&Outcome::NotSent));
        let json = to_json(&log).unwrap();
        assert_eq!(from_json(&json), Some(log.clone()));
        let newer = json.replace("\"version\":1", "\"version\":2");
        assert_eq!(from_json(&newer), None);
        assert_eq!(from_json("not json"), None);
    }
}
