//! AI Command Registry (#510): the tools of the AI, one entry each with name, description,
//! JSON Schema, modes and execution. An order offers the entries of its mode and runs only
//! those it offered; a call of any other name is an unknown tool.
//!
//! Formwerk's own entries come from `tools.rs`. Further ones are added from outside with
//! [`Orchestrator::add_ai_tool`], as the AI providers are (ADR 0021). Such a tool never gets
//! the orchestrator or the project itself: it reads through an [`AiProjectReader`], and to
//! change something it returns a proposal, which the registry puts into the AI Change Set of
//! the order (ADR 0012).

use std::cell::{Cell, OnceCell};
use std::sync::Arc;

use ai_provider::{AiTool, AiToolCall, AiToolResult};
use project_kernel::{ProjectSnapshot, ValidationReport};
use serde_json::{Value, json};

use super::change_set::ChangeSet;
use super::ids::with_record_ids;
use super::proposal;
use super::{AiChatLine, AiMode, tools};
use crate::{CheckedSnapshot, Orchestrator, OrchestratorError};

/// A tool of the AI with its execution, for [`Orchestrator::add_ai_tool`]. Its kind decides
/// the modes: [`Self::reading`] every mode, [`Self::proposing`] Approval and Full Access.
///
/// A tool runs while the order holds the lock of the orchestrator: it must answer at once,
/// without waiting for a network or for the orchestrator itself.
pub struct RegisteredAiTool {
    tool: AiTool,
    run: Run,
}

/// How a tool runs, by what it may do.
enum Run {
    /// Reads the project, with the entries of the order (#564).
    Read(Box<ReadTool>),
    /// Writes into what the order collected, never into the project.
    Write(Box<WriteTool>),
}

type ReadTool = dyn Fn(&AiProjectReader<'_>, &Value) -> Result<AiToolAnswer, String> + Send + Sync;
type WriteTool = dyn Fn(&mut OrderWrites, &Orchestrator, &AiToolCall) -> WriteAnswer + Send + Sync;

/// The result of a writing tool for the AI and its line for the chat, if there is one.
pub(super) type WriteAnswer = (AiToolResult, Option<AiChatLine>);

/// What the writing tools of an order collected.
#[derive(Default)]
pub(super) struct OrderWrites {
    /// The AI Change Set of the order.
    pub(super) set: ChangeSet,
    /// The AI Directives proposed to the user (#517), by their text.
    pub(super) directives: Vec<String>,
}

/// The answer of a reading tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiToolAnswer {
    /// The result for the AI, usually JSON.
    content: String,
    /// The line for the chat.
    line: String,
    /// The IDs the call selected for the active view, if it was a selection.
    select: Option<Vec<String>>,
}

impl AiToolAnswer {
    /// The answer `content` for the AI, usually JSON, and the line `line` that tells the user
    /// in the chat what the tool did, e.g. „Bauteil wall-001 gelesen“.
    pub fn new(content: impl Into<String>, line: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            line: line.into(),
            select: None,
        }
    }

    /// The answer that also selects the components `ids` in the active view.
    pub(super) fn selecting(self, ids: Vec<String>) -> Self {
        Self {
            select: Some(ids),
            ..self
        }
    }
}

/// What a reading tool sees of the project, and no way to change it: the open project with the
/// valid entries the order proposed so far (#564), the state its next entry is checked on;
/// without one, the open project itself. For a tool from outside that is what the AI can read.
pub struct AiProjectReader<'a> {
    orchestrator: &'a Orchestrator,
    /// The AI Change Set of the order.
    set: &'a ChangeSet,
    /// The open project as the current branch sees it, once a tool read it
    /// ([`Orchestrator::rechecked`]).
    rechecked: OnceCell<Option<Arc<CheckedSnapshot>>>,
    /// Whether the tool read a state with proposals, which its answer then says.
    read_proposals: Cell<bool>,
}

impl AiProjectReader<'_> {
    /// Whether what it reads holds entries the order proposed, which are not applied yet.
    pub fn has_proposals(&self) -> bool {
        self.set.proposed().is_some()
    }

    /// The answer of Formwerk's own reading tool `tool` (e.g. `overview`, `read_component`,
    /// `read_project_file`) to `arguments`, as the AI gets it, but without the line that says
    /// the state is proposed: Formwerk puts it before the answer of the calling tool, and
    /// [`Self::has_proposals`] tells the tool. An error is its message for the AI. Tools that
    /// write and tools from outside are unknown here.
    pub fn read(&self, tool: &str, arguments: &Value) -> Result<String, String> {
        let own = &self.orchestrator.ai.registry.own;
        match own
            .iter()
            .find(|entry| entry.name() == tool)
            .map(|entry| &entry.run)
        {
            Some(Run::Read(run)) => run(self, arguments).map(|answer| answer.content),
            _ => Err(unknown_tool(tool)),
        }
    }
}

impl<'a> AiProjectReader<'a> {
    fn new(orchestrator: &'a Orchestrator, set: &'a ChangeSet) -> Self {
        Self {
            orchestrator,
            set,
            rechecked: OnceCell::new(),
            read_proposals: Cell::new(false),
        }
    }

    pub(super) fn orchestrator(&self) -> &'a Orchestrator {
        self.orchestrator
    }

    /// The state to read with its validation. The answer of the tool then says if it holds
    /// proposals.
    pub(super) fn state(&self) -> Result<(&ProjectSnapshot, &ValidationReport), OrchestratorError> {
        if let Some(proposed) = self.set.proposed() {
            self.read_proposals.set(true);
            return Ok((proposed.snapshot, proposed.report));
        }
        let project = self.orchestrator.current_project()?;
        let rechecked = self
            .rechecked
            .get_or_init(|| self.orchestrator.rechecked(project));
        Ok(project.state_or(rechecked.as_deref()))
    }

    /// The line before an answer that comes from a state with proposals.
    fn line_of_proposals(&self) -> Option<String> {
        let entries = self.set.proposed().filter(|_| self.read_proposals.get())?;
        let entries = match entries.entries {
            1 => "deinem gültigen Eintrag".to_string(),
            count => format!("deinen {count} gültigen Einträgen"),
        };
        Some(format!(
            "Stand mit {entries}: vorgeschlagen, noch nicht angewendet."
        ))
    }
}

impl RegisteredAiTool {
    /// A tool that only reads, offered in every mode. `run` gets the arguments of the call,
    /// with the IDs in them as the project has them now; its error is a message for the AI
    /// and the chat, not the end of the order.
    pub fn reading(
        tool: AiTool,
        run: impl Fn(&AiProjectReader<'_>, &Value) -> Result<AiToolAnswer, String>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self::own_reading(tool, move |project, arguments| {
            run(project, &current_ids(project.orchestrator, arguments))
        })
    }

    /// A tool that proposes a change, offered in Approval and Full Access only. `run` gets
    /// the arguments as with [`Self::reading`] and returns the change in the form of `change`
    /// of `propose_change` (`describe_type` shows it per command). Each call becomes one
    /// entry of the AI Change Set, with everything that holds for `propose_change`: check by
    /// the kernel, AI Access, Approval, Undo Step and Provenance Log; the AI gets the check
    /// result as the answer and repairs an invalid entry with `propose_change`. `run` sees
    /// the project with the earlier valid entries of the order, the state its change is checked
    /// on. Its error is a message for the AI and the chat, and no entry.
    pub fn proposing(
        tool: AiTool,
        run: impl Fn(&AiProjectReader<'_>, &Value) -> Result<Value, String> + Send + Sync + 'static,
    ) -> Self {
        Self::own_writing(tool, move |writes, orchestrator, call| {
            let change = run(
                &AiProjectReader::new(orchestrator, &writes.set),
                &current_ids(orchestrator, &call.arguments),
            );
            match change {
                Ok(change) => {
                    let proposal = AiToolCall {
                        arguments: json!({ "change": change }),
                        ..call.clone()
                    };
                    (
                        writes.set.propose(orchestrator, &proposal, proposal::read),
                        None,
                    )
                }
                Err(message) => refused(call, message),
            }
        })
    }

    /// One of Formwerk's own tools that only reads.
    pub(super) fn own_reading(
        tool: AiTool,
        run: impl Fn(&AiProjectReader<'_>, &Value) -> Result<AiToolAnswer, String>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            tool,
            run: Run::Read(Box::new(run)),
        }
    }

    /// One of Formwerk's own tools that writes into what the order collected; it gives the
    /// result for the AI and the line for the chat, if there is one.
    pub(super) fn own_writing(
        tool: AiTool,
        run: impl Fn(&mut OrderWrites, &Orchestrator, &AiToolCall) -> WriteAnswer
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            tool,
            run: Run::Write(Box::new(run)),
        }
    }

    pub(super) fn name(&self) -> &str {
        &self.tool.name
    }

    /// Name, description and schema, for the provider.
    pub(super) fn tool(&self) -> &AiTool {
        &self.tool
    }

    /// Whether `mode` has the tool: Ask only the reading ones.
    fn is_in(&self, mode: AiMode) -> bool {
        match (&self.run, mode) {
            (Run::Read(_), _) => true,
            (Run::Write(_), AiMode::Approval | AiMode::FullAccess) => true,
            (Run::Write(_), AiMode::Ask) => false,
        }
    }

    /// Runs `call` on `orchestrator`, which has an open project; what it writes goes into
    /// `writes`. A call that fails (a missing argument, an unknown component) is a result with
    /// `is_error` for the AI to read, never an error of the order.
    pub(super) fn run(
        &self,
        orchestrator: &Orchestrator,
        call: &AiToolCall,
        writes: &mut OrderWrites,
    ) -> ToolRun {
        let (result, line, select) = match &self.run {
            Run::Read(run) => {
                let project = AiProjectReader::new(orchestrator, &writes.set);
                match run(&project, &call.arguments) {
                    Ok(answer) => {
                        let content = match project.line_of_proposals() {
                            Some(line) => format!("{line}\n{}", answer.content),
                            None => answer.content,
                        };
                        let line = AiChatLine::System {
                            ok: true,
                            text: answer.line,
                        };
                        (result(call, content, true), Some(line), answer.select)
                    }
                    Err(message) => {
                        let (result, line) = refused(call, message);
                        (result, line, None)
                    }
                }
            }
            Run::Write(run) => {
                let (result, line) = run(writes, orchestrator, call);
                (result, line, None)
            }
        };
        ToolRun {
            result,
            line,
            select,
        }
    }
}

/// What running a tool call gave.
pub(super) struct ToolRun {
    /// The result for the AI.
    pub(super) result: AiToolResult,
    /// The line for the chat; none for an entry of the AI Change Set, which its summary shows.
    pub(super) line: Option<AiChatLine>,
    /// The IDs the call selected for the active view, if it was a selection.
    pub(super) select: Option<Vec<String>>,
}

impl ToolRun {
    /// The call `call` of a tool the order did not offer.
    pub(super) fn unknown(call: &AiToolCall) -> Self {
        let (result, line) = refused(call, unknown_tool(&call.name));
        Self {
            result,
            line,
            select: None,
        }
    }
}

/// The entries of the AI Command Registry.
pub(super) struct CommandRegistry {
    /// Formwerk's own, in the order the AI gets them.
    own: Vec<Arc<RegisteredAiTool>>,
    /// Those added from outside, after them.
    added: Vec<Arc<RegisteredAiTool>>,
}

impl Default for CommandRegistry {
    /// Formwerk's own tools.
    fn default() -> Self {
        Self {
            own: tools::own().into_iter().map(Arc::new).collect(),
            added: Vec::new(),
        }
    }
}

impl CommandRegistry {
    /// The tools an order in `mode` offers, in their order; with `limit` only those it names
    /// (#290).
    pub(super) fn offered(
        &self,
        mode: AiMode,
        limit: Option<&[String]>,
    ) -> Vec<Arc<RegisteredAiTool>> {
        self.own
            .iter()
            .chain(&self.added)
            .filter(|entry| entry.is_in(mode))
            .filter(|entry| limit.is_none_or(|names| names.contains(&entry.tool.name)))
            .cloned()
            .collect()
    }

    fn add(&mut self, tool: RegisteredAiTool) -> Result<(), OrchestratorError> {
        let name = tool.name();
        if self
            .own
            .iter()
            .chain(&self.added)
            .any(|entry| entry.name() == name)
        {
            return Err(OrchestratorError::Ai {
                message: format!("Ein Werkzeug der KI mit dem Namen „{name}“ gibt es schon."),
            });
        }
        self.added.push(Arc::new(tool));
        Ok(())
    }
}

impl Orchestrator {
    /// Adds `tool` to the tools of the AI, after Formwerk's own and those added before, from
    /// the next order on; the app adds them at start, like the providers
    /// ([`Self::add_ai_provider`]). This is the place to connect tools that are not part of
    /// Formwerk. A name that a tool already has is an error, and
    /// nothing is added. The providers take names of letters, digits, `_` and `-`.
    pub fn add_ai_tool(&mut self, tool: RegisteredAiTool) -> Result<(), OrchestratorError> {
        self.ai.registry.add(tool)
    }
}

/// The arguments `arguments` with the IDs the records have now: a component may be named by
/// either form of its ID (#462, #453).
pub(super) fn current_ids(orchestrator: &Orchestrator, arguments: &Value) -> Value {
    match orchestrator.current_project() {
        Ok(project) => with_record_ids(&project.id_aliases, arguments),
        Err(_) => arguments.clone(),
    }
}

fn unknown_tool(name: &str) -> String {
    format!("Unbekanntes Werkzeug „{name}“")
}

pub(super) fn result(call: &AiToolCall, content: String, ok: bool) -> AiToolResult {
    AiToolResult {
        call_id: call.id.clone(),
        content,
        is_error: !ok,
    }
}

/// A failed call tells the AI and the chat the same `message`.
pub(super) fn refused(call: &AiToolCall, message: String) -> WriteAnswer {
    let line = AiChatLine::System {
        ok: false,
        text: message.clone(),
    };
    (result(call, message, false), Some(line))
}
