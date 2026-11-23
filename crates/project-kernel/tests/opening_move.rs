//! „Öffnung verschieben“ (#337) at Seam A (ADR 0001): the centre of one or several windows
//! moves along their wall; nothing else of the file changes.

use std::path::Path;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, NewWall, NewWindow,
    OpeningAnchor, OpeningMove, ParameterSetting, ParameterValue, ProjectChange,
    ValidationSeverity, WallSide, apply_change,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL: &str = "objects/wall-001/object.json";
const WINDOW_001: &str = "objects/wall-001/window-001.json";
const WINDOW_002: &str = "objects/wall-001/window-002.json";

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

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn json(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// An empty project with `wall-001` from (0, 0) to (6, 0), 0.24 m thick and 2.8 m high, and
/// in it the windows `window-001` at 1.5 m and `window-002` at 4.5 m, 1.0 m wide, with the
/// Layer of `layer`.
fn wall_with_two_windows(layer: &str) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    accept(
        &fixture,
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![
                text("name", "Tragwerk"),
                ParameterSetting {
                    key: "visible".to_string(),
                    value: Some(ParameterValue::Switch(true)),
                },
            ],
        }]),
    );
    accept(
        &fixture,
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [6.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    );
    for distance in [1.5, 4.5] {
        accept(
            &fixture,
            &ProjectChange::CreateWindow(NewWindow {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![
                    ParameterSetting::number("width", 1.0),
                    text("layerRef", layer),
                ],
            }),
        );
    }
    fixture
}

fn moves(moves: &[(&str, f64)]) -> ProjectChange {
    ProjectChange::MoveOpenings(
        moves
            .iter()
            .map(|(id, center)| OpeningMove {
                entity_id: id.to_string(),
                center_distance: *center,
            })
            .collect(),
    )
}

fn center(fixture: &ProjectFixture, path: &str) -> f64 {
    json(fixture, path)["parameters"]["opening"]["centerDistanceAlongHost"]
        .as_f64()
        .unwrap()
}

#[test]
fn moving_a_window_changes_only_its_centre_in_its_own_file() {
    let fixture = wall_with_two_windows("layer-001");
    let (wall, other) = (read(&fixture, WALL), read(&fixture, WINDOW_002));
    let mut expected = json(&fixture, WINDOW_001);
    expected["parameters"]["opening"]["centerDistanceAlongHost"] = Value::from(2.5);

    let outcome = accept(&fixture, &moves(&[("window-001", 2.5)]));

    assert_eq!(changed_paths(&outcome), [Path::new(WINDOW_001)]);
    assert_eq!(json(&fixture, WINDOW_001), expected);
    assert_eq!(read(&fixture, WALL), wall);
    assert_eq!(read(&fixture, WINDOW_002), other);
}

#[test]
fn several_windows_move_in_one_change_each_to_its_own_centre() {
    let fixture = wall_with_two_windows("layer-001");

    let outcome = accept(
        &fixture,
        &moves(&[("window-001", 0.8), ("window-002", 5.2)]),
    );

    assert_eq!(
        changed_paths(&outcome),
        [Path::new(WINDOW_001), Path::new(WINDOW_002)]
    );
    assert_eq!(center(&fixture, WINDOW_001), 0.8);
    assert_eq!(center(&fixture, WINDOW_002), 5.2);
}

#[test]
fn a_move_beyond_the_end_of_the_wall_goes_through() {
    let fixture = wall_with_two_windows("layer-001");

    // Reaching beyond the wall is allowed (ADR 0018).
    accept(&fixture, &moves(&[("window-002", 5.8)]));

    assert_eq!(center(&fixture, WINDOW_002), 5.8);
}

#[test]
fn a_move_off_the_wall_is_blocked_and_the_files_stay() {
    let fixture = wall_with_two_windows("layer-001");
    let second = read(&fixture, WINDOW_002);

    // From 6.5 to 7.5 m, no longer touching the wall of 6 m.
    let outcome = apply_change(fixture.path(), &moves(&[("window-002", 7.0)])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("subblockDetached"))
    );
    assert_eq!(read(&fixture, WINDOW_002), second);
}

#[test]
fn a_move_onto_another_opening_is_blocked_and_the_files_stay() {
    let fixture = wall_with_two_windows("layer-001");
    let (first, second) = (read(&fixture, WINDOW_001), read(&fixture, WINDOW_002));

    let outcome = apply_change(fixture.path(), &moves(&[("window-001", 4.0)])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("openingsOverlap"))
    );
    assert_eq!(read(&fixture, WINDOW_001), first);
    assert_eq!(read(&fixture, WINDOW_002), second);
}

#[test]
fn a_move_to_where_the_window_already_is_changes_nothing() {
    let fixture = wall_with_two_windows("layer-001");

    let outcome = accept(&fixture, &moves(&[("window-001", 1.5)]));

    assert!(outcome.changed_records().is_empty());
}

#[test]
fn an_id_that_is_no_opening_and_a_centre_that_is_not_finite_are_invalid_changes() {
    let fixture = wall_with_two_windows("layer-001");
    for change in [
        moves(&[("wall-001", 2.0)]),
        moves(&[("window-009", 2.0)]),
        moves(&[("window-001", f64::NAN)]),
        moves(&[]),
    ] {
        assert!(apply_change(fixture.path(), &change).is_err());
    }
}

#[test]
fn a_window_on_a_locked_layer_cannot_be_moved() {
    let fixture = wall_with_two_windows("layer-002");
    accept(
        &fixture,
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
            id: "layer-002".to_string(),
            settings: vec![ParameterSetting {
                key: "locked".to_string(),
                value: Some(ParameterValue::Switch(true)),
            }],
        }]),
    );

    let outcome = apply_change(fixture.path(), &moves(&[("window-001", 2.5)])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(center(&fixture, WINDOW_001), 1.5);
}

fn changed_paths(outcome: &ChangeOutcome) -> Vec<&Path> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path())
        .collect()
}
