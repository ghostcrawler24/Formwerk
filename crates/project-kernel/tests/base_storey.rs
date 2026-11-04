//! Bezugsgeschoss von Wand und Decke (#324) at Seam A (ADR 0001): `references.baseStorey` is a
//! field of the parameter list of both, not of the Werkzeug-Voreinstellungen; a new one
//! moves the component along as „Auf Geschoss verschieben“ does — the offset stays, a Top
//! Storey goes up or down by as many Storeys — and a Top Storey that would lie below the
//! Base Storey is an invalid change.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewSlab, OutlinePoint, ParameterDefinition, ParameterKind,
    ParameterSetting, ParameterValue, ProjectChange, ProjectKernelError, apply_change,
    derive_slab_parameters, derive_wall_parameters, load_project, object_parameters,
    parameter_list, preset_parameter_list, tool_standard_values,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// Ground Storey at 0 m, Upper Storey at 3 m, Roof Storey at 6 m.
const THREE_STOREYS: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    { "id": "storey-ground", "name": "Ground Storey", "elevation": 0.0, "height": 3.0 },
    { "id": "storey-upper", "name": "Upper Storey", "elevation": 3.0, "height": 3.0 },
    { "id": "storey-roof", "name": "Roof Storey", "elevation": 6.0, "height": 3.0 }
  ]
}
"#;

/// The empty project with [`THREE_STOREYS`] and the CAD Attributes of the fixture
/// `valid-thickness-rules`.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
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

/// Writes the straight wall `id` from (0, y, z) to (4, y, z) with 0.24 m thickness.
fn write_wall(fixture: &ProjectFixture, id: &str, z: f64, parameters: &str, references: &str) {
    let y = id.len() as f64;
    fixture.write(
        &format!("objects/{id}/object.json"),
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{references},"placement":{{"coordinateFrame":"project","axis":[[0.0,{y:?},{z:?}],[4.0,{y:?},{z:?}]]}},"parameters":{{"thickness":0.24{parameters}}}}}"#
        ),
    );
}

/// „Decke anlegen“ of a 4 × 3 m slab on the ground Storey.
fn create_slab(fixture: &ProjectFixture) {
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
            parameters: vec![
                text("structure", "thickness"),
                ParameterSetting::number("thickness", 0.25),
            ],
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

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn change(
    fixture: &ProjectFixture,
    ids: &[&str],
    settings: Vec<ParameterSetting>,
) -> Result<ChangeOutcome, ProjectKernelError> {
    apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: ids.iter().map(|id| id.to_string()).collect(),
            settings,
        },
    )
}

fn record(fixture: &ProjectFixture, id: &str) -> Value {
    let text =
        std::fs::read_to_string(fixture.path().join(format!("objects/{id}/object.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn base_storey_of(fixture: &ProjectFixture, id: &str) -> String {
    record(fixture, id)["references"]["baseStorey"]
        .as_str()
        .unwrap()
        .to_string()
}

fn keys(list: &[ParameterDefinition]) -> Vec<&str> {
    list.iter()
        .map(|parameter| parameter.key.as_str())
        .collect()
}

#[test]
fn wall_and_slab_list_the_base_storey_before_the_offset_but_the_presets_do_not() {
    let fixture = project();
    let snapshot = load_project(fixture.path()).unwrap();
    for tool in ["wall", "slab"] {
        let list = parameter_list(tool).unwrap();
        let storey = keys(&list)
            .iter()
            .position(|key| *key == "baseStorey")
            .unwrap();
        assert_eq!(keys(&list)[storey + 1], "baseOffset", "{tool}");
        assert_eq!(list[storey].label, "Bezugsgeschoss");
        assert_eq!(list[storey].kind, ParameterKind::Storey);
        assert!(!list[storey].optional);

        let presets = preset_parameter_list(tool).unwrap();
        assert!(!keys(&presets).contains(&"baseStorey"), "{tool}");
        let standard = tool_standard_values(&snapshot, tool).unwrap();
        assert!(
            standard.iter().all(|setting| setting.key != "baseStorey"),
            "{tool}"
        );
    }
}

#[test]
fn a_wall_with_a_new_base_storey_keeps_its_offset_and_its_top_storey_goes_along() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        -0.3,
        r#","baseOffset":-0.3,"topOffset":-0.2"#,
        r#"{"baseStorey":"storey-ground","topStorey":"storey-upper"}"#,
    );

    let outcome = change(
        &fixture,
        &["wall-001"],
        vec![text("baseStorey", "storey-upper")],
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let json = record(&fixture, "wall-001");
    assert_eq!(json["references"]["baseStorey"], "storey-upper");
    assert_eq!(json["references"]["topStorey"], "storey-roof");
    assert_eq!(json["parameters"]["baseOffset"], -0.3);
    assert_eq!(json["parameters"]["topOffset"], -0.2);
    let snapshot = load_project(fixture.path()).unwrap();
    let wall = &derive_wall_parameters(&snapshot)[0];
    assert!((wall.axis()[0][2] - 2.7).abs() < 1e-9);
    assert!((wall.height() - 3.1).abs() < 1e-9);
    // The parameter list reads the new value.
    let value = object_parameters(&snapshot, "wall-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == "baseStorey")
        .and_then(|setting| setting.value);
    assert_eq!(
        value,
        Some(ParameterValue::Text("storey-upper".to_string()))
    );
}

#[test]
fn a_slab_with_a_new_base_storey_stands_on_it_with_the_same_offset() {
    let fixture = project();
    create_slab(&fixture);
    let before = derive_slab_parameters(&load_project(fixture.path()).unwrap())[0].top();

    let outcome = change(
        &fixture,
        &["slab-001"],
        vec![text("baseStorey", "storey-roof")],
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(base_storey_of(&fixture, "slab-001"), "storey-roof");
    let slab = &derive_slab_parameters(&load_project(fixture.path()).unwrap())[0];
    assert_eq!(slab.base_storey(), "storey-roof");
    assert!((slab.top() - (before + 6.0)).abs() < 1e-9);
}

#[test]
fn wall_and_slab_change_together_with_further_settings() {
    let fixture = project();
    create_slab(&fixture);
    write_wall(
        &fixture,
        "wall-001",
        0.0,
        r#","height":2.8"#,
        r#"{"baseStorey":"storey-ground"}"#,
    );

    let outcome = change(
        &fixture,
        &["wall-001", "slab-001"],
        vec![
            text("baseStorey", "storey-upper"),
            ParameterSetting::number("baseOffset", 0.1),
        ],
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(base_storey_of(&fixture, "wall-001"), "storey-upper");
    assert_eq!(base_storey_of(&fixture, "slab-001"), "storey-upper");
    let snapshot = load_project(fixture.path()).unwrap();
    assert!((derive_wall_parameters(&snapshot)[0].axis()[0][2] - 3.1).abs() < 1e-9);
}

#[test]
fn a_top_storey_that_would_lie_below_the_base_storey_is_an_invalid_change() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        0.0,
        "",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-upper"}"#,
    );
    let before = record(&fixture, "wall-001");

    // The Top Storey cannot go along: there is no Storey above the Roof Storey.
    let along = change(
        &fixture,
        &["wall-001"],
        vec![text("baseStorey", "storey-roof")],
    );
    // The same change names a Top Storey below the new Base Storey.
    let below = change(
        &fixture,
        &["wall-001"],
        vec![
            text("baseStorey", "storey-upper"),
            text("topStorey", "storey-ground"),
        ],
    );
    let unknown = change(
        &fixture,
        &["wall-001"],
        vec![text("baseStorey", "storey-attic")],
    );

    for result in [along, below, unknown] {
        assert!(
            matches!(result, Err(ProjectKernelError::InvalidChange { .. })),
            "{result:?}"
        );
    }
    assert_eq!(record(&fixture, "wall-001"), before);
}

#[test]
fn a_locked_layer_blocks_the_change() {
    let fixture = project();
    fixture.write(
        "cad/layers.json",
        r#"{"recordSchemaVersion":1,"entries":[{"id":"layer-001","name":"Wand","visible":true,"locked":true}]}"#,
    );
    write_wall(
        &fixture,
        "wall-001",
        0.0,
        r#","height":2.8"#,
        r#"{"baseStorey":"storey-ground"}"#,
    );

    let outcome = change(
        &fixture,
        &["wall-001"],
        vec![text("baseStorey", "storey-upper")],
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(base_storey_of(&fixture, "wall-001"), "storey-ground");
}
