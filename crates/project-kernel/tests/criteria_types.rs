//! „Nach Kriterien auswählen“ nach Fenster- und Türtyp (#346): die Kriterien `windowType` und
//! `doorType` wählen alle Fenster bzw. Türen, die einen Typ nennen. At Seam A (ADR 0001).

use project_kernel::{
    ChangeStatus, Criterion, NewDoor, NewWall, NewWindow, OpeningAnchor, ParameterSetting,
    ParameterValue, ProjectChange, ProjectKernelError, WallSide, apply_change, load_project,
    select_by_criteria,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn accepted(fixture: &ProjectFixture, change: ProjectChange) {
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
}

fn give_type(fixture: &ProjectFixture, id: &str, type_id: &str) {
    accepted(
        fixture,
        ProjectChange::ChangeObjectParameters {
            entity_ids: vec![id.to_string()],
            settings: vec![ParameterSetting {
                key: "typeRef".to_string(),
                value: Some(ParameterValue::Text(type_id.to_string())),
            }],
        },
    );
}

fn criterion(field: &str, operator: &str, value: Value) -> Criterion {
    Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    }
}

fn selected(fixture: &ProjectFixture, criteria: &[Criterion]) -> Vec<String> {
    let snapshot = load_project(fixture.path()).unwrap();
    select_by_criteria(&snapshot, criteria, None).expect("the criteria should be valid")
}

/// The wall `wall-001` with the windows `window-001` (type F01), `window-002` (type F02) and
/// `window-003` (none) and the doors `door-001` (type T01) and `door-002` (none).
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let types = |kind: &str, code: &str| {
        format!(
            r#"{{ "recordSchemaVersion": 1, "entries": [
  {{ "id": "{kind}-type-001", "code": "{code}01", "name": "Eins", "values": {{}} }},
  {{ "id": "{kind}-type-002", "code": "{code}02", "name": "Zwei", "values": {{}} }}
] }}"#
        )
    };
    fixture.write("cad/window-types.json", types("window", "F"));
    fixture.write("cad/door-types.json", types("door", "T"));
    accepted(
        &fixture,
        ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [10.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    );
    for distance in [1.5, 3.5, 5.5] {
        accepted(
            &fixture,
            ProjectChange::CreateWindow(NewWindow {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            }),
        );
    }
    for distance in [7.0, 8.5] {
        accepted(
            &fixture,
            ProjectChange::CreateDoor(NewDoor {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                hinge_side: WallSide::Left,
                swing_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 0.9)],
            }),
        );
    }
    give_type(&fixture, "window-001", "window-type-001");
    give_type(&fixture, "window-002", "window-type-002");
    give_type(&fixture, "door-001", "door-type-001");
    fixture
}

#[test]
fn a_window_type_selects_the_windows_that_name_it() {
    let fixture = project();

    assert_eq!(
        selected(
            &fixture,
            &[criterion("windowType", "is", json!("window-type-001"))]
        ),
        ["window-001"]
    );
    // „Ist nicht“ and „kein Typ“ also hit what is no window; with the type of the object
    // they narrow to the windows.
    assert_eq!(
        selected(
            &fixture,
            &[
                criterion("type", "is", json!("window")),
                criterion("windowType", "isNot", json!("window-type-001")),
            ]
        ),
        ["window-002", "window-003"]
    );
    assert_eq!(
        selected(
            &fixture,
            &[
                criterion("type", "is", json!("window")),
                criterion("windowType", "is", Value::Null),
            ]
        ),
        ["window-003"]
    );
    // A type that does not exist is no error: it hits nothing.
    assert_eq!(
        selected(
            &fixture,
            &[criterion("windowType", "is", json!("window-type-009"))]
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_door_type_selects_the_doors_that_name_it() {
    let fixture = project();

    assert_eq!(
        selected(
            &fixture,
            &[criterion("doorType", "is", json!("door-type-001"))]
        ),
        ["door-001"]
    );
    assert_eq!(
        selected(
            &fixture,
            &[criterion("doorType", "is", json!("window-type-001"))]
        ),
        Vec::<String>::new()
    );
}

#[test]
fn the_type_criteria_have_only_is_and_is_not_and_a_text_or_null_value() {
    let fixture = project();
    let snapshot = load_project(fixture.path()).unwrap();
    let reason = |criterion: Criterion| match select_by_criteria(&snapshot, &[criterion], None) {
        Err(ProjectKernelError::InvalidCriteria { reason }) => reason,
        other => panic!("the criteria should be invalid: {other:?}"),
    };

    assert_eq!(
        reason(criterion("windowType", "contains", json!("F"))),
        "criterion 1: the field \"windowType\" has no operator \"contains\"; it has is, isNot"
    );
    assert_eq!(
        reason(criterion("doorType", "is", json!(1))),
        "criterion 1: the value of \"doorType\" needs to be an ID or null, not 1"
    );
}

#[test]
fn the_type_ref_selects_windows_and_doors_by_their_type() {
    let fixture = project();

    assert_eq!(
        selected(
            &fixture,
            &[criterion("typeRef", "is", json!("window-type-001"))]
        ),
        ["window-001"]
    );
    assert_eq!(
        selected(
            &fixture,
            &[criterion("typeRef", "is", json!("door-type-001"))]
        ),
        ["door-001"]
    );
    // „Kein Typ“ hits the windows and doors without one, not the wall.
    assert_eq!(
        selected(
            &fixture,
            &[
                criterion("typeRef", "is", Value::Null),
                criterion("type", "isNot", json!("wall")),
            ]
        ),
        ["door-002", "window-003"]
    );
    assert_eq!(
        selected(
            &fixture,
            &[
                criterion("type", "is", json!("window")),
                criterion("typeRef", "isNot", json!("window-type-001")),
            ]
        ),
        ["window-002", "window-003"]
    );
}

#[test]
fn the_host_selects_the_windows_and_doors_of_a_wall() {
    let fixture = project();

    assert_eq!(
        selected(&fixture, &[criterion("host", "is", json!("wall-001"))]),
        [
            "door-001",
            "door-002",
            "window-001",
            "window-002",
            "window-003"
        ]
    );
    assert_eq!(
        selected(
            &fixture,
            &[
                criterion("type", "is", json!("door")),
                criterion("host", "isNot", json!("wall-001")),
            ]
        ),
        Vec::<String>::new()
    );
    // A wall that does not exist is no error: it hits nothing.
    assert_eq!(
        selected(&fixture, &[criterion("host", "is", json!("wall-009"))]),
        Vec::<String>::new()
    );
}

#[test]
fn the_storey_of_a_window_or_door_is_the_storey_of_its_wall() {
    let fixture = project();
    let snapshot = load_project(fixture.path()).unwrap();

    let ids = select_by_criteria(&snapshot, &[], Some("storey-ground")).unwrap();
    assert!(ids.contains(&"window-001".to_string()), "{ids:?}");
    assert!(ids.contains(&"door-002".to_string()), "{ids:?}");
    assert_eq!(
        selected(
            &fixture,
            &[
                criterion("type", "is", json!("window")),
                criterion("storey", "is", json!("storey-ground")),
            ]
        ),
        ["window-001", "window-002", "window-003"]
    );
}
