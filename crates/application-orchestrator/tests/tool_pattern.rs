//! The Werkzeug-Muster (rule *Werkzeug-Muster* in `docs/plan.md`, #560) at Seam B (ADR 0001):
//! every Component Kind with a tool has bodies with named faces in the scene (ADR 0007) and is
//! described to the AI by `describe_type` with its fields and rules. The checker knows no kind
//! by name; the kinds come from the Tool Registry of the UI. The parts its module gives are
//! checked in the test of the same name of the Project Kernel.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, ScriptedProvider};
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use project_kernel::{ComponentKind, component_module, parameter_list};
use serde_json::json;

#[path = "../../../tests/support/drawn_kinds.rs"]
mod drawn_kinds;
mod support;
use drawn_kinds::{component_in_fixtures, drawn_kinds};
use support::{FakeEngine, UserDataFolder, fixture_project, geometry_of, orchestrator_with};

/// What the orchestrator gives of a component of a kind.
struct Shown {
    kind: ComponentKind,
    /// The names of the groups of faces, for each of its meshes in the 3D view.
    faces: Vec<Vec<String>>,
    /// What `describe_type` says of the kind.
    description: String,
}

/// A component of `kind` of the fixtures, in the scene of its project and described.
fn shown(kind: &ComponentKind) -> Shown {
    let (project, id) = component_in_fixtures(kind);
    let project = fixture_project(&project);
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let state = orchestrator.open_project(project.path()).unwrap();
    let store = orchestrator.mesh_store();
    let faces = state
        .all_storeys_scene
        .meshes
        .iter()
        .filter(|mesh| mesh.entity_id == id)
        .map(|mesh| {
            let geometry = geometry_of(&store, mesh);
            geometry
                .groups
                .iter()
                .map(|group| group.name.clone())
                .collect()
        })
        .collect();

    let call = json!({ "name": "describe_type", "arguments": { "name": kind.record_text() } });
    let script = json!([{ "toolCalls": [call] }, { "text": "Fertig." }]).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Was ist das?".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let description = match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results[0].content.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    };

    Shown {
        kind: kind.clone(),
        faces,
        description,
    }
}

/// What `shown` lacks of the Werkzeug-Muster, a line each with the kind and the part.
fn missing_parts(shown: &Shown) -> Vec<String> {
    let kind = shown.kind.record_text();
    let mut missing = Vec::new();
    let named =
        |names: &Vec<String>| !names.is_empty() && names.iter().all(|name| !name.trim().is_empty());
    if shown.faces.is_empty() {
        missing.push("Körper fehlt".to_string());
    } else if !shown.faces.iter().all(named) {
        missing.push("Flächennamen fehlen".to_string());
    }
    let (fields, rules) = shown
        .description
        .split_once("\n## Regeln\n")
        .unwrap_or((shown.description.as_str(), ""));
    for parameter in parameter_list(kind).unwrap_or_default() {
        let line = format!("- `{}` ", parameter.key);
        if !fields.lines().any(|field| field.starts_with(&line)) {
            missing.push(format!("Feld {} fehlt in describe_type", parameter.key));
        }
    }
    let module = component_module(&shown.kind).expect("a known kind has a module");
    if !module.rules().iter().all(|rule| rules.contains(rule)) {
        missing.push("Regeln fehlen in describe_type".to_string());
    }
    missing
        .into_iter()
        .map(|part| format!("Bauteilart {kind}: {part}"))
        .collect()
}

#[test]
fn every_kind_with_a_tool_has_named_faces_and_is_described_to_the_ai() {
    let missing: Vec<String> = drawn_kinds()
        .iter()
        .flat_map(|kind| missing_parts(&shown(kind)))
        .collect();

    assert_eq!(missing, Vec::<String>::new());
}

#[test]
fn a_kind_without_a_part_is_named_with_that_part_alone() {
    let door = || shown(&ComponentKind::Door);

    let mut without_body = door();
    without_body.faces.clear();
    assert_eq!(
        missing_parts(&without_body),
        ["Bauteilart door: Körper fehlt"]
    );

    let mut without_names = door();
    without_names.faces[0][0].clear();
    assert_eq!(
        missing_parts(&without_names),
        ["Bauteilart door: Flächennamen fehlen"]
    );

    let mut without_field = door();
    without_field.description = without_field
        .description
        .lines()
        .filter(|line| !line.starts_with("- `hingeSide` "))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(
        missing_parts(&without_field),
        ["Bauteilart door: Feld hingeSide fehlt in describe_type"]
    );

    let mut without_rules = door();
    let (fields, _) = without_rules
        .description
        .split_once("\n## Regeln\n")
        .expect("the description of the door has rules");
    without_rules.description = fields.to_string();
    assert_eq!(
        missing_parts(&without_rules),
        ["Bauteilart door: Regeln fehlen in describe_type"]
    );
}
