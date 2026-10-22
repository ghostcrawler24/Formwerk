//! „Erhöhen“ (`TransformObjects` with the transformation `Raise`, #146): the kernel changes
//! `parameters.baseOffset` of the components named by the difference and moves the z of
//! their axes along, so that each stays on its Base Storey and valid; in plan nothing moves,
//! so every connection stays.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, ObjectTransform, ProjectChange, ProjectKernelError,
    Transformation, WallConnections, WallEnd, WallEndRef, apply_change, validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";

/// „Erhöhen“ of the components `entity_ids` by `difference` metres, without copies.
fn raise(entity_ids: &[&str], difference: f64) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Raise { difference },
        copies: 0,
    })
}

/// Two Storeys, the upper one at 3.0 m.
const TWO_STOREYS: &str = include_str!("../../../fixtures/valid-two-storeys/storeys.json");

/// `wall-001` on the upper Storey from (0, 0) to (4, 0), 0.2 m above it, with fields the
/// kernel does not know, in the compact layout of a record written by hand.
const UPPER_WALL: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Upper Wall",
  "comment": "drawn by hand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-upper"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 0.0, 3.2],
      [4.0, 0.0, 3.2]
    ],
    "snapTo": "grid"
  },
  "parameters": {
    "height": 2.8,
    "baseOffset": 0.2,
    "thickness": 0.24
  }
}
"#;

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

fn assert_accepted(outcome: &ChangeOutcome) {
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn raising_a_wall_changes_its_base_offset_and_the_z_of_its_axis_by_the_difference_rounded_and_keeps_everything_else()
 {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", TWO_STOREYS);
    fixture.write(WALL_001, UPPER_WALL);

    // 0.2 + 0.1 is 0.30000000000000004 in floating point; rounded to 1e-9 m it is 0.3.
    let outcome = apply_change(fixture.path(), &raise(&["wall-001"], 0.1)).unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        read(&fixture, WALL_001),
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Upper Wall",
  "comment": "drawn by hand",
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
        3.3
      ],
      [
        4.0,
        0.0,
        3.3
      ]
    ],
    "snapTo": "grid"
  },
  "parameters": {
    "height": 2.8,
    "baseOffset": 0.3,
    "thickness": 0.24
  }
}
"#
    );
    assert_eq!(changed_paths(&outcome), [WALL_001]);
    assert!(outcome.new_entity_ids().is_empty(), "raising gives out no ID");
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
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
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            start: connections,
            ..WallConnections::default()
        },
    };
    let outcome = apply_change(fixture.path(), &ProjectChange::CreateWall(wall)).unwrap();
    assert_accepted(&outcome);
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// wall-001 (0, 0)–(4, 0), wall-002 (4, 0)–(4, 3) and wall-003 (4, 3)–(0, 3), connected
/// end to start at (4, 0) and (4, 3) by „Wand anlegen“, none with a `baseOffset`.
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

#[test]
fn a_raised_wall_keeps_every_connection_also_to_walls_that_are_not_raised() {
    let fixture = project_with_three_walls();
    let before = |path| json_of(&fixture, path)["references"].clone();
    let references_before = [before(WALL_001), before(WALL_002), before(WALL_003)];

    let outcome = apply_change(fixture.path(), &raise(&["wall-002"], -0.5)).unwrap();

    assert_accepted(&outcome);
    assert_eq!(changed_paths(&outcome), [WALL_002], "only the raised wall changes");
    let after = |path| json_of(&fixture, path)["references"].clone();
    assert_eq!(
        [after(WALL_001), after(WALL_002), after(WALL_003)],
        references_before
    );
    // Without a `baseOffset` before, it was 0; now there is one.
    let wall = json_of(&fixture, WALL_002);
    assert_eq!(wall["parameters"]["baseOffset"], json!(-0.5));
    assert_eq!(
        wall["placement"]["axis"],
        json!([[4.0, 0.0, -0.5], [4.0, 3.0, -0.5]])
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn raising_by_0_changes_nothing() {
    let fixture = project_with_three_walls();
    let files_before = fixture.files();

    let outcome = apply_change(fixture.path(), &raise(&["wall-002", "wall-003"], 0.0)).unwrap();

    assert_accepted(&outcome);
    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), files_before);
}

/// The wall `wall-001` hosting `window-001` and `door-001`, in the host's coordinate frame.
fn project_with_hosted_openings() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(
        WALL_001,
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
fn hosted_openings_are_raised_with_their_wall_and_their_files_stay_unchanged() {
    for entity_ids in [vec!["wall-001"], vec!["door-001", "wall-001"]] {
        let fixture = project_with_hosted_openings();
        let files_before = fixture.files();

        let outcome = apply_change(fixture.path(), &raise(&entity_ids, 1.0)).unwrap();

        assert_accepted(&outcome);
        assert_eq!(changed_paths(&outcome), [WALL_001], "{entity_ids:?}");
        let unchanged = |files: Vec<(String, String)>| {
            files
                .into_iter()
                .filter(|(path, _)| path != WALL_001)
                .collect::<Vec<_>>()
        };
        assert_eq!(unchanged(fixture.files()), unchanged(files_before));
    }
}

#[test]
fn raising_a_subblock_alone_a_component_without_axis_or_with_copies_is_an_invalid_change() {
    let fixture = project_with_hosted_openings();
    fixture.write(
        "objects/slab-direct-001/object.json",
        include_str!("../../../fixtures/valid-thickness-rules/objects/slab-direct-001/object.json"),
    );
    let files_before = fixture.files();
    let with_copies = ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: vec!["wall-001".to_string()],
        transformation: Transformation::Raise { difference: 1.0 },
        copies: 1,
    });

    for (change, reason) in [
        (
            raise(&["window-001"], 1.0),
            "window-001 is a Subblock of wall-001 and is raised only with its host",
        ),
        (
            raise(&["wall-001", "slab-direct-001"], 1.0),
            "slab-direct-001 has no axis in plan to raise",
        ),
        (raise(&[], 1.0), "raising needs at least one 3D Object"),
        (with_copies, "copies of raising come later"),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{change:?}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{change:?}");
    }
}

#[test]
fn raising_whose_result_has_a_validation_error_is_blocked_and_writes_nothing() {
    let fixture = ProjectFixture::new();
    let files_before = fixture.files();

    let outcome = apply_change(fixture.path(), &raise(&["wall-001"], f64::NAN)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn undo_of_raising_restores_every_file_byte_for_byte_and_redo_raises_again() {
    let fixture = project_with_three_walls();
    let files_before = fixture.files();
    let outcome =
        apply_change(fixture.path(), &raise(&["wall-001", "wall-002"], 0.25)).unwrap();
    assert_accepted(&outcome);
    let files_after = fixture.files();

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(fixture.files(), files_before);

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();
    assert_eq!(fixture.files(), files_after);
    // One Change Entry for each wall raised, none for the wall connected to them.
    let ids = outcome
        .entries()
        .iter()
        .map(|entry| entry.entity_id())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["wall-001", "wall-002"]);
}
