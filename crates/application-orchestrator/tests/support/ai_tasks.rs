//! Testaufträge der KI (#280): the orders of the fixture `fixtures/ai-tasks/`, the variants
//! of the run and how a task runs on a copy of the project and is checked. The test programs
//! `tests/ai_tasks.rs` (without network) and `crates/ai-tasks/tests/claude.rs` (the run
//! against Claude) share it; each names it with `#[path]` beside `support`.

// Not every test program uses every item.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ai_provider::{
    AiError, AiErrorKind, AiProvider, AiRequest, AiResponse, KeyUse, ModelList, ScriptedProvider,
};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiChatRecord, AiDecision, AiEntryStatus, AiMode, AiOrder, AiOrderEnd,
    AiOrderStatus, AiOrderUsage, AiPrice, AiSetEntry, AiTestCheck, AiTestComment, AiTestRun,
    AiTestSelection, AiTestTask, run_ai_order,
};
use application_orchestrator::{Criterion, Orchestrator, ParameterValue};
use project_kernel::{
    BoundingBox, ProjectSnapshot, WallParameters, component_module, derive_wall_parameters,
    load_project,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::support::{
    FakeEngine, UserDataFolder, fixture_project, folder_contents, orchestrator_with,
    set_test_author,
};

/// Why a task has no comment of the AI: the budget of the run was reached before the
/// follow-up request.
pub const COMMENT_SKIPPED: &str = "Kommentar entfallen (Budget erreicht)";

/// The follow-up request after an order (#300), sent in Ask Mode once the expectation is
/// checked. The AI fills three sections, short and concrete, and changes nothing. The run
/// puts what the AI did before it (the order, its answer, its tool calls), because an order
/// of the app does not remember another.
///
/// The follow-up runs in the orchestrator of the task, so its overview already shows the
/// project after the order; [`COMMENT_STATE`] tells the AI so.
pub const COMMENT_STATE: &str = "Die Übersicht im Systemtext zeigt den Projektstand nach deinem Auftrag, nicht den, mit dem du angefangen hast: Was dort schon so steht, wie du es wolltest, haben deine Änderungen bewirkt. Die Werkzeugaufrufe unten sind ausgeführt worden; im Approval Mode hat der Lauf alle gültigen Einträge angenommen.";

pub const COMMENT_REQUEST: &str = "Der Auftrag ist erledigt und geprüft. Ändere jetzt nichts mehr: kein Änderungsvorschlag, kein Patch. Antworte nur mit einem Kommentar zu deinem Vorgehen, ohne Einleitung und ohne Überschriften mit #, in genau diesen drei Abschnitten, knapp und konkret in Stichpunkten:

**Fundorte**
Welche Information für den Auftrag hast du woher? Nenne je Information die genaue Quelle: Systemtext oder Übersicht, ein Werkzeug mit Bauteil-ID (`read_component`), Pfad (`read_project_file`), Typnamen (`describe_type`) oder die Antwort von `propose_change`, und den Feldnamen oder Schlüssel, den du dort gelesen hast.

**Fehlte**
Was hast du gesucht, geraten oder nicht gefunden? Nenne Werkzeug, Pfad und Feldname, wo du gesucht hast. Fehlte nichts, schreibe „Nichts“.

**Vorschlag**
Wie hättest du den Kontext schneller oder sicherer gefunden, z. B. mit einer Angabe in der Übersicht, einem anderen Werkzeug oder einem anderen Namen? Ein bis drei konkrete Vorschläge.";

/// Where the run writes the comments of the AI, below the user data folder: one file
/// `<ID of the run>.md` per run, to collect by hand.
pub const COMMENTS_FOLDER: &str = "ai/tests/kommentare";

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
    /// The branch the order runs in, if not on `main` (M9.3, #462): the project as it starts
    /// is committed on `main`, then the branch is made with its Branch Code.
    #[serde(default)]
    pub branch: Option<TaskBranch>,
    /// Records the project of this order has beside those it starts from, by their path,
    /// written after its branch is made, e.g. a wall with a Branch ID; none without.
    #[serde(default)]
    pub records: BTreeMap<String, Value>,
}

/// The branch of an order, by its name and its Branch Code.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskBranch {
    pub name: String,
    pub code: String,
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
    /// Needs a term, a limit or a rule of Formwerk, or its operating help (#523).
    Doku,
    /// Needs the format of the records: a field without a command of its own, an entry of a
    /// catalog by its name, positions and connections (#523).
    Format,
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
    /// The axis of the wall `wall` (without: of any wall) runs near the points `axisNear`
    /// (`[x, y]` in metres in plan), by at most `tolerance` metres (1 cm without): by one
    /// point it passes it; by two its ends lie at them, in either order. An arc counts by the
    /// line between its ends.
    #[serde(rename_all = "camelCase")]
    AxisNear {
        axis_near: Vec<[f64; 2]>,
        #[serde(default)]
        wall: Option<String>,
        #[serde(default = "standard_tolerance")]
        tolerance: f64,
    },
    /// The axis of each wall of `axisOnSide` lies on the long face of the wall toward its
    /// direction, the wall itself on the other side of it. A wall that does not run across
    /// its direction (for north east–west) does not meet it.
    #[serde(rename_all = "camelCase")]
    AxisOnSide {
        axis_on_side: BTreeMap<String, Direction>,
    },
    /// The component `heightOf` reaches from `bottom` up to `top`, both in metres above the
    /// Projektnullpunkt (z 0), by at most `tolerance` metres (1 cm without); either can be
    /// left out.
    #[serde(rename_all = "camelCase")]
    HeightOf {
        height_of: String,
        #[serde(default)]
        bottom: Option<f64>,
        #[serde(default)]
        top: Option<f64>,
        #[serde(default = "standard_tolerance")]
        tolerance: f64,
    },
    /// The layers of the wall `layersOf` (those of its Assembly, or its one layer of
    /// `thickness`), from its long face toward `from` to the other, are of the Building
    /// Materials `order` (their IDs). A wall that does not run across `from` does not meet it.
    #[serde(rename_all = "camelCase")]
    LayersOf {
        layers_of: String,
        from: Direction,
        order: Vec<String>,
    },
    /// Every component that the criteria `parametersOf` hit, and at least one, has the
    /// values `values`, by the keys of its parameter list, as its parameters give them:
    /// `null` for a parameter without a value (#480), e.g. the pen or the Surface of a side
    /// (`sideSurfaces.top`), which no criterion names. A side without a Surface of its own
    /// has the one of all sides (`surface`), as it shows it.
    #[serde(rename_all = "camelCase")]
    ParametersOf {
        parameters_of: Vec<Criterion>,
        values: BTreeMap<String, Option<ParameterValue>>,
    },
    /// Every component that the criteria `rangesOf` hit, and at least one, has each number of
    /// `ranges` between its two bounds, both included, by the keys of its parameter list, also
    /// a computed one such as the `riserHeight` of a stair (#612).
    #[serde(rename_all = "camelCase")]
    RangesOf {
        ranges_of: Vec<Criterion>,
        ranges: BTreeMap<String, [f64; 2]>,
    },
    /// The entry `entry` of the CAD Attribute file `attributeFile` (e.g. `cad/layers.json`)
    /// has the values `values`, by its keys as the file writes them (#523): no parameter of a
    /// component and no criterion names them.
    #[serde(rename_all = "camelCase")]
    AttributeOf {
        attribute_file: String,
        entry: String,
        values: BTreeMap<String, Value>,
    },
    /// Exactly one Saved View is called `savedView`, it shows the floor plan of the Storey
    /// `storey` and its record has the values `values`, by its keys as the file writes them
    /// (#595), e.g. `penSetRef`.
    #[serde(rename_all = "camelCase")]
    SavedView {
        saved_view: String,
        storey: String,
        values: BTreeMap<String, Value>,
    },
}

/// The tolerance of a check of positions and heights without one (metres).
fn standard_tolerance() -> f64 {
    0.01
}

/// A compass direction in plan: +y is north, +x east (spec #279, *Nachtrag 02.11.2026*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    /// The unit vector toward it in plan.
    fn vector(self) -> [f64; 2] {
        match self {
            Self::North => [0.0, 1.0],
            Self::East => [1.0, 0.0],
            Self::South => [0.0, -1.0],
            Self::West => [-1.0, 0.0],
        }
    }

    /// Its name in the result.
    fn name(self) -> &'static str {
        match self {
            Self::North => "Norden",
            Self::East => "Osten",
            Self::South => "Süden",
            Self::West => "Westen",
        }
    }
}

/// A variant of the run: the tools of the AI it keeps of those the orchestrator offers
/// ([`Orchestrator::set_ai_tool_limit`]).
pub struct Variant {
    pub name: &'static str,
    pub tools: &'static [&'static str],
}

/// The variants of the run (spec #279, *Testaufträge und Lauf*). `heute`: the tools as
/// after M10; `lesen`: the same and the reading tools of M3.8, `read_project_file` (#285)
/// and `describe_type` (#286); `patch`: the same as `heute` and the AI Patch
/// `propose_patch` (#513); `harness`: every tool Formwerk offers since the AI Harness (M23),
/// which the orders of M23 need.
pub const VARIANTS: &[Variant] = &[
    Variant {
        name: "heute",
        tools: &[
            "overview",
            "read_component",
            "select_by_criteria",
            "propose_change",
        ],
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
    },
    Variant {
        name: "harness",
        tools: &[
            "overview",
            "read_component",
            "select_by_criteria",
            "read_project_file",
            "describe_type",
            "read_help",
            "recall",
            "propose_change",
            "propose_patch",
            "remember",
        ],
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
    pub checks: Vec<AiTestCheck>,
    pub status: TaskStatus,
    /// The names of the tools the AI called, in order.
    pub tool_calls: Vec<String>,
    pub tokens: Tokens,
    /// The input, cached tokens included, of the largest single request of the task, the one
    /// for the comment too: a model may cost more above a length of one request (#566).
    pub largest_request_input: u64,
    /// Estimated costs in USD, from the price list of the orchestrator.
    pub cost_usd: f64,
    /// The AI Repair Attempts of the order, from its Provenance Log.
    pub repair_attempts: u32,
    /// The texts of the AI.
    pub answer: String,
    /// Why the order ended without an answer, [`BUDGET_REACHED`] if the budget of the run
    /// stopped it, [`SKIPPED`] if it did not run; `None` if it answered.
    pub failure: Option<String>,
    /// The comment of the AI on the order (#300), asked after the checks; only in a run with an
    /// archive. `None` if it was not asked for, or the AI gave none; `comment_note` says why.
    pub comment: Option<AiTestComment>,
    /// Why there is no comment although the run asks for one: [`COMMENT_SKIPPED`] if the
    /// budget was reached, else why the follow-up request ended without an answer.
    pub comment_note: Option<String>,
    /// The comment by its three sections; `None` without a comment or if it has none.
    pub comment_sections: Option<CommentSections>,
    /// What the run itself reported of the task: failed lines of the chat, entries of the AI
    /// Change Set with a message and the checks it missed.
    pub messages: Vec<String>,
}

/// The lines of the three sections of a comment (#300), as the AI wrote them.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct CommentSections {
    /// *Fundorte*: what it read where.
    pub found: Vec<String>,
    /// *Fehlte*: what it looked for in vain.
    pub missing: Vec<String>,
    /// *Vorschlag*: what would have helped.
    pub suggestions: Vec<String>,
}

/// The sections of the comment `text`: the lines below each of the three headings, without
/// their list marks, a line „Nichts“ left out. Nothing is read into them; `None` for a comment
/// without any of the headings.
pub fn comment_sections(text: &str) -> Option<CommentSections> {
    let mut sections = CommentSections::default();
    let mut section: Option<usize> = None;
    for line in text.lines() {
        let (heading, rest) = match heading(line) {
            Some((index, rest)) => (Some(index), rest),
            None => (None, line),
        };
        section = heading.or(section);
        let Some(index) = section else {
            continue;
        };
        let item = without_mark(rest);
        if item.is_empty() || item.trim_end_matches('.').eq_ignore_ascii_case("nichts") {
            continue;
        }
        let items = [
            &mut sections.found,
            &mut sections.missing,
            &mut sections.suggestions,
        ];
        items.into_iter().nth(index)?.push(item.to_string());
    }
    section.map(|_| sections)
}

/// The number of the section `line` is the heading of, and the text behind the heading: a line
/// in bold or with `#`, or the word alone or with a colon.
fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim();
    let marked = line.starts_with("**") || line.starts_with('#');
    let bare = line.trim_start_matches(['#', '*', ' ']);
    let words = [
        ("Fundorte", 0),
        ("Fehlte", 1),
        ("Vorschläge", 2),
        ("Vorschlag", 2),
    ];
    words.into_iter().find_map(|(word, index)| {
        let after = bare.strip_prefix(word)?;
        if after.starts_with(char::is_alphabetic) {
            return None;
        }
        let rest = after.trim_start_matches(['*', ':', ' ']);
        (marked || rest.is_empty() || after.starts_with(':')).then_some((index, rest))
    })
}

/// `line` without the mark of a list item (`-`, `*`, `•` or a number).
fn without_mark(line: &str) -> &str {
    let line = line.trim();
    if let Some(rest) = ["- ", "* ", "• "]
        .iter()
        .find_map(|mark| line.strip_prefix(mark))
    {
        return rest.trim();
    }
    match line.split_once(". ") {
        Some((number, rest)) if number.parse::<u32>().is_ok() => rest.trim(),
        _ => line,
    }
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
    /// Of `input`: read from the provider's cache.
    pub cache_read: u64,
    /// Of `input`: written to the provider's cache.
    pub cache_write: u64,
}

/// Tokens of the cache as a conversation keeps them: left out if there are none.
fn cached(tokens: u64) -> Option<u32> {
    (tokens > 0).then(|| u32::try_from(tokens).unwrap_or(u32::MAX))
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

/// The orders of a selection with the selection itself, as the result of the run and its
/// conversations name it: the milestone it was made by (`None` if by ids) and the ids of the
/// selected orders, in the order of the catalog.
#[derive(Debug)]
pub struct Selected {
    pub tasks: Vec<Task>,
    pub selection: AiTestSelection,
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
    let selection = AiTestSelection {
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
/// is, so the conversations name it in their `testRun`. Of the folder the run changes only
/// the archive of the test project and [`TEST_PROJECT_FOLDER`].
pub struct Archive {
    /// The user data folder; the conversations lie below `ai/chats/` in it.
    pub user_data: PathBuf,
    /// The ID of the run, the same in every conversation of it.
    pub run: String,
    /// What the run plays.
    pub selection: AiTestSelection,
}

/// The folder of the project the test orders start from, below the user data folder, to open
/// in the app.
pub const TEST_PROJECT_FOLDER: &str = "ai/tests/project";

impl Archive {
    /// The conversation of `task` with its lines as the chat of the app shows them: the text
    /// of the user with its mode, the lines of the order, the applied Change Set in
    /// Approval, and the checks as lines of the system (✓ met, ✗ missed). The orchestrator
    /// of the task saves it in its own user data folder; [`Self::take`] takes it from there.
    // Everything the conversation is made of comes in as its own argument.
    #[allow(clippy::too_many_arguments)]
    fn save(
        &self,
        orchestrator: &mut Orchestrator,
        task: &Task,
        run: &Run,
        end: &AiOrderEnd,
        accepted: Vec<AiSetEntry>,
        outcome: &Outcome,
        follow_up: &[AiChatLine],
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
        // The follow-up request of #300 and the answer, after the checks.
        lines.extend(follow_up.iter().cloned());
        let record = AiChatRecord {
            provider: Some(run.provider_id.to_string()),
            model: run.model.map(str::to_string),
            lines,
            test_run: Some(AiTestRun {
                run: self.run.clone(),
                selection: self.selection.clone(),
                task: AiTestTask {
                    id: task.id.clone(),
                    category: category_name(task.category),
                    milestone: task.milestone.clone(),
                },
                variant: run.variant.name.to_string(),
                success: outcome.success,
                checks: outcome.checks.clone(),
                tool_calls: outcome.tool_calls.clone(),
                usage: AiOrderUsage {
                    input: u32::try_from(outcome.tokens.input).unwrap_or(u32::MAX),
                    output: u32::try_from(outcome.tokens.output).unwrap_or(u32::MAX),
                    cost: outcome.cost_usd,
                    cache_read: cached(outcome.tokens.cache_read),
                    cache_write: cached(outcome.tokens.cache_write),
                },
                comment: outcome.comment.clone(),
            }),
            ..AiChatRecord::default()
        };
        // Each order is a conversation of its own, on the same path as an order of the chat.
        orchestrator.new_ai_chat().unwrap();
        orchestrator.save_ai_chat(&record).unwrap();
    }

    /// Takes the conversation of a task from the user data folder `own` of its orchestrator
    /// into the archive: that folder knows only the test project, so its archive is the one
    /// conversation, JSON and Markdown.
    fn take(&self, own: &UserDataFolder) {
        copy_folder(
            &own.path().join(CHATS_FOLDER),
            &self.user_data.join(CHATS_FOLDER),
        );
    }

    /// The file of the comments of this run: `ai/tests/kommentare/<ID of the run>.md` in the
    /// user data folder.
    pub fn comments_path(&self) -> PathBuf {
        self.user_data
            .join(COMMENTS_FOLDER)
            .join(format!("{}.md", self.run))
    }

    /// Adds the section of `task` to the file of the comments (#300), made with the first one:
    /// ID, category, result and the comment of the AI, or why there is none. It is for
    /// collecting by hand; Formwerk never reads it.
    fn write_comment(&self, task: &Task, outcome: &Outcome) {
        let path = self.comments_path();
        let mut text = if path.exists() {
            fs::read_to_string(&path).unwrap()
        } else {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            format!("# Kommentare der KI – Lauf {}\n", self.run)
        };
        let comment = match (&outcome.comment, &outcome.comment_note) {
            (Some(comment), _) => comment.text.clone(),
            (None, Some(note)) => format!("_{note}_"),
            (None, None) => String::new(),
        };
        text.push_str(&format!(
            "\n## {}\n\nKategorie: {} · Meilenstein: {} · Ergebnis: {}\n\n{comment}\n",
            task.id,
            category_name(task.category),
            task.milestone,
            if outcome.success {
                "erreicht"
            } else {
                "verfehlt"
            },
        ));
        fs::write(path, text).unwrap();
    }

    /// Adds the comments of the run, summed up, to the end of the file of the comments; nothing
    /// if the run wrote none.
    fn write_summary(&self, summary: &CommentSummary) {
        let path = self.comments_path();
        let Ok(mut text) = fs::read_to_string(&path) else {
            return;
        };
        text.push_str("\n## Zusammenfassung\n");
        for (title, items) in [
            ("Fundorte", &summary.found),
            ("Fehlte", &summary.missing),
            ("Vorschläge", &summary.suggestions),
            ("Meldungen des Laufs", &summary.messages),
        ] {
            text.push_str(&format!("\n### {title}\n\n"));
            if items.is_empty() {
                text.push_str("Nichts.\n");
            }
            for item in items {
                text.push_str(&format!("- {} ({})\n", item.text, item.tasks.join(", ")));
            }
        }
        if !summary.unsorted.is_empty() {
            text.push_str(&format!(
                "\nOhne die drei Abschnitte, oben im Wortlaut: {}\n",
                summary.unsorted.join(", ")
            ));
        }
        fs::write(path, text).unwrap();
    }

    /// Puts the project the orders start from into `ai/tests/project/` of the user data
    /// folder, in place of the one before, with its fixed ID: opened in the app, its history
    /// lists the conversations of the runs.
    pub fn install_test_project(&self) {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ai-tasks/project");
        let target = self.user_data.join(TEST_PROJECT_FOLDER);
        if target.exists() {
            fs::remove_dir_all(&target).unwrap();
        }
        copy_folder(&source, &target);
    }
}

/// The archive of the conversations in a user data folder.
const CHATS_FOLDER: &str = "ai/chats";

/// Copies every file below `source` to the same place below `target`. A file that is there
/// already is an error: two conversations never have the same ID.
fn copy_folder(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let path = entry.unwrap().path();
        let target = target.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_folder(&path, &target);
        } else {
            assert!(!target.exists(), "{} gibt es schon", target.display());
            fs::copy(&path, &target).unwrap();
        }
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

/// A provider that records the tools the AI calls. With a budget it counts the costs of each
/// answer against it and sends nothing once it is reached.
struct Recording {
    inner: Arc<dyn AiProvider>,
    calls: Mutex<Vec<String>>,
    /// The calls with their arguments, one text each, for the follow-up request (#300).
    details: Mutex<Vec<String>>,
    budget: Option<Arc<Budget>>,
    /// The price of the model of the run; `None`: it costs nothing.
    price: Option<AiPrice>,
    /// Whether it refused a request because the budget was reached.
    refused: Mutex<bool>,
    /// The input of the largest request so far.
    largest_input: Mutex<u64>,
}

/// How many characters of the arguments of a call the follow-up request names.
const DETAIL_LENGTH: usize = 200;

impl AiProvider for Recording {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        if self.budget.as_ref().is_some_and(|budget| budget.reached()) {
            *self.refused.lock().unwrap() = true;
            return Err(AiError::new(AiErrorKind::Provider, BUDGET_REACHED));
        }
        let response = self.inner.send(request)?;
        {
            let mut largest = self.largest_input.lock().unwrap();
            *largest = largest.max(response.tokens.input);
        }
        if let Some(budget) = &self.budget {
            budget.spend(
                self.price
                    .as_ref()
                    .map_or(0.0, |price| price.cost(response.tokens)),
            );
        }
        self.calls
            .lock()
            .unwrap()
            .extend(response.tool_calls.iter().map(|call| call.name.clone()));
        self.details
            .lock()
            .unwrap()
            .extend(response.tool_calls.iter().map(|call| {
                let arguments = call.arguments.to_string();
                match arguments.char_indices().nth(DETAIL_LENGTH) {
                    Some((end, _)) => format!("{} {}…", call.name, &arguments[..end]),
                    None => format!("{} {arguments}", call.name),
                }
            }));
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
/// (#296), with the checks after the order as lines of the system. The orchestrator of the
/// task keeps its user data in a temporary folder of its own, so the run leaves the user data
/// folder of the app alone (no recent projects, no usage); the archive takes only the
/// conversation.
pub fn run_task_in(task: &Task, run: &Run, archive: Option<&Archive>) -> Outcome {
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    if let Some(branch) = &task.branch {
        set_test_author(project.path());
        orchestrator.model_commit("Ausgangsstand", "").unwrap();
        orchestrator
            .create_branch(&branch.name, Some(&branch.code))
            .unwrap();
    }
    if !task.records.is_empty() {
        for (path, record) in &task.records {
            let path = project.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, serde_json::to_string_pretty(record).unwrap() + "\n").unwrap();
        }
        orchestrator.open_project(project.path()).unwrap();
    }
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
        details: Mutex::new(Vec::new()),
        budget: run.budget.clone(),
        price,
        refused: Mutex::new(false),
        largest_input: Mutex::new(0),
    });
    orchestrator.add_ai_provider(run.provider_id, run.provider_id, recording.clone());
    if let Some(key) = run.key {
        orchestrator.set_ai_key(run.provider_id, key).unwrap();
    }
    let before = project_files(project.path());
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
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
    // Opening the project again lets an open AI Change Set lapse, so its Provenance Log is
    // written.
    orchestrator.open_project(project.path()).unwrap();
    let checks: Vec<AiTestCheck> = task
        .expect
        .iter()
        .map(|check| evaluate(check, &orchestrator, project.path(), &before, &end))
        .collect();
    let usage = end.usage;
    let refused = *recording.refused.lock().unwrap();
    let tool_calls = recording.calls.lock().unwrap().clone();
    let repair_attempts = repair_attempts(project.path());
    // The follow-up request comes after the checks, so it cannot change their result; it
    // counts against the budget like every request.
    let follow_up = archive.map(|_| ask_comment(orchestrator, task, run, &end, &recording));
    let comment = follow_up
        .as_ref()
        .and_then(|follow_up| follow_up.comment.clone());
    let messages = messages(&end, &checks);
    let outcome = Outcome {
        id: task.id.clone(),
        milestone: task.milestone.clone(),
        category: task.category,
        mode: task.mode,
        success: !refused && checks.iter().all(|check| check.met),
        checks,
        status: end.status.into(),
        tool_calls,
        tokens: usage.as_ref().map_or_else(Tokens::default, |usage| Tokens {
            input: usage.input.into(),
            output: usage.output.into(),
            cache_read: usage.cache_read.map_or(0, u64::from),
            cache_write: usage.cache_write.map_or(0, u64::from),
        }),
        cost_usd: usage.map_or(0.0, |usage| usage.cost),
        repair_attempts,
        answer: answer(&end),
        failure: if refused {
            Some(BUDGET_REACHED.to_string())
        } else {
            (end.status != AiOrderStatus::Answered).then(|| failure(&end))
        },
        largest_request_input: *recording.largest_input.lock().unwrap(),
        comment_sections: comment
            .as_ref()
            .and_then(|comment| comment_sections(&comment.text)),
        messages,
        comment,
        comment_note: follow_up
            .as_ref()
            .and_then(|follow_up| follow_up.note.clone()),
    };
    if let (Some(archive), Some(mut follow_up)) = (archive, follow_up) {
        archive.save(
            &mut follow_up.orchestrator,
            task,
            run,
            &end,
            accepted,
            &outcome,
            &follow_up.lines,
        );
        archive.take(&user_data);
        archive.write_comment(task, &outcome);
    }
    outcome
}

/// What the follow-up request after an order (#300) left: the orchestrator of the task back,
/// the lines of the chat, and the comment or why there is none.
struct FollowUp {
    orchestrator: Orchestrator,
    /// The request and the answer as lines of the chat; none if no request went out.
    lines: Vec<AiChatLine>,
    comment: Option<AiTestComment>,
    note: Option<String>,
}

/// Asks the AI for its comment on the order it just did: a new order in Ask Mode in the
/// orchestrator of the task, with the order, its answer and its tool calls in the text, since
/// an order of the app does not remember another. Not asked once the budget of the run is
/// reached or if the order gave no answer; the note says so.
fn ask_comment(
    orchestrator: Orchestrator,
    task: &Task,
    run: &Run,
    end: &AiOrderEnd,
    recording: &Recording,
) -> FollowUp {
    let left_out = |orchestrator, note: String| FollowUp {
        orchestrator,
        lines: Vec::new(),
        comment: None,
        note: Some(note),
    };
    if run.budget.as_ref().is_some_and(|budget| budget.reached()) {
        return left_out(orchestrator, COMMENT_SKIPPED.to_string());
    }
    if end.status != AiOrderStatus::Answered {
        return left_out(
            orchestrator,
            format!(
                "Kommentar entfallen (Auftrag ohne Antwort: {})",
                failure(end)
            ),
        );
    }
    let calls = recording.details.lock().unwrap();
    let text = format!(
        "Dein Auftrag war:\n\n{}\n\nDeine Antwort darauf:\n\n{}\n\nDeine Werkzeugaufrufe, in \
         der Reihenfolge:\n\n{}\n\n{COMMENT_STATE}\n\n{COMMENT_REQUEST}",
        task.text,
        answer(end),
        if calls.is_empty() {
            "keine".to_string()
        } else {
            calls
                .iter()
                .map(|call| format!("- {call}"))
                .collect::<Vec<_>>()
                .join("\n")
        }
    );
    drop(calls);
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: text.clone(),
        mode: AiMode::Ask,
        provider: None,
        model: run.model.map(str::to_string),
    };
    let asked = run_ai_order(&orchestrator, &order, &AiCancel::new());
    let orchestrator = orchestrator.into_inner().unwrap();
    let mut lines = vec![AiChatLine::User {
        text,
        mode: Some(AiMode::Ask),
    }];
    lines.extend(asked.lines.iter().cloned());
    if asked.status != AiOrderStatus::Answered {
        return FollowUp {
            lines,
            ..left_out(
                orchestrator,
                format!("Kommentar fehlgeschlagen: {}", failure(&asked)),
            )
        };
    }
    FollowUp {
        orchestrator,
        lines,
        comment: Some(AiTestComment {
            text: answer(&asked),
            usage: asked.usage.unwrap_or(AiOrderUsage {
                input: 0,
                output: 0,
                cost: 0.0,
                ..AiOrderUsage::default()
            }),
        }),
        note: None,
    }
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
    let outcomes: Vec<Outcome> = tasks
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
        archive.write_summary(&comment_summary(&outcomes));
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
        comment: None,
        comment_note: None,
        largest_request_input: 0,
        comment_sections: None,
        messages: vec![SKIPPED.to_string()],
    }
}

/// What the run reported of an order that ended as `end`, with its `checks`.
fn messages(end: &AiOrderEnd, checks: &[AiTestCheck]) -> Vec<String> {
    let mut messages = Vec::new();
    for line in &end.lines {
        match line {
            AiChatLine::System { ok: false, text } | AiChatLine::Account { text } => {
                messages.push(text.clone());
            }
            AiChatLine::ChangeSet { entries } => {
                messages.extend(entries.iter().filter_map(|entry| {
                    let message = entry.message.as_ref()?;
                    Some(format!("{}: {message}", entry.title))
                }));
            }
            _ => {}
        }
    }
    messages.extend(
        checks
            .iter()
            .filter(|check| !check.met)
            .map(|check| format!("verfehlt: {}", check.check)),
    );
    messages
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
            patch: entry.patch,
        })
        .collect()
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
) -> AiTestCheck {
    let hits = |criteria: &[Criterion], storey: Option<&str>| {
        orchestrator
            .select_by_criteria(criteria, storey, None)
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
        Check::AxisNear {
            axis_near,
            wall,
            tolerance,
        } => {
            let snapshot = load_project(project).unwrap();
            let axes: Vec<(String, [[f64; 2]; 2])> = derive_wall_parameters(&snapshot)
                .iter()
                .filter(|parameters| {
                    wall.as_deref()
                        .is_none_or(|wall| wall == parameters.entity_id())
                })
                .map(|parameters| (parameters.entity_id().to_string(), plan_axis(parameters)))
                .collect();
            let near: Vec<&str> = axes
                .iter()
                .filter(|(_, axis)| runs_near(*axis, axis_near, *tolerance))
                .map(|(id, _)| id.as_str())
                .collect();
            let found = if near.is_empty() {
                axes.iter()
                    .map(|(id, [start, end])| format!("{id} {}–{}", point(*start), point(*end)))
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                near.join(", ")
            };
            (!near.is_empty(), found)
        }
        Check::AxisOnSide { axis_on_side } => {
            let snapshot = load_project(project).unwrap();
            let sides: Vec<(bool, String)> = axis_on_side
                .iter()
                .map(|(id, direction)| match axis_side(&snapshot, id) {
                    Ok(side) => (
                        side == Some(*direction),
                        format!("{id}: {}", side.map_or("in der Wand", Direction::name)),
                    ),
                    Err(why) => (false, format!("{id}: {why}")),
                })
                .collect();
            (
                sides.iter().all(|(met, _)| *met),
                sides
                    .into_iter()
                    .map(|(_, found)| found)
                    .collect::<Vec<_>>()
                    .join(", "),
            )
        }
        Check::HeightOf {
            height_of,
            bottom,
            top,
            tolerance,
        } => {
            let snapshot = load_project(project).unwrap();
            match bounding_box(&snapshot, height_of) {
                Some(bounds) => {
                    let [low, high] = [bounds.min()[2], bounds.max()[2]];
                    let at = |wanted: Option<f64>, value: f64| {
                        wanted.is_none_or(|wanted| (wanted - value).abs() <= *tolerance)
                    };
                    (
                        at(*bottom, low) && at(*top, high),
                        format!("von {} bis {}", length(low), length(high)),
                    )
                }
                None => (false, "nicht gefunden".to_string()),
            }
        }
        Check::LayersOf {
            layers_of,
            from,
            order,
        } => {
            let snapshot = load_project(project).unwrap();
            match layers_from(&snapshot, layers_of, *from) {
                Ok(materials) => (materials == *order, materials.join(", ")),
                Err(why) => (false, why),
            }
        }
        Check::ParametersOf {
            parameters_of,
            values,
        } => match hits(parameters_of, None) {
            Ok(ids) => {
                let components: Vec<(bool, String)> = ids
                    .iter()
                    .map(|id| has_values(orchestrator, id, values))
                    .collect();
                (
                    !components.is_empty() && components.iter().all(|(met, _)| *met),
                    components
                        .into_iter()
                        .map(|(_, found)| found)
                        .collect::<Vec<_>>()
                        .join(" | "),
                )
            }
            Err(error) => (false, error),
        },
        Check::RangesOf { ranges_of, ranges } => match hits(ranges_of, None) {
            Ok(ids) => {
                let components: Vec<(bool, String)> = ids
                    .iter()
                    .map(|id| in_ranges(orchestrator, id, ranges))
                    .collect();
                (
                    !components.is_empty() && components.iter().all(|(met, _)| *met),
                    components
                        .into_iter()
                        .map(|(_, found)| found)
                        .collect::<Vec<_>>()
                        .join(" | "),
                )
            }
            Err(error) => (false, error),
        },
        Check::AttributeOf {
            attribute_file,
            entry,
            values,
        } => match attribute_entry(project, attribute_file, entry) {
            Some(record) => (
                values.iter().all(|(key, value)| record[key] == *value),
                values
                    .keys()
                    .map(|key| format!("{key} = {}", record[key]))
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            None => (false, "nicht gefunden".to_string()),
        },
        Check::SavedView {
            saved_view,
            storey,
            values,
        } => saved_view_as_expected(project, saved_view, storey, values),
    };
    AiTestCheck {
        check: describe(check),
        met,
        found,
    }
}

/// Whether the project has exactly one Saved View called `name`, of the floor plan of the Storey
/// `storey` and with the values `wanted` in its record, and what it has of them.
fn saved_view_as_expected(
    project: &Path,
    name: &str,
    storey: &str,
    wanted: &BTreeMap<String, Value>,
) -> (bool, String) {
    let project = match load_project(project) {
        Ok(project) => project,
        Err(error) => return (false, error.to_string()),
    };
    let called: Vec<_> = project
        .saved_views()
        .iter()
        .filter(|saved_view| saved_view.name() == name)
        .collect();
    let [saved_view] = called.as_slice() else {
        return (false, format!("{} dieses Namens", called.len()));
    };
    let record = project
        .record(saved_view.record_path())
        .and_then(|record| record.json())
        .cloned()
        .unwrap_or_default();
    let shows_storey = project
        .floor_plan_view(storey)
        .is_some_and(|view| saved_view.view_reference() == Some(view.id()));
    (
        shows_storey && wanted.iter().all(|(key, value)| record[key] == *value),
        std::iter::once("viewRef")
            .chain(wanted.keys().map(String::as_str))
            .map(|key| format!("{key} = {}", record[key]))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// The entry `id` of the CAD Attribute file `file` of the project; `None` without one.
fn attribute_entry(project: &Path, file: &str, id: &str) -> Option<Value> {
    let text = fs::read_to_string(project.join(file)).ok()?;
    let mut record: Value = serde_json::from_str(&text).ok()?;
    record["entries"]
        .as_array_mut()?
        .drain(..)
        .find(|entry| entry["id"] == id)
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

/// Whether the component `id` has the values `wanted`, and its ID with the values it has for
/// their keys. A key its parameter list lacks is not met. A side without a Surface of its own
/// has the one of all sides, however the order was carried out: with one Surface per side, or
/// with one for all and another for a side.
fn has_values(
    orchestrator: &Orchestrator,
    id: &str,
    wanted: &BTreeMap<String, Option<ParameterValue>>,
) -> (bool, String) {
    let parameters = match orchestrator.object_parameters(&[id.to_string()]) {
        Ok(parameters) => parameters,
        Err(error) => return (false, format!("{id}: {error}")),
    };
    let mut met = true;
    let found: Vec<String> = wanted
        .iter()
        .map(
            |(key, value)| match parameters.iter().find(|parameter| parameter.key == *key) {
                Some(parameter) => {
                    let all_sides = || {
                        parameters
                            .iter()
                            .find(|other| {
                                key.starts_with("sideSurfaces.") && other.key == "surface"
                            })
                            .and_then(|other| other.value.clone())
                    };
                    let effective = parameter.value.clone().or_else(all_sides);
                    met &= effective == *value;
                    format!("{key} = {}", value_text(effective.as_ref()))
                }
                None => {
                    met = false;
                    format!("{key} fehlt")
                }
            },
        )
        .collect();
    (met, format!("{id}: {}", found.join(", ")))
}

/// Whether the component `id` has each number of `ranges` between its bounds, and its ID with
/// the values it has for their keys.
fn in_ranges(
    orchestrator: &Orchestrator,
    id: &str,
    ranges: &BTreeMap<String, [f64; 2]>,
) -> (bool, String) {
    // A computed number on a bound counts, whatever its last digits.
    const ROUNDING: f64 = 1e-9;
    let parameters = match orchestrator.object_parameters(&[id.to_string()]) {
        Ok(parameters) => parameters,
        Err(error) => return (false, format!("{id}: {error}")),
    };
    let mut met = true;
    let found: Vec<String> = ranges
        .iter()
        .map(|(key, [low, high])| {
            let value = parameters
                .iter()
                .find(|parameter| parameter.key == *key)
                .and_then(|parameter| parameter.value.as_ref());
            met &= matches!(value, Some(ParameterValue::Number(number))
                if (low - ROUNDING..=high + ROUNDING).contains(number));
            format!("{key} = {}", value_text(value))
        })
        .collect();
    (met, format!("{id}: {}", found.join(", ")))
}

/// The value of a parameter in the result, `–` for none.
fn value_text(value: Option<&ParameterValue>) -> String {
    match value {
        None => "–".to_string(),
        Some(ParameterValue::Number(number)) => number.to_string(),
        Some(ParameterValue::Text(text)) => text.clone(),
        Some(ParameterValue::Switch(on)) => on.to_string(),
        Some(ParameterValue::Rows(rows)) => format!("{} Zeilen", rows.len()),
    }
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

/// The wall `id` of `snapshot` as the Project Kernel reads it; an error without one.
fn wall(snapshot: &ProjectSnapshot, id: &str) -> Result<WallParameters, String> {
    derive_wall_parameters(snapshot)
        .into_iter()
        .find(|parameters| parameters.entity_id() == id)
        .ok_or_else(|| "nicht gefunden".to_string())
}

/// The ends of the axis of `wall` in plan, `[x, y]`.
fn plan_axis(wall: &WallParameters) -> [[f64; 2]; 2] {
    let [start, end] = wall.axis();
    [[start[0], start[1]], [end[0], end[1]]]
}

/// Whether the axis `[start, end]` runs near `points` by at most `tolerance`: by one point
/// the axis passes it, by two its ends lie at them in either order.
fn runs_near([start, end]: [[f64; 2]; 2], points: &[[f64; 2]], tolerance: f64) -> bool {
    let close = |a: [f64; 2], b: [f64; 2]| distance(a, b) <= tolerance;
    match points {
        [point] => {
            let along = [end[0] - start[0], end[1] - start[1]];
            let squared = along[0] * along[0] + along[1] * along[1];
            let share = if squared == 0.0 {
                0.0
            } else {
                (((point[0] - start[0]) * along[0] + (point[1] - start[1]) * along[1]) / squared)
                    .clamp(0.0, 1.0)
            };
            close(
                *point,
                [start[0] + share * along[0], start[1] + share * along[1]],
            )
        }
        [first, second] => {
            close(start, *first) && close(end, *second)
                || close(start, *second) && close(end, *first)
        }
        _ => false,
    }
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The bounding box of the component `id` in project coordinates, as the Project Kernel
/// derives it; `None` if there is no such component.
fn bounding_box(snapshot: &ProjectSnapshot, id: &str) -> Option<BoundingBox> {
    let object = snapshot.objects().iter().find(|object| object.id() == id)?;
    let json = snapshot.record(object.record_path())?.json()?;
    component_module(object.kind())?.bounding_box(snapshot, json)
}

/// Which long face of the wall `id` its axis lies on, as the direction it faces; `None` if
/// the axis lies inside the wall. An error says why there is no answer: no such wall, or
/// one that does not run east–west or north–south.
fn axis_side(snapshot: &ProjectSnapshot, id: &str) -> Result<Option<Direction>, String> {
    let [start, end] = plan_axis(&wall(snapshot, id)?);
    let bounds = bounding_box(snapshot, id).ok_or("ohne Körper")?;
    // Across the wall: y for a wall from east to west, x for one from south to north.
    let (across, [low, high]) = if (end[1] - start[1]).abs() < FACE_TOLERANCE {
        (1, [Direction::South, Direction::North])
    } else if (end[0] - start[0]).abs() < FACE_TOLERANCE {
        (0, [Direction::West, Direction::East])
    } else {
        return Err("nicht in Nord-Süd- oder Ost-West-Richtung".to_string());
    };
    let axis = start[across];
    Ok(if (bounds.max()[across] - axis).abs() < FACE_TOLERANCE {
        Some(high)
    } else if (axis - bounds.min()[across]).abs() < FACE_TOLERANCE {
        Some(low)
    } else {
        None
    })
}

/// Lengths of the plan that differ by no more than this are the same face (metres).
const FACE_TOLERANCE: f64 = 1e-6;

/// The Building Materials of the layers of the wall `id`, from its long face toward `from`
/// to the other. An error says why there are none: no such wall, no layer with a Building
/// Material or a wall that does not run across `from`.
fn layers_from(
    snapshot: &ProjectSnapshot,
    id: &str,
    from: Direction,
) -> Result<Vec<String>, String> {
    let wall = wall(snapshot, id)?;
    // The kernel gives the layers from the left face of the wall to its right one, seen from
    // the start of its axis to its end.
    let mut materials: Vec<String> = wall
        .layers()
        .iter()
        .filter_map(|layer| layer.material())
        .map(str::to_string)
        .collect();
    if materials.is_empty() {
        return Err("ohne Baustoff".to_string());
    }
    let [start, end] = plan_axis(&wall);
    let length = distance(start, end);
    let left = [-(end[1] - start[1]) / length, (end[0] - start[0]) / length];
    let toward = from.vector();
    let facing = left[0] * toward[0] + left[1] * toward[1];
    if facing.abs() <= std::f64::consts::FRAC_1_SQRT_2 {
        return Err(format!("läuft nicht quer zu {}", from.name()));
    }
    if facing < 0.0 {
        materials.reverse();
    }
    Ok(materials)
}

/// `[x, y]` for the result.
fn point([x, y]: [f64; 2]) -> String {
    format!("({}, {})", length(x), length(y))
}

/// A length for the result, rounded to the millimetre.
fn length(metres: f64) -> String {
    format!("{}", (metres * 1000.0).round() / 1000.0)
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
        Check::AxisNear {
            axis_near,
            wall,
            tolerance,
        } => format!(
            "Achse von {} bei {} (± {} m)",
            wall.as_deref().unwrap_or("einer Wand"),
            axis_near
                .iter()
                .map(|at| point(*at))
                .collect::<Vec<_>>()
                .join("–"),
            length(*tolerance)
        ),
        Check::AxisOnSide { axis_on_side } => format!(
            "Achse aussen: {}",
            axis_on_side
                .iter()
                .map(|(id, direction)| format!("{id} {}", direction.name()))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Check::HeightOf {
            height_of,
            bottom,
            top,
            ..
        } => {
            let at = |value: &Option<f64>| value.map_or("–".to_string(), length);
            format!(
                "{height_of} über dem Projektnullpunkt von {} bis {}",
                at(bottom),
                at(top)
            )
        }
        Check::LayersOf {
            layers_of,
            from,
            order,
        } => format!(
            "Schichten von {layers_of} von {} her: {}",
            from.name(),
            order.join(", ")
        ),
        Check::ParametersOf {
            parameters_of,
            values,
        } => format!(
            "Werte von {}: {}",
            criteria(parameters_of),
            values
                .iter()
                .map(|(key, value)| format!("{key} = {}", value_text(value.as_ref())))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Check::RangesOf { ranges_of, ranges } => format!(
            "Werte von {}: {}",
            criteria(ranges_of),
            ranges
                .iter()
                .map(|(key, [low, high])| format!("{key} von {low} bis {high}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Check::AttributeOf {
            attribute_file,
            entry,
            values,
        } => format!(
            "{entry} in {attribute_file}: {}",
            values
                .iter()
                .map(|(key, value)| format!("{key} = {value}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Check::SavedView {
            saved_view,
            storey,
            values,
        } => format!(
            "Saved View „{saved_view}“ von {storey}: {}",
            values
                .iter()
                .map(|(key, value)| format!("{key} = {value}"))
                .collect::<Vec<_>>()
                .join(", ")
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

/// A line of the comments or messages of a run, with the tasks that have it.
#[derive(Debug, PartialEq, Serialize)]
pub struct SummaryItem {
    pub text: String,
    pub tasks: Vec<String>,
}

/// The comments of the AI on the orders of a run (#523), put together without a further
/// request: each line of their sections once, with the tasks that wrote exactly it.
#[derive(Debug, Default, Serialize)]
pub struct CommentSummary {
    pub found: Vec<SummaryItem>,
    pub missing: Vec<SummaryItem>,
    pub suggestions: Vec<SummaryItem>,
    /// The tasks whose comment has none of the sections; it stands in their result as it is.
    pub unsorted: Vec<String>,
    /// What the run reported ([`Outcome::messages`]).
    pub messages: Vec<SummaryItem>,
}

fn comment_summary(outcomes: &[Outcome]) -> CommentSummary {
    fn add(items: &mut Vec<SummaryItem>, lines: &[String], task: &str) {
        for line in lines {
            match items.iter_mut().find(|item| item.text == *line) {
                Some(item) => {
                    if !item.tasks.iter().any(|other| other == task) {
                        item.tasks.push(task.to_string());
                    }
                }
                None => items.push(SummaryItem {
                    text: line.clone(),
                    tasks: vec![task.to_string()],
                }),
            }
        }
    }
    let mut summary = CommentSummary::default();
    for outcome in outcomes {
        if let Some(sections) = &outcome.comment_sections {
            add(&mut summary.found, &sections.found, &outcome.id);
            add(&mut summary.missing, &sections.missing, &outcome.id);
            add(&mut summary.suggestions, &sections.suggestions, &outcome.id);
        } else if outcome.comment.is_some() {
            summary.unsorted.push(outcome.id.clone());
        }
        add(&mut summary.messages, &outcome.messages, &outcome.id);
    }
    summary
}

/// The sums over the results of all tasks, with the budget of the run and the summary of the
/// comments. `costUsd` is that of the orders, `spentUsd` counts the comments too, as the
/// budget does.
pub fn summary(outcomes: &[Outcome], budget: &Budget) -> Value {
    let tokens = |of: fn(&Tokens) -> u64| {
        outcomes
            .iter()
            .map(|outcome| of(&outcome.tokens))
            .sum::<u64>()
    };
    serde_json::json!({
        "tasks": outcomes.len(),
        "skipped": outcomes
            .iter()
            .filter(|outcome| outcome.status == TaskStatus::Skipped)
            .count(),
        "successes": outcomes.iter().filter(|outcome| outcome.success).count(),
        "toolCalls": outcomes.iter().map(|outcome| outcome.tool_calls.len()).sum::<usize>(),
        "tokens": {
            "input": tokens(|tokens| tokens.input),
            "output": tokens(|tokens| tokens.output),
            "cacheRead": tokens(|tokens| tokens.cache_read),
            "cacheWrite": tokens(|tokens| tokens.cache_write),
        },
        "largestRequestInput": outcomes
            .iter()
            .map(|outcome| outcome.largest_request_input)
            .max(),
        "budgetUsd": budget.limit_usd,
        "costUsd": outcomes.iter().map(|outcome| outcome.cost_usd).sum::<f64>(),
        "spentUsd": budget.spent_usd(),
        "repairAttempts": outcomes.iter().map(|outcome| outcome.repair_attempts).sum::<u32>(),
        "commentSummary": comment_summary(outcomes),
    })
}
