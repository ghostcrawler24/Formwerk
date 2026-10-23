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
//! loop), `context.rs` (system text and the overview of the model), `references.rs` (the
//! `#id` and `#id.parameter` references of the order and their details in the context),
//! `tools.rs` (the tools of the AI with their schemas), `state.rs` (the providers the
//! orchestrator knows).

mod context;
mod order;
mod references;
mod run;
mod state;
mod tools;

pub use order::{AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus};
pub use run::{MAX_ROUNDS, run_ai_order};
pub(crate) use state::AiState;
