//! „In Wand einpassen“ (#347) at Seam A (ADR 0001): an opening that reaches beyond its wall
//! is shifted into it, and shrunk only where shifting does not reach; the hint „schmale Tür“
//! reports a clear width below `minimumDoorClearWidth` of the Project Settings.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewDoor, NewWall, NewWindow, OpeningAnchor, ParameterSetting,
    ParameterValue, ProjectChange, ValidationSeverity, WallSide, apply_change,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WINDOW_001: &str = "objects/wall-001/window-001.json";
const WINDOW_002: &str = "objects/wall-001/window-002.json";
const DOOR_001: &str = "objects/wall-001/door-001.json";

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

/// An empty project with `wall-001` from (0, 0) to (6, 0), 0.24 m thick and 2.8 m high.
fn one_wall() -> ProjectFixture {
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
    fixture
}

/// Writes `values` (JSON pointer, value) into the record at `path`, as a hand edit does:
/// since #352 no change creates an opening that reaches beyond its wall.
fn patch(fixture: &ProjectFixture, path: &str, values: &[(&str, f64)]) {
    let mut record = json(fixture, path);
    for (pointer, value) in values {
        *record.pointer_mut(pointer).unwrap() = Value::from(*value);
    }
    std::fs::write(
        fixture.path().join(path),
        serde_json::to_string_pretty(&record).unwrap(),
    )
    .unwrap();
}

/// The next free file of a window or door in `wall-001`, e.g. `window-002.json`.
fn next_path(fixture: &ProjectFixture, kind: &str) -> String {
    (1..)
        .map(|number| format!("objects/wall-001/{kind}-{number:03}.json"))
        .find(|path| !fixture.path().join(path).exists())
        .unwrap()
}

/// A window with its centre at `centre` in `wall-001`, `width` wide and `height` high, its
/// sill at `sill`; it may reach beyond the wall (written by hand, see [`patch`]).
fn add_window(fixture: &ProjectFixture, centre: f64, width: f64, height: f64, sill: f64) {
    let path = next_path(fixture, "window");
    let exact = ProjectChange::CreateWindow(NewWindow {
        host_ref: "wall-001".to_string(),
        distance: centre,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: vec![
            ParameterSetting::number("width", width),
            ParameterSetting::number("height", height),
            ParameterSetting::number("sillHeight", sill),
        ],
    });
    if apply_change(fixture.path(), &exact).unwrap().status() == ChangeStatus::Accepted {
        return;
    }
    // An opening that does not fit is no change since #352. Another one that is there already
    // (and does not fit) is the template, else a small window in a free place is made first.
    let template = "objects/wall-001/window-001.json";
    if fixture.path().join(template).exists() {
        let mut record = json(fixture, template);
        record["id"] = Value::from(format!("window-{:03}", next_number(&path)));
        std::fs::write(
            fixture.path().join(&path),
            serde_json::to_string_pretty(&record).unwrap(),
        )
        .unwrap();
    } else {
        let created = (1..12).map(|step| f64::from(step) * 0.5).any(|free| {
            let outcome = apply_change(fixture.path(), &create_window_at(free)).unwrap();
            outcome.status() == ChangeStatus::Accepted
        });
        assert!(created, "a free place in the wall");
    }
    patch(
        fixture,
        &path,
        &[
            ("/parameters/opening/centerDistanceAlongHost", centre),
            ("/parameters/opening/width", width),
            ("/parameters/opening/height", height),
            ("/parameters/sillHeight", sill),
        ],
    );
}

/// The number in a path like `objects/wall-001/window-002.json`.
fn next_number(path: &str) -> u32 {
    path.trim_end_matches(".json")
        .rsplit('-')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn create_window_at(centre: f64) -> ProjectChange {
    ProjectChange::CreateWindow(NewWindow {
        host_ref: "wall-001".to_string(),
        distance: centre,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: vec![
            ParameterSetting::number("width", 0.2),
            ParameterSetting::number("height", 0.2),
            ParameterSetting::number("sillHeight", 0.1),
        ],
    })
}

/// A door 2.1 m high with its centre at `centre` in `wall-001` and `width` wide, with the
/// standard frame (5 cm) and installation gap (1 cm); it may reach beyond the wall (see
/// [`patch`]). The outcome is that of the change that created it.
fn add_door(fixture: &ProjectFixture, centre: f64, width: f64) -> ChangeOutcome {
    let path = next_path(fixture, "door");
    let create = |distance: f64, width: f64| {
        ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: vec![
                ParameterSetting::number("width", width),
                ParameterSetting::number("height", 2.1),
            ],
        })
    };
    let fits = centre - width / 2.0 >= 0.0 && centre + width / 2.0 <= 6.0;
    if fits {
        return accept(fixture, &create(centre, width));
    }
    let outcome = accept(fixture, &create(3.0, 0.5));
    patch(
        fixture,
        &path,
        &[
            ("/parameters/opening/centerDistanceAlongHost", centre),
            ("/parameters/opening/width", width),
        ],
    );
    outcome
}

fn fit(ids: &[&str]) -> ProjectChange {
    ProjectChange::FitOpenings(ids.iter().map(|id| id.to_string()).collect())
}

/// Centre, width, height and sill of the window at `path`.
fn window_values(fixture: &ProjectFixture, path: &str) -> [f64; 4] {
    let json = json(fixture, path);
    let opening = &json["parameters"]["opening"];
    [
        opening["centerDistanceAlongHost"].as_f64().unwrap(),
        opening["width"].as_f64().unwrap(),
        opening["height"].as_f64().unwrap(),
        json["parameters"]["sillHeight"].as_f64().unwrap(),
    ]
}

fn warnings_of(outcome: &ChangeOutcome, code: &str) -> usize {
    outcome
        .report()
        .diagnostics_of(ValidationSeverity::Warning)
        .filter(|diagnostic| diagnostic.code() == Some(code))
        .count()
}

#[test]
fn a_window_beyond_the_end_of_the_wall_is_shifted_and_keeps_its_size() {
    let fixture = one_wall();
    add_window(&fixture, 5.8, 1.0, 1.2, 0.9);

    let outcome = accept(&fixture, &fit(&["window-001"]));

    assert_eq!(window_values(&fixture, WINDOW_001), [5.5, 1.0, 1.2, 0.9]);
    assert_eq!(warnings_of(&outcome, "openingDoesNotFit"), 0);
    assert_eq!(outcome.changed_records().len(), 1);
}

#[test]
fn a_window_before_the_start_of_the_wall_is_shifted_to_the_start() {
    let fixture = one_wall();
    add_window(&fixture, 0.2, 1.0, 1.2, 0.9);

    accept(&fixture, &fit(&["window-001"]));

    assert_eq!(window_values(&fixture, WINDOW_001)[0], 0.5);
}

#[test]
fn a_window_wider_than_the_wall_is_shrunk_to_it_round_the_middle_of_the_wall() {
    let fixture = one_wall();
    add_window(&fixture, 5.0, 7.0, 1.2, 0.9);

    let outcome = accept(&fixture, &fit(&["window-001"]));

    assert_eq!(window_values(&fixture, WINDOW_001), [3.0, 6.0, 1.2, 0.9]);
    assert_eq!(warnings_of(&outcome, "openingDoesNotFit"), 0);
}

#[test]
fn a_window_too_high_for_the_wall_is_shifted_down_and_one_taller_than_it_is_shrunk() {
    let fixture = one_wall();
    add_window(&fixture, 1.5, 1.0, 2.2, 0.9);
    add_window(&fixture, 4.5, 1.0, 3.5, 0.5);

    let outcome = accept(&fixture, &fit(&["window-001", "window-002"]));

    assert_eq!(window_values(&fixture, WINDOW_001), [1.5, 1.0, 2.2, 0.6]);
    assert_eq!(window_values(&fixture, WINDOW_002), [4.5, 1.0, 2.8, 0.0]);
    assert_eq!(warnings_of(&outcome, "openingDoesNotFit"), 0);
}

/// A window 1.0 m wide at 3.0 m with the anchor at the top: `headHeight` fixes it, its height
/// is `height`.
fn add_window_anchored_at_top(fixture: &ProjectFixture, head: f64, height: f64) {
    let path = next_path(fixture, "window");
    accept(
        fixture,
        &ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 3.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![
                ParameterSetting::number("width", 1.0),
                ParameterSetting::number("height", 0.5),
                ParameterSetting {
                    key: "heightAnchor".to_string(),
                    value: Some(ParameterValue::Text("top".to_string())),
                },
                ParameterSetting::number("headHeight", 1.5),
            ],
        }),
    );
    patch(
        fixture,
        &path,
        &[
            ("/parameters/opening/height", height),
            ("/parameters/headHeight", head),
        ],
    );
}

#[test]
fn with_the_anchor_at_the_top_the_head_height_is_shifted_down_and_the_anchor_stays() {
    let fixture = one_wall();
    add_window_anchored_at_top(&fixture, 3.1, 1.2);

    let outcome = accept(&fixture, &fit(&["window-001"]));

    let window = json(&fixture, WINDOW_001);
    assert_eq!(window["parameters"]["heightAnchor"], "top");
    assert_eq!(window["parameters"]["headHeight"], 2.8);
    assert_eq!(window["parameters"]["opening"]["height"], 1.2);
    assert_eq!(warnings_of(&outcome, "openingDoesNotFit"), 0);
}

#[test]
fn with_the_anchor_at_the_top_a_window_taller_than_the_wall_is_shrunk_to_the_wall() {
    let fixture = one_wall();
    add_window_anchored_at_top(&fixture, 3.5, 3.4);

    let outcome = accept(&fixture, &fit(&["window-001"]));

    let window = json(&fixture, WINDOW_001);
    assert_eq!(window["parameters"]["headHeight"], 2.8);
    assert_eq!(window["parameters"]["opening"]["height"], 2.8);
    assert_eq!(warnings_of(&outcome, "openingDoesNotFit"), 0);
}

#[test]
fn an_opening_that_fits_stays_as_it_is() {
    let fixture = one_wall();
    add_window(&fixture, 3.0, 1.0, 1.2, 0.9);

    let outcome = accept(&fixture, &fit(&["window-001"]));

    assert!(outcome.changed_records().is_empty());
}

#[test]
fn a_fit_into_another_opening_is_blocked_and_the_files_stay() {
    let fixture = one_wall();
    add_window(&fixture, 4.8, 1.0, 1.2, 0.9);
    add_window(&fixture, 6.2, 1.0, 1.2, 0.9);
    let before = json(&fixture, WINDOW_002);

    let outcome = apply_change(fixture.path(), &fit(&["window-002"])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("openingsOverlap"))
    );
    assert_eq!(json(&fixture, WINDOW_002), before);
}

#[test]
fn no_opening_and_an_id_that_is_no_window_or_door_are_invalid_changes() {
    let fixture = one_wall();
    add_window(&fixture, 3.0, 1.0, 1.2, 0.9);
    for change in [fit(&[]), fit(&["wall-001"]), fit(&["window-009"])] {
        assert!(apply_change(fixture.path(), &change).is_err());
    }
}

#[test]
fn a_door_beyond_the_end_of_the_wall_is_shifted_too() {
    let fixture = one_wall();
    add_door(&fixture, 5.8, 1.0);

    accept(&fixture, &fit(&["door-001"]));

    let door = json(&fixture, DOOR_001);
    assert_eq!(
        door["parameters"]["opening"]["centerDistanceAlongHost"],
        5.5
    );
}

/// The clear width of a door 0.9 m wide: 0.9 − 2 · (0.01 + 0.05).
const CLEAR_OF_0_9: f64 = 0.78;

#[test]
fn a_door_whose_clear_width_is_below_the_standard_minimum_gets_a_hint() {
    let narrow = one_wall();
    let wide = one_wall();

    // 0.78 m clear is below the standard minimum of 0.80 m, 0.88 m clear is not.
    assert_eq!(warnings_of(&add_door(&narrow, 3.0, 0.9), "narrowDoor"), 1);
    assert_eq!(warnings_of(&add_door(&wide, 3.0, 1.0), "narrowDoor"), 0);
}

#[test]
fn the_minimum_clear_width_comes_from_the_project_settings_and_equal_is_enough() {
    let fixture = one_wall();
    add_door(&fixture, 3.0, 0.9);
    let minimum = |value: f64| {
        accept(
            &fixture,
            &ProjectChange::ChangeProjectSettings(vec![ParameterSetting::number(
                "minimumDoorClearWidth",
                value,
            )]),
        )
    };

    assert_eq!(warnings_of(&minimum(0.7), "narrowDoor"), 0);
    assert_eq!(warnings_of(&minimum(CLEAR_OF_0_9), "narrowDoor"), 0);
    assert_eq!(warnings_of(&minimum(0.79), "narrowDoor"), 1);
}

#[test]
fn the_hint_is_a_warning_of_its_own_kind_and_not_a_misfit() {
    let fixture = one_wall();

    let outcome = add_door(&fixture, 3.0, 0.9);

    assert_eq!(warnings_of(&outcome, "narrowDoor"), 1);
    assert_eq!(warnings_of(&outcome, "openingDoesNotFit"), 0);
}
