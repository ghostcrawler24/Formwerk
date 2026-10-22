//! Copies of „Transformieren“ (`TransformObjects` with `copies` ≥ 1, #147): instead of the
//! components named, the kernel writes `n` copies of them, copy `i` gone through the
//! transformation `i` times, each component with a new ID from `id-counters.json` and its
//! windows and doors along; connections among the originals go over to the copies of the
//! same round, and no copy is connected to an original. The originals stay as they were.

use project_kernel::{
    ChangeOperation, ChangeOutcome, ChangeStatus, NewWall, ObjectTransform, ParameterSetting,
    ProjectChange, ProjectKernelError, Transformation, WallConnections, WallEnd, WallEndRef,
    apply_change, validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn record_path(id: &str) -> String {
    format!("objects/{id}/object.json")
}

fn transform(entity_ids: &[&str], transformation: Transformation, copies: u32) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation,
        copies,
    })
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

#[track_caller]
fn accept(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    outcome
}

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

/// „Wand anlegen“ of a wall from `start` to `end` on the ground Storey, its start
/// connected to `connections`.
fn create_wall(
    fixture: &ProjectFixture,
    start: [f64; 2],
    end: [f64; 2],
    connections: Vec<WallEndRef>,
) {
    let wall = NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            start: connections,
            ..WallConnections::default()
        },
    };
    accept(fixture, &ProjectChange::CreateWall(wall));
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// wall-001 (0, 0)–(4, 0), wall-002 (4, 0)–(4, 3) and wall-003 (4, 3)–(0, 3), connected
/// end to start at (4, 0) and (4, 3) by „Wand anlegen“.
fn project_with_three_walls() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], Vec::new());
    create_wall(
        &fixture,
        [4.0, 0.0],
        [4.0, 3.0],
        vec![wall_end("wall-001", WallEnd::End)],
    );
    create_wall(
        &fixture,
        [4.0, 3.0],
        [0.0, 3.0],
        vec![wall_end("wall-002", WallEnd::End)],
    );
    fixture
}

fn connections(fixture: &ProjectFixture, id: &str) -> Value {
    json_of(fixture, &record_path(id))["references"]["connections"].clone()
}

fn axis(fixture: &ProjectFixture, id: &str) -> Value {
    json_of(fixture, &record_path(id))["placement"]["axis"].clone()
}

/// The files of `fixture` without `id-counters.json`, which the copies change.
fn files_but_counters(fixture: &ProjectFixture) -> Vec<(String, String)> {
    fixture
        .files()
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect()
}

#[test]
fn a_rotated_copy_of_two_connected_walls_gets_new_ids_is_connected_like_them_and_leaves_them_as_they_were()
 {
    let fixture = project_with_three_walls();
    let files_before = files_but_counters(&fixture);

    let outcome = accept(
        &fixture,
        &transform(
            &["wall-001", "wall-002"],
            Transformation::Rotate {
                centre: [0.0, 0.0],
                angle: 90.0,
            },
            1,
        ),
    );

    assert_eq!(outcome.new_entity_ids(), ["wall-004", "wall-005"]);
    assert_eq!(
        changed_paths(&outcome),
        [
            "objects/wall-004/object.json",
            "objects/wall-005/object.json",
            "id-counters.json"
        ]
    );
    // The originals, wall-003 with its connection to wall-002 included, stay as they were.
    let files_after = files_but_counters(&fixture);
    for file in &files_before {
        assert!(files_after.contains(file), "{}", file.0);
    }
    assert_eq!(
        axis(&fixture, "wall-004"),
        json!([[0.0, 0.0, 0.0], [0.0, 4.0, 0.0]])
    );
    assert_eq!(
        axis(&fixture, "wall-005"),
        json!([[0.0, 4.0, 0.0], [-3.0, 4.0, 0.0]])
    );
    let copy = json_of(&fixture, &record_path("wall-004"));
    assert_eq!(copy["id"], "wall-004");
    assert_eq!(
        copy["parameters"],
        json_of(&fixture, &record_path("wall-001"))["parameters"]
    );
    // The corner of wall-001 and wall-002 is one of the copies; the corner of wall-002 and
    // wall-003, which is not copied, does not go along.
    assert_eq!(
        connections(&fixture, "wall-004"),
        json!({ "end": [{ "wallRef": "wall-005", "end": "start" }] })
    );
    assert_eq!(
        connections(&fixture, "wall-005"),
        json!({ "start": [{ "wallRef": "wall-004", "end": "end" }] })
    );
    assert_eq!(json_of(&fixture, "id-counters.json")["counters"]["wall"], 5);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn three_copies_moved_lie_at_once_twice_and_three_times_the_offset_each_round_connected_among_itself()
 {
    let fixture = project_with_three_walls();

    let outcome = accept(
        &fixture,
        &transform(
            &["wall-001", "wall-002"],
            Transformation::Move { offset: [0.0, 5.0] },
            3,
        ),
    );

    assert_eq!(
        outcome.new_entity_ids(),
        [
            "wall-004", "wall-005", "wall-006", "wall-007", "wall-008", "wall-009"
        ]
    );
    for (round, first, second) in [
        (1.0, "wall-004", "wall-005"),
        (2.0, "wall-006", "wall-007"),
        (3.0, "wall-008", "wall-009"),
    ] {
        let y = 5.0 * round;
        assert_eq!(axis(&fixture, first), json!([[0.0, y, 0.0], [4.0, y, 0.0]]));
        assert_eq!(
            axis(&fixture, second),
            json!([[4.0, y, 0.0], [4.0, y + 3.0, 0.0]])
        );
        assert_eq!(
            connections(&fixture, first),
            json!({ "end": [{ "wallRef": second, "end": "start" }] }),
            "round {round}"
        );
        assert_eq!(
            connections(&fixture, second),
            json!({ "start": [{ "wallRef": first, "end": "end" }] }),
            "round {round}"
        );
    }
    // One Change Entry „created“ per copy, none for the originals.
    let entries = outcome
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.operation()))
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 6, "{entries:?}");
    assert!(
        entries
            .iter()
            .all(|(_, operation)| *operation == ChangeOperation::Created),
        "{entries:?}"
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn two_copies_raised_lie_once_and_twice_the_difference_higher_connected_among_themselves() {
    let fixture = project_with_three_walls();
    let originals = files_but_counters(&fixture);

    let outcome = accept(
        &fixture,
        &transform(
            &["wall-001", "wall-002"],
            Transformation::Raise { difference: 0.5 },
            2,
        ),
    );

    assert_eq!(
        outcome.new_entity_ids(),
        ["wall-004", "wall-005", "wall-006", "wall-007"]
    );
    for (round, first, second) in [(1.0, "wall-004", "wall-005"), (2.0, "wall-006", "wall-007")] {
        let z = 0.5 * round;
        assert_eq!(axis(&fixture, first), json!([[0.0, 0.0, z], [4.0, 0.0, z]]));
        assert_eq!(
            json_of(&fixture, &record_path(first))["parameters"]["baseOffset"],
            json!(z)
        );
        assert_eq!(
            connections(&fixture, first),
            json!({ "end": [{ "wallRef": second, "end": "start" }] }),
            "round {round}"
        );
    }
    // The originals stay as they were.
    let unchanged = files_but_counters(&fixture)
        .into_iter()
        .filter(|(path, _)| originals.iter().any(|(original, _)| original == path))
        .collect::<Vec<_>>();
    assert_eq!(unchanged, originals);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn moving_without_copies_moves_the_walls_and_dissolves_connections_to_walls_that_stay() {
    let fixture = project_with_three_walls();

    let outcome = accept(
        &fixture,
        &transform(
            &["wall-001"],
            Transformation::Move {
                offset: [0.0, -1.0],
            },
            0,
        ),
    );

    assert!(outcome.new_entity_ids().is_empty());
    assert_eq!(
        changed_paths(&outcome),
        [record_path("wall-001"), record_path("wall-002")]
    );
    assert_eq!(
        axis(&fixture, "wall-001"),
        json!([[0.0, -1.0, 0.0], [4.0, -1.0, 0.0]])
    );
    assert_eq!(connections(&fixture, "wall-001"), Value::Null);
    assert_eq!(
        connections(&fixture, "wall-002"),
        json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
}

#[test]
fn a_mirrored_copy_swaps_start_and_end_and_its_connections_like_mirroring() {
    let fixture = project_with_three_walls();
    let files_before = files_but_counters(&fixture);

    // At the horizontal line y = −1: (x, y) goes to (x, −2 − y).
    let outcome = accept(
        &fixture,
        &transform(
            &["wall-001", "wall-002"],
            Transformation::Mirror {
                axis: [[0.0, -1.0], [1.0, -1.0]],
            },
            1,
        ),
    );

    assert_eq!(outcome.new_entity_ids(), ["wall-004", "wall-005"]);
    for file in &files_before {
        assert!(files_but_counters(&fixture).contains(file), "{}", file.0);
    }
    assert_eq!(
        axis(&fixture, "wall-004"),
        json!([[4.0, -2.0, 0.0], [0.0, -2.0, 0.0]])
    );
    assert_eq!(
        axis(&fixture, "wall-005"),
        json!([[4.0, -5.0, 0.0], [4.0, -2.0, 0.0]])
    );
    // The corner at (4, −2) is the start of the copy of wall-001 and the end of that of wall-002.
    assert_eq!(
        connections(&fixture, "wall-004"),
        json!({ "start": [{ "wallRef": "wall-005", "end": "end" }] })
    );
    assert_eq!(
        connections(&fixture, "wall-005"),
        json!({ "end": [{ "wallRef": "wall-004", "end": "start" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

/// The wall `wall-001` hosting `window-001` (centre 2.0 m from its start) and `door-001`
/// (0.7 m), in the host's coordinate frame.
fn project_with_hosted_openings() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(
        &record_path("wall-001"),
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    fixture.write(
        "objects/wall-001/door-001.json",
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json"),
    );
    fixture
}

#[test]
fn a_copied_wall_takes_its_windows_and_doors_along_into_its_own_folder_mirrored_from_its_new_start()
{
    for (transformation, window_centre, door_centre) in [
        (Transformation::Move { offset: [0.0, 2.0] }, 2.0, 0.7),
        (
            Transformation::Mirror {
                axis: [[0.0, 1.0], [1.0, 1.0]],
            },
            2.0,
            3.3,
        ),
    ] {
        let fixture = project_with_hosted_openings();

        let outcome = accept(
            &fixture,
            &transform(&["wall-001", "window-001"], transformation, 1),
        );

        // The Block before its Subblocks, these in the order of the snapshot (by path).
        assert_eq!(
            outcome.new_entity_ids(),
            ["wall-002", "door-002", "window-002"],
            "{transformation:?}"
        );
        let window = json_of(&fixture, "objects/wall-002/window-002.json");
        assert_eq!(window["id"], "window-002");
        assert_eq!(window["references"]["hostRef"], "wall-002");
        assert_eq!(
            window["parameters"]["opening"]["centerDistanceAlongHost"],
            json!(window_centre)
        );
        let door = json_of(&fixture, "objects/wall-002/door-002.json");
        assert_eq!(door["references"]["hostRef"], "wall-002");
        assert_eq!(
            door["parameters"]["opening"]["centerDistanceAlongHost"],
            json!(door_centre),
            "{transformation:?}"
        );
        // The original keeps its openings.
        assert_eq!(
            json_of(&fixture, "objects/wall-001/door-001.json")["parameters"]["opening"]["centerDistanceAlongHost"],
            json!(0.7)
        );
        assert!(validate_project_path(fixture.path()).unwrap().is_success());
    }
}

#[test]
fn undo_of_copies_restores_every_file_byte_for_byte_and_redo_copies_again() {
    let fixture = project_with_three_walls();
    let files_before = fixture.files();
    let outcome = accept(
        &fixture,
        &transform(
            &["wall-002"],
            Transformation::Rotate {
                centre: [4.0, 0.0],
                angle: 45.0,
            },
            2,
        ),
    );
    let files_after = fixture.files();

    accept(&fixture, outcome.undo().unwrap());
    let restored = files_but_counters(&fixture);
    let before = files_before
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect::<Vec<_>>();
    assert_eq!(restored, before);

    accept(&fixture, outcome.redo().unwrap());
    assert_eq!(fixture.files(), files_after);
}

#[test]
fn more_than_one_mirrored_copy_is_an_invalid_change() {
    let fixture = project_with_three_walls();
    let files_before = fixture.files();

    let error = apply_change(
        fixture.path(),
        &transform(
            &["wall-001"],
            Transformation::Mirror {
                axis: [[0.0, 0.0], [1.0, 0.0]],
            },
            2,
        ),
    )
    .unwrap_err();

    assert!(
        matches!(&error, ProjectKernelError::InvalidChange { reason } if reason == "mirroring makes at most one copy"),
        "{error:?}"
    );
    assert_eq!(fixture.files(), files_before);
}
