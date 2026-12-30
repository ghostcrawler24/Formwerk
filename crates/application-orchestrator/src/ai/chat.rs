//! The chat history (#220) and the archive of conversations (#281): every conversation with
//! the AI lies in the user-local store as a file of its own, per user and project, and is
//! there again after a restart. Never in the project: it would land in Git and be shared
//! with everyone who works on it.
//!
//! The files are `chats/<ID of the project>/<ID of the conversation>.json`, the source, and
//! beside it `<ID of the conversation>.md`, which a pure function derives from the JSON with
//! every save; Formwerk never reads it. The ID of the conversation is
//! `<yyyymmdd>-<hhmmss>-<six hex digits>` (UTC, its beginning), as the files of the
//! Provenance Log, so the names sort by time. The ID of the project is the one of
//! `project.json`, so a copy of the folder under another name has the same conversations.
//!
//! The UI owns the chat and hands it over whole after every change; the orchestrator keeps
//! which conversation is the current one per project: the one the UI saves into. *Neuer
//! Chat* ([`Orchestrator::new_ai_chat`]) lets it stay in the archive and begins an empty
//! one, which is written only with its first line.
//!
//! Beside the chat of the UI the file keeps what became of the AI Change Sets that waited
//! for the user (#565, `outcomes`): in Approval the lines of an order say only that its
//! proposals stand in the preview. The orchestrator adds it once such a set is finished or
//! lapsed; the Markdown, `recall` and the history of the next order read it. It also keeps
//! which Undo Steps of the orders the user took back (`undone`), for that history: the steps
//! themselves are gone after a restart, and Wiederholen after the next change.

use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::patch_fields::AiPatch;
use super::provenance::{NAME_ATTEMPTS, file_stem, lapsed_text};
use super::store::{UserStore, file_name};
use super::usage::AiOrderUsage;
use super::{AiChatLine, AiDirectiveState, AiEntryStatus, AiMode, AiSetEntry};
use crate::calendar::rfc3339_utc;
use crate::history::Direction;
use crate::{Orchestrator, OrchestratorError};

/// What stands before the names of the attachments under the text of an order in its line.
const ATTACHED: &str = "\n📎 ";

/// A conversation as it is saved: its lines and the choice of provider and model that was
/// current. The AI Interaction Mode of the chat is not kept: a chat from before starts in
/// the Approval Mode, so Full Access is never on by itself; each order of the user carries
/// the mode it was sent in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct AiChatRecord {
    /// The ID of the conversation (`<yyyymmdd>-<hhmmss>-<six hex digits>`), given with its
    /// first save; left out for a conversation not saved yet. The orchestrator sets it:
    /// what the UI hands over is not looked at.
    #[specta(optional)]
    pub id: Option<String>,
    /// When the conversation began, RFC 3339 in UTC; set with the ID.
    #[specta(optional)]
    pub started: Option<String>,
    /// The ID of the provider chosen for the chat; left out: the first one.
    #[specta(optional)]
    pub provider: Option<String>,
    /// The model chosen for the chat; left out: the standard model of the provider.
    #[specta(optional)]
    pub model: Option<String>,
    /// The lines, the oldest first; none for a new chat.
    pub lines: Vec<AiChatLine>,
    /// Set if the conversation is a test order of the AI (#296): which run played it, which
    /// order, and how it went. Left out in a conversation of a user, and in the chats from
    /// before.
    #[specta(optional)]
    pub test_run: Option<AiTestRun>,
}

/// What a run of the test orders (#280, #296) records of an order it played as a
/// conversation, so the history can show it and compare runs (#297). The run is a test of the
/// repository; the app only reads this and never writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiTestRun {
    /// The ID of the run; every order of one run has the same.
    pub run: String,
    /// What the run played: the milestone whose new orders it took, or exactly the orders it
    /// names.
    pub selection: AiTestSelection,
    /// The order this conversation played.
    pub task: AiTestTask,
    /// The variant of the run, e.g. `heute`.
    pub variant: String,
    /// Whether every check of the order is met.
    pub success: bool,
    /// The checks of the order and what the run found.
    pub checks: Vec<AiTestCheck>,
    /// The names of the tools the AI called, in order.
    pub tool_calls: Vec<String>,
    /// Tokens and estimated costs of the order.
    pub usage: AiOrderUsage,
    /// The comment of the AI on the order (#300); left out if the run asked for none, or the
    /// AI gave none (budget reached, no answer).
    #[specta(optional)]
    pub comment: Option<AiTestComment>,
}

/// What the AI answered to the follow-up request after a test order (#300): where it found
/// the exact information it needed, what was missing, and how the context would have been
/// quicker to find. Only collected: the AI Harness evaluates it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiTestComment {
    /// The text of the answer, in Markdown.
    pub text: String,
    /// Tokens and estimated costs of the follow-up request, not of the order.
    pub usage: AiOrderUsage,
}

/// What a run of test orders played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiTestSelection {
    /// The milestone whose new orders the run took; left out if it took orders by their IDs.
    #[specta(optional)]
    pub milestone: Option<String>,
    /// The IDs of the orders it played, in the order of the catalog.
    pub ids: Vec<String>,
}

/// The test order of a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiTestTask {
    /// Short and unique, e.g. `raum-4x5`.
    pub id: String,
    /// What it tests of the AI, e.g. `zeichnen`.
    pub category: String,
    /// The milestone in which the order came in, e.g. `M3.8`.
    pub milestone: String,
}

/// A check of a test order and what the run found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiTestCheck {
    /// The check in words.
    pub check: String,
    /// Whether the run found the check met.
    pub met: bool,
    /// What the run found.
    pub found: String,
}

/// A row of the list of the conversations (#282): what *Verlauf* shows before one is opened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiChatSummary {
    /// The ID of the conversation.
    pub id: String,
    /// When it began, RFC 3339 in UTC.
    pub started: String,
    /// The ID of the provider chosen for it; left out if none was.
    #[specta(optional)]
    pub provider: Option<String>,
    /// The model chosen for it; left out if none was.
    #[specta(optional)]
    pub model: Option<String>,
    /// How many lines it has.
    pub lines: u32,
    /// The first 80 characters of the first line of the user; left out if it has none.
    #[specta(optional)]
    pub first_user: Option<String>,
    /// The test order the conversation played (#297), for the history to group the runs and
    /// compare them; left out in a conversation of a user.
    #[specta(optional)]
    pub test_run: Option<AiTestRun>,
}

/// The conversation that is current in a project: `id` is `None` for a new one that has no
/// line yet.
#[derive(Debug, Clone)]
pub(crate) struct CurrentChat {
    /// The ID of the project.
    project: String,
    id: Option<String>,
}

/// The file of a conversation: the chat as the UI saved it, and what the orchestrator adds.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct SavedChat {
    #[serde(flatten)]
    chat: AiChatRecord,
    /// What became of the AI Change Sets that waited for the user, one per order at most.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    outcomes: Vec<SetOutcome>,
    /// The Undo Steps of its orders that the user took back and did not apply again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    undone: Vec<UndoneStep>,
}

/// An Undo Step of an order that the user took back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct UndoneStep {
    /// The index of the order, as [`SetOutcome::line`].
    line: usize,
    /// The entries of its AI Change Set the step applied, by index: they tell the steps of an
    /// order apart, as each entry is applied once.
    entries: Vec<usize>,
}

/// What became of the AI Change Set of an order that waited for the user (#565).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct SetOutcome {
    /// The index of the order, a line of the user, among the lines of the chat.
    line: usize,
    /// Its entries, each accepted, rejected, blocked or lapsed.
    pub(super) entries: Vec<AiSetEntry>,
    /// What the AI proposed with the entries that lapsed, as it called the tools: nothing in
    /// the project shows it.
    #[serde(default)]
    pub(super) lapsed: Vec<Value>,
}

impl SetOutcome {
    pub(super) fn new(place: &ChatPlace, entries: Vec<AiSetEntry>, lapsed: Vec<Value>) -> Self {
        Self {
            line: place.line,
            entries,
            lapsed,
        }
    }
}

/// Where the line of an order stands: its conversation and the index of the line.
#[derive(Debug, Clone)]
pub(crate) struct ChatPlace {
    project: String,
    chat: String,
    line: usize,
}

/// What an Undo Step applied of an order to the AI.
#[derive(Debug, Clone)]
pub(crate) struct OrderStep {
    place: ChatPlace,
    /// See [`UndoneStep::entries`].
    entries: Vec<usize>,
}

impl OrderStep {
    pub(super) fn new(place: &ChatPlace, entries: &[usize]) -> Self {
        Self {
            place: place.clone(),
            entries: entries.to_vec(),
        }
    }
}

/// The current conversation as an order finds it (#565).
#[derive(Default)]
pub(super) struct ConversationSoFar {
    /// Where the order itself stands; `None` if the conversation was not saved with it.
    pub(super) place: Option<ChatPlace>,
    /// The orders before it, the oldest first.
    pub(super) exchanges: Vec<Exchange>,
}

/// An order of a conversation with what followed.
pub(super) struct Exchange {
    /// The line of the user, then the others; an AI Change Set as it ended.
    pub(super) lines: Vec<AiChatLine>,
    /// See [`SetOutcome::lapsed`].
    pub(super) lapsed: Vec<Value>,
    /// Whether the user took back an Undo Step of it.
    pub(super) undone: bool,
}

impl SavedChat {
    /// The conversation cut into its orders, each with what followed and the AI Change Set as
    /// it ended; what stands before the first order is a part of its own.
    fn exchanges(
        lines: Vec<AiChatLine>,
        outcomes: Vec<SetOutcome>,
        undone: &[UndoneStep],
    ) -> Vec<Exchange> {
        let mut exchanges: Vec<Exchange> = Vec::new();
        // Where each of them begins.
        let mut starts = Vec::new();
        for (index, line) in lines.into_iter().enumerate() {
            match exchanges.last_mut() {
                Some(exchange) if !is_user(&line) => exchange.lines.push(line),
                _ => {
                    starts.push(index);
                    exchanges.push(Exchange {
                        lines: vec![line],
                        lapsed: Vec::new(),
                        undone: undone.iter().any(|step| step.line == index),
                    });
                }
            }
        }
        for outcome in outcomes {
            let Some(at) = starts.iter().position(|&start| start == outcome.line) else {
                continue;
            };
            let exchange = &mut exchanges[at];
            exchange.lapsed = outcome.lapsed;
            let ended = AiChatLine::ChangeSet {
                entries: outcome.entries,
            };
            let summary = |line: &AiChatLine| matches!(line, AiChatLine::ChangeSet { .. });
            match exchange.lines.iter().position(summary) {
                Some(line) => exchange.lines[line] = ended,
                None => exchange.lines.push(ended),
            }
        }
        exchanges
    }

    /// The chat with every AI Change Set as it ended.
    fn into_chat(mut self) -> AiChatRecord {
        let lines = std::mem::take(&mut self.chat.lines);
        let exchanges = Self::exchanges(lines, self.outcomes, &self.undone);
        AiChatRecord {
            lines: exchanges.into_iter().flat_map(|it| it.lines).collect(),
            ..self.chat
        }
    }
}

fn is_user(line: &AiChatLine) -> bool {
    matches!(line, AiChatLine::User { .. })
}

/// Whether `line` is the line of the user for the order `text`: the UI adds the names of the
/// attachments under it.
fn is_line_of(line: &AiChatLine, text: &str) -> bool {
    matches!(line, AiChatLine::User { text: shown, .. }
    if shown.strip_prefix(text).is_some_and(|rest| {
        rest.is_empty() || rest.starts_with(ATTACHED)
    }))
}

impl Orchestrator {
    /// The current conversation of the open project; an empty one if there is none yet or
    /// the file is no chat. The first read after the start takes the newest of the archive
    /// that is no test order (a conversation with `testRun` is only read, never continued),
    /// and moves a chat from before (#220) into it. An error without an open project.
    pub fn ai_chat(&self) -> Result<AiChatRecord, OrchestratorError> {
        let (project, id) = self.current_chat()?;
        let Some(id) = id else {
            return Ok(AiChatRecord::default());
        };
        let text = self.ai_store().read_text(&chat_file(&project, &id, "json"));
        let chat = text.and_then(|text| serde_json::from_str::<AiChatRecord>(&text).ok());
        Ok(chat.map_or_else(AiChatRecord::default, |mut chat| {
            chat.id.get_or_insert(id);
            chat
        }))
    }

    /// Saves `chat` as the current conversation of the open project, in place of the one
    /// before, and its Markdown beside it. The first save of one with lines gives it its ID
    /// and its beginning; an empty one is never written. An error without an open project or
    /// if the store cannot be written.
    pub fn save_ai_chat(&self, chat: &AiChatRecord) -> Result<(), OrchestratorError> {
        let (project, id) = self.current_chat()?;
        if chat.lines.is_empty() {
            return Ok(());
        }
        let store = self.ai_store();
        let (id, started, before) = match id {
            Some(id) => {
                let mut before: SavedChat = store.read(&chat_file(&project, &id, "json"));
                let started = before.chat.started.take();
                let started = started.unwrap_or_else(|| started_of(&id));
                (id, started, before)
            }
            None => {
                let time = rfc3339_utc(self.ai_now());
                let id = unique_id(&store, &project, &time);
                (id, time, SavedChat::default())
            }
        };
        let record = AiChatRecord {
            id: Some(id.clone()),
            started: Some(started),
            ..chat.clone()
        };
        let saved = SavedChat {
            chat: record,
            ..before
        };
        write_chat(&store, &project, &id, saved)?;
        self.set_current_chat(&project, Some(id));
        Ok(())
    }

    /// The current conversation for the order `text` that begins now (#565): the orders
    /// before it. The UI saves the line of the order before it sends it, so the last line of
    /// the user is the order itself; if it is another one, the conversation was not saved
    /// with it and is all before it. Empty for a new conversation and for a test order.
    pub(super) fn conversation_so_far(&self, text: &str) -> ConversationSoFar {
        let Ok((project, Some(id))) = self.current_chat() else {
            return ConversationSoFar::default();
        };
        let mut saved: SavedChat = self.ai_store().read(&chat_file(&project, &id, "json"));
        if saved.chat.test_run.is_some() {
            return ConversationSoFar::default();
        }
        let line = saved
            .chat
            .lines
            .iter()
            .rposition(is_user)
            .filter(|&line| is_line_of(&saved.chat.lines[line], text));
        if let Some(line) = line {
            saved.chat.lines.truncate(line);
        }
        let mut exchanges = SavedChat::exchanges(saved.chat.lines, saved.outcomes, &saved.undone);
        exchanges.retain(|exchange| exchange.lines.first().is_some_and(is_user));
        ConversationSoFar {
            place: line.map(|line| ChatPlace {
                project,
                chat: id,
                line,
            }),
            exchanges,
        }
    }

    /// Keeps `outcome` in the conversation of `place`, instead of an earlier one of the same
    /// order. Best effort: the Provenance Log is the record of what the AI changed.
    pub(super) fn save_set_outcome(&self, place: &ChatPlace, outcome: SetOutcome) {
        self.change_saved_chat(place, |saved| {
            saved.outcomes.retain(|other| other.line != outcome.line);
            saved.outcomes.push(outcome);
        });
    }

    /// Keeps in the conversation of the order of `step` that Rückgängig took the step back, or
    /// that Wiederholen applied it again, so its history says so also after another change and
    /// after a restart. Best effort: neither fails because of the conversation.
    pub(crate) fn save_order_step(&self, step: &OrderStep, direction: Direction) {
        self.change_saved_chat(&step.place, |saved| {
            let step = UndoneStep {
                line: step.place.line,
                entries: step.entries.clone(),
            };
            saved.undone.retain(|other| *other != step);
            if direction == Direction::Undo {
                saved.undone.push(step);
            }
        });
    }

    /// Changes what the file of the conversation of `place` keeps beside the chat of the UI, if
    /// it can: the user may have deleted the conversation meanwhile.
    fn change_saved_chat(&self, place: &ChatPlace, change: impl FnOnce(&mut SavedChat)) {
        let store = self.ai_store();
        let saved = store
            .read_text(&chat_file(&place.project, &place.chat, "json"))
            .and_then(|text| serde_json::from_str::<SavedChat>(&text).ok());
        let Some(mut saved) = saved else {
            return;
        };
        change(&mut saved);
        let _ = write_chat(&store, &place.project, &place.chat, saved);
    }

    /// *Neuer Chat*: the current conversation stays in the archive, and an empty one
    /// begins. An error without an open project.
    pub fn new_ai_chat(&self) -> Result<(), OrchestratorError> {
        let project = self.chat_project()?;
        self.set_current_chat(&project, None);
        Ok(())
    }

    /// The conversations of the open project, the newest first (#282). One whose file is
    /// missing or is no chat is left out. An error without an open project.
    pub fn ai_chats(&self) -> Result<Vec<AiChatSummary>, OrchestratorError> {
        let project = self.chat_project()?;
        // Taking over the chat from before is part of finding the current one.
        self.current_chat()?;
        let store = self.ai_store();
        let ids = chat_ids(&store, &project);
        Ok(ids
            .into_iter()
            .filter_map(|id| {
                let chat = read_chat(&store, &project, &id)?;
                let first_user = first_user(&chat);
                Some(AiChatSummary {
                    started: chat.started.unwrap_or_else(|| started_of(&id)),
                    provider: chat.provider,
                    model: chat.model,
                    lines: u32::try_from(chat.lines.len()).unwrap_or(u32::MAX),
                    first_user,
                    test_run: chat.test_run,
                    id,
                })
            })
            .collect())
    }

    /// The conversation `id` of the open project, to read it (#282); it does not become the
    /// current one. An error without an open project and for one that is missing or no chat.
    pub fn ai_chat_by_id(&self, id: &str) -> Result<AiChatRecord, OrchestratorError> {
        let project = self.chat_project()?;
        read_chat(&self.ai_store(), &project, id).ok_or_else(|| missing_chat(id))
    }

    /// Deletes the conversation `id` of the open project, its JSON and its Markdown (#282).
    /// If it is the current one, an empty one begins. An error without an open project, for
    /// one that is missing, and if a file cannot be deleted.
    pub fn delete_ai_chat(&self, id: &str) -> Result<(), OrchestratorError> {
        let project = self.chat_project()?;
        let store = self.ai_store();
        if !store.exists(&chat_file(&project, id, "json")) {
            return Err(missing_chat(id));
        }
        store.remove(&chat_file(&project, id, "json"))?;
        store.remove(&chat_file(&project, id, "md"))?;
        if self.current_chat()?.1.as_deref() == Some(id) {
            self.set_current_chat(&project, None);
        }
        Ok(())
    }

    /// The ID of the open project and of its current conversation, found out on the first
    /// call for the project: the newest of the archive that is no test order (#296), whose
    /// conversations are there only to read; none if there is no such one.
    pub(super) fn current_chat(&self) -> Result<(String, Option<String>), OrchestratorError> {
        let project = self.chat_project()?;
        let mut slot = self
            .ai
            .chat
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(current) = slot.as_ref().filter(|current| current.project == project) {
            return Ok((project, current.id.clone()));
        }
        let store = self.ai_store();
        self.take_over_chat_from_before(&store, &project);
        let ids = chat_ids(&store, &project);
        let id = ids
            .into_iter()
            .find(|id| read_chat(&store, &project, id).is_none_or(|chat| chat.test_run.is_none()));
        *slot = Some(CurrentChat {
            project: project.clone(),
            id: id.clone(),
        });
        Ok((project, id))
    }

    fn set_current_chat(&self, project: &str, id: Option<String>) {
        *self
            .ai
            .chat
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(CurrentChat {
            project: project.to_string(),
            id,
        });
    }

    /// The chat of M10, `chats/<ID of the project>.json`, becomes the first conversation of
    /// the archive, its ID from the date of change of the file; the old file goes. One that
    /// is empty or no chat just goes. Best effort: a chat that cannot be moved stays.
    fn take_over_chat_from_before(&self, store: &UserStore, project: &str) {
        let old = format!("chats/{}.json", file_name(project));
        let Some(text) = store.read_text(&old) else {
            return;
        };
        let chat = serde_json::from_str::<AiChatRecord>(&text)
            .ok()
            .filter(|chat| !chat.lines.is_empty());
        if let Some(chat) = chat {
            let time = rfc3339_utc(store.modified(&old).unwrap_or_else(SystemTime::now));
            let id = unique_id(store, project, &time);
            let record = AiChatRecord {
                id: Some(id.clone()),
                started: Some(time),
                ..chat
            };
            let written = store
                .write(&chat_file(project, &id, "json"), &record)
                .and_then(|()| {
                    store.write_text(&chat_file(project, &id, "md"), &markdown(&record))
                });
            if written.is_err() {
                return;
            }
        }
        let _ = store.remove(&old);
    }

    /// The ID of the open project for the store.
    pub(super) fn chat_project(&self) -> Result<String, OrchestratorError> {
        let project = self.current_project()?;
        Ok(project
            .snapshot
            .project_metadata()
            .map_or("project", |metadata| metadata.id())
            .to_string())
    }
}

/// The IDs of the conversations of the project, the newest first.
pub(super) fn chat_ids(store: &UserStore, project: &str) -> Vec<String> {
    let mut ids: Vec<String> = store
        .list(&chat_folder(project))
        .iter()
        .filter_map(|name| name.strip_suffix(".json").map(str::to_string))
        .collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids
}

/// The conversation `id` from its file, with its ID; `None` if it is missing or no chat.
pub(super) fn read_chat(store: &UserStore, project: &str, id: &str) -> Option<AiChatRecord> {
    let text = store.read_text(&chat_file(project, id, "json"))?;
    let mut chat = serde_json::from_str::<AiChatRecord>(&text).ok()?;
    chat.id.get_or_insert_with(|| id.to_string());
    Some(chat)
}

/// The conversation `id` as [`read_chat`], with every AI Change Set as it ended.
pub(super) fn read_ended_chat(store: &UserStore, project: &str, id: &str) -> Option<AiChatRecord> {
    let text = store.read_text(&chat_file(project, id, "json"))?;
    let mut chat = serde_json::from_str::<SavedChat>(&text).ok()?.into_chat();
    chat.id.get_or_insert_with(|| id.to_string());
    Some(chat)
}

/// Writes the file of the conversation `id` and its Markdown beside it.
fn write_chat(
    store: &UserStore,
    project: &str,
    id: &str,
    saved: SavedChat,
) -> Result<(), OrchestratorError> {
    store.write(&chat_file(project, id, "json"), &saved)?;
    store.write_text(&chat_file(project, id, "md"), &markdown(&saved.into_chat()))
}

/// The first 80 characters of the first line of the user; `None` if there is none.
pub(super) fn first_user(chat: &AiChatRecord) -> Option<String> {
    chat.lines.iter().find_map(|line| match line {
        AiChatLine::User { text, .. } => Some(text.chars().take(80).collect()),
        _ => None,
    })
}

fn missing_chat(id: &str) -> OrchestratorError {
    OrchestratorError::Ai {
        message: format!("Das Gespräch „{id}“ gibt es nicht (mehr)."),
    }
}

/// The folder of the conversations of the project in the store.
fn chat_folder(project: &str) -> String {
    format!("chats/{}", file_name(project))
}

/// The file of the conversation `id` of the project in the store, with `extension`.
fn chat_file(project: &str, id: &str, extension: &str) -> String {
    format!("{}/{}.{extension}", chat_folder(project), file_name(id))
}

/// A new ID of a conversation for the time `time` (RFC 3339 in UTC), drawn anew while a
/// file of that name exists.
fn unique_id(store: &UserStore, project: &str, time: &str) -> String {
    let mut attempt = 0;
    loop {
        let id = file_stem(time, attempt);
        if attempt + 1 >= NAME_ATTEMPTS || !store.exists(&chat_file(project, &id, "json")) {
            return id;
        }
        attempt += 1;
    }
}

/// The beginning of a conversation from its ID, for a file that does not say.
pub(super) fn started_of(id: &str) -> String {
    let (day, rest) = id.split_once('-').unwrap_or((id, ""));
    let time = rest.split('-').next().unwrap_or("");
    let digits = |text: &str, count: usize| {
        text.len() == count && text.bytes().all(|byte| byte.is_ascii_digit())
    };
    if digits(day, 8) && digits(time, 6) {
        format!(
            "{}-{}-{}T{}:{}:{}Z",
            &day[..4],
            &day[4..6],
            &day[6..],
            &time[..2],
            &time[2..4],
            &time[4..]
        )
    } else {
        String::new()
    }
}

/// The day (`YYYY-MM-DD`) and the time (`hh:mm:ss`) of `started`, RFC 3339 in UTC as
/// [`crate::calendar::rfc3339_utc`] writes it; `None` for another text.
pub(super) fn day_and_time(started: &str) -> Option<(&str, &str)> {
    let (day, rest) = started.split_once('T')?;
    let time = rest.get(..8)?;
    (day.len() == 10 && time.len() == 8).then_some((day, time))
}

/// The Markdown of a conversation for people: a heading with the beginning, a line with
/// provider and model, then a section for each line of the chat, and a quote of its own for
/// each entry of an AI Change Set, so they stay apart when rendered. Derived from the record
/// alone; attachments come as the names already in the line of the user.
fn markdown(chat: &AiChatRecord) -> String {
    let mut blocks = Vec::new();
    match chat.started.as_deref().and_then(day_and_time) {
        Some((day, time)) => blocks.push(format!("# Gespräch vom {day}, {time} UTC")),
        None => blocks.push("# Gespräch".to_string()),
    }
    let head: Vec<String> = [
        chat.provider
            .as_ref()
            .map(|provider| format!("Anbieter: {provider}")),
        chat.model.as_ref().map(|model| format!("Modell: {model}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !head.is_empty() {
        blocks.push(head.join(" · "));
    }
    if let Some(test) = &chat.test_run {
        blocks.push(format!(
            "Testauftrag: {} · Kategorie: {} · Meilenstein: {} · Variante: {} · Ergebnis: {} · Lauf: {}",
            test.task.id,
            test.task.category,
            test.task.milestone,
            test.variant,
            if test.success { "erreicht" } else { "verfehlt" },
            test.run
        ));
    }
    let comment = chat
        .test_run
        .as_ref()
        .and_then(|test| test.comment.as_ref());
    for line in &chat.lines {
        match line {
            AiChatLine::User { text, mode } => blocks.push(match mode {
                Some(mode) => format!("**Nutzer** ({}):\n\n{text}", mode_name(*mode)),
                None => format!("**Nutzer**:\n\n{text}"),
            }),
            AiChatLine::Ai { text } => blocks.push(format!("**KI**:\n\n{text}")),
            AiChatLine::System { ok, text } => {
                blocks.push(quote(if *ok { "✓" } else { "✗" }, text));
            }
            AiChatLine::ChangeSet { entries } => blocks.extend(entries.iter().map(entry_quote)),
            AiChatLine::Account { text } => blocks.push(quote("✗", text)),
            AiChatLine::Directive { text, state, .. } => {
                let (sign, outcome) = match state {
                    AiDirectiveState::Open => ("?", "nicht entschieden"),
                    AiDirectiveState::Remembered => ("✓", "gemerkt"),
                    AiDirectiveState::Rejected => ("✗", "verworfen"),
                };
                blocks.push(quote(sign, &format!("Vorgabe „{text}“ ({outcome})")));
            }
        }
    }
    if let Some(comment) = comment {
        blocks.push(format!("## Kommentar der KI\n\n{}", comment.text));
    }
    let mut text = blocks.join("\n\n");
    text.push('\n');
    text
}

fn mode_name(mode: AiMode) -> &'static str {
    match mode {
        AiMode::Ask => "Ask",
        AiMode::Approval => "Approval",
        AiMode::FullAccess => "Full Access",
    }
}

/// `text` as a quote after the sign, each of its lines a paragraph of the quote, so it stays
/// a line of its own when rendered.
fn quote(sign: &str, text: &str) -> String {
    let mut lines = text.lines();
    let mut quoted = format!("> {sign} {}", lines.next().unwrap_or(""));
    for line in lines {
        quoted.push_str("\n>\n> ");
        quoted.push_str(line);
    }
    quoted
}

/// An entry of an AI Change Set as a quote.
fn entry_quote(entry: &AiSetEntry) -> String {
    let sign = match entry.status {
        AiEntryStatus::Accepted | AiEntryStatus::Open => "✓",
        AiEntryStatus::Rejected | AiEntryStatus::Blocked | AiEntryStatus::Lapsed => "✗",
    };
    quote(sign, &entry_text(entry))
}

/// An entry of an AI Change Set in words: the title of the command (of an AI Patch its file and
/// fields), the IDs of the components it changed with `#`, as the chat names them
/// (`#wall-004`), and what became of it.
pub(super) fn entry_text(entry: &AiSetEntry) -> String {
    let mut ids: Vec<String> = Vec::new();
    for change in &entry.changes {
        let id = format!("#{}", change.entity_id);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let components = if ids.is_empty() {
        String::new()
    } else {
        format!(" {}", ids.join(", "))
    };
    let outcome = match (entry.status, &entry.message) {
        (AiEntryStatus::Accepted, _) => "angenommen".to_string(),
        (AiEntryStatus::Open, _) => "offen".to_string(),
        (AiEntryStatus::Rejected, _) => "abgelehnt".to_string(),
        (AiEntryStatus::Lapsed, reason) => lapsed_text(reason.as_deref().unwrap_or_default()),
        (AiEntryStatus::Blocked, Some(message)) => format!("blockiert: {message}"),
        (AiEntryStatus::Blocked, None) => "blockiert".to_string(),
    };
    let title = entry
        .patch
        .as_ref()
        .map_or_else(|| entry.title.clone(), AiPatch::text);
    format!("{title}{components} ({outcome})")
}
