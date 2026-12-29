//! Nachfrage bei Sperren (#226): an entry of an AI Change Set that would change components
//! locked for the AI (AI Access or a locked Layer, #225) is blocked and asks the user, in
//! Approval as in Full Access, unless the AI replaces it by the same change without the locked
//! components (#512, `without_locked.rs`); the set stays open for it (see
//! `approval.rs`). The order does not wait for the answer: it ends, and the answer is an
//! operation of its own.
//!
//! *Einmalig erlauben* checks the entry again with its components allowed once; the
//! permission belongs to the set, so it holds for this order only. *Sperre aufheben* frees
//! the components as a change of the user (its own Undo Step „Für KI freigeben“) and checks
//! again; with a locked Layer among the locks only *Einmalig erlauben* is offered (the Layer
//! is unlocked in the Ebenen panel). Once valid, the entry is applied at once in Full Access
//! (Undo Step „KI: <Auftrag gekürzt>“) and acceptable in Approval.

use project_kernel::AiLock;
use serde::{Deserialize, Serialize};

use super::AiMode;
use super::approval::number;
use super::change_set::{AiEntryStatus, EntryCheck, SetEntry};
use crate::{AiAccess, ChangeEntry, ChangeResult, ChangeStatus, Orchestrator, OrchestratorError};

/// The question to the user for an entry blocked by a lock for the AI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiLockQuestion {
    /// The components locked for the AI that the entry would change, by ID, in the kernel's
    /// order.
    pub entity_ids: Vec<String>,
    /// Whether *Sperre aufheben* is offered: only when every lock is the AI Access of the
    /// component, not a locked Layer.
    pub unlockable: bool,
}

/// The user's answer to an [`AiLockQuestion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AiLockAnswer {
    /// *Einmalig erlauben*: the AI may change these components in this order.
    AllowOnce,
    /// *Sperre aufheben*: their AI Access becomes `free`, a change of the user.
    Unlock,
}

impl SetEntry {
    /// The question to the user when the entry is blocked by a lock for the AI.
    pub(crate) fn question(&self) -> Option<AiLockQuestion> {
        let EntryCheck::Locked { locked, .. } = &self.check else {
            return None;
        };
        let mut entity_ids: Vec<String> = Vec::new();
        for component in locked {
            if !entity_ids.iter().any(|id| id == component.entity_id()) {
                entity_ids.push(component.entity_id().to_string());
            }
        }
        Some(AiLockQuestion {
            entity_ids,
            unlockable: locked
                .iter()
                .all(|component| component.lock() == AiLock::AiAccess),
        })
    }
}

impl Orchestrator {
    /// Answers the question about the lock of the entry `number` of the open AI Change Set:
    /// *Einmalig erlauben* (`AllowOnce`) or *Sperre aufheben* (`Unlock`), then the entry is
    /// checked again. In Full Access a valid entry is applied at once as the Undo Step „KI:
    /// <Auftrag gekürzt>“; in Approval it becomes acceptable. The result holds the Change
    /// Entries of what changed: the freed components and the entry applied.
    ///
    /// An answer that cannot be given (no open set, an unknown or decided entry, one without
    /// a question, *Sperre aufheben* for a locked Layer) and an entry still blocked after it
    /// are a result with [`ChangeStatus::Blocked`] and its message. An error means there is
    /// no open project, or the kernel could not read or write the project folder.
    pub fn answer_ai_lock(
        &mut self,
        number: u32,
        answer: AiLockAnswer,
    ) -> Result<ChangeResult, OrchestratorError> {
        let index = (number as usize).wrapping_sub(1);
        let question = match self.ai_lock_question(index) {
            Ok(question) => question,
            Err(message) => return self.lock_answer_result(Vec::new(), Some(message)),
        };
        let mut entries = Vec::new();
        match answer {
            AiLockAnswer::AllowOnce => {
                if let Some(open) = self.ai.open_set.as_mut() {
                    open.set.allow_once(&question.entity_ids);
                }
                self.recheck_ai_set();
            }
            AiLockAnswer::Unlock if !question.unlockable => {
                return self.lock_answer_result(
                    Vec::new(),
                    Some(format!(
                        "Eintrag {number} betrifft einen gesperrten Layer: den Layer entsperrt \
                         man im Ebenen-Panel; hier geht nur „Einmalig erlauben“."
                    )),
                );
            }
            AiLockAnswer::Unlock => {
                // Its reload checks the open set again.
                let freed = self.change_ai_access(&question.entity_ids, AiAccess::Free)?;
                if freed.status != ChangeStatus::Accepted {
                    return Ok(freed);
                }
                entries = freed.entries;
            }
        }
        let still_blocked = |open: Option<&super::approval::OpenSet>| match open {
            Some(open) if open.set.entries()[index].is_valid() => None,
            Some(open) => Some(format!(
                "Eintrag {number} bleibt blockiert: {}.",
                open.set.entries()[index]
                    .shown(AiEntryStatus::Blocked)
                    .message
                    .unwrap_or_default()
            )),
            None => Some(format!("Eintrag {number} bleibt blockiert.")),
        };
        if let Some(message) = still_blocked(self.ai.open_set.as_ref()) {
            return self.lock_answer_result(entries, Some(message));
        }
        let mut open = self
            .ai
            .open_set
            .take()
            .expect("the entry is valid in the set");
        if open.mode != AiMode::FullAccess {
            self.ai.open_set = Some(open);
            return self.lock_answer_result(entries, None);
        }
        let applied = self.apply_ai_entries(&mut open.set, &[index], &open.order_text);
        let applied = match applied {
            Ok(applied) => applied.applied,
            Err(error) => {
                self.ai.open_set = Some(open);
                self.recheck_ai_set();
                return Err(error);
            }
        };
        let mut message = None;
        if applied.contains(&index) {
            open.decisions[index] = Some(AiEntryStatus::Accepted);
            if let EntryCheck::Valid {
                entries: kernel, ..
            } = &open.set.entries()[index].check
            {
                entries.extend(kernel.iter().map(ChangeEntry::from));
            }
        } else {
            message = still_blocked(Some(&open));
        }
        self.ai.open_set = Some(open);
        self.recheck_ai_set();
        self.lock_answer_result(entries, message)
    }

    /// The question about the lock of the entry `index` of the open set; the reason for the
    /// user if there is none to answer.
    fn ai_lock_question(&self, index: usize) -> Result<AiLockQuestion, String> {
        let Some(open) = &self.ai.open_set else {
            return Err("Es gibt keine offenen Vorschläge der KI.".to_string());
        };
        let Some(entry) = open.set.entries().get(index) else {
            return Err(format!("Es gibt keinen Eintrag {}.", number(index)));
        };
        if open.decisions[index].is_some() {
            return Err(format!(
                "Über Eintrag {} ist schon entschieden.",
                number(index)
            ));
        }
        entry
            .question()
            .ok_or_else(|| format!("Eintrag {} ist nicht für die KI gesperrt.", number(index)))
    }

    /// The result of an answer: accepted with the Change Entries `entries`, or blocked with
    /// `message`; a Provenance Log that could not be written meanwhile is its notice.
    fn lock_answer_result(
        &mut self,
        entries: Vec<ChangeEntry>,
        message: Option<String>,
    ) -> Result<ChangeResult, OrchestratorError> {
        Ok(ChangeResult {
            status: if message.is_none() {
                ChangeStatus::Accepted
            } else {
                ChangeStatus::Blocked
            },
            report: Vec::new(),
            message,
            notice: self.ai.log_failure.take(),
            state: self.project_state()?,
            entries,
        })
    }
}
