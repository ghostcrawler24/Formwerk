//! Eckfenster (#440, Spec #431 *Eckfenster*) at Seam A (ADR 0001): a window with
//! `parameters.corner` runs over the L corner at one end of its wall into the partner wall,
//! which the kernel computes from the connection and never stores. The second leg is cut out
//! of the partner wall, which carries it among its openings and in its cache key; the checks
//! `cornerWithoutConnection`, `cornerWindowNotAtCorner` and `openingsOverlap` against the
//! openings of the partner wall block the changes that cause them, with the window named. The
//! expected values are worked by hand.

use project_kernel::{
    ChangeOutcome, ChangeStatus, CornerMove, NewWall, NewWindow, OpeningAnchor, OpeningMove,
    OpeningParameters, ParameterSetting, ParameterValue, ProjectChange, ProjectSnapshot,
    ValidationSeverity, WallConnections, WallEnd, WallEndRef, WallSide, apply_change,
    derive_opening_parameters, derive_project_outputs, derive_wall_parameters, load_project,
    validate_project,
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

fn snapshot(fixture: &ProjectFixture) -> ProjectSnapshot {
    load_project(fixture.path()).unwrap()
}

fn switch(key: &str, on: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(on)),
    }
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// „Wand anlegen“ on the ground Storey, 2.8 m high and 0.24 m thick, connected by `connections`.
fn wall(start: [f64; 2], end: [f64; 2], connections: WallConnections) -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections,
    })
}

/// An empty project with `wall-001` from (0, 0) to (4, 0) and `wall-002` from (4, 0) to
/// (4, 3), the end of the first connected to the start of the second (an L corner); the room
/// lies to their left, outside to their right.
fn corner() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    accept(&fixture, &wall([0.0, 0.0], [4.0, 0.0], Default::default()));
    accept(
        &fixture,
        &wall(
            [4.0, 0.0],
            [4.0, 3.0],
            WallConnections {
                start: vec![WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                }],
                ..WallConnections::default()
            },
        ),
    );
    fixture
}

/// „Fenster anlegen“ in `wall-001` with its centre `distance` along it, 1.0 m wide and
/// 1.25 m high, its sill 0.9 m above the floor, outside to the right, with `parameters`.
fn create_window(distance: f64, parameters: Vec<ParameterSetting>) -> ProjectChange {
    let mut settings = vec![
        ParameterSetting::number("width", 1.0),
        ParameterSetting::number("height", 1.25),
        ParameterSetting::number("sillHeight", 0.9),
    ];
    settings.extend(parameters);
    ProjectChange::CreateWindow(NewWindow {
        host_ref: "wall-001".to_string(),
        distance,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Right,
        parameters: settings,
    })
}

/// The corner of a corner window at the end of its wall, its second leg 0.8 m wide, with a
/// corner post 0.1 m wide.
fn corner_settings() -> Vec<ParameterSetting> {
    vec![
        switch("corner", true),
        text("corner.end", "end"),
        ParameterSetting::number("corner.legWidth", 0.8),
        switch("corner.post", true),
        ParameterSetting::number("corner.post.width", 0.1),
    ]
}

/// [`corner`] with `window-001` as a corner window at its end: its own leg from 3.0 to 4.0
/// along `wall-001`, the second leg 0.8 m up `wall-002`.
fn corner_window() -> ProjectFixture {
    let fixture = corner();
    accept(&fixture, &create_window(3.5, corner_settings()));
    fixture
}

fn record(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

/// The typed opening parameters of `window-001`.
fn window(fixture: &ProjectFixture) -> OpeningParameters {
    derive_opening_parameters(&snapshot(fixture))
        .into_iter()
        .find(|opening| opening.entity_id() == "window-001")
        .expect("the window has typed opening parameters")
}

/// The openings the wall `wall_id` cuts out of itself.
fn openings_of(fixture: &ProjectFixture, wall_id: &str) -> Vec<OpeningParameters> {
    derive_wall_parameters(&snapshot(fixture))
        .into_iter()
        .find(|wall| wall.entity_id() == wall_id)
        .expect("the wall has typed parameters")
        .openings()
        .to_vec()
}

/// Asserts that `change` is blocked with an error of the code `code` naming `window-001`, and
/// leaves its record as it was.
fn assert_blocked_with(fixture: &ProjectFixture, change: &ProjectChange, code: &str) {
    let before = read(fixture, WINDOW_001);

    let outcome = apply_change(fixture.path(), change).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Blocked,
        "{:?}",
        outcome.report()
    );
    assert!(outcome.changed_records().is_empty());
    let error = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .find(|diagnostic| diagnostic.code() == Some(code))
        .unwrap_or_else(|| panic!("{:?}", outcome.report()));
    assert!(
        error.message().contains("window-001"),
        "{}",
        error.message()
    );
    assert_eq!(read(fixture, WINDOW_001), before);
}

fn assert_near(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1.5e-6,
        "{what}: {actual} is not near {expected}"
    );
}

#[test]
fn a_corner_window_at_a_connected_corner_is_valid_and_keeps_its_corner_in_the_record() {
    let fixture = corner_window();

    let report = validate_project(&snapshot(&fixture));

    assert_eq!(report.diagnostics().len(), 0, "{report:?}");
    assert_eq!(
        record(&fixture, WINDOW_001)["parameters"]["corner"],
        json!({"end": "end", "legWidth": 0.8, "post": {"width": 0.1}})
    );
}

#[test]
fn an_all_glass_corner_stores_its_post_as_null() {
    let fixture = corner();
    let mut settings = corner_settings();
    settings.truncate(3);
    settings.push(switch("corner.post", false));

    accept(&fixture, &create_window(3.5, settings));

    assert_eq!(
        record(&fixture, WINDOW_001)["parameters"]["corner"]["post"],
        Value::Null
    );
    assert_eq!(validate_project(&snapshot(&fixture)).diagnostics().len(), 0);
}

#[test]
fn the_partner_wall_cuts_the_second_leg_measured_from_the_crossing_of_the_axes() {
    let fixture = corner_window();

    let legs = openings_of(&fixture, "wall-002");

    assert_eq!(legs.len(), 1);
    let leg = &legs[0];
    assert_eq!(leg.entity_id(), "window-001");
    assert_eq!(leg.host_id(), "wall-002");
    assert_eq!(leg.ends(), [[4.0, 0.0], [4.0, 0.8]]);
    assert_near(leg.bottom(), 0.9, "bottom");
    assert_near(leg.top(), 2.15, "top");
    // Outside to the right of wall-001 lies outside of the corner; so does the right of wall-002.
    assert_eq!(leg.exterior_side(), Some(WallSide::Right));
    let corner = window(&fixture);
    let corner = corner.corner().expect("the window is a corner window");
    assert_eq!(corner.partner_id(), "wall-002");
    assert_eq!(corner.post(), Some(0.1));
    assert_eq!(
        openings_of(&fixture, "wall-001")[0].ends(),
        [[3.0, 0.0], [4.0, 0.0]]
    );
}

#[test]
fn a_corner_window_without_a_connection_at_its_end_is_blocked_as_corner_without_connection() {
    let fixture = ProjectFixture::empty_project();
    accept(&fixture, &wall([0.0, 0.0], [4.0, 0.0], Default::default()));
    accept(&fixture, &wall([4.0, 0.0], [4.0, 3.0], Default::default()));

    let outcome = apply_change(fixture.path(), &create_window(3.5, corner_settings())).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let error = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .find(|diagnostic| diagnostic.code() == Some("cornerWithoutConnection"))
        .unwrap_or_else(|| panic!("{:?}", outcome.report()));
    assert!(error.message().contains("wall-001"), "{}", error.message());
}

#[test]
fn a_corner_window_at_a_t_joint_is_a_corner_without_connection() {
    let fixture = ProjectFixture::empty_project();
    accept(&fixture, &wall([4.0, -2.0], [4.0, 3.0], Default::default()));
    accept(
        &fixture,
        &wall(
            [0.0, 0.0],
            [4.0, 0.0],
            WallConnections {
                end_on_body: vec!["wall-001".to_string()],
                ..WallConnections::default()
            },
        ),
    );
    let window = ProjectChange::CreateWindow(NewWindow {
        host_ref: "wall-002".to_string(),
        distance: 3.5,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Right,
        parameters: [
            vec![
                ParameterSetting::number("width", 1.0),
                ParameterSetting::number("height", 1.25),
            ],
            corner_settings(),
        ]
        .concat(),
    });

    let outcome = apply_change(fixture.path(), &window).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.code() == Some("cornerWithoutConnection")),
        "{:?}",
        outcome.report()
    );
}

#[test]
fn a_curved_partner_wall_is_a_corner_without_connection() {
    let fixture = corner_window();

    assert_blocked_with(
        &fixture,
        &ProjectChange::CurveWall(project_kernel::WallCurve {
            wall_id: "wall-002".to_string(),
            through: [4.5, 1.5],
        }),
        "cornerWithoutConnection",
    );
}

#[test]
fn moving_a_corner_window_along_its_wall_is_blocked_as_not_at_the_corner() {
    let fixture = corner_window();

    assert_blocked_with(
        &fixture,
        &ProjectChange::MoveOpenings(vec![OpeningMove {
            entity_id: "window-001".to_string(),
            center_distance: 3.0,
        }]),
        "cornerWindowNotAtCorner",
    );
}

#[test]
fn deleting_the_partner_wall_is_blocked_with_the_corner_window_named() {
    let fixture = corner_window();

    assert_blocked_with(
        &fixture,
        &ProjectChange::DeleteObjects(vec!["wall-002".to_string()]),
        "cornerWithoutConnection",
    );
}

#[test]
fn dissolving_the_corner_is_blocked_with_the_corner_window_named() {
    let fixture = corner_window();

    // The start of wall-002 goes away from the corner, wall-001 stays: the L dissolves.
    assert_blocked_with(
        &fixture,
        &ProjectChange::MoveCorner(CornerMove {
            corner: WallEndRef {
                wall_id: "wall-002".to_string(),
                end: WallEnd::Start,
            },
            target: [5.0, 0.5],
            connections: Vec::new(),
            bodies: Vec::new(),
            staying: vec!["wall-001".to_string()],
        }),
        "cornerWithoutConnection",
    );
}

#[test]
fn a_thicker_partner_wall_keeps_the_corner_window_valid_and_changes_what_is_derived() {
    let fixture = corner_window();
    let before = window(&fixture);

    let outcome = accept(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-002".to_string()],
            settings: vec![ParameterSetting::number("thickness", 0.36)],
        },
    );

    assert_eq!(
        outcome.report().diagnostics().len(),
        0,
        "{:?}",
        outcome.report()
    );
    let after = window(&fixture);
    // The legs stay where they are on the axes ...
    assert_eq!(after.ends(), before.ends());
    let leg = |opening: &OpeningParameters| opening.corner().unwrap().leg().unwrap().clone();
    assert_eq!(leg(&after).ends(), leg(&before).ends());
    // ... the hole of the second leg goes through the thicker wall.
    assert_eq!(leg(&before).wall_faces(), [-0.12, 0.12]);
    assert_eq!(leg(&after).wall_faces(), [-0.18, 0.18]);
    assert_ne!(after.metadata().cache_key(), before.metadata().cache_key());
}

#[test]
fn a_leg_that_reaches_beyond_the_partner_wall_is_allowed() {
    let fixture = corner_window();

    let outcome = accept(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-001".to_string()],
            settings: vec![ParameterSetting::number("corner.legWidth", 3.5)],
        },
    );

    assert_eq!(
        outcome.report().diagnostics().len(),
        0,
        "{:?}",
        outcome.report()
    );
}

#[test]
fn an_opening_of_the_partner_wall_in_the_second_leg_is_blocked_as_overlap() {
    let fixture = corner_window();
    let window_002 = ProjectChange::CreateWindow(NewWindow {
        host_ref: "wall-002".to_string(),
        distance: 0.5,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Right,
        parameters: vec![
            ParameterSetting::number("width", 0.6),
            ParameterSetting::number("height", 1.25),
            ParameterSetting::number("sillHeight", 0.9),
        ],
    });

    let outcome = apply_change(fixture.path(), &window_002).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let overlap = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .find(|diagnostic| diagnostic.code() == Some("openingsOverlap"))
        .unwrap_or_else(|| panic!("{:?}", outcome.report()));
    assert!(
        overlap.message().contains("window-002") && overlap.message().contains("window-001"),
        "{}",
        overlap.message()
    );
}

#[test]
fn an_empty_window_cannot_be_a_corner_window() {
    let fixture = corner();
    let mut settings = corner_settings();
    settings.push(text("windowKind", "empty"));

    let outcome = apply_change(fixture.path(), &create_window(3.5, settings)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.message().contains("corner")),
        "{:?}",
        outcome.report()
    );
}

#[test]
fn the_partner_wall_changes_its_cache_key_with_the_corner_window() {
    let fixture = corner_window();
    let key = |fixture: &ProjectFixture| {
        derive_wall_parameters(&snapshot(fixture))
            .into_iter()
            .find(|wall| wall.entity_id() == "wall-002")
            .unwrap()
            .metadata()
            .cache_key()
            .to_string()
    };
    let before = key(&fixture);

    accept(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-001".to_string()],
            settings: vec![ParameterSetting::number("corner.legWidth", 0.9)],
        },
    );

    assert_ne!(key(&fixture), before);
}

#[test]
fn the_quantities_of_a_corner_window_count_both_legs() {
    let fixture = corner_window();
    let snapshot = snapshot(&fixture);
    let outputs = derive_project_outputs(&snapshot);
    let quantities = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "window-001")
        .unwrap()
        .quantities()
        .clone();

    // Along the axes 1.0 m and 0.8 m, 1.25 m high.
    assert_near(quantities["roughWidth"], 1.8, "roughWidth");
    assert_near(quantities["roughArea"], 1.8 * 1.25, "roughArea");
    // Each leg's frame runs from its gap of 1 cm at the far end to the crossing of the axes,
    // 7 cm wide there and at the head and bottom, half the post (5 cm) at the corner: glass
    // 0.87 × 1.09 m in the own leg and 0.67 × 1.09 m in the second.
    assert_near(quantities["glassArea"], (0.87 + 0.67) * 1.09, "glassArea");
}

#[test]
fn the_frame_of_each_leg_of_a_corner_window_has_its_gap_at_the_far_end_only() {
    let fixture = corner_window();
    let snapshot = snapshot(&fixture);

    // The own leg, 1.0 m wide and 1.25 m high, with a gap of 1 cm: the frame ends at the
    // crossing of the axes, without a gap there.
    let shown = project_kernel::object_parameters(&snapshot, "window-001").unwrap();
    let value = |key: &str| {
        shown
            .iter()
            .find(|parameter| parameter.key == key)
            .and_then(|parameter| parameter.value.clone())
    };
    assert_eq!(value("frameWidth"), Some(ParameterValue::Number(0.99)));
    assert_eq!(value("frameHeight"), Some(ParameterValue::Number(1.23)));
    let window = window(&fixture);
    assert_eq!(window.frame_size(), [0.99, 1.23]);
    let leg = window.corner().and_then(|corner| corner.leg()).unwrap();
    assert_eq!(leg.frame_size(), [0.79, 1.23]);

    // As a quantity along both legs, like the rough opening.
    let outputs = derive_project_outputs(&snapshot);
    let quantities = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "window-001")
        .unwrap()
        .quantities();
    assert_near(quantities["frameWidth"], 0.99 + 0.79, "frameWidth");
    assert_near(quantities["frameHeight"], 1.23, "frameHeight");
}

#[test]
fn the_corner_stays_with_the_window_and_is_no_value_of_its_type() {
    let type_keys: Vec<String> =
        project_kernel::cad_attribute_parameter_list(project_kernel::CadAttributeKind::WindowType)
            .into_iter()
            .map(|parameter| parameter.key)
            .collect();

    for key in [
        "corner",
        "corner.end",
        "corner.legWidth",
        "corner.post",
        "corner.post.width",
    ] {
        assert!(
            !type_keys.iter().any(|field| field == key),
            "{key} in {type_keys:?}"
        );
    }
}

/// A table `key` with a row `{position, width}` for each of `bars`.
fn bars(key: &str, bars: &[[f64; 2]]) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Rows(
            bars.iter()
                .map(|[position, width]| {
                    vec![
                        ParameterSetting::number("position", *position),
                        ParameterSetting::number("width", *width),
                    ]
                })
                .collect(),
        )),
    }
}

#[test]
fn the_second_leg_has_a_division_of_its_own_in_the_corner_of_the_record() {
    let fixture = corner();
    let mut settings = corner_settings();
    settings.push(switch("corner.division", true));
    settings.push(bars("corner.division.mullions", &[[0.4, 0.06]]));

    accept(&fixture, &create_window(3.5, settings));

    assert_eq!(
        record(&fixture, WINDOW_001)["parameters"]["corner"]["division"],
        json!({"mullions": [{"position": 0.4, "width": 0.06}], "transoms": []})
    );
    assert_eq!(validate_project(&snapshot(&fixture)).diagnostics().len(), 0);
}

#[test]
fn a_mullion_of_the_second_leg_outside_its_frame_is_blocked_with_the_corner_named() {
    let fixture = corner();
    let mut settings = corner_settings();
    settings.push(switch("corner.division", true));
    settings.push(bars("corner.division.mullions", &[[5.0, 0.06]]));

    let outcome = apply_change(fixture.path(), &create_window(3.5, settings)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|error| error.message().starts_with(
                "window opening window-001 corner.division.mullions 1 must lie inside the frame"
            )),
        "{:?}",
        outcome.report()
    );
}

/// The frame of each leg has an installation gap (0.01) at the wall only and runs up to the
/// corner, so it is one gap narrower than its leg (#654): 0.99 and 0.79. At the corner stands
/// half the post (0.05), at the wall the frame (0.07); seen from outside the corner lies on the
/// right of the own leg and on the left of the second one.
#[test]
fn the_mullions_of_both_legs_may_reach_up_to_the_corner_post() {
    let divided = |own: f64, second: f64| {
        let fixture = corner();
        let mut settings = corner_settings();
        settings.push(switch("division", true));
        settings.push(bars("division.mullions", &[[own, 0.04]]));
        settings.push(switch("corner.division", true));
        settings.push(bars("corner.division.mullions", &[[second, 0.04]]));
        let outcome = apply_change(fixture.path(), &create_window(3.5, settings)).unwrap();
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .map(|error| error.message().to_string())
            .filter(|message| message.contains("inside the frame"))
            .collect::<Vec<_>>()
    };

    assert_eq!(divided(0.92, 0.07), Vec::<String>::new());
    assert_eq!(
        divided(0.93, 0.06),
        [
            "window opening window-001 division.mullions 1 must lie inside the frame from 0.07 to 0.94",
            "window opening window-001 corner.division.mullions 1 must lie inside the frame from 0.05 to 0.72",
        ]
    );
}

#[test]
fn the_division_of_the_second_leg_is_no_value_of_the_type_and_comes_with_the_corner_only() {
    let type_keys: Vec<String> =
        project_kernel::cad_attribute_parameter_list(project_kernel::CadAttributeKind::WindowType)
            .into_iter()
            .map(|parameter| parameter.key)
            .collect();
    for key in [
        "corner.division",
        "corner.division.mullions",
        "corner.division.transoms",
    ] {
        assert!(!type_keys.iter().any(|field| field == key), "{key}");
    }
}
