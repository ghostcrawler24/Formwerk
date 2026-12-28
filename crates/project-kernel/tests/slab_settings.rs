//! Einstellungen der Decke (#305): the fields of the slab as a table (parameter list, standard
//! values, bounds), „Einstellungen ändern“ with every Reference Side (`top`, `bottom`,
//! `center`, `layer`, `free`) — a new one keeps the body where it is and moves the
//! `baseOffset` —, the check of the Reference Side and the function as a criterion.

use project_kernel::{
    ChangeOutcome, ChangeStatus, ComponentKind, Criterion, NewSlab, OutlinePoint, ParameterKind,
    ParameterSetting, ParameterValue, ProjectChange, ValidationSeverity, apply_change,
    component_module, derive_project_outputs, derive_slab_parameters, load_project,
    object_parameters, parameter_list, select_by_criteria,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A project with the CAD Attributes of the fixture `valid-thickness-rules`, whose Assembly
/// `assembly-exterior-wall` has three layers (0.015, 0.2, 0.015 m, the sum 0.23 m).
fn project() -> ProjectFixture {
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
    fixture
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting::number(key, value)
}

fn empty(key: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: None,
    }
}

/// „Decke anlegen“ of a 4 × 3 m slab on the ground Storey with `parameters`, accepted.
fn create_slab(fixture: &ProjectFixture, parameters: Vec<ParameterSetting>) {
    let outline = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
        .map(|point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .to_vec();
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateSlab(NewSlab {
            base_storey: "storey-ground".to_string(),
            outline,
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

fn thickness(metres: f64) -> Vec<ParameterSetting> {
    vec![text("structure", "thickness"), number("thickness", metres)]
}

fn assembly() -> Vec<ParameterSetting> {
    vec![
        text("structure", "assembly"),
        text("assemblyRef", "assembly-exterior-wall"),
    ]
}

/// „Einstellungen ändern“ of `ids` with `settings`.
fn change(
    fixture: &ProjectFixture,
    ids: &[&str],
    settings: Vec<ParameterSetting>,
) -> Result<ChangeOutcome, project_kernel::ProjectKernelError> {
    apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: ids.iter().map(|id| id.to_string()).collect(),
            settings,
        },
    )
}

fn accept(
    fixture: &ProjectFixture,
    ids: &[&str],
    settings: Vec<ParameterSetting>,
) -> ChangeOutcome {
    let outcome = change(fixture, ids, settings).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    outcome
}

fn record(fixture: &ProjectFixture, id: &str) -> Value {
    let text =
        std::fs::read_to_string(fixture.path().join(format!("objects/{id}/object.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn value(fixture: &ProjectFixture, id: &str, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, id)
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .and_then(|setting| setting.value)
}

/// `[min z, max z]` of the bounding box of `id`.
fn z_range(fixture: &ProjectFixture, id: &str) -> [f64; 2] {
    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());
    let geometry = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == id)
        .unwrap_or_else(|| panic!("{id} has a bounding box"));
    [
        geometry.bounding_box().min()[2],
        geometry.bounding_box().max()[2],
    ]
}

fn assert_z(actual: [f64; 2], expected: [f64; 2], what: &str) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (a - e).abs() <= 1e-9),
        "{what}: {actual:?} instead of {expected:?}"
    );
}

fn base_offset(fixture: &ProjectFixture, id: &str) -> f64 {
    record(fixture, id)["parameters"]
        .get("baseOffset")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    let snapshot = load_project(fixture.path()).unwrap();
    project_kernel::validate_project(&snapshot)
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

// --- the table ---------------------------------------------------------------------------

#[test]
fn the_parameter_list_of_the_slab_is_its_table_in_the_order_of_the_dialog() {
    let list = parameter_list("slab").expect("the slab has a parameter list");

    let keys = list
        .iter()
        .map(|parameter| parameter.key.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            "referenceSide",
            "referenceLayerBoundary",
            "referenceOffset",
            "baseStorey",
            "baseOffset",
            "function",
            "structure",
            "thickness",
            "materialRef",
            "assemblyRef",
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
    let ParameterKind::Choice(sides) = &find("referenceSide").kind else {
        panic!("the Reference Side is a choice");
    };
    assert_eq!(
        sides
            .iter()
            .map(|side| side.value.as_str())
            .collect::<Vec<_>>(),
        ["top", "bottom", "center", "layer", "free"]
    );
    let ParameterKind::Choice(functions) = &find("function").kind else {
        panic!("the function is a choice");
    };
    assert_eq!(
        functions
            .iter()
            .map(|function| function.value.as_str())
            .collect::<Vec<_>>(),
        ["floor", "ceiling", "baseSlab", "flatRoof"]
    );
    // The boundary applies with `layer`, the offset with `free`; an Assembly is one for slabs.
    let condition = |key: &str| find(key).condition.clone().unwrap();
    assert_eq!(condition("referenceLayerBoundary").key, "referenceSide");
    assert_eq!(
        condition("referenceLayerBoundary").values,
        [Some(ParameterValue::Text("layer".to_string()))]
    );
    assert_eq!(
        condition("referenceOffset").values,
        [Some(ParameterValue::Text("free".to_string()))]
    );
    assert_eq!(find("assemblyRef").use_with.as_deref(), Some("slab"));
    assert_eq!(find("referenceLayerBoundary").min.unwrap().value, 1.0);
    assert_eq!(find("referenceOffset").min.unwrap().value, 0.0);
}

#[test]
fn a_new_slab_starts_with_the_reference_side_top_without_offset_as_a_floor() {
    let fixture = project();
    let snapshot = load_project(fixture.path()).unwrap();

    let standard = component_module(&ComponentKind::Slab)
        .unwrap()
        .standard_values(&snapshot)
        .unwrap();

    let standard = |key: &str| {
        standard
            .iter()
            .find(|setting| setting.key == key)
            .and_then(|setting| setting.value.clone())
    };
    assert_eq!(
        standard("referenceSide"),
        Some(ParameterValue::Text("top".to_string()))
    );
    assert_eq!(standard("baseOffset"), Some(ParameterValue::Number(0.0)));
    assert_eq!(
        standard("function"),
        Some(ParameterValue::Text("floor".to_string()))
    );
    assert_eq!(standard("referenceLayerBoundary"), None);
    assert_eq!(standard("referenceOffset"), None);
}

#[test]
fn a_slab_without_the_fields_reads_the_standard_values() {
    let fixture = project();
    create_slab(&fixture, thickness(0.25));

    assert_eq!(
        value(&fixture, "slab-001", "referenceSide"),
        Some(ParameterValue::Text("top".to_string()))
    );
    assert_eq!(
        value(&fixture, "slab-001", "baseOffset"),
        Some(ParameterValue::Number(0.0))
    );
    assert_eq!(
        value(&fixture, "slab-001", "function"),
        Some(ParameterValue::Text("floor".to_string()))
    );
}

// --- every Reference Side ----------------------------------------------------------------

#[test]
fn the_reference_side_bottom_keeps_the_body_and_moves_the_base_offset_down_by_the_thickness() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));
    assert_z(z_range(&fixture, "slab-001"), [-0.3, 0.0], "before");

    accept(
        &fixture,
        &["slab-001"],
        vec![text("referenceSide", "bottom")],
    );

    assert_z(z_range(&fixture, "slab-001"), [-0.3, 0.0], "after");
    assert_eq!(base_offset(&fixture, "slab-001"), -0.3);
    assert_eq!(
        record(&fixture, "slab-001")["parameters"]["referenceSide"],
        "bottom"
    );
}

#[test]
fn the_reference_side_center_keeps_the_body_and_moves_the_base_offset_down_by_half() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));

    accept(
        &fixture,
        &["slab-001"],
        vec![text("referenceSide", "center")],
    );

    assert_z(z_range(&fixture, "slab-001"), [-0.3, 0.0], "body");
    assert_eq!(base_offset(&fixture, "slab-001"), -0.15);
}

#[test]
fn the_reference_side_top_after_bottom_returns_the_base_offset() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));
    accept(
        &fixture,
        &["slab-001"],
        vec![text("referenceSide", "bottom")],
    );

    accept(&fixture, &["slab-001"], vec![text("referenceSide", "top")]);

    assert_z(z_range(&fixture, "slab-001"), [-0.3, 0.0], "body");
    assert_eq!(base_offset(&fixture, "slab-001"), 0.0);
}

#[test]
fn the_reference_side_layer_lies_on_a_boundary_counted_from_the_top() {
    let fixture = project();
    create_slab(&fixture, assembly());
    assert_z(z_range(&fixture, "slab-001"), [-0.23, 0.0], "before");

    accept(
        &fixture,
        &["slab-001"],
        vec![
            text("referenceSide", "layer"),
            number("referenceLayerBoundary", 2.0),
        ],
    );

    // Boundary 2 lies below the first two layers: 0.015 + 0.2 under the top.
    assert_z(z_range(&fixture, "slab-001"), [-0.23, 0.0], "body");
    assert_eq!(base_offset(&fixture, "slab-001"), -0.215);
    assert_eq!(
        record(&fixture, "slab-001")["parameters"]["referenceLayerBoundary"],
        2
    );
}

#[test]
fn the_reference_side_free_lies_at_an_offset_from_the_top() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));

    accept(
        &fixture,
        &["slab-001"],
        vec![
            text("referenceSide", "free"),
            number("referenceOffset", 0.1),
        ],
    );

    assert_z(z_range(&fixture, "slab-001"), [-0.3, 0.0], "body");
    assert_eq!(base_offset(&fixture, "slab-001"), -0.1);
}

#[test]
fn a_new_reference_side_removes_the_boundary_and_offset_of_the_old_one() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));
    accept(
        &fixture,
        &["slab-001"],
        vec![
            text("referenceSide", "free"),
            number("referenceOffset", 0.1),
        ],
    );

    accept(
        &fixture,
        &["slab-001"],
        vec![text("referenceSide", "center")],
    );

    assert!(record(&fixture, "slab-001")["parameters"]["referenceOffset"].is_null());
    assert_z(z_range(&fixture, "slab-001"), [-0.3, 0.0], "body");
}

#[test]
fn a_base_offset_in_the_same_change_wins_over_keeping_the_body() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));

    accept(
        &fixture,
        &["slab-001"],
        vec![text("referenceSide", "bottom"), number("baseOffset", 0.1)],
    );

    assert_eq!(base_offset(&fixture, "slab-001"), 0.1);
    // The bottom lies 0.1 above the storey, the top 0.3 above that.
    assert_z(z_range(&fixture, "slab-001"), [0.1, 0.4], "body");
}

#[test]
fn the_base_offset_raises_the_slab_and_the_top_follows_the_reference_side() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));

    accept(&fixture, &["slab-001"], vec![number("baseOffset", 0.5)]);

    assert_z(z_range(&fixture, "slab-001"), [0.2, 0.5], "on the top");
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(derive_slab_parameters(&snapshot)[0].top(), 0.5);
}

#[test]
fn a_slab_created_on_the_reference_side_bottom_has_its_bottom_on_the_height() {
    let fixture = project();
    let mut parameters = thickness(0.3);
    parameters.push(text("referenceSide", "bottom"));

    create_slab(&fixture, parameters);

    // The drawn height is the reference line.
    assert_z(z_range(&fixture, "slab-001"), [0.0, 0.3], "body");
    let snapshot = load_project(fixture.path()).unwrap();
    let slab = &derive_slab_parameters(&snapshot)[0];
    assert_eq!(slab.height(), 0.0);
    assert_eq!(slab.reference_offset(), 0.3);
    assert_eq!(slab.top(), 0.3);
}

// --- invalid values ----------------------------------------------------------------------

#[test]
fn layer_without_a_boundary_and_free_without_an_offset_are_an_invalid_change() {
    let fixture = project();
    create_slab(&fixture, assembly());

    let layer = change(
        &fixture,
        &["slab-001"],
        vec![text("referenceSide", "layer")],
    );
    let free = change(&fixture, &["slab-001"], vec![text("referenceSide", "free")]);

    assert!(
        layer
            .unwrap_err()
            .to_string()
            .contains("referenceSide layer needs a referenceLayerBoundary")
    );
    assert!(
        free.unwrap_err()
            .to_string()
            .contains("referenceSide free needs a referenceOffset")
    );
}

#[test]
fn a_boundary_with_another_reference_side_and_an_unknown_side_are_an_invalid_change() {
    let fixture = project();
    create_slab(&fixture, assembly());

    let boundary = change(
        &fixture,
        &["slab-001"],
        vec![number("referenceLayerBoundary", 1.0)],
    );
    let side = change(&fixture, &["slab-001"], vec![text("referenceSide", "left")]);
    let fraction = change(
        &fixture,
        &["slab-001"],
        vec![
            text("referenceSide", "layer"),
            number("referenceLayerBoundary", 1.5),
        ],
    );

    assert!(
        boundary
            .unwrap_err()
            .to_string()
            .contains("referenceLayerBoundary does not apply to slab-001")
    );
    assert!(
        side.unwrap_err()
            .to_string()
            .contains("referenceSide takes one of top, bottom, center, layer, free")
    );
    assert!(fraction.is_err());
}

#[test]
fn a_boundary_or_offset_outside_the_slab_is_blocked_and_names_its_bounds() {
    let fixture = project();
    create_slab(&fixture, assembly());

    let boundary = change(
        &fixture,
        &["slab-001"],
        vec![
            text("referenceSide", "layer"),
            number("referenceLayerBoundary", 3.0),
        ],
    )
    .unwrap();
    let offset = change(
        &fixture,
        &["slab-001"],
        vec![
            text("referenceSide", "free"),
            number("referenceOffset", 0.5),
        ],
    )
    .unwrap();

    assert_eq!(boundary.status(), ChangeStatus::Blocked);
    assert!(boundary.report().diagnostics().iter().any(|diagnostic| {
        diagnostic.message().contains(
            "slab slab-001 parameters.referenceLayerBoundary must be a whole number from 1 to 2",
        )
    }));
    assert_eq!(offset.status(), ChangeStatus::Blocked);
    assert!(offset.report().diagnostics().iter().any(|diagnostic| {
        diagnostic
            .message()
            .contains("slab slab-001 parameters.referenceOffset must be a number from 0 to 0.23")
    }));
}

#[test]
fn the_check_of_the_reference_side_finds_what_a_record_by_hand_gets_wrong() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));
    let path = "objects/slab-001/object.json";
    let mut slab = record(&fixture, "slab-001");
    let mut write = |parameters: Value| {
        slab["parameters"] = parameters;
        fixture.write(path, serde_json::to_string(&slab).unwrap());
        errors(&fixture)
    };

    assert_eq!(
        write(json!({"thickness": 0.3, "referenceSide": "middle"})),
        ["slab slab-001 parameters.referenceSide must be top, bottom, center, layer or free"]
    );
    assert_eq!(
        write(json!({"thickness": 0.3, "referenceSide": "layer", "referenceLayerBoundary": 1})),
        ["slab slab-001 parameters.referenceSide layer needs an Assembly (parameters.assemblyRef)"]
    );
    assert_eq!(
        write(json!({"thickness": 0.3, "referenceOffset": 0.1})),
        ["slab slab-001 parameters.referenceOffset applies only with referenceSide free"]
    );
    assert!(
        write(json!({"thickness": 0.3, "referenceSide": "free", "referenceOffset": 0.3}))
            .is_empty()
    );
}

// --- several slabs, function -------------------------------------------------------------

#[test]
fn two_slabs_change_together_each_keeping_its_own_body() {
    let fixture = project();
    create_slab(&fixture, thickness(0.3));
    create_slab(&fixture, thickness(0.2));

    accept(
        &fixture,
        &["slab-001", "slab-002"],
        vec![text("referenceSide", "bottom")],
    );

    assert_eq!(base_offset(&fixture, "slab-001"), -0.3);
    assert_eq!(base_offset(&fixture, "slab-002"), -0.2);
    assert_z(z_range(&fixture, "slab-002"), [-0.2, 0.0], "second body");
}

#[test]
fn the_function_is_written_and_filters_as_a_criterion() {
    let fixture = project();
    create_slab(&fixture, thickness(0.25));
    create_slab(&fixture, thickness(0.25));
    create_slab(&fixture, thickness(0.25));
    accept(&fixture, &["slab-002"], vec![text("function", "flatRoof")]);
    accept(&fixture, &["slab-003"], vec![text("function", "baseSlab")]);
    let snapshot = load_project(fixture.path()).unwrap();
    let hits = |operator: &str, function: &str| {
        select_by_criteria(
            &snapshot,
            &[Criterion {
                field: "function".to_string(),
                operator: operator.to_string(),
                value: json!(function),
            }],
            None,
        )
        .unwrap()
    };

    assert_eq!(
        record(&fixture, "slab-002")["parameters"]["function"],
        "flatRoof"
    );
    assert_eq!(hits("is", "flatRoof"), ["slab-002"]);
    // A slab without the field is a floor.
    assert_eq!(hits("is", "floor"), ["slab-001"]);
    assert_eq!(hits("isNot", "flatRoof"), ["slab-001", "slab-003"]);
    assert!(change(&fixture, &["slab-001"], vec![text("function", "roof")]).is_err());
    assert!(change(&fixture, &["slab-001"], vec![empty("function")]).is_err());
}

#[test]
fn the_layer_and_the_thickness_of_a_slab_change_through_the_table() {
    let fixture = project();
    create_slab(&fixture, thickness(0.25));

    accept(&fixture, &["slab-001"], vec![number("thickness", 0.4)]);
    assert_z(z_range(&fixture, "slab-001"), [-0.4, 0.0], "thicker");
    accept(&fixture, &["slab-001"], assembly());

    let slab = record(&fixture, "slab-001");
    assert_eq!(slab["parameters"]["assemblyRef"], "assembly-exterior-wall");
    assert!(slab["parameters"]["thickness"].is_null());
}

// --- Umbau-Status (#319) ------------------------------------------------------------------

#[test]
fn a_new_slab_gets_the_renovation_status_of_its_presets_at_its_frame() {
    let fixture = project();
    let mut demolish = thickness(0.25);
    demolish.push(text("renovationStatus", "demolish"));
    let mut new = thickness(0.25);
    new.push(text("renovationStatus", "new"));

    create_slab(&fixture, demolish);
    create_slab(&fixture, new);

    // After `name`, beside it, not among the parameters.
    let first = record(&fixture, "slab-001");
    assert_eq!(first["renovationStatus"], "demolish");
    assert!(first["parameters"]["renovationStatus"].is_null());
    let keys = first.as_object().unwrap().keys().collect::<Vec<_>>();
    let name = keys.iter().position(|key| *key == "name").unwrap();
    assert_eq!(keys[name + 1], "renovationStatus");
    // New is the standard: the field is left out.
    assert!(
        record(&fixture, "slab-002")
            .get("renovationStatus")
            .is_none()
    );
    assert_eq!(
        value(&fixture, "slab-001", "renovationStatus"),
        Some(ParameterValue::Text("demolish".to_string()))
    );
    assert_eq!(
        value(&fixture, "slab-002", "renovationStatus"),
        Some(ParameterValue::Text("new".to_string()))
    );
}

#[test]
fn a_renovation_status_that_is_none_of_the_three_does_not_create_the_slab() {
    let fixture = project();
    let mut wrong = thickness(0.25);
    wrong.push(text("renovationStatus", "ruin"));
    let outline = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]]
        .map(|point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .to_vec();

    let error = apply_change(
        fixture.path(),
        &ProjectChange::CreateSlab(NewSlab {
            base_storey: "storey-ground".to_string(),
            outline,
            parameters: wrong,
        }),
    )
    .unwrap_err();

    assert!(error.to_string().contains("renovationStatus"), "{error}");
    assert!(!fixture.path().join("objects/slab-001").exists());
}
