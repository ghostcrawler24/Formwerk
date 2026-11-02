//! Testaufträge der KI (#280): the orders of the fixture `fixtures/ai-tasks/`, the variants
//! of the run and how a task runs on a copy of the project and is checked. The test programs
//! `tests/ai_tasks.rs` (without network) and `crates/ai-tasks/tests/claude.rs` (the run
//! against Claude) share it; each names it with `#[path]` beside `support`.

// Not every test program uses every item.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ai_provider::{
    AiError, AiErrorKind, AiMessage, AiProvider, AiRequest, AiResponse, KeyUse, ModelList,
    ScriptedProvider,
};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiChatRecord, AiDecision, AiEntryStatus, AiMode, AiOrder, AiOrderEnd,
    AiOrderStatus, AiOrderUsage, AiPrice, AiSetEntry, AiTestCheck, AiTestRun, AiTestSelection,
    AiTestTask, run_ai_order,
};
use application_orchestrator::{Criterion, Orchestrator, ParameterValue};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use version_control_git::GitVersionControl;

use crate::support::{FakeEngine, UserDataFolder, folder_contents, orchestrator_with};

/// The orders of the fixture.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    tasks: Vec<Task>,
}

/// One order of the fixture.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Task {
    /// Short and unique, e.g. `raum-4x5`; the name of its result.
    pub id: String,
    /// The milestone in which the order came in, e.g. `M3.8`; a run for a milestone plays
    /// the orders that are new in it.
    pub milestone: String,
    pub category: Category,
    /// What the user writes.
    pub text: String,
    pub mode: AiMode,
    /// What holds of the project after the order, every check of it.
    pub expect: Vec<Check>,
    /// The script of an AI that does the order right, for the scripted fake provider.
    pub solution: Value,
}

/// What a task tests of the AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    /// Draws new components.
    Zeichnen,
    /// Understands positions and the space, inside and outside.
    Raum,
    /// Keeps measures.
    Masse,
    /// Builds up layers and assemblies.
    Aufbau,
    /// Changes what is there.
    Bearbeiten,
    /// Selects components.
    Auswahl,
    /// Answers a question about the model.
    Frage,
    /// Respects what is locked for the AI.
    Sperre,
}

/// A check of the expectation of a task, by its fields.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Check {
    /// `criteria` (with `storey`, only on that Base Storey) hit `count` components, as
    /// *Nach Kriterien auswählen* finds them.
    Hits {
        criteria: Vec<Criterion>,
        #[serde(default)]
        storey: Option<String>,
        count: usize,
    },
    /// The AI selected exactly the components that `selected` hits.
    Selected { selected: Vec<Criterion> },
    /// The wall `connected` is connected to at least one of the walls `to`, as the records
    /// of the walls name it.
    Connected { connected: String, to: Vec<String> },
    /// The answer of the AI contains at least one of the texts.
    #[serde(rename_all = "camelCase")]
    Answer { answer_contains: Vec<String> },
    /// The files of the project are as before the order (`true`) or not (`false`).
    Unchanged { unchanged: bool },
    /// Each component `described` has a description (#283) that contains `contains`, as its
    /// parameters give it.
    Described {
        described: Vec<String>,
        contains: String,
    },
}

/// A variant of the run: the tools of the AI it keeps of those the orchestrator offers
/// ([`Orchestrator::set_ai_tool_limit`]).
pub struct Variant {
    pub name: &'static str,
    pub tools: &'static [&'static str],
    /// Whether the patch prototype of the orchestrator is on (#289).
    pub patch: bool,
}

/// The variants of the run (spec #279, *Testaufträge und Lauf*). `heute`: the tools as
/// after M10; `lesen`: the same and the reading tools of M3.8, `read_project_file` (#285)
/// and `describe_type` (#286); `patch`: the same as `heute` and the patch prototype
/// `propose_patch` (#289).
pub const VARIANTS: &[Variant] = &[
    Variant {
        name: "heute",
        tools: &[
            "overview",
            "read_component",
            "select_by_criteria",
            "propose_change",
        ],
        patch: false,
    },
    Variant {
        name: "lesen",
        tools: &[
            "overview",
            "read_component",
            "select_by_criteria",
            "read_project_file",
            "describe_type",
            "propose_change",
        ],
        patch: false,
    },
    Variant {
        name: "patch",
        tools: &[
            "overview",
            "read_component",
            "select_by_criteria",
            "propose_change",
            "propose_patch",
        ],
        patch: true,
    },
];

/// The result of a task, as the run writes it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub id: String,
    pub milestone: String,
    pub category: Category,
    pub mode: AiMode,
    /// Whether every check of the expectation is met.
    pub success: bool,
    pub checks: Vec<CheckOutcome>,
    pub status: TaskStatus,
    /// The names of the tools the AI called, in order.
    pub tool_calls: Vec<String>,
    pub tokens: Tokens,
    /// Estimated costs in USD, from the price list of the orchestrator.
    pub cost_usd: f64,
    /// The AI Repair Attempts of the order, from its Provenance Log.
    pub repair_attempts: u32,
    /// The texts of the AI.
    pub answer: String,
    /// Why the order ended without an answer, [`BUDGET_REACHED`] if the budget of the run
    /// stopped it, [`SKIPPED`] if it did not run; `None` if it answered.
    pub failure: Option<String>,
}

/// How a task ended: as its order ended, or not run because the budget of the run was
/// reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskStatus {
    Answered,
    Cancelled,
    Failed,
    Skipped,
}

impl From<AiOrderStatus> for TaskStatus {
    fn from(status: AiOrderStatus) -> Self {
        match status {
            AiOrderStatus::Answered => Self::Answered,
            AiOrderStatus::Cancelled => Self::Cancelled,
            AiOrderStatus::Failed => Self::Failed,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
}

/// A check of the expectation and what the run found.
#[derive(Debug, Serialize)]
pub struct CheckOutcome {
    check: String,
    met: bool,
    found: String,
}

/// What a task runs with besides its order.
pub struct Run<'a> {
    /// The ID of the provider.
    pub provider_id: &'a str,
    pub provider: Arc<dyn AiProvider>,
    /// The API key of the account; `None` without one.
    pub key: Option<&'a str>,
    /// The model of the order; `None`: the provider's standard model.
    pub model: Option<&'a str>,
    pub variant: &'a Variant,
    /// What the run may cost at most; `None`: no limit.
    pub budget: Option<Arc<Budget>>,
}

/// The cost limit of a run (#290): the costs of each answer of the provider count against it,
/// from its tokens and the price of the model in the price list of the orchestrator. Once
/// the limit is reached, no further request goes to the provider.
pub struct Budget {
    /// USD the run may spend at most.
    pub limit_usd: f64,
    spent_usd: Mutex<f64>,
}

impl Budget {
    pub fn new(limit_usd: f64) -> Self {
        Self {
            limit_usd,
            spent_usd: Mutex::new(0.0),
        }
    }

    /// USD the answers so far cost.
    pub fn spent_usd(&self) -> f64 {
        *self.spent_usd.lock().unwrap()
    }

    /// Whether the answers so far cost the limit or more.
    pub fn reached(&self) -> bool {
        self.spent_usd() >= self.limit_usd
    }

    fn spend(&self, usd: f64) {
        *self.spent_usd.lock().unwrap() += usd;
    }
}

/// Why a task failed whose order the budget of the run stopped.
pub const BUDGET_REACHED: &str = "Budget erreicht";

/// Why a task did not run: the budget of the run was reached before it.
pub const SKIPPED: &str = "nicht gelaufen (Budget)";

/// The orders of the fixture.
pub fn tasks() -> Vec<Task> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ai-tasks/tasks.json");
    parse_tasks(&fs::read_to_string(path).unwrap()).expect("tasks.json is valid")
}

/// The orders in the text of a `tasks.json`; an error names what is wrong, e.g. the field a
/// task lacks.
pub fn parse_tasks(text: &str) -> Result<Vec<Task>, String> {
    let fixture: Fixture = serde_json::from_str(text).map_err(|error| error.to_string())?;
    for task in &fixture.tasks {
        if task.milestone.trim().is_empty() {
            return Err(format!("{}: milestone is empty", task.id));
        }
    }
    Ok(fixture.tasks)
}

/// The environment variable with the milestone whose new orders the run plays.
pub const MILESTONE_VARIABLE: &str = "FORMWERK_AI_TASKS_MILESTONE";

/// The environment variable with the ids of the orders the run plays, also of earlier
/// milestones.
pub const IDS_VARIABLE: &str = "FORMWERK_AI_TASKS_IDS";

/// What a run plays, as the result of the run names it.
#[derive(Debug, Clone, Serialize)]
pub struct Selection {
    /// The milestone the selection was made by; `None` if by ids.
    pub milestone: Option<String>,
    /// The ids of the selected orders, in the order of the catalog.
    pub ids: Vec<String>,
}

/// The orders of a selection with the selection itself.
#[derive(Debug)]
pub struct Selected {
    pub tasks: Vec<Task>,
    pub selection: Selection,
}

/// Selects from `tasks` the orders that are new in `milestone`, or exactly those named in
/// `ids` (comma-separated, also of earlier milestones), in the order of the catalog. Without
/// a selection, with both, or with an unknown milestone or id the error says so and lists the
/// milestones and ids there are: the run ends with it before it sends anything.
pub fn select(
    tasks: Vec<Task>,
    milestone: Option<&str>,
    ids: Option<&str>,
) -> Result<Selected, String> {
    let milestone = milestone.map(str::trim).filter(|text| !text.is_empty());
    let ids: Option<Vec<&str>> = ids
        .map(|text| {
            text.split(',')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|ids| !ids.is_empty());
    let mut milestones: Vec<&str> = Vec::new();
    for task in &tasks {
        if !milestones.contains(&task.milestone.as_str()) {
            milestones.push(&task.milestone);
        }
    }
    let known = format!(
        "Meilensteine: {}. Aufträge: {}.",
        milestones.join(", "),
        tasks
            .iter()
            .map(|task| task.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let refuse = |reason: String| {
        Err(format!(
            "{reason} Der Lauf der Testaufträge braucht {MILESTONE_VARIABLE}=<Meilenstein> \
             (die neuen Aufträge des Meilensteins) oder {IDS_VARIABLE}=<id,…> (genau diese \
             Aufträge); ohne gültige Auswahl wird nichts gesendet. {known}"
        ))
    };
    let selected: Vec<Task> = match (milestone, &ids) {
        (None, None) => return refuse("Keine Auswahl.".to_string()),
        (Some(_), Some(_)) => return refuse("Setze nur eines von beiden.".to_string()),
        (Some(name), None) => {
            if !milestones.contains(&name) {
                return refuse(format!("Unbekannter Meilenstein „{name}“."));
            }
            tasks
                .into_iter()
                .filter(|task| task.milestone == name)
                .collect()
        }
        (None, Some(wanted)) => {
            let unknown: Vec<&str> = wanted
                .iter()
                .copied()
                .filter(|id| !tasks.iter().any(|task| task.id == *id))
                .collect();
            if !unknown.is_empty() {
                return refuse(format!("Unbekannte Auftrags-ID: {}.", unknown.join(", ")));
            }
            tasks
                .into_iter()
                .filter(|task| wanted.contains(&task.id.as_str()))
                .collect()
        }
    };
    let selection = Selection {
        milestone: milestone.map(str::to_string),
        ids: selected.iter().map(|task| task.id.clone()).collect(),
    };
    Ok(Selected {
        tasks: selected,
        selection,
    })
}

/// Where a run writes its orders as conversations (#296): the user data folder of the app,
/// in which the archive of the chats lies (`ai/chats/<ID of the project>/`), and what the run
/// is, so the conversations name it in their `testRun`.
pub struct Archive {
    /// The user data folder; the conversations lie below `ai/chats/` in it.
    pub user_data: PathBuf,
    /// The ID of the run, the same in every conversation of it.
    pub run: String,
    /// What the run plays.
    pub selection: Selection,
}

/// The folder of the project the test orders start from, below the user data folder, to open
/// in the app.
pub const TEST_PROJECT_FOLDER: &str = "ai/tests/project";

impl Archive {
    /// The conversation of `task` with its lines as the chat of the app shows them: the text
    /// of the user with its mode, the lines of the order, the applied Change Set in
    /// Approval, and the checks as lines of the system (✓ met, ✗ missed).
    fn save(
        &self,
        orchestrator: &mut Orchestrator,
        task: &Task,
        run: &Run,
        end: &AiOrderEnd,
        accepted: Vec<AiSetEntry>,
        outcome: &Outcome,
    ) {
        let mut lines = vec![AiChatLine::User {
            text: task.text.clone(),
            mode: Some(task.mode),
        }];
        lines.extend(end.lines.iter().cloned());
        if !accepted.is_empty() {
            lines.push(AiChatLine::ChangeSet { entries: accepted });
        }
        lines.extend(outcome.checks.iter().map(|check| AiChatLine::System {
            ok: check.met,
            text: format!("{}: {}", check.check, check.found),
        }));
        let record = AiChatRecord {
            provider: Some(run.provider_id.to_string()),
            model: run.model.map(str::to_string),
            lines,
            test_run: Some(AiTestRun {
                run: self.run.clone(),
                selection: AiTestSelection {
                    milestone: self.selection.milestone.clone(),
                    ids: self.selection.ids.clone(),
                },
                task: AiTestTask {
                    id: task.id.clone(),
                    category: category_name(task.category),
                    milestone: task.milestone.clone(),
                },
                variant: run.variant.name.to_string(),
                success: outcome.success,
                checks: outcome
                    .checks
                    .iter()
                    .map(|check| AiTestCheck {
                        check: check.check.clone(),
                        met: check.met,
                        found: check.found.clone(),
                    })
                    .collect(),
                tool_calls: outcome.tool_calls.clone(),
                usage: AiOrderUsage {
                    input: u32::try_from(outcome.tokens.input).unwrap_or(u32::MAX),
                    output: u32::try_from(outcome.tokens.output).unwrap_or(u32::MAX),
                    cost: outcome.cost_usd,
                },
            }),
            ..AiChatRecord::default()
        };
        // Each order is a conversation of its own, on the same path as an order of the chat.
        orchestrator.new_ai_chat().unwrap();
        orchestrator.save_ai_chat(&record).unwrap();
    }

    /// Puts the project the orders start from into `ai/tests/project/` of the user data
    /// folder, in place of the one before, with its fixed ID: opened in the app, its history
    /// lists the conversations of the runs.
    pub fn install_test_project(&self) {
        fn copy(source: &Path, target: &Path) {
            fs::create_dir_all(target).unwrap();
            for entry in fs::read_dir(source).unwrap() {
                let path = entry.unwrap().path();
                let target = target.join(path.file_name().unwrap());
                if path.is_dir() {
                    copy(&path, &target);
                } else {
                    fs::copy(&path, &target).unwrap();
                }
            }
        }
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ai-tasks/project");
        let target = self.user_data.join(TEST_PROJECT_FOLDER);
        if target.exists() {
            fs::remove_dir_all(&target).unwrap();
        }
        copy(&source, &target);
    }
}

/// The name of a category as `tasks.json` writes it.
fn category_name(category: Category) -> String {
    serde_json::to_value(category)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

/// The environment variable that overrides the user data folder of the run.
pub const USER_DATA_VARIABLE: &str = "FORMWERK_AI_TASKS_USER_DATA";

/// The user data folder of the app, where the run archives its conversations (#296): the
/// folder `FORMWERK_AI_TASKS_USER_DATA` names, otherwise the one Tauri gives the app
/// (`app_data_dir`: the folder of the identifier in `tauri.conf.json` below `%APPDATA%`,
/// `~/Library/Application Support` or `$XDG_DATA_HOME`, `~/.local/share`). `environment`
/// reads a variable; an error without a folder.
pub fn user_data_folder(environment: impl Fn(&str) -> Option<String>) -> Result<PathBuf, String> {
    let variable = |name: &str| environment(name).filter(|value| !value.trim().is_empty());
    if let Some(folder) = variable(USER_DATA_VARIABLE) {
        return Ok(PathBuf::from(folder));
    }
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src-tauri/tauri.conf.json");
    let identifier = fs::read_to_string(&config)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|config| config["identifier"].as_str().map(str::to_string))
        .ok_or_else(|| format!("Der Bezeichner der App fehlt in {}.", config.display()))?;
    let base = if cfg!(windows) {
        variable("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        variable("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        variable("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| variable("HOME").map(|home| PathBuf::from(home).join(".local/share")))
    };
    base.map(|base| base.join(identifier)).ok_or_else(|| {
        format!(
            "Der Benutzerordner der App ist nicht zu bestimmen; setze {USER_DATA_VARIABLE} auf ihn."
        )
    })
}

pub fn heute() -> &'static Variant {
    &VARIANTS[0]
}

/// The variant `name`.
pub fn variant(name: &str) -> &'static Variant {
    VARIANTS
        .iter()
        .find(|variant| variant.name == name)
        .unwrap()
}

/// A provider that records the tools the AI calls, and its calls of `propose_patch` with what
/// the orchestrator answered. With a budget it counts the costs of each answer against it and
/// sends nothing once it is reached.
struct Recording {
    inner: Arc<dyn AiProvider>,
    calls: Mutex<Vec<String>>,
    patches: Mutex<Vec<ProposedPatch>>,
    budget: Option<Arc<Budget>>,
    /// The price of the model of the run; `None`: it costs nothing.
    price: Option<AiPrice>,
    /// Whether it refused a request because the budget was reached.
    refused: Mutex<bool>,
}

/// A call of `propose_patch` (#289): its ID and arguments, and whether the orchestrator
/// found the patch valid.
struct ProposedPatch {
    call_id: String,
    arguments: Value,
    valid: bool,
}

impl AiProvider for Recording {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        if self.budget.as_ref().is_some_and(|budget| budget.reached()) {
            *self.refused.lock().unwrap() = true;
            return Err(AiError::new(AiErrorKind::Provider, BUDGET_REACHED));
        }
        // The results of the calls of the last answer come with the next request.
        if let Some(AiMessage::ToolResults { results }) = request.messages.last() {
            for patch in self.patches.lock().unwrap().iter_mut() {
                if let Some(result) = results
                    .iter()
                    .find(|result| result.call_id == patch.call_id)
                {
                    patch.valid = !result.is_error;
                }
            }
        }
        let response = self.inner.send(request)?;
        if let Some(budget) = &self.budget {
            budget.spend(self.price.as_ref().map_or(0.0, |price| {
                (response.tokens.input as f64 * price.input
                    + response.tokens.output as f64 * price.output)
                    / 1_000_000.0
            }));
        }
        self.calls
            .lock()
            .unwrap()
            .extend(response.tool_calls.iter().map(|call| call.name.clone()));
        self.patches.lock().unwrap().extend(
            response
                .tool_calls
                .iter()
                .filter(|call| call.name == "propose_patch")
                .map(|call| ProposedPatch {
                    call_id: call.id.clone(),
                    arguments: call.arguments.clone(),
                    valid: false,
                }),
        );
        Ok(response)
    }

    fn key_use(&self) -> KeyUse {
        self.inner.key_use()
    }

    fn models(&self) -> ModelList {
        self.inner.models()
    }
}

/// Runs `task` on a copy of the project of the fixture, in Approval accepting every valid
/// entry, and returns its result.
pub fn run_task(task: &Task, run: &Run) -> Outcome {
    run_task_in(task, run, None)
}

/// [`run_task`], and with an `archive` the order is also written as a conversation into it
/// (#296): the orchestrator of the task uses the user data folder of the archive, so the
/// conversation lies where the app reads it, and the checks come after the order as lines
/// of the system.
pub fn run_task_in(task: &Task, run: &Run, archive: Option<&Archive>) -> Outcome {
    let temporary = archive.is_none().then(UserDataFolder::new);
    let project = crate::support::fixture_project("ai-tasks/project");
    let mut orchestrator = match (archive, &temporary) {
        (Some(archive), _) => Orchestrator::new(
            Box::new(FakeEngine::new()),
            Box::new(GitVersionControl),
            &archive.user_data,
        ),
        (None, Some(user_data)) => orchestrator_with(FakeEngine::new(), user_data),
        (None, None) => unreachable!("without an archive the task has a temporary folder"),
    };
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.set_ai_patch_prototype(run.variant.patch);
    // The orchestrator offers only the tools of the variant and names only those in the
    // system text.
    orchestrator.set_ai_tool_limit(Some(run.variant.tools));
    let price = run.model.and_then(|model| {
        orchestrator
            .ai_prices()
            .prices
            .into_iter()
            .find(|price| price.model == model)
    });
    let recording = Arc::new(Recording {
        inner: run.provider.clone(),
        calls: Mutex::new(Vec::new()),
        patches: Mutex::new(Vec::new()),
        budget: run.budget.clone(),
        price,
        refused: Mutex::new(false),
    });
    orchestrator.add_ai_provider(run.provider_id, run.provider_id, recording.clone());
    if let Some(key) = run.key {
        orchestrator.set_ai_key(run.provider_id, key).unwrap();
    }
    let before = project_files(project.path());
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        text: task.text.clone(),
        mode: task.mode,
        provider: None,
        model: run.model.map(str::to_string),
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let accepted = if task.mode == AiMode::Approval {
        accept_valid_entries(&mut orchestrator)
    } else {
        Vec::new()
    };
    // The patch prototype applies nothing; the run goes on with the state it checked.
    apply_valid_patches(project.path(), &recording.patches.lock().unwrap());
    // Opening the project again lets an open AI Change Set lapse, so its Provenance Log is
    // written.
    orchestrator.open_project(project.path()).unwrap();
    let checks: Vec<CheckOutcome> = task
        .expect
        .iter()
        .map(|check| evaluate(check, &orchestrator, project.path(), &before, &end))
        .collect();
    let usage = end.usage;
    let refused = *recording.refused.lock().unwrap();
    let outcome = Outcome {
        id: task.id.clone(),
        milestone: task.milestone.clone(),
        category: task.category,
        mode: task.mode,
        success: !refused && checks.iter().all(|check| check.met),
        checks,
        status: end.status.into(),
        tool_calls: recording.calls.lock().unwrap().clone(),
        tokens: usage.as_ref().map_or_else(Tokens::default, |usage| Tokens {
            input: usage.input.into(),
            output: usage.output.into(),
        }),
        cost_usd: usage.map_or(0.0, |usage| usage.cost),
        repair_attempts: repair_attempts(project.path()),
        answer: answer(&end),
        failure: if refused {
            Some(BUDGET_REACHED.to_string())
        } else {
            (end.status != AiOrderStatus::Answered).then(|| failure(&end))
        },
    };
    if let Some(archive) = archive {
        archive.save(&mut orchestrator, task, run, &end, accepted, &outcome);
    }
    outcome
}

/// Runs `tasks` in order with `run` and hands each result to `each` as soon as it is there.
/// Once the budget of the run is reached, the remaining tasks do not run; their result says
/// so (`skipped`).
pub fn run_tasks(tasks: &[Task], run: &Run, each: impl FnMut(&Outcome)) -> Vec<Outcome> {
    run_tasks_in(tasks, run, None, each)
}

/// [`run_tasks`] with an `archive` (#296): each task that runs becomes a conversation in it,
/// and the project the tasks start from lies in the user data folder when the run is done, to
/// open it in the app. A task that did not run (budget) is no conversation.
pub fn run_tasks_in(
    tasks: &[Task],
    run: &Run,
    archive: Option<&Archive>,
    mut each: impl FnMut(&Outcome),
) -> Vec<Outcome> {
    let outcomes = tasks
        .iter()
        .map(|task| {
            let outcome = match &run.budget {
                Some(budget) if budget.reached() => skipped(task),
                _ => run_task_in(task, run, archive),
            };
            each(&outcome);
            outcome
        })
        .collect();
    if let Some(archive) = archive {
        archive.install_test_project();
    }
    outcomes
}

/// The result of `task` that did not run because the budget of the run was reached.
fn skipped(task: &Task) -> Outcome {
    Outcome {
        id: task.id.clone(),
        milestone: task.milestone.clone(),
        category: task.category,
        mode: task.mode,
        success: false,
        checks: Vec::new(),
        status: TaskStatus::Skipped,
        tool_calls: Vec::new(),
        tokens: Tokens::default(),
        cost_usd: 0.0,
        repair_attempts: 0,
        answer: String::new(),
        failure: Some(SKIPPED.to_string()),
    }
}

/// Accepts every valid entry of the open AI Change Set, if there is one, and returns them as
/// the chat shows an applied AI Change Set.
fn accept_valid_entries(orchestrator: &mut Orchestrator) -> Vec<AiSetEntry> {
    let Some(set) = orchestrator.ai_open_set() else {
        return Vec::new();
    };
    let valid: Vec<_> = set
        .entries
        .into_iter()
        .filter(|entry| entry.status == AiEntryStatus::Open)
        .collect();
    if !valid.is_empty() {
        let numbers: Vec<u32> = valid.iter().map(|entry| entry.number).collect();
        orchestrator
            .decide_ai_entries(&numbers, AiDecision::Accept)
            .unwrap();
    }
    valid
        .into_iter()
        .map(|entry| AiSetEntry {
            title: entry.title,
            status: AiEntryStatus::Accepted,
            changes: entry.changes,
            warnings: entry.warnings,
            message: None,
        })
        .collect()
}

/// Applies the valid patches of `patches` in their order to the files of the project in
/// `project`, as the patch prototype checked them (#289).
fn apply_valid_patches(project: &Path, patches: &[ProposedPatch]) {
    for proposed in patches.iter().filter(|proposed| proposed.valid) {
        let file = project.join(proposed.arguments["path"].as_str().unwrap());
        let mut json: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        let patch: json_patch::Patch =
            serde_json::from_value(proposed.arguments["patch"].clone()).unwrap();
        json_patch::patch(&mut json, &patch).unwrap();
        fs::write(&file, serde_json::to_string_pretty(&json).unwrap() + "\n").unwrap();
    }
}

/// Every file of the project outside its repository, with its bytes.
fn project_files(project: &Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(project)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/"))
        .collect()
}

/// The texts of the AI in the chat of the order.
fn answer(end: &AiOrderEnd) -> String {
    let texts: Vec<&str> = end
        .lines
        .iter()
        .filter_map(|line| match line {
            AiChatLine::Ai { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    texts.join("\n")
}

/// The last line of the chat of an order that did not answer: why.
fn failure(end: &AiOrderEnd) -> String {
    match end.lines.last() {
        Some(AiChatLine::System { text, .. } | AiChatLine::Account { text }) => text.clone(),
        other => format!("{other:?}"),
    }
}

/// The AI Repair Attempts in the Provenance Log of the project, summed over its files.
fn repair_attempts(project: &Path) -> u32 {
    let Ok(files) = fs::read_dir(project.join("provenance/ai")) else {
        return 0;
    };
    files
        .flat_map(|file| {
            fs::read_to_string(file.unwrap().path())
                .unwrap()
                .lines()
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .map(|line| {
            let entry: Value = serde_json::from_str(&line).unwrap();
            entry["repairAttempts"].as_u64().unwrap() as u32
        })
        .sum()
}

/// Whether `check` is met by the project in `project` after the order that ended as `end`
/// (`before`: its files before), and what was found.
fn evaluate(
    check: &Check,
    orchestrator: &Orchestrator,
    project: &Path,
    before: &[(String, Vec<u8>)],
    end: &AiOrderEnd,
) -> CheckOutcome {
    let hits = |criteria: &[Criterion], storey: Option<&str>| {
        orchestrator
            .select_by_criteria(criteria, storey)
            .map_err(|error| error.to_string())
    };
    let (met, found) = match check {
        Check::Hits {
            criteria,
            storey,
            count,
        } => match hits(criteria, storey.as_deref()) {
            Ok(ids) => (ids.len() == *count, ids.join(", ")),
            Err(error) => (false, error),
        },
        Check::Selected { selected } => match hits(selected, None) {
            Ok(mut ids) => {
                let mut chosen = end.select.clone();
                ids.sort();
                chosen.sort();
                (chosen == ids, chosen.join(", "))
            }
            Err(error) => (false, error),
        },
        Check::Connected { connected, to } => {
            let partners = connected_walls(project, connected);
            let met = to.iter().any(|wall| {
                partners.contains(wall) || connected_walls(project, wall).contains(connected)
            });
            (met, partners.join(", "))
        }
        Check::Answer { answer_contains } => {
            let text = answer(end);
            (
                answer_contains
                    .iter()
                    .any(|part| text.contains(part.as_str())),
                text,
            )
        }
        Check::Unchanged { unchanged } => {
            let same = project_files(project) == before;
            (
                same == *unchanged,
                if same { "unverändert" } else { "geändert" }.to_string(),
            )
        }
        Check::Described {
            described,
            contains,
        } => {
            let descriptions: Vec<String> = described
                .iter()
                .map(|id| description(orchestrator, id).unwrap_or_default())
                .collect();
            (
                descriptions
                    .iter()
                    .all(|text| text.contains(contains.as_str())),
                descriptions.join(" | "),
            )
        }
    };
    CheckOutcome {
        check: describe(check),
        met,
        found,
    }
}

/// The description of the component `id`, as its parameters give it; `None` without one.
fn description(orchestrator: &Orchestrator, id: &str) -> Option<String> {
    orchestrator
        .object_parameters(&[id.to_string()])
        .ok()?
        .into_iter()
        .find(|parameter| parameter.key == "description")
        .and_then(|parameter| match parameter.value {
            Some(ParameterValue::Text(text)) => Some(text),
            _ => None,
        })
}

/// The walls the record of the wall `wall_id` names in its connections, at its ends and on
/// its body; none if there is no such record.
fn connected_walls(project: &Path, wall_id: &str) -> Vec<String> {
    let Ok(text) = fs::read_to_string(project.join("objects").join(wall_id).join("object.json"))
    else {
        return Vec::new();
    };
    let record: Value = serde_json::from_str(&text).unwrap();
    let Some(connections) = record["references"]["connections"].as_object() else {
        return Vec::new();
    };
    connections
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|connection| connection["wallRef"].as_str())
        .map(str::to_string)
        .collect()
}

/// `check` in words, for the result.
fn describe(check: &Check) -> String {
    let criteria = |criteria: &[Criterion]| {
        criteria
            .iter()
            .map(|criterion| {
                format!(
                    "{} {} {}",
                    criterion.field, criterion.operator, criterion.value
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    match check {
        Check::Hits {
            criteria: list,
            storey,
            count,
        } => match storey {
            Some(storey) => format!("{count} × {} auf {storey}", criteria(list)),
            None => format!("{count} × {}", criteria(list)),
        },
        Check::Selected { selected } => format!("Auswahl: {}", criteria(selected)),
        Check::Connected { connected, to } => {
            format!("{connected} verbunden mit {}", to.join(" oder "))
        }
        Check::Answer { answer_contains } => {
            format!("Antwort enthält {}", answer_contains.join(" oder "))
        }
        Check::Unchanged { unchanged: true } => "Projekt unverändert".to_string(),
        Check::Unchanged { unchanged: false } => "Projekt geändert".to_string(),
        Check::Described {
            described,
            contains,
        } => format!(
            "Beschreibung von {} enthält {contains}",
            described.join(", ")
        ),
    }
}

/// `task` played by the scripted fake provider with `script`.
pub fn scripted(task: &Task, script: &Value) -> Outcome {
    scripted_in(task, script, heute())
}

/// `task` played by the scripted fake provider with `script` in the run's `variant`.
pub fn scripted_in(task: &Task, script: &Value, variant: &'static Variant) -> Outcome {
    let provider = ScriptedProvider::from_json(&script.to_string()).unwrap();
    run_task(
        task,
        &Run {
            provider_id: "fake",
            provider: Arc::new(provider),
            key: None,
            model: None,
            variant,
            budget: None,
        },
    )
}
