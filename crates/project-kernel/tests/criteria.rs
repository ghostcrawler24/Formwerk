//! „Nach Kriterien auswählen“ (#142): the Project Kernel evaluates a list of criteria
//! `{field, operator, value}` on a snapshot, all of them together, and gives the IDs of the
//! 3D Objects it hits in the order of the snapshot, at Seam A (ADR 0001).

use std::path::{Path, PathBuf};

use project_kernel::{
    ComponentKind, Criterion, ProjectKernelError, ProjectSnapshot, criterion_fields, load_project,
    select_by_criteria,
};
use serde_json::{Value, json};

/// Two slabs and two walls on the Storey `storey-ground`, all on `layer-001`:
/// `slab-assembly-001` (Assembly „Bodenplatte“, 0.25 m of concrete), `slab-direct-001`
/// (0.3 m, concrete), `wall-assembly-001` (Assembly „Außenwand“, plaster, concrete,
/// plaster, together 0.23 m) and `wall-direct-001` (0.24 m, plaster), both walls 2.8 m high.
fn thickness_rules() -> ProjectSnapshot {
    load_project(fixture_path("valid-thickness-rules")).expect("fixture should load")
}

/// The walls `wall-001` „Ground Wall South“ and `wall-003` „Ground Wall East“ on
/// `storey-ground` and `wall-002` „Upper Wall South“ on `storey-upper`, each 0.24 m thick
/// and 2.8 m high.
fn two_storeys() -> ProjectSnapshot {
    load_project(fixture_path("valid-two-storeys")).expect("fixture should load")
}

fn criterion(field: &str, operator: &str, value: Value) -> Criterion {
    Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    }
}

fn selected(snapshot: &ProjectSnapshot, criteria: &[Criterion]) -> Vec<String> {
    select_by_criteria(snapshot, criteria, None).expect("the criteria should be valid")
}

/// The reason of the error the kernel gives for `criteria`.
fn reason(criteria: &[Criterion]) -> String {
    match select_by_criteria(&thickness_rules(), criteria, None) {
        Err(ProjectKernelError::InvalidCriteria { reason }) => reason,
        other => panic!("the criteria should be invalid: {other:?}"),
    }
}

#[test]
fn no_criteria_select_every_3d_object_in_the_order_of_the_snapshot() {
    assert_eq!(
        selected(&thickness_rules(), &[]),
        [
            "slab-assembly-001",
            "slab-direct-001",
            "wall-assembly-001",
            "wall-direct-001"
        ]
    );
}

#[test]
fn the_type_selects_the_components_of_that_type_or_all_others() {
    let snapshot = thickness_rules();

    assert_eq!(
        selected(&snapshot, &[criterion("type", "is", json!("wall"))]),
        ["wall-assembly-001", "wall-direct-001"]
    );
    assert_eq!(
        selected(&snapshot, &[criterion("type", "isNot", json!("wall"))]),
        ["slab-assembly-001", "slab-direct-001"]
    );
}

#[test]
fn all_criteria_hold_together() {
    assert_eq!(
        selected(
            &thickness_rules(),
            &[
                criterion("type", "is", json!("wall")),
                criterion("buildingMaterial", "is", json!("material-concrete")),
            ]
        ),
        ["wall-assembly-001"]
    );
}

#[test]
fn a_building_material_hits_directly_and_in_a_layer_of_the_assembly() {
    let snapshot = thickness_rules();

    // The slab with direct thickness has concrete itself, the other slab and the exterior
    // wall in a layer of their Assembly.
    assert_eq!(
        selected(
            &snapshot,
            &[criterion(
                "buildingMaterial",
                "is",
                json!("material-concrete")
            )]
        ),
        ["slab-assembly-001", "slab-direct-001", "wall-assembly-001"]
    );
    assert_eq!(
        selected(
            &snapshot,
            &[criterion(
                "buildingMaterial",
                "isNot",
                json!("material-concrete")
            )]
        ),
        ["wall-direct-001"]
    );
    // The plaster of the exterior wall is its outer layers.
    assert_eq!(
        selected(
            &snapshot,
            &[criterion(
                "buildingMaterial",
                "is",
                json!("material-white-plaster")
            )]
        ),
        ["wall-assembly-001", "wall-direct-001"]
    );
}

#[test]
fn the_assembly_selects_its_components_and_null_those_with_direct_thickness() {
    let snapshot = thickness_rules();

    assert_eq!(
        selected(
            &snapshot,
            &[criterion("assembly", "is", json!("assembly-exterior-wall"))]
        ),
        ["wall-assembly-001"]
    );
    // „Gleicher Aufbau“ of a wall with direct thickness: walls of the same thickness without
    // an Assembly.
    assert_eq!(
        selected(
            &snapshot,
            &[
                criterion("type", "is", json!("wall")),
                criterion("assembly", "is", Value::Null),
                criterion("thickness", "is", json!(0.24)),
            ]
        ),
        ["wall-direct-001"]
    );
    assert_eq!(
        selected(&snapshot, &[criterion("assembly", "isNot", Value::Null)]),
        ["slab-assembly-001", "wall-assembly-001"]
    );
}

#[test]
fn the_thickness_is_the_total_thickness_and_compares_in_metres() {
    let snapshot = thickness_rules();

    // The layers of the exterior wall add up to 0.23 m.
    assert_eq!(
        selected(&snapshot, &[criterion("thickness", "is", json!(0.23))]),
        ["wall-assembly-001"]
    );
    assert_eq!(
        selected(
            &snapshot,
            &[criterion("thickness", "lessThan", json!(0.24))]
        ),
        ["wall-assembly-001"]
    );
    assert_eq!(
        selected(
            &snapshot,
            &[criterion("thickness", "greaterThan", json!(0.24))]
        ),
        ["slab-assembly-001", "slab-direct-001"]
    );
    assert_eq!(
        selected(&snapshot, &[criterion("thickness", "isNot", json!(0.24))]),
        ["slab-assembly-001", "slab-direct-001", "wall-assembly-001"]
    );
}

#[test]
fn the_height_hits_only_components_that_have_one() {
    let snapshot = thickness_rules();

    assert_eq!(
        selected(&snapshot, &[criterion("height", "greaterThan", json!(2.5))]),
        ["wall-assembly-001", "wall-direct-001"]
    );
    assert_eq!(
        selected(&snapshot, &[criterion("height", "lessThan", json!(2.5))]),
        Vec::<String>::new()
    );
    assert_eq!(
        selected(&snapshot, &[criterion("height", "is", json!(2.8))]),
        ["wall-assembly-001", "wall-direct-001"]
    );
}

#[test]
fn the_storey_is_the_base_storey_and_the_optional_storey_narrows_every_criterion() {
    let snapshot = two_storeys();

    assert_eq!(
        selected(
            &snapshot,
            &[criterion("storey", "is", json!("storey-upper"))]
        ),
        ["wall-002"]
    );
    assert_eq!(
        selected(
            &snapshot,
            &[criterion("storey", "isNot", json!("storey-upper"))]
        ),
        ["wall-001", "wall-003"]
    );
    assert_eq!(
        select_by_criteria(
            &snapshot,
            &[criterion("type", "is", json!("wall"))],
            Some("storey-ground")
        )
        .unwrap(),
        ["wall-001", "wall-003"]
    );
}

#[test]
fn the_name_is_the_whole_name_or_contains_a_text_regardless_of_case() {
    let snapshot = two_storeys();

    assert_eq!(
        selected(
            &snapshot,
            &[criterion("name", "is", json!("Ground Wall East"))]
        ),
        ["wall-003"]
    );
    assert_eq!(
        selected(&snapshot, &[criterion("name", "contains", json!("south"))]),
        ["wall-001", "wall-002"]
    );
    assert_eq!(
        selected(
            &snapshot,
            &[criterion("name", "isNot", json!("Ground Wall East"))]
        ),
        ["wall-001", "wall-002"]
    );
}

#[test]
fn a_layer_selects_its_components_and_a_missing_one_none() {
    let snapshot = two_storeys();

    assert_eq!(
        selected(&snapshot, &[criterion("layer", "is", json!("layer-001"))]),
        ["wall-001", "wall-002", "wall-003"]
    );
    // A Layer that does not exist is no error: it hits nothing.
    assert_eq!(
        selected(&snapshot, &[criterion("layer", "is", json!("layer-gone"))]),
        Vec::<String>::new()
    );
}

#[test]
fn invalid_criteria_are_an_error_with_the_reason() {
    assert_eq!(
        reason(&[criterion("colour", "is", json!("red"))]),
        "criterion 1: unknown field \"colour\"; the fields are type, layer, assembly, \
         buildingMaterial, storey, height, thickness, name, renovationStatus, function, windowType, doorType, typeRef, host, block, id, part, connectedTo, insideArea, touchesArea"
    );
    assert_eq!(
        reason(&[
            criterion("type", "is", json!("wall")),
            criterion("name", "like", json!("Wand")),
        ]),
        "criterion 2: unknown operator \"like\"; the operators are is, isNot, lessThan, \
         greaterThan, contains"
    );
    assert_eq!(
        reason(&[criterion("layer", "lessThan", json!("layer-001"))]),
        "criterion 1: the field \"layer\" has no operator \"lessThan\"; it has is, isNot"
    );
    assert_eq!(
        reason(&[criterion("height", "contains", json!(2.8))]),
        "criterion 1: the field \"height\" has no operator \"contains\"; it has is, isNot, \
         lessThan, greaterThan"
    );
    assert_eq!(
        reason(&[criterion("thickness", "lessThan", json!("thin"))]),
        "criterion 1: the value of \"thickness\" needs to be a number in metres, not \"thin\""
    );
    assert_eq!(
        reason(&[criterion("type", "is", Value::Null)]),
        "criterion 1: the value of \"type\" needs to be a text, not null"
    );
    assert_eq!(
        reason(&[criterion("assembly", "is", json!(3))]),
        "criterion 1: the value of \"assembly\" needs to be an ID or null, not 3"
    );
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

/// The fields for all known kinds together are all there are, as the reason of an unknown
/// field lists them; a kind has those of every component and its own (#511).
#[test]
fn each_field_of_a_criterion_belongs_to_every_component_or_to_a_kind() {
    let all = criterion_fields(&ComponentKind::KNOWN);
    assert!(
        reason(&[criterion("colour", "is", json!("red"))])
            .ends_with(&format!("the fields are {}", all.join(", ")))
    );
    let common = [
        "type",
        "layer",
        "storey",
        "name",
        "renovationStatus",
        "block",
        "id",
        "insideArea",
        "touchesArea",
    ];
    assert_eq!(criterion_fields([]), common);
    // A Freiform may sit in a host (#637), a promoted detail always does, a wall never.
    let mut hosted = common.to_vec();
    hosted.insert(5, "host");
    for kind in [ComponentKind::Freeform, ComponentKind::GenericObject] {
        assert_eq!(criterion_fields([&kind]), hosted);
    }
    // Only a promoted detail is one of a window or door (#650).
    let after_id = hosted.iter().position(|field| *field == "id").unwrap() + 1;
    hosted.insert(after_id, "part");
    assert_eq!(criterion_fields([&ComponentKind::Part]), hosted);
    assert_eq!(
        criterion_fields([&ComponentKind::Wall]),
        [
            "type",
            "layer",
            "assembly",
            "buildingMaterial",
            "storey",
            "height",
            "thickness",
            "name",
            "renovationStatus",
            "block",
            "id",
            "connectedTo",
            "insideArea",
            "touchesArea"
        ]
    );
    assert_eq!(
        criterion_fields([&ComponentKind::Window]),
        [
            "type",
            "layer",
            "storey",
            "name",
            "renovationStatus",
            "windowType",
            "typeRef",
            "host",
            "block",
            "id",
            "insideArea",
            "touchesArea"
        ]
    );
}
