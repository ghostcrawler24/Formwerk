//! „In andere Wand verschieben“ (#338) at Seam A (ADR 0001): a window changes its host, keeps
//! its ID and its values, and its file goes into the folder of the new wall.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, NewWindow, OpeningAnchor, OpeningRehost,
    ParameterSetting, ProjectChange, ValidationSeverity, WallSide, apply_change,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const OLD: &str = "objects/wall-001/window-001.json";
const NEW_IN_WALL_2: &str = "objects/wall-002/window-001.json";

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

fn json(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

fn exists(fixture: &ProjectFixture, path: &str) -> bool {
    fixture.path().join(path).exists()
}

fn wall(fixture: &ProjectFixture, start: [f64; 2], end: [f64; 2]) {
    accept(
        fixture,
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start,
            end,
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    );
}

/// `wall-001` from (0, 0) to (6, 0) with `window-001` at 1.5 m (1.0 m wide, outside on the
/// left, i.e. towards +y) and `window-002` at 4.5 m; `wall-002` from `wall_2` start to end.
fn project(wall_2: ([f64; 2], [f64; 2])) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    wall(&fixture, [0.0, 0.0], [6.0, 0.0]);
    wall(&fixture, wall_2.0, wall_2.1);
    for distance in [1.5, 4.5] {
        accept(
            &fixture,
            &ProjectChange::CreateWindow(NewWindow {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            }),
        );
    }
    fixture
}

fn rehost(id: &str, host: &str, center: f64) -> ProjectChange {
    ProjectChange::RehostOpening(OpeningRehost {
        entity_id: id.to_string(),
        host_ref: host.to_string(),
        center_distance: center,
    })
}

#[test]
fn the_window_keeps_its_id_and_values_in_a_new_file_in_the_folder_of_the_new_wall() {
    let fixture = project(([0.0, 3.0], [6.0, 3.0]));
    let mut expected = json(&fixture, OLD);
    expected["references"]["hostRef"] = Value::from("wall-002");
    expected["parameters"]["opening"]["centerDistanceAlongHost"] = Value::from(3.0);

    let outcome = accept(&fixture, &rehost("window-001", "wall-002", 3.0));

    assert!(!exists(&fixture, OLD));
    assert_eq!(json(&fixture, NEW_IN_WALL_2), expected);
    assert_eq!(outcome.changed_records().len(), 2);
}

#[test]
fn a_wall_in_the_opposite_direction_keeps_the_side_in_the_room_not_the_side_of_the_wall() {
    let fixture = project(([6.0, 3.0], [0.0, 3.0]));

    accept(&fixture, &rehost("window-001", "wall-002", 3.0));

    assert_eq!(
        json(&fixture, NEW_IN_WALL_2)["parameters"]["exteriorSide"],
        "right"
    );
}

#[test]
fn a_wall_in_the_same_direction_keeps_the_side_of_the_wall() {
    let fixture = project(([0.0, 3.0], [6.0, 3.0]));

    accept(&fixture, &rehost("window-001", "wall-002", 3.0));

    assert_eq!(
        json(&fixture, NEW_IN_WALL_2)["parameters"]["exteriorSide"],
        "left"
    );
}

#[test]
fn an_overlap_with_an_opening_of_the_new_wall_is_blocked_and_the_files_stay() {
    let fixture = project(([0.0, 3.0], [6.0, 3.0]));
    accept(&fixture, &rehost("window-002", "wall-002", 3.0));

    let outcome = apply_change(fixture.path(), &rehost("window-001", "wall-002", 3.4)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("openingsOverlap"))
    );
    assert!(exists(&fixture, OLD));
    assert!(!exists(&fixture, NEW_IN_WALL_2));
}

#[test]
fn a_window_not_touching_the_new_wall_is_blocked_and_the_files_stay() {
    let fixture = project(([0.0, 3.0], [6.0, 3.0]));

    // From 6.5 to 7.5 m along the new wall of 6 m; one that only reaches beyond it is allowed
    // (ADR 0018).
    let outcome = apply_change(fixture.path(), &rehost("window-001", "wall-002", 7.0)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(exists(&fixture, OLD));
    assert!(!exists(&fixture, NEW_IN_WALL_2));
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("subblockDetached"))
    );
}

#[test]
fn an_id_that_is_no_opening_a_host_that_is_no_wall_and_a_centre_that_is_not_finite_are_invalid() {
    let fixture = project(([0.0, 3.0], [6.0, 3.0]));
    for change in [
        rehost("wall-002", "wall-001", 2.0),
        rehost("window-009", "wall-002", 2.0),
        rehost("window-001", "window-002", 2.0),
        rehost("window-001", "wall-009", 2.0),
        rehost("window-001", "wall-002", f64::NAN),
    ] {
        assert!(apply_change(fixture.path(), &change).is_err());
    }
    assert!(exists(&fixture, OLD));
}
