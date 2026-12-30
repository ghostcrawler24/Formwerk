//! „Öffnung multiplizieren“ (#339) at Seam A (ADR 0001): `n` copies of a window along its wall,
//! each with a new ID and its own file in the folder of the wall.

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, MultiplyOpening, NewWall,
    NewWindow, OpeningAnchor, OpeningMove, ParameterSetting, ParameterValue, ProjectChange,
    ValidationSeverity, WallSide, apply_change,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL: &str = "objects/wall-001/object.json";
const WINDOW_001: &str = "objects/wall-001/window-001.json";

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
/// in it `window-001`, 1.0 m wide at 1.0 m, with the Layer of `layer`.
fn wall_with_a_window(layer: &str) -> ProjectFixture {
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
    accept(
        &fixture,
        &ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 1.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![
                ParameterSetting::number("width", 1.0),
                text("layerRef", layer),
            ],
        }),
    );
    fixture
}

fn multiply(id: &str, count: u32, distance: f64) -> ProjectChange {
    ProjectChange::MultiplyOpening(MultiplyOpening {
        entity_id: id.to_string(),
        count,
        distance,
    })
}

fn center(fixture: &ProjectFixture, path: &str) -> f64 {
    json(fixture, path)["parameters"]["opening"]["centerDistanceAlongHost"]
        .as_f64()
        .unwrap()
}

#[test]
fn three_copies_get_new_ids_their_own_files_and_the_centres_at_the_spacing() {
    let fixture = wall_with_a_window("layer-001");
    let (wall, original) = (read(&fixture, WALL), read(&fixture, WINDOW_001));

    let outcome = accept(&fixture, &multiply("window-001", 3, 1.5));

    assert_eq!(
        outcome.new_entity_ids(),
        ["window-002", "window-003", "window-004"]
    );
    for (path, centre) in [
        ("objects/wall-001/window-002.json", 2.5),
        ("objects/wall-001/window-003.json", 4.0),
        ("objects/wall-001/window-004.json", 5.5),
    ] {
        assert_eq!(center(&fixture, path), centre, "{path}");
    }
    let mut expected = json(&fixture, WINDOW_001);
    expected["id"] = Value::from("window-003");
    expected["parameters"]["opening"]["centerDistanceAlongHost"] = Value::from(4.0);
    assert_eq!(json(&fixture, "objects/wall-001/window-003.json"), expected);
    assert_eq!(read(&fixture, WALL), wall);
    assert_eq!(read(&fixture, WINDOW_001), original);
}

#[test]
fn the_changed_records_have_their_paths_joined_with_slashes_like_loaded_ones() {
    let fixture = wall_with_a_window("layer-001");

    let outcome = accept(&fixture, &multiply("window-001", 1, 1.5));

    let paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().display().to_string())
        .collect();
    assert!(
        paths.contains(&"objects/wall-001/window-002.json".to_string()),
        "{paths:?}"
    );
}

#[test]
fn a_copy_off_the_end_of_the_wall_blocks_the_whole_change() {
    let fixture = wall_with_a_window("layer-001");

    // The second copy from 6.5 to 7.5 m, no longer touching the wall of 6 m; one that only
    // reaches beyond it is allowed (ADR 0018).
    let outcome = apply_change(fixture.path(), &multiply("window-001", 2, 3.0)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("subblockDetached"))
    );
    assert!(
        !fixture
            .path()
            .join("objects/wall-001/window-002.json")
            .exists()
    );
}

#[test]
fn a_negative_spacing_copies_towards_the_start_of_the_wall() {
    let fixture = wall_with_a_window("layer-001");
    accept(
        &fixture,
        &ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 3.0,
        }]),
    );

    accept(&fixture, &multiply("window-001", 1, -1.0));

    assert_eq!(center(&fixture, "objects/wall-001/window-002.json"), 2.0);
}

#[test]
fn a_copy_that_overlaps_another_opening_blocks_the_whole_change() {
    let fixture = wall_with_a_window("layer-001");
    let original = read(&fixture, WINDOW_001);

    // A spacing of 0.5 m puts the first copy onto the window itself.
    let outcome = apply_change(fixture.path(), &multiply("window-001", 2, 0.5)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("openingsOverlap"))
    );
    assert_eq!(read(&fixture, WINDOW_001), original);
    assert!(
        !fixture
            .path()
            .join("objects/wall-001/window-002.json")
            .exists()
    );
}

#[test]
fn nothing_to_copy_is_an_invalid_change() {
    let fixture = wall_with_a_window("layer-001");
    for change in [
        multiply("wall-001", 2, 1.5),
        multiply("window-009", 2, 1.5),
        multiply("window-001", 0, 1.5),
        multiply("window-001", 2, f64::NAN),
    ] {
        assert!(apply_change(fixture.path(), &change).is_err());
    }
}

#[test]
fn a_window_on_a_locked_layer_cannot_be_multiplied() {
    let fixture = wall_with_a_window("layer-002");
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

    let outcome = apply_change(fixture.path(), &multiply("window-001", 1, 1.5)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
}
