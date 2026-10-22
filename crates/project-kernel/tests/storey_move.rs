//! „Auf Geschoss verschieben“ and „Auf Geschoss kopieren“ (`MoveToStoreys`): 3D Objects go
//! to another Storey, or copies of them to one or more Storeys. The offset from the Base
//! Storey stays, z follows the new elevation, and a Top Storey goes up or down by as many
//! Storeys as the Base Storey.

use project_kernel::{ChangeStatus, ProjectChange, ProjectKernelError, apply_change};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// Three Storeys, 3.0 m apart.
const THREE_STOREYS: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Erdgeschoss",
      "elevation": 0.0,
      "height": 3.0
    },
    {
      "id": "storey-upper",
      "name": "Obergeschoss",
      "elevation": 3.0,
      "height": 3.0
    },
    {
      "id": "storey-roof",
      "name": "Dachgeschoss",
      "elevation": 6.0,
      "height": 3.0
    }
  ]
}
"#;

fn record_path(id: &str) -> String {
    format!("objects/{id}/object.json")
}

/// „Auf Geschoss verschieben“ of `entity_ids` to `storey`.
fn move_to(entity_ids: &[&str], storey: &str) -> ProjectChange {
    ProjectChange::MoveToStoreys {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        storeys: vec![storey.to_string()],
        copy: false,
    }
}

/// „Auf Geschoss kopieren“ of `entity_ids` to `storeys`.
fn copy_to(entity_ids: &[&str], storeys: &[&str]) -> ProjectChange {
    ProjectChange::MoveToStoreys {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        storeys: storeys.iter().map(|id| id.to_string()).collect(),
        copy: true,
    }
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

#[test]
fn moving_a_wall_to_the_upper_storey_keeps_its_offset_and_its_axis_follows_the_elevation() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 0.0, 0.1],
      [4.0, 0.0, 0.1]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "baseOffset": 0.1
  }
}
"#,
    );

    let outcome = apply_change(fixture.path(), &move_to(&["wall-001"], "storey-upper")).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    // Only the Base Storey and z change.
    assert_eq!(
        read(&fixture, &record_path("wall-001")),
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-upper"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        0.0,
        3.1
      ],
      [
        4.0,
        0.0,
        3.1
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "baseOffset": 0.1
  }
}
"#
    );
}

/// The record of a straight wall `id` on `storey` at z `z` from `start` to `end`, with
/// `references` added to `baseStorey` (e.g. connections) and `parameters` added to height
/// and thickness.
fn wall(
    id: &str,
    storey: &str,
    z: f64,
    [start, end]: [[f64; 2]; 2],
    references: serde_json::Value,
    parameters: serde_json::Value,
) -> String {
    let mut all_references = serde_json::json!({ "baseStorey": storey });
    all_references
        .as_object_mut()
        .unwrap()
        .extend(references.as_object().unwrap().clone());
    let mut all_parameters = serde_json::json!({ "height": 2.8, "thickness": 0.24 });
    all_parameters
        .as_object_mut()
        .unwrap()
        .extend(parameters.as_object().unwrap().clone());
    let record = serde_json::json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "name": "Wand",
        "layerRef": "layer-001",
        "references": all_references,
        "placement": {
            "coordinateFrame": "project",
            "axis": [[start[0], start[1], z], [end[0], end[1], z]]
        },
        "parameters": all_parameters
    });
    serde_json::to_string_pretty(&record).unwrap() + "\n"
}

fn none() -> serde_json::Value {
    serde_json::json!({})
}

/// A wall with a Top Storey instead of a height.
fn wall_up_to(id: &str, storey: &str, top_storey: &str) -> String {
    let mut record = json(&wall(
        id,
        storey,
        0.0,
        [[0.0, 0.0], [4.0, 0.0]],
        serde_json::json!({ "topStorey": top_storey }),
        none(),
    ));
    record["parameters"]
        .as_object_mut()
        .unwrap()
        .remove("height");
    serde_json::to_string_pretty(&record).unwrap() + "\n"
}

/// On the ground Storey: `wall-001` from (0,0) to (4,0) and `wall-002` from (4,0) to (4,3),
/// connected at the corner (4,0), and `wall-003` from (2,3) to (2,0), whose end butts
/// against the body of `wall-001` (T).
fn ground_plan() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        wall(
            "wall-001",
            "storey-ground",
            0.0,
            [[0.0, 0.0], [4.0, 0.0]],
            serde_json::json!({ "connections": {
                "end": [{ "wallRef": "wall-002", "end": "start" }],
                "body": [{ "wallRef": "wall-003", "end": "end" }]
            } }),
            none(),
        ),
    );
    fixture.write(
        &record_path("wall-002"),
        wall(
            "wall-002",
            "storey-ground",
            0.0,
            [[4.0, 0.0], [4.0, 3.0]],
            serde_json::json!({ "connections": {
                "start": [{ "wallRef": "wall-001", "end": "end" }]
            } }),
            none(),
        ),
    );
    fixture.write(
        &record_path("wall-003"),
        wall(
            "wall-003",
            "storey-ground",
            0.0,
            [[2.0, 3.0], [2.0, 0.0]],
            serde_json::json!({ "connections": {
                "end": [{ "wallRef": "wall-001", "end": "body" }]
            } }),
            none(),
        ),
    );
    fixture
}

#[test]
fn moving_two_connected_walls_keeps_their_corner_and_dissolves_the_tee_of_the_wall_left_behind() {
    let fixture = ground_plan();

    let outcome = apply_change(
        fixture.path(),
        &move_to(&["wall-001", "wall-002"], "storey-upper"),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    assert!(outcome.new_entity_ids().is_empty());
    let first = json(&read(&fixture, &record_path("wall-001")));
    assert_eq!(first["references"]["baseStorey"], "storey-upper");
    assert_eq!(
        first["references"]["connections"],
        serde_json::json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        first["placement"]["axis"],
        serde_json::json!([[0.0, 0.0, 3.0], [4.0, 0.0, 3.0]])
    );
    let second = json(&read(&fixture, &record_path("wall-002")));
    assert_eq!(second["references"]["baseStorey"], "storey-upper");
    assert_eq!(
        second["references"]["connections"],
        serde_json::json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    let left_behind = json(&read(&fixture, &record_path("wall-003")));
    assert_eq!(left_behind["references"]["baseStorey"], "storey-ground");
    assert_eq!(left_behind["references"].get("connections"), None);
}

#[test]
fn a_top_storey_goes_up_by_as_many_storeys_as_the_base_storey() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        wall_up_to("wall-001", "storey-ground", "storey-upper"),
    );

    let outcome = apply_change(fixture.path(), &move_to(&["wall-001"], "storey-upper")).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    let moved = json(&read(&fixture, &record_path("wall-001")));
    assert_eq!(moved["references"]["baseStorey"], "storey-upper");
    assert_eq!(moved["references"]["topStorey"], "storey-roof");
}

#[test]
fn a_top_storey_without_a_storey_to_go_to_is_an_invalid_change_with_a_clear_reason() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        wall_up_to("wall-001", "storey-ground", "storey-upper"),
    );
    let files_before = fixture.files();

    for change in [
        move_to(&["wall-001"], "storey-roof"),
        copy_to(&["wall-001"], &["storey-upper", "storey-roof"]),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();

        assert!(
            matches!(
                &error,
                ProjectKernelError::InvalidChange { reason }
                    if reason == "the Top Storey of wall-001 cannot go along: the project has no storey 1 above storey-roof"
            ),
            "{error:?}"
        );
        assert_eq!(fixture.files(), files_before);
    }
}

#[test]
fn moving_to_the_own_storey_changes_no_file() {
    let fixture = ground_plan();
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &move_to(&["wall-001", "wall-002", "wall-003"], "storey-ground"),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn copying_to_two_storeys_gives_each_its_own_copies_connected_among_themselves_like_the_originals()
{
    let fixture = ground_plan();
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &copy_to(&["wall-001", "wall-002"], &["storey-upper", "storey-roof"]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(
        outcome.new_entity_ids(),
        ["wall-004", "wall-005", "wall-006", "wall-007"]
    );
    // The originals stay as they were, the T of wall-003 included.
    let files_after = fixture.files();
    for file in &files_before {
        assert!(files_after.contains(file), "{}", file.0);
    }
    for (id, partner, storey, z) in [
        ("wall-004", "wall-005", "storey-upper", 3.0),
        ("wall-006", "wall-007", "storey-roof", 6.0),
    ] {
        let copy = json(&read(&fixture, &record_path(id)));
        assert_eq!(copy["id"], id);
        assert_eq!(copy["references"]["baseStorey"], storey);
        assert_eq!(
            copy["references"]["connections"],
            serde_json::json!({ "end": [{ "wallRef": partner, "end": "start" }] }),
            "{id}: the T of wall-003, which is not copied, does not go along"
        );
        assert_eq!(
            copy["placement"]["axis"],
            serde_json::json!([[0.0, 0.0, z], [4.0, 0.0, z]])
        );
        let partner_copy = json(&read(&fixture, &record_path(partner)));
        assert_eq!(
            partner_copy["references"]["connections"],
            serde_json::json!({ "start": [{ "wallRef": id, "end": "end" }] })
        );
    }
    assert_eq!(
        json(&read(&fixture, "id-counters.json"))["counters"]["wall"],
        7
    );
}

#[test]
fn a_copied_wall_takes_its_windows_along_into_its_own_folder() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        wall(
            "wall-001",
            "storey-ground",
            0.0,
            [[0.0, 0.0], [4.0, 0.0]],
            none(),
            none(),
        ),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );

    let outcome = apply_change(
        fixture.path(),
        &copy_to(&["wall-001", "window-001"], &["storey-upper"]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-002", "window-002"]);
    let window = json(&read(&fixture, "objects/wall-002/window-002.json"));
    assert_eq!(window["id"], "window-002");
    assert_eq!(window["references"]["hostRef"], "wall-002");
}

#[test]
fn undo_of_a_copy_restores_every_file_byte_for_byte() {
    let fixture = ground_plan();
    let files_before = fixture.files();
    let outcome = apply_change(
        fixture.path(),
        &copy_to(&["wall-001", "wall-002"], &["storey-upper"]),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    let without_counter = fixture
        .files()
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect::<Vec<_>>();
    assert_eq!(without_counter, files_before);
}

#[test]
fn what_cannot_go_to_another_storey_is_an_invalid_change_naming_the_reason() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        wall(
            "wall-001",
            "storey-ground",
            0.0,
            [[0.0, 0.0], [4.0, 0.0]],
            none(),
            none(),
        ),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    let files_before = fixture.files();

    for (change, reason) in [
        (
            move_to(&[], "storey-upper"),
            "moving to a storey needs at least one 3D Object",
        ),
        (
            move_to(&["wall-009"], "storey-upper"),
            "wall-009 is no 3D Object of the project",
        ),
        (
            move_to(&["wall-001"], "storey-cellar"),
            "there is no Storey storey-cellar",
        ),
        (
            ProjectChange::MoveToStoreys {
                entity_ids: vec!["wall-001".into()],
                storeys: vec!["storey-upper".into(), "storey-roof".into()],
                copy: false,
            },
            "moving to a storey needs exactly one storey",
        ),
        (
            copy_to(&["wall-001"], &[]),
            "copying to storeys needs at least one storey",
        ),
        (
            copy_to(&["wall-001"], &["storey-upper", "storey-upper"]),
            "storey-upper is named twice",
        ),
        (
            move_to(&["window-001"], "storey-upper"),
            "window-001 is a Subblock of wall-001 and goes to another storey only with its host",
        ),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();

        assert!(
            matches!(
                &error,
                ProjectKernelError::InvalidChange { reason: actual } if actual == reason
            ),
            "{change:?}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{change:?}");
    }
}
