//! Full Access Mode mit AI Repair Attempt (#222) at Seam B (ADR 0001): the AI proposes
//! changes with the tool `propose_change` to a scripted fake provider's script
//! ([`ScriptedProvider`]); the orchestrator checks each entry with the Herkunft KI, gives an
//! invalid one back to the AI exactly once, and applies the valid ones in order as one Undo
//! Step „KI: <Auftrag gekürzt>“. The chat gets a summary of the AI Change Set.

use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use ai_provider::{AiError, AiMessage, AiProvider, AiRequest, AiResponse, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiEntryChange, AiEntryStatus, AiMode, AiOrder, AiOrderEnd, AiOrderStatus,
    AiSetEntry, run_ai_order,
};
use application_orchestrator::{AiAccess, ChangeOperation, ChangeStatus, Orchestrator};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// The fixture `fixture` open in a new orchestrator that has `provider` as its only AI
/// provider.
fn open_with(
    user_data: &UserDataFolder,
    fixture: &str,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project(fixture);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn scripted(script: &str) -> Arc<ScriptedProvider> {
    Arc::new(ScriptedProvider::from_json(script).unwrap())
}

fn full_access(text: &str) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode: AiMode::FullAccess,
        provider: None,
        model: None,
    }
}

fn run(orchestrator: &Mutex<Orchestrator>, order: &AiOrder) -> AiOrderEnd {
    run_ai_order(orchestrator, order, &AiCancel::new())
}

/// The IDs of the components in the folder `project`, by their records
/// `objects/<id>/object.json`.
fn objects(project: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(project.join("objects"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|folder| folder.join("object.json").is_file())
        .map(|folder| folder.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The tool call „Änderung vorschlagen“ of a straight wall from `start` to `end` on the
/// Storey „Ground Storey“, 2.8 m high and `thickness` thick, as JSON for the script.
fn propose_wall(start: [f64; 2], end: [f64; 2], thickness: f64) -> String {
    format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "createWall", "baseStorey": "storey-ground",
            "start": [{}, {}], "end": [{}, {}],
            "parameters": [
                {{ "key": "height", "value": 2.8 }},
                {{ "key": "thickness", "value": {thickness} }}
            ]
        }} }} }}"#,
        start[0], start[1], end[0], end[1]
    )
}

/// The tool call `call` of „Änderung vorschlagen“ as the AI Repair Attempt of entry `number`.
fn replacing(number: u32, call: &str) -> String {
    call.replacen(
        r#""arguments": {"#,
        &format!(r#""arguments": {{ "replaces": {number},"#),
        1,
    )
}

/// The AI Change Set the summary in `end` shows: the entries of its line
/// [`AiChatLine::ChangeSet`], which there is exactly one of.
fn summary(end: &AiOrderEnd) -> Vec<AiSetEntry> {
    let sets: Vec<&Vec<AiSetEntry>> = end
        .lines
        .iter()
        .filter_map(|line| match line {
            AiChatLine::ChangeSet { entries } => Some(entries),
            _ => None,
        })
        .collect();
    assert_eq!(
        sets.len(),
        1,
        "one summary of the AI Change Set: {:?}",
        end.lines
    );
    sets[0].clone()
}

/// The text the provider got as the results of the tools it called, in `request`.
fn tool_results(request: &AiRequest) -> String {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| result.content.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

fn created_wall(id: &str) -> AiEntryChange {
    AiEntryChange {
        entity_id: id.to_string(),
        label: format!("Wand {id}"),
        operation: ChangeOperation::Created,
        component: None,
        parameters: Vec::new(),
    }
}

#[test]
fn two_proposed_walls_are_created_and_one_undo_takes_both_back() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&format!(
        r#"[
            {{ "toolCalls": [{}, {}] }},
            {{ "text": "Zwei Wände angelegt." }}
        ]"#,
        propose_wall([0.0, 5.0], [4.0, 5.0], 0.24),
        propose_wall([0.0, 8.0], [4.0, 8.0], 0.24),
    ));
    let (orchestrator, project) =
        open_with(&user_data, "valid-wall-hosted-opening", provider.clone());

    let end = run(&orchestrator, &full_access("Lege zwei Wände an"));

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    assert!(end.changed);
    assert_eq!(
        objects(project.path()),
        ["wall-001", "wall-002", "wall-003"]
    );
    assert_eq!(
        summary(&end),
        [
            AiSetEntry {
                title: "Wand anlegen".to_string(),
                status: AiEntryStatus::Accepted,
                changes: vec![created_wall("wall-002")],
                warnings: Vec::new(),
                message: None,
                patch: None,
            },
            AiSetEntry {
                title: "Wand anlegen".to_string(),
                status: AiEntryStatus::Accepted,
                changes: vec![created_wall("wall-003")],
                warnings: Vec::new(),
                message: None,
                patch: None,
            },
        ]
    );
    let offered: Vec<String> = provider.requests()[0]
        .tools
        .iter()
        .map(|tool| tool.name.clone())
        .collect();
    assert!(
        offered.contains(&"propose_change".to_string()),
        "{offered:?}"
    );

    let mut orchestrator = orchestrator.into_inner().unwrap();
    let state = orchestrator.project_state().unwrap();
    assert_eq!(state.undo.as_deref(), Some("KI: Lege zwei Wände an"));
    assert_eq!(state.undo_steps, ["KI: Lege zwei Wände an"]);
    let undone = orchestrator.undo().unwrap();
    assert_eq!(
        undone.status,
        ChangeStatus::Accepted,
        "{:?}",
        undone.message
    );
    assert_eq!(objects(project.path()), ["wall-001"]);
    let redone = orchestrator.redo().unwrap();
    assert_eq!(
        redone.status,
        ChangeStatus::Accepted,
        "{:?}",
        redone.message
    );
    assert_eq!(
        objects(project.path()),
        ["wall-001", "wall-002", "wall-003"]
    );
}

#[test]
fn an_invalid_entry_goes_back_to_the_ai_once_and_its_valid_replacement_is_applied() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&format!(
        r#"[
            {{ "toolCalls": [{}, {}] }},
            {{ "toolCalls": [{}] }},
            {{ "text": "Zwei Wände angelegt." }}
        ]"#,
        propose_wall([0.0, 5.0], [4.0, 5.0], 0.0),
        propose_wall([0.0, 8.0], [4.0, 8.0], 0.24),
        replacing(1, &propose_wall([0.0, 5.0], [4.0, 5.0], 0.24)),
    ));
    let (orchestrator, project) =
        open_with(&user_data, "valid-wall-hosted-opening", provider.clone());

    let end = run(&orchestrator, &full_access("Lege zwei Wände an"));

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    let report = tool_results(&requests[1]);
    assert!(report.contains("Eintrag 1 ist ungültig"), "{report}");
    assert!(
        report.contains("thickness"),
        "the kernel's message: {report}"
    );
    assert!(report.contains("Eintrag 2 gültig"), "{report}");
    let replaced = tool_results(&requests[2]);
    assert!(replaced.contains("Eintrag 1 gültig"), "{replaced}");
    // The set is checked in order again, so the replacement gets the first new ID.
    assert_eq!(
        summary(&end)
            .iter()
            .map(|entry| (entry.status, entry.changes.clone()))
            .collect::<Vec<_>>(),
        [
            (AiEntryStatus::Accepted, vec![created_wall("wall-002")]),
            (AiEntryStatus::Accepted, vec![created_wall("wall-003")]),
        ]
    );
    assert_eq!(
        objects(project.path()),
        ["wall-001", "wall-002", "wall-003"]
    );
}

#[test]
fn an_entry_invalid_also_after_its_repair_is_blocked_and_the_valid_ones_still_apply() {
    let user_data = UserDataFolder::new();
    let replacement = replacing(1, &propose_wall([0.0, 5.0], [4.0, 5.0], 0.0));
    let provider = scripted(&format!(
        r#"[
            {{ "toolCalls": [{}, {}] }},
            {{ "toolCalls": [{replacement}] }},
            {{ "toolCalls": [{replacement}] }},
            {{ "text": "Eine Wand ging nicht." }}
        ]"#,
        propose_wall([0.0, 5.0], [4.0, 5.0], 0.0),
        propose_wall([0.0, 8.0], [4.0, 8.0], 0.24),
    ));
    let (orchestrator, project) =
        open_with(&user_data, "valid-wall-hosted-opening", provider.clone());

    let end = run(&orchestrator, &full_access("Lege zwei Wände an"));

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    let blocked = tool_results(&requests[2]);
    assert!(blocked.contains("bleibt blockiert"), "{blocked}");
    let refused = tool_results(&requests[3]);
    assert!(refused.contains("kann nicht ersetzt werden"), "{refused}");
    let entries = summary(&end);
    assert_eq!(entries[0].status, AiEntryStatus::Blocked);
    assert!(entries[0].changes.is_empty());
    assert!(
        entries[0]
            .message
            .as_deref()
            .is_some_and(|message| message.contains("thickness")),
        "the kernel's message: {:?}",
        entries[0].message
    );
    assert_eq!(entries[1].status, AiEntryStatus::Accepted);
    assert_eq!(entries[1].changes, [created_wall("wall-002")]);
    assert_eq!(objects(project.path()), ["wall-001", "wall-002"]);
}

#[test]
fn a_warning_gets_no_repair_and_stands_in_the_summary() {
    let user_data = UserDataFolder::new();
    let provider = scripted(
        r#"[
            { "toolCalls": [{ "name": "propose_change", "arguments": { "change": {
                "type": "deleteObjects", "entityIds": ["wall-001"]
            } } }] },
            { "text": "Die Wand ist gelöscht." }
        ]"#,
    );
    let (orchestrator, project) =
        open_with(&user_data, "valid-view-documentation", provider.clone());

    let end = run(&orchestrator, &full_access("Lösche die Wand"));

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    // The result of the proposal, then the answer: no request for a repair.
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let result = tool_results(&requests[1]);
    assert!(result.contains("Eintrag 1 gültig"), "{result}");
    assert!(result.contains("nicht reparieren"), "{result}");
    let entries = summary(&end);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].status, AiEntryStatus::Accepted);
    assert!(
        entries[0]
            .changes
            .iter()
            .any(|change| change.entity_id == "wall-001"
                && change.operation == ChangeOperation::Deleted),
        "{:?}",
        entries[0].changes
    );
    assert!(
        entries[0]
            .warnings
            .iter()
            .any(|warning| warning.contains("annotation-wall-dimension")),
        "{:?}",
        entries[0].warnings
    );
    assert!(objects(project.path()).is_empty());
}

#[test]
fn a_wall_locked_for_the_ai_stays_unchanged_and_its_entry_is_blocked_without_a_repair() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&format!(
        r#"[
            {{ "toolCalls": [
                {{ "name": "propose_change", "arguments": {{ "change": {{
                    "type": "moveObjects", "entityIds": ["wall-001"], "offset": [1, 0]
                }} }} }},
                {}
            ] }},
            {{ "text": "Die Wand ist gesperrt." }}
        ]"#,
        propose_wall([0.0, 5.0], [4.0, 5.0], 0.24),
    ));
    let (orchestrator, project) =
        open_with(&user_data, "valid-wall-hosted-opening", provider.clone());
    orchestrator
        .lock()
        .unwrap()
        .change_ai_access(&["wall-001".to_string()], AiAccess::Locked)
        .unwrap();
    let wall = project.path().join("objects/wall-001/object.json");
    let locked = std::fs::read_to_string(&wall).unwrap();

    let end = run(
        &orchestrator,
        &full_access("Verschiebe die Wand und lege eine an"),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    // Without the locked wall nothing is left of the entry: the result offers no replacement.
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let result = tool_results(&requests[1]);
    assert!(result.contains("für die KI gesperrt"), "{result}");
    assert!(!result.contains("replaces"), "{result}");
    let entries = summary(&end);
    assert_eq!(entries[0].status, AiEntryStatus::Blocked);
    assert_eq!(
        entries[0].message.as_deref(),
        Some("Die Wand wall-001 ist für die KI gesperrt")
    );
    assert_eq!(entries[1].status, AiEntryStatus::Accepted);
    assert_eq!(std::fs::read_to_string(&wall).unwrap(), locked);
    assert_eq!(objects(project.path()), ["wall-001", "wall-002"]);
}

/// A provider that plays a script but waits before each answer until the test releases it,
/// and says when it is reached: the test changes the project meanwhile.
struct HeldProvider {
    script: ScriptedProvider,
    reached: Mutex<mpsc::Sender<()>>,
    release: Mutex<mpsc::Receiver<()>>,
}

impl AiProvider for HeldProvider {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        self.reached.lock().unwrap().send(()).unwrap();
        self.release.lock().unwrap().recv().unwrap();
        self.script.send(request)
    }
}

#[test]
fn an_order_whose_project_is_closed_and_another_opened_changes_neither_of_them() {
    let user_data = UserDataFolder::new();
    let (reached, reached_receiver) = mpsc::channel();
    let (release, release_receiver) = mpsc::channel();
    let provider = Arc::new(HeldProvider {
        script: ScriptedProvider::from_json(&format!(
            r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Fertig." }} ]"#,
            propose_wall([0.0, 5.0], [4.0, 5.0], 0.24),
        ))
        .unwrap(),
        reached: Mutex::new(reached),
        release: Mutex::new(release_receiver),
    });
    let (orchestrator, first) = open_with(&user_data, "valid-wall-hosted-opening", provider);
    let second = support::fixture_project("valid-wall-hosted-opening");
    let second_before = objects(second.path());

    let end = thread::scope(|scope| {
        let running = scope.spawn(|| run(&orchestrator, &full_access("Lege eine Wand an")));
        reached_receiver.recv().unwrap();
        // The first round proposes the wall on the first project.
        release.send(()).unwrap();
        reached_receiver.recv().unwrap();
        {
            let mut orchestrator = orchestrator.lock().unwrap();
            orchestrator.close_project();
            orchestrator.open_project(second.path()).unwrap();
        }
        release.send(()).unwrap();
        running.join().unwrap()
    });

    assert_eq!(end.status, AiOrderStatus::Cancelled, "{:?}", end.lines);
    assert!(!end.changed);
    assert_eq!(
        end.lines.last(),
        Some(&AiChatLine::System {
            ok: false,
            text: "Das Projekt wurde gewechselt – Auftrag verworfen".to_string(),
        })
    );
    assert_eq!(objects(second.path()), second_before);
    assert!(!second.path().join("provenance/ai").exists());
    assert_eq!(objects(first.path()), ["wall-001"]);
    assert!(!first.path().join("provenance/ai").exists());
    let state = orchestrator.lock().unwrap().project_state().unwrap();
    assert_eq!(state.undo_steps, Vec::<String>::new());
    assert_eq!(orchestrator.lock().unwrap().ai_open_set(), None);
}

#[test]
fn a_transformation_without_copies_is_the_entry_transformieren_and_with_copies_kopieren() {
    let user_data = UserDataFolder::new();
    let rotation = |copies: u32| {
        format!(
            r#"{{ "name": "propose_change", "arguments": {{ "change": {{
                "type": "transformObjects", "entityIds": ["wall-001"],
                "transformation": {{ "kind": "rotate", "centre": [0, 0], "angle": 90 }},
                "copies": {copies}
            }} }} }}"#
        )
    };
    let provider = scripted(&format!(
        r#"[ {{ "toolCalls": [{}, {}] }}, {{ "text": "Gedreht und kopiert." }} ]"#,
        rotation(0),
        rotation(1),
    ));
    let (orchestrator, _project) =
        open_with(&user_data, "valid-wall-hosted-opening", provider.clone());

    let end = run(
        &orchestrator,
        &full_access("Drehe die Wand und kopiere sie"),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let result = tool_results(&provider.requests()[1]);
    assert!(
        result.contains("Eintrag 1 gültig: Transformieren"),
        "{result}"
    );
    assert!(result.contains("Eintrag 2 gültig: Kopieren"), "{result}");
    let titles: Vec<String> = summary(&end).into_iter().map(|entry| entry.title).collect();
    assert_eq!(titles, ["Transformieren", "Kopieren"]);
}
