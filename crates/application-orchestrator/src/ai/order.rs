//! An order to the AI and how it ended, as the UI sends and gets them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use super::{AiDirectiveState, AiOrderUsage, AiSetEntry};

/// An order to the AI, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOrder {
    /// What the user wrote.
    pub text: String,
    /// The AI Interaction Mode of the order.
    pub mode: AiMode,
    /// The ID of the provider, e.g. `claude`; left out: the first one the orchestrator
    /// knows.
    #[serde(default)]
    #[specta(optional)]
    pub provider: Option<String>,
    /// The model by the provider's ID; left out: the provider's standard model.
    #[serde(default)]
    #[specta(optional)]
    pub model: Option<String>,
    /// The most rounds (request → tools → results) the order may take, 1 to 100 (#452); left
    /// out: [`super::DEFAULT_MAX_ROUNDS`]. The UI sends the setting of the user.
    #[serde(default)]
    #[specta(optional)]
    pub max_rounds: Option<u32>,
}

/// The AI Interaction Mode of an order: how far the AI may go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AiMode {
    /// The AI answers questions about the project and changes nothing: it gets only the
    /// reading tools, and the order writes nothing.
    Ask,
    /// The AI changes the project directly (#222): it proposes changes with the tools
    /// „Änderung vorschlagen“ and „Patch vorschlagen“, and the valid entries of its AI Change
    /// Set are applied in order once it answered, as one Undo Step „KI: <Auftrag gekürzt>“.
    FullAccess,
    /// The AI proposes changes, the user decides (#223): its AI Change Set stays open once it
    /// answered, its valid entries shown as a preview, until the user has accepted or
    /// rejected each entry ([`crate::Orchestrator::decide_ai_entries`]).
    Approval,
}

/// How an order ended, as the app reports it to the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOrderEnd {
    pub status: AiOrderStatus,
    /// What the chat shows of the order, in order: the AI's texts and a system line per
    /// tool the AI used, and at the end why it failed or that it was cancelled.
    pub lines: Vec<AiChatLine>,
    /// Whether the order changed the project (Full Access): the UI then reads its state
    /// anew. Left out: it did not.
    #[serde(default)]
    pub changed: bool,
    /// The IDs the AI selected with *Nach Kriterien auswählen* (#229), for the app to select
    /// in the active view instead of its selection; those of the last call, none if the AI
    /// selected nothing or the order did not end with an answer.
    #[serde(default)]
    pub select: Vec<String>,
    /// What the order took in tokens and estimated costs (#231), summed over its requests;
    /// left out if no request was answered (or the provider reported no tokens).
    #[serde(default)]
    #[specta(optional)]
    pub usage: Option<AiOrderUsage>,
}

/// Whether an order came to an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AiOrderStatus {
    /// The AI answered.
    Answered,
    /// The user cancelled the order; nothing was changed.
    Cancelled,
    /// The order ended without an answer, e.g. the provider failed; the last line says why.
    Failed,
}

/// A line of the chat that an order adds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AiChatLine {
    /// What the user wrote, shown on the right. An order never adds it: the UI puts it in
    /// front of the lines of the order, and it is part of the saved chat (#220).
    User {
        text: String,
        /// The AI Interaction Mode the order was sent in (#281); left out in a chat from
        /// before.
        #[serde(default)]
        #[specta(optional)]
        mode: Option<AiMode>,
    },
    /// A text of the AI, shown on the left.
    Ai { text: String },
    /// A line of the system: something done (`ok`, ✓) or failed (✗), e.g. a tool the AI
    /// used.
    System { ok: bool, text: String },
    /// The AI Change Set of an order in Full Access once it was applied: its entries in
    /// order, each with its Change Entries, warnings, or the kernel's message when blocked.
    ChangeSet { entries: Vec<AiSetEntry> },
    /// A line of the system that failed (✗) because of the API key, none set or refused
    /// (#218): the chat offers the way to *Einstellungen › Konten* with it.
    Account { text: String },
    /// The question whether to remember the AI Directive `text` (#517), with *Merken*
    /// ([`crate::Orchestrator::remember_ai_directive`] with `id`) and *Verwerfen* while it is
    /// `open`. The UI keeps the decision in `state`.
    Directive {
        id: String,
        /// The whole text that is kept, one line.
        text: String,
        state: AiDirectiveState,
    },
}

/// Cancels an order from another thread: [`crate::ai::run_ai_order`] asks it between the
/// steps of the order and then ends it without a further change. A request to the provider
/// already sent cannot be taken back; its answer is dropped. Clones cancel the same order.
#[derive(Debug, Clone, Default)]
pub struct AiCancel(Arc<AtomicBool>);

impl AiCancel {
    /// A cancel for an order that is not cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Cancels the order.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether the order was cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
