//! Which command covers a field (#511) at Seam B (ADR 0001): the AI Command Registry knows it
//! from the parameter definitions and from what each command is registered for. The AI Patch
//! (#513) shows it: a patch of a field with a command is refused with the field and its
//! command, one of a field no command changes is valid.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiToolResult, ScriptedProvider};
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// A room of four walls with window-001 in wall-001 and door-001 in wall-002.
const OPENINGS: &str = "ai-example-projects/raum-mit-oeffnungen";
/// The same room with slab-001 and without openings.
const SLAB: &str = "ai-example-projects/raum-mit-decke";
/// freeform-001 standing alone beside wall-001 with window-001.
const FREEFORM: &str = "ai-example-projects/freiform-und-fenster";
/// generic-chair-001, an Objekt standing alone.
const OBJECT: &str = "valid-generic-object-asset-reference";
/// part-001, the promoted frame of window-001 in wall-001.
const PART: &str = "valid-part";

/// What the AI gets for the patch `operations` on the file `path` of the project `fixture`.
fn patched(fixture: &str, path: &str, operations: Value) -> AiToolResult {
    let script = json!([
        { "toolCalls": [{
            "name": "propose_patch",
            "arguments": { "path": path, "patch": operations },
        }] },
        { "text": "Geprüft." },
    ]);
    let provider = Arc::new(ScriptedProvider::from_json(&script.to_string()).unwrap());
    let user_data = UserDataFolder::new();
    let project = support::fixture_project(fixture);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Ändere das Feld.".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results[0].clone(),
        other => panic!("the last message should hold the tool result, is {other:?}"),
    }
}

/// Asserts that the field at `pointer` of the file `path`, set to `value`, has the command
/// `command`, which the answer names with the field or one below it, or none. An element of a
/// list is replaced, `add` would insert another.
fn assert_command(fixture: &str, path: &str, pointer: &str, value: Value, command: Option<&str>) {
    let in_list = pointer.ends_with(|end: char| end.is_ascii_digit());
    let operation = if in_list { "replace" } else { "add" };
    let answer = patched(
        fixture,
        path,
        json!([{ "op": operation, "path": pointer, "value": value }]),
    );
    match command {
        Some(command) => {
            assert!(answer.is_error, "{path} {pointer}: {}", answer.content);
            let named = answer
                .content
                .split_once("änderst du mit propose_change: ")
                .and_then(|(_, named)| named.split_once(". Du darfst"))
                .unwrap_or_else(|| panic!("{path} {pointer}: {}", answer.content))
                .0;
            assert!(
                named.starts_with(pointer) && named.contains(&format!(" ({command})")),
                "{path} {pointer}: {named}"
            );
            // No other command and no other reason.
            assert_eq!(
                named.matches('(').count(),
                named.matches(&format!("({command})")).count(),
                "{named}"
            );
        }
        None => assert!(!answer.is_error, "{path} {pointer}: {}", answer.content),
    }
}

#[test]
fn parameters_description_and_axis_of_a_wall_have_a_command_and_its_name_has_none() {
    let wall = "objects/wall-001/object.json";
    let parameters = Some("changeObjectParameters");
    assert_command(OPENINGS, wall, "/parameters/height", json!(3.1), parameters);
    assert_command(OPENINGS, wall, "/description", json!("Süden"), parameters);
    let start = json!([0.5, 0.0, 0.0]);
    assert_command(
        OPENINGS,
        wall,
        "/placement/axis/0",
        start,
        Some("moveCorner"),
    );
    assert_command(OPENINGS, wall, "/name", json!("Südwand"), None);
}

#[test]
fn the_name_of_a_layer_and_of_the_project_have_no_command() {
    assert_command(
        OPENINGS,
        "cad/layers.json",
        "/entries/0/name",
        json!("Mauer"),
        None,
    );
    assert_command(OPENINGS, "project.json", "/name", json!("Haus"), None);
}

#[test]
fn nested_values_of_window_and_door_have_a_command_and_their_place_in_the_wall_another() {
    let window = "objects/wall-001/window-001.json";
    let door = "objects/wall-002/door-001.json";
    let parameters = Some("changeObjectParameters");
    assert_command(
        OPENINGS,
        window,
        "/parameters/frame/depth",
        json!(0.09),
        parameters,
    );
    // The whole object with the depth in it.
    let frame = json!({ "depth": 0.09 });
    assert_command(OPENINGS, window, "/parameters/frame", frame, parameters);
    assert_command(
        OPENINGS,
        door,
        "/parameters/hingeSide",
        json!("right"),
        parameters,
    );
    let centre = "/parameters/opening/centerDistanceAlongHost";
    assert_command(OPENINGS, window, centre, json!(2.1), Some("moveOpenings"));
    assert_command(OPENINGS, door, "/name", json!("Haustür"), None);
}

/// A window or door goes into another wall, a Freiform or an Objekt into any component (#649).
#[test]
fn the_host_of_an_opening_has_another_command_than_that_of_a_freeform_or_an_object() {
    let host = "/references/hostRef";
    let rehost = Some("rehostOpening");
    let window = "objects/wall-001/window-001.json";
    assert_command(OPENINGS, window, host, json!("wall-004"), rehost);
    let door = "objects/wall-002/door-001.json";
    assert_command(OPENINGS, door, host, json!("wall-004"), rehost);
    let into_block = Some("moveIntoBlock");
    let freeform = "objects/freeform-001/object.json";
    assert_command(FREEFORM, freeform, host, json!("wall-001"), into_block);
    let object = "objects/generic-chair-001/object.json";
    assert_command(OBJECT, object, host, json!("wall-001"), into_block);
}

/// The values of a promoted detail (#650) have the command they had in its window, from either
/// of the two; which detail it is changes only by taking it back.
#[test]
fn values_of_a_promoted_detail_have_the_command_for_parameters_at_the_part_and_at_its_window() {
    let part = "objects/wall-001/part-001.json";
    let parameters = Some("changeObjectParameters");
    assert_command(
        PART,
        part,
        "/parameters/frame/width",
        json!(0.08),
        parameters,
    );
    let window = "objects/wall-001/window-001.json";
    let frame = json!({ "width": 0.08 });
    assert_command(PART, window, "/parameters/frame", frame, parameters);
    assert_command(
        PART,
        part,
        "/parameters/part",
        json!("glazing"),
        Some("demotePart"),
    );
    assert_command(PART, part, "/name", json!("Rahmen Süd"), None);

    let position = json!([{ "op": "replace", "path": "/parameters/hostPosition", "value": 0 }]);
    let answer = patched(PART, part, position);
    assert!(answer.is_error);
    assert!(
        answer
            .content
            .contains("Die Stelle des Details im Host führt Formwerk nach"),
        "{}",
        answer.content
    );
}

#[test]
fn values_of_a_window_type_have_the_command_for_types() {
    let types = "cad/window-types.json";
    let command = Some("changeOpeningTypes");
    assert_command(OPENINGS, types, "/entries/0/name", json!("Norm"), command);
    assert_command(
        OPENINGS,
        types,
        "/entries/0/values/frame/depth",
        json!(0.09),
        command,
    );
}

#[test]
fn thickness_outline_and_slopes_of_a_slab_have_each_their_command() {
    let slab = "objects/slab-001/object.json";
    assert_command(
        SLAB,
        slab,
        "/parameters/thickness",
        json!(0.25),
        Some("changeObjectParameters"),
    );
    assert_command(
        SLAB,
        slab,
        "/placement/outline/0/point/0",
        json!(0.2),
        Some("editSlabOutline"),
    );
    let slope = json!([{ "start": [4.0, 3.0], "direction": [1.0, 0.0], "slope": 0.02 }]);
    assert_command(
        SLAB,
        slab,
        "/parameters/slopes",
        slope,
        Some("editSlabSlope"),
    );
}

#[test]
fn the_width_and_the_walking_line_of_a_stair_have_each_their_command() {
    let stair = "objects/stair-001/object.json";
    assert_command(
        "valid-stair",
        stair,
        "/parameters/width",
        json!(1.2),
        Some("changeObjectParameters"),
    );
    assert_command(
        "valid-stair",
        stair,
        "/placement/walkingLine/1",
        json!([5.6, 2.0]),
        Some("editWalkingLine"),
    );
}

#[test]
fn the_fields_of_a_storey_have_the_command_for_storeys() {
    let command = Some("changeStoreys");
    assert_command(
        OPENINGS,
        "storeys.json",
        "/storeys/0/name",
        json!("EG"),
        command,
    );
    assert_command(
        OPENINGS,
        "storeys.json",
        "/storeys/0/height",
        json!(3.0),
        command,
    );
}

/// A patch of several operations names each changed field with a command once; `test` changes
/// none, and a field without a command is not named.
#[test]
fn a_patch_names_each_changed_field_that_has_a_command() {
    let answer = patched(
        OPENINGS,
        "objects/wall-001/object.json",
        json!([
            { "op": "test", "path": "/type", "value": "wall" },
            { "op": "test", "path": "/parameters/thickness", "value": 0.24 },
            { "op": "add", "path": "/name", "value": "Südwand" },
            { "op": "add", "path": "/parameters/height", "value": 3.0 },
            { "op": "add", "path": "/parameters/height", "value": 3.1 },
            { "op": "add", "path": "/description", "value": "Süden" },
        ]),
    );
    assert!(answer.is_error);
    assert!(
        answer.content.contains(
            "propose_change: /description (changeObjectParameters), \
             /parameters/height (changeObjectParameters). Du"
        ),
        "{}",
        answer.content
    );
}
