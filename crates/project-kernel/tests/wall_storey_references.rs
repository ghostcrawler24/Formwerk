//! Versatz und Top Storey Reference: the underside of a wall lies `parameters.baseOffset`
//! above the elevation of its Base Storey, and a wall with `references.topStorey` takes its
//! height from that Storey's elevation plus `parameters.topOffset`, at Seam A (ADR 0001).

use std::collections::BTreeMap;

use project_kernel::{
    ChangeStatus, ParameterCondition, ParameterGroup, ParameterKind, ParameterSetting,
    ParameterValue, ProjectChange, ProjectKernelError, ProjectSnapshot, StoreyEntry,
    ValidationSeverity, apply_change, derive_project_outputs, derive_wall_parameters, load_project,
    object_parameters, parameter_list, validate_project,
};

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

/// The empty project with [`THREE_STOREYS`].
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture
}

/// Writes the straight wall `id` from (0, y, z) to (4, y, z) with 0.24 m thickness.
fn write_wall(fixture: &ProjectFixture, id: &str, references: &str, z: f64, parameters: &str) {
    let y = id.len() as f64;
    fixture.write(
        &format!("objects/{id}/object.json"),
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{references},"placement":{{"coordinateFrame":"project","axis":[[0.0,{y:?},{z:?}],[4.0,{y:?},{z:?}]]}},"parameters":{{"thickness":0.24{parameters}}}}}"#
        ),
    );
}

fn snapshot(fixture: &ProjectFixture) -> ProjectSnapshot {
    load_project(fixture.path()).expect("test project should load")
}

/// The Validation Errors of the project.
fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&snapshot(fixture))
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// Bottom z and height of each wall with typed parameters, by its ID.
fn heights(fixture: &ProjectFixture) -> BTreeMap<String, (f64, f64)> {
    derive_wall_parameters(&snapshot(fixture))
        .iter()
        .map(|wall| {
            (
                wall.entity_id().to_string(),
                (wall.axis()[0][2], round(wall.height())),
            )
        })
        .collect()
}

fn round(value: f64) -> f64 {
    (value * 1e9).round() / 1e9
}

#[test]
fn a_wall_bound_to_a_top_storey_takes_its_height_from_that_storey_and_its_top_offset() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-upper"}"#,
        0.0,
        r#","topOffset":-0.2"#,
    );
    write_wall(
        &fixture,
        "wall-002",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-roof"}"#,
        -0.3,
        r#","baseOffset":-0.3"#,
    );

    assert_eq!(errors(&fixture), Vec::<String>::new());
    assert_eq!(
        heights(&fixture),
        BTreeMap::from([
            ("wall-001".to_string(), (0.0, 2.8)),
            // No topOffset is 0; the wall begins 0.3 m below its Base Storey.
            ("wall-002".to_string(), (-0.3, 6.3)),
        ])
    );

    // Bounding box and quantities follow the resolved height.
    let outputs = derive_project_outputs(&snapshot(&fixture));
    let bounds = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "wall-001")
        .unwrap()
        .bounding_box();
    assert_eq!(round(bounds.max()[2]), 2.8);
    let height = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "wall-001")
        .and_then(|summary| summary.quantity("height"));
    assert_eq!(height, Some(2.8));
}

#[test]
fn the_axis_lies_at_the_elevation_of_its_base_storey_plus_base_offset() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-upper"}"#,
        2.7,
        r#","height":2.8,"baseOffset":-0.3"#,
    );
    write_wall(
        &fixture,
        "wall-002",
        r#"{"baseStorey":"storey-upper"}"#,
        3.0,
        r#","height":2.8,"baseOffset":-0.3"#,
    );
    write_wall(
        &fixture,
        "wall-003",
        r#"{"baseStorey":"storey-upper"}"#,
        3.000000001,
        r#","height":2.8"#,
    );
    write_wall(
        &fixture,
        "wall-004",
        r#"{"baseStorey":"storey-upper"}"#,
        3.0,
        r#","height":2.8,"baseOffset":"low""#,
    );

    assert_eq!(
        errors(&fixture),
        [
            "wall wall-002 placement.axis must lie at z 2.7, the elevation 3 of its Base Storey storey-upper plus parameters.baseOffset -0.3",
            "wall wall-003 placement.axis must lie at z 3, the elevation 3 of its Base Storey storey-upper plus parameters.baseOffset 0",
            "wall wall-004 parameters.baseOffset must be a finite number",
        ]
    );
}

#[test]
fn a_wall_with_top_storey_has_no_height_of_its_own_and_one_without_needs_it() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-upper"}"#,
        0.0,
        r#","height":2.8"#,
    );
    write_wall(
        &fixture,
        "wall-002",
        r#"{"baseStorey":"storey-upper","topStorey":"storey-ground"}"#,
        3.0,
        "",
    );
    write_wall(
        &fixture,
        "wall-003",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-upper"}"#,
        0.0,
        r#","topOffset":-3.0"#,
    );
    write_wall(
        &fixture,
        "wall-004",
        r#"{"baseStorey":"storey-ground"}"#,
        0.0,
        "",
    );
    write_wall(
        &fixture,
        "wall-005",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-upper"}"#,
        0.0,
        r#","topOffset":null"#,
    );

    assert_eq!(
        errors(&fixture),
        [
            "wall wall-001 must not declare parameters.height with references.topStorey",
            "wall wall-002 height from its Top Storey storey-ground must be greater than zero",
            "wall wall-003 height from its Top Storey storey-upper must be greater than zero",
            "wall wall-004 must declare parameters.height",
            "wall wall-005 parameters.topOffset must be a finite number",
        ]
    );
}

/// Cache key of every wall by its ID.
fn cache_keys(fixture: &ProjectFixture) -> BTreeMap<String, String> {
    derive_wall_parameters(&snapshot(fixture))
        .iter()
        .map(|wall| {
            (
                wall.entity_id().to_string(),
                wall.metadata().cache_key().to_string(),
            )
        })
        .collect()
}

fn storey(id: &str, name: &str, elevation: f64, height: f64) -> StoreyEntry {
    StoreyEntry {
        id: Some(id.to_string()),
        name: name.to_string(),
        elevation,
        height,
    }
}

#[test]
fn a_new_elevation_of_the_top_storey_changes_height_and_cache_key_of_its_walls_only() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-upper"}"#,
        0.0,
        "",
    );
    write_wall(
        &fixture,
        "wall-002",
        r#"{"baseStorey":"storey-ground"}"#,
        0.0,
        r#","height":2.5"#,
    );
    let before = cache_keys(&fixture);

    let change = ProjectChange::ChangeStoreys(vec![
        storey("storey-ground", "Ground Storey", 0.0, 3.2),
        storey("storey-upper", "Upper Storey", 3.2, 2.8),
        storey("storey-roof", "Roof Storey", 6.0, 3.0),
    ]);
    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    // The wall files stay as they are; the wall bound to the Upper Storey grows with it.
    assert_eq!(
        outcome
            .changed_records()
            .iter()
            .map(|record| record.path().to_string_lossy().replace('\\', "/"))
            .collect::<Vec<_>>(),
        ["storeys.json"]
    );
    assert_eq!(
        heights(&fixture),
        BTreeMap::from([
            ("wall-001".to_string(), (0.0, 3.2)),
            ("wall-002".to_string(), (0.0, 2.5)),
        ])
    );
    let after = cache_keys(&fixture);
    assert_ne!(after["wall-001"], before["wall-001"]);
    assert_eq!(after["wall-002"], before["wall-002"]);
}

#[test]
fn a_new_elevation_of_the_top_storey_of_a_partner_wall_changes_the_cache_key_too() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-upper","connections":{"end":[{"wallRef":"wall-002","end":"start"}]}}"#,
        0.0,
        "",
    );
    write_wall(
        &fixture,
        "wall-002",
        r#"{"baseStorey":"storey-ground","connections":{"start":[{"wallRef":"wall-001","end":"end"}]}}"#,
        0.0,
        r#","height":2.5"#,
    );
    write_wall(
        &fixture,
        "wall-003",
        r#"{"baseStorey":"storey-ground"}"#,
        0.0,
        r#","height":2.5"#,
    );
    let before = cache_keys(&fixture);

    // Only the elevation of the Upper Storey, the Top Storey of wall-001, changes.
    fixture.write(
        "storeys.json",
        THREE_STOREYS.replace("\"elevation\": 3.0", "\"elevation\": 3.2"),
    );

    let after = cache_keys(&fixture);
    assert_ne!(after["wall-001"], before["wall-001"]);
    assert_ne!(
        after["wall-002"], before["wall-002"],
        "its corner with wall-001 grows with it"
    );
    assert_eq!(after["wall-003"], before["wall-003"]);
}

#[test]
fn a_storey_used_as_top_storey_cannot_be_deleted() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-ground","topStorey":"storey-roof"}"#,
        0.0,
        "",
    );
    let files_before = fixture.files();

    let change = ProjectChange::ChangeStoreys(vec![
        storey("storey-ground", "Ground Storey", 0.0, 3.0),
        storey("storey-upper", "Upper Storey", 3.0, 3.0),
    ]);
    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let errors = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(errors, ["topStorey references missing Storey storey-roof"]);
    assert_eq!(fixture.files(), files_before);
}

/// „Einstellungen ändern“ of the walls `ids` with `settings`, each a key and a value
/// (`None` for none).
fn change_settings(ids: &[&str], settings: &[(&str, Option<ParameterValue>)]) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        settings: settings
            .iter()
            .map(|(key, value)| ParameterSetting {
                key: key.to_string(),
                value: value.clone(),
            })
            .collect(),
    }
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

/// The record of the wall `id` as JSON.
fn wall_json(fixture: &ProjectFixture, id: &str) -> serde_json::Value {
    let text =
        std::fs::read_to_string(fixture.path().join(format!("objects/{id}/object.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The values of the parameters `keys` of the wall `id`, as „Einstellungen“ shows them.
fn values(fixture: &ProjectFixture, id: &str, keys: &[&str]) -> Vec<Option<ParameterValue>> {
    let values = object_parameters(&snapshot(fixture), id).unwrap();
    keys.iter()
        .map(|key| {
            values
                .iter()
                .find(|setting| setting.key == *key)
                .unwrap_or_else(|| panic!("{key} should be a parameter"))
                .value
                .clone()
        })
        .collect()
}

#[test]
fn a_new_base_offset_moves_the_axis_with_it() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-upper"}"#,
        3.0,
        r#","height":2.8"#,
    );
    assert_eq!(values(&fixture, "wall-001", &["baseOffset"]), [number(0.0)]);

    let outcome = apply_change(
        fixture.path(),
        &change_settings(&["wall-001"], &[("baseOffset", number(-0.3))]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let json = wall_json(&fixture, "wall-001");
    assert_eq!(json["parameters"]["baseOffset"], -0.3);
    assert_eq!(
        json["placement"]["axis"],
        serde_json::json!([[0.0, 8.0, 2.7], [4.0, 8.0, 2.7]])
    );
    assert_eq!(heights(&fixture)["wall-001"], (2.7, 2.8));
    assert_eq!(
        values(&fixture, "wall-001", &["baseOffset"]),
        [number(-0.3)]
    );
}

#[test]
fn binding_a_wall_to_a_top_storey_replaces_its_height_and_unbinding_keeps_the_height() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-ground"}"#,
        0.0,
        r#","height":2.5"#,
    );
    assert_eq!(
        values(&fixture, "wall-001", &["height", "topStorey", "topOffset"]),
        [number(2.5), None, None]
    );

    let bind = change_settings(
        &["wall-001"],
        &[
            ("topStorey", text("storey-upper")),
            ("topOffset", number(-0.2)),
        ],
    );
    let outcome = apply_change(fixture.path(), &bind).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let json = wall_json(&fixture, "wall-001");
    assert_eq!(
        json["references"],
        serde_json::json!({"baseStorey": "storey-ground", "topStorey": "storey-upper"})
    );
    assert_eq!(
        json["parameters"],
        serde_json::json!({"thickness": 0.24, "topOffset": -0.2})
    );
    // The height shown is the resolved one.
    assert_eq!(
        values(&fixture, "wall-001", &["height", "topStorey", "topOffset"]),
        [number(2.8), text("storey-upper"), number(-0.2)]
    );

    // A height does not apply while the wall is bound.
    assert!(matches!(
        apply_change(
            fixture.path(),
            &change_settings(&["wall-001"], &[("height", number(3.0))])
        ),
        Err(ProjectKernelError::InvalidChange { .. })
    ));

    let unbind = change_settings(&["wall-001"], &[("topStorey", None)]);
    let outcome = apply_change(fixture.path(), &unbind).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let json = wall_json(&fixture, "wall-001");
    assert_eq!(
        json["references"],
        serde_json::json!({"baseStorey": "storey-ground"})
    );
    assert_eq!(
        json["parameters"],
        serde_json::json!({"thickness": 0.24, "height": 2.8}),
        "the wall keeps the height it had"
    );
    // Without a Top Storey there is no offset at the top to set.
    assert!(matches!(
        apply_change(
            fixture.path(),
            &change_settings(&["wall-001"], &[("topOffset", number(0.1))])
        ),
        Err(ProjectKernelError::InvalidChange { .. })
    ));
}

#[test]
fn the_parameter_list_of_the_wall_has_base_offset_top_storey_and_top_offset() {
    let list = parameter_list("wall").unwrap();
    let parameter = |key: &str| {
        list.iter()
            .find(|parameter| parameter.key == key)
            .unwrap_or_else(|| panic!("{key} should be in the list"))
    };
    let unbound = ParameterCondition {
        key: "topStorey".to_string(),
        values: vec![None],
        negated: false,
    };

    let base_offset = parameter("baseOffset");
    assert_eq!(
        (
            base_offset.label.as_str(),
            base_offset.group,
            &base_offset.kind,
            base_offset.optional,
            &base_offset.condition
        ),
        (
            "Versatz",
            ParameterGroup::Storeys,
            &ParameterKind::Length,
            false,
            &None
        )
    );
    let top_storey = parameter("topStorey");
    assert_eq!(
        (
            top_storey.label.as_str(),
            top_storey.group,
            &top_storey.kind,
            top_storey.optional,
            &top_storey.condition
        ),
        (
            "Oberes Geschoss",
            ParameterGroup::Storeys,
            &ParameterKind::Storey,
            true,
            &None
        )
    );
    let top_offset = parameter("topOffset");
    assert_eq!(
        (
            top_offset.label.as_str(),
            top_offset.group,
            &top_offset.kind,
            top_offset.optional,
            &top_offset.condition
        ),
        (
            "Versatz oben",
            ParameterGroup::Storeys,
            &ParameterKind::Length,
            true,
            &Some(ParameterCondition {
                negated: true,
                ..unbound.clone()
            })
        )
    );
    assert_eq!(parameter("height").condition, Some(unbound));
}

#[test]
fn binding_or_rebinding_to_a_top_storey_sets_both_offsets_to_0_unless_the_change_names_them() {
    let fixture = project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-ground"}"#,
        0.3,
        r#","height":2.5,"baseOffset":0.3"#,
    );
    let offsets = |fixture: &ProjectFixture| {
        values(
            fixture,
            "wall-001",
            &["baseOffset", "topStorey", "topOffset"],
        )
    };
    let set = |settings: &[(&str, Option<ParameterValue>)]| {
        let outcome =
            apply_change(fixture.path(), &change_settings(&["wall-001"], settings)).unwrap();
        assert_eq!(
            outcome.status(),
            ChangeStatus::Accepted,
            "{:?}",
            outcome.report()
        );
    };

    // Unbound to a Storey: the wall runs from its Base Storey to the Top Storey.
    set(&[("topStorey", text("storey-upper"))]);
    assert_eq!(
        offsets(&fixture),
        [number(0.0), text("storey-upper"), number(0.0)]
    );
    assert_eq!(heights(&fixture)["wall-001"], (0.0, 3.0));

    // Both stay free afterwards, and the same Storey again is no new binding.
    set(&[("baseOffset", number(0.1)), ("topOffset", number(-0.2))]);
    set(&[("topStorey", text("storey-upper"))]);
    assert_eq!(
        offsets(&fixture),
        [number(0.1), text("storey-upper"), number(-0.2)]
    );

    // From one Storey to another: back to 0.
    set(&[("topStorey", text("storey-roof"))]);
    assert_eq!(
        offsets(&fixture),
        [number(0.0), text("storey-roof"), number(0.0)]
    );

    // An offset named by the same change wins.
    set(&[
        ("topStorey", text("storey-upper")),
        ("topOffset", number(0.4)),
    ]);
    assert_eq!(
        offsets(&fixture),
        [number(0.0), text("storey-upper"), number(0.4)]
    );
}
