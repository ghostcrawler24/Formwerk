//! „Links/rechts spiegeln“ und „Aufschlag wechseln“ (#342) at Seam A (ADR 0001): a door swaps
//! its hinge side or its swing side, a window mirrors its division with the hinge of every
//! field; the direction after DIN follows; nothing else of the file changes.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewDoor, NewWall, NewWindow, OpeningAnchor, OpeningFlip,
    OpeningFlipKind, ParameterSetting, ParameterValue, ProjectChange, WallSide, apply_change,
    load_project, object_parameters,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const DOOR: &str = "objects/wall-001/door-001.json";
const WINDOW: &str = "objects/wall-001/window-001.json";

fn accepted(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting::number(key, value)
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

/// `wall-001` from (0, 0) to (6, 0), with the door `door-001` at 1 m (hinge left, swing right)
/// and the window `window-001` at 4 m, 1.2 m wide, divided by a mullion at 0.4 m from the left
/// of its frame (1.18 m wide) into a turning and a tilt-and-turn field.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    accepted(
        &fixture,
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [6.0, 0.0],
            parameters: vec![number("height", 2.8), number("thickness", 0.24)],
            connections: Default::default(),
        }),
    );
    accepted(
        &fixture,
        &ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 1.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Right,
            parameters: vec![number("width", 0.9), number("height", 2.1)],
        }),
    );
    let cell = |key: &str, value: &str| ParameterSetting {
        key: key.to_string(),
        value: (!value.is_empty()).then(|| ParameterValue::Text(value.to_string())),
    };
    accepted(
        &fixture,
        &ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 4.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![
                number("width", 1.2),
                number("height", 1.4),
                number("sillHeight", 0.8),
                ParameterSetting {
                    key: "division".to_string(),
                    value: Some(ParameterValue::Switch(true)),
                },
                ParameterSetting {
                    key: "division.mullions".to_string(),
                    value: Some(ParameterValue::Rows(vec![vec![
                        number("position", 0.4),
                        number("width", 0.08),
                    ]])),
                },
                ParameterSetting {
                    key: "division.fields".to_string(),
                    value: Some(ParameterValue::Rows(vec![
                        vec![cell("operation", "turn"), cell("hinge", "left")],
                        vec![cell("operation", "tiltTurn"), cell("hinge", "right")],
                    ])),
                },
            ],
        }),
    );
    fixture
}

fn flip(ids: &[&str], flip: OpeningFlipKind) -> ProjectChange {
    ProjectChange::FlipOpenings(OpeningFlip {
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        flip,
    })
}

fn handing(fixture: &ProjectFixture) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, "door-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == "handing")
        .unwrap()
        .value
}

#[test]
fn flipping_a_door_swaps_its_hinge_side_and_the_din_direction_follows() {
    let fixture = project();
    let before = json_of(&fixture, DOOR);
    let din_before = handing(&fixture);

    let outcome = accepted(&fixture, &flip(&["door-001"], OpeningFlipKind::Hinge));

    let after = json_of(&fixture, DOOR);
    assert_eq!(after["parameters"]["hingeSide"], "right");
    assert_eq!(after["parameters"]["swingSide"], "right");
    let mut expected = before;
    expected["parameters"]["hingeSide"] = json!("right");
    assert_eq!(after, expected, "only the hinge side changes");
    assert_ne!(handing(&fixture), din_before);
    assert_eq!(outcome.changed_records().len(), 1);
}

#[test]
fn changing_the_swing_swaps_the_swing_side_only() {
    let fixture = project();

    accepted(&fixture, &flip(&["door-001"], OpeningFlipKind::Swing));

    let after = json_of(&fixture, DOOR);
    assert_eq!(after["parameters"]["swingSide"], "left");
    assert_eq!(after["parameters"]["hingeSide"], "left");
}

#[test]
fn flipping_a_window_mirrors_its_division_and_swaps_the_hinge_of_every_field() {
    let fixture = project();

    accepted(&fixture, &flip(&["window-001"], OpeningFlipKind::Hinge));

    let division = json_of(&fixture, WINDOW)["parameters"]["division"].clone();
    // The mullion at 0.4 from the left of the frame, 1.18 m wide, now stands 0.4 from the right.
    assert_eq!(
        division["mullions"],
        json!([{ "position": 0.78, "width": 0.08 }])
    );
    // The fields swap places and their hinges: the tilt-and-turn field is now on the left.
    assert_eq!(
        division["fields"],
        json!([[
            { "operation": "tiltTurn", "hinge": "left" },
            { "operation": "turn", "hinge": "right" }
        ]])
    );
}

#[test]
fn flipping_a_window_twice_gives_back_the_file() {
    let fixture = project();
    let before = json_of(&fixture, WINDOW);

    accepted(&fixture, &flip(&["window-001"], OpeningFlipKind::Hinge));
    accepted(&fixture, &flip(&["window-001"], OpeningFlipKind::Hinge));

    assert_eq!(json_of(&fixture, WINDOW), before);
}

#[test]
fn a_window_without_a_division_has_nothing_to_mirror_and_writes_no_file() {
    let fixture = project();
    accepted(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-001".to_string()],
            settings: vec![ParameterSetting {
                key: "division".to_string(),
                value: Some(ParameterValue::Switch(false)),
            }],
        },
    );

    let outcome = accepted(&fixture, &flip(&["window-001"], OpeningFlipKind::Hinge));

    assert!(outcome.changed_records().is_empty());
}

#[test]
fn the_swing_of_a_window_cannot_be_changed_and_nothing_is_written() {
    let fixture = project();

    let error = apply_change(
        fixture.path(),
        &flip(&["window-001"], OpeningFlipKind::Swing),
    )
    .expect_err("a window has no swing");

    assert!(error.to_string().contains("window-001"), "{error}");
}

#[test]
fn an_id_that_is_no_opening_is_an_invalid_change() {
    let fixture = project();

    let error = apply_change(fixture.path(), &flip(&["wall-001"], OpeningFlipKind::Hinge))
        .expect_err("a wall is no opening");

    assert!(error.to_string().contains("wall-001"), "{error}");
}

#[test]
fn the_undo_titles_name_the_flip() {
    let hinge_flip = flip(&["door-001"], OpeningFlipKind::Hinge);
    let hinge = hinge_flip.describe();
    let swing_flip = flip(&["door-001"], OpeningFlipKind::Swing);
    let swing = swing_flip.describe();

    assert_eq!(hinge.title(), "Links/rechts spiegeln");
    assert_eq!(hinge.failure(), "Die Öffnung wurde nicht gespiegelt");
    assert_eq!(swing.title(), "Aufschlag wechseln");
    assert_eq!(swing.failure(), "Der Aufschlag wurde nicht gewechselt");
}

#[test]
fn flipping_a_double_door_swaps_the_hinge_of_the_active_leaf_and_keeps_its_share() {
    let fixture = project();
    accepted(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["door-001".to_string()],
            settings: vec![ParameterSetting {
                key: "doorKind".to_string(),
                value: Some(ParameterValue::Text("double".to_string())),
            }],
        },
    );
    accepted(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["door-001".to_string()],
            settings: vec![number("activeLeafShare", 0.6)],
        },
    );
    let before = json_of(&fixture, DOOR);

    accepted(&fixture, &flip(&["door-001"], OpeningFlipKind::Hinge));

    let after = json_of(&fixture, DOOR);
    assert_eq!(after["parameters"]["hingeSide"], "right");
    let mut expected = before;
    expected["parameters"]["hingeSide"] = json!("right");
    assert_eq!(after, expected, "only the hinge side changes");
    assert_eq!(after["parameters"]["activeLeafShare"], 0.6);
}
