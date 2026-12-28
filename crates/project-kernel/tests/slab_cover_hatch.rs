//! Deckschraffur der Decke (#320): the fields `coverHatchRef`, `coverForegroundPen`,
//! `coverBackgroundPen` and `coverHatchOrientation` (`global`, `element`, `distorted`) at
//! Seam A, the Hatch Pattern used with `cover`, and the points a distorted hatch needs
//! (`parameters.coverHatchFrame`, three points).

use project_kernel::{
    ChangeStatus, NewSlab, ObjectTransform, OutlinePoint, ParameterKind, ParameterSetting,
    ParameterValue, ProjectChange, Transformation, ValidationSeverity, apply_change,
    derive_slab_parameters, load_project, object_parameters, parameter_list,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A project with the CAD Attributes of the fixture `valid-thickness-rules`, whose Hatch
/// Patterns are replaced by one for every use, one for `cover` only and one for `cut` only.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for kind in [
        "layers",
        "pen-sets",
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
    let pattern = |id: &str, use_with: Option<&str>| {
        let mut pattern = json!({
            "id": id, "name": id, "kind": "lines",
            "lines": [{ "angle": 0.0, "spacing": 0.2, "offset": 0.0 }],
            "scale": "model", "foregroundPen": 1, "backgroundPen": null, "opacity": 100
        });
        if let Some(use_with) = use_with {
            pattern["useWith"] = json!([use_with]);
        }
        pattern
    };
    fixture.write(
        "cad/hatch-patterns.json",
        json!({
            "recordSchemaVersion": 1,
            "entries": [
                // The Building Materials of the fixture name these two.
                pattern("hatch-solid", None),
                pattern("hatch-diagonal", None),
                pattern("hatch-any", None),
                pattern("hatch-parquet", Some("cover")),
                pattern("hatch-only-cut", Some("cut")),
            ]
        })
        .to_string(),
    );
    fixture
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn create_slab(
    fixture: &ProjectFixture,
    outline: [[f64; 2]; 4],
    parameters: Vec<ParameterSetting>,
) {
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateSlab(NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: outline
                .map(|point| OutlinePoint {
                    point,
                    bulge: 0.0,
                    edge_angle: None,
                })
                .to_vec(),
            parameters,
        }),
    )
    .unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

const RECTANGLE: [[f64; 2]; 4] = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];
/// A slanted room: the first edge runs from (1, 0) to (5, 1), the last one back from (0, 3).
const SLANTED: [[f64; 2]; 4] = [[1.0, 0.0], [5.0, 1.0], [4.0, 4.0], [0.0, 3.0]];

fn thickness() -> Vec<ParameterSetting> {
    vec![
        text("structure", "thickness"),
        ParameterSetting::number("thickness", 0.25),
    ]
}

fn change(
    fixture: &ProjectFixture,
    settings: Vec<ParameterSetting>,
) -> Result<project_kernel::ChangeOutcome, project_kernel::ProjectKernelError> {
    apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["slab-001".to_string()],
            settings,
        },
    )
}

fn accept(fixture: &ProjectFixture, settings: Vec<ParameterSetting>) {
    let outcome = change(fixture, settings).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

fn record(fixture: &ProjectFixture) -> Value {
    let text =
        std::fs::read_to_string(fixture.path().join("objects/slab-001/object.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Edits the record of `slab-001` by hand, as a file in a project folder can be.
fn edit_record(fixture: &ProjectFixture, edit: impl FnOnce(&mut Value)) {
    let mut json = record(fixture);
    edit(&mut json);
    fixture.write(
        "objects/slab-001/object.json",
        serde_json::to_string_pretty(&json).unwrap(),
    );
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    let snapshot = load_project(fixture.path()).unwrap();
    project_kernel::validate_project(&snapshot)
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn the_parameter_list_has_the_cover_hatch_after_the_layer_and_before_the_contour() {
    let list = parameter_list("slab").unwrap();

    let keys: Vec<&str> = list
        .iter()
        .map(|parameter| parameter.key.as_str())
        .collect();
    let from = keys.iter().position(|key| *key == "layerRef").unwrap();
    assert_eq!(
        keys[from..],
        [
            "layerRef",
            "coverHatchRef",
            "coverForegroundPen",
            "coverBackgroundPen",
            "coverHatchOrientation",
            "cutContourPen",
            "cutContourLineTypeRef",
            "surface",
            "separateSides",
            "sideSurfaces.top",
            "sideSurfaces.bottom",
            "sideSurfaces.edge",
            "renovationStatus",
            "description",
        ]
    );
    let find = |key: &str| list.iter().find(|parameter| parameter.key == key).unwrap();
    assert_eq!(find("coverHatchRef").use_with.as_deref(), Some("cover"));
    assert!(find("coverHatchRef").optional);
    assert_eq!(find("coverForegroundPen").kind, ParameterKind::Pen);
    assert!(find("coverBackgroundPen").optional);
    let ParameterKind::Choice(options) = &find("coverHatchOrientation").kind else {
        panic!("the orientation is a choice");
    };
    assert_eq!(
        options
            .iter()
            .map(|option| option.value.as_str())
            .collect::<Vec<_>>(),
        ["global", "element", "distorted"]
    );
}

#[test]
fn a_slab_without_the_fields_has_no_cover_hatch_and_reads_pen_1_and_global() {
    let fixture = project();
    create_slab(&fixture, RECTANGLE, thickness());

    let snapshot = load_project(fixture.path()).unwrap();
    assert!(derive_slab_parameters(&snapshot)[0].cover_hatch().is_none());
    let values = object_parameters(&snapshot, "slab-001").unwrap();
    let value = |key: &str| {
        values
            .iter()
            .find(|value| value.key == key)
            .unwrap()
            .value
            .clone()
    };
    assert_eq!(value("coverHatchRef"), None);
    assert_eq!(
        value("coverForegroundPen"),
        Some(ParameterValue::Number(1.0))
    );
    assert_eq!(value("coverBackgroundPen"), None);
    assert_eq!(
        value("coverHatchOrientation"),
        Some(ParameterValue::Text("global".to_string()))
    );
}

#[test]
fn a_cover_hatch_is_set_with_its_pens_and_derived_as_global_without_an_orientation() {
    let fixture = project();
    create_slab(&fixture, RECTANGLE, thickness());

    accept(
        &fixture,
        vec![
            text("coverHatchRef", "hatch-parquet"),
            ParameterSetting::number("coverForegroundPen", 5.0),
            ParameterSetting::number("coverBackgroundPen", 9.0),
        ],
    );

    assert!(errors(&fixture).is_empty(), "{:?}", errors(&fixture));
    let parameters = &record(&fixture)["parameters"];
    assert_eq!(parameters["coverHatchRef"], json!("hatch-parquet"));
    let snapshot = load_project(fixture.path()).unwrap();
    let cover = derive_slab_parameters(&snapshot)[0]
        .cover_hatch()
        .cloned()
        .unwrap();
    assert_eq!(cover.hatch_pattern(), "hatch-parquet");
    assert_eq!(cover.foreground_pen(), 5);
    assert_eq!(cover.background_pen(), Some(9));
    assert_eq!(cover.frame().origin, [0.0, 0.0]);
    assert_eq!(cover.frame().x_axis, [1.0, 0.0]);
    assert_eq!(cover.frame().y_axis, [0.0, 1.0]);
}

#[test]
fn a_hatch_pattern_for_every_use_is_one_for_cover_and_one_for_cut_only_is_not() {
    let fixture = project();
    create_slab(&fixture, RECTANGLE, thickness());

    accept(&fixture, vec![text("coverHatchRef", "hatch-any")]);
    assert!(errors(&fixture).is_empty());

    edit_record(&fixture, |json| {
        json["parameters"]["coverHatchRef"] = json!("hatch-only-cut");
    });
    assert!(
        errors(&fixture).contains(
            &"slab slab-001 parameters.coverHatchRef hatch-only-cut is no Hatch Pattern used with cover"
                .to_string()
        ),
        "{:?}",
        errors(&fixture)
    );
}

#[test]
fn a_record_by_hand_with_a_missing_pattern_or_a_wrong_pen_is_an_error() {
    let fixture = project();
    create_slab(&fixture, RECTANGLE, thickness());
    edit_record(&fixture, |json| {
        json["parameters"]["coverHatchRef"] = json!("hatch-missing");
        json["parameters"]["coverForegroundPen"] = json!(0);
        json["parameters"]["coverBackgroundPen"] = json!("red");
    });

    let errors = errors(&fixture);

    for expected in [
        "slab slab-001 parameters.coverHatchRef references missing Hatch Pattern hatch-missing",
        "slab slab-001 parameters.coverForegroundPen must be a pen number",
        "slab slab-001 parameters.coverBackgroundPen must be a pen number or null",
    ] {
        assert!(
            errors.iter().any(|e| e == expected),
            "{expected} not in {errors:?}"
        );
    }
}

#[test]
fn an_unknown_orientation_is_an_error() {
    let fixture = project();
    create_slab(&fixture, RECTANGLE, thickness());
    edit_record(&fixture, |json| {
        json["parameters"]["coverHatchOrientation"] = json!("tilted");
    });

    assert!(
        errors(&fixture).contains(
            &"slab slab-001 parameters.coverHatchOrientation must be global, element or distorted"
                .to_string()
        )
    );
}

#[test]
fn the_orientation_element_lies_at_the_first_edge_of_the_outline() {
    let fixture = project();
    create_slab(&fixture, SLANTED, thickness());

    accept(
        &fixture,
        vec![
            text("coverHatchRef", "hatch-parquet"),
            text("coverHatchOrientation", "element"),
        ],
    );

    let snapshot = load_project(fixture.path()).unwrap();
    let frame = *derive_slab_parameters(&snapshot)[0]
        .cover_hatch()
        .unwrap()
        .frame();
    let length = 17f64.sqrt();
    assert_eq!(frame.origin, [1.0, 0.0]);
    assert!((frame.x_axis[0] - 4.0 / length).abs() < 1e-9);
    assert!((frame.x_axis[1] - 1.0 / length).abs() < 1e-9);
    // y to the left of the first edge.
    assert!((frame.y_axis[0] + 1.0 / length).abs() < 1e-9);
    assert!((frame.y_axis[1] - 4.0 / length).abs() < 1e-9);
}

#[test]
fn the_orientation_distorted_takes_the_two_edges_at_the_first_corner_as_its_points() {
    let fixture = project();
    create_slab(&fixture, SLANTED, thickness());

    accept(
        &fixture,
        vec![
            text("coverHatchRef", "hatch-parquet"),
            text("coverHatchOrientation", "distorted"),
        ],
    );

    // The points stand in the record: the first corner, the next one and the last one.
    assert_eq!(
        record(&fixture)["parameters"]["coverHatchFrame"],
        json!([[1.0, 0.0], [5.0, 1.0], [0.0, 3.0]])
    );
    assert!(errors(&fixture).is_empty(), "{:?}", errors(&fixture));
    let snapshot = load_project(fixture.path()).unwrap();
    let frame = *derive_slab_parameters(&snapshot)[0]
        .cover_hatch()
        .unwrap()
        .frame();
    let (long, short) = (17f64.sqrt(), 10f64.sqrt());
    assert_eq!(frame.origin, [1.0, 0.0]);
    assert!((frame.x_axis[0] - 4.0 / long).abs() < 1e-9);
    assert!((frame.x_axis[1] - 1.0 / long).abs() < 1e-9);
    // Not square to the x axis: along the other edge, 1 long.
    assert!((frame.y_axis[0] + 1.0 / short).abs() < 1e-9);
    assert!((frame.y_axis[1] - 3.0 / short).abs() < 1e-9);
}

#[test]
fn a_distorted_orientation_without_its_points_or_with_points_on_a_line_is_an_error() {
    let fixture = project();
    create_slab(&fixture, RECTANGLE, thickness());
    edit_record(&fixture, |json| {
        json["parameters"]["coverHatchOrientation"] = json!("distorted");
    });
    let needs = "slab slab-001 parameters.coverHatchOrientation distorted needs parameters.coverHatchFrame, three points not on a line";
    assert!(errors(&fixture).contains(&needs.to_string()));

    edit_record(&fixture, |json| {
        json["parameters"]["coverHatchFrame"] = json!([[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]]);
    });
    assert!(errors(&fixture).contains(&needs.to_string()));

    edit_record(&fixture, |json| {
        json["parameters"]["coverHatchFrame"] = json!([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    });
    assert!(errors(&fixture).is_empty(), "{:?}", errors(&fixture));
}

#[test]
fn another_orientation_removes_the_points() {
    let fixture = project();
    create_slab(&fixture, SLANTED, thickness());
    accept(&fixture, vec![text("coverHatchOrientation", "distorted")]);

    accept(&fixture, vec![text("coverHatchOrientation", "global")]);

    assert!(
        record(&fixture)["parameters"]
            .get("coverHatchFrame")
            .is_none()
    );
}

/// Applies `change` to the project of `fixture` and expects it accepted.
fn apply(fixture: &ProjectFixture, change: ProjectChange) {
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

/// The points of a distorted cover hatch, rounded to 1e-9.
fn frame(fixture: &ProjectFixture) -> Vec<[f64; 2]> {
    let round = |value: &Value| (value.as_f64().unwrap() * 1e9).round() / 1e9;
    record(fixture)["parameters"]["coverHatchFrame"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| [round(&point[0]), round(&point[1])])
        .collect()
}

#[test]
fn the_points_of_a_distorted_hatch_go_along_when_the_slab_is_moved_or_rotated() {
    let fixture = project();
    create_slab(&fixture, SLANTED, thickness());
    accept(
        &fixture,
        vec![
            text("coverHatchRef", "hatch-parquet"),
            text("coverHatchOrientation", "distorted"),
        ],
    );

    apply(
        &fixture,
        ProjectChange::MoveObjects {
            entity_ids: vec!["slab-001".to_string()],
            offset: [2.0, 1.0],
        },
    );

    // Still the first corner, the next one and the last one of the outline.
    assert_eq!(frame(&fixture), [[3.0, 1.0], [7.0, 2.0], [2.0, 4.0]]);

    apply(
        &fixture,
        ProjectChange::TransformObjects(ObjectTransform {
            entity_ids: vec!["slab-001".to_string()],
            transformation: Transformation::Rotate {
                centre: [0.0, 0.0],
                angle: 90.0,
            },
            copies: 0,
        }),
    );

    assert_eq!(frame(&fixture), [[-1.0, 3.0], [-2.0, 7.0], [-4.0, 2.0]]);
    assert!(errors(&fixture).is_empty(), "{:?}", errors(&fixture));
}
