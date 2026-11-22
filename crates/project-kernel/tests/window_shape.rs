//! Rund- und Bogenfenster (#439, M5.1): the shape of a window, `parameters.shape`, a rectangle
//! (the standard, also without the field), a segmental arch (Stichbogen) with its rise
//! `parameters.archRise`, a round arch (Rundbogen) whose rise is half the width, or round. The
//! height measures to the crown; the shape and the rise are values of the Window Type. Its
//! checks (`shapeInvalid`, `shapeWithoutDivision`, `revealNotForShape`), its typed opening
//! parameters and its areas under the arch.

use project_kernel::{
    CadAttributeKind, ChangeOutcome, ChangeStatus, NewWall, NewWindow, OpeningAnchor,
    OpeningParameters, OpeningShape, OutlineKind, ParameterGroup, ParameterKind, ParameterSetting,
    ParameterValue, ProjectChange, ValidationSeverity, WallSide, apply_change,
    cad_attribute_parameter_list, derive_opening_parameters, derive_project_outputs, load_project,
    object_parameters, parameter_list, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A project with the wall `wall-001` from (0, 0) to (6, 0), 0.24 m thick and 2.8 m high.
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

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting::number(key, value)
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// `change` applied to `fixture`, which must be accepted.
fn accepted(fixture: &ProjectFixture, change: ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

/// „Fenster anlegen“ in `wall-001` with its centre at 2 m, the exterior on the left, 1.2 m
/// wide, 1.4 m high (the frame 1.18 × 1.38 m, 7 cm wide), 0.8 m above the floor of the wall,
/// and `parameters`.
fn window(parameters: Vec<ParameterSetting>) -> ProjectChange {
    let mut settings = vec![
        number("width", 1.2),
        number("height", 1.4),
        number("sillHeight", 0.8),
    ];
    settings.extend(parameters);
    ProjectChange::CreateWindow(NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: settings,
    })
}

/// „Einstellungen ändern“ of `window-001` with `settings`.
fn change(settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["window-001".to_string()],
        settings,
    }
}

/// The typed opening parameters of the one window of `fixture`.
fn the_window(fixture: &ProjectFixture) -> OpeningParameters {
    let snapshot = load_project(fixture.path()).unwrap();
    let mut openings = derive_opening_parameters(&snapshot);
    assert_eq!(openings.len(), 1, "{openings:?}");
    openings.remove(0)
}

/// The value of the parameter `key` of `window-001` in `fixture`.
fn value(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, "window-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of the window"))
        .value
}

/// The quantity `key` of `window-001` in `fixture`.
fn quantity(fixture: &ProjectFixture, key: &str) -> f64 {
    let snapshot = load_project(fixture.path()).unwrap();
    derive_project_outputs(&snapshot)
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "window-001")
        .expect("the window has quantities")
        .quantities()
        .get(key)
        .copied()
        .unwrap_or_else(|| panic!("the window has the quantity {key}"))
}

fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1.5e-6,
        "{actual} is not near {expected}"
    );
}

/// `change` applied to `fixture`, which must be blocked: the codes and messages of its
/// Validation Errors that have a code.
fn blocked(fixture: &ProjectFixture, change: ProjectChange) -> Vec<(String, String)> {
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    outcome
        .report()
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .filter_map(|diagnostic| {
            Some((
                diagnostic.code()?.to_string(),
                diagnostic.message().to_string(),
            ))
        })
        .collect()
}

fn switch(key: &str, value: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(value)),
    }
}

/// The record of `window-001` in `fixture`.
fn record(fixture: &ProjectFixture) -> serde_json::Value {
    let text =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn the_shape_is_a_choice_of_four_and_the_rise_applies_only_to_a_segmental_arch() {
    let list = parameter_list("window").expect("the window has a parameter list");
    let parameter = |key: &str| {
        list.iter()
            .find(|parameter| parameter.key == key)
            .unwrap_or_else(|| panic!("{key} in the parameter list"))
            .clone()
    };

    let shape = parameter("shape");
    assert_eq!(shape.label, "Form");
    assert_eq!(shape.group, ParameterGroup::Shape);
    let ParameterKind::Choice(options) = shape.kind else {
        panic!("the shape is a choice");
    };
    assert_eq!(
        options
            .iter()
            .map(|option| (option.value.as_str(), option.label.as_str()))
            .collect::<Vec<_>>(),
        [
            ("rectangle", "Rechteck"),
            ("segmentalArch", "Stichbogen"),
            ("roundArch", "Rundbogen"),
            ("round", "Rund"),
        ]
    );
    let rise = parameter("archRise");
    assert_eq!(rise.label, "Stichhöhe");
    assert_eq!(rise.group, ParameterGroup::Shape);
    assert_eq!(rise.kind, ParameterKind::Length);
    let condition = rise.condition.expect("only with a segmental arch");
    assert_eq!(
        (condition.key.as_str(), condition.values, condition.negated),
        (
            "shape",
            vec![Some(ParameterValue::Text("segmentalArch".to_string()))],
            false
        )
    );
    // Both are values a Window Type holds (ADR 0015).
    let type_keys: Vec<String> = cad_attribute_parameter_list(CadAttributeKind::WindowType)
        .into_iter()
        .map(|parameter| parameter.key)
        .collect();
    assert!(type_keys.contains(&"shape".to_string()), "{type_keys:?}");
    assert!(type_keys.contains(&"archRise".to_string()), "{type_keys:?}");
}

#[test]
fn a_new_window_is_a_rectangle_without_the_field_in_its_record() {
    let fixture = project();
    accepted(&fixture, window(Vec::new()));

    assert_eq!(
        value(&fixture, "shape"),
        Some(ParameterValue::Text("rectangle".to_string()))
    );
    assert!(record(&fixture)["parameters"].get("shape").is_none());
    let window = the_window(&fixture);
    assert_eq!(window.shape(), OpeningShape::Rectangle);
    assert_eq!(window.outline().kind(), OutlineKind::Rectangle);
    assert_near(quantity(&fixture, "roughArea"), 1.2 * 1.4);
}

#[test]
fn a_segmental_arch_rises_by_its_rise_to_the_crown_and_counts_the_area_under_the_arch() {
    let fixture = project();
    accepted(
        &fixture,
        window(vec![
            text("shape", "segmentalArch"),
            number("archRise", 0.3),
        ]),
    );

    let window = the_window(&fixture);
    assert_eq!(window.shape(), OpeningShape::SegmentalArch);
    // The height measures to the crown: the springline lies 0.3 m below the top at 2.2 m.
    let outline = window.outline();
    assert_eq!(outline.along(), [0.0, 1.2]);
    assert_eq!(outline.up(), [0.8, 2.2]);
    assert_eq!(outline.kind(), OutlineKind::Arch { spring: 1.9 });
    let (centre, radius) = outline.circle().expect("an arch lies on a circle");
    // Half the chord 0.6 m, rise 0.3 m: radius (0.6² + 0.3²) / (2 · 0.3) = 0.75 m.
    assert_near(radius, 0.75);
    assert_near(centre[1], 2.2 - 0.75);
    // The rectangle 1.2 × 1.1 m below the springline and the segment of the circle above:
    // r² acos((r − h) / r) − (r − h) · c = 0.5625 acos(0.6) − 0.45 · 0.6.
    assert_near(quantity(&fixture, "roughArea"), 1.571_603_560);
    // The glass fills the frame 7 cm wide in the frame size: 1.04 m wide up to the
    // springline 1.02 m above its bottom, the arc through the crown 7 cm below the frame's,
    // rising 0.22 m over half the chord 0.52 m.
    assert_near(quantity(&fixture, "glassArea"), 1.218_661_930);
}

#[test]
fn a_round_arch_rises_by_half_the_width_and_a_round_window_is_a_circle() {
    let fixture = project();
    accepted(&fixture, window(vec![text("shape", "roundArch")]));

    let outline = the_window(&fixture).outline();
    assert_eq!(outline.kind(), OutlineKind::Arch { spring: 1.6 });
    // 1.2 × 0.8 m and half the circle of 0.6 m.
    assert_near(quantity(&fixture, "roughArea"), 1.525_486_678);
    // 1.04 × 0.72 m and half the circle of 0.52 m.
    assert_near(quantity(&fixture, "glassArea"), 1.173_543_327);

    accepted(
        &fixture,
        change(vec![text("shape", "round"), number("height", 1.2)]),
    );
    let window = the_window(&fixture);
    assert_eq!(window.shape(), OpeningShape::Round);
    assert_eq!(window.outline().kind(), OutlineKind::Circle);
    // π · 0.6², the glass π · 0.52².
    assert_near(quantity(&fixture, "roughArea"), 1.130_973_355);
    assert_near(quantity(&fixture, "glassArea"), 0.849_486_654);
}

#[test]
fn a_round_window_not_as_wide_as_high_and_a_rise_out_of_bounds_are_invalid_shapes() {
    let fixture = project();
    accepted(&fixture, window(Vec::new()));

    assert_eq!(
        blocked(&fixture, change(vec![text("shape", "round")])),
        [(
            "shapeInvalid".to_string(),
            "window opening window-001 shape round must be as wide as high, not 1.2 × 1.4"
                .to_string()
        )]
    );
    // More than half the width 1.2 m, and none at all.
    for rise in [0.61, 0.0] {
        assert_eq!(
            blocked(
                &fixture,
                change(vec![
                    text("shape", "segmentalArch"),
                    number("archRise", rise)
                ])
            ),
            [(
                "shapeInvalid".to_string(),
                "window opening window-001 archRise must be greater than 0 and at most half the width 0.6"
                    .to_string()
            )],
            "{rise}"
        );
    }
    // Not above the installation gap 1 cm and the frame 7 cm wide at the top.
    assert_eq!(
        blocked(
            &fixture,
            change(vec![
                text("shape", "segmentalArch"),
                number("archRise", 0.08)
            ])
        ),
        [(
            "shapeInvalid".to_string(),
            "window opening window-001 archRise 0.08 must be greater than 0.08, the installation gap and the frame width at the top"
                .to_string()
        )]
    );
    // A round arch 1.2 m wide rises 0.6 m, higher than the window 0.5 m high.
    assert_eq!(
        blocked(
            &fixture,
            change(vec![text("shape", "roundArch"), number("height", 0.5)])
        ),
        [(
            "shapeInvalid".to_string(),
            "window opening window-001 archRise 0.6 must be at most the height 0.5".to_string()
        )]
    );
    // Half the width and just above the frame are fine, an empty window has no frame.
    accepted(
        &fixture,
        change(vec![
            text("shape", "segmentalArch"),
            number("archRise", 0.6),
        ]),
    );
    accepted(&fixture, change(vec![number("archRise", 0.09)]));
    accepted(
        &fixture,
        change(vec![text("windowKind", "empty"), number("archRise", 0.02)]),
    );
}

#[test]
fn a_round_window_has_no_division_and_an_arch_no_transom_above_its_springline() {
    let fixture = project();
    accepted(
        &fixture,
        window(vec![text("shape", "round"), number("height", 1.2)]),
    );

    assert_eq!(
        blocked(&fixture, change(vec![switch("division", true)])),
        [(
            "shapeWithoutDivision".to_string(),
            "window opening window-001 shape round must not have a division".to_string()
        )]
    );

    // A round arch 1.2 m wide and 1.4 m high springs 0.8 m above the bottom, 0.79 m in the
    // frame size.
    accepted(
        &fixture,
        change(vec![
            text("shape", "roundArch"),
            number("height", 1.4),
            switch("division", true),
        ]),
    );
    let transom = |position: f64| ParameterSetting {
        key: "division.transoms".to_string(),
        value: Some(ParameterValue::Rows(vec![vec![
            number("position", position),
            number("width", 0.06),
        ]])),
    };
    accepted(&fixture, change(vec![transom(0.76)]));
    assert_eq!(
        blocked(&fixture, change(vec![transom(0.77)])),
        [(
            "shapeInvalid".to_string(),
            "window opening window-001 division.transoms 1 must lie below the springline of the arch at 0.79"
                .to_string()
        )]
    );
    // Mullions run up to the arch.
    accepted(
        &fixture,
        change(vec![ParameterSetting {
            key: "division.mullions".to_string(),
            value: Some(ParameterValue::Rows(vec![vec![
                number("position", 0.59),
                number("width", 0.06),
            ]])),
        }]),
    );
}

#[test]
fn an_arched_window_takes_a_straight_reveal_or_a_rebate_but_no_splay_and_no_wrapped_layer() {
    let fixture = project();
    accepted(&fixture, window(vec![text("shape", "roundArch")]));

    accepted(&fixture, change(vec![number("rebateDepth", 0.02)]));
    for setting in [
        number("interiorAngle", 10.0),
        number("headAngle", 5.0),
        number("wrapLayer", 1.0),
    ] {
        let key = setting.key.clone();
        assert_eq!(
            blocked(&fixture, change(vec![setting])),
            [(
                "revealNotForShape".to_string(),
                "window opening window-001 parameters.reveal must be straight or with a rebate only for shape roundArch"
                    .to_string()
            )],
            "{key}"
        );
    }
    // The rectangle keeps every reveal.
    accepted(
        &fixture,
        change(vec![
            text("shape", "rectangle"),
            number("interiorAngle", 10.0),
        ]),
    );
}

#[test]
fn the_shape_and_the_rise_come_from_the_window_type_and_the_window_overrides_them() {
    let fixture = project();
    fixture.write(
        "cad/window-types.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001",
      "code": "F01",
      "name": "Stichbogenfenster",
      "values": { "shape": "segmentalArch", "archRise": 0.25 }
    }
  ]
}
"#,
    );
    accepted(&fixture, window(vec![text("typeRef", "window-type-001")]));

    let window = the_window(&fixture);
    assert_eq!(window.shape(), OpeningShape::SegmentalArch);
    assert_eq!(window.outline().kind(), OutlineKind::Arch { spring: 1.95 });
    assert_eq!(
        value(&fixture, "archRise"),
        Some(ParameterValue::Number(0.25))
    );
    assert!(
        record(&fixture)["parameters"].get("shape").is_none(),
        "the shape stays with the type"
    );

    accepted(&fixture, change(vec![text("shape", "rectangle")]));

    assert_eq!(the_window(&fixture).shape(), OpeningShape::Rectangle);
    assert_eq!(record(&fixture)["parameters"]["shape"], "rectangle");
    let errors: Vec<String> = validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect();
    assert_eq!(errors, Vec::<String>::new());
}
