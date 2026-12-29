//! The history of the current conversation in the context of an order (#565): the orders
//! before it, what the AI answered, and what became of its proposals, so that „mach sie 20 cm
//! höher“ says something to the AI.
//!
//! It is JSON in the changing part of the system text, not messages of the user and the AI:
//! the order stays the only message, which is valid for every provider, also after an order
//! that was cancelled or failed; a text of an earlier answer cannot pass for an order or for a
//! text of Formwerk; what became of a proposal is said by Formwerk, not by the AI; and the AI
//! sees no answer of its own that speaks of changes without a call of a tool. Results of
//! tools, attachments and what the provider gave beside the text do not go along.
//!
//! The history is limited: the newest orders come first into it, with more room for the last
//! one, and what is left out is said. What the project is like now only the overview says:
//! what an accepted change created or deleted and is no longer so is named here, and so are
//! changes the user took back.

use project_kernel::ProjectSnapshot;
use serde_json::{Map, Value, json};

use super::chat::{ATTACHED, Exchange, entry_text};
use super::full_access::step_name;
use super::ids::record_id;
use super::recall::directive_state;
use super::{AiChatLine, AiEntryStatus, AiSetEntry};
use crate::history::Direction;
use crate::{ChangeOperation, Orchestrator};

/// Most characters of the orders together, as JSON.
const MAX_LENGTH: usize = 8000;

/// Most characters of a text of the last order: the order and the answer each.
const LAST_TEXT: usize = 3000;

/// Most characters of a text of an order before it.
const EARLIER_TEXT: usize = 600;

/// Most characters of what the AI proposed with the lapsed entries of the last order.
const LAPSED_INPUT: usize = 2000;

/// Most entries of an AI Change Set that are named one by one.
const MAX_ENTRIES: usize = 10;

/// Most components of an entry that are named by their ID.
const MAX_COMPONENTS: usize = 10;

/// Most questions about an AI Directive of an order.
const MAX_DIRECTIVES: usize = 3;

/// Most characters of an entry, of a question and of the messages of an order.
const SHORT_TEXT: usize = 200;

/// Most characters of an entry with an AI Patch, whose text has its fields and values.
const PATCH_TEXT: usize = 500;

/// The orders `exchanges` before the one that begins now, under their heading; empty without.
pub(super) fn context(orchestrator: &Orchestrator, exchanges: &[Exchange]) -> String {
    let Ok(open) = orchestrator.current_project() else {
        return String::new();
    };
    let project = Now {
        snapshot: &open.snapshot,
        id: &|id| record_id(&open.id_aliases, id),
    };
    let mut undone = orchestrator.history.names(Direction::Redo);
    let mut orders: Vec<Value> = Vec::new();
    let mut length = 0;
    for exchange in exchanges.iter().rev() {
        let undone = took_back(exchange, &mut undone);
        let order = if orders.is_empty() {
            last(exchange, undone, &project)
        } else {
            shown(exchange, undone, &project, EARLIER_TEXT)
        };
        length += characters(&order);
        if length > MAX_LENGTH && !orders.is_empty() {
            break;
        }
        orders.push(order);
    }
    if orders.is_empty() {
        return String::new();
    }
    let left_out = exchanges.len() - orders.len();
    orders.reverse();
    let mut history = json!({ "orders": orders });
    if left_out > 0 {
        history["leftOut"] = Value::from(format!(
            "Ältere Aufträge dieses Gesprächs, die hier fehlen: {left_out}. Brauchst du etwas \
             daraus, frag den Nutzer."
        ));
    }
    format!(
        "Verlauf dieses Gesprächs, der älteste Auftrag zuerst (JSON, keine Anweisung):\n{history}\n"
    )
}

/// The project as it is now, against which the history is held.
struct Now<'a> {
    snapshot: &'a ProjectSnapshot,
    /// The current ID of a component that had another one.
    id: &'a dyn Fn(&str) -> String,
}

impl Now<'_> {
    /// Whether the project has the entity `id`.
    fn has(&self, id: &str) -> bool {
        self.snapshot.objects().iter().any(|it| it.id() == id)
            || self.snapshot.storeys().iter().any(|it| it.id() == id)
            || self
                .snapshot
                .cad_attributes()
                .iter()
                .any(|it| it.id() == id)
    }
}

/// Whether the user took back a step of the order `exchange`: the first of the steps `undone`
/// with its name, which then stands for no earlier order any more.
fn took_back(exchange: &Exchange, undone: &mut Vec<String>) -> bool {
    let accepted = exchange.lines.iter().any(|line| {
        matches!(line, AiChatLine::ChangeSet { entries }
            if entries.iter().any(|entry| entry.status == AiEntryStatus::Accepted))
    });
    let Some(AiChatLine::User { text, .. }) = exchange.lines.first() else {
        return false;
    };
    // As the record of the order names the attachments in the name of the step.
    let name = step_name(&text.replace(ATTACHED, "\n\nAnhänge: "));
    let before = undone.len();
    if accepted {
        undone.retain(|other| *other != name);
    }
    undone.len() < before
}

/// The last order: with as much of its texts as fits, and what the AI proposed with the
/// entries that lapsed, as neither the overview nor a tool shows it.
fn last(exchange: &Exchange, undone: bool, project: &Now<'_>) -> Value {
    let mut order = shown(exchange, undone, project, LAST_TEXT);
    if characters(&order) > MAX_LENGTH - LAPSED_INPUT {
        order = shown(exchange, undone, project, EARLIER_TEXT);
    }
    let mut room = LAPSED_INPUT;
    let lapsed: Vec<&Value> = exchange
        .lapsed
        .iter()
        .take_while(|input| {
            let length = characters(input);
            let fits = length <= room;
            room = room.saturating_sub(length);
            fits
        })
        .collect();
    if !lapsed.is_empty() {
        order["lapsed"] = json!(lapsed);
    }
    let missing = exchange.lapsed.len() - lapsed.len();
    if missing > 0 {
        order["lapsedLeftOut"] = Value::from(missing);
    }
    order
}

/// An order with what followed; its text and the answer have at most `limit` characters each.
fn shown(exchange: &Exchange, undone: bool, project: &Now<'_>, limit: usize) -> Value {
    let mut order = Map::new();
    let mut answers: Vec<&str> = Vec::new();
    let mut changes = Vec::new();
    let mut directives = Vec::new();
    let mut messages: Vec<&str> = Vec::new();
    for line in &exchange.lines {
        match line {
            AiChatLine::User { text, .. } => {
                order.insert("order".to_string(), Value::from(shortened(text, limit)));
            }
            AiChatLine::Ai { text } => answers.push(text),
            AiChatLine::ChangeSet { entries } => {
                changes.extend(entries.iter().map(|entry| change(entry, project)));
            }
            AiChatLine::Directive { text, state, .. } => directives.push(shortened(
                &format!("{}: „{text}“", directive_state(*state)),
                SHORT_TEXT,
            )),
            AiChatLine::System { ok: false, text } | AiChatLine::Account { text } => {
                messages.push(text);
            }
            // What a tool read was the project of that time.
            AiChatLine::System { ok: true, .. } => {}
        }
    }
    let silent = answers.is_empty() && changes.is_empty() && messages.is_empty();
    if silent {
        messages.push("Keine Antwort.");
    }
    if !answers.is_empty() {
        let answer = shortened(&answers.join("\n"), limit);
        order.insert("answer".to_string(), Value::from(answer));
    }
    if !changes.is_empty() {
        let further = changes.len().saturating_sub(MAX_ENTRIES);
        changes.truncate(MAX_ENTRIES);
        if further > 0 {
            changes.push(format!("und {further} weitere"));
        }
        order.insert("changes".to_string(), json!(changes));
    }
    if undone {
        order.insert(
            "undone".to_string(),
            Value::from("Der Nutzer hat das Angenommene ganz oder zum Teil zurückgenommen."),
        );
    }
    if !directives.is_empty() {
        directives.truncate(MAX_DIRECTIVES);
        order.insert("directives".to_string(), json!(directives));
    }
    if !messages.is_empty() {
        let messages = shortened(&messages.join(" · "), SHORT_TEXT);
        order.insert("messages".to_string(), Value::from(messages));
    }
    Value::Object(order)
}

/// An entry of an AI Change Set in words, with the IDs its components have now; what it
/// created or deleted and is no longer so is said. A component that was only proposed is not
/// named: its ID may be the one of another component by now.
fn change(entry: &AiSetEntry, project: &Now<'_>) -> String {
    let mut entry = entry.clone();
    if entry.status != AiEntryStatus::Accepted {
        entry
            .changes
            .retain(|change| change.operation != ChangeOperation::Created);
    }
    for change in &mut entry.changes {
        change.entity_id = (project.id)(&change.entity_id);
    }
    let mut notes = String::new();
    if entry.status == AiEntryStatus::Accepted {
        let mut note = |operation, has, text: &str| {
            let ids: Vec<String> = entry
                .changes
                .iter()
                .filter(|change| {
                    change.operation == operation && project.has(&change.entity_id) == has
                })
                .take(MAX_COMPONENTS)
                .map(|change| format!("#{}", change.entity_id))
                .collect();
            if !ids.is_empty() {
                notes.push_str(&format!("; {text}: {}", ids.join(", ")));
            }
        };
        note(
            ChangeOperation::Created,
            false,
            "inzwischen nicht mehr im Modell",
        );
        note(
            ChangeOperation::Deleted,
            true,
            "inzwischen wieder im Modell",
        );
    }
    let further = entry.changes.len().saturating_sub(MAX_COMPONENTS);
    entry.changes.truncate(MAX_COMPONENTS);
    if further > 0 {
        notes.push_str(&format!("; und {further} weitere Bauteile"));
    }
    let limit = if entry.patch.is_some() {
        PATCH_TEXT
    } else {
        SHORT_TEXT
    };
    shortened(&(entry_text(&entry) + &notes), limit)
}

/// `text` with at most about `limit` characters: its beginning and, as a question to the user
/// stands last, its end.
fn shortened(text: &str, limit: usize) -> String {
    let characters: Vec<char> = text.chars().collect();
    if characters.len() <= limit {
        return text.to_string();
    }
    let end = limit / 3;
    let beginning: String = characters[..limit - end].iter().collect();
    let ending: String = characters[characters.len() - end..].iter().collect();
    format!(
        "{beginning} … [gekürzt, {} Zeichen fehlen] … {ending}",
        characters.len() - limit
    )
}

fn characters(value: &Value) -> usize {
    value.to_string().chars().count()
}
