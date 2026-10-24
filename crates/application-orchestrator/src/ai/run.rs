//! The loop of an order: request → tool calls → run the tools → results back, until the AI
//! answers without calling a tool, at most [`MAX_ROUNDS`] times.

use std::sync::{Mutex, MutexGuard, PoisonError};

use ai_provider::{AiError, AiErrorKind, AiMessage, AiRequest, KeyUse, TokenUsage};

use super::attachments::{self, AiOrderAttachments};
use super::change_set::{AiEntryStatus, ChangeSet};
use super::context::system_text;
use super::proposal::PROPOSE_CHANGE;
use super::provenance::{OrderRecord, result_entries};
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
/// last line is the summary of the set ([`AiChatLine::ChangeSet`]). An entry blocked by a
/// lock for the AI stays in the open AI Change Set with a question to the user (#226). A
/// cancelled or failed order applies nothing.
///
/// The provider gets the API key of its account from the [`ai_provider::SecretStore`]
/// (#218); one that needs a key fails without it before anything is sent, with a line
/// [`AiChatLine::Account`] that leads to *Einstellungen › Konten*.
pub fn run_ai_order(
    orchestrator: &Mutex<Orchestrator>,
    order: &AiOrder,
    cancel: &AiCancel,
) -> AiOrderEnd {
    run_ai_order_with(orchestrator, order, &AiOrderAttachments::default(), cancel)
}

/// [`run_ai_order`] with the files and links the user attached (#230). The files go to the
/// provider as attachments of the message and are kept nowhere; a link is loaded first
/// (outside the lock) and handed over as text, or, if that fails, a line of the chat says
/// so and only the link goes on. A file the model cannot read or that is too big ends the
/// order as [`AiOrderStatus::Failed`] before anything is sent.
pub fn run_ai_order_with(
    orchestrator: &Mutex<Orchestrator>,
    order: &AiOrder,
    attached: &AiOrderAttachments,
    cancel: &AiCancel,
) -> AiOrderEnd {
    let mut spent = Spent::default();
    let mut end = run_order(orchestrator, order, attached, cancel, &mut spent);
    // The tokens count however the order ended: the provider took them.
    if let Some(provider) = spent.provider {
        end.usage =
            lock(orchestrator).record_ai_usage(&provider, order.model.as_deref(), spent.tokens);
    }
    end
}

/// What an order cost so far: the provider it went to and the tokens of its answers.
#[derive(Default)]
struct Spent {
    provider: Option<String>,
    tokens: TokenUsage,
}

fn run_order(
    orchestrator: &Mutex<Orchestrator>,
    order: &AiOrder,
    attached: &AiOrderAttachments,
    cancel: &AiCancel,
    spent: &mut Spent,
) -> AiOrderEnd {
    let mut lines = Vec::new();
    let mut set = ChangeSet::default();
    let start = {
        let mut orchestrator = lock(orchestrator);
        // A new order discards the open AI Change Set (#223); the chat says so before.
        orchestrator.discard_ai_set();
        orchestrator.current_project().map(|project| {
            let known = orchestrator.ai.provider(order.provider.as_deref());
            (
                known.map(|known| {
                    let server = orchestrator.ai_server(&known.id);
                    (known, server)
                }),
                orchestrator.ai.secret_store(),
                orchestrator.page_fetcher(),
                system_text(&project.snapshot, order.mode)
                    + &references::details(&orchestrator, &order.text),
            )
        })
    };
    let ((known, server), store, fetcher, system) = match start {
        Ok((Some(known), store, fetcher, system)) => (known, store, fetcher, system),
        Ok((None, _, _, _)) => return failed(lines, "Es ist kein KI-Anbieter eingerichtet."),
        Err(error) => return failed(lines, &error.to_string()),
    };
    let key = match known.provider.key_use() {
        KeyUse::NotUsed => None,
        KeyUse::Required | KeyUse::Optional => match store.read(&known.id) {
            Ok(key) => key,
            Err(error) => {
                return failed(
                    lines,
                    &format!(
                        "Der Schlüsselbund des Betriebssystems ist nicht erreichbar: {}",
                        error.message
                    ),
                );
            }
        },
    };
    if key.is_none() && known.provider.key_use() == KeyUse::Required {
        return account_failed(
            lines,
            &format!(
                "Für {} ist kein API-Key gesetzt (Einstellungen › Konten).",
                known.name
            ),
        );
    }
    let mut record = OrderRecord::of(order, &known.id);
    let provider = known.provider;
    spent.provider = Some(known.id.clone());
    // The model of the order, else the one the user typed for a local server (#219).
    let model = order
        .model
        .clone()
        .or_else(|| server.model().map(str::to_string));
    let prepared = {
        let models = provider.models().models;
        let chosen = match model.as_deref() {
            Some(id) => models.iter().find(|info| info.id == id),
            None => models.first(),
        };
        match attachments::prepare(attached, chosen, fetcher) {
            Ok(prepared) => prepared,
            Err(error) => return failed(lines, &provider_failure(&error)),
        }
    };
    lines.extend(prepared.lines);
    record.add_attachments(&prepared.names);
    let mut text = order.text.clone();
    if !prepared.links.is_empty() {
        text.push_str(
            "

Links:
",
        );
        text.push_str(&prepared.links.join(
            "
",
        ));
    }
    let mut select = Vec::new();
    let mut request = AiRequest {
        model,
        system,
        messages: vec![AiMessage::User {
            text,
            attachments: prepared.attachments,
        }],
        tools: tools::offered(order.mode),
        key,
        address: server.address().map(str::to_string),
    };
    for _ in 0..MAX_ROUNDS {
        if cancel.is_cancelled() {
            return cancelled(lines);
        }
        let response = provider.send(&request);
        if let Ok(response) = &response {
            spent.tokens.input += response.tokens.input;
            spent.tokens.output += response.tokens.output;
        }
        if cancel.is_cancelled() {
            return cancelled(lines);
        }
        let response = match response {
            Ok(response) => response,
            Err(error) if matches!(error.kind, AiErrorKind::NoKey | AiErrorKind::InvalidKey) => {
                return account_failed(lines, &provider_failure(&error));
            }
            Err(error) => return failed(lines, &provider_failure(&error)),
        };
        record.add_tokens(response.tokens);
        if !response.text.is_empty() {
            lines.push(AiChatLine::Ai {
                text: response.text.clone(),
            });
        }
        if response.tool_calls.is_empty() {
            record.repair_attempts = set.repair_attempts();
            let changed = if set.is_empty() {
                false
            } else if order.mode == AiMode::Approval {
                keep(orchestrator, set, record, &mut lines);
                false
            } else {
                apply(orchestrator, set, record, &mut lines)
            };
            return AiOrderEnd {
                status: AiOrderStatus::Answered,
                lines,
                changed,
                select,
                usage: None,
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
            provider_content: response.provider_content,
        });
        request.messages.push(AiMessage::ToolResults { results });
    }
    failed(
        lines,
        &format!("Die KI hat nach {MAX_ROUNDS} Runden noch keine Antwort gegeben."),
    )
}

/// Applies the valid entries of `set` as the Undo Step of the order `record` and adds its
/// summary to `lines`, then writes the Provenance Log (#227); returns whether the project
/// changed. The entries blocked by a lock for the AI then wait for the user's answer in the
/// open set (#226).
fn apply(
    orchestrator: &Mutex<Orchestrator>,
    mut set: ChangeSet,
    record: OrderRecord,
    lines: &mut Vec<AiChatLine>,
) -> bool {
    let mut orchestrator = lock(orchestrator);
    let applied = orchestrator.apply_ai_change_set(&mut set, &record.request);
    let changed = *applied.as_ref().unwrap_or(&false);
    let mut failure = applied.err();
    let applied = failure.is_none();
    if applied {
        let entries = set.entries().iter().flat_map(|entry| {
            let status = if entry.is_valid() {
                AiEntryStatus::Accepted
            } else {
                AiEntryStatus::Blocked
            };
            result_entries(entry, status)
        });
        failure = orchestrator
            .write_ai_provenance(&record, entries.collect())
            .err()
            .map(|error| crate::OrchestratorError::Ai {
                message: format!("Der Provenance Log konnte nicht geschrieben werden: {error}"),
            });
    }
    lines.push(AiChatLine::ChangeSet {
        entries: set.summary(),
    });
    if let Some(error) = failure {
        lines.push(AiChatLine::System {
            ok: false,
            text: error.to_string(),
        });
    }
    if applied {
        orchestrator.keep_ai_set(set, record, AiMode::FullAccess);
    }
    changed
}

/// Keeps `set` as the open AI Change Set of the order `record` in Approval (#223) and adds a
/// line to `lines`: that its entries wait for the user, or, without a valid entry, the
/// summary of the blocked set (its Provenance Log is written at once, #227).
fn keep(
    orchestrator: &Mutex<Orchestrator>,
    set: ChangeSet,
    record: OrderRecord,
    lines: &mut Vec<AiChatLine>,
) {
    let summary = set.summary();
    if lock(orchestrator).keep_ai_set(set, record, AiMode::Approval) {
        lines.push(AiChatLine::System {
            ok: true,
            text: "Die Vorschläge stehen in der Vorschau; nimm sie an oder lehne sie ab."
                .to_string(),
        });
    } else {
        lines.push(AiChatLine::ChangeSet { entries: summary });
    }
}

/// The orchestrator for one step of an order. An operation that panicked while holding it
/// leaves its state as it was at the panic; the order still gets it.
pub(super) fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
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
        usage: None,
    }
}

/// The order ended without an answer because of the key: `lines` and a line with `reason`
/// that leads to *Einstellungen › Konten*.
fn account_failed(mut lines: Vec<AiChatLine>, reason: &str) -> AiOrderEnd {
    lines.push(AiChatLine::Account {
        text: reason.to_string(),
    });
    AiOrderEnd {
        status: AiOrderStatus::Failed,
        lines,
        changed: false,
        select: Vec::new(),
        usage: None,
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
        usage: None,
    }
}

/// Why the provider gave no answer, for the user: the kind of failure in German, then what
/// the provider said.
pub(super) fn provider_failure(error: &AiError) -> String {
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
