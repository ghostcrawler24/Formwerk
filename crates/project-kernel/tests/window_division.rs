//! Teilung des Fensters und Fensterband (#341): the division of a window by mullions
//! (Pfosten) and transoms (Kämpfer), each with its position and width, and its fields with
//! their operation (Öffnungsart) and hinge (Anschlag), in the fields of the window with their
//! conditions and bounds, and in its typed opening parameters, which compute the fields.

use project_kernel::{
    ChangeOutcome, ChangeStatus, FieldHinge, FieldOperation, NewWall, NewWindow, OpeningAnchor,
    OpeningParameters, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue,
    ProjectChange, ValidationSeverity, WallSide, WindowDivision, apply_change,
    derive_opening_parameters, load_project, object_parameters, parameter_list,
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

fn switch(key: &str, value: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(value)),
    }
}

/// The mullions or transoms `key` with a row per `[position, width]`.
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

/// The fields `division.fields` with a row per field, `[operation, hinge]`, row by row of the
/// division from the bottom, each from the left seen from outside; `""` for no hinge.
fn fields(fields: &[[&str; 2]]) -> ParameterSetting {
    let cell = |key: &str, value: &str| ParameterSetting {
        key: key.to_string(),
        value: (!value.is_empty()).then(|| ParameterValue::Text(value.to_string())),
    };
    ParameterSetting {
        key: "division.fields".to_string(),
        value: Some(ParameterValue::Rows(
            fields
                .iter()
                .map(|&[operation, hinge]| vec![cell("operation", operation), cell("hinge", hinge)])
                .collect(),
        )),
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

/// The division of the one window of `fixture`.
fn division(fixture: &ProjectFixture) -> WindowDivision {
    the_window(fixture)
        .window()
        .and_then(|parts| parts.division())
        .expect("a standard window has a division")
        .clone()
}

/// Each field of `division` as its operation and hinge, row by row from the bottom.
fn operations(division: &WindowDivision) -> Vec<Vec<(FieldOperation, Option<FieldHinge>)>> {
    division
        .fields()
        .iter()
        .map(|row| {
            row.iter()
                .map(|field| (field.operation(), field.hinge()))
                .collect()
        })
        .collect()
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

/// The messages of the Validation Errors of `outcome`.
fn errors(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .report()
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// The record of `window-001` in `fixture`.
fn record(fixture: &ProjectFixture) -> serde_json::Value {
    let text =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn the_division_has_tables_of_mullions_transoms_and_fields_while_it_is_switched_on() {
    let list = parameter_list("window").expect("the window has a parameter list");
    let parameter = |key: &str| {
        list.iter()
            .find(|parameter| parameter.key == key)
            .unwrap_or_else(|| panic!("{key} in the parameter list"))
            .clone()
    };
    let columns = |key: &str| match parameter(key).kind {
        ParameterKind::Table(columns) => columns
            .into_iter()
            .map(|column| column.key)
            .collect::<Vec<_>>(),
        kind => panic!("{key} is a table: {kind:?}"),
    };
    let condition = |key: &str| {
        let condition = parameter(key).condition.expect("a condition");
        (condition.key, condition.values)
    };

    for key in [
        "division",
        "division.mullions",
        "division.transoms",
        "division.fields",
    ] {
        assert_eq!(parameter(key).group, ParameterGroup::Division, "{key}");
    }
    assert_eq!(parameter("division").kind, ParameterKind::Switch);
    assert_eq!(columns("division.mullions"), ["position", "width"]);
    assert_eq!(columns("division.transoms"), ["position", "width"]);
    assert_eq!(columns("division.fields"), ["operation", "hinge"]);
    // Only a standard window is divided, and the tables only while the division is on.
    assert_eq!(
        condition("division"),
        (
            "windowKind".to_string(),
            vec![Some(ParameterValue::Text("standard".to_string()))]
        )
    );
    for key in ["division.mullions", "division.transoms", "division.fields"] {
        assert_eq!(
            condition(key),
            (
                "division".to_string(),
                vec![Some(ParameterValue::Switch(true))]
            ),
            "{key}"
        );
    }
}

#[test]
fn without_a_division_the_window_is_one_fixed_field_inside_its_frame() {
    let fixture = project();
    accepted(&fixture, window(Vec::new()));

    let division = division(&fixture);

    assert!(division.mullions().is_empty());
    assert!(division.transoms().is_empty());
    assert_eq!(
        operations(&division),
        [[(FieldOperation::Fixed, None)]],
        "one fixed field"
    );
    let field = &division.fields()[0][0];
    // Inside the frame 7 cm wide, in the frame size 1.18 × 1.38 m.
    assert_eq!(field.across(), [0.07, 1.11]);
    assert_eq!(field.up(), [0.07, 1.31]);
    assert_eq!(field.sash_width(), None);
    assert_eq!(field.glass(), [[0.07, 1.11], [0.07, 1.31]]);
    assert_eq!(
        value(&fixture, "division"),
        Some(ParameterValue::Switch(false))
    );
    assert!(
        record(&fixture)["parameters"].get("division").is_none(),
        "a new window has no division"
    );
}

#[test]
fn mullions_and_transoms_divide_the_frame_into_fields_with_their_operation_and_hinge() {
    let fixture = project();
    accepted(&fixture, window(Vec::new()));

    accepted(
        &fixture,
        change(vec![
            switch("division", true),
            bars("division.mullions", &[[0.59, 0.08]]),
            bars("division.transoms", &[[1.0, 0.06]]),
            fields(&[
                ["turn", "left"],
                ["tiltTurn", "right"],
                ["tilt", ""],
                ["fixed", ""],
            ]),
        ]),
    );

    let division = division(&fixture);
    // The mullion at 0.59 from the left of the frame seen from outside, the transom 1.0 above
    // its bottom; the fields between them and the frame.
    assert_eq!(division.mullions()[0].position(), 0.59);
    assert_eq!(division.mullions()[0].width(), 0.08);
    assert_eq!(division.transoms()[0].extent(), [0.97, 1.03]);
    assert_eq!(division.columns(), [[0.07, 0.55], [0.63, 1.11]]);
    assert_eq!(division.rows(), [[0.07, 0.97], [1.03, 1.31]]);
    assert_eq!(
        operations(&division),
        [
            [
                (FieldOperation::Turn, Some(FieldHinge::Left)),
                (FieldOperation::TiltTurn, Some(FieldHinge::Right))
            ],
            // Above the transom a fanlight (Oberlicht): tilting, and fixed.
            [(FieldOperation::Tilt, None), (FieldOperation::Fixed, None)]
        ]
    );
    // A field that opens has a sash 5 cm wide round its glass.
    let turn = &division.fields()[0][0];
    assert_eq!(turn.across(), [0.07, 0.55]);
    assert_eq!(turn.up(), [0.07, 0.97]);
    assert_eq!(turn.sash_width(), Some(0.05));
    assert_eq!(turn.glass(), [[0.12, 0.5], [0.12, 0.92]]);
    let fixed = &division.fields()[1][1];
    assert_eq!(fixed.glass(), [[0.63, 1.11], [1.03, 1.31]]);
    // In the record the fields stand as rows of the grid, from the bottom.
    assert_eq!(
        record(&fixture)["parameters"]["division"],
        serde_json::json!({
            "mullions": [{ "position": 0.59, "width": 0.08 }],
            "transoms": [{ "position": 1.0, "width": 0.06 }],
            "fields": [
                [{ "operation": "turn", "hinge": "left" }, { "operation": "tiltTurn", "hinge": "right" }],
                [{ "operation": "tilt" }, { "operation": "fixed" }]
            ]
        })
    );
    // And read back as one row per field, row by row.
    let Some(ParameterValue::Rows(rows)) = value(&fixture, "division.fields") else {
        panic!("the fields are a table");
    };
    assert_eq!(rows.len(), 4);
}

#[test]
fn a_new_mullion_or_transom_adds_fixed_fields_and_one_removed_takes_its_fields_with_it() {
    let fixture = project();
    accepted(
        &fixture,
        window(vec![
            switch("division", true),
            bars("division.mullions", &[[0.59, 0.08]]),
            fields(&[["turn", "left"], ["turn", "right"]]),
        ]),
    );

    accepted(
        &fixture,
        change(vec![bars("division.transoms", &[[1.0, 0.06]])]),
    );
    assert_eq!(
        operations(&division(&fixture)),
        [
            [
                (FieldOperation::Turn, Some(FieldHinge::Left)),
                (FieldOperation::Turn, Some(FieldHinge::Right))
            ],
            [(FieldOperation::Fixed, None), (FieldOperation::Fixed, None)]
        ]
    );

    accepted(&fixture, change(vec![bars("division.mullions", &[])]));
    assert_eq!(
        operations(&division(&fixture)),
        [
            [(FieldOperation::Turn, Some(FieldHinge::Left))],
            [(FieldOperation::Fixed, None)]
        ]
    );

    // Switched off, the division goes from the record with its fields.
    accepted(&fixture, change(vec![switch("division", false)]));
    assert!(record(&fixture)["parameters"].get("division").is_none());
}

#[test]
fn fields_given_for_fewer_places_than_the_division_has_leave_the_others_fixed() {
    let fixture = project();
    accepted(&fixture, window(Vec::new()));

    // As the dialog sends it: the division switched on with a mullion and the one field it
    // showed before.
    accepted(
        &fixture,
        change(vec![
            switch("division", true),
            bars("division.mullions", &[[0.59, 0.08]]),
            fields(&[["turn", "right"]]),
        ]),
    );

    assert_eq!(
        operations(&division(&fixture)),
        [[
            (FieldOperation::Turn, Some(FieldHinge::Right)),
            (FieldOperation::Fixed, None)
        ]]
    );
}

#[test]
fn the_fields_take_the_places_of_the_mullions_in_whatever_order_the_settings_come() {
    let fixture = project();

    accepted(
        &fixture,
        window(vec![
            fields(&[["turn", "left"], ["turn", "right"]]),
            bars("division.mullions", &[[0.59, 0.08]]),
            switch("division", true),
        ]),
    );

    assert_eq!(
        operations(&division(&fixture)),
        [[
            (FieldOperation::Turn, Some(FieldHinge::Left)),
            (FieldOperation::Turn, Some(FieldHinge::Right))
        ]]
    );
}

#[test]
fn a_ribbon_window_is_one_window_with_many_fields() {
    let fixture = project();
    // A Fensterband 4.2 m wide (frame 4.18 m) with five mullions 6 cm wide, six fields.
    let mut ribbon = window(vec![
        number("width", 4.2),
        switch("division", true),
        bars(
            "division.mullions",
            &[
                [0.7, 0.06],
                [1.4, 0.06],
                [2.1, 0.06],
                [2.8, 0.06],
                [3.5, 0.06],
            ],
        ),
    ]);
    // Centred at 3.0 m, so that the ribbon lies within the wall of 6 m.
    if let ProjectChange::CreateWindow(new_window) = &mut ribbon {
        new_window.distance = 3.0;
    }
    accepted(&fixture, ribbon);

    let division = division(&fixture);

    assert_eq!(division.fields().len(), 1);
    assert_eq!(division.fields()[0].len(), 6);
    assert_eq!(
        division.columns(),
        [
            [0.07, 0.67],
            [0.73, 1.37],
            [1.43, 2.07],
            [2.13, 2.77],
            [2.83, 3.47],
            [3.53, 4.11]
        ]
    );
}

#[test]
fn a_mullion_outside_the_frame_a_field_not_wider_than_zero_and_a_grid_that_does_not_fit_are_validation_errors()
 {
    let fixture = project();

    let outside = apply_change(
        fixture.path(),
        &window(vec![
            switch("division", true),
            bars("division.mullions", &[[1.1, 0.08]]),
        ]),
    )
    .unwrap();
    let overlapping = apply_change(
        fixture.path(),
        &window(vec![
            switch("division", true),
            bars("division.mullions", &[[0.4, 0.1], [0.42, 0.1]]),
        ]),
    )
    .unwrap();
    let zero = apply_change(
        fixture.path(),
        &window(vec![
            switch("division", true),
            bars("division.transoms", &[[0.7, 0.0]]),
        ]),
    )
    .unwrap();
    let grid = apply_change(
        fixture.path(),
        &window(vec![
            switch("division", true),
            bars("division.mullions", &[[0.59, 0.08]]),
            fields(&[["turn", "left"], ["fixed", ""], ["fixed", ""]]),
        ]),
    )
    .unwrap();

    assert_eq!(outside.status(), ChangeStatus::Blocked);
    assert_eq!(
        errors(&outside),
        [
            "window opening window-001 division.mullions 1 must lie inside the frame from 0.07 to 1.11"
        ]
    );
    assert_eq!(
        errors(&overlapping),
        ["window opening window-001 division.fields column 2 must be wider than zero"]
    );
    assert_eq!(
        errors(&zero),
        ["window opening window-001 division.transoms 1 width must be greater than zero"]
    );
    assert_eq!(
        errors(&grid),
        [
            "window opening window-001 division.fields must be a grid of 1 × 2 fields (rows × columns)"
        ]
    );
}

#[test]
fn the_tables_of_the_division_do_not_apply_while_it_is_off_nor_to_an_empty_window() {
    let fixture = project();
    accepted(&fixture, window(Vec::new()));

    let off = apply_change(
        fixture.path(),
        &change(vec![bars("division.mullions", &[[0.59, 0.08]])]),
    );
    assert!(off.unwrap_err().to_string().contains("does not apply"));

    accepted(
        &fixture,
        change(vec![ParameterSetting {
            key: "windowKind".to_string(),
            value: Some(ParameterValue::Text("empty".to_string())),
        }]),
    );
    let empty = apply_change(fixture.path(), &change(vec![switch("division", true)]));
    assert!(empty.unwrap_err().to_string().contains("does not apply"));
    assert!(
        the_window(&fixture).window().unwrap().division().is_none(),
        "an empty window has no fields"
    );
}

#[test]
fn the_cache_key_of_the_window_changes_with_its_division() {
    let fixture = project();
    accepted(
        &fixture,
        window(vec![
            switch("division", true),
            bars("division.mullions", &[[0.59, 0.08]]),
        ]),
    );
    let before = the_window(&fixture).metadata().cache_key().to_string();

    accepted(
        &fixture,
        change(vec![bars("division.mullions", &[[0.5, 0.08]])]),
    );

    assert_ne!(the_window(&fixture).metadata().cache_key(), before);
}
