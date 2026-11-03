//! Gefälle der ganzen Decke oder einer Schicht (#314) at Seam A (ADR 0001): „Gefälle setzen“,
//! „Gefälle verschieben“, „Gefälle drehen“ and „Gefälle löschen“ write `parameters.slopes` of
//! the slab and nothing else; the slope of a layer names its number from the top; a layer the
//! slab lacks, a direction without length and a second slope without slope dividers are
//! Validation Errors; a slope of a flat roof below `minimumSlope` of the Project Settings is a
//! Validation Warning; the arrow goes along with „Verschieben“, „Drehen“ and „Spiegeln“; the
//! typed slab parameters resolve the plane and the bounding box follows it.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewSlope, ObjectTransform, ParameterGroup, ParameterSetting,
    ParameterValue, ProjectChange, SlabSlopeEdit, SlopeOperation, Transformation,
    ValidationSeverity, apply_change, derive_project_outputs, derive_slab_parameters, load_project,
    project_settings, project_settings_parameter_list, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// A project with a slab of 4 × 3 m from the origin on the ground Storey (elevation 0) with
/// `parameters`, and the CAD Attributes of the fixture `valid-thickness-rules`, whose Assembly
/// `assembly-exterior-wall` has three layers (0.015, 0.2, 0.015 m).
fn project_with_a_slab(parameters: Value) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for kind in [
        "layers",
        "pen-sets",
        "hatch-patterns",
        "surfaces",
        "building-materials",
        "assemblies",
    ] {
        let path = format!("cad/{kind}.json");
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/valid-thickness-rules")
                .join(&path),
        )
        .expect("fixture file should be readable");
        fixture.write(&path, text);
    }
    let slab = json!({
        "id": "slab-001",
        "recordSchemaVersion": 1,
        "type": "slab",
        "role": "block",
        "name": "Decke",
        "layerRef": "layer-001",
        "references": {"baseStorey": "storey-ground"},
        "placement": {
            "coordinateFrame": "project",
            "outline": [
                {"point": [0.0, 0.0], "bulge": 0.0},
                {"point": [4.0, 0.0], "bulge": 0.0},
                {"point": [4.0, 3.0], "bulge": 0.0},
                {"point": [0.0, 3.0], "bulge": 0.0}
            ]
        },
        "parameters": parameters
    });
    fixture.write(SLAB_001, serde_json::to_string_pretty(&slab).unwrap());
    fixture
}

fn assembly() -> Value {
    json!({"assemblyRef": "assembly-exterior-wall"})
}

fn slope(start: [f64; 2], direction: [f64; 2], ratio: f64, layer: Option<u32>) -> NewSlope {
    NewSlope {
        start,
        direction,
        slope: ratio,
        layer,
    }
}

fn edit(operation: SlopeOperation) -> ProjectChange {
    ProjectChange::EditSlabSlope(SlabSlopeEdit {
        slab_id: "slab-001".to_string(),
        operation,
    })
}

fn set(new: NewSlope) -> ProjectChange {
    edit(SlopeOperation::Set {
        index: None,
        slope: new,
    })
}

#[track_caller]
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

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

fn slab(fixture: &ProjectFixture) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(SLAB_001)).unwrap()).unwrap()
}

fn slopes(fixture: &ProjectFixture) -> Value {
    slab(fixture)["parameters"]
        .get("slopes")
        .cloned()
        .unwrap_or(Value::Null)
}

fn messages(fixture: &ProjectFixture, severity: ValidationSeverity) -> Vec<String> {
    let snapshot = load_project(fixture.path()).unwrap();
    validate_project(&snapshot)
        .diagnostics_of(severity)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// `[min z, max z]` of the bounding box of `slab-001`.
fn z_range(fixture: &ProjectFixture) -> [f64; 2] {
    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());
    let geometry = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "slab-001")
        .expect("slab-001 has a bounding box");
    [
        geometry.bounding_box().min()[2],
        geometry.bounding_box().max()[2],
    ]
}

#[track_caller]
fn assert_close(actual: &[f64], expected: &[f64]) {
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() <= 1e-9),
        "{actual:?} instead of {expected:?}"
    );
}

// --- setting, moving, turning and deleting ----------------------------------------------

#[test]
fn a_slope_of_the_whole_slab_goes_into_its_record_with_a_direction_of_unit_length() {
    let fixture = project_with_a_slab(json!({"thickness": 0.25}));

    let outcome = accept(&fixture, &set(slope([1.0, 1.5], [2.0, 0.0], 0.02, None)));

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    assert_eq!(
        edit(SlopeOperation::Delete { index: 0 }).describe().title(),
        "Gefälle löschen"
    );
    assert_eq!(
        set(slope([0.0; 2], [1.0, 0.0], 0.0, None))
            .describe()
            .title(),
        "Gefälle setzen"
    );
    assert_eq!(
        slopes(&fixture),
        json!([{"start": [1.0, 1.5], "direction": [1.0, 0.0], "slope": 0.02}])
    );
    assert!(messages(&fixture, ValidationSeverity::Error).is_empty());
}

#[test]
fn a_slope_of_a_layer_names_its_number_from_the_top() {
    let fixture = project_with_a_slab(assembly());

    accept(&fixture, &set(slope([0.0, 0.0], [0.0, 1.0], 0.03, Some(2))));

    assert_eq!(
        slopes(&fixture),
        json!([{"start": [0.0, 0.0], "direction": [0.0, 1.0], "slope": 0.03, "layer": 2}])
    );
    // The plane of the slope goes through the top of layer 2 at the start: 0.015 m below the
    // top of the slab, which lies on the Storey (Reference Side `top`).
    let snapshot = load_project(fixture.path()).unwrap();
    let parameters = derive_slab_parameters(&snapshot);
    let slope = &parameters[0].slopes()[0];
    assert_eq!(slope.layer, Some(2));
    assert_close(&[slope.height], &[-0.015]);
    assert_close(&slope.normal(), &[0.0, 0.03, 1.0]);
}

#[test]
fn a_set_slope_with_an_index_replaces_that_one() {
    let fixture = project_with_a_slab(json!({"thickness": 0.25}));
    accept(&fixture, &set(slope([1.0, 1.0], [1.0, 0.0], 0.02, None)));

    accept(
        &fixture,
        &edit(SlopeOperation::Set {
            index: Some(0),
            slope: slope([2.0, 2.0], [0.0, -1.0], 0.05, None),
        }),
    );

    assert_eq!(
        slopes(&fixture),
        json!([{"start": [2.0, 2.0], "direction": [0.0, -1.0], "slope": 0.05}])
    );
}

#[test]
fn moving_turning_and_deleting_a_slope_change_its_arrow_and_then_take_it_away() {
    let fixture = project_with_a_slab(json!({"thickness": 0.25}));
    accept(&fixture, &set(slope([1.0, 1.0], [1.0, 0.0], 0.02, None)));

    let moved = accept(
        &fixture,
        &edit(SlopeOperation::Move {
            index: 0,
            offset: [0.5, -0.25],
        }),
    );
    assert_eq!(changed_paths(&moved), [SLAB_001]);
    assert_eq!(slopes(&fixture)[0]["start"], json!([1.5, 0.75]));

    accept(
        &fixture,
        &edit(SlopeOperation::Turn {
            index: 0,
            direction: [-3.0, 3.0],
        }),
    );
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let direction: Vec<f64> = slopes(&fixture)[0]["direction"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap())
        .collect();
    assert_close(&direction, &[-half, half]);

    accept(&fixture, &edit(SlopeOperation::Delete { index: 0 }));
    assert_eq!(slopes(&fixture), Value::Null);
    assert_eq!(slab(&fixture)["parameters"], json!({"thickness": 0.25}));
}

#[test]
fn the_titles_name_the_operation() {
    let titles: Vec<(&str, &str)> = [
        SlopeOperation::Set {
            index: None,
            slope: slope([0.0; 2], [1.0, 0.0], 0.02, None),
        },
        SlopeOperation::Move {
            index: 0,
            offset: [1.0, 0.0],
        },
        SlopeOperation::Turn {
            index: 0,
            direction: [1.0, 0.0],
        },
        SlopeOperation::Delete { index: 0 },
    ]
    .into_iter()
    .map(|operation| {
        let change = edit(operation);
        let description = change.describe();
        (description.title(), description.failure())
    })
    .collect();

    assert_eq!(
        titles,
        [
            ("Gefälle setzen", "Das Gefälle wurde nicht gesetzt"),
            ("Gefälle verschieben", "Das Gefälle wurde nicht verschoben"),
            ("Gefälle drehen", "Das Gefälle wurde nicht gedreht"),
            ("Gefälle löschen", "Das Gefälle wurde nicht gelöscht"),
        ]
    );
}

#[test]
fn a_slope_the_slab_lacks_a_direction_without_length_and_no_slab_are_invalid_changes() {
    let fixture = project_with_a_slab(json!({"thickness": 0.25}));
    let invalid = |change: ProjectChange| {
        apply_change(fixture.path(), &change)
            .expect_err("the change is invalid")
            .to_string()
    };

    assert!(
        invalid(set(slope([1.0, 1.0], [0.0, 0.0], 0.02, None))).contains("direction"),
        "a direction without length"
    );
    assert!(
        invalid(set(slope([1.0, 1.0], [1.0, 0.0], -0.02, None))).contains("slope"),
        "a negative slope"
    );
    assert!(invalid(edit(SlopeOperation::Delete { index: 0 })).contains("slope 1"));
    assert!(
        invalid(ProjectChange::EditSlabSlope(SlabSlopeEdit {
            slab_id: "wall-404".to_string(),
            operation: SlopeOperation::Delete { index: 0 },
        }))
        .contains("wall-404 is no slab")
    );
}

// --- validation ----------------------------------------------------------------------------

#[test]
fn a_layer_the_assembly_lacks_is_a_validation_error_that_blocks_setting_it() {
    let fixture = project_with_a_slab(assembly());

    let outcome = apply_change(
        fixture.path(),
        &set(slope([1.0, 1.0], [1.0, 0.0], 0.02, Some(4))),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let errors: Vec<&str> = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect();
    assert_eq!(
        errors,
        ["slab slab-001 slope 1 names layer 4, but the slab has 3 layers"]
    );
}

#[test]
fn a_layer_in_slope_that_runs_out_to_no_thickness_is_a_validation_error_that_blocks_setting_it() {
    // Layer 2 of 0.2 m falls 10 % along x from x = 0: 2 m on it has no thickness left, and
    // the layer above would press into the one below.
    let fixture = project_with_a_slab(assembly());

    let outcome = apply_change(
        fixture.path(),
        &set(slope([0.0, 1.0], [1.0, 0.0], 0.1, Some(2))),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let errors: Vec<&str> = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect();
    assert_eq!(
        errors,
        ["slab slab-001 slope 1 lets layer 2 of 0.2 m run out to no thickness 2 m from its start"]
    );
    // 4 % leaves it 0.04 m at x = 4; the whole slab in slope keeps its thickness anyway.
    accept(&fixture, &set(slope([0.0, 1.0], [1.0, 0.0], 0.04, Some(2))));
    accept(
        &fixture,
        &edit(SlopeOperation::Set {
            index: Some(0),
            slope: slope([0.0, 1.0], [1.0, 0.0], 0.1, None),
        }),
    );
}

#[test]
fn slopes_in_the_file_that_cannot_be_built_are_validation_errors() {
    for (slopes, error) in [
        (
            json!([{"start": [1.0, 1.0], "direction": [0.0, 0.0], "slope": 0.02}]),
            "slab slab-001 slope 1 must have a direction of some length",
        ),
        (
            json!([{"start": [1.0, 1.0], "direction": [1.0, 0.0], "slope": -0.02}]),
            "slab slab-001 slope 1 must not be negative",
        ),
        (
            json!([{"start": [1.0, 1.0], "direction": [1.0, 0.0], "slope": 0.02, "layer": 0}]),
            "slab slab-001 slope 1 names layer 0, but the slab has 1 layer",
        ),
        (
            json!([{"start": [1.0], "direction": [1.0, 0.0], "slope": 0.02}]),
            "slab slab-001 parameters.slopes must be a list of slopes, each with start [x, y], direction [dx, dy], slope and an optional layer",
        ),
        (
            json!([
                {"start": [1.0, 1.0], "direction": [1.0, 0.0], "slope": 0.02},
                {"start": [3.0, 1.0], "direction": [-1.0, 0.0], "slope": 0.02}
            ]),
            "slab slab-001 has 2 slopes, but without slope dividers it may have one",
        ),
    ] {
        let fixture = project_with_a_slab(json!({"thickness": 0.25, "slopes": slopes}));

        assert_eq!(
            messages(&fixture, ValidationSeverity::Error),
            [error],
            "{slopes}"
        );
    }
}

#[test]
fn a_slope_of_a_flat_roof_below_the_minimum_slope_is_a_warning_and_no_error() {
    let below = project_with_a_slab(json!({
        "thickness": 0.25,
        "function": "flatRoof",
        "slopes": [{"start": [1.0, 1.0], "direction": [1.0, 0.0], "slope": 0.01}]
    }));
    assert!(messages(&below, ValidationSeverity::Error).is_empty());
    assert_eq!(
        messages(&below, ValidationSeverity::Warning),
        ["slab slab-001 slope 1 of 1 % is below the minimum slope of 1.5 % for flat roofs"]
    );
    // The UI tells it by its code, not by its wording.
    let snapshot = load_project(below.path()).unwrap();
    let report = validate_project(&snapshot);
    let codes: Vec<Option<&str>> = report
        .diagnostics_of(ValidationSeverity::Warning)
        .map(|diagnostic| diagnostic.code())
        .collect();
    assert_eq!(codes, [Some("smallSlope")]);

    // As steep as the minimum, or the slab is no flat roof: no warning.
    for parameters in [
        json!({"thickness": 0.25, "function": "flatRoof",
               "slopes": [{"start": [1.0, 1.0], "direction": [1.0, 0.0], "slope": 0.015}]}),
        json!({"thickness": 0.25, "function": "floor",
               "slopes": [{"start": [1.0, 1.0], "direction": [1.0, 0.0], "slope": 0.01}]}),
    ] {
        let fixture = project_with_a_slab(parameters.clone());
        assert!(
            messages(&fixture, ValidationSeverity::Warning).is_empty(),
            "{parameters}"
        );
    }

    // The limit is data of the Project Settings, in per cent.
    accept(
        &below,
        &ProjectChange::ChangeProjectSettings(vec![ParameterSetting::number("minimumSlope", 0.5)]),
    );
    assert!(messages(&below, ValidationSeverity::Warning).is_empty());
}

#[test]
fn the_minimum_slope_is_a_project_setting_of_its_own_group_with_1_5_per_cent_by_default() {
    let fixture = project_with_a_slab(json!({"thickness": 0.25}));
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(project_settings(&snapshot).minimum_slope, 1.5);

    let list = project_settings_parameter_list();
    let minimum = list
        .iter()
        .find(|parameter| parameter.key == "minimumSlope")
        .expect("minimumSlope is a Project Setting");
    assert_eq!(minimum.group, ParameterGroup::Slope);
    assert_eq!(minimum.label, "Mindestgefälle Flachdach (%)");

    let changed = apply_change(
        fixture.path(),
        &ProjectChange::ChangeProjectSettings(vec![ParameterSetting {
            key: "minimumSlope".to_string(),
            value: Some(ParameterValue::Number(-1.0)),
        }]),
    )
    .unwrap();
    assert_eq!(changed.status(), ChangeStatus::Blocked);
    assert!(
        changed
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|diagnostic| diagnostic.message()
                == "settings.minimumSlope must be a number of at least 0")
    );
}

// --- the arrow goes along ------------------------------------------------------------------

fn transform(transformation: Transformation) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: vec!["slab-001".to_string()],
        transformation,
        copies: 0,
    })
}

/// `start` and `direction` of the first slope, rounded to 1e-9.
fn arrow(fixture: &ProjectFixture) -> ([f64; 2], [f64; 2]) {
    let slope = &slopes(fixture)[0];
    let pair = |value: &Value| {
        let round = |index: usize| (value[index].as_f64().unwrap() * 1e9).round() / 1e9 + 0.0;
        [round(0), round(1)]
    };
    (pair(&slope["start"]), pair(&slope["direction"]))
}

#[test]
fn the_arrow_goes_along_with_moving_rotating_and_mirroring_the_slab() {
    let fixture = project_with_a_slab(json!({
        "thickness": 0.25,
        "slopes": [{"start": [1.0, 1.0], "direction": [1.0, 0.0], "slope": 0.02}]
    }));

    accept(
        &fixture,
        &ProjectChange::MoveObjects {
            entity_ids: vec!["slab-001".to_string()],
            offset: [1.0, 2.0],
        },
    );
    assert_eq!(arrow(&fixture), ([2.0, 3.0], [1.0, 0.0]));

    accept(
        &fixture,
        &transform(Transformation::Rotate {
            centre: [0.0, 0.0],
            angle: 90.0,
        }),
    );
    assert_eq!(arrow(&fixture), ([-3.0, 2.0], [0.0, 1.0]));

    // Mirrored at the line y = x: the arrow points along x again.
    accept(
        &fixture,
        &transform(Transformation::Mirror {
            axis: [[0.0, 0.0], [1.0, 1.0]],
        }),
    );
    assert_eq!(arrow(&fixture), ([2.0, -3.0], [1.0, 0.0]));
    assert!(messages(&fixture, ValidationSeverity::Error).is_empty());
}

// --- typed parameters and bounding box -----------------------------------------------------

#[test]
fn the_bounding_box_of_a_slab_in_slope_reaches_from_its_low_to_its_high_point() {
    // 2 % along x from the middle: the top is 0.04 m higher at x = 0 and lower at x = 4.
    let whole = project_with_a_slab(json!({
        "thickness": 0.25,
        "slopes": [{"start": [2.0, 1.0], "direction": [1.0, 0.0], "slope": 0.02}]
    }));
    assert_close(&z_range(&whole), &[-0.29, 0.04]);

    // Layer 2 of 3 in slope: the bottom stays flat at -0.23, the top follows layer 2.
    let layer = project_with_a_slab(json!({
        "assemblyRef": "assembly-exterior-wall",
        "slopes": [{"start": [2.0, 1.0], "direction": [1.0, 0.0], "slope": 0.02, "layer": 2}]
    }));
    assert_close(&z_range(&layer), &[-0.23, 0.04]);
}

#[test]
fn the_typed_slope_of_the_whole_slab_lies_on_its_top_at_the_start() {
    let fixture = project_with_a_slab(json!({
        "thickness": 0.25,
        "baseOffset": 0.5,
        "slopes": [{"start": [2.0, 1.0], "direction": [1.0, 0.0], "slope": 0.02}]
    }));
    let snapshot = load_project(fixture.path()).unwrap();
    let parameters = derive_slab_parameters(&snapshot);
    let slope = &parameters[0].slopes()[0];

    assert_eq!(slope.start, [2.0, 1.0]);
    assert_eq!(slope.direction, [1.0, 0.0]);
    assert_eq!(slope.layer, None);
    assert_close(&[slope.height], &[0.5]);
    // It falls along its direction.
    assert_close(&[slope.height_at([4.0, 0.0])], &[0.46]);
    assert_close(&slope.normal(), &[0.02, 0.0, 1.0]);
}
