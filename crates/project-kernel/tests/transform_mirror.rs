//! „Spiegeln“ (`TransformObjects` with the transformation `Mirror`, #145): the kernel mirrors
//! the axes of the components named at an axis of two points in plan and swaps start and
//! end, so that Reference Side, the order of the layers and the sign of the arc angle stay
//! valid and the result is the mirror image; connections swap their ends along, in the
//! partners too, and windows and doors keep their place on the wall.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, ObjectTransform, ParameterSetting, ProjectChange,
    ProjectKernelError, Transformation, WallConnections, WallEnd, WallEndRef, apply_change,
    validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";

/// „Spiegeln“ of the components `entity_ids` at the axis through `from` and `to`, without
/// copies.
fn mirror(entity_ids: &[&str], from: [f64; 2], to: [f64; 2]) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Mirror { axis: [from, to] },
        copies: 0,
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

fn connections(fixture: &ProjectFixture, path: &str) -> Value {
    json_of(fixture, path)["references"]["connections"].clone()
}

#[test]
fn a_wall_mirrored_at_its_own_axis_gets_its_ends_swapped_so_that_its_layers_lie_on_the_other_side()
{
    let fixture = ProjectFixture::empty_project();
    // From (0, 0) to (4, 0), its reference line on the left face: the wall lies right of
    // the axis, below it (−y), with its first layer on the outside at the reference line.
    fixture.write(
        WALL_001,
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]],"snapTo":"grid"},"parameters":{"height":2.8,"thickness":0.24,"referenceSide":"left"}}"#,
    );

    let outcome = accept(&fixture, &mirror(&["wall-001"], [0.0, 0.0], [1.0, 0.0]));

    // The mirror image lies above the axis: the same points, now from (4, 0) to (0, 0),
    // and the face right of that direction is the one above. Everything else stays.
    assert_eq!(changed_paths(&outcome), [WALL_001]);
    assert_eq!(
        json_of(&fixture, WALL_001),
        json!({
            "id": "wall-001",
            "recordSchemaVersion": 1,
            "type": "wall",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": {
                "coordinateFrame": "project",
                "axis": [[4.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
                "snapTo": "grid"
            },
            "parameters": { "height": 2.8, "thickness": 0.24, "referenceSide": "left" }
        })
    );
    assert!(
        outcome.new_entity_ids().is_empty(),
        "mirroring gives out no ID"
    );
}

#[test]
fn an_arc_wall_mirrored_keeps_its_arc_angle_and_z_and_bends_the_mirrored_way() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        include_str!("../../../fixtures/valid-two-storeys/storeys.json"),
    );
    // From (0, 0) to (4, 0), bent to the left of its direction by 90°: its arc bulges up.
    fixture.write(
        WALL_001,
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-upper"},"placement":{"coordinateFrame":"project","axis":[[0.0,0.0,3.0],[4.0,0.0,3.0]],"arcAngle":90.0},"parameters":{"height":2.8,"thickness":0.24}}"#,
    );

    // Mirrored at the vertical line x = 5: (0, 0) goes to (10, 0), (4, 0) to (6, 0).
    accept(&fixture, &mirror(&["wall-001"], [5.0, 0.0], [5.0, 1.0]));

    // From (6, 0) to (10, 0), still bent to the left by 90°: the mirror image bulges up too.
    let wall = json_of(&fixture, WALL_001);
    assert_eq!(
        wall["placement"]["axis"],
        json!([[6.0, 0.0, 3.0], [10.0, 0.0, 3.0]])
    );
    assert_eq!(wall["placement"]["arcAngle"], json!(90.0));
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_mirror_axis_at_an_angle_maps_the_points_rounded_to_a_nanometre() {
    let fixture = ProjectFixture::new();
    let before = json_of(&fixture, WALL_001)["placement"]["axis"].clone();
    assert_eq!(before, json!([[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]));

    // At the diagonal through (0, 0) and (1, 1): (x, y) goes to (y, x).
    accept(&fixture, &mirror(&["wall-001"], [0.0, 0.0], [1.0, 1.0]));

    assert_eq!(
        json_of(&fixture, WALL_001)["placement"]["axis"],
        json!([[0.0, 4.0, 0.0], [0.0, 0.0, 0.0]])
    );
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

#[test]
fn connections_between_mirrored_walls_stay_at_the_same_physical_ends_and_those_to_a_wall_that_stays_dissolve()
 {
    let fixture = project_with_three_walls();

    // Mirrored at the y axis: wall-001 runs from (0, 0) to (−4, 0), wall-002 from
    // (−4, 3) to (−4, 0); they still meet at (−4, 0), now at the start of wall-001 and the
    // end of wall-002.
    let outcome = accept(
        &fixture,
        &mirror(&["wall-001", "wall-002"], [0.0, 0.0], [0.0, 1.0]),
    );

    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002, WALL_003]);
    assert_eq!(
        json_of(&fixture, WALL_001)["placement"]["axis"],
        json!([[-4.0, 0.0, 0.0], [0.0, 0.0, 0.0]])
    );
    assert_eq!(
        json_of(&fixture, WALL_002)["placement"]["axis"],
        json!([[-4.0, 3.0, 0.0], [-4.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "start": [{ "wallRef": "wall-002", "end": "end" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "end": [{ "wallRef": "wall-001", "end": "start" }] })
    );
    assert_eq!(connections(&fixture, WALL_003), Value::Null);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_t_joint_between_mirrored_walls_stays_with_the_butting_end_swapped_in_both_walls() {
    let fixture = ProjectFixture::empty_project();
    // wall-001 from (0, 0) to (4, 0); wall-002 from (2, 0) to (2, 3), its start on the body
    // of wall-001.
    fixture.write(
        WALL_001,
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground","connections":{"body":[{"wallRef":"wall-002","end":"start"}]}},"placement":{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]]},"parameters":{"height":2.8,"thickness":0.24}}"#,
    );
    fixture.write(
        WALL_002,
        r#"{"id":"wall-002","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground","connections":{"start":[{"wallRef":"wall-001","end":"body"}]}},"placement":{"coordinateFrame":"project","axis":[[2.0,0.0,0.0],[2.0,3.0,0.0]]},"parameters":{"height":2.8,"thickness":0.24}}"#,
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());

    // Mirrored at the horizontal line y = 1: wall-002 runs from (2, −1) to (2, 2) now and
    // butts with its end against wall-001 at (2, 2).
    accept(
        &fixture,
        &mirror(&["wall-001", "wall-002"], [0.0, 1.0], [1.0, 1.0]),
    );

    assert_eq!(
        json_of(&fixture, WALL_002)["placement"]["axis"],
        json!([[2.0, -1.0, 0.0], [2.0, 2.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "body": [{ "wallRef": "wall-002", "end": "end" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "end": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

/// The wall `wall-001` from (0, 0) to (4, 0) hosting `window-001` (centre 2.0 m from the
/// start) and `door-001` (0.7 m), in the host's coordinate frame.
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
fn windows_and_doors_keep_their_place_on_the_mirrored_wall_counted_from_the_new_start() {
    let fixture = project_with_hosted_openings();

    // At the y axis: the wall runs from (−4, 0) to (0, 0); the door, 0.7 m from the old
    // start (0, 0), lies 3.3 m from the new start now, the window stays in the middle.
    let outcome = accept(&fixture, &mirror(&["wall-001"], [0.0, 0.0], [0.0, 1.0]));

    let mut paths = changed_paths(&outcome);
    paths.sort();
    assert_eq!(
        paths,
        [
            "objects/wall-001/door-001.json",
            WALL_001,
            "objects/wall-001/window-001.json"
        ]
    );
    let door = json_of(&fixture, "objects/wall-001/door-001.json");
    assert_eq!(
        door["parameters"]["opening"],
        json!({ "centerDistanceAlongHost": 3.3, "width": 0.9, "height": 2.1 })
    );
    let window = json_of(&fixture, "objects/wall-001/window-001.json");
    assert_eq!(
        window["parameters"]["opening"]["centerDistanceAlongHost"],
        json!(2.0)
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn mirroring_at_an_axis_of_one_point_a_subblock_alone_or_with_more_than_one_copy_is_an_invalid_change()
 {
    let fixture = project_with_hosted_openings();
    let files_before = fixture.files();
    let with_copies = ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: vec!["wall-001".to_string()],
        transformation: Transformation::Mirror {
            axis: [[0.0, 0.0], [0.0, 1.0]],
        },
        copies: 2,
    });

    for (change, reason) in [
        (
            mirror(&["wall-001"], [1.0, 2.0], [1.0, 2.0]),
            "mirroring needs an axis through two different points",
        ),
        (
            mirror(&["window-001"], [0.0, 0.0], [0.0, 1.0]),
            "window-001 is a Subblock of wall-001 and mirrors only with its host",
        ),
        (
            mirror(&[], [0.0, 0.0], [0.0, 1.0]),
            "mirroring needs at least one 3D Object",
        ),
        (with_copies, "mirroring makes at most one copy"),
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
fn undo_of_a_mirroring_restores_every_file_byte_for_byte_and_redo_mirrors_again() {
    let fixture = project_with_three_walls();
    let files_before = fixture.files();
    let outcome = accept(
        &fixture,
        &mirror(&["wall-001", "wall-002"], [0.0, 0.0], [0.0, 1.0]),
    );
    let files_after = fixture.files();

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(fixture.files(), files_before);

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();
    assert_eq!(fixture.files(), files_after);
    assert_eq!(outcome.entries().len(), 3, "{:?}", outcome.entries());
}
