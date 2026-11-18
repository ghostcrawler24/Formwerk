//! „Subblock, der nicht in seinen Host passt, ist ein Fehler“ (#352) at Seam A (ADR 0001): a
//! window or door that no longer fits into its wall blocks every change that causes it, and
//! a project that already has one opens with the Validation Error; ADR 0016 supersedes the
//! warning of ADR 0014.

use project_kernel::{
    ChangeOutcome, ChangeStatus, CornerMove, NewWall, NewWindow, OpeningAnchor, OpeningMove,
    ParameterSetting, ProjectChange, ValidationSeverity, WallEnd, WallEndRef, WallSide,
    apply_change,
};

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

/// An empty project with `wall-001` from (0, 0) to (6, 0), 0.24 m thick and 2.8 m high, and
/// in it `window-001` at 3.0 m, 1.0 m wide and 1.2 m high, its sill 0.9 m above the floor.
fn wall_with_a_window() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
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

/// Asserts that `change` is blocked with the error `openingDoesNotFit` naming `window-001`
/// and leaves the files as they were.
fn assert_blocked_by_misfit(fixture: &ProjectFixture, change: &ProjectChange) {
    let before = read(fixture, WINDOW_001);
    let wall_before = read(fixture, "objects/wall-001/object.json");

    let outcome = apply_change(fixture.path(), change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    let misfit = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .find(|diagnostic| diagnostic.code() == Some("openingDoesNotFit"))
        .unwrap_or_else(|| panic!("{:?}", outcome.report()));
    assert!(
        misfit.message().contains("window-001"),
        "{}",
        misfit.message()
    );
    assert_eq!(read(fixture, WINDOW_001), before);
    assert_eq!(read(fixture, "objects/wall-001/object.json"), wall_before);
}

#[test]
fn shortening_the_wall_below_a_window_is_blocked_and_names_the_window() {
    let fixture = wall_with_a_window();

    assert_blocked_by_misfit(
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
}

#[test]
fn lowering_the_wall_below_the_head_of_a_window_is_blocked_and_names_the_window() {
    let fixture = wall_with_a_window();

    // The head of the window is 2.1 m above the floor.
    assert_blocked_by_misfit(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![ParameterSetting::number("height", 2.0)],
        },
    );
}

#[test]
fn moving_a_window_beyond_the_end_of_the_wall_is_blocked_and_names_the_window() {
    let fixture = wall_with_a_window();

    assert_blocked_by_misfit(
        &fixture,
        &ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 5.8,
        }]),
    );
}

/// The project with `window-001` moved to 5.8 m by hand, so that it reaches beyond its wall.
fn project_with_a_misfit() -> ProjectFixture {
    let fixture = wall_with_a_window();
    let path = fixture.path().join(WINDOW_001);
    let mut record: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    record["parameters"]["opening"]["centerDistanceAlongHost"] = serde_json::Value::from(5.8);
    std::fs::write(&path, serde_json::to_string_pretty(&record).unwrap()).unwrap();
    fixture
}

#[test]
fn a_project_that_already_has_a_misfit_opens_and_reports_the_error() {
    let fixture = project_with_a_misfit();

    let snapshot = project_kernel::load_project(fixture.path()).unwrap();
    let report = project_kernel::validate_project(&snapshot);

    assert_eq!(report.status(), project_kernel::ValidationStatus::Invalid);
    assert!(
        report
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("openingDoesNotFit"))
    );
}

#[test]
fn a_misfit_can_be_mended_by_fitting_moving_or_deleting_the_opening() {
    for change in [
        ProjectChange::FitOpenings(vec!["window-001".to_string()]),
        ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 2.0,
        }]),
        ProjectChange::DeleteObjects(vec!["window-001".to_string()]),
    ] {
        let fixture = project_with_a_misfit();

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
fn a_change_unrelated_to_the_misfit_stays_blocked_until_it_is_mended() {
    let fixture = project_with_a_misfit();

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
