//! A window like the other components (#332) at Seam A (ADR 0001): „Einstellungen ändern“ of
//! one or several windows, its Renovation Status, „Löschen“ of a window alone, which touches
//! nothing but its file, and a window on a locked Layer, which no change reaches.

use std::path::Path;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, NewWall, NewWindow,
    OpeningAnchor, ParameterSetting, ParameterValue, ProjectChange, ValidationSeverity, WallSide,
    apply_change, load_project, object_parameters,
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

/// „Einstellungen ändern“ of the components `ids` with `settings`.
fn change(ids: &[&str], settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        settings,
    }
}

/// The paths of the records `outcome` names.
fn changed_paths(outcome: &ChangeOutcome) -> Vec<&Path> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path())
        .collect()
}

#[test]
fn deleting_a_window_deletes_only_its_file_and_the_wall_stays_as_it_was() {
    let fixture = wall_with_two_windows("layer-001");
    let wall = read(&fixture, WALL);

    let outcome = accept(
        &fixture,
        &ProjectChange::DeleteObjects(vec!["window-001".to_string()]),
    );

    assert_eq!(changed_paths(&outcome), [Path::new(WINDOW_001)]);
    assert!(!fixture.path().join(WINDOW_001).exists());
    assert!(fixture.path().join(WINDOW_002).exists());
    assert_eq!(read(&fixture, WALL), wall);
}

#[test]
fn two_windows_change_together_and_only_their_files_are_written() {
    let fixture = wall_with_two_windows("layer-001");
    let wall = read(&fixture, WALL);

    let outcome = accept(
        &fixture,
        &change(
            &["window-001", "window-002"],
            vec![ParameterSetting::number("height", 1.5)],
        ),
    );

    assert_eq!(
        changed_paths(&outcome),
        [Path::new(WINDOW_001), Path::new(WINDOW_002)]
    );
    for path in [WINDOW_001, WINDOW_002] {
        assert_eq!(json(&fixture, path)["parameters"]["opening"]["height"], 1.5);
        assert_eq!(json(&fixture, path)["parameters"]["opening"]["width"], 1.0);
    }
    assert_eq!(read(&fixture, WALL), wall);
}

#[test]
fn a_window_has_the_renovation_status_in_its_parameters_and_takes_one_in_its_frame() {
    let fixture = wall_with_two_windows("layer-001");
    let status = |fixture: &ProjectFixture| {
        object_parameters(&load_project(fixture.path()).unwrap(), "window-001")
            .unwrap()
            .into_iter()
            .find(|setting| setting.key == "renovationStatus")
            .expect("a window has the Renovation Status in its list")
            .value
    };
    assert_eq!(status(&fixture), Some(ParameterValue::Text("new".into())));

    accept(
        &fixture,
        &change(&["window-001"], vec![text("renovationStatus", "demolish")]),
    );

    assert_eq!(
        status(&fixture),
        Some(ParameterValue::Text("demolish".into()))
    );
    let keys = json(&fixture, WINDOW_001)
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let after_name = keys.iter().position(|key| key == "name").unwrap() + 1;
    assert_eq!(keys[after_name], "renovationStatus", "{keys:?}");
    assert!(!read(&fixture, WINDOW_002).contains("renovationStatus"));
}

#[test]
fn a_window_on_a_locked_layer_can_be_neither_changed_nor_deleted() {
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
    let before = read(&fixture, WINDOW_001);

    for change in [
        change(
            &["window-001"],
            vec![ParameterSetting::number("width", 1.2)],
        ),
        ProjectChange::DeleteObjects(vec!["window-001".to_string()]),
    ] {
        let outcome = apply_change(fixture.path(), &change).unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Blocked);
        assert!(outcome.changed_records().is_empty());
        assert_eq!(
            outcome
                .report()
                .diagnostics_of(ValidationSeverity::Error)
                .map(|diagnostic| diagnostic.message().to_string())
                .collect::<Vec<_>>(),
            ["Das Fenster window-001 liegt auf dem gesperrten Layer „Tragwerk“"]
        );
        assert_eq!(read(&fixture, WINDOW_001), before);
    }
}
