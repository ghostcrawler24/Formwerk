//! The loop of an order: request → tool calls → run the tools → results back, until the AI
//! answers without calling a tool, at most [`MAX_ROUNDS`] times.

use std::sync::{Mutex, MutexGuard, PoisonError};

use ai_provider::{AiError, AiErrorKind, AiMessage, AiRequest};

use super::change_set::ChangeSet;
use super::context::system_text;
use super::proposal::PROPOSE_CHANGE;
use super::references;
use super::tools;
use super::{AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus};
use crate::Orchestrator;

/// Most requests to the provider in one order; an AI that still calls tools then gets no
/// further round.
pub const MAX_ROUNDS: usize = 10;

/// Runs `order` on the open project of `orchestrator` and returns how it ended. It blocks
/// until then, so the app runs it on a thread of its own.
///
/// The orchestrator is locked only to build the context and to run each tool call, never
/// while the provider works: other operations go on meanwhile, and each round sees the
/// project as it is then. `cancel` ends the order before the next step: the answer of a
/// request already sent is dropped, and no tool of it runs. Nothing goes wrong as an error:
/// no open project, no provider, a failing provider and too many rounds end the order as
/// [`AiOrderStatus::Failed`] with a line that says why.
///
/// In Full Access the AI proposes changes with „Änderung vorschlagen“ into the AI Change
/// Set of the order; once it answers, the valid entries are applied as one Undo Step and the
/// last line is the summary of the set ([`AiChatLine::ChangeSet`]). A cancelled or failed
/// order applies nothing.
pub fn run_ai_order(
    orchestrator: &Mutex<Orchestrator>,
    order: &AiOrder,
    cancel: &AiCancel,
) -> AiOrderEnd {
    let mut lines = Vec::new();
    let mut set = ChangeSet::default();
    let start = {
        let orchestrator = lock(orchestrator);
        orchestrator.current_project().map(|project| {
            (
                orchestrator.ai.provider(order.provider.as_deref()),
                system_text(&project.snapshot, order.mode)
                    + &references::details(&orchestrator, &order.text),
            )
        })
    };
    let (provider, system) = match start {
        Ok((Some(provider), system)) => (provider, system),
        Ok((None, _)) => return failed(lines, "Es ist kein KI-Anbieter eingerichtet."),
        Err(error) => return failed(lines, &error.to_string()),
    };
    let mut select = Vec::new();
    let mut request = AiRequest {
        model: order.model.clone(),
        system,
        messages: vec![AiMessage::User {
            text: order.text.clone(),
            attachments: Vec::new(),
        }],
        tools: tools::offered(order.mode),
    };
    for _ in 0..MAX_ROUNDS {
        if cancel.is_cancelled() {
            return cancelled(lines);
        }
        let response = provider.send(&request);
        if cancel.is_cancelled() {
            return cancelled(lines);
        }
        let response = match response {
            Ok(response) => response,
            Err(error) => return failed(lines, &provider_failure(&error)),
        };
        if !response.text.is_empty() {
            lines.push(AiChatLine::Ai {
                text: response.text.clone(),
            });
        }
        if response.tool_calls.is_empty() {
            let changed = if set.is_empty() {
                false
            } else {
                apply(orchestrator, &mut set, &order.text, &mut lines)
            };
            return AiOrderEnd {
                status: AiOrderStatus::Answered,
                lines,
                changed,
                select,
            };
        }
        let results = {
            let orchestrator = lock(orchestrator);
            response
                .tool_calls
                .iter()
                .map(|call| {
                    if call.name == PROPOSE_CHANGE && order.mode != AiMode::Ask {
                        // The summary of the set stands for these calls in the chat.
                        return set.propose(&orchestrator, call);
                    }
                    let run = tools::run(&orchestrator, call);
                    lines.push(run.line);
                    if let Some(ids) = run.select {
                        select = ids;
                    }
                    run.result
                })
                .collect()
        };
        request.messages.push(AiMessage::Assistant {
            text: response.text,
            tool_calls: response.tool_calls,
        });
        request.messages.push(AiMessage::ToolResults { results });
    }
    failed(
        lines,
        &format!("Die KI hat nach {MAX_ROUNDS} Runden noch keine Antwort gegeben."),
    )
}

/// Applies the valid entries of `set` as the Undo Step of the order `order_text` and adds
/// its summary to `lines`; returns whether the project changed.
fn apply(
    orchestrator: &Mutex<Orchestrator>,
    set: &mut ChangeSet,
    order_text: &str,
    lines: &mut Vec<AiChatLine>,
) -> bool {
    let changed = lock(orchestrator)
        .apply_ai_change_set(set, order_text)
        .unwrap_or_else(|error| {
            lines.push(AiChatLine::System {
                ok: false,
                text: error.to_string(),
            });
            false
        });
    lines.push(AiChatLine::ChangeSet {
        entries: set.summary(),
    });
    changed
}

/// The orchestrator for one step of an order. An operation that panicked while holding it
/// leaves its state as it was at the panic; the order still gets it.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The order ended without an answer: `lines` and a line with `reason`.
fn failed(mut lines: Vec<AiChatLine>, reason: &str) -> AiOrderEnd {
    lines.push(AiChatLine::System {
        ok: false,
        text: reason.to_string(),
    });
    AiOrderEnd {
        status: AiOrderStatus::Failed,
        lines,
        changed: false,
        select: Vec::new(),
    }
}

/// The order was cancelled: `lines` and the line „Abgebrochen“.
fn cancelled(mut lines: Vec<AiChatLine>) -> AiOrderEnd {
    lines.push(AiChatLine::System {
        ok: false,
        text: "Abgebrochen".to_string(),
    });
    AiOrderEnd {
        status: AiOrderStatus::Cancelled,
        lines,
        changed: false,
        select: Vec::new(),
    }
}

/// Why the provider gave no answer, for the user: the kind of failure in German, then what
/// the provider said.
fn provider_failure(error: &AiError) -> String {
    let kind = match error.kind {
        AiErrorKind::NoKey => "Für den Anbieter ist kein API-Key gesetzt",
        AiErrorKind::InvalidKey => "Der Anbieter lehnt den API-Key ab",
        AiErrorKind::RateLimited => "Das Limit beim Anbieter ist erreicht",
        AiErrorKind::Network => "Der Anbieter ist nicht erreichbar",
        AiErrorKind::Provider => "Der Anbieter meldet einen Fehler",
        AiErrorKind::UnknownModel => "Der Anbieter kennt das Modell nicht",
        AiErrorKind::AttachmentNotSupported => "Das Modell kann den Anhang nicht lesen",
        AiErrorKind::Cancelled => "Abgebrochen",
    };
    if error.message.is_empty() {
        format!("{kind}.")
    } else {
        format!("{kind}: {}", error.message)
    }
}
