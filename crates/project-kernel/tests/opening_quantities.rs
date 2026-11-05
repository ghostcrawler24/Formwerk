//! Mengen von Fenster und Tür (#349) at Seam A (ADR 0001): the quantities of a window and a
//! door among the Derived Outputs – rough size and area, frame size, glass area, frame share,
//! the clear size of a door and the areas of the reveal inside and outside – computed from the
//! typed opening, never stored in the Project Record. The expected values are worked by hand.

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, NewDoor, NewWall, NewWindow, OpeningAnchor,
    ParameterSetting, ParameterValue, ProjectChange, WallSide, apply_change,
    derive_project_outputs, load_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The project with the wall `wall-001` from (0, 0) to (6, 0), 0.24 m thick and 2.8 m high.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    accepted(
        &fixture,
        ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [6.0, 0.0],
            parameters: vec![number("height", 2.8), number("thickness", 0.24)],
            connections: Default::default(),
        }),
    );
    fixture
}

fn accepted(fixture: &ProjectFixture, change: ProjectChange) {
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting::number(key, value)
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// The rows `key` of `[position, width]`.
fn bars(key: &str, bars: &[[f64; 2]]) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Rows(
            bars.iter()
                .map(|&[position, width]| {
                    vec![number("position", position), number("width", width)]
                })
                .collect(),
        )),
    }
}

/// `window-001` in a new project: centre 2 m, outside on the left, 1.2 m wide and 1.4 m high
/// (frame 1.18 × 1.38 m, 7 cm wide, 8 cm deep, 4 cm into the wall from the exterior face, so
/// the middle of the frame lies 8 cm from it), 0.8 m above the floor, and `parameters`.
fn window(parameters: Vec<ParameterSetting>) -> ProjectFixture {
    let fixture = project();
    let mut settings = vec![
        number("width", 1.2),
        number("height", 1.4),
        number("sillHeight", 0.8),
        text("insetReference", "exterior"),
        number("insetOffset", 0.04),
        number("frame.depth", 0.08),
    ];
    settings.extend(parameters);
    accepted(
        &fixture,
        ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: settings,
        }),
    );
    fixture
}

/// `door-001` in a new project: centre 2 m, 0.9 m wide, 2.1 m high, and `parameters`.
fn door(parameters: Vec<ParameterSetting>) -> ProjectFixture {
    let fixture = project();
    let mut settings = vec![number("width", 0.9), number("height", 2.1)];
    settings.extend(parameters);
    accepted(
        &fixture,
        ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: settings,
        }),
    );
    fixture
}

/// The quantity `key` of `id` among the Derived Outputs of the project of `fixture`.
fn quantity(fixture: &ProjectFixture, id: &str, key: &str) -> Option<f64> {
    let snapshot = load_project(fixture.path()).unwrap();
    derive_project_outputs(&snapshot)
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == id)
        .expect("the opening has quantities")
        .quantities()
        .get(key)
        .copied()
}

fn assert_near(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("the quantity exists");
    assert!(
        (actual - expected).abs() < 1.5e-6,
        "{actual} is not near {expected}"
    );
}

fn assert_quantities(fixture: &ProjectFixture, id: &str, expected: &[(&str, f64)]) {
    for &(key, value) in expected {
        assert_near(quantity(fixture, id, key), value);
    }
}

/// The divided window: one mullion 6 cm wide in the middle of the frame, the left field fixed,
/// the right one turning.
fn divided_window() -> ProjectFixture {
    let cell = |key: &str, value: &str| ParameterSetting {
        key: key.to_string(),
        value: (!value.is_empty()).then(|| ParameterValue::Text(value.to_string())),
    };
    window(vec![
        text("windowKind", "standard"),
        ParameterSetting {
            key: "division".to_string(),
            value: Some(ParameterValue::Switch(true)),
        },
        bars("division.mullions", &[[0.59, 0.06]]),
        ParameterSetting {
            key: "division.fields".to_string(),
            value: Some(ParameterValue::Rows(
                [["fixed", ""], ["turn", "left"]]
                    .iter()
                    .map(|&[operation, hinge]| {
                        vec![cell("operation", operation), cell("hinge", hinge)]
                    })
                    .collect(),
            )),
        },
    ])
}

#[test]
fn a_window_with_a_division_has_rough_and_frame_size_and_the_glass_of_its_fields() {
    let fixture = divided_window();

    // Fields 0.49 m wide between frame (7 cm) and mullion (0.56 to 0.62), 1.24 m high; the
    // fixed field is all glass, the turning one lies 5 cm of sash inside: 0.49 × 1.24 plus
    // 0.39 × 1.14.
    assert_quantities(
        &fixture,
        "window-001",
        &[
            ("roughWidth", 1.2),
            ("roughHeight", 1.4),
            ("roughArea", 1.68),
            ("frameWidth", 1.18),
            ("frameHeight", 1.38),
            ("glassArea", 1.0522),
            // 1 − 1.0522 / 1.68
            ("frameShare", 0.3736905),
        ],
    );
    // A window has no clear size.
    assert_eq!(quantity(&fixture, "window-001", "clearWidth"), None);
}

#[test]
fn an_undivided_window_has_the_clear_frame_opening_as_glass() {
    let fixture = window(vec![]);

    // 1.18 − 2 × 0.07 = 1.04 wide, 1.38 − 0.14 = 1.24 high: 1.2896.
    assert_quantities(
        &fixture,
        "window-001",
        &[("glassArea", 1.2896), ("frameShare", 0.2323810)],
    );
}

#[test]
fn an_empty_window_has_no_frame_and_no_glass() {
    let fixture = window(vec![text("windowKind", "empty")]);

    assert_quantities(
        &fixture,
        "window-001",
        &[
            ("roughArea", 1.68),
            ("frameWidth", 1.18),
            ("frameHeight", 1.38),
            ("glassArea", 0.0),
            ("frameShare", 0.0),
        ],
    );
}

#[test]
fn the_straight_reveal_is_the_depth_to_each_face_times_the_circumference() {
    let fixture = window(vec![]);

    // From the middle of the frame, 8 cm from the exterior face, 16 cm to the interior one;
    // two sides 1.4 m, head and sill 1.2 m: 5.2 m round.
    assert_quantities(
        &fixture,
        "window-001",
        &[("revealAreaExterior", 0.416), ("revealAreaInterior", 0.832)],
    );
}

#[test]
fn a_splayed_reveal_has_slanted_faces_and_only_the_interior_one_changes() {
    let fixture = window(vec![
        number("interiorAngle", 45.0),
        number("headAngle", 45.0),
    ]);

    // Interior depth 0.16 m, slant 0.16 √2 at tan 1. Sides, 1.4 m high at the frame and 1.56 m
    // at the face (the head rises 0.16 m): 2 × 0.16 √2 × 1.48. Head: 0.16 √2 × (1.2 + 1.52) / 2.
    // Sill, not slanting: 0.16 × (1.2 + 1.52) / 2.
    assert_quantities(
        &fixture,
        "window-001",
        &[
            ("revealAreaExterior", 0.416),
            ("revealAreaInterior", 1.1951044),
        ],
    );
}

#[test]
fn a_double_door_has_a_clear_size_and_the_glass_of_the_cutouts_of_its_leaves() {
    let fixture = door(vec![
        text("doorKind", "double"),
        number("activeLeafShare", 0.6),
        text("leaf.kind", "glazedCutout"),
        number("leaf.cutout.x", 0.1),
        number("leaf.cutout.width", 0.2),
    ]);

    // Clear size as in the parts: 0.78 between the jambs, 60 % of it; 2.04 m high. Two
    // cutouts 0.2 × 0.8 m.
    assert_quantities(
        &fixture,
        "door-001",
        &[
            ("roughWidth", 0.9),
            ("roughHeight", 2.1),
            ("roughArea", 1.89),
            ("frameWidth", 0.88),
            ("frameHeight", 2.08),
            ("clearWidth", 0.468),
            ("clearHeight", 2.04),
            ("glassArea", 0.32),
            // 1 − 0.32 / 1.89
            ("frameShare", 0.8306878),
        ],
    );
}

#[test]
fn an_all_glass_door_is_glass_between_the_undercut_and_the_head() {
    let fixture = door(vec![text("leaf.kind", "allGlass")]);

    // 0.78 between the jambs, 2.04 less the undercut of 1 cm high.
    assert_quantities(&fixture, "door-001", &[("glassArea", 1.5834)]);
}

#[test]
fn a_plain_door_has_no_glass_and_a_threshold_has_no_sill_reveal() {
    let fixture = door(vec![]);

    assert_quantities(&fixture, "door-001", &[("glassArea", 0.0)]);
    // Two sides 2.1 m and the head 0.9 m make 5.1 m; the wall is 0.24 m deep in all.
    let outside = quantity(&fixture, "door-001", "revealAreaExterior").unwrap();
    let inside = quantity(&fixture, "door-001", "revealAreaInterior").unwrap();
    assert!(
        (outside + inside - 0.24 * 5.1).abs() < 2e-6,
        "{outside} {inside}"
    );
}

#[test]
fn the_quantities_are_not_stored_in_the_record() {
    let fixture = divided_window();

    let record =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap();
    for key in ["roughArea", "glassArea", "frameShare", "revealArea"] {
        assert!(!record.contains(key), "{key} stands in the record");
    }
}

#[test]
fn a_window_with_a_type_has_the_glass_area_from_the_frame_of_its_type() {
    let fixture = project();
    accepted(
        &fixture,
        ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::WindowType,
            settings: vec![text("name", "Breit"), number("frame.width", 0.1)],
        }]),
    );
    accepted(
        &fixture,
        ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![
                number("width", 1.2),
                number("height", 1.4),
                number("sillHeight", 0.8),
                text("typeRef", "window-type-001"),
            ],
        }),
    );

    // The frame of the type is 10 cm wide: 1.18 − 0.2 = 0.98 wide, 1.38 − 0.2 = 1.18 high.
    assert_quantities(&fixture, "window-001", &[("glassArea", 1.1564)]);
}
