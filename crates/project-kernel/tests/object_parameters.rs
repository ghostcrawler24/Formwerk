//! The parameter list of the wall's Main Node and „Einstellungen ändern“
//! (`ChangeObjectParameters`): the kernel describes the parameters of a wall as data, reads
//! their values from a wall's record and sets only the named ones, at Seam A (ADR 0001).

use project_kernel::{
    CadAttributeKind, ChangeStatus, ParameterBound, ParameterCondition, ParameterGroup,
    ParameterKind, ParameterOption, ParameterSetting, ParameterValue, ProjectChange,
    ProjectKernelError, applicable_settings, apply_change, load_project, object_parameters,
    parameter_list, preset_parameter_list, surfaces_by_side, tool_standard_values,
    validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// `wall-001` with the Reference Side `left` and fields the kernel does not know, in and
/// beside its parameters, in the compact layout of a record written by hand.
const LEFT_WALL: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Left Wall",
  "comment": "drawn by hand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 0.0, 0.0],
      [4.0, 0.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "finish": "plaster",
    "referenceSide": "left"
  }
}
"#;

/// The setting of `key` to `value`.
fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn number(value: f64) -> ParameterValue {
    ParameterValue::Number(value)
}

fn text(value: &str) -> ParameterValue {
    ParameterValue::Text(value.to_string())
}

/// „Einstellungen ändern“ of the walls `ids` with `settings`.
fn change(ids: &[&str], settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        settings,
    }
}

/// The empty project with the CAD Attributes of `valid-thickness-rules` (Layer `layer-001`,
/// Building Materials `material-concrete` and `material-white-plaster`, Assemblies
/// `assembly-exterior-wall` with 0.23 m and `assembly-floor-slab`).
fn project_with_cad_attributes() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for (path, text) in [
        (
            "cad/assemblies.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/assemblies.json"),
        ),
        (
            "cad/building-materials.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/building-materials.json"),
        ),
        (
            "cad/hatch-patterns.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/hatch-patterns.json"),
        ),
        (
            "cad/pen-sets.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/pen-sets.json"),
        ),
        (
            "cad/surfaces.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/surfaces.json"),
        ),
    ] {
        fixture.write(path, text);
    }
    fixture
}

fn assert_accepted(outcome: &project_kernel::ChangeOutcome) {
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

#[test]
fn the_parameter_list_of_the_wall_names_key_group_kind_bounds_and_condition() {
    let list = parameter_list("wall").expect("the wall has a parameter list");

    let keys = list
        .iter()
        .map(|parameter| (parameter.key.as_str(), parameter.group))
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            ("height", ParameterGroup::Geometry),
            ("referenceSide", ParameterGroup::Geometry),
            ("referenceLayerBoundary", ParameterGroup::Geometry),
            ("referenceOffset", ParameterGroup::Geometry),
            ("arcAngle", ParameterGroup::Geometry),
            ("inclination", ParameterGroup::Geometry),
            ("baseStorey", ParameterGroup::Storeys),
            ("baseOffset", ParameterGroup::Storeys),
            ("topStorey", ParameterGroup::Storeys),
            ("topOffset", ParameterGroup::Storeys),
            ("structure", ParameterGroup::Structure),
            ("thickness", ParameterGroup::Structure),
            ("materialRef", ParameterGroup::Structure),
            ("assemblyRef", ParameterGroup::Structure),
            ("layerRef", ParameterGroup::Display),
            ("hatchOrientation", ParameterGroup::Display),
            ("cutContourPen", ParameterGroup::Display),
            ("cutContourLineTypeRef", ParameterGroup::Display),
            ("boundaryPen", ParameterGroup::Display),
            ("boundaryLineTypeRef", ParameterGroup::Display),
            ("surface", ParameterGroup::Surfaces),
            ("separateSides", ParameterGroup::Surfaces),
            ("sideSurfaces.left", ParameterGroup::Surfaces),
            ("sideSurfaces.right", ParameterGroup::Surfaces),
            ("sideSurfaces.start", ParameterGroup::Surfaces),
            ("sideSurfaces.end", ParameterGroup::Surfaces),
            ("sideSurfaces.top", ParameterGroup::Surfaces),
            ("sideSurfaces.bottom", ParameterGroup::Surfaces),
            ("renovationStatus", ParameterGroup::General),
            ("description", ParameterGroup::General),
        ]
    );
    let parameter = |key: &str| list.iter().find(|parameter| parameter.key == key).unwrap();

    let height = parameter("height");
    assert_eq!(height.label, "Höhe");
    assert_eq!(height.kind, ParameterKind::Length);
    assert_eq!(
        height.min,
        Some(ParameterBound {
            value: 0.0,
            inclusive: false
        })
    );
    assert_eq!((height.max, height.optional), (None, false));
    assert_eq!(
        height.condition,
        Some(ParameterCondition {
            key: "topStorey".to_string(),
            values: vec![None],
            negated: false,
        }),
        "only without Top Storey"
    );

    assert_eq!(
        parameter("referenceSide").kind,
        ParameterKind::Choice(vec![
            ParameterOption::new("left", "Links"),
            ParameterOption::new("center", "Mitte"),
            ParameterOption::new("right", "Rechts"),
            ParameterOption::new("layer", "Schicht"),
            ParameterOption::new("free", "Frei"),
        ])
    );
    let only_with_side = |value: &str| {
        Some(ParameterCondition {
            key: "referenceSide".to_string(),
            values: vec![Some(text(value))],
            negated: false,
        })
    };
    let boundary = parameter("referenceLayerBoundary");
    assert_eq!(
        (&boundary.kind, boundary.min, &boundary.condition),
        (
            &ParameterKind::Integer,
            Some(ParameterBound {
                value: 1.0,
                inclusive: true
            }),
            &only_with_side("layer")
        )
    );
    let offset = parameter("referenceOffset");
    assert_eq!(
        (&offset.kind, offset.min, &offset.condition),
        (
            &ParameterKind::Length,
            Some(ParameterBound {
                value: 0.0,
                inclusive: true
            }),
            &only_with_side("free")
        )
    );
    assert_eq!(
        parameter("structure").kind,
        ParameterKind::Choice(vec![
            ParameterOption::new("thickness", "Dicke"),
            ParameterOption::new("assembly", "Aufbau"),
        ])
    );

    let thickness = parameter("thickness");
    assert_eq!(thickness.kind, ParameterKind::Length);
    assert_eq!(thickness.min, height.min);
    let only_with = |value: &str| {
        Some(ParameterCondition {
            key: "structure".to_string(),
            values: vec![Some(text(value))],
            negated: false,
        })
    };
    assert_eq!(thickness.condition, only_with("thickness"));

    let material = parameter("materialRef");
    assert_eq!(
        material.kind,
        ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial)
    );
    assert!(
        material.optional,
        "a wall with thickness needs no Building Material"
    );
    assert_eq!(material.condition, only_with("thickness"));

    let assembly = parameter("assemblyRef");
    assert_eq!(
        assembly.kind,
        ParameterKind::CadAttribute(CadAttributeKind::Assembly)
    );
    assert_eq!(assembly.condition, only_with("assembly"));

    let layer = parameter("layerRef");
    assert_eq!(
        layer.kind,
        ParameterKind::CadAttribute(CadAttributeKind::Layer)
    );
    assert!(!layer.optional);

    assert_eq!(parameter_list("chair"), None, "no tool has that name");
}

#[test]
fn the_values_of_a_wall_come_from_its_record() {
    let fixture = project_with_cad_attributes();
    fixture.write(WALL_001, LEFT_WALL);
    fixture.write(
        "objects/wall-002/object.json",
        include_str!(
            "../../../fixtures/valid-thickness-rules/objects/wall-assembly-001/object.json"
        )
        .replace("wall-assembly-001", "wall-002"),
    );
    let snapshot = load_project(fixture.path()).unwrap();

    let values = |id: &str| {
        object_parameters(&snapshot, id)
            .unwrap()
            .into_iter()
            .map(|setting| (setting.key, setting.value))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        values("wall-001"),
        [
            ("height".to_string(), Some(number(2.8))),
            ("referenceSide".to_string(), Some(text("left"))),
            ("referenceLayerBoundary".to_string(), None),
            ("referenceOffset".to_string(), None),
            ("arcAngle".to_string(), Some(number(0.0))),
            ("inclination".to_string(), Some(number(0.0))),
            ("baseStorey".to_string(), Some(text("storey-ground"))),
            ("baseOffset".to_string(), Some(number(0.0))),
            ("topStorey".to_string(), None),
            ("topOffset".to_string(), None),
            ("structure".to_string(), Some(text("thickness"))),
            ("thickness".to_string(), Some(number(0.24))),
            ("materialRef".to_string(), None),
            ("assemblyRef".to_string(), None),
            ("layerRef".to_string(), Some(text("layer-001"))),
            ("hatchOrientation".to_string(), Some(text("global"))),
            ("cutContourPen".to_string(), Some(number(1.0))),
            ("cutContourLineTypeRef".to_string(), None),
            ("boundaryPen".to_string(), None),
            ("boundaryLineTypeRef".to_string(), None),
            ("surface".to_string(), None),
            (
                "separateSides".to_string(),
                Some(ParameterValue::Switch(false))
            ),
            ("sideSurfaces.left".to_string(), None),
            ("sideSurfaces.right".to_string(), None),
            ("sideSurfaces.start".to_string(), None),
            ("sideSurfaces.end".to_string(), None),
            ("sideSurfaces.top".to_string(), None),
            ("sideSurfaces.bottom".to_string(), None),
            ("renovationStatus".to_string(), Some(text("new"))),
            ("description".to_string(), None),
        ]
    );
    let wall_002 = values("wall-002");
    assert_eq!(
        wall_002[10],
        ("structure".to_string(), Some(text("assembly")))
    );
    assert_eq!(wall_002[11], ("thickness".to_string(), None));
    assert_eq!(
        wall_002[13],
        (
            "assemblyRef".to_string(),
            Some(text("assembly-exterior-wall"))
        )
    );
    assert!(matches!(
        object_parameters(&snapshot, "wall-009"),
        Err(ProjectKernelError::InvalidChange { .. })
    ));
}

#[test]
fn only_the_named_parameters_change_and_unknown_fields_and_their_order_stay() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, LEFT_WALL);

    let outcome = apply_change(
        fixture.path(),
        &change(
            &["wall-001"],
            vec![set("thickness", number(0.365)), set("height", number(3.0))],
        ),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        read(&fixture, WALL_001),
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Left Wall",
  "comment": "drawn by hand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        4.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 3.0,
    "thickness": 0.365,
    "finish": "plaster",
    "referenceSide": "left"
  }
}
"#,
        "the axis, the reference line, stays"
    );
    let changed = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(changed, [WALL_001], "no ID is given out");
}

#[test]
fn a_new_reference_side_keeps_the_body_where_it_is() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, LEFT_WALL);

    let outcome = apply_change(
        fixture.path(),
        &change(&["wall-001"], vec![set("referenceSide", text("center"))]),
    )
    .unwrap();

    assert_accepted(&outcome);
    // `left` along +x: the body lies to the right of the axis, from y = -0.24 to 0. With
    // `center` the axis runs through its middle.
    let json: serde_json::Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
    assert_eq!(
        json["placement"]["axis"],
        serde_json::json!([[0.0, -0.12, 0.0], [4.0, -0.12, 0.0]])
    );
    assert_eq!(json["parameters"]["referenceSide"], "center");
    assert_eq!(json["parameters"]["finish"], "plaster");
}

#[test]
fn a_reference_line_on_a_layer_boundary_or_free_keeps_the_body_and_the_other_field_goes() {
    let fixture = project_with_cad_attributes();
    // An exterior wall of 0.015 + 0.2 + 0.015 along +x with its axis in the middle, so its
    // left face lies at y = 0.115.
    fixture.write(
        WALL_001,
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]]},"parameters":{"height":2.8,"assemblyRef":"assembly-exterior-wall"}}"#,
    );
    let wall = |fixture: &ProjectFixture| -> serde_json::Value {
        serde_json::from_str(&read(fixture, WALL_001)).unwrap()
    };

    // On the boundary between plaster and concrete, 0.015 from the left face.
    assert_accepted(
        &apply_change(
            fixture.path(),
            &change(
                &["wall-001"],
                vec![
                    set("referenceSide", text("layer")),
                    set("referenceLayerBoundary", number(1.0)),
                ],
            ),
        )
        .unwrap(),
    );
    let json = wall(&fixture);
    assert_eq!(
        json["placement"]["axis"],
        serde_json::json!([[0.0, 0.1, 0.0], [4.0, 0.1, 0.0]])
    );
    assert_eq!(json["parameters"]["referenceSide"], "layer");
    assert_eq!(json["parameters"]["referenceLayerBoundary"], 1);

    // Free, 0.065 from the left face; the boundary goes.
    assert_accepted(
        &apply_change(
            fixture.path(),
            &change(
                &["wall-001"],
                vec![
                    set("referenceSide", text("free")),
                    set("referenceOffset", number(0.065)),
                ],
            ),
        )
        .unwrap(),
    );
    let json = wall(&fixture);
    assert_eq!(
        json["placement"]["axis"],
        serde_json::json!([[0.0, 0.05, 0.0], [4.0, 0.05, 0.0]])
    );
    assert_eq!(json["parameters"]["referenceOffset"], 0.065);
    assert_eq!(json["parameters"].get("referenceLayerBoundary"), None);

    // Only the offset changes: the reference line moves within the body.
    assert_accepted(
        &apply_change(
            fixture.path(),
            &change(&["wall-001"], vec![set("referenceOffset", number(0.115))]),
        )
        .unwrap(),
    );
    assert_eq!(
        wall(&fixture)["placement"]["axis"],
        serde_json::json!([[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]])
    );

    // Back to the right face at y = 0.115 − 0.23; the offset goes.
    assert_accepted(
        &apply_change(
            fixture.path(),
            &change(&["wall-001"], vec![set("referenceSide", text("right"))]),
        )
        .unwrap(),
    );
    let json = wall(&fixture);
    assert_eq!(
        json["placement"]["axis"],
        serde_json::json!([[0.0, -0.115, 0.0], [4.0, -0.115, 0.0]])
    );
    assert_eq!(json["parameters"].get("referenceOffset"), None);
}

#[test]
fn a_layer_boundary_outside_the_wall_is_blocked_and_one_without_value_is_invalid() {
    let fixture = project_with_cad_attributes();
    fixture.write(
        WALL_001,
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]]},"parameters":{"height":2.8,"assemblyRef":"assembly-exterior-wall"}}"#,
    );
    let before = read(&fixture, WALL_001);

    let outcome = apply_change(
        fixture.path(),
        &change(
            &["wall-001"],
            vec![
                set("referenceSide", text("layer")),
                set("referenceLayerBoundary", number(3.0)),
            ],
        ),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(read(&fixture, WALL_001), before);

    let error = apply_change(
        fixture.path(),
        &change(&["wall-001"], vec![set("referenceSide", text("layer"))]),
    )
    .unwrap_err();
    assert!(
        matches!(
            error,
            project_kernel::ProjectKernelError::InvalidChange { .. }
        ),
        "{error:?}"
    );
}

#[test]
fn an_assembly_replaces_thickness_and_building_material_and_back() {
    let fixture = project_with_cad_attributes();
    fixture.write(
        WALL_001,
        LEFT_WALL.replace(
            r#""thickness": 0.24,"#,
            r#""thickness": 0.24,
    "materialRef": "material-concrete","#,
        ),
    );

    let outcome = apply_change(
        fixture.path(),
        &change(
            &["wall-001"],
            vec![
                set("structure", text("assembly")),
                set("assemblyRef", text("assembly-exterior-wall")),
            ],
        ),
    )
    .unwrap();

    assert_accepted(&outcome);
    let json: serde_json::Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
    assert_eq!(
        json["parameters"],
        serde_json::json!({
            "height": 2.8,
            "finish": "plaster",
            "referenceSide": "left",
            "assemblyRef": "assembly-exterior-wall"
        })
    );
    let keys = json["parameters"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(keys, ["height", "finish", "referenceSide", "assemblyRef"]);

    let back = apply_change(
        fixture.path(),
        &change(
            &["wall-001"],
            vec![
                set("structure", text("thickness")),
                set("thickness", number(0.3)),
                set("materialRef", text("material-white-plaster")),
            ],
        ),
    )
    .unwrap();

    assert_accepted(&back);
    let json: serde_json::Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
    assert_eq!(
        json["parameters"],
        serde_json::json!({
            "height": 2.8,
            "finish": "plaster",
            "referenceSide": "left",
            "thickness": 0.3,
            "materialRef": "material-white-plaster"
        })
    );

    let without_material = apply_change(
        fixture.path(),
        &change(
            &["wall-001"],
            vec![ParameterSetting {
                key: "materialRef".to_string(),
                value: None,
            }],
        ),
    )
    .unwrap();

    assert_accepted(&without_material);
    let json: serde_json::Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
    assert_eq!(json["parameters"].get("materialRef"), None);
}

#[test]
fn several_walls_change_in_one_change_and_rueckgaengig_restores_them_byte_for_byte() {
    let fixture = project_with_cad_attributes();
    fixture.write(WALL_001, LEFT_WALL);
    fixture.write(
        "objects/wall-002/object.json",
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json")
            .replace("wall-001", "wall-002"),
    );
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &change(&["wall-001", "wall-002"], vec![set("height", number(3.1))]),
    )
    .unwrap();

    assert_accepted(&outcome);
    for path in [WALL_001, "objects/wall-002/object.json"] {
        let json: serde_json::Value = serde_json::from_str(&read(&fixture, path)).unwrap();
        assert_eq!(json["parameters"]["height"], 3.1, "{path}");
    }

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_accepted(&undone);
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn a_value_the_project_may_not_have_is_blocked_and_writes_nothing() {
    for (setting, error) in [
        (
            set("thickness", number(0.0)),
            "wall wall-001 parameters.thickness must be greater than zero",
        ),
        (
            set("height", number(-1.0)),
            "wall wall-001 parameters.height must be greater than zero",
        ),
        (set("layerRef", text("layer-009")), "layer-009"),
    ] {
        let fixture = ProjectFixture::new();
        let files_before = fixture.files();

        let outcome = apply_change(
            fixture.path(),
            &change(&["wall-001"], vec![setting.clone()]),
        )
        .unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Blocked, "{setting:?}");
        assert!(
            outcome
                .report()
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.message().contains(error)),
            "{setting:?}: {:?}",
            outcome.report()
        );
        assert!(outcome.undo().is_none());
        assert_eq!(fixture.files(), files_before, "{setting:?}");
    }
}

#[test]
fn hosted_openings_stay_when_their_wall_gets_new_settings() {
    let fixture = ProjectFixture::new();
    for path in [
        "objects/wall-001/object.json",
        "objects/wall-001/window-001.json",
        "objects/wall-001/door-001.json",
    ] {
        fixture.write(
            path,
            std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../fixtures/valid-wall-hosted-opening")
                    .join(path),
            )
            .unwrap(),
        );
    }
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &change(&["wall-001"], vec![set("thickness", number(0.3))]),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
    let unchanged = |files: Vec<(String, String)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != WALL_001)
            .collect::<Vec<_>>()
    };
    assert_eq!(unchanged(fixture.files()), unchanged(files_before));
}

#[test]
fn what_the_parameter_list_does_not_allow_is_an_invalid_change() {
    let fixture = project_with_cad_attributes();
    fixture.write(WALL_001, LEFT_WALL);
    fixture.write(
        "objects/slab-direct-001/object.json",
        include_str!("../../../fixtures/valid-thickness-rules/objects/slab-direct-001/object.json"),
    );
    fixture.write(
        "objects/wall-002/object.json",
        include_str!(
            "../../../fixtures/valid-thickness-rules/objects/wall-assembly-001/object.json"
        )
        .replace("wall-assembly-001", "wall-002"),
    );
    let files_before = fixture.files();

    for (ids, settings, reason) in [
        (
            vec![],
            vec![set("height", number(3.0))],
            "changing the settings needs at least one component",
        ),
        (
            vec!["wall-009"],
            vec![set("height", number(3.0))],
            "wall-009 is no 3D Object of the project",
        ),
        (
            vec!["slab-direct-001"],
            vec![set("height", number(3.0))],
            "height is no parameter of a slab",
        ),
        (
            vec!["wall-001"],
            vec![set("colour", text("red"))],
            "colour is no parameter of a wall",
        ),
        (
            vec!["wall-001"],
            vec![set("height", text("high"))],
            "height takes a number",
        ),
        (
            vec!["wall-001"],
            vec![set("referenceSide", text("outside"))],
            "referenceSide takes one of left, center, right, layer, free",
        ),
        (
            vec!["wall-001"],
            vec![ParameterSetting {
                key: "layerRef".to_string(),
                value: None,
            }],
            "layerRef cannot be empty",
        ),
        (
            vec!["wall-002"],
            vec![set("materialRef", text("material-concrete"))],
            "materialRef does not apply to wall-002 with structure assembly",
        ),
    ] {
        let error = apply_change(fixture.path(), &change(&ids, settings)).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{reason}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{reason}");
    }
}

#[test]
fn the_standard_values_of_the_wall_tool_are_those_of_the_kernel_on_the_layer_wand() {
    let fixture = project_with_cad_attributes();
    let snapshot = load_project(fixture.path()).unwrap();

    let values = tool_standard_values(&snapshot, "wall").expect("the wall has a parameter list");

    let keys = preset_parameter_list("wall")
        .unwrap()
        .into_iter()
        .map(|parameter| parameter.key)
        .collect::<Vec<_>>();
    assert_eq!(
        values
            .iter()
            .map(|setting| setting.key.clone())
            .collect::<Vec<_>>(),
        keys,
        "one value per parameter of the presets, in the order of the list"
    );
    assert!(
        !keys.iter().any(|key| key == "description"),
        "the description belongs to one wall, not to the tool"
    );
    let value = |key: &str| {
        values
            .iter()
            .find(|setting| setting.key == key)
            .and_then(|setting| setting.value.clone())
    };
    assert_eq!(value("height"), Some(number(2.8)));
    assert_eq!(value("thickness"), Some(number(0.24)));
    assert_eq!(value("structure"), Some(text("thickness")));
    assert_eq!(value("referenceSide"), Some(text("center")));
    assert_eq!(value("arcAngle"), Some(number(0.0)));
    assert_eq!(value("inclination"), Some(number(0.0)));
    assert_eq!(value("baseOffset"), Some(number(0.0)));
    assert_eq!(value("layerRef"), Some(text("layer-001")));
    assert_eq!(value("assemblyRef"), None);
    assert_eq!(value("topStorey"), None);
    assert_eq!(
        value("separateSides"),
        Some(ParameterValue::Switch(false)),
        "all sides alike (#196)"
    );
    assert_eq!(tool_standard_values(&snapshot, "roof"), None);
}

/// `cad/line-types.json` with a dashed Line Type before a solid one.
const LINE_TYPES: &str = r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "linetype-dashed", "name": "Gestrichelt", "kind": "dashed", "dashes": [{ "dash": 3.0, "gap": 1.5 }], "scale": "paper" },
    { "id": "linetype-solid", "name": "Durchgezogen", "kind": "solid", "scale": "paper" }
  ]
}
"#;

fn standard_value(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    tool_standard_values(&snapshot, "wall")
        .expect("the wall has a parameter list")
        .into_iter()
        .find(|setting| setting.key == key)
        .and_then(|setting| setting.value)
}

#[test]
fn the_standard_wall_has_the_first_wall_material_pen_1_and_the_first_solid_line_type() {
    let fixture = project_with_cad_attributes();
    fixture.write("cad/line-types.json", LINE_TYPES);

    assert_eq!(
        standard_value(&fixture, "materialRef"),
        Some(text("material-concrete"))
    );
    assert_eq!(standard_value(&fixture, "cutContourPen"), Some(number(1.0)));
    assert_eq!(
        standard_value(&fixture, "cutContourLineTypeRef"),
        Some(text("linetype-solid"))
    );
}

#[test]
fn the_standard_wall_skips_a_material_not_for_walls_and_stays_empty_without_material_or_line_type()
{
    let fixture = project_with_cad_attributes();
    let materials =
        include_str!("../../../fixtures/valid-thickness-rules/cad/building-materials.json")
            .replacen(
                "\"priority\": 900",
                "\"priority\": 900, \"useWith\": [\"slab\"]",
                1,
            );
    fixture.write("cad/building-materials.json", &materials);

    assert_eq!(
        standard_value(&fixture, "materialRef"),
        Some(text("material-white-plaster")),
        "the first material that may be used with walls"
    );
    assert_eq!(standard_value(&fixture, "cutContourLineTypeRef"), None);
    assert_eq!(standard_value(&fixture, "cutContourPen"), Some(number(1.0)));

    let bare = ProjectFixture::empty_project();
    assert_eq!(standard_value(&bare, "materialRef"), None);
    assert_eq!(standard_value(&bare, "cutContourLineTypeRef"), None);
}

#[test]
fn applicable_settings_leave_out_what_does_not_apply_with_the_others_and_empty_values_that_cannot_be_empty()
 {
    let settings = vec![
        set("structure", text("assembly")),
        set("assemblyRef", text("assembly-exterior-wall")),
        // Beside an Assembly a thickness does not apply.
        set("thickness", number(0.3)),
        // A height cannot be empty.
        ParameterSetting {
            key: "height".to_string(),
            value: None,
        },
        // The boundary applies only with `layer`.
        set("referenceSide", text("center")),
        set("referenceLayerBoundary", number(1.0)),
        // Unknown: the kernel decides when the wall is made.
        set("colour", text("red")),
    ];

    let kept = applicable_settings("wall", &settings)
        .into_iter()
        .map(|setting| setting.key)
        .collect::<Vec<_>>();

    assert_eq!(
        kept,
        ["structure", "assemblyRef", "referenceSide", "colour"]
    );
}

#[test]
fn a_surface_of_all_sides_goes_to_the_sides_without_one_of_their_own() {
    for (tool, sides) in [
        (
            "wall",
            ["left", "right", "start", "end", "top", "bottom"].as_slice(),
        ),
        ("slab", ["top", "bottom", "edge"].as_slice()),
    ] {
        let settings = |surface: Option<&str>, separate: bool, others: Option<&str>| {
            let mut settings = vec![
                ParameterSetting {
                    key: "surface".to_string(),
                    value: surface.map(text),
                },
                set("separateSides", ParameterValue::Switch(separate)),
            ];
            settings.extend(sides.iter().map(|side| ParameterSetting {
                key: format!("sideSurfaces.{side}"),
                value: if *side == "top" && separate {
                    Some(text("surface-wood"))
                } else {
                    others.map(text)
                },
            }));
            settings
        };

        assert_eq!(
            surfaces_by_side(tool, &settings(Some("surface-plaster"), true, None)),
            settings(None, true, Some("surface-plaster")),
            "{tool}"
        );
        // Only one of both stays as it is.
        for unchanged in [
            settings(Some("surface-plaster"), false, None),
            settings(None, true, None),
        ] {
            assert_eq!(surfaces_by_side(tool, &unchanged), unchanged, "{tool}");
        }
    }
}

#[test]
fn a_wall_lower_than_its_door_goes_through_and_the_door_reaches_beyond_it() {
    let fixture = ProjectFixture::new();
    for path in [
        "objects/wall-001/object.json",
        "objects/wall-001/door-001.json",
    ] {
        fixture.write(
            path,
            std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../fixtures/valid-wall-hosted-opening")
                    .join(path),
            )
            .unwrap(),
        );
    }

    // The door is 2.1 m high.
    let outcome = apply_change(
        fixture.path(),
        &change(&["wall-001"], vec![set("height", number(2.0))]),
    )
    .unwrap();

    // Reaching beyond the wall is allowed (ADR 0018).
    assert_eq!(
        outcome.status(),
        project_kernel::ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let errors = outcome
        .report()
        .diagnostics_of(project_kernel::ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(errors, Vec::<String>::new());
}
