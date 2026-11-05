use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use project_kernel::{
    DerivedOutputKind, DerivedOutputMetadata, DerivedProjectOutputs, GeneratedViewGeometry,
    ObjectBoundingGeometry, QuantitySummary, create_project, derive_project_outputs,
    derive_wall_parameters, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

#[test]
fn derives_lightweight_cache_only_outputs_from_project_records() {
    let snapshot =
        load_project(fixture_path("valid-view-documentation")).expect("fixture should load");

    let outputs = derive_project_outputs(&snapshot);

    assert_eq!(outputs.bounding_geometry().len(), 1);
    let wall_bounds = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "wall-001")
        .expect("wall bounding geometry should be derived");
    assert_eq!(wall_bounds.object_type(), "wall");
    assert_eq!(wall_bounds.bounding_box().min(), &[0.0, -0.12, 0.0]);
    assert_eq!(wall_bounds.bounding_box().max(), &[4.0, 0.12, 2.8]);
    assert_eq!(
        wall_bounds.metadata().output_kind(),
        DerivedOutputKind::ObjectBoundingGeometry
    );
    assert_eq!(wall_bounds.metadata().project_entity_id(), "wall-001");
    assert!(wall_bounds.metadata().cache_key().contains("wall-001"));
    assert!(wall_bounds.metadata().cache_key().contains("object-bounds"));

    assert_eq!(outputs.generated_view_geometry().len(), 1);
    let view_geometry = outputs
        .generated_view_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "view-ground-plan")
        .expect("view geometry stub should be derived");
    assert_eq!(view_geometry.view_type(), "plan");
    assert_eq!(view_geometry.display_style(), Some("hiddenLine"));
    assert_eq!(view_geometry.object_references(), &["wall-001".to_string()]);
    assert_eq!(view_geometry.projected_object_count(), 1);
    assert_eq!(
        view_geometry.metadata().output_kind(),
        DerivedOutputKind::GeneratedViewGeometry
    );

    let wall_quantities = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "wall-001")
        .expect("wall quantity summary should be derived");
    assert_eq!(wall_quantities.quantity("count"), Some(1.0));
    assert_eq!(wall_quantities.quantity("length"), Some(4.0));
    assert_eq!(wall_quantities.quantity("height"), Some(2.8));
    assert_eq!(wall_quantities.quantity("volume"), Some(2.688));
    assert_eq!(
        wall_quantities.metadata().output_kind(),
        DerivedOutputKind::QuantitySummary
    );

    assert!(
        snapshot
            .records()
            .iter()
            .all(|record| !record.relative_path().starts_with(".cache")),
        "derived outputs must remain cache-only and not load committed cache records"
    );
}

#[test]
fn derives_representative_bounds_for_generic_primitive_fixture_objects() {
    let snapshot = load_project(fixture_path("valid-generic-object-asset-reference"))
        .expect("fixture should load");

    let outputs = derive_project_outputs(&snapshot);
    let primitive = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "primitive-box-001")
        .expect("primitive box bounds should be derived from fixture parameters");

    assert_eq!(primitive.object_type(), "genericObject");
    assert_eq!(primitive.bounding_box().min(), &[0.0, 0.0, 0.0]);
    assert_eq!(primitive.bounding_box().max(), &[1.0, 1.0, 1.0]);

    let quantities = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "primitive-box-001")
        .expect("primitive box quantity summary should be derived");
    assert_eq!(quantities.quantity("volume"), Some(1.0));
}

#[test]
fn derives_bounds_and_quantities_for_slab_and_hosted_opening_fixtures() {
    let slab_snapshot =
        load_project(fixture_path("valid-thickness-rules")).expect("slab fixture should load");
    let slab_outputs = derive_project_outputs(&slab_snapshot);
    let slab = slab_outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "slab-direct-001")
        .expect("slab bounds should be derived");

    assert_eq!(slab.object_type(), "slab");
    assert_eq!(slab.bounding_box().min(), &[0.0, 0.0, -0.3]);
    assert_eq!(slab.bounding_box().max(), &[1.0, 1.0, 0.0]);

    let opening_snapshot = load_project(fixture_path("valid-wall-hosted-opening"))
        .expect("opening fixture should load");
    let opening_outputs = derive_project_outputs(&opening_snapshot);
    let window = opening_outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "window-001")
        .expect("hosted window bounds should be derived");

    assert_eq!(window.object_type(), "window");
    assert_eq!(window.bounding_box().min(), &[1.5, -0.12, 0.9]);
    assert_eq!(window.bounding_box().max(), &[2.5, 0.12, 2.1]);

    let door_quantities = opening_outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "door-001")
        .expect("hosted door quantity summary should be derived");
    assert_eq!(door_quantities.quantity("openingArea"), Some(1.89));
}

#[test]
fn derived_output_cache_keys_update_when_relevant_inputs_change() {
    let before_path = fixture_path("valid-view-documentation");
    let after_path = copy_fixture_to_temp("valid-view-documentation");
    let wall_path = after_path.join("objects/wall-001/object.json");
    let wall_text = fs::read_to_string(&wall_path).expect("wall fixture should read");
    fs::write(
        wall_path,
        wall_text.replace("\"height\": 2.8", "\"height\": 3.2"),
    )
    .expect("wall fixture copy should update");

    let before = load_project(before_path).expect("before fixture should load");
    let after = load_project(after_path).expect("after fixture should load");
    let before_outputs = derive_project_outputs(&before);
    let after_outputs = derive_project_outputs(&after);

    assert_ne!(
        cache_key_for_bounds(&before_outputs, "wall-001"),
        cache_key_for_bounds(&after_outputs, "wall-001"),
        "object bounds cache key should change with object input"
    );
    assert_ne!(
        cache_key_for_quantities(&before_outputs, "wall-001"),
        cache_key_for_quantities(&after_outputs, "wall-001"),
        "quantity cache key should change with object input"
    );
    assert_ne!(
        cache_key_for_view(&before_outputs, "view-ground-plan"),
        cache_key_for_view(&after_outputs, "view-ground-plan"),
        "view geometry cache key should change with referenced object input"
    );
}

#[test]
fn formatting_only_object_changes_preserve_values_but_change_dependent_metadata() {
    let before_fixture = ProjectFixture::new();
    let after_fixture = ProjectFixture::new();
    let view = r#"{"id":"view-wall","recordSchemaVersion":1,"type":"view","viewType":"plan","dependencies":{"objectRefs":["wall-001"]}}"#;
    before_fixture.write("views/view-wall/view.json", view);
    after_fixture.write("views/view-wall/view.json", view);
    before_fixture.write(
        "objects/wall-001/object.json",
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Reference Wall",
  "layerRef": "layer-001",
  "references": { "baseStorey": "storey-ground" },
  "placement": {
    "coordinateFrame": "project",
    "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "referenceSide": "center"
  }
}"#,
    );
    after_fixture.write(
        "objects/wall-001/object.json",
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","name":"Reference Wall","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]]},"parameters":{"height":2.8,"thickness":0.24,"referenceSide":"center"}}"#,
    );

    let before_snapshot = load_project(before_fixture.path()).unwrap();
    let after_snapshot = load_project(after_fixture.path()).unwrap();
    assert_eq!(
        before_snapshot
            .record(Path::new("objects/wall-001/object.json"))
            .unwrap()
            .json(),
        after_snapshot
            .record(Path::new("objects/wall-001/object.json"))
            .unwrap()
            .json(),
        "only the Project Record formatting should differ"
    );

    let before = derive_project_outputs(&before_snapshot);
    let after = derive_project_outputs(&after_snapshot);
    let before_bounds = find_bounds(&before, "wall-001").unwrap();
    let after_bounds = find_bounds(&after, "wall-001").unwrap();
    assert_eq!(before_bounds.bounding_box(), after_bounds.bounding_box());
    assert_ne!(before_bounds.metadata(), after_bounds.metadata());

    let before_quantities = find_quantities(&before, "wall-001");
    let after_quantities = find_quantities(&after, "wall-001");
    assert_eq!(
        before_quantities.quantities(),
        after_quantities.quantities()
    );
    assert_ne!(before_quantities.metadata(), after_quantities.metadata());

    let before_view = find_view(&before, "view-wall");
    let after_view = find_view(&after, "view-wall");
    assert_eq!(
        before_view.object_references(),
        after_view.object_references()
    );
    assert_eq!(
        before_view.projected_object_count(),
        after_view.projected_object_count()
    );
    assert_ne!(before_view.metadata(), after_view.metadata());
}

#[test]
fn unrelated_project_record_changes_preserve_derived_values_and_metadata() {
    let before_fixture = ProjectFixture::new();
    let after_fixture = ProjectFixture::new();
    after_fixture.write(
        "project.json",
        r#"{"id":"project-minimal","recordSchemaVersion":1,"type":"formwerkProject","name":"Renamed Project"}"#,
    );

    let before = derive_project_outputs(&load_project(before_fixture.path()).unwrap());
    let after = derive_project_outputs(&load_project(after_fixture.path()).unwrap());

    let before_bounds = find_bounds(&before, "wall-001").unwrap();
    let after_bounds = find_bounds(&after, "wall-001").unwrap();
    assert_eq!(before_bounds.bounding_box(), after_bounds.bounding_box());
    assert_eq!(before_bounds.metadata(), after_bounds.metadata());

    let before_quantities = find_quantities(&before, "wall-001");
    let after_quantities = find_quantities(&after, "wall-001");
    assert_eq!(
        before_quantities.quantities(),
        after_quantities.quantities()
    );
    assert_eq!(before_quantities.metadata(), after_quantities.metadata());
}

#[test]
fn hosted_opening_host_changes_update_bounds_and_metadata_but_not_quantities() {
    let before_fixture = hosted_opening_fixture([4, 0, 0]);
    let after_fixture = hosted_opening_fixture([0, 4, 0]);

    let before = derive_project_outputs(&load_project(before_fixture.path()).unwrap());
    let after = derive_project_outputs(&load_project(after_fixture.path()).unwrap());
    let before_bounds = find_bounds(&before, "window-001").unwrap();
    let after_bounds = find_bounds(&after, "window-001").unwrap();
    assert_bounds(before_bounds, [1.5, -0.12, 0.9], [2.5, 0.12, 2.1]);
    assert_bounds(after_bounds, [-0.12, 1.5, 0.9], [0.12, 2.5, 2.1]);
    assert_ne!(before_bounds.metadata(), after_bounds.metadata());

    let before_quantities = find_quantities(&before, "window-001");
    let after_quantities = find_quantities(&after, "window-001");
    assert_eq!(
        before_quantities.quantities(),
        after_quantities.quantities()
    );
    assert_ne!(before_quantities.metadata(), after_quantities.metadata());
}

#[test]
fn bounds_of_a_wall_and_its_openings_lie_on_the_side_of_the_axis_its_reference_side_gives() {
    // The axis runs along x, so left of it is +y.
    for (reference_side, min_y, max_y) in [
        ("left", -0.24, 0.0),
        ("right", 0.0, 0.24),
        ("center", -0.12, 0.12),
    ] {
        let fixture = ProjectFixture::new();
        fixture.write(
            "objects/wall-001/object.json",
            format!(
                r#"{{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[0,0,0],[4,0,0]]}},"parameters":{{"height":2.8,"thickness":0.24,"referenceSide":"{reference_side}"}}}}"#
            ),
        );
        fixture.write(
            "objects/wall-001/window-001.json",
            r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1.2},"sillHeight":0.9}}"#,
        );

        let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

        assert_eq!(
            [
                find_bounds(&outputs, "wall-001").unwrap(),
                find_bounds(&outputs, "window-001").unwrap(),
            ]
            .map(|bounds| (*bounds.bounding_box().min(), *bounds.bounding_box().max())),
            [
                ([0.0, min_y, 0.0], [4.0, max_y, 2.8]),
                ([1.5, min_y, 0.9], [2.5, max_y, 2.1]),
            ],
            "{reference_side}"
        );
    }
}

#[test]
fn opening_only_view_metadata_does_not_follow_the_opening_host() {
    let before_fixture = hosted_opening_fixture([4, 0, 0]);
    let after_fixture = hosted_opening_fixture([0, 4, 0]);
    let view = r#"{"id":"view-opening","recordSchemaVersion":1,"type":"view","viewType":"plan","dependencies":{"objectRefs":["window-001"]}}"#;
    before_fixture.write("views/view-opening/view.json", view);
    after_fixture.write("views/view-opening/view.json", view);

    let before = derive_project_outputs(&load_project(before_fixture.path()).unwrap());
    let after = derive_project_outputs(&load_project(after_fixture.path()).unwrap());
    assert_ne!(
        find_bounds(&before, "window-001").unwrap().metadata(),
        find_bounds(&after, "window-001").unwrap().metadata(),
        "the opening's own metadata includes its host"
    );

    let before_view = find_view(&before, "view-opening");
    let after_view = find_view(&after, "view-opening");
    assert_eq!(before_view.object_references(), ["window-001"]);
    assert_eq!(
        before_view.object_references(),
        after_view.object_references()
    );
    assert_eq!(before_view.projected_object_count(), 1);
    assert_eq!(
        before_view.projected_object_count(),
        after_view.projected_object_count()
    );
    assert_eq!(
        before_view.metadata(),
        after_view.metadata(),
        "View hashing includes the directly referenced opening record, not its host"
    );
}

#[test]
fn retained_partial_objects_keep_count_quantities_while_malformed_json_has_no_outputs() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/roof-unsupported/object.json",
        r#"{"id":"roof-unsupported","recordSchemaVersion":1,"type":"roof","role":"block","layerRef":"layer-001"}"#,
    );
    fixture.write(
        "objects/generic-incomplete/object.json",
        r#"{"id":"generic-incomplete","recordSchemaVersion":1,"type":"genericObject","role":"block","layerRef":"layer-001"}"#,
    );
    fixture.write(
        "objects/object-malformed/object.json",
        r#"{"id":"object-malformed","recordSchemaVersion":1,"type":"wall", broken"#,
    );

    let snapshot = load_project(fixture.path()).expect("partial Project Records should load");
    assert!(!validate_project(&snapshot).is_success());
    assert!(
        snapshot
            .objects()
            .iter()
            .any(|object| object.id() == "roof-unsupported")
    );
    assert!(
        snapshot
            .objects()
            .iter()
            .any(|object| object.id() == "generic-incomplete")
    );
    assert!(
        snapshot
            .objects()
            .iter()
            .all(|object| object.id() != "object-malformed"),
        "malformed JSON has no 3D Object projection"
    );

    let outputs = derive_project_outputs(&snapshot);

    for (id, object_type) in [
        ("roof-unsupported", "roof"),
        ("generic-incomplete", "genericObject"),
    ] {
        assert!(find_bounds(&outputs, id).is_none());
        let quantities = find_quantities(&outputs, id);
        assert_eq!(quantities.object_type(), object_type);
        assert_quantities(quantities, &[("count", 1.0)]);
    }
    assert!(find_bounds(&outputs, "object-malformed").is_none());
    assert!(
        outputs
            .quantity_summaries()
            .iter()
            .all(|summary| summary.entity_id() != "object-malformed")
    );
}

#[test]
fn degenerate_and_malformed_numerical_inputs_preserve_partial_results_and_defaults() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-zero-axis/object.json",
        r#"{"id":"wall-zero-axis","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","placement":{"axis":[[2,3,4],[2,3,4]]},"parameters":{"height":3,"thickness":0.2}}"#,
    );
    fixture.write(
        "objects/wall-malformed-axis/object.json",
        r#"{"id":"wall-malformed-axis","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","placement":{"axis":[[0,0,0],[4,"bad",0]]},"parameters":{"height":3,"thickness":0.2}}"#,
    );
    fixture.write(
        "objects/wall-malformed-height/object.json",
        r#"{"id":"wall-malformed-height","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","placement":{"axis":[[0,0,0],[2,0,0]]},"parameters":{"height":"high","thickness":0.4}}"#,
    );
    fixture.write(
        "objects/slab-malformed-numbers/object.json",
        r#"{"id":"slab-malformed-numbers","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","parameters":{"thickness":"thin","size":[2,"deep"]}}"#,
    );
    fixture.write(
        "objects/asset-malformed-scale/object.json",
        r#"{"id":"asset-malformed-scale","recordSchemaVersion":1,"type":"genericObject","role":"block","layerRef":"layer-001","parameters":{"kind":"assetReference","assetRef":"missing-asset","scale":[2,"wide",4]}}"#,
    );
    fixture.write(
        "objects/primitive-incomplete-size/object.json",
        r#"{"id":"primitive-incomplete-size","recordSchemaVersion":1,"type":"genericObject","role":"block","layerRef":"layer-001","parameters":{"kind":"primitive","primitiveType":"box","size":[2,3]}}"#,
    );

    let snapshot = load_project(fixture.path()).unwrap();
    assert!(!validate_project(&snapshot).is_success());
    let outputs = derive_project_outputs(&snapshot);

    assert!(find_bounds(&outputs, "wall-zero-axis").is_none());
    assert_quantities(
        find_quantities(&outputs, "wall-zero-axis"),
        &[
            ("count", 1.0),
            ("grossSideArea", 0.0),
            ("height", 3.0),
            ("length", 0.0),
            ("thickness", 0.2),
            ("volume", 0.0),
        ],
    );

    assert!(find_bounds(&outputs, "wall-malformed-axis").is_none());
    assert_quantities(
        find_quantities(&outputs, "wall-malformed-axis"),
        &[("count", 1.0)],
    );

    assert!(find_bounds(&outputs, "wall-malformed-height").is_none());
    assert_quantities(
        find_quantities(&outputs, "wall-malformed-height"),
        &[("count", 1.0), ("length", 2.0)],
    );

    assert!(find_bounds(&outputs, "slab-malformed-numbers").is_none());
    assert_quantities(
        find_quantities(&outputs, "slab-malformed-numbers"),
        &[
            ("area", 1.0),
            ("areaGross", 1.0),
            ("areaNet", 1.0),
            ("count", 1.0),
            ("perimeter", 4.0),
        ],
    );

    assert_bounds(
        find_bounds(&outputs, "asset-malformed-scale").unwrap(),
        [0.0, 0.0, 0.0],
        [1.0, 1.0, 1.0],
    );
    assert_quantities(
        find_quantities(&outputs, "asset-malformed-scale"),
        &[("count", 1.0), ("volume", 1.0)],
    );

    assert!(find_bounds(&outputs, "primitive-incomplete-size").is_none());
    assert_quantities(
        find_quantities(&outputs, "primitive-incomplete-size"),
        &[("count", 1.0)],
    );
}

#[test]
fn hosted_openings_use_sill_height_before_falling_back_to_threshold_height() {
    let cases = [
        (
            "window-threshold-fallback",
            "window",
            r#""thresholdHeight":0.25"#,
            0.25,
            false,
        ),
        (
            "door-sill-fallback",
            "door",
            r#""sillHeight":0.5"#,
            0.5,
            false,
        ),
        (
            "door-both-offsets",
            "door",
            r#""sillHeight":1.25,"thresholdHeight":0.1"#,
            1.25,
            true,
        ),
    ];

    for (id, object_type, offsets, expected_z, validation_succeeds) in cases {
        let fixture = ProjectFixture::new();
        fixture.write(
            &format!("objects/{id}/object.json"),
            format!(
                r#"{{"id":"{id}","recordSchemaVersion":1,"type":"{object_type}","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":2,"width":1,"height":1}},{offsets}}}}}"#
            ),
        );

        let snapshot = load_project(fixture.path()).unwrap();
        assert_eq!(
            validate_project(&snapshot).is_success(),
            validation_succeeds,
            "validation keeps its type-specific required offset for {id}"
        );
        let outputs = derive_project_outputs(&snapshot);

        assert_bounds(
            find_bounds(&outputs, id).unwrap(),
            [1.5, -0.12, expected_z],
            [2.5, 0.12, expected_z + 1.0],
        );
        // The quantities of #349 come on top where the typed opening is readable (see
        // `opening_quantities.rs`); these are the ones from before.
        let legacy = ["count", "height", "hostCount", "openingArea", "width"];
        let quantities = find_quantities(&outputs, id);
        assert_eq!(
            quantities
                .quantities()
                .iter()
                .filter(|(name, _)| legacy.contains(&name.as_str()))
                .map(|(name, value)| (name.as_str(), *value))
                .collect::<Vec<_>>(),
            [
                ("count", 1.0),
                ("height", 1.0),
                ("hostCount", 1.0),
                ("openingArea", 1.0),
                ("width", 1.0),
            ]
        );
    }
}

#[test]
fn column_without_parameters_omits_bounds_but_retains_count_quantity() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/column-no-parameters/object.json",
        r#"{"id":"column-no-parameters","recordSchemaVersion":1,"type":"column","role":"block","layerRef":"layer-001"}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    assert!(find_bounds(&outputs, "column-no-parameters").is_none());
    let quantities = find_quantities(&outputs, "column-no-parameters");
    assert_eq!(quantities.object_type(), "column");
    assert_quantities(quantities, &[("count", 1.0)]);
    assert_metadata(
        quantities.metadata(),
        "column-no-parameters",
        DerivedOutputKind::QuantitySummary,
        "94a17a6076931d96",
    );
}

#[test]
fn column_missing_height_and_profile_uses_current_defaults() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/column-defaults/object.json",
        r#"{"id":"column-defaults","recordSchemaVersion":1,"type":"column","role":"block","layerRef":"layer-001","parameters":{}}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    assert_bounds(
        find_bounds(&outputs, "column-defaults").unwrap(),
        [-0.15, -0.15, 0.0],
        [0.15, 0.15, 3.0],
    );
    assert_quantities(
        find_quantities(&outputs, "column-defaults"),
        &[("count", 1.0), ("volume", 0.27)],
    );
    assert_output_metadata(&outputs, "column-defaults", "column", "054f18b62c9d7004");
}

#[test]
fn column_size_precedes_profile_size_and_ignores_extra_coordinates() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/column-size-precedence/object.json",
        r#"{"id":"column-size-precedence","recordSchemaVersion":1,"type":"column","role":"block","layerRef":"layer-001","parameters":{"height":4,"size":[2,4,99],"profileSize":[8,10]}}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    assert_bounds(
        find_bounds(&outputs, "column-size-precedence").unwrap(),
        [-1.0, -2.0, 0.0],
        [1.0, 2.0, 4.0],
    );
    assert_quantities(
        find_quantities(&outputs, "column-size-precedence"),
        &[("count", 1.0), ("volume", 32.0)],
    );
    assert_output_metadata(
        &outputs,
        "column-size-precedence",
        "column",
        "3d7b9def2c106caf",
    );
}

#[test]
fn column_insufficient_size_falls_back_to_profile_size_with_extra_coordinates() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/column-profile-fallback/object.json",
        r#"{"id":"column-profile-fallback","recordSchemaVersion":1,"type":"column","role":"block","layerRef":"layer-001","parameters":{"height":5,"size":[2],"profileSize":[6,8,10]}}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    assert_bounds(
        find_bounds(&outputs, "column-profile-fallback").unwrap(),
        [-3.0, -4.0, 0.0],
        [3.0, 4.0, 5.0],
    );
    assert_quantities(
        find_quantities(&outputs, "column-profile-fallback"),
        &[("count", 1.0), ("volume", 240.0)],
    );
    assert_output_metadata(
        &outputs,
        "column-profile-fallback",
        "column",
        "1b2642070765a8bc",
    );
}

#[test]
fn beam_without_parameters_or_axis_uses_current_defaults() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/beam-defaults/object.json",
        r#"{"id":"beam-defaults","recordSchemaVersion":1,"type":"beam","role":"block","layerRef":"layer-001"}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    assert_bounds(
        find_bounds(&outputs, "beam-defaults").unwrap(),
        [-0.15, -0.15, -0.15],
        [1.15, 0.15, 0.15],
    );
    assert_quantities(
        find_quantities(&outputs, "beam-defaults"),
        &[("count", 1.0), ("volume", 0.117)],
    );
    assert_output_metadata(&outputs, "beam-defaults", "beam", "4aeee5e871507560");
}

#[test]
fn beam_malformed_axes_use_the_current_default_axis() {
    let fixture = ProjectFixture::new();
    let cases = [
        (
            "beam-axis-not-array",
            r#""not-an-axis""#,
            "a4cbfda09ddb6257",
        ),
        ("beam-axis-one-endpoint", r#"[[5,6,7]]"#, "81d3ba627c474c61"),
        (
            "beam-axis-insufficient-coordinates",
            r#"[[5,6],[7,8,9]]"#,
            "f4de7de6239cd99d",
        ),
        (
            "beam-axis-extra-coordinates",
            r#"[[5,6,7,8],[9,10,11]]"#,
            "f1532fd16d11c375",
        ),
    ];
    for (id, axis, _) in cases {
        fixture.write(
            &format!("objects/{id}/object.json"),
            format!(
                r#"{{"id":"{id}","recordSchemaVersion":1,"type":"beam","role":"block","layerRef":"layer-001","placement":{{"axis":{axis}}},"parameters":{{"size":[2,4]}}}}"#
            ),
        );
    }

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    for (id, _, input_hash) in cases {
        assert_bounds(
            find_bounds(&outputs, id).unwrap(),
            [-1.0, -1.0, -2.0],
            [2.0, 1.0, 2.0],
        );
        assert_quantities(
            find_quantities(&outputs, id),
            &[("count", 1.0), ("volume", 24.0)],
        );
        assert_output_metadata(&outputs, id, "beam", input_hash);
    }
}

#[test]
fn beam_reversed_endpoints_keep_axis_extents_and_size_precedence() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/beam-reversed/object.json",
        r#"{"id":"beam-reversed","recordSchemaVersion":1,"type":"beam","role":"block","layerRef":"layer-001","placement":{"axis":[[4,6,8],[1,2,3]]},"parameters":{"size":[2,4],"profileSize":[8,10]}}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    assert_bounds(
        find_bounds(&outputs, "beam-reversed").unwrap(),
        [0.0, 1.0, 1.0],
        [5.0, 7.0, 10.0],
    );
    assert_quantities(
        find_quantities(&outputs, "beam-reversed"),
        &[("count", 1.0), ("volume", 270.0)],
    );
    assert_output_metadata(&outputs, "beam-reversed", "beam", "b804d63463d19514");
}

#[test]
fn beam_insufficient_size_falls_back_to_profile_size_with_extra_coordinates() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/beam-profile-fallback/object.json",
        r#"{"id":"beam-profile-fallback","recordSchemaVersion":1,"type":"beam","role":"block","layerRef":"layer-001","placement":{"axis":[[0,0,0],[2,0,0]]},"parameters":{"size":[2],"profileSize":[4,6,8]}}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    assert_bounds(
        find_bounds(&outputs, "beam-profile-fallback").unwrap(),
        [-2.0, -2.0, -3.0],
        [4.0, 2.0, 3.0],
    );
    assert_quantities(
        find_quantities(&outputs, "beam-profile-fallback"),
        &[("count", 1.0), ("volume", 144.0)],
    );
    assert_output_metadata(
        &outputs,
        "beam-profile-fallback",
        "beam",
        "80bcbdf617c17a0d",
    );
}

#[test]
fn view_selection_preserves_group_order_deduplicates_and_applies_exclusions_last() {
    let fixture = ProjectFixture::new();
    for (id, storey) in [
        ("dependency-only", "storey-upper"),
        ("duplicate-across-groups", "storey-ground"),
        ("excluded-from-all-groups", "storey-ground"),
        ("included-only", "storey-upper"),
        ("storey-only", "storey-ground"),
    ] {
        fixture.write(
            &format!("objects/{id}/object.json"),
            format!(
                r#"{{"id":"{id}","recordSchemaVersion":1,"type":"genericObject","role":"block","layerRef":"layer-001","references":{{"baseStorey":"{storey}"}}}}"#
            ),
        );
    }
    fixture.write(
        "views/view-selection/view.json",
        r#"{"id":"view-selection","recordSchemaVersion":1,"type":"view","viewType":"plan","dependencies":{"objectRefs":["dependency-only","duplicate-across-groups","excluded-from-all-groups","unresolved-excluded","dependency-only"],"storeyRefs":["storey-ground"]},"filters":{"includeObjectRefs":["included-only","duplicate-across-groups","excluded-from-all-groups","unresolved-included","included-only"],"excludeObjectRefs":["excluded-from-all-groups","unresolved-excluded"]},"display":{"style":"wireframe"}}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());
    let view = find_view(&outputs, "view-selection");

    assert_eq!(view.view_type(), "plan");
    assert_eq!(view.display_style(), Some("wireframe"));
    assert_eq!(
        view.object_references(),
        [
            "dependency-only",
            "duplicate-across-groups",
            "storey-only",
            "wall-001",
            "included-only",
            "unresolved-included",
        ]
    );
    assert_eq!(view.projected_object_count(), 6);
    assert_metadata(
        view.metadata(),
        "view-selection",
        DerivedOutputKind::GeneratedViewGeometry,
        "285956a0f9f3f760",
    );
}

#[test]
fn unresolved_view_references_count_as_projected_but_do_not_supply_hash_input() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "views/view-unresolved/view.json",
        r#"{"id":"view-unresolved","recordSchemaVersion":1,"type":"view","viewType":"section","dependencies":{"objectRefs":["object-not-loaded","object-not-loaded"]}}"#,
    );

    let unresolved_outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());
    let unresolved = find_view(&unresolved_outputs, "view-unresolved");
    assert_eq!(unresolved.object_references(), ["object-not-loaded"]);
    assert_eq!(unresolved.projected_object_count(), 1);
    assert_metadata(
        unresolved.metadata(),
        "view-unresolved",
        DerivedOutputKind::GeneratedViewGeometry,
        "fdf546ee12b19711",
    );

    fixture.write(
        "objects/object-not-loaded/object.json",
        r#"{"id":"object-not-loaded","recordSchemaVersion":1,"type":"genericObject","role":"block","layerRef":"layer-001"}"#,
    );
    let resolved_outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());
    let resolved = find_view(&resolved_outputs, "view-unresolved");
    assert_eq!(resolved.object_references(), unresolved.object_references());
    assert_eq!(
        resolved.projected_object_count(),
        unresolved.projected_object_count()
    );
    assert_metadata(
        resolved.metadata(),
        "view-unresolved",
        DerivedOutputKind::GeneratedViewGeometry,
        "f4ff19a372426d87",
    );
    assert_ne!(resolved.metadata(), unresolved.metadata());
}

#[test]
fn empty_view_scope_has_no_projected_objects() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "views/view-empty/view.json",
        r#"{"id":"view-empty","recordSchemaVersion":1,"type":"view","viewType":"elevation"}"#,
    );

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());
    let empty = find_view(&outputs, "view-empty");
    assert!(empty.object_references().is_empty());
    assert_eq!(empty.projected_object_count(), 0);
    assert_metadata(
        empty.metadata(),
        "view-empty",
        DerivedOutputKind::GeneratedViewGeometry,
        "077d609cda7b6e13",
    );
}

#[test]
fn selected_object_hashing_does_not_follow_host_references() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/selected-child/object.json",
        r#"{"id":"selected-child","recordSchemaVersion":1,"type":"genericObject","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"}}"#,
    );
    fixture.write(
        "views/view-child/view.json",
        r#"{"id":"view-child","recordSchemaVersion":1,"type":"view","viewType":"3d","dependencies":{"objectRefs":["selected-child"]}}"#,
    );

    let before = derive_project_outputs(&load_project(fixture.path()).unwrap());
    let child_hash = find_view(&before, "view-child")
        .metadata()
        .input_hash()
        .to_string();

    fixture.write(
        "objects/wall-001/object.json",
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","name":"Changed host that is not a direct View input"}"#,
    );
    let after = derive_project_outputs(&load_project(fixture.path()).unwrap());
    assert_eq!(
        find_view(&after, "view-child").metadata().input_hash(),
        child_hash,
        "a selected object's host is not a transitive View hash input"
    );
}

fn find_bounds<'outputs>(
    outputs: &'outputs DerivedProjectOutputs,
    entity_id: &str,
) -> Option<&'outputs ObjectBoundingGeometry> {
    outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == entity_id)
}

fn find_quantities<'outputs>(
    outputs: &'outputs DerivedProjectOutputs,
    entity_id: &str,
) -> &'outputs QuantitySummary {
    outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == entity_id)
        .expect("quantity summary should exist")
}

fn find_view<'outputs>(
    outputs: &'outputs DerivedProjectOutputs,
    entity_id: &str,
) -> &'outputs GeneratedViewGeometry {
    outputs
        .generated_view_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == entity_id)
        .expect("generated View geometry should exist")
}

fn assert_bounds(geometry: &ObjectBoundingGeometry, min: [f64; 3], max: [f64; 3]) {
    assert_eq!(geometry.bounding_box().min(), &min);
    assert_eq!(geometry.bounding_box().max(), &max);
}

fn assert_quantities(summary: &QuantitySummary, expected: &[(&str, f64)]) {
    assert_eq!(
        summary
            .quantities()
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
            .collect::<Vec<_>>(),
        expected
    );
}

fn assert_output_metadata(
    outputs: &DerivedProjectOutputs,
    entity_id: &str,
    object_type: &str,
    input_hash: &str,
) {
    let bounds = find_bounds(outputs, entity_id).expect("bounds should exist");
    let quantities = find_quantities(outputs, entity_id);
    assert_eq!(bounds.object_type(), object_type);
    assert_eq!(quantities.object_type(), object_type);
    assert_metadata(
        bounds.metadata(),
        entity_id,
        DerivedOutputKind::ObjectBoundingGeometry,
        input_hash,
    );
    assert_metadata(
        quantities.metadata(),
        entity_id,
        DerivedOutputKind::QuantitySummary,
        input_hash,
    );
    assert_eq!(
        bounds.metadata().input_hash(),
        quantities.metadata().input_hash(),
        "bounds and quantities currently hash the same object input"
    );
}

fn assert_metadata(
    metadata: &DerivedOutputMetadata,
    entity_id: &str,
    output_kind: DerivedOutputKind,
    input_hash: &str,
) {
    let cache_label = match output_kind {
        DerivedOutputKind::ObjectBoundingGeometry => "object-bounds",
        DerivedOutputKind::GeneratedViewGeometry => "generated-view-geometry",
        DerivedOutputKind::QuantitySummary => "quantity-summary",
        DerivedOutputKind::WallParameters => "wall-parameters",
        DerivedOutputKind::SlabParameters => "slab-parameters",
        DerivedOutputKind::OpeningParameters => "opening-parameters",
    };
    assert_eq!(metadata.project_entity_id(), entity_id);
    assert_eq!(metadata.output_kind(), output_kind);
    assert_eq!(
        metadata.generator_version(),
        "project-kernel-derived-outputs-v4"
    );
    assert_eq!(metadata.input_hash(), input_hash);
    assert_eq!(
        metadata.cache_key(),
        format!(
            "{entity_id}:{}:project-kernel-derived-outputs-v4:{}",
            cache_label, input_hash
        )
    );
}

fn cache_key_for_bounds<'outputs>(
    outputs: &'outputs project_kernel::DerivedProjectOutputs,
    entity_id: &str,
) -> &'outputs str {
    outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == entity_id)
        .expect("bounds should exist")
        .metadata()
        .cache_key()
}

fn cache_key_for_quantities<'outputs>(
    outputs: &'outputs project_kernel::DerivedProjectOutputs,
    entity_id: &str,
) -> &'outputs str {
    outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == entity_id)
        .expect("quantity summary should exist")
        .metadata()
        .cache_key()
}

fn cache_key_for_view<'outputs>(
    outputs: &'outputs project_kernel::DerivedProjectOutputs,
    entity_id: &str,
) -> &'outputs str {
    outputs
        .generated_view_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == entity_id)
        .expect("view geometry should exist")
        .metadata()
        .cache_key()
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn hosted_opening_fixture(host_axis_end: [u8; 3]) -> ProjectFixture {
    let fixture = ProjectFixture::new();
    let [x, y, z] = host_axis_end;
    fixture.write(
        "objects/wall-001/object.json",
        format!(
            r#"{{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[0,0,0],[{x},{y},{z}]]}},"parameters":{{"height":2.8,"thickness":0.24,"referenceSide":"center"}}}}"#
        ),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1.2},"sillHeight":0.9}}"#,
    );
    fixture
}

fn copy_fixture_to_temp(name: &str) -> PathBuf {
    let source = fixture_path(name);
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after unix epoch")
        .as_nanos();
    let destination = std::env::temp_dir().join(format!("cad-agent-{name}-{unique}"));
    copy_dir_all(&source, &destination);
    destination
}

fn copy_dir_all(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).expect("destination directory should be created");

    for entry in fs::read_dir(source).expect("source directory should read") {
        let entry = entry.expect("source entry should read");
        let file_type = entry.file_type().expect("source entry type should read");
        let destination_path = destination.join(entry.file_name());

        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &destination_path);
        } else {
            fs::copy(entry.path(), destination_path).expect("fixture file should copy");
        }
    }
}

#[test]
fn quantities_of_a_wall_follow_the_thickness_of_its_assembly() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture.write(
        "objects/wall-001/object.json",
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0,0,0],[4,0,0]]},"parameters":{"height":2.8,"assemblyRef":"assembly-001"}}"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let thickness = derive_wall_parameters(&snapshot)[0].thickness();

    let outputs = derive_project_outputs(&snapshot);
    let quantities = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "wall-001")
        .expect("wall quantities should be derived");

    assert!(thickness > 0.0);
    assert_eq!(quantities.quantity("length"), Some(4.0));
    assert_eq!(quantities.quantity("height"), Some(2.8));
    assert_eq!(quantities.quantity("grossSideArea"), Some(11.2));
    assert_eq!(quantities.quantity("thickness"), Some(thickness));
    assert_eq!(
        quantities.quantity("volume"),
        Some((4.0 * 2.8 * thickness * 1_000_000.0).round() / 1_000_000.0)
    );
}
