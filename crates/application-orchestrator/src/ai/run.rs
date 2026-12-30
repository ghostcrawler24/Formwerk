//! The loop of an order: request → tool calls → run the tools → results back, until the AI
//! answers without calling a tool, at most as many times as the order allows (#452,
//! [`DEFAULT_MAX_ROUNDS`] without a number).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ai_provider::{
    AiError, AiErrorKind, AiMessage, AiRequest, KeyUse, PageFetcher, SecretStore, StopReason,
    TokenUsage,
};

use super::approval::Lapse;
use super::attachments::{self, AiOrderAttachments};
use super::change_set::{AiEntryStatus, ChangeSet};
use super::chat::ChatPlace;
use super::context::Context;
use super::conversation;
use super::provenance::{OrderRecord, log_failure, result_entries};
use super::references;
use super::registry::{OrderWrites, RegisteredAiTool, ToolRun};
use super::servers::AiServer;
use super::state::KnownProvider;
use super::{AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus};
use crate::Orchestrator;

/// Most requests to the provider in one order when the order names no number
/// ([`AiOrder::max_rounds`]); an AI that still calls tools then gets no further round.
pub const DEFAULT_MAX_ROUNDS: u32 = 10;

/// The highest number of rounds an order or the setting of the user may allow (#452); the
/// lowest is 1.
pub const MAX_ROUNDS_LIMIT: u32 = 100;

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
/// In Full Access the AI proposes changes with „Änderung vorschlagen“ and „Patch vorschlagen“
/// into the AI Change Set of the order; once it answers, the valid entries are applied as one
/// Undo Step and the last line is the summary of the set ([`AiChatLine::ChangeSet`]). An entry
/// blocked by a lock for the AI stays in the open AI Change Set with a question to the user
/// (#226). A cancelled or failed order applies nothing.
///
/// With „Merken“ the AI proposes AI Directives (#517): the order keeps none, its questions
/// ([`AiChatLine::Directive`]) stand after every other line of an answered order.
///
/// The earlier orders of the current conversation go along as its history (#565,
/// `conversation.rs`), as far as the UI saved it ([`Orchestrator::save_ai_chat`]).
///
/// An order belongs to the project it started on: once that is closed, or another one
/// opened or created, the order ends at its next step as [`AiOrderStatus::Cancelled`] with
/// the line „Das Projekt wurde gewechselt – Auftrag verworfen“; it applies and keeps
/// nothing, and writes no Provenance Log.
///
/// An order without a model goes to the standard model of the user (#220), which also
/// decides which attachments it reads and is booked and logged as its model.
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
    let is_question = |line: &AiChatLine| matches!(line, AiChatLine::Directive { .. });
    match end.status {
        // The questions about AI Directives (#517) stand last, where the user sees them.
        AiOrderStatus::Answered => end.lines.sort_by_key(is_question),
        // A dropped order asks nothing, least of all in the chat of another project.
        AiOrderStatus::Cancelled => end.lines.retain(|line| !is_question(line)),
        AiOrderStatus::Failed => {}
    }
    // The tokens count however the order ended: the provider took them.
    if let Some(provider) = spent.provider {
        end.usage =
            lock(orchestrator).record_ai_usage(&provider, spent.model.as_deref(), &spent.requests);
    }
    end
}

/// What an order cost so far: the provider and model it went to and the tokens of each of
/// its requests, as the price of a model may depend on the length of one (#566).
#[derive(Default)]
struct Spent {
    provider: Option<String>,
    model: Option<String>,
    requests: Vec<TokenUsage>,
}

/// What an order starts with, taken from the orchestrator under its lock.
struct Start {
    /// The provider of the order with its server and model; `None` if none is set up.
    provider: Option<(KnownProvider, AiServer, Option<String>)>,
    store: Arc<dyn SecretStore>,
    fetcher: Option<Arc<dyn PageFetcher>>,
    /// The system text in its parts, with the details of what the order names.
    context: Context,
    /// Where the order stands in its conversation.
    place: Option<ChatPlace>,
    /// The open project when the order began; another one ends it.
    project: u64,
    /// The tools of the mode, as far as the limit of the run keeps them (#290); no other one
    /// runs in the order.
    offered: Vec<Arc<RegisteredAiTool>>,
}

fn run_order(
    orchestrator: &Mutex<Orchestrator>,
    order: &AiOrder,
    attached: &AiOrderAttachments,
    cancel: &AiCancel,
    spent: &mut Spent,
) -> AiOrderEnd {
    let mut lines = Vec::new();
    let mut writes = OrderWrites::default();
    let start = {
        let mut orchestrator = lock(orchestrator);
        // A new order discards the open AI Change Set (#223); the chat says so before.
        orchestrator.discard_ai_set(Lapse::NewOrder);
        if let Some(failure) = orchestrator.ai.log_failure.take() {
            lines.push(AiChatLine::System {
                ok: false,
                text: failure,
            });
        }
        // Read after the open set was discarded: what lapsed with it is part of it (#565).
        let so_far = orchestrator.conversation_so_far(&order.text);
        let memory = orchestrator.ai_memory().unwrap_or_default();
        lines.extend(
            memory
                .failures()
                .map(|text| AiChatLine::System { ok: false, text }),
        );
        let offered = orchestrator
            .ai
            .registry
            .offered(order.mode, orchestrator.ai.tool_limit.as_deref());
        orchestrator.current_project().map(|open| Start {
            provider: orchestrator
                .ai
                .provider(order.provider.as_deref())
                .map(|known| {
                    let server = orchestrator.ai_server(&known.id);
                    // The model of the order, else the standard model of the user (#220),
                    // for a local server the one typed for it (#219).
                    let model = order
                        .model
                        .clone()
                        .or_else(|| orchestrator.ai_default_model(&known.id));
                    (known, server, model)
                }),
            store: orchestrator.ai.secret_store(),
            fetcher: orchestrator.page_fetcher(),
            context: {
                let rechecked = orchestrator.rechecked(open);
                let (snapshot, report) = open.state_or(rechecked.as_deref());
                Context::new(
                    snapshot,
                    report,
                    order.mode,
                    &offered,
                    memory.context(),
                    conversation::context(&orchestrator, &so_far.exchanges),
                    references::details(&orchestrator, &order.text),
                )
            },
            place: so_far.place,
            project: orchestrator.ai.project,
            offered,
        })
    };
    let Start {
        provider,
        store,
        fetcher,
        context,
        place,
        project,
        offered,
    } = match start {
        Ok(start) => start,
        Err(error) => return failed(lines, &error.to_string()),
    };
    let Some((known, server, model)) = provider else {
        return failed(lines, "Es ist kein KI-Anbieter eingerichtet.");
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
    let mut record = OrderRecord::of(order, &known.id, model.clone(), place);
    let provider = known.provider;
    spent.provider = Some(known.id.clone());
    spent.model = model.clone();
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
        text.push_str("\n\nLinks:\n");
        text.push_str(&prepared.links.join("\n"));
    }
    let rounds = order
        .max_rounds
        .unwrap_or(DEFAULT_MAX_ROUNDS)
        .clamp(1, MAX_ROUNDS_LIMIT);
    let mut select = Vec::new();
    let mut request = AiRequest {
        model,
        system: context.text(),
        stable_system_len: context.stable().len(),
        messages: vec![AiMessage::User {
            text,
            attachments: prepared.attachments,
        }],
        tools: offered.iter().map(|entry| entry.tool().clone()).collect(),
        key,
        address: server.address().map(str::to_string),
    };
    for _ in 0..rounds {
        if cancel.is_cancelled() {
            return cancelled(lines);
        }
        let response = provider.send(&request);
        if let Ok(response) = &response {
            spent.requests.push(response.tokens);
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
            let unfinished = unfinished(response.stop_reason, response.text.is_empty());
            let set = writes.set;
            // Nothing came at all: the order failed.
            if response.text.is_empty() && set.is_empty() {
                if let Some(reason) = unfinished {
                    return failed(lines, reason);
                }
            }
            record.repair_attempts = set.repair_attempts();
            let mut orchestrator = lock(orchestrator);
            if orchestrator.ai.project != project {
                return switched(lines);
            }
            let changed = if set.is_empty() {
                false
            } else if order.mode == AiMode::Approval {
                keep(&mut orchestrator, set, record, &mut lines);
                false
            } else {
                apply(&mut orchestrator, set, record, &mut lines)
            };
            if let Some(reason) = unfinished {
                lines.push(AiChatLine::System {
                    ok: false,
                    text: reason.to_string(),
                });
            }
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
            if orchestrator.ai.project != project {
                return switched(lines);
            }
            response
                .tool_calls
                .iter()
                .map(|call| {
                    let run = match offered.iter().find(|entry| entry.name() == call.name) {
                        Some(entry) => entry.run(&orchestrator, call, &mut writes),
                        None => ToolRun::unknown(call),
                    };
                    lines.extend(run.line);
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
        &format!("Die KI hat nach {rounds} Runden noch keine Antwort gegeben."),
    )
}

/// What the chat says of an answer without tool calls that is not complete (#566): cut off at
/// the limit of the output, which the thinking of a model counts against, or, without any
/// text, refused.
fn unfinished(stop_reason: StopReason, silent: bool) -> Option<&'static str> {
    match stop_reason {
        StopReason::MaxTokens => Some("Die Antwort wurde am Ausgabelimit abgeschnitten."),
        StopReason::Other if silent => {
            Some("Der Anbieter hat ohne Antwort aufgehört (abgelehnt oder unvollständig).")
        }
        _ => None,
    }
}

/// Applies the valid entries of `set` as the Undo Step of the order `record` and adds its
/// summary to `lines`, then writes the Provenance Log (#227); returns whether the project
/// changed. The entries blocked by a lock for the AI then wait for the user's answer in the
/// open set (#226).
fn apply(
    orchestrator: &mut Orchestrator,
    mut set: ChangeSet,
    record: OrderRecord,
    lines: &mut Vec<AiChatLine>,
) -> bool {
    let applied = orchestrator.apply_ai_change_set(&mut set, &record);
    let changed = *applied.as_ref().unwrap_or(&false);
    let mut failure = applied.err().map(|error| error.to_string());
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
            .map(|error| log_failure(&error));
    }
    lines.push(AiChatLine::ChangeSet {
        entries: set.summary(),
    });
    if let Some(failure) = failure {
        lines.push(AiChatLine::System {
            ok: false,
            text: failure,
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
    orchestrator: &mut Orchestrator,
    set: ChangeSet,
    record: OrderRecord,
    lines: &mut Vec<AiChatLine>,
) {
    let summary = set.summary();
    if orchestrator.keep_ai_set(set, record, AiMode::Approval) {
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
fn failed(lines: Vec<AiChatLine>, reason: &str) -> AiOrderEnd {
    ended(lines, AiOrderStatus::Failed, reason)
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
fn cancelled(lines: Vec<AiChatLine>) -> AiOrderEnd {
    ended(lines, AiOrderStatus::Cancelled, "Abgebrochen")
}

/// The project of the order was closed, or another one opened: `lines` and a line that says
/// the order was dropped.
fn switched(lines: Vec<AiChatLine>) -> AiOrderEnd {
    ended(
        lines,
        AiOrderStatus::Cancelled,
        "Das Projekt wurde gewechselt – Auftrag verworfen",
    )
}

/// The order ended without an answer as `status`: `lines` and a failed line with `reason`.
fn ended(mut lines: Vec<AiChatLine>, status: AiOrderStatus, reason: &str) -> AiOrderEnd {
    lines.push(AiChatLine::System {
        ok: false,
        text: reason.to_string(),
    });
    AiOrderEnd {
        status,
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
