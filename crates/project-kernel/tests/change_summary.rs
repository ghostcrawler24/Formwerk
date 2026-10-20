use std::path::{Path, PathBuf};

use project_kernel::{
    ChangeOperation, EntityKind, ValidationStatus, load_project, summarize_project_change,
    validate_project,
};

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
    let chair = entry(&summary, "chair-instance-001");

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
        "Created 3D Object chair-instance-001 referencing Asset asset-chair-001"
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
