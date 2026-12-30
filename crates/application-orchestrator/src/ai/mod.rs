//! AI Orchestrator (M10, #216): the part of the Application Orchestrator that works with an
//! AI provider. It builds the context of an order, runs the loop „request → tool calls →
//! run the tools → results back“ up to an answer, and is the only way the AI reaches the
//! project: through the tools it offers, which use the operations of the orchestrator.
//!
//! The providers come from outside as [`ai_provider::AiProvider`] (ADR 0003); the app adds
//! them with [`Orchestrator::add_ai_provider`]. An order runs with [`run_ai_order`] on the
//! orchestrator behind its mutex: only building the context and running a tool take the
//! lock, never the call of the provider, so the UI keeps working while the AI thinks. The
//! app runs it on a thread of its own and reports its [`AiOrderEnd`] as an event;
//! [`AiCancel`] ends it without a change.
//!
//! Parts: `order.rs` (the order and its end, as the UI sends and gets them), `run.rs` (the
//! loop), `context.rs` (the system text in its parts and the overview of the model),
//! `catalogues.rs` (the CAD Attributes of the project in it, #515), `references.rs` (the
//! `#id` and `#id.parameter` references of the order and their details in the context),
//! `registry.rs` (the AI Command Registry: every tool of the AI with its modes and execution,
//! also those added from outside with [`Orchestrator::add_ai_tool`], #510), `tools.rs`
//! (Formwerk's own tools with their schemas), `commands/` (what each Component Kind registers
//! there: its commands with AI Examples and the fields they cover, #511), `state.rs` (the
//! providers the orchestrator knows and the store of their keys), `accounts.rs` (Konten: the
//! API keys as the UI sees them, #218), `servers.rs` (address and model of a local server,
//! #219).
//! Changes (#222): `proposal.rs` (the tool „Änderung vorschlagen“ and the changes the AI
//! may propose), `schema.rs` (JSON Schema from the specta types), `change_set.rs` (the AI
//! Change Set with check and AI Repair Attempt), `full_access.rs` (applying it as one Undo
//! Step), `approval.rs` (the open AI Change Set of Approval with its preview, #223),
//! `provenance.rs` (the Provenance Log of an order, #227), `lock_question.rs` (the question
//! to the user about a lock for the AI, #226), `without_locked.rs` (the one replacement of an
//! entry blocked by such a lock, #512), `attachments.rs` (files and links attached to an
//! order, #230).
//! Views and Saved Views (#595): `saved_views.rs` (what the AI proposes for them, why it is
//! refused, and how the context names them), `view_overrides.rs` (the same for View Overrides,
//! #596).
//! Both forms of an ID (#462): `ids.rs` (an earlier Branch ID read as today's ID in the
//! arguments of the tools and in references).
//! Reading files (#285): `project_files.rs` (the paths the AI may name and the text of a
//! file from the snapshot, for the tool `read_project_file`).
//! AI Patch (#513): `patch.rs` (the tool `propose_patch`, a JSON Patch on a file for a field
//! without a command, an entry of the AI Change Set like the commands).
//! Model choice and history (#220): `models.rs` (the providers with the models their
//! adapters ship, and the standard model per provider), `chat.rs` (the chat of a project),
//! `store.rs` (the small store in the user-local folder both use, and #231 after them).
//! Usage and costs (#231): `usage.rs` (the tokens of each order by day and provider),
//! `prices.rs` (the price list of the models, changeable by the user).
//! Doku für die KI (#286): `docs.rs` (the description of a type with its fields and rules,
//! or a term of the glossary, for the tool `describe_type`).
//! Gedächtnis (#517): `memory.rs` (the AI Directives that hold beyond a conversation, which
//! the AI proposes with `remember` and only the user keeps, changes and deletes, #518),
//! `conversation.rs` (the earlier orders of the current conversation in the context, #565),
//! `recall.rs` (the tool `recall`, a search in the earlier conversations, #519), `words.rs`
//! (how it and `read_help` compare words).

mod accounts;
mod approval;
mod attachments;
mod catalogues;
mod change_set;
mod chat;
pub(crate) mod commands;
mod context;
mod conversation;
pub(crate) mod docs;
pub(crate) mod examples;
mod full_access;
mod help;
mod ids;
mod lock_question;
mod memory;
mod models;
mod order;
mod patch;
mod patch_fields;
mod prices;
mod project_files;
mod proposal;
mod provenance;
mod recall;
mod references;
mod registry;
mod run;
mod saved_views;
mod schema;
mod servers;
mod state;
mod store;
mod tools;
mod usage;
mod view_overrides;
mod without_locked;
mod words;

pub use accounts::{AiAccount, AiKeyCheck, check_ai_key};
pub(crate) use approval::Lapse;
pub use approval::{AiDecision, AiOpenEntry, AiOpenSet, AiPreview, AiProposed};
pub use attachments::{AiFile, AiOrderAttachments};
pub use change_set::{AiEntryChange, AiEntryStatus, AiSetEntry};
pub(crate) use chat::OrderStep;
pub use chat::{
    AiChatRecord, AiChatSummary, AiTestCheck, AiTestComment, AiTestRun, AiTestSelection, AiTestTask,
};
pub use commands::{AiCommand, AiRegistration, ai_registrations};
pub use lock_question::{AiLockAnswer, AiLockQuestion};
pub use memory::{AiDirective, AiDirectiveList, AiDirectiveScope, AiDirectiveState, AiMemory};
pub use models::{AiModel, AiProviderInfo};
pub use order::{AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus};
pub use patch_fields::{AiPatch, AiPatchedEntry, AiPatchedField};
pub use prices::{AiPrice, AiPriceList, AiRates};
pub use proposal::ProposedChange;
pub use registry::{AiProjectReader, AiToolAnswer, RegisteredAiTool};
pub use run::{DEFAULT_MAX_ROUNDS, MAX_ROUNDS_LIMIT, run_ai_order, run_ai_order_with};
pub use saved_views::{ProposedSavedView, ProposedSavedViewEdit};
pub use servers::AiServer;
pub(crate) use state::AiState;
pub use usage::{AiOrderUsage, AiUsage, AiUsageRow};
pub use view_overrides::{ProposedViewOverride, ProposedViewOverrideReset};
