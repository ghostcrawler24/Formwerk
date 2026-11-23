//! „Subblock darf herausragen, muss seinen Host berühren“ (ADR 0018, #432) at Seam A (ADR 0001):
//! a window or door may reach beyond the length and the height of its wall, which is no
//! Validation Error and no Validation Warning but a derived value of the opening, `protrudes`
//! with its directions; only an opening that has no point in common with its wall is the
//! Validation Error `subblockDetached`, which blocks every change that causes it.

use project_kernel::{
    ChangeOutcome, ChangeStatus, CornerMove, NewWall, NewWindow, OpeningAnchor, OpeningMove,
    ParameterSetting, ProjectChange, ProjectSnapshot, Protrusion, ValidationSeverity, WallEnd,
    WallEndRef, WallSide, apply_change, component_module, derive_opening_parameters,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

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

/// An empty project with `wall-001` from (0, 0) to (6, 0), 0.24 m thick and `wall_height`
/// high, and in it `window-001` at 3.0 m, 1.0 m wide and 1.2 m high, its sill 0.9 m above the
/// floor.
fn wall_of_height_with_a_window(wall_height: f64) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    accept(
        &fixture,
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [6.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", wall_height),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    );
    accept(
        &fixture,
        &ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 3.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![
                ParameterSetting::number("width", 1.0),
                ParameterSetting::number("height", 1.2),
                ParameterSetting::number("sillHeight", 0.9),
            ],
        }),
    );
    fixture
}

/// [`wall_of_height_with_a_window`] with a wall 2.8 m high, in which the window lies whole.
fn wall_with_a_window() -> ProjectFixture {
    wall_of_height_with_a_window(2.8)
}

fn snapshot(fixture: &ProjectFixture) -> ProjectSnapshot {
    project_kernel::load_project(fixture.path()).unwrap()
}

/// The directions in which `window-001` reaches beyond its wall, as its typed opening
/// parameters give them.
fn protrusions(fixture: &ProjectFixture) -> Vec<Protrusion> {
    derive_opening_parameters(&snapshot(fixture))
        .into_iter()
        .find(|opening| opening.entity_id() == "window-001")
        .expect("the window has typed opening parameters")
        .protrudes()
        .to_vec()
}

/// The Kennwerte of `window-001` for the overview of the AI.
fn key_values(fixture: &ProjectFixture) -> Value {
    let snapshot = snapshot(fixture);
    let object = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == "window-001")
        .unwrap();
    let json = snapshot
        .record(object.record_path())
        .and_then(|record| record.json())
        .unwrap();
    Value::Object(
        component_module(object.kind())
            .unwrap()
            .key_values(&snapshot, json)
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

/// Asserts that `change` goes through and leaves the project without any diagnostic.
fn assert_goes_through_without_diagnostic(fixture: &ProjectFixture, change: &ProjectChange) {
    let outcome = accept(fixture, change);
    assert_eq!(
        outcome.report().diagnostics().len(),
        0,
        "{:?}",
        outcome.report()
    );
}

/// Asserts that `change` is blocked with the error `subblockDetached` naming `window-001` and
/// its wall `wall-001`, and leaves the files as they were.
fn assert_blocked_as_detached(fixture: &ProjectFixture, change: &ProjectChange) {
    let before = read(fixture, WINDOW_001);
    let wall_before = read(fixture, "objects/wall-001/object.json");

    let outcome = apply_change(fixture.path(), change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    let detached = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .find(|diagnostic| diagnostic.code() == Some("subblockDetached"))
        .unwrap_or_else(|| panic!("{:?}", outcome.report()));
    assert!(
        detached.message().contains("window-001") && detached.message().contains("wall-001"),
        "{}",
        detached.message()
    );
    assert_eq!(read(fixture, WINDOW_001), before);
    assert_eq!(read(fixture, "objects/wall-001/object.json"), wall_before);
}

#[test]
fn a_window_in_a_parapet_wall_of_1_20_m_protrudes_at_the_top_and_is_valid_without_diagnostic() {
    // The head of the window is 2.1 m above the floor, the wall 1.2 m high.
    let fixture = wall_of_height_with_a_window(1.2);

    let report = project_kernel::validate_project(&snapshot(&fixture));

    assert_eq!(report.status(), project_kernel::ValidationStatus::Valid);
    assert_eq!(report.diagnostics().len(), 0, "{report:?}");
    assert_eq!(protrusions(&fixture), vec![Protrusion::Top]);
}

#[test]
fn a_window_within_its_wall_does_not_protrude_and_has_no_key_value_for_it() {
    let fixture = wall_with_a_window();

    assert_eq!(protrusions(&fixture), Vec::new());
    assert_eq!(key_values(&fixture).get("protrudes"), None);
}

#[test]
fn the_key_values_name_the_directions_in_which_a_window_protrudes() {
    let fixture = wall_of_height_with_a_window(1.2);
    accept(
        &fixture,
        &ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 5.8,
        }]),
    );

    assert_eq!(key_values(&fixture)["protrudes"], json!(["top", "end"]));
}

#[test]
fn shortening_the_wall_below_a_window_goes_through_and_the_window_protrudes_at_the_end() {
    let fixture = wall_with_a_window();

    assert_goes_through_without_diagnostic(
        &fixture,
        &ProjectChange::MoveCorner(CornerMove {
            corner: WallEndRef {
                wall_id: "wall-001".to_string(),
                end: WallEnd::End,
            },
            target: [3.2, 0.0],
            connections: Vec::new(),
            bodies: Vec::new(),
            staying: Vec::new(),
        }),
    );
    assert_eq!(protrusions(&fixture), vec![Protrusion::End]);
}

#[test]
fn lowering_the_wall_below_the_head_of_a_window_goes_through_and_it_protrudes_at_the_top() {
    let fixture = wall_with_a_window();

    // The head of the window is 2.1 m above the floor.
    assert_goes_through_without_diagnostic(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![ParameterSetting::number("height", 2.0)],
        },
    );
    assert_eq!(protrusions(&fixture), vec![Protrusion::Top]);
}

#[test]
fn moving_a_window_beyond_the_start_of_the_wall_goes_through_and_it_protrudes_at_the_start() {
    let fixture = wall_with_a_window();

    assert_goes_through_without_diagnostic(
        &fixture,
        &ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 0.2,
        }]),
    );
    assert_eq!(protrusions(&fixture), vec![Protrusion::Start]);
}

#[test]
fn a_window_whole_above_its_wall_is_detached_and_blocks_the_change() {
    let fixture = wall_with_a_window();

    assert_blocked_as_detached(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-001".to_string()],
            settings: vec![ParameterSetting::number("sillHeight", 3.0)],
        },
    );
}

#[test]
fn moving_a_window_whole_beyond_the_end_of_its_wall_is_detached_and_blocks_the_change() {
    let fixture = wall_with_a_window();

    assert_blocked_as_detached(
        &fixture,
        &ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 6.6,
        }]),
    );
}

#[test]
fn a_window_that_touches_the_top_of_its_wall_at_its_edge_is_valid() {
    let fixture = wall_with_a_window();

    // The sill sits on the top of the wall, 2.8 m above the floor.
    assert_goes_through_without_diagnostic(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-001".to_string()],
            settings: vec![ParameterSetting::number("sillHeight", 2.8)],
        },
    );
    assert_eq!(protrusions(&fixture), vec![Protrusion::Top]);
}

#[test]
fn a_window_that_touches_the_end_of_its_wall_at_its_corner_is_valid() {
    let fixture = wall_with_a_window();

    // From 6.0 m to 7.0 m along the axis, touching the end of the wall along its side …
    assert_goes_through_without_diagnostic(
        &fixture,
        &ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 6.5,
        }]),
    );
    // … and then the sill on the top of the wall, touching it only at the corner.
    assert_goes_through_without_diagnostic(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-001".to_string()],
            settings: vec![ParameterSetting::number("sillHeight", 2.8)],
        },
    );
    assert_eq!(
        protrusions(&fixture),
        vec![Protrusion::Top, Protrusion::End]
    );
}

/// The project with `window-001` moved to 7.0 m by hand, so that it no longer touches its
/// wall.
fn project_with_a_detached_window() -> ProjectFixture {
    let fixture = wall_with_a_window();
    let path = fixture.path().join(WINDOW_001);
    let mut record: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    record["parameters"]["opening"]["centerDistanceAlongHost"] = Value::from(7.0);
    std::fs::write(&path, serde_json::to_string_pretty(&record).unwrap()).unwrap();
    fixture
}

#[test]
fn a_project_that_already_has_a_detached_window_opens_and_reports_the_error() {
    let fixture = project_with_a_detached_window();

    let report = project_kernel::validate_project(&snapshot(&fixture));

    assert_eq!(report.status(), project_kernel::ValidationStatus::Invalid);
    assert!(
        report
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("subblockDetached"))
    );
}

#[test]
fn a_detached_window_can_be_mended_by_fitting_moving_or_deleting_it() {
    for change in [
        ProjectChange::FitOpenings(vec!["window-001".to_string()]),
        ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 2.0,
        }]),
        ProjectChange::DeleteObjects(vec!["window-001".to_string()]),
    ] {
        let fixture = project_with_a_detached_window();

        let outcome = accept(&fixture, &change);

        assert!(
            outcome
                .report()
                .diagnostics_of(ValidationSeverity::Error)
                .next()
                .is_none()
        );
    }
}

#[test]
fn a_change_unrelated_to_the_detached_window_stays_blocked_until_it_is_mended() {
    let fixture = project_with_a_detached_window();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::MoveObjects {
            entity_ids: vec!["wall-001".to_string()],
            offset: [0.0, 1.0],
        },
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
}
