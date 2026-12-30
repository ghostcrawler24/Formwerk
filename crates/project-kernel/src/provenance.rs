//! Provenance Log der KI (#227): every order to the AI in Approval or Full Access that
//! proposed something leaves a file of its own under `provenance/ai/`, named after the date,
//! the time and a short random ID (two branches never change the same file), with one JSON
//! line. An order that proposed nothing, and every order in Ask, leaves none (the project
//! logs changes, not conversations); an open AI Change Set that lapses leaves its file with
//! the entries still open `rejected` and the message „verfallen: <Grund>“:
//!
//! ```json
//! {"time":"2026-10-24T14:03:22Z","provider":"claude","model":"claude-opus-5-5",
//!  "mode":"approval","request":"Lege eine Wand an, parallel zu #wall-001",
//!  "result":{"entries":[{"entityId":"wall-002","operation":"created",
//!    "decision":"accepted","title":"Wand anlegen"}]},
//!  "repairAttempts":0,"tokens":{"input":1200,"output":340}}
//! ```
//!
//! `request` is the text of the user with its references and the names of its attachments,
//! `result.entries` what the order did to which 3D Object: `decision` is `accepted`,
//! `rejected` or `blocked`, `message` says why an entry is blocked, `title` names the command
//! the AI proposed. A blocked entry that names no 3D Object has no `entityId` and no
//! `operation`. An AI Patch (#513) has `patch`, its file and its operations. The raw answer of
//! the AI is not kept.
//!
//! The kernel reads the lines of these files as [`ProvenanceEntry`]s instead of only counting
//! them ([`crate::ProvenanceLog::entries`]); a line that is no valid entry is a Validation
//! Warning at the log, not an Error: the log is no part of the model. Other Provenance Logs
//! (`provenance.jsonl`, `provenance/**` outside `ai/`) stay free-form: their lines are only
//! counted. Writing an entry ([`write_ai_provenance`]) is no change of the model: it has no
//! Undo Step, so Rückgängig never takes the file back.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::validation::ValidationDiagnostic;
use crate::writing::write_changed_records;
use crate::{ChangeOperation, ChangedRecord, ProjectKernelError, ProjectSnapshot, load_project};

/// The folder of the Provenance Log of the AI, relative to the project folder.
const AI_FOLDER: &str = "provenance/ai";

/// One order to the AI as its Provenance Log records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceEntry {
    /// When the order ended, RFC 3339 in UTC.
    pub time: String,
    /// The ID of the provider, e.g. `claude`.
    pub provider: String,
    /// The model the order went to; left out when the provider took its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The AI Interaction Mode: `approval` or `fullAccess`.
    pub mode: ProvenanceMode,
    /// What the user wrote, with references, and the names of the attachments.
    pub request: String,
    pub result: ProvenanceResult,
    /// How many AI Repair Attempts the order used.
    #[serde(default)]
    pub repair_attempts: u32,
    #[serde(default)]
    pub tokens: ProvenanceTokens,
}

/// What the order did, as the AI Change Set decided it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceResult {
    pub entries: Vec<ProvenanceResultEntry>,
}

/// One 3D Object an order changed, or tried to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceResultEntry {
    /// ID of the Project Entity; none for an entry that names none, e.g. an invalid proposal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    /// `created`, `updated` or `deleted`; none with no `entity_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<ChangeOperation>,
    pub decision: ProvenanceDecision,
    /// The command the AI proposed, e.g. „Wand anlegen“, or the AI Patch with its file and
    /// fields.
    #[serde(default)]
    pub title: String,
    /// Why a blocked entry is blocked, or „verfallen: <Grund>“ for a rejected one that
    /// lapsed undecided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The AI Patch the AI proposed (#513), at the first entry of what it changed; none for a
    /// command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<ProvenancePatch>,
}

/// An AI Patch as the AI proposed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvenancePatch {
    /// Path of its file, relative to the project folder, joined with `/`.
    pub path: String,
    /// Its operations, a JSON Patch (RFC 6902).
    pub operations: serde_json::Value,
}

/// The AI Interaction Mode of an order in its Provenance Log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProvenanceMode {
    /// Never written: an order in Ask leaves no log.
    Ask,
    Approval,
    FullAccess,
}

/// What became of an entry of an AI Change Set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProvenanceDecision {
    Accepted,
    Rejected,
    Blocked,
}

/// The tokens an order used, all requests together.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceTokens {
    pub input: u64,
    pub output: u64,
}

/// A line of a Provenance Log of the AI that is no valid [`ProvenanceEntry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidProvenanceLine {
    /// The number of the line in its file, from 1 (blank lines count).
    pub line: usize,
    /// Why not, in the wording of the JSON reader.
    pub reason: String,
}

/// Whether `path` is a Provenance Log of the AI: a file under `provenance/ai/`.
pub(crate) fn is_ai_log_path(path: &Path) -> bool {
    path.starts_with(AI_FOLDER)
}

/// The entries and the invalid lines of a Provenance Log of the AI with the text `text`.
pub(crate) fn read_lines(text: &str) -> (Vec<ProvenanceEntry>, Vec<InvalidProvenanceLine>) {
    let mut entries = Vec::new();
    let mut invalid = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str(line) {
            Ok(entry) => entries.push(entry),
            Err(error) => invalid.push(InvalidProvenanceLine {
                line: index + 1,
                reason: error.to_string(),
            }),
        }
    }
    (entries, invalid)
}

/// A Validation Warning per invalid line of the Provenance Logs of the AI.
pub(crate) fn provenance_warnings(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for log in snapshot.provenance_logs() {
        for line in log.invalid_lines() {
            diagnostics.push(ValidationDiagnostic::warning(
                Some(log.record_path().to_path_buf()),
                format!(
                    "Provenance Log line {} is not a valid AI entry: {}",
                    line.line, line.reason
                ),
            ));
        }
    }
}

/// Writes `entry` as the one line of the new file `provenance/ai/<file_stem>.jsonl` in the
/// project folder `root` and returns its path relative to `root`. It is no change of the
/// model: no Validation, no Undo Step, no other record changes.
///
/// A file of that name already there is [`ProjectKernelError::InvalidChange`], as is a stem
/// that is no plain file name; nothing is written then.
pub fn write_ai_provenance(
    root: impl AsRef<Path>,
    file_stem: &str,
    entry: &ProvenanceEntry,
) -> Result<PathBuf, ProjectKernelError> {
    write_ai_provenance_to(&load_project(root)?, file_stem, entry)?;
    Ok(ai_log_path(file_stem))
}

/// [`write_ai_provenance`] for a caller that loaded the project itself: writes `entry` into the
/// folder of `snapshot`, which must be the state on disk, and returns the state with it.
pub fn write_ai_provenance_to(
    snapshot: &ProjectSnapshot,
    file_stem: &str,
    entry: &ProvenanceEntry,
) -> Result<ProjectSnapshot, ProjectKernelError> {
    let plain = !file_stem.is_empty()
        && file_stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !plain {
        return Err(ProjectKernelError::invalid_change(format!(
            "provenance file name {file_stem:?} may only have letters, digits, - and _"
        )));
    }
    let path = ai_log_path(file_stem);
    if snapshot.record(&path).is_some() {
        return Err(ProjectKernelError::invalid_change(format!(
            "provenance file {} exists",
            path.display().to_string().replace('\\', "/")
        )));
    }
    let mut text = serde_json::to_string(entry).map_err(|error| {
        ProjectKernelError::invalid_change(format!("provenance entry cannot be written: {error}"))
    })?;
    text.push('\n');
    let records = [ChangedRecord::new(snapshot, path, Some(text))];
    write_changed_records(snapshot.root(), &records)?;
    Ok(snapshot.with_changes(&records))
}

/// The path of the Provenance Log of the AI `file_stem`, relative to the project folder.
fn ai_log_path(file_stem: &str) -> PathBuf {
    PathBuf::from(format!("{AI_FOLDER}/{file_stem}.jsonl"))
}
