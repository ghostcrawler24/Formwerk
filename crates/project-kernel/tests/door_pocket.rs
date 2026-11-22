//! Die Schiebetür in die Wand (#443) at Seam A (ADR 0001): the sliding door of the kind
//! `pocket` runs into a cavity inside its wall beside the opening, the wall pocket
//! (Wandtasche), as long as its leaf and as thick as the leaf and the clearance of the Project
//! Settings on either side. A pocket that overlaps another opening or the pocket of another
//! door (`pocketOverlap`) and a wall not thicker than the pocket (`wallTooThinForPocket`) are
//! errors; a pocket beyond the end of the wall only reaches beyond it (ADR 0018), and „In Wand
//! einpassen“ brings it into the wall.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewDoor, NewWall, NewWindow, OpeningAnchor, ParameterSetting,
    ParameterValue, ProjectChange, Protrusion, SlidingKind, ValidationSeverity, WallSide,
    apply_change, derive_opening_parameters, load_project, parameter_list,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// An empty project with `wall-001` from (0, 0) to (4, 0), `thickness` thick round its axis
/// and 2.8 m high.
fn wall(thickness: f64) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", thickness),
            ],
            connections: Default::default(),
        }),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    fixture
}

/// „Tür anlegen“ of a pocket door 0.9 m wide and 2.1 m high at `distance` along `wall-001`,
/// running to `slide_to` (the hinge side of the tool), with the standard overlap of 5 cm and a
/// leaf 4 cm thick.
fn add_pocket_door(fixture: &ProjectFixture, distance: f64, slide_to: WallSide) -> ChangeOutcome {
    apply_change(
        fixture.path(),
        &ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance,
            anchor: OpeningAnchor::Center,
            hinge_side: slide_to,
            swing_side: WallSide::Left,
            parameters: vec![
                ParameterSetting::number("width", 0.9),
                ParameterSetting::number("height", 2.1),
                text("doorKind", "sliding"),
                text("slidingKind", "pocket"),
            ],
        }),
    )
    .unwrap()
}

/// A window 0.6 m wide and 1.2 m high from 1.0 m above the floor at `distance` along
/// `wall-001`.
fn add_window(fixture: &ProjectFixture, distance: f64) -> ChangeOutcome {
    apply_change(
        fixture.path(),
        &ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![
                ParameterSetting::number("width", 0.6),
                ParameterSetting::number("height", 1.2),
                ParameterSetting::number("sillHeight", 1.0),
            ],
        }),
    )
    .unwrap()
}

fn accepted(outcome: ChangeOutcome) -> ChangeOutcome {
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

/// The codes and messages of the Validation Errors of `outcome`.
fn errors(outcome: &ChangeOutcome) -> Vec<(Option<String>, String)> {
    outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| {
            (
                diagnostic.code().map(str::to_string),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}

fn warning_codes(outcome: &ChangeOutcome) -> Vec<Option<String>> {
    outcome
        .report()
        .diagnostics_of(ValidationSeverity::Warning)
        .map(|diagnostic| diagnostic.code().map(str::to_string))
        .collect()
}

fn door_record(fixture: &ProjectFixture, id: &str) -> Value {
    let path = fixture.path().join(format!("objects/wall-001/{id}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn a_sliding_door_runs_in_front_of_the_wall_or_into_it() {
    let list = parameter_list("door").expect("the door has a parameter list");
    let kind = list
        .iter()
        .find(|parameter| parameter.key == "slidingKind")
        .expect("slidingKind is a parameter of the door");

    let options: Vec<(&str, &str)> = match &kind.kind {
        project_kernel::ParameterKind::Choice(options) => options
            .iter()
            .map(|option| (option.value.as_str(), option.label.as_str()))
            .collect(),
        other => panic!("slidingKind is a choice, not {other:?}"),
    };
    assert_eq!(
        options,
        [("surface", "Vor der Wand"), ("pocket", "In die Wand")]
    );
}

#[test]
fn the_pocket_lies_beside_the_opening_as_long_as_the_leaf_and_as_thick_as_it_and_the_clearance() {
    // The opening from 1.05 to 1.95 m; the leaf 0.95 m (the opening and the overlap of 5 cm into
    // the pocket), 4 cm thick; the clearance 1 cm on either side by default.
    let fixture = wall(0.24);
    accepted(add_pocket_door(&fixture, 1.5, WallSide::Right));
    let snapshot = load_project(fixture.path()).unwrap();

    let opening = &derive_opening_parameters(&snapshot)[0];

    let sliding = opening.door().unwrap().sliding().expect("a sliding door");
    assert_eq!(sliding.kind(), SlidingKind::Pocket);
    // Into the pocket the leaf runs the width of the opening.
    assert_eq!(sliding.travel(0.9), 0.9);
    let pocket = sliding.pocket().expect("a pocket door has a pocket");
    // Along the chord from the end of the opening nearer the start of the axis.
    assert_eq!(pocket.along(), [0.9, 1.85]);
    assert_eq!(pocket.along_in_wall(), Some([0.9, 1.85]));
    // Across the axis in the middle of the wall, 4 cm and 2 × 1 cm.
    assert_eq!(pocket.across(), [-0.03, 0.03]);
    assert!(opening.protrudes().is_empty());

    // To the start of the axis it lies before the opening.
    let fixture = wall(0.24);
    accepted(add_pocket_door(&fixture, 2.5, WallSide::Left));
    let snapshot = load_project(fixture.path()).unwrap();
    let opening = &derive_opening_parameters(&snapshot)[0];
    let pocket = opening.door().unwrap().sliding().unwrap().pocket().unwrap();
    assert_eq!(pocket.along(), [-0.95, 0.0]);
}

#[test]
fn the_clearance_of_the_pocket_comes_from_the_project_settings() {
    let fixture = wall(0.24);
    accepted(add_pocket_door(&fixture, 1.5, WallSide::Right));
    let before = load_project(fixture.path()).unwrap();
    let key_before = derive_opening_parameters(&before)[0]
        .metadata()
        .cache_key()
        .to_string();

    accepted(
        apply_change(
            fixture.path(),
            &ProjectChange::ChangeProjectSettings(vec![ParameterSetting::number(
                "pocketClearance",
                0.02,
            )]),
        )
        .unwrap(),
    );

    let snapshot = load_project(fixture.path()).unwrap();
    let opening = &derive_opening_parameters(&snapshot)[0];
    let pocket = opening.door().unwrap().sliding().unwrap().pocket().unwrap();
    assert_eq!(pocket.across(), [-0.04, 0.04]);
    // Its body and that of its wall follow the clearance.
    assert_ne!(opening.metadata().cache_key(), key_before);
    let settings = project_kernel::project_settings(&snapshot);
    assert_eq!(settings.pocket_clearance, 0.02);
}

#[test]
fn a_wall_not_thicker_than_the_pocket_is_an_error_that_blocks() {
    // The pocket is 6 cm thick.
    let thin = wall(0.06);
    let outcome = add_pocket_door(&thin, 1.5, WallSide::Right);

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        errors(&outcome),
        [(
            Some("wallTooThinForPocket".to_string()),
            "door door-001 needs a pocket 0.06 m thick in its wall wall-001, which is only 0.06 m thick"
                .to_string()
        )]
    );

    accepted(add_pocket_door(&wall(0.07), 1.5, WallSide::Right));
}

#[test]
fn a_pocket_that_overlaps_another_opening_or_its_pocket_is_an_error_that_blocks() {
    // The pocket from 1.95 to 2.9 m along the wall and up to 2.1 m; the window from 2.5 to
    // 3.1 m and from 1.0 to 2.2 m.
    let fixture = wall(0.24);
    accepted(add_window(&fixture, 2.8));
    let outcome = add_pocket_door(&fixture, 1.5, WallSide::Right);

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        errors(&outcome),
        [(
            Some("pocketOverlap".to_string()),
            "the pocket of door door-001 overlaps window opening window-001".to_string()
        )]
    );

    // Running to the other side its pocket, from 0.1 to 1.05 m, keeps clear of the window.
    accepted(add_pocket_door(&fixture, 1.5, WallSide::Left));

    let fixture = wall(0.24);
    accepted(add_pocket_door(&fixture, 1.5, WallSide::Right));
    // The second door from 3.05 to 3.95 m, its pocket from 2.1 to 3.05 m into the first one's.
    let outcome = add_pocket_door(&fixture, 3.5, WallSide::Left);
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        errors(&outcome),
        [(
            Some("pocketOverlap".to_string()),
            "the pocket of door door-002 overlaps the pocket of door door-001".to_string()
        )]
    );
}

#[test]
fn a_pocket_beyond_the_end_of_the_wall_only_reaches_beyond_it() {
    // The opening from 2.55 to 3.45 m, its pocket from 3.45 to 4.4 m of the 4 m wall.
    let fixture = wall(0.24);
    let outcome = accepted(add_pocket_door(&fixture, 3.0, WallSide::Right));

    assert!(errors(&outcome).is_empty());
    // Its leaf runs into the pocket, not beyond the wall in front of it.
    assert!(
        !warning_codes(&outcome).contains(&Some("slideBeyondWall".to_string())),
        "{:?}",
        outcome.report().diagnostics()
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let opening = &derive_opening_parameters(&snapshot)[0];
    assert_eq!(opening.protrudes(), [Protrusion::End]);
    let pocket = opening.door().unwrap().sliding().unwrap().pocket().unwrap();
    assert_eq!(pocket.along(), [0.9, 1.85]);
    assert_eq!(pocket.along_in_wall(), Some([0.9, 1.45]));
}

#[test]
fn fitting_a_pocket_door_into_its_wall_brings_its_pocket_into_it() {
    let fixture = wall(0.24);
    accepted(add_pocket_door(&fixture, 3.0, WallSide::Right));

    accepted(
        apply_change(
            fixture.path(),
            &ProjectChange::FitOpenings(vec!["door-001".to_string()]),
        )
        .unwrap(),
    );

    // Opening and pocket, 1.85 m together, end at the end of the wall: the opening from 2.15 m.
    let door = door_record(&fixture, "door-001");
    assert_eq!(
        door["parameters"]["opening"]["centerDistanceAlongHost"],
        2.6
    );
    assert_eq!(door["parameters"]["opening"]["width"], 0.9);
    let snapshot = load_project(fixture.path()).unwrap();
    assert!(
        derive_opening_parameters(&snapshot)[0]
            .protrudes()
            .is_empty()
    );

    // A wall shorter than opening and pocket together shrinks the opening so that both fit.
    let fixture = ProjectFixture::empty_project();
    accepted(
        apply_change(
            fixture.path(),
            &ProjectChange::CreateWall(NewWall {
                base_storey: "storey-ground".to_string(),
                start: [0.0, 0.0],
                end: [1.5, 0.0],
                parameters: vec![
                    ParameterSetting::number("height", 2.8),
                    ParameterSetting::number("thickness", 0.24),
                ],
                connections: Default::default(),
            }),
        )
        .unwrap(),
    );
    accepted(add_pocket_door(&fixture, 0.5, WallSide::Right));
    accepted(
        apply_change(
            fixture.path(),
            &ProjectChange::FitOpenings(vec!["door-001".to_string()]),
        )
        .unwrap(),
    );
    // 2 × width + overlap = 1.5 m: the opening 0.725 m wide from the start of the wall.
    let door = door_record(&fixture, "door-001");
    assert_eq!(door["parameters"]["opening"]["width"], 0.725);
    assert_eq!(
        door["parameters"]["opening"]["centerDistanceAlongHost"],
        0.3625
    );
}

#[test]
fn a_pocket_door_has_no_swing_side() {
    let fixture = wall(0.24);
    accepted(add_pocket_door(&fixture, 1.5, WallSide::Right));
    let change_to = |settings: Vec<ParameterSetting>| ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["door-001".to_string()],
        settings,
    };

    // It runs inside the wall and opens to neither side of it.
    let error = apply_change(fixture.path(), &change_to(vec![text("swingSide", "right")]))
        .expect_err("the swing side does not apply to a pocket door");
    assert!(
        error.to_string().contains("swingSide does not apply"),
        "{error}"
    );

    // In front of the wall it runs on its swing side again.
    accepted(
        apply_change(
            fixture.path(),
            &change_to(vec![
                text("slidingKind", "surface"),
                text("swingSide", "right"),
            ]),
        )
        .unwrap(),
    );
    assert_eq!(
        door_record(&fixture, "door-001")["parameters"]["swingSide"],
        "right"
    );
}
