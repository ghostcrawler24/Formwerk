//! Die Schiebetür vor der Wand (#442) at Seam A (ADR 0001): the door kind `sliding` with its
//! kind (`surface`), its direction (`slideTo`) and the overlap of its leaf, the fields that
//! apply only to a hinged door and those that apply only to a sliding one, the warning
//! `slideBeyondWall`, the flip of the direction and the clear size, which stays as it was.

use project_kernel::{
    ChangeOutcome, ChangeStatus, DoorKind, NewDoor, NewWall, OpeningAnchor, OpeningFlip,
    OpeningFlipKind, OpeningRehost, ParameterCondition, ParameterSetting, ParameterValue,
    ProjectChange, SlidingKind, ValidationSeverity, WallSide, apply_change,
    derive_opening_parameters, load_project, object_parameters, parameter_list,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const DOOR: &str = "objects/wall-001/door-001.json";

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// An empty project with `wall-001` from (0, 0) to (4, 0), 0.24 m thick and 2.8 m high, and
/// in it `door-001` at `distance` along it, with its anchor at its centre, 0.9 m wide and
/// 2.1 m high, the tool's hinge side `hinge` and swing side `swing`, sliding with
/// `parameters` besides.
fn sliding_door(
    distance: f64,
    hinge: WallSide,
    swing: WallSide,
    parameters: Vec<ParameterSetting>,
) -> (ProjectFixture, ChangeOutcome) {
    let fixture = ProjectFixture::empty_project();
    let wall = apply_change(
        fixture.path(),
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    )
    .unwrap();
    assert_eq!(wall.status(), ChangeStatus::Accepted);
    let mut settings = vec![
        ParameterSetting::number("width", 0.9),
        ParameterSetting::number("height", 2.1),
        text("doorKind", "sliding"),
    ];
    settings.extend(parameters);
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance,
            anchor: OpeningAnchor::Center,
            hinge_side: hinge,
            swing_side: swing,
            parameters: settings,
        }),
    )
    .unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    (fixture, outcome)
}

fn record(fixture: &ProjectFixture) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(DOOR)).unwrap()).unwrap()
}

fn value(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, "door-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of the door"))
        .value
}

fn codes(outcome: &ChangeOutcome, severity: ValidationSeverity) -> Vec<Option<String>> {
    outcome
        .report()
        .diagnostics_of(severity)
        .map(|diagnostic| diagnostic.code().map(str::to_string))
        .collect()
}

fn change(settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["door-001".to_string()],
        settings,
    }
}

fn flip(kind: OpeningFlipKind) -> ProjectChange {
    ProjectChange::FlipOpenings(OpeningFlip {
        entity_ids: vec!["door-001".to_string()],
        flip: kind,
    })
}

#[test]
fn the_fields_of_a_sliding_door_apply_only_to_it_and_those_of_a_hinged_door_not_to_it() {
    let list = parameter_list("door").expect("the door has a parameter list");
    let condition = |key: &str| {
        list.iter()
            .find(|parameter| parameter.key == key)
            .unwrap_or_else(|| panic!("{key} is a parameter of the door"))
            .condition
            .clone()
    };
    let sliding = |negated: bool| {
        Some(ParameterCondition {
            key: "doorKind".to_string(),
            values: vec![Some(ParameterValue::Text("sliding".to_string()))],
            negated,
        })
    };

    for key in ["slidingKind", "slideTo", "overlap"] {
        assert_eq!(condition(key), sliding(false), "{key}");
    }
    for key in [
        "hingeSide",
        "handing",
        "swingSymbol.angle",
        "swingSymbol.arc",
        "swingSymbol.pen",
    ] {
        assert_eq!(condition(key), sliding(true), "{key}");
    }
    // The wall side stays: the leaf runs on the one it is given; only a door into the wall
    // (#443) opens to neither side of it (Review M5.1).
    assert_eq!(
        condition("swingSide"),
        Some(ParameterCondition {
            key: "slidingKind".to_string(),
            values: vec![Some(ParameterValue::Text("pocket".to_string()))],
            negated: true,
        })
    );
    assert_eq!(condition("leaf.kind"), None);
}

#[test]
fn a_new_sliding_door_runs_to_the_side_of_the_tools_hinge_with_an_overlap_and_no_hinge_side() {
    let (fixture, _) = sliding_door(2.0, WallSide::Right, WallSide::Right, Vec::new());

    let parameters = record(&fixture)["parameters"].clone();

    assert_eq!(parameters["doorKind"], json!("sliding"));
    assert_eq!(parameters["slidingKind"], json!("surface"));
    assert_eq!(parameters["slideTo"], json!("right"));
    assert_eq!(parameters["overlap"], json!(0.05));
    assert_eq!(parameters["swingSide"], json!("right"));
    assert!(parameters.get("hingeSide").is_none(), "{parameters}");
    // Nothing of a swing is written either; the leaf kinds are those of the hinged door.
    assert!(parameters.get("swingSymbol").is_none(), "{parameters}");
    assert_eq!(parameters["leaf"]["kind"], json!("plain"));
}

#[test]
fn a_hinge_side_and_a_swing_symbol_are_no_setting_of_a_sliding_door_and_a_slide_is_none_of_a_hinged_one()
 {
    let (fixture, _) = sliding_door(2.0, WallSide::Left, WallSide::Left, Vec::new());

    for key in ["hingeSide", "swingSymbol.angle"] {
        let setting = if key == "hingeSide" {
            text(key, "right")
        } else {
            ParameterSetting::number(key, 45.0)
        };
        let error = apply_change(fixture.path(), &change(vec![setting])).unwrap_err();
        assert!(
            error.to_string().contains(&format!("{key} does not apply")),
            "{error}"
        );
    }
    let hinged = apply_change(
        fixture.path(),
        &change(vec![text("doorKind", "single"), text("slideTo", "right")]),
    )
    .unwrap_err();
    assert!(
        hinged.to_string().contains("slideTo does not apply"),
        "{hinged}"
    );

    // Hinged again, a door has its hinge side, its swing and no overlap.
    let outcome = apply_change(fixture.path(), &change(vec![text("doorKind", "single")])).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        value(&fixture, "hingeSide"),
        Some(ParameterValue::Text("left".to_string()))
    );
}

#[test]
fn the_typed_parts_of_a_sliding_door_give_its_kind_direction_and_overlap() {
    let (fixture, _) = sliding_door(
        2.0,
        WallSide::Left,
        WallSide::Right,
        vec![ParameterSetting::number("overlap", 0.08)],
    );
    let snapshot = load_project(fixture.path()).unwrap();

    let opening = &derive_opening_parameters(&snapshot)[0];

    let parts = opening.door().unwrap();
    assert_eq!(parts.kind(), DoorKind::Sliding);
    let sliding = parts.sliding().expect("a sliding door has its slide");
    assert_eq!(sliding.kind(), SlidingKind::Surface);
    assert_eq!(sliding.slide_to(), WallSide::Left);
    assert_eq!(sliding.overlap(), 0.08);
    // The leaf covers the rough opening and runs its width and its overlap.
    assert_eq!(sliding.travel(0.9), 0.98);
    assert_eq!(parts.swing_side(), WallSide::Right);
}

#[test]
fn the_clear_size_of_a_sliding_door_is_that_of_a_hinged_one_and_a_narrow_one_is_noted() {
    // 0.9 less 1 cm of gap and 5 cm of frame on either side, below the minimum of 0.8 m.
    let (fixture, outcome) = sliding_door(2.0, WallSide::Left, WallSide::Left, Vec::new());

    assert_eq!(
        value(&fixture, "clearWidth"),
        Some(ParameterValue::Number(0.78))
    );
    assert_eq!(
        value(&fixture, "clearHeight"),
        Some(ParameterValue::Number(2.04))
    );
    assert_eq!(
        codes(&outcome, ValidationSeverity::Warning),
        [Some("narrowDoor".to_string())]
    );
}

#[test]
fn a_leaf_that_runs_over_the_end_of_its_wall_is_a_warning_and_no_block() {
    // The leaf covers 0.1 to 1.1 m (the opening 0.15 to 1.05 m and 5 cm of overlap) and runs
    // 0.95 m to the start of the axis, to -0.85 m.
    let (fixture, outcome) = sliding_door(0.6, WallSide::Left, WallSide::Left, Vec::new());
    assert!(
        codes(&outcome, ValidationSeverity::Warning).contains(&Some("slideBeyondWall".into())),
        "{:?}",
        outcome.report().diagnostics()
    );
    let message = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Warning)
        .find(|diagnostic| diagnostic.code() == Some("slideBeyondWall"))
        .unwrap()
        .message()
        .to_string();
    assert_eq!(
        message,
        "door door-001 slides beyond its wall wall-001: its leaf runs from -0.85 m to 1.1 m of 4 m"
    );

    // To the other side it runs inside the wall: the warning is gone, and comes back.
    let outcome = apply_change(fixture.path(), &change(vec![text("slideTo", "right")])).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(
        !codes(&outcome, ValidationSeverity::Warning).contains(&Some("slideBeyondWall".into()))
    );
    let outcome = apply_change(fixture.path(), &flip(OpeningFlipKind::Hinge)).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(codes(&outcome, ValidationSeverity::Warning).contains(&Some("slideBeyondWall".into())));
}

#[test]
fn a_leaf_that_stays_inside_the_wall_has_no_warning() {
    let (_, outcome) = sliding_door(2.0, WallSide::Left, WallSide::Left, Vec::new());
    assert!(
        !codes(&outcome, ValidationSeverity::Warning).contains(&Some("slideBeyondWall".into()))
    );
}

#[test]
fn mirroring_swaps_the_direction_of_a_sliding_door_and_changing_the_swing_its_wall_side() {
    let (fixture, _) = sliding_door(2.0, WallSide::Left, WallSide::Left, Vec::new());

    let outcome = apply_change(fixture.path(), &flip(OpeningFlipKind::Hinge)).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(record(&fixture)["parameters"]["slideTo"], json!("right"));
    assert!(record(&fixture)["parameters"].get("hingeSide").is_none());

    let outcome = apply_change(fixture.path(), &flip(OpeningFlipKind::Swing)).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(record(&fixture)["parameters"]["swingSide"], json!("right"));
    assert_eq!(record(&fixture)["parameters"]["slideTo"], json!("right"));
}

#[test]
fn a_sliding_door_moved_to_a_wall_in_the_opposite_direction_keeps_its_side_in_the_room() {
    let (fixture, _) = sliding_door(2.0, WallSide::Right, WallSide::Left, Vec::new());
    let walled = apply_change(
        fixture.path(),
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [4.0, 3.0],
            end: [0.0, 3.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    )
    .unwrap();
    assert_eq!(walled.status(), ChangeStatus::Accepted);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::RehostOpening(OpeningRehost {
            entity_id: "door-001".to_string(),
            host_ref: "wall-002".to_string(),
            center_distance: 2.0,
        }),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let moved: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture.path().join("objects/wall-002/door-001.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(moved["parameters"]["slideTo"], json!("left"));
    assert_eq!(moved["parameters"]["swingSide"], json!("right"));
}
