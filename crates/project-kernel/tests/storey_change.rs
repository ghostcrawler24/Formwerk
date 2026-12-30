//! „Geschosse ändern“ (`ChangeStoreys`): the complete new list of Storeys. New Storeys get
//! IDs `storey-NNN`, missing ones are deleted, `storeys.json` is written by ascending
//! elevation, and the walls of a Storey with a new elevation follow it.

use std::fs;
use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, ChangedRecord, ProjectChange, ProjectKernelError, StoreyEntry,
    ValidationSeverity, apply_change, load_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `storeys.json` of the fixture `valid-two-storeys` with the Storey heights, and with
/// fields the kernel does not know: `finish` of `storey-upper` and `comment` of the
/// collection.
const TWO_STOREYS: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Ground Storey",
      "elevation": 0.0,
      "height": 3.0
    },
    {
      "id": "storey-upper",
      "name": "Upper Storey",
      "finish": "screed",
      "elevation": 3.0,
      "height": 3.0
    }
  ],
  "comment": "added by hand"
}
"#;

/// A copy of the fixture `valid-two-storeys`: `storey-ground` at 0.0 with `wall-001` and
/// `wall-003`, `storey-upper` at 3.0 with `wall-002`; `storeys.json` is [`TWO_STOREYS`].
fn two_storeys() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for (path, text) in [
        (
            "project.json",
            include_str!("../../../fixtures/valid-two-storeys/project.json"),
        ),
        (
            "objects/wall-001/object.json",
            include_str!("../../../fixtures/valid-two-storeys/objects/wall-001/object.json"),
        ),
        (
            "objects/wall-002/object.json",
            include_str!("../../../fixtures/valid-two-storeys/objects/wall-002/object.json"),
        ),
        (
            "objects/wall-003/object.json",
            include_str!("../../../fixtures/valid-two-storeys/objects/wall-003/object.json"),
        ),
        ("storeys.json", TWO_STOREYS),
    ] {
        fixture.write(path, text);
    }
    fixture
}

/// An entry of the new list: an existing Storey with its ID, a new one with `None`.
fn storey(id: Option<&str>, name: &str, elevation: f64, height: f64) -> StoreyEntry {
    StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height,
    }
}

#[test]
fn a_storey_inserted_between_two_gets_storey_001_the_upper_one_moves_up_and_its_wall_follows() {
    let fixture = two_storeys();
    let files_before = fixture.files();
    // Listed out of order: the kernel sorts by elevation.
    let change = ProjectChange::ChangeStoreys(vec![
        storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0),
        storey(Some("storey-upper"), "Upper Storey", 6.0, 3.0),
        storey(None, "Neues Geschoss", 3.0, 3.0),
    ]);

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(outcome.new_entity_ids(), ["storey-001"]);
    // The project is from before the floor plan Views (#577), so only the new Storey has one.
    let mut expected = files_before
        .into_iter()
        .filter(|(path, _)| path != "storeys.json" && path != "objects/wall-002/object.json")
        .collect::<Vec<_>>();
    expected.extend([
        (
            "storeys.json".to_string(),
            r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Ground Storey",
      "elevation": 0.0,
      "height": 3.0
    },
    {
      "id": "storey-001",
      "name": "Neues Geschoss",
      "elevation": 3.0,
      "height": 3.0
    },
    {
      "id": "storey-upper",
      "name": "Upper Storey",
      "finish": "screed",
      "elevation": 6.0,
      "height": 3.0
    }
  ],
  "comment": "added by hand"
}
"#
            .to_string(),
        ),
        (
            "objects/wall-002/object.json".to_string(),
            r#"{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Upper Wall South",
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
        6.0
      ],
      [
        4.0,
        0.0,
        6.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
"#
            .to_string(),
        ),
        (
            "id-counters.json".to_string(),
            r#"{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "storey": 1,
    "view": 1
  }
}
"#
            .to_string(),
        ),
        (
            "views/view-001/view.json".to_string(),
            r#"{
  "id": "view-001",
  "recordSchemaVersion": 1,
  "type": "view",
  "viewType": "floorPlan",
  "name": "Neues Geschoss",
  "storeyRef": "storey-001"
}
"#
            .to_string(),
        ),
    ]);
    expected.sort();
    assert_eq!(
        fixture.files(),
        expected,
        "wall-001 and wall-003 on storey-ground stay as they are"
    );
}

#[test]
fn several_new_storeys_get_their_ids_in_the_order_of_the_list() {
    let fixture = two_storeys();
    let change = ProjectChange::ChangeStoreys(vec![
        storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0),
        storey(None, "Dachgeschoss", 6.0, 3.0),
        storey(None, "Untergeschoss", -3.0, 3.0),
        storey(Some("storey-upper"), "Upper Storey", 3.0, 3.0),
    ]);

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["storey-001", "storey-002"]);
    let project = load_project(fixture.path()).unwrap();
    let storeys = project
        .storeys()
        .iter()
        .map(|storey| (storey.id(), storey.name(), storey.elevation()))
        .collect::<Vec<_>>();
    assert_eq!(
        storeys,
        [
            ("storey-002", "Untergeschoss", -3.0),
            ("storey-ground", "Ground Storey", 0.0),
            ("storey-upper", "Upper Storey", 3.0),
            ("storey-001", "Dachgeschoss", 6.0),
        ]
    );
}

#[test]
fn renaming_a_storey_changes_only_its_name() {
    let fixture = two_storeys();
    let change = ProjectChange::ChangeStoreys(vec![
        storey(Some("storey-ground"), "Erdgeschoss", 0.0, 3.0),
        storey(Some("storey-upper"), "Upper Storey", 3.0, 3.0),
    ]);

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(changed_paths(&outcome), [Path::new("storeys.json")]);
    assert_eq!(
        fs::read_to_string(fixture.path().join("storeys.json")).unwrap(),
        TWO_STOREYS.replace("Ground Storey", "Erdgeschoss")
    );
}

#[test]
fn a_list_without_a_difference_is_accepted_and_changes_no_file() {
    let fixture = two_storeys();
    let files_before = fixture.files();
    let change = ProjectChange::ChangeStoreys(vec![
        storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0),
        storey(Some("storey-upper"), "Upper Storey", 3.0, 3.0),
    ]);

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn a_new_elevation_moves_the_walls_of_that_storey_by_the_difference_rounded_to_1e_9_m() {
    let fixture = two_storeys();
    // From 3.0 to 0.3: unrounded, z would be 3.0 + (0.3 - 3.0) = 0.2999999999999998.
    let change = ProjectChange::ChangeStoreys(vec![
        storey(Some("storey-ground"), "Ground Storey", 0.0, 0.3),
        storey(Some("storey-upper"), "Upper Storey", 0.3, 3.0),
    ]);

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        changed_paths(&outcome),
        [
            Path::new("storeys.json"),
            Path::new("objects/wall-002/object.json")
        ],
        "the walls on storey-ground stay"
    );
    let wall = fs::read_to_string(fixture.path().join("objects/wall-002/object.json")).unwrap();
    assert_eq!(wall.matches("        0.3\n").count(), 2, "{wall}");
}

#[test]
fn an_unknown_storey_id_is_an_invalid_change_naming_it_and_nothing_is_written() {
    let fixture = two_storeys();
    let files_before = fixture.files();
    let change = ProjectChange::ChangeStoreys(vec![
        storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0),
        storey(Some("storey-attic"), "Attic", 3.0, 3.0),
    ]);

    let error = apply_change(fixture.path(), &change).unwrap_err();

    assert!(
        matches!(&error, ProjectKernelError::InvalidChange { reason } if reason.contains("storey-attic")),
        "{error:?}"
    );
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn deleting_a_storey_with_a_wall_is_blocked_and_changes_no_file() {
    let fixture = two_storeys();
    let files_before = fixture.files();
    let change = ProjectChange::ChangeStoreys(vec![storey(
        Some("storey-ground"),
        "Ground Storey",
        0.0,
        3.0,
    )]);

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let errors = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect::<Vec<_>>();
    assert_eq!(
        errors,
        ["baseStorey references missing Storey storey-upper"]
    );
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn deleting_an_empty_storey_removes_it_and_its_id_is_never_given_out_again() {
    let fixture = two_storeys();
    let ground = storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0);
    let upper = storey(Some("storey-upper"), "Upper Storey", 3.0, 3.0);
    let added = apply_change(
        fixture.path(),
        &ProjectChange::ChangeStoreys(vec![
            ground.clone(),
            upper.clone(),
            storey(None, "Dachgeschoss", 6.0, 3.0),
        ]),
    )
    .unwrap();
    assert_eq!(added.new_entity_ids(), ["storey-001"]);

    let deleted = apply_change(
        fixture.path(),
        &ProjectChange::ChangeStoreys(vec![ground.clone(), upper.clone()]),
    )
    .unwrap();

    assert_eq!(deleted.status(), ChangeStatus::Accepted);
    assert_eq!(
        fs::read_to_string(fixture.path().join("storeys.json")).unwrap(),
        TWO_STOREYS,
        "storey-001 is gone"
    );

    let added_again = apply_change(
        fixture.path(),
        &ProjectChange::ChangeStoreys(vec![ground, upper, storey(None, "Dachgeschoss", 6.0, 3.0)]),
    )
    .unwrap();

    assert_eq!(added_again.new_entity_ids(), ["storey-002"]);
}

#[test]
fn deleting_a_storey_above_its_counter_raises_the_counter_so_its_id_never_comes_back() {
    // storey-001 written by hand, without id-counters.json, as in a project from M1.
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Ground Storey",
      "elevation": 0.0
    },
    {
      "id": "storey-001",
      "name": "Obergeschoss",
      "elevation": 3.0
    }
  ]
}
"#,
    );
    let ground = storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0);

    let deleted = apply_change(
        fixture.path(),
        &ProjectChange::ChangeStoreys(vec![ground.clone()]),
    )
    .unwrap();

    assert_eq!(deleted.status(), ChangeStatus::Accepted);
    assert_eq!(
        changed_paths(&deleted),
        [Path::new("storeys.json"), Path::new("id-counters.json")]
    );
    assert_eq!(
        fs::read_to_string(fixture.path().join("id-counters.json")).unwrap(),
        r#"{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "storey": 1
  }
}
"#
    );
    let added = apply_change(
        fixture.path(),
        &ProjectChange::ChangeStoreys(vec![ground, storey(None, "Obergeschoss", 3.0, 3.0)]),
    )
    .unwrap();
    assert_eq!(added.new_entity_ids(), ["storey-002"]);
}

#[test]
fn undo_of_a_storey_change_restores_storeys_json_and_every_moved_wall_byte_for_byte() {
    let fixture = two_storeys();
    let files_before = fixture.files();
    let changed = apply_change(
        fixture.path(),
        &ProjectChange::ChangeStoreys(vec![
            storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0),
            storey(None, "Neues Geschoss", 3.0, 3.0),
            storey(Some("storey-upper"), "Upper Storey", 6.0, 3.0),
        ]),
    )
    .unwrap();
    let files_after = fixture.files();
    let undo = changed.undo().unwrap().clone();
    let redo = changed.redo().unwrap().clone();

    let undone = apply_change(fixture.path(), &undo).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    let without_counters = fixture
        .files()
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect::<Vec<_>>();
    assert_eq!(
        without_counters, files_before,
        "storeys.json and wall-002 as before"
    );

    let redone = apply_change(fixture.path(), &redo).unwrap();

    assert_eq!(redone.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), files_after);
}

#[test]
fn new_heights_are_written_also_for_storeys_without_one_and_undo_restores_storeys_json_byte_for_byte()
 {
    // As in a project from before Storey heights.
    let without_heights = TWO_STOREYS.replace(",\n      \"height\": 3.0", "");
    let fixture = two_storeys();
    fixture.write("storeys.json", &without_heights);
    let wall_before = fs::read_to_string(fixture.path().join("objects/wall-002/object.json"));
    // The ground storey grows from 3.0 to 3.2: the upper one moves up with wall-002.
    let changed = apply_change(
        fixture.path(),
        &ProjectChange::ChangeStoreys(vec![
            storey(Some("storey-ground"), "Ground Storey", 0.0, 3.2),
            storey(Some("storey-upper"), "Upper Storey", 3.2, 2.5),
        ]),
    )
    .unwrap();

    assert_eq!(changed.status(), ChangeStatus::Accepted);
    assert_eq!(
        fs::read_to_string(fixture.path().join("storeys.json")).unwrap(),
        TWO_STOREYS
            .replacen("\"height\": 3.0", "\"height\": 3.2", 1)
            .replace(
                "\"elevation\": 3.0,\n      \"height\": 3.0",
                "\"elevation\": 3.2,\n      \"height\": 2.5"
            )
    );
    let wall = fs::read_to_string(fixture.path().join("objects/wall-002/object.json")).unwrap();
    assert_eq!(wall.matches("        3.2\n").count(), 2, "{wall}");

    let undone = apply_change(fixture.path(), changed.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(
        fs::read_to_string(fixture.path().join("storeys.json")).unwrap(),
        without_heights
    );
    assert_eq!(
        fs::read_to_string(fixture.path().join("objects/wall-002/object.json")).ok(),
        wall_before.ok()
    );
}

/// Paths of the records an outcome names, in its order.
fn changed_paths(outcome: &ChangeOutcome) -> Vec<&Path> {
    outcome
        .changed_records()
        .iter()
        .map(ChangedRecord::path)
        .collect()
}
