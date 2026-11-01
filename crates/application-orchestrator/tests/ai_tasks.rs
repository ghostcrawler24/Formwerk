//! Testaufträge der KI (#280) at Seam B (ADR 0001): the fixture `fixtures/ai-tasks/` holds a
//! project as it stands before (`project/`, the Erdgeschoss with six walls, a door and a
//! window) and the orders (`tasks.json`), each with its text, its AI Interaction Mode, the
//! expectation about the project after it and a solution: the script of an AI that does it
//! right. A task runs on a copy of the project of its own; in Approval every valid entry is
//! accepted. The result of a task says whether the expectation is met and what the order
//! took: the tool calls, tokens and AI Repair Attempts. In the variant `patch` (#289) the
//! patch prototype is on; it applies nothing, so the run applies the valid patches to its
//! copy after the order and checks the expectation there.
//!
//! The tests without network play the solutions to the scripted fake provider: each
//! expectation holds after its solution and not on the project as it stands before, so the
//! expectations themselves are right. The run against Claude (`#[ignore]`, needs network and
//! an API key) plays the same orders to the real model and writes the results as JSON below
//! `target/ai-tasks/`; see `Documentation/software-architektur/ki-inventar.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ai_provider::{
    AiError, AiMessage, AiProvider, AiRequest, AiResponse, KeyUse, ModelList, ScriptedProvider,
};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiDecision, AiEntryStatus, AiMode, AiOrder, AiOrderEnd, AiOrderStatus,
    run_ai_order,
};
use application_orchestrator::{Criterion, Orchestrator, ParameterValue};
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod support;
use support::{FakeEngine, UserDataFolder, folder_contents, orchestrator_with};

/// The orders of the fixture.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    tasks: Vec<Task>,
}

/// One order of the fixture.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Task {
    /// Short and unique, e.g. `raum-4x5`; the name of its result.
    id: String,
    /// What the user writes.
    text: String,
    mode: AiMode,
    /// What holds of the project after the order, every check of it.
    expect: Vec<Check>,
    /// The script of an AI that does the order right, for the scripted fake provider.
    solution: Value,
}

/// A check of the expectation of a task, by its fields.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Check {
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
struct Variant {
    name: &'static str,
    tools: &'static [&'static str],
    /// Whether the patch prototype of the orchestrator is on (#289).
    patch: bool,
}

/// The variants of the run (spec #279, *Testaufträge und Lauf*). `heute`: the tools as
/// after M10; `lesen`: the same and the reading tools of M3.8, `read_project_file` (#285)
/// and `describe_type` (#286); `patch`: the same as `heute` and the patch prototype
/// `propose_patch` (#289).
const VARIANTS: &[Variant] = &[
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
struct Outcome {
    id: String,
    mode: AiMode,
    /// Whether every check of the expectation is met.
    success: bool,
    checks: Vec<CheckOutcome>,
    status: AiOrderStatus,
    /// The names of the tools the AI called, in order.
    tool_calls: Vec<String>,
    tokens: Tokens,
    /// Estimated costs in USD, from the price list of the orchestrator.
    cost_usd: f64,
    /// The AI Repair Attempts of the order, from its Provenance Log.
    repair_attempts: u32,
    /// The texts of the AI.
    answer: String,
    /// Why the order ended without an answer; `None` if it answered.
    failure: Option<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
struct Tokens {
    input: u64,
    output: u64,
}

/// A check of the expectation and what the run found.
#[derive(Debug, Serialize)]
struct CheckOutcome {
    check: String,
    met: bool,
    found: String,
}

/// What a task runs with besides its order.
struct Run<'a> {
    /// The ID of the provider.
    provider_id: &'a str,
    provider: Arc<dyn AiProvider>,
    /// The API key of the account; `None` without one.
    key: Option<&'a str>,
    /// The model of the order; `None`: the provider's standard model.
    model: Option<&'a str>,
    variant: &'a Variant,
}

/// The model of the run against Claude, the same before and after M3.8 (spec #279).
const MODEL: &str = "claude-opus-5-5";

/// The environment variable with the API key of Anthropic for the run against Claude.
const KEY_VARIABLE: &str = "FORMWERK_AI_TASKS_KEY";

/// The environment variable that names the [`Variant`] of the run; without it `heute`.
const VARIANT_VARIABLE: &str = "FORMWERK_AI_VARIANT";

/// The orders of the fixture.
fn tasks() -> Vec<Task> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ai-tasks/tasks.json");
    let fixture: Fixture =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).expect("tasks.json is valid");
    fixture.tasks
}

fn heute() -> &'static Variant {
    &VARIANTS[0]
}

/// The variant `name`.
fn variant(name: &str) -> &'static Variant {
    VARIANTS
        .iter()
        .find(|variant| variant.name == name)
        .unwrap()
}

/// A provider that records the tools the AI calls, and its calls of `propose_patch` with what
/// the orchestrator answered.
struct Recording {
    inner: Arc<dyn AiProvider>,
    calls: Mutex<Vec<String>>,
    patches: Mutex<Vec<ProposedPatch>>,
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
fn run_task(task: &Task, run: &Run) -> Outcome {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.set_ai_patch_prototype(run.variant.patch);
    // The orchestrator offers only the tools of the variant and names only those in the
    // system text.
    orchestrator.set_ai_tool_limit(Some(run.variant.tools));
    let recording = Arc::new(Recording {
        inner: run.provider.clone(),
        calls: Mutex::new(Vec::new()),
        patches: Mutex::new(Vec::new()),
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
    if task.mode == AiMode::Approval {
        accept_valid_entries(&mut orchestrator);
    }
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
    Outcome {
        id: task.id.clone(),
        mode: task.mode,
        success: checks.iter().all(|check| check.met),
        checks,
        status: end.status,
        tool_calls: recording.calls.lock().unwrap().clone(),
        tokens: usage.as_ref().map_or_else(Tokens::default, |usage| Tokens {
            input: usage.input.into(),
            output: usage.output.into(),
        }),
        cost_usd: usage.map_or(0.0, |usage| usage.cost),
        repair_attempts: repair_attempts(project.path()),
        answer: answer(&end),
        failure: (end.status != AiOrderStatus::Answered).then(|| failure(&end)),
    }
}

/// Accepts every valid entry of the open AI Change Set, if there is one.
fn accept_valid_entries(orchestrator: &mut Orchestrator) {
    let Some(set) = orchestrator.ai_open_set() else {
        return;
    };
    let valid: Vec<u32> = set
        .entries
        .iter()
        .filter(|entry| entry.status == AiEntryStatus::Open)
        .map(|entry| entry.number)
        .collect();
    if !valid.is_empty() {
        orchestrator
            .decide_ai_entries(&valid, AiDecision::Accept)
            .unwrap();
    }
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
        fs::write(
            &file,
            serde_json::to_string_pretty(&json).unwrap()
                + "
",
        )
        .unwrap();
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
fn scripted(task: &Task, script: &Value) -> Outcome {
    scripted_in(task, script, heute())
}

/// `task` played by the scripted fake provider with `script` in the run's `variant`.
fn scripted_in(task: &Task, script: &Value, variant: &'static Variant) -> Outcome {
    let provider = ScriptedProvider::from_json(&script.to_string()).unwrap();
    run_task(
        task,
        &Run {
            provider_id: "fake",
            provider: Arc::new(provider),
            key: None,
            model: None,
            variant,
        },
    )
}

#[test]
fn every_expectation_holds_after_its_solution_and_not_on_the_project_before() {
    let tasks = tasks();
    assert!(tasks.len() >= 10, "about ten orders");
    let do_nothing: Value = serde_json::from_str(r#"[ { "text": "Erledigt." } ]"#).unwrap();
    for task in &tasks {
        let solved = scripted(task, &task.solution);
        assert!(solved.success, "{}: {:#?}", task.id, solved);
        let untouched = scripted(task, &do_nothing);
        assert!(!untouched.success, "{}: {:#?}", task.id, untouched);
    }
}

#[test]
fn the_result_of_a_task_counts_the_tool_calls_tokens_and_repair_attempts_of_the_ai() {
    let mut repaired = 0;
    for task in &tasks() {
        let answers = task.solution.as_array().expect("a script is a list");
        let calls: Vec<&Value> = answers
            .iter()
            .filter_map(|answer| answer["toolCalls"].as_array())
            .flatten()
            .collect();
        let tokens = |kind: &str| -> u64 {
            answers
                .iter()
                .filter_map(|answer| answer["tokens"][kind].as_u64())
                .sum()
        };
        let repairs = calls
            .iter()
            .filter(|call| call["arguments"]["replaces"].is_number())
            .count() as u32;
        repaired += repairs;

        let solved = scripted(task, &task.solution);

        let names: Vec<String> = calls
            .iter()
            .map(|call| call["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(solved.tool_calls, names, "{}", task.id);
        assert_eq!(
            solved.tokens,
            Tokens {
                input: tokens("input"),
                output: tokens("output"),
            },
            "{}",
            task.id
        );
        assert_eq!(solved.repair_attempts, repairs, "{}", task.id);
    }
    assert!(repaired > 0, "a solution has an AI Repair Attempt");
}

#[test]
fn in_the_variant_patch_the_run_goes_on_with_the_state_its_valid_patches_checked() {
    let tasks = tasks();
    let task = tasks
        .iter()
        .find(|task| task.id == "aussenwaende-30")
        .unwrap();
    // The AI patches the four outer walls to 30 cm; one more patch, on the wall locked for
    // the AI, is blocked and must not count.
    let patch = |wall: &str| {
        serde_json::json!({ "toolCalls": [{
            "name": "propose_patch",
            "arguments": {
                "path": format!("objects/{wall}/object.json"),
                "patch": [{ "op": "replace", "path": "/parameters/thickness", "value": 0.3 }],
            },
        }] })
    };
    let mut answers: Vec<Value> = ["wall-001", "wall-002", "wall-003", "wall-004", "wall-005"]
        .into_iter()
        .map(patch)
        .collect();
    answers.push(serde_json::json!({ "text": "Erledigt." }));
    let script = Value::Array(answers);

    let patched = scripted_in(task, &script, variant("patch"));
    let today = scripted(task, &script);

    assert!(patched.success, "{patched:#?}");
    assert_eq!(patched.tool_calls.len(), 5);
    assert!(
        !today.success,
        "without the prototype a patch is no tool: {today:#?}"
    );
}

#[test]
fn each_variant_offers_its_tools_and_the_system_text_names_only_those() {
    let tasks = tasks();
    let task = tasks
        .iter()
        .find(|task| task.id == "aussenwaende-hoeher")
        .unwrap();
    assert_eq!(task.mode, AiMode::Approval);
    let reading = ["overview", "read_component", "select_by_criteria"];
    let expected: [(&str, Vec<&str>); 3] = [
        ("heute", [&reading[..], &["propose_change"]].concat()),
        (
            "lesen",
            [
                &reading[..],
                &["read_project_file", "describe_type", "propose_change"],
            ]
            .concat(),
        ),
        (
            "patch",
            [&reading[..], &["propose_change", "propose_patch"]].concat(),
        ),
    ];
    let names: Vec<&str> = VARIANTS.iter().map(|variant| variant.name).collect();
    assert_eq!(names, ["heute", "lesen", "patch"]);

    for (name, tools) in expected {
        let provider =
            Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Erledigt." }]"#).unwrap());
        run_task(
            task,
            &Run {
                provider_id: "fake",
                provider: provider.clone(),
                key: None,
                model: None,
                variant: variant(name),
            },
        );

        let request = &provider.requests()[0];
        let offered: Vec<&str> = request
            .tools
            .iter()
            .map(|tool| tool.name.as_str())
            .collect();
        assert_eq!(offered, tools, "{name}");
        // The system text names a tool only where the variant offers it, so `heute` measures
        // the AI as after M10; the reading tools of M3.8 it names where they are offered.
        for tool in ["read_project_file", "describe_type", "propose_patch"] {
            if !tools.contains(&tool) {
                assert!(
                    !request.system.contains(tool),
                    "{name}: {tool} in\n{}",
                    request.system
                );
            }
        }
        for tool in ["read_project_file", "describe_type"] {
            if tools.contains(&tool) {
                assert!(request.system.contains(tool), "{name}: {tool}");
            }
        }
    }
}

/// The run of the orders against Claude (spec #279, *Testaufträge und Lauf*): not in the CI,
/// it needs network and an API key and costs tokens. It measures and asserts no success; the
/// results go as JSON to `target/ai-tasks/<variant>.json`, and their summary is entered in
/// `Documentation/software-architektur/ki-inventar.md` by hand.
#[test]
#[ignore = "Lauf gegen Claude: braucht Netz und FORMWERK_AI_TASKS_KEY, kostet Tokens"]
fn tasks_run_against_claude() {
    let key = std::env::var(KEY_VARIABLE)
        .ok()
        .filter(|key| !key.trim().is_empty())
        .unwrap_or_else(|| {
            panic!(
                "Der Lauf der Testaufträge braucht einen API-Key von Anthropic in der \
                 Umgebungsvariable {KEY_VARIABLE}; ohne ihn wird nichts gesendet."
            )
        });
    let variant = variant_from_environment();
    let claude = ai_claude::ClaudeProvider::new().expect("the HTTP client starts");
    let run = Run {
        provider_id: "claude",
        provider: Arc::new(claude),
        key: Some(&key),
        model: Some(MODEL),
        variant,
    };
    let outcomes: Vec<Outcome> = tasks()
        .iter()
        .map(|task| {
            let outcome = run_task(task, &run);
            println!(
                "{}: {} ({} Werkzeugaufrufe, {} + {} Tokens, {} Reparaturversuche)",
                outcome.id,
                if outcome.success {
                    "erreicht"
                } else {
                    "verfehlt"
                },
                outcome.tool_calls.len(),
                outcome.tokens.input,
                outcome.tokens.output,
                outcome.repair_attempts
            );
            outcome
        })
        .collect();
    let path = results_folder().join(format!("{}.json", variant.name));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let results = serde_json::json!({
        "variant": variant.name,
        "model": MODEL,
        "finishedUnixSeconds": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        "summary": summary(&outcomes),
        "tasks": outcomes,
    });
    fs::write(&path, serde_json::to_string_pretty(&results).unwrap()).unwrap();
    println!("Ergebnis: {}", path.display());
}

/// The variant `FORMWERK_AI_VARIANT` names, `heute` without it; any other name is an error
/// that lists the variants.
fn variant_from_environment() -> &'static Variant {
    let name = std::env::var(VARIANT_VARIABLE).unwrap_or_else(|_| "heute".to_string());
    VARIANTS
        .iter()
        .find(|variant| variant.name == name)
        .unwrap_or_else(|| {
            let names: Vec<&str> = VARIANTS.iter().map(|variant| variant.name).collect();
            panic!(
                "{VARIANT_VARIABLE}={name} ist keine Variante des Laufs; bekannt: {}",
                names.join(", ")
            )
        })
}

/// `target/ai-tasks/` of the build this test program belongs to: the program lies in
/// `target/<profile>/deps/`.
fn results_folder() -> PathBuf {
    let program = std::env::current_exe().unwrap();
    let target = program
        .ancestors()
        .nth(3)
        .expect("the test program lies in target/<profile>/deps");
    target.join("ai-tasks")
}

/// The sums over the results of all tasks.
fn summary(outcomes: &[Outcome]) -> Value {
    serde_json::json!({
        "tasks": outcomes.len(),
        "successes": outcomes.iter().filter(|outcome| outcome.success).count(),
        "toolCalls": outcomes.iter().map(|outcome| outcome.tool_calls.len()).sum::<usize>(),
        "tokens": {
            "input": outcomes.iter().map(|outcome| outcome.tokens.input).sum::<u64>(),
            "output": outcomes.iter().map(|outcome| outcome.tokens.output).sum::<u64>(),
        },
        "costUsd": outcomes.iter().map(|outcome| outcome.cost_usd).sum::<f64>(),
        "repairAttempts": outcomes.iter().map(|outcome| outcome.repair_attempts).sum::<u32>(),
    })
}
