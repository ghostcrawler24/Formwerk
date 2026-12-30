use std::path::{Path, PathBuf};

use project_kernel::{
    ChangeEntry, ChangeOperation, EntityKind, ParameterState, ValidationStatus, load_project,
    summarize_project_change, validate_project,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

#[test]
fn summarizes_standalone_3d_object_updates_as_project_entity_changes() {
    let before = load_project(fixture_path("minimal-valid-project")).expect("fixture should load");
    let after =
        load_project(fixture_path("valid-wall-hosted-opening")).expect("fixture should load");

    let summary = summarize_project_change(&before, &after);
    let wall = entry(&summary, "wall-001");

    assert_eq!(wall.entity_kind(), EntityKind::Object3d);
    assert_eq!(wall.operation(), ChangeOperation::Updated);
    assert_eq!(wall.validation_status(), ValidationStatus::Valid);
    assert_eq!(wall.summary(), "Updated 3D Object wall-001");
    assert_eq!(
        wall.record_paths().before(),
        Some(Path::new("objects/wall-001/object.json"))
    );
    assert_eq!(
        wall.record_paths().after(),
        Some(Path::new("objects/wall-001/object.json"))
    );
}

#[test]
fn summarizes_hosted_subblock_creates_and_deletes() {
    let before = load_project(fixture_path("minimal-valid-project")).expect("fixture should load");
    let after =
        load_project(fixture_path("valid-wall-hosted-opening")).expect("fixture should load");

    let created = summarize_project_change(&before, &after);
    let window = entry(&created, "window-001");
    assert_eq!(window.entity_kind(), EntityKind::Object3d);
    assert_eq!(window.operation(), ChangeOperation::Created);
    assert_eq!(
        window.summary(),
        "Created 3D Object window-001 hosted by wall-001"
    );
    assert_eq!(
        window.record_paths().after(),
        Some(Path::new("objects/wall-001/window-001.json"))
    );

    let deleted = summarize_project_change(&after, &before);
    let door = entry(&deleted, "door-001");
    assert_eq!(door.entity_kind(), EntityKind::Object3d);
    assert_eq!(door.operation(), ChangeOperation::Deleted);
    assert_eq!(
        door.summary(),
        "Deleted 3D Object door-001 hosted by wall-001"
    );
    assert_eq!(
        door.record_paths().before(),
        Some(Path::new("objects/wall-001/door-001.json"))
    );
}

#[test]
fn summarizes_asset_reference_changes_as_entities_not_raw_diffs() {
    let before = load_project(fixture_path("minimal-valid-project")).expect("fixture should load");
    let after = load_project(fixture_path("valid-generic-object-asset-reference"))
        .expect("fixture should load");

    let summary = summarize_project_change(&before, &after);
    let asset = entry(&summary, "asset-chair-001");
    let chair = entry(&summary, "generic-chair-001");

    assert_eq!(asset.entity_kind(), EntityKind::Asset);
    assert_eq!(asset.operation(), ChangeOperation::Created);
    assert_eq!(asset.summary(), "Created Asset asset-chair-001");
    assert_eq!(
        asset.record_paths().after(),
        Some(Path::new("assets/asset-chair-001/asset.json"))
    );

    assert_eq!(chair.entity_kind(), EntityKind::Object3d);
    assert_eq!(chair.operation(), ChangeOperation::Created);
    assert_eq!(
        chair.summary(),
        "Created 3D Object generic-chair-001 referencing Asset asset-chair-001"
    );
}

#[test]
fn hosting_wording_precedes_asset_reference_wording_for_invalid_3d_objects() {
    let fixture = ProjectFixture::new();
    let before = load_project(fixture.path()).expect("before snapshot should load");
    fixture.write(
        "assets/asset-chair-001/asset.json",
        r#"{
  "id": "asset-chair-001",
  "recordSchemaVersion": 1,
  "type": "importedAsset",
  "name": "Chair"
}"#,
    );
    fixture.write(
        "objects/hosted-chair-001/object.json",
        r#"{
  "id": "hosted-chair-001",
  "recordSchemaVersion": 1,
  "type": "genericObject",
  "role": "subblock",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "hostRef": "wall-001"
  },
  "parameters": {
    "kind": "assetReference",
    "assetRef": "asset-chair-001"
  }
}"#,
    );
    let after = load_project(fixture.path()).expect("after snapshot should load permissively");

    assert_eq!(validate_project(&after).status(), ValidationStatus::Invalid);
    let summary = summarize_project_change(&before, &after);
    let hosted_chair = entry(&summary, "hosted-chair-001");

    assert_eq!(hosted_chair.entity_kind(), EntityKind::Object3d);
    assert_eq!(hosted_chair.operation(), ChangeOperation::Created);
    assert_eq!(hosted_chair.validation_status(), ValidationStatus::Invalid);
    assert!(hosted_chair.warning_references().is_empty());
    assert_eq!(
        hosted_chair.summary(),
        "Created 3D Object hosted-chair-001 hosted by wall-001"
    );
    assert_eq!(hosted_chair.record_paths().before(), None);
    assert_eq!(
        hosted_chair.record_paths().after(),
        Some(Path::new("objects/hosted-chair-001/object.json"))
    );
}

#[test]
fn summarizes_view_documentation_warning_changes_with_warning_references() {
    let before =
        load_project(fixture_path("valid-view-documentation")).expect("fixture should load");
    let after =
        load_project(fixture_path("stale-documentation-warning")).expect("fixture should load");

    let summary = summarize_project_change(&before, &after);
    let annotation = entry(&summary, "annotation-stale-wall-note");
    let view_override = entry(&summary, "override-stale-wall-graphics");

    assert_eq!(annotation.entity_kind(), EntityKind::AnnotationObject);
    assert_eq!(annotation.operation(), ChangeOperation::Created);
    assert_eq!(annotation.validation_status(), ValidationStatus::Valid);
    assert_eq!(annotation.warning_references().len(), 1);
    assert_eq!(
        annotation.warning_references()[0].record_path(),
        Path::new("views/view-ground-plan/annotations/annotation-stale-wall-note.json")
    );
    assert_eq!(
        annotation.warning_references()[0].message(),
        "annotation annotation-stale-wall-note is stale: related 3D Object wall-001 changed"
    );

    assert_eq!(view_override.entity_kind(), EntityKind::ViewOverride);
    assert_eq!(view_override.operation(), ChangeOperation::Created);
    assert_eq!(view_override.warning_references().len(), 1);
}

#[test]
fn summarizes_view_override_changes_with_view_reference_wording() {
    let before =
        load_project(fixture_path("valid-view-documentation")).expect("fixture should load");
    let after =
        load_project(fixture_path("stale-documentation-warning")).expect("fixture should load");

    let summary = summarize_project_change(&before, &after);
    let view_override = entry(&summary, "override-stale-wall-graphics");

    assert_eq!(view_override.entity_kind(), EntityKind::ViewOverride);
    assert_eq!(view_override.operation(), ChangeOperation::Created);
    assert_eq!(view_override.validation_status(), ValidationStatus::Valid);
    assert_eq!(
        view_override.summary(),
        "Created View Override override-stale-wall-graphics in View view-ground-plan"
    );
    assert_eq!(view_override.warning_references().len(), 1);
    assert_eq!(
        view_override.warning_references()[0].record_path(),
        Path::new("views/view-ground-plan/overrides/override-stale-wall-graphics.json")
    );
    assert_eq!(
        view_override.warning_references()[0].message(),
        "view override override-stale-wall-graphics is stale: related 3D Object wall-001 changed"
    );
    assert_eq!(view_override.record_paths().before(), None);
    assert_eq!(
        view_override.record_paths().after(),
        Some(Path::new(
            "views/view-ground-plan/overrides/override-stale-wall-graphics.json"
        ))
    );
}

#[test]
fn an_updated_entry_lists_its_changed_parameters_with_before_and_after() {
    let fixture = ProjectFixture::new();
    let before = load_project(fixture.path()).expect("before snapshot should load");
    fixture.write(
        "objects/wall-001/object.json",
        WALL_RECORD.replace(r#""height": 2.8"#, r#""height": 3.0"#),
    );
    let after = load_project(fixture.path()).expect("after snapshot should load");

    let summary = summarize_project_change(&before, &after);
    let wall = entry(&summary, "wall-001");

    assert_eq!(wall.operation(), ChangeOperation::Updated);
    assert_eq!(
        parameter_changes(wall),
        [(
            "parameters.height",
            ParameterState::Set(json!(2.8)),
            ParameterState::Set(json!(3.0))
        )]
    );
}

#[test]
fn a_record_that_is_only_formatted_differently_gives_no_entry() {
    let fixture = ProjectFixture::new();
    let before = load_project(fixture.path()).expect("before snapshot should load");
    // Other indentation, other order of keys, `3` for `3.0`: the same wall.
    fixture.write(
        "objects/wall-001/object.json",
        r#"{"recordSchemaVersion":1,"id":"wall-001","type":"wall","role":"block",
"name":"Reference Wall","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},
"parameters":{"thickness":0.24,"height":2.80},
"placement":{"axis":[[0,0,0],[4,0,0]],"coordinateFrame":"project"}}"#,
    );
    fixture.write(
        "storeys.json",
        r#"{"type":"storeyCollection","recordSchemaVersion":1,
"storeys":[{"elevation":0,"name":"Ground Storey","id":"storey-ground"}]}"#,
    );
    let after = load_project(fixture.path()).expect("after snapshot should load");

    let summary = summarize_project_change(&before, &after);

    assert!(summary.is_empty(), "{summary:?}");
}

#[test]
fn a_missing_field_null_and_a_value_are_three_different_states() {
    let fixture = ProjectFixture::new();
    let with_null = WALL_RECORD.replace(
        r#""thickness": 0.24"#,
        r#""thickness": 0.24, "assemblyRef": null"#,
    );
    let with_value = WALL_RECORD.replace(
        r#""thickness": 0.24"#,
        r#""thickness": 0.24, "assemblyRef": "assembly-001""#,
    );
    let missing = load_project(fixture.path()).expect("snapshot should load");
    fixture.write("objects/wall-001/object.json", &with_null);
    let null = load_project(fixture.path()).expect("snapshot should load");
    fixture.write("objects/wall-001/object.json", &with_value);
    let value = load_project(fixture.path()).expect("snapshot should load");

    let path = "parameters.assemblyRef";
    assert_eq!(
        parameter_changes(entry(
            &summarize_project_change(&missing, &null),
            "wall-001"
        )),
        [(
            path,
            ParameterState::Missing,
            ParameterState::Set(json!(null))
        )]
    );
    assert_eq!(
        parameter_changes(entry(&summarize_project_change(&null, &value), "wall-001")),
        [(
            path,
            ParameterState::Set(json!(null)),
            ParameterState::Set(json!("assembly-001"))
        )]
    );
    assert_eq!(
        parameter_changes(entry(
            &summarize_project_change(&value, &missing),
            "wall-001"
        )),
        [(
            path,
            ParameterState::Set(json!("assembly-001")),
            ParameterState::Missing
        )]
    );
}

#[test]
fn a_list_like_the_axis_is_one_parameter() {
    let fixture = ProjectFixture::new();
    let before = load_project(fixture.path()).expect("before snapshot should load");
    fixture.write(
        "objects/wall-001/object.json",
        WALL_RECORD.replace("[4.0, 0.0, 0.0]", "[5.0, 0.0, 0.0]"),
    );
    let after = load_project(fixture.path()).expect("after snapshot should load");

    assert_eq!(
        parameter_changes(entry(
            &summarize_project_change(&before, &after),
            "wall-001"
        )),
        [(
            "placement.axis",
            ParameterState::Set(json!([[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]])),
            ParameterState::Set(json!([[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]))
        )]
    );
}

#[test]
fn a_new_field_of_a_storey_is_an_updated_storey() {
    let fixture = ProjectFixture::new();
    let before = load_project(fixture.path()).expect("before snapshot should load");
    fixture.write(
        "storeys.json",
        r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Ground Storey",
      "elevation": 0.0,
      "showInSection": false
    }
  ]
}"#,
    );
    let after = load_project(fixture.path()).expect("after snapshot should load");

    let summary = summarize_project_change(&before, &after);
    let storey = entry(&summary, "storey-ground");

    assert_eq!(storey.entity_kind(), EntityKind::Storey);
    assert_eq!(storey.operation(), ChangeOperation::Updated);
    assert_eq!(
        parameter_changes(storey),
        [(
            "showInSection",
            ParameterState::Missing,
            ParameterState::Set(json!(false))
        )]
    );
}

#[test]
fn what_is_deleted_with_a_wall_has_an_entry_of_its_own_and_one_together_in_the_short_form() {
    // wall-001 with window-001, in it freeform-001 and in that freeform-002.
    let before =
        load_project(fixture_path("valid-wall-nested-subblocks")).expect("fixture should load");
    let fixture = ProjectFixture::new();
    for path in ["cad/layers.json", "storeys.json", "project.json"] {
        fixture.write(
            path,
            std::fs::read_to_string(fixture_path("valid-wall-nested-subblocks").join(path))
                .expect("fixture record should be readable"),
        );
    }
    std::fs::remove_dir_all(fixture.path().join("objects/wall-001"))
        .expect("wall folder should be removed");
    let after = load_project(fixture.path()).expect("after snapshot should load");

    let summary = summarize_project_change(&before, &after);

    let entries: Vec<_> = summary
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.operation(), entry.host_id()))
        .collect();
    let deleted = ChangeOperation::Deleted;
    assert_eq!(
        entries,
        [
            ("freeform-001", deleted, Some("window-001")),
            ("freeform-002", deleted, Some("freeform-001")),
            ("wall-001", deleted, None),
            ("window-001", deleted, Some("wall-001")),
        ]
    );
    assert_eq!(
        entry(&summary, "wall-001").summary(),
        "Deleted 3D Object wall-001"
    );

    let short = summary.folded();
    assert_eq!(short.entries().len(), 1, "{short:?}");
    let wall = entry(&short, "wall-001");
    assert_eq!(wall.operation(), deleted);
    assert_eq!(
        wall.deleted_subblocks(),
        ["freeform-001", "freeform-002", "window-001"]
    );
    assert_eq!(
        wall.summary(),
        "Deleted 3D Object wall-001 with freeform-001, freeform-002, window-001"
    );
}

#[test]
fn an_entry_of_a_subblock_names_its_host() {
    let before =
        load_project(fixture_path("valid-wall-hosted-opening")).expect("fixture should load");
    let fixture = ProjectFixture::new();
    for path in [
        "objects/wall-001/object.json",
        "objects/wall-001/door-001.json",
        "objects/wall-001/window-001.json",
        "cad/layers.json",
        "storeys.json",
        "project.json",
    ] {
        fixture.write(
            path,
            std::fs::read_to_string(fixture_path("valid-wall-hosted-opening").join(path))
                .expect("fixture record should be readable"),
        );
    }
    let window = std::fs::read_to_string(
        fixture_path("valid-wall-hosted-opening").join("objects/wall-001/window-001.json"),
    )
    .expect("fixture window should be readable");
    fixture.write(
        "objects/wall-001/window-001.json",
        window.replace(r#""sillHeight": 0.9"#, r#""sillHeight": 1.0"#),
    );
    let after = load_project(fixture.path()).expect("after snapshot should load");

    let summary = summarize_project_change(&before, &after);
    let window = entry(&summary, "window-001");

    assert_eq!(window.host_id(), Some("wall-001"));
    assert_eq!(
        window.summary(),
        "Updated 3D Object window-001 hosted by wall-001"
    );
    assert_eq!(
        parameter_changes(window),
        [(
            "parameters.sillHeight",
            ParameterState::Set(json!(0.9)),
            ParameterState::Set(json!(1.0))
        )]
    );
}

/// The record of wall-001 in `ProjectFixture::new`.
const WALL_RECORD: &str =
    include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");

/// The parameter changes of `entry` as (path, before, after).
fn parameter_changes(entry: &ChangeEntry) -> Vec<(&str, ParameterState, ParameterState)> {
    entry
        .parameter_changes()
        .iter()
        .map(|change| {
            (
                change.path(),
                change.before().clone(),
                change.after().clone(),
            )
        })
        .collect()
}

fn entry<'summary>(
    summary: &'summary project_kernel::ChangeSummary,
    entity_id: &str,
) -> &'summary project_kernel::ChangeEntry {
    summary
        .entries()
        .iter()
        .find(|entry| entry.entity_id() == entity_id)
        .unwrap_or_else(|| panic!("expected Change Entry for {entity_id}, got {summary:?}"))
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}
