//! Laibung und Umschlag einer Wandschicht (#343) at Seam A (ADR 0001): the fields of the reveal
//! of a window in its parameter list (group *Laibung*) with their bounds, what an older window
//! without them reads, „Einstellungen ändern“ of them, the Validation Errors of a reveal its
//! wall cannot have (an angle out of bounds, a rebate not less than the outer layer, a wrapped
//! layer the wall does not have) and the typed reveal the geometry builds the hole from.

use std::path::Path;

use project_kernel::{
    ChangeStatus, ParameterBound, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue,
    ProjectChange, ValidationReport, ValidationSeverity, apply_change, derive_opening_parameters,
    load_project, object_parameters, parameter_list, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WINDOW: &str = "objects/wall-001/window-001.json";

/// An empty project with the Building Materials of `valid-multilayer-joints` and the wall
/// `wall-001` from (0, 0) to (4, 0), 2.8 m high, of the Assembly „Außenwand“ of three layers
/// from the left face: 0.115 m masonry (the outer layer of a window outside on the left),
/// 0.175 m concrete, 0.015 m plaster.
fn wall_of_three_layers() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for (path, text) in [
        (
            "cad/building-materials.json",
            include_str!("../../../fixtures/valid-multilayer-joints/cad/building-materials.json"),
        ),
        (
            "cad/hatch-patterns.json",
            include_str!("../../../fixtures/valid-multilayer-joints/cad/hatch-patterns.json"),
        ),
        (
            "cad/pen-sets.json",
            include_str!("../../../fixtures/valid-multilayer-joints/cad/pen-sets.json"),
        ),
        (
            "cad/surfaces.json",
            include_str!("../../../fixtures/valid-multilayer-joints/cad/surfaces.json"),
        ),
    ] {
        fixture.write(path, text);
    }
    write_json(
        &fixture,
        "cad/assemblies.json",
        json!({
            "recordSchemaVersion": 1,
            "entries": [{
                "id": "assembly-exterior-wall",
                "name": "Außenwand",
                "layers": [
                    { "materialRef": "material-masonry", "thickness": 0.115, "kind": "other" },
                    { "materialRef": "material-concrete", "thickness": 0.175, "kind": "core" },
                    { "materialRef": "material-white-plaster", "thickness": 0.015, "kind": "finish" }
                ]
            }]
        }),
    );
    write_json(
        &fixture,
        "objects/wall-001/object.json",
        json!({
            "id": "wall-001",
            "recordSchemaVersion": 1,
            "type": "wall",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": {
                "coordinateFrame": "project",
                "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
            },
            "parameters": { "height": 2.8, "assemblyRef": "assembly-exterior-wall" }
        }),
    );
    fixture
}

/// The window `window-001` in `wall-001`, 1.2 × 1.2 m round 2 m along it from 0.9 m, outside
/// on `side`, with the reveal `reveal` (`null` for none).
fn write_window(fixture: &ProjectFixture, side: &str, reveal: Value) {
    let mut parameters = json!({
        "opening": { "centerDistanceAlongHost": 2.0, "width": 1.2, "height": 1.2 },
        "sillHeight": 0.9,
        "exteriorSide": side
    });
    if !reveal.is_null() {
        parameters["reveal"] = reveal;
    }
    write_json(
        fixture,
        WINDOW,
        json!({
            "id": "window-001",
            "recordSchemaVersion": 1,
            "type": "window",
            "role": "subblock",
            "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": parameters
        }),
    );
}

fn write_json(fixture: &ProjectFixture, path: &str, value: Value) {
    fixture.write(path, serde_json::to_string_pretty(&value).unwrap());
}

fn validate(fixture: &ProjectFixture) -> ValidationReport {
    validate_project(&load_project(fixture.path()).expect("the project should load"))
}

/// The Validation Errors of `report`, by message.
fn errors(report: &ValidationReport) -> Vec<&str> {
    report
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect()
}

fn bound(value: f64, inclusive: bool) -> Option<ParameterBound> {
    Some(ParameterBound { value, inclusive })
}

#[test]
fn the_window_lists_its_reveal_in_the_group_laibung_with_the_bounds_of_each_field() {
    let list = parameter_list("window").expect("the window has a parameter list");

    let reveal: Vec<_> = list
        .iter()
        .filter(|parameter| parameter.group == ParameterGroup::Reveal)
        .map(|parameter| {
            (
                parameter.key.as_str(),
                parameter.label.as_str(),
                parameter.kind.clone(),
                parameter.optional,
                parameter.min,
                parameter.max,
            )
        })
        .collect();

    let angle = |key, label| {
        (
            key,
            label,
            ParameterKind::Angle,
            false,
            bound(0.0, true),
            bound(60.0, true),
        )
    };
    assert_eq!(
        reveal,
        [
            angle("interiorAngle", "Winkel innen"),
            angle("exteriorAngle", "Winkel außen"),
            angle("headAngle", "Winkel Sturz"),
            angle("sillAngle", "Winkel Brüstung"),
            (
                "rebateDepth",
                "Anschlag",
                ParameterKind::Length,
                false,
                bound(0.0, true),
                None
            ),
            (
                "wrapLayer",
                "Umgeschlagene Schicht",
                ParameterKind::Integer,
                true,
                bound(1.0, true),
                None
            ),
        ]
    );
}

#[test]
fn a_window_without_a_reveal_reads_it_straight_and_without_a_wrapped_layer() {
    let fixture = wall_of_three_layers();
    write_window(&fixture, "left", Value::Null);

    let values = object_parameters(&load_project(fixture.path()).unwrap(), "window-001").unwrap();
    let value = |key: &str| {
        values
            .iter()
            .find(|setting| setting.key == key)
            .unwrap_or_else(|| panic!("{key} in the list"))
            .value
            .clone()
    };

    for key in ["interiorAngle", "exteriorAngle", "headAngle", "sillAngle"] {
        assert_eq!(value(key), Some(ParameterValue::Number(0.0)), "{key}");
    }
    assert_eq!(value("rebateDepth"), Some(ParameterValue::Number(0.0)));
    assert_eq!(value("wrapLayer"), None);
    assert!(errors(&validate(&fixture)).is_empty());
}

#[test]
fn einstellungen_aendern_writes_the_reveal_into_the_window_and_nothing_else() {
    let fixture = wall_of_three_layers();
    write_window(&fixture, "left", Value::Null);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-001".to_string()],
            settings: vec![
                ParameterSetting::number("interiorAngle", 30.0),
                ParameterSetting::number("headAngle", 15.0),
                ParameterSetting::number("rebateDepth", 0.05),
                ParameterSetting::number("wrapLayer", 2.0),
            ],
        },
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let paths: Vec<&Path> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path())
        .collect();
    assert_eq!(paths, [Path::new(WINDOW)]);
    let window: Value =
        serde_json::from_str(&std::fs::read_to_string(fixture.path().join(WINDOW)).unwrap())
            .unwrap();
    assert_eq!(
        window["parameters"]["reveal"],
        json!({ "interiorAngle": 30.0, "headAngle": 15.0, "rebateDepth": 0.05, "wrapLayer": 2 })
    );
}

#[test]
fn a_reveal_its_wall_cannot_have_is_a_validation_error_of_the_window() {
    let fixture = wall_of_three_layers();
    write_window(
        &fixture,
        "left",
        json!({
            "interiorAngle": 61.0,
            "exteriorAngle": -5.0,
            "headAngle": 60.0,
            "sillAngle": 0.0,
            "rebateDepth": 0.115,
            "wrapLayer": 4
        }),
    );

    assert_eq!(
        errors(&validate(&fixture)),
        [
            "window opening window-001 parameters.reveal.rebateDepth must be less than 0.115, the thickness of the outer layer of its wall",
            "window opening window-001 parameters.reveal.wrapLayer must be a whole number from 1 to 3, a layer of its wall",
            // The bounds of each field of the window (#333).
            "window opening window-001 interiorAngle must be from 0 to 60",
            "window opening window-001 exteriorAngle must be from 0 to 60",
        ]
    );
}

#[test]
fn the_outer_layer_of_the_rebate_is_the_one_on_the_exterior_side() {
    // Outside on the right the outer layer is the plaster of 0.015 m.
    let fixture = wall_of_three_layers();
    write_window(&fixture, "right", json!({ "rebateDepth": 0.05 }));
    assert_eq!(
        errors(&validate(&fixture)),
        [
            "window opening window-001 parameters.reveal.rebateDepth must be less than 0.015, the thickness of the outer layer of its wall"
        ]
    );

    write_window(
        &fixture,
        "left",
        json!({ "rebateDepth": 0.05, "wrapLayer": 3 }),
    );
    assert!(errors(&validate(&fixture)).is_empty());
}

#[test]
fn the_typed_opening_parameters_carry_the_reveal_with_the_wrapped_layer_counted_from_zero() {
    let fixture = wall_of_three_layers();
    write_window(
        &fixture,
        "left",
        json!({
            "interiorAngle": 30.0,
            "exteriorAngle": 10.0,
            "headAngle": 15.0,
            "sillAngle": 5.0,
            "rebateDepth": 0.05,
            "wrapLayer": 1
        }),
    );

    let openings = derive_opening_parameters(&load_project(fixture.path()).unwrap());

    let reveal = openings[0].reveal();
    assert_eq!(
        (
            reveal.interior_angle(),
            reveal.exterior_angle(),
            reveal.head_angle(),
            reveal.sill_angle(),
            reveal.rebate_depth(),
            reveal.wrap_layer(),
        ),
        (30.0, 10.0, 15.0, 5.0, 0.05, Some(0))
    );
}
