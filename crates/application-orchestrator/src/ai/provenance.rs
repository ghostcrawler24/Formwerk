//! Provenance Log der KI (#227): every order in Approval or Full Access that proposed
//! something leaves a file of its own under `provenance/ai/` in the project, named after the
//! date, the time and a short random ID, with one JSON line (the fields are those of
//! `project_kernel::ProvenanceEntry`). Approval writes it once the user decided over every
//! entry of the AI Change Set, rejected ones included; Full Access once the valid entries
//! are applied. An open AI Change Set that lapses (a new order, the project closed or another
//! opened, every open entry made invalid by a change of the user) writes it then, its open
//! entries rejected with the message „verfallen: <Grund>“. Ask writes nothing, and so does
//! an order that proposed nothing: the project logs changes, not conversations. The file is
//! no Undo Step: Rückgängig leaves it.
//!
//! Writing it is best effort: the entries are applied or decided already, and a log that
//! cannot be written (a read-only folder) does not take them back. The user is told: in Full
//! Access in the chat at once, in Approval with the next decision or answer about a lock (or
//! the next order, when a change of the user ended the set); a log lost when the project is
//! closed is not told.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use ai_provider::TokenUsage;
use project_kernel::{
    ChangeOperation as KernelOperation, ProjectKernelError, ProvenanceDecision, ProvenanceEntry,
    ProvenanceMode, ProvenanceResult, ProvenanceResultEntry, ProvenanceTokens,
};

use super::change_set::{AiEntryStatus, EntryCheck, EntryProposal, SetEntry};
use super::chat::ChatPlace;
use super::{AiMode, AiOrder};
use crate::calendar::rfc3339_utc;
use crate::projects::kernel_error;
use crate::{ChangeOperation, Orchestrator, OrchestratorError};

/// How many times a file name is drawn anew when a file of that name exists.
pub(super) const NAME_ATTEMPTS: usize = 8;

/// The folder of the Provenance Log of the AI in the project, as the kernel writes it.
const LOG_FOLDER: &str = "provenance/ai";

/// What the Provenance Log records of an order besides its result.
#[derive(Debug, Clone)]
pub(crate) struct OrderRecord {
    /// The ID of the provider the order went to.
    pub(crate) provider: String,
    /// The model the order went to: the one it named, else the standard model of the user
    /// (#220); `None` when neither is known and the provider took its own.
    pub(crate) model: Option<String>,
    pub(crate) mode: AiMode,
    /// What the user wrote, with references.
    pub(crate) request: String,
    /// How many AI Repair Attempts the order used.
    pub(crate) repair_attempts: u32,
    /// The tokens of all requests of the order.
    pub(crate) tokens: TokenUsage,
    /// Where the order stands in its conversation, for what becomes of its AI Change Set
    /// (#565); not logged. `None` if the conversation was not saved with it.
    pub(crate) place: Option<ChatPlace>,
}

impl OrderRecord {
    /// The record of `order` that went to the provider `provider` with the model `model`,
    /// with nothing used yet; it stands at `place` in its conversation.
    pub(crate) fn of(
        order: &AiOrder,
        provider: &str,
        model: Option<String>,
        place: Option<ChatPlace>,
    ) -> Self {
        Self {
            provider: provider.to_string(),
            model,
            mode: order.mode,
            request: order.text.clone(),
            repair_attempts: 0,
            tokens: TokenUsage::default(),
            place,
        }
    }

    /// Names the attachments of the order in the request (#230): their names or addresses,
    /// never their content.
    pub(crate) fn add_attachments(&mut self, names: &[String]) {
        if !names.is_empty() {
            self.request
                .push_str(&format!("\n\nAnhänge: {}", names.join(", ")));
        }
    }

    /// Adds the tokens of one more request.
    pub(crate) fn add_tokens(&mut self, tokens: TokenUsage) {
        self.tokens += tokens;
    }
}

/// The result entries of an entry of an AI Change Set that `status` says what became of:
/// one per 3D Object it changed (or would have changed, when rejected), one per 3D Object
/// that blocked it by its lock, or one without a 3D Object for an invalid proposal. The first of
/// an AI Patch (#513) also has its file and operations.
pub(crate) fn result_entries(
    entry: &SetEntry,
    status: AiEntryStatus,
) -> Vec<ProvenanceResultEntry> {
    let shown = entry.shown(status);
    let decision = match status {
        AiEntryStatus::Accepted => ProvenanceDecision::Accepted,
        AiEntryStatus::Rejected | AiEntryStatus::Lapsed => ProvenanceDecision::Rejected,
        AiEntryStatus::Blocked | AiEntryStatus::Open => ProvenanceDecision::Blocked,
    };
    let result = |entity_id: Option<String>, operation, message| ProvenanceResultEntry {
        entity_id,
        operation,
        decision,
        title: shown.title.clone(),
        message,
        patch: None,
    };
    let mut results: Vec<ProvenanceResultEntry> = if !shown.changes.is_empty() {
        shown
            .changes
            .iter()
            .map(|change| {
                let operation = match change.operation {
                    ChangeOperation::Created => KernelOperation::Created,
                    ChangeOperation::Updated => KernelOperation::Updated,
                    ChangeOperation::Deleted => KernelOperation::Deleted,
                };
                result(Some(change.entity_id.clone()), Some(operation), None)
            })
            .collect()
    } else {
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
    };
    if let (EntryProposal::Patch(patch), Some(first)) = (&entry.proposal, results.first_mut()) {
        first.patch = Some(patch.provenance());
    }
    results
}

/// What the user reads of an entry that lapsed undecided (E3) for `reason`.
pub(super) fn lapsed_text(reason: &str) -> String {
    format!("verfallen: {reason}")
}

/// The result entries of an entry of an AI Change Set that lapsed undecided (E3): rejected,
/// with the message „verfallen: <`reason`>“.
pub(crate) fn lapsed_entries(entry: &SetEntry, reason: &str) -> Vec<ProvenanceResultEntry> {
    result_entries(entry, AiEntryStatus::Lapsed)
        .into_iter()
        .map(|result| ProvenanceResultEntry {
            message: Some(lapsed_text(reason)),
            ..result
        })
        .collect()
}

/// What the user reads when the Provenance Log of an order could not be written.
pub(crate) fn log_failure(error: &OrchestratorError) -> String {
    format!("Der Provenance Log konnte nicht geschrieben werden: {error}")
}

impl Orchestrator {
    /// Writes the Provenance Log of the order `record` with its result `entries` into the
    /// project as a file of its own, and makes the state with it the open one. Nothing is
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
        let time = rfc3339_utc(self.ai_now());
        let entry = ProvenanceEntry {
            time: time.clone(),
            provider: record.provider.clone(),
            model: record.model.clone(),
            mode: match record.mode {
                AiMode::Ask => ProvenanceMode::Ask,
                AiMode::Approval => ProvenanceMode::Approval,
                AiMode::FullAccess => ProvenanceMode::FullAccess,
            },
            request: record.request.clone(),
            result: ProvenanceResult { entries },
            repair_attempts: record.repair_attempts,
            tokens: ProvenanceTokens {
                input: record.tokens.input,
                output: record.tokens.output,
            },
        };
        let mut disk = self
            .load_for_change(&folder)
            .map_err(|error| kernel_error(&folder, error))?;
        let mut attempt = 0;
        loop {
            let stem = file_stem(&time, attempt);
            match disk.write_ai_provenance(&stem, &entry) {
                Ok(()) => break,
                // A file of that name exists: draw another.
                Err(ProjectKernelError::InvalidChange { .. })
                    if attempt + 1 < NAME_ATTEMPTS && exists(&folder, &stem) =>
                {
                    attempt += 1;
                }
                Err(error) => return Err(self.change_failed(disk, error)),
            }
        }
        self.adopt(disk)?;
        Ok(())
    }
}

/// Whether the project in `folder` has a Provenance Log of the AI named `stem`.
fn exists(folder: &Path, stem: &str) -> bool {
    folder
        .join(LOG_FOLDER)
        .join(format!("{stem}.jsonl"))
        .exists()
}

/// `<yyyymmdd>-<hhmmss>-<six hex digits>` for the time `time` (RFC 3339 in UTC); the
/// digits are drawn anew with each `attempt`.
pub(super) fn file_stem(time: &str, attempt: usize) -> String {
    let digits: String = time.chars().filter(char::is_ascii_digit).collect();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let random = RandomState::new().hash_one((nanos, attempt)) & 0xff_ffff;
    format!("{}-{}-{random:06x}", &digits[..8], &digits[8..14])
}
