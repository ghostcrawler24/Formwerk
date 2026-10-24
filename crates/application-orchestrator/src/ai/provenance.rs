//! Provenance Log der KI (#227): every order in Approval or Full Access that proposed
//! something leaves a file of its own under `provenance/ai/` in the project, named after the
//! date, the time and a short random ID, with one JSON line (the fields are those of
//! `project_kernel::ProvenanceEntry`). Approval writes it once the user decided over every
//! entry of the AI Change Set, rejected ones included; Full Access once the valid entries
//! are applied. Ask writes nothing, and so does an order that proposed nothing: the project
//! logs changes, not conversations. The file is no Undo Step: Rückgängig leaves it.
//!
//! Writing it is best effort: the entries are applied or decided already, and a log that
//! cannot be written (a read-only folder) does not take them back. In Full Access the chat
//! says so; in Approval the failure is lost, as the decision happens during a reload.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::time::{SystemTime, UNIX_EPOCH};

use ai_provider::TokenUsage;
use project_kernel::{
    ProjectKernelError, ProvenanceDecision, ProvenanceEntry, ProvenanceResult,
    ProvenanceResultEntry, ProvenanceTokens, write_ai_provenance,
};

use super::change_set::{AiEntryStatus, EntryCheck, SetEntry};
use super::{AiMode, AiOrder};
use crate::projects::kernel_error;
use crate::recent_projects::rfc3339_utc;
use crate::{ChangeOperation, Orchestrator, OrchestratorError};

/// How many times a file name is drawn anew when a file of that name exists.
const NAME_ATTEMPTS: usize = 8;

/// What the Provenance Log records of an order besides its result.
#[derive(Debug, Clone)]
pub(crate) struct OrderRecord {
    /// The ID of the provider the order went to.
    pub(crate) provider: String,
    /// The model the order asked for; `None`: the provider's standard model.
    pub(crate) model: Option<String>,
    pub(crate) mode: AiMode,
    /// What the user wrote, with references.
    pub(crate) request: String,
    /// How many AI Repair Attempts the order used.
    pub(crate) repair_attempts: u32,
    /// The tokens of all requests of the order.
    pub(crate) tokens: TokenUsage,
}

impl OrderRecord {
    /// The record of `order` that went to the provider `provider`, with nothing used yet.
    pub(crate) fn of(order: &AiOrder, provider: &str) -> Self {
        Self {
            provider: provider.to_string(),
            model: order.model.clone(),
            mode: order.mode,
            request: order.text.clone(),
            repair_attempts: 0,
            tokens: TokenUsage::default(),
        }
    }

    /// Names the attachments of the order in the request (#230): their names or addresses,
    /// never their content.
    pub(crate) fn add_attachments(&mut self, names: &[String]) {
        if !names.is_empty() {
            self.request.push_str(&format!(
                "

Anhänge: {}",
                names.join(", ")
            ));
        }
    }

    /// Adds the tokens of one more request.
    pub(crate) fn add_tokens(&mut self, tokens: TokenUsage) {
        self.tokens.input += tokens.input;
        self.tokens.output += tokens.output;
    }
}

/// The result entries of an entry of an AI Change Set that `status` says what became of:
/// one per 3D Object it changed (or would have changed, when rejected), one per 3D Object
/// that blocked it by its lock, or one without a 3D Object for an invalid proposal.
pub(crate) fn result_entries(
    entry: &SetEntry,
    status: AiEntryStatus,
) -> Vec<ProvenanceResultEntry> {
    let shown = entry.shown(status);
    let decision = match status {
        AiEntryStatus::Accepted => ProvenanceDecision::Accepted,
        AiEntryStatus::Rejected => ProvenanceDecision::Rejected,
        AiEntryStatus::Blocked | AiEntryStatus::Open => ProvenanceDecision::Blocked,
    };
    let result =
        |entity_id: Option<String>, operation: Option<&str>, message| ProvenanceResultEntry {
            entity_id,
            operation: operation.map(str::to_string),
            decision,
            title: shown.title.clone(),
            message,
        };
    if !shown.changes.is_empty() {
        return shown
            .changes
            .iter()
            .map(|change| {
                let operation = match change.operation {
                    ChangeOperation::Created => "created",
                    ChangeOperation::Updated => "updated",
                    ChangeOperation::Deleted => "deleted",
                };
                result(Some(change.entity_id.clone()), Some(operation), None)
            })
            .collect();
    }
    match &entry.check {
        EntryCheck::Locked { locked, .. } if !locked.is_empty() => locked
            .iter()
            .map(|locked| {
                result(
                    Some(locked.entity_id().to_string()),
                    None,
                    shown.message.clone(),
                )
            })
            .collect(),
        _ => vec![result(None, None, shown.message.clone())],
    }
}

impl Orchestrator {
    /// Writes the Provenance Log of the order `record` with its result `entries` into the
    /// project as a file of its own, and reloads the project so that it shows. Nothing is
    /// written for an order without entries.
    pub(crate) fn write_ai_provenance(
        &mut self,
        record: &OrderRecord,
        entries: Vec<ProvenanceResultEntry>,
    ) -> Result<(), OrchestratorError> {
        if entries.is_empty() {
            return Ok(());
        }
        let folder = self.open_folder()?;
        let time = rfc3339_utc(SystemTime::now());
        let entry = ProvenanceEntry {
            time: time.clone(),
            provider: record.provider.clone(),
            model: record.model.clone(),
            mode: mode_name(record.mode),
            request: record.request.clone(),
            result: ProvenanceResult { entries },
            repair_attempts: record.repair_attempts,
            tokens: ProvenanceTokens {
                input: record.tokens.input,
                output: record.tokens.output,
            },
        };
        let mut attempt = 0;
        loop {
            match write_ai_provenance(&folder, &file_stem(&time, attempt), &entry) {
                Ok(_) => break,
                // A file of that name exists: draw another.
                Err(ProjectKernelError::InvalidChange { .. }) if attempt + 1 < NAME_ATTEMPTS => {
                    attempt += 1;
                }
                Err(error) => return Err(kernel_error(&folder, error)),
            }
        }
        self.reload(&folder)?;
        Ok(())
    }
}

/// The name of `mode` as the order carries it: `approval` or `fullAccess`.
fn mode_name(mode: AiMode) -> String {
    match mode {
        AiMode::Ask => "ask",
        AiMode::Approval => "approval",
        AiMode::FullAccess => "fullAccess",
    }
    .to_string()
}

/// `<yyyymmdd>-<hhmmss>-<six hex digits>` for the time `time` (RFC 3339 in UTC); the
/// digits are drawn anew with each `attempt`.
fn file_stem(time: &str, attempt: usize) -> String {
    let digits: String = time.chars().filter(char::is_ascii_digit).collect();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let random = RandomState::new().hash_one((nanos, attempt)) & 0xff_ffff;
    format!("{}-{}-{random:06x}", &digits[..8], &digits[8..14])
}
