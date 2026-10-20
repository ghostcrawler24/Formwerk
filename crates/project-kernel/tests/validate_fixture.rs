use std::path::{Path, PathBuf};

use project_kernel::{
    EntityKind, ValidationSeverity, ValidationStatus, format_project_record_path, load_project,
    validate_project,
};

#[test]
fn project_kernel_interface_loads_the_minimal_project_snapshot() {
    let snapshot = load_project(minimal_fixture_path()).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(snapshot.record_count(), 5);
    let project_metadata = snapshot
        .project_metadata()
        .expect("project metadata should load");
    assert_eq!(project_metadata.id(), "project-minimal");
    assert_eq!(project_metadata.name(), "Minimal Valid Project");
    assert_eq!(snapshot.storeys().len(), 1);
    assert_eq!(snapshot.storeys()[0].id(), "storey-ground");
    assert_eq!(snapshot.objects().len(), 1);
    assert_eq!(snapshot.objects()[0].id(), "wall-001");
    assert_eq!(snapshot.objects()[0].object_type(), "wall");
    assert_eq!(snapshot.objects()[0].role(), "block");
    assert_eq!(
        snapshot.objects()[0].storey_references(),
        &["storey-ground".to_string()]
    );

    let wall_entry = snapshot
        .index()
        .entity("wall-001")
        .expect("wall should be indexed by Project Entity ID");
    assert_eq!(wall_entry.kind(), EntityKind::Object3d);
    assert_eq!(
        wall_entry.record_path(),
        Path::new("objects/wall-001/object.json")
    );
    assert_eq!(
        wall_entry.storey_references(),
        &["storey-ground".to_string()]
    );

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert!(
        report.is_success(),
        "expected fixture validation to succeed, got {:?}",
        report.diagnostics()
    );
}

#[test]
fn validation_reports_invalid_schema_versions() {
    assert_invalid_fixture_reports(
        "invalid-schema-version",
        "project.json recordSchemaVersion must be integer 1",
    );
}

#[test]
fn validation_reports_invalid_object_types() {
    let snapshot = load_project(fixture_path("invalid-object-type")).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    let diagnostic = report
        .diagnostics()
        .iter()
        .find(|diagnostic| {
            diagnostic.message() == "object type roof is not part of the MVP object type set"
        })
        .expect("invalid object type diagnostic should be reported");
    assert_eq!(diagnostic.project_entity_id(), Some("wall-001"));
    assert_eq!(
        diagnostic.path().map(format_project_record_path),
        Some("objects/wall-001/object.json".to_string())
    );
}

#[test]
fn validation_reports_invalid_object_roles() {
    assert_invalid_fixture_reports(
        "invalid-object-role",
        "object role annotation is not valid for 3D Object records",
    );
}

#[test]
fn validation_reports_missing_storey_references() {
    assert_invalid_fixture_reports(
        "missing-storey-reference",
        "baseStorey references missing Storey storey-upper",
    );
}

#[test]
fn project_kernel_interface_loads_hosted_subblocks_and_host_index_relationships() {
    let snapshot =
        load_project(fixture_path("valid-wall-hosted-opening")).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(snapshot.objects().len(), 3);
    let door = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == "door-001")
        .expect("hosted door should load as a 3D Object");
    assert_eq!(door.object_type(), "door");
    assert_eq!(door.role(), "subblock");
    assert_eq!(
        door.record_path(),
        Path::new("objects/wall-001/door-001.json")
    );

    let window = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == "window-001")
        .expect("hosted window should load as a 3D Object");
    assert_eq!(window.object_type(), "window");
    assert_eq!(window.role(), "subblock");
    assert_eq!(
        window.record_path(),
        Path::new("objects/wall-001/window-001.json")
    );

    let window_entry = snapshot
        .index()
        .entity("window-001")
        .expect("hosted window should be indexed by Project Entity ID");
    assert_eq!(window_entry.kind(), EntityKind::Object3d);
    assert_eq!(window_entry.host_reference(), Some("wall-001"));

    let door_entry = snapshot
        .index()
        .entity("door-001")
        .expect("hosted door should be indexed by Project Entity ID");
    assert_eq!(door_entry.kind(), EntityKind::Object3d);
    assert_eq!(door_entry.host_reference(), Some("wall-001"));

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert!(
        report.is_success(),
        "expected fixture validation to succeed, got {:?}",
        report.diagnostics()
    );
}

#[test]
fn validation_reports_invalid_hosted_subblocks() {
    let snapshot =
        load_project(fixture_path("invalid-hosted-subblock")).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    let messages = report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.path().map(Path::to_path_buf),
                diagnostic.message().to_string(),
            )
        })
        .collect::<Vec<_>>();

    assert!(messages.contains(&(
        Some(PathBuf::from("objects/wall-001/window-missing-host.json")),
        "subblock window-missing-host references missing host Block wall-missing".to_string(),
    )));
    assert!(messages.contains(&(
        Some(PathBuf::from("objects/slab-001/door-slab-001.json")),
        "door subblock door-slab-001 requires a wall host, got slab host slab-001".to_string(),
    )));
    assert!(messages.contains(&(
        Some(PathBuf::from("objects/wall-001/window-outside-wall.json")),
        "window opening window-outside-wall extends beyond host wall length 4".to_string(),
    )));
    assert!(messages.contains(&(
        Some(PathBuf::from("objects/wall-001/window-outside-wall.json")),
        "window opening window-outside-wall extends beyond host wall height 2.8".to_string(),
    )));
}

#[test]
fn project_kernel_interface_loads_assets_and_generic_object_asset_references() {
    let snapshot = load_project(fixture_path("valid-generic-object-asset-reference"))
        .expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(snapshot.assets().len(), 1);
    let asset = &snapshot.assets()[0];
    assert_eq!(asset.id(), "asset-chair-001");
    assert_eq!(asset.name(), Some("Imported Chair"));
    assert_eq!(
        asset.record_path(),
        Path::new("assets/asset-chair-001/asset.json")
    );

    let asset_entry = snapshot
        .index()
        .entity("asset-chair-001")
        .expect("asset should be indexed by Project Entity ID");
    assert_eq!(asset_entry.kind(), EntityKind::Asset);
    assert_eq!(
        asset_entry.record_path(),
        Path::new("assets/asset-chair-001/asset.json")
    );

    let chair_entry = snapshot
        .index()
        .entity("chair-instance-001")
        .expect("genericObject should be indexed by Project Entity ID");
    assert_eq!(
        chair_entry.asset_references(),
        &["asset-chair-001".to_string()]
    );

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert!(
        report.is_success(),
        "expected fixture validation to succeed, got {:?}",
        report.diagnostics()
    );
}

#[test]
fn validation_reports_missing_generic_object_asset_references() {
    assert_invalid_fixture_reports(
        "invalid-missing-asset-reference",
        "genericObject chair-instance-001 references missing Asset asset-missing",
    );
}

#[test]
fn validation_accepts_wall_and_slab_direct_thickness_and_assembly_ref_variants() {
    let snapshot =
        load_project(fixture_path("valid-thickness-rules")).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(snapshot.objects().len(), 4);
    assert_eq!(report.status(), ValidationStatus::Valid);
    assert!(
        report.is_success(),
        "expected fixture validation to succeed, got {:?}",
        report.diagnostics()
    );
}

#[test]
fn validation_reports_invalid_wall_and_slab_thickness_rules() {
    let snapshot =
        load_project(fixture_path("invalid-thickness-rules")).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    let messages = report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.path().map(Path::to_path_buf),
                diagnostic.message().to_string(),
            )
        })
        .collect::<Vec<_>>();

    assert!(messages.contains(&(
        Some(PathBuf::from("objects/wall-both-001/object.json")),
        "wall wall-both-001 must declare exactly one of parameters.thickness or parameters.assemblyRef".to_string(),
    )));
    assert!(messages.contains(&(
        Some(PathBuf::from("objects/wall-missing-001/object.json")),
        "wall wall-missing-001 must declare exactly one of parameters.thickness or parameters.assemblyRef".to_string(),
    )));
    assert!(messages.contains(&(
        Some(PathBuf::from("objects/wall-negative-001/object.json")),
        "wall wall-negative-001 parameters.thickness must be greater than zero".to_string(),
    )));
    assert!(messages.contains(&(
        Some(PathBuf::from("objects/slab-both-001/object.json")),
        "slab slab-both-001 must declare exactly one of parameters.thickness or parameters.assemblyRef".to_string(),
    )));
    assert!(messages.contains(&(
        Some(PathBuf::from("objects/slab-missing-001/object.json")),
        "slab slab-missing-001 must declare exactly one of parameters.thickness or parameters.assemblyRef".to_string(),
    )));
    assert!(messages.contains(&(
        Some(PathBuf::from("objects/slab-zero-001/object.json")),
        "slab slab-zero-001 parameters.thickness must be greater than zero".to_string(),
    )));
}

#[test]
fn project_kernel_interface_loads_view_documentation_and_provenance() {
    let snapshot =
        load_project(fixture_path("valid-view-documentation")).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(snapshot.views().len(), 1);
    let view = &snapshot.views()[0];
    assert_eq!(view.id(), "view-ground-plan");
    assert_eq!(view.view_type(), "plan");
    assert_eq!(
        view.record_path(),
        Path::new("views/view-ground-plan/view.json")
    );
    assert_eq!(
        view.dependency_references(),
        &["storey-ground".to_string(), "wall-001".to_string()]
    );

    assert_eq!(snapshot.annotation_objects().len(), 1);
    let annotation = &snapshot.annotation_objects()[0];
    assert_eq!(annotation.id(), "annotation-wall-dimension");
    assert_eq!(annotation.view_reference(), Some("view-ground-plan"));
    assert_eq!(annotation.related_object_reference(), Some("wall-001"));
    assert_eq!(
        annotation.record_path(),
        Path::new("views/view-ground-plan/annotations/annotation-wall-dimension.json")
    );

    assert_eq!(snapshot.view_overrides().len(), 1);
    let view_override = &snapshot.view_overrides()[0];
    assert_eq!(view_override.id(), "override-wall-graphics");
    assert_eq!(view_override.view_reference(), Some("view-ground-plan"));
    assert_eq!(view_override.related_object_reference(), Some("wall-001"));

    assert_eq!(snapshot.provenance_logs().len(), 1);
    assert_eq!(
        snapshot.provenance_logs()[0].record_path(),
        Path::new("provenance.jsonl")
    );

    let view_entry = snapshot
        .index()
        .entity("view-ground-plan")
        .expect("view should be indexed by Project Entity ID");
    assert_eq!(view_entry.kind(), EntityKind::View);
    assert_eq!(
        view_entry.dependency_references(),
        &["storey-ground".to_string(), "wall-001".to_string()]
    );

    let annotation_entry = snapshot
        .index()
        .entity("annotation-wall-dimension")
        .expect("annotation should be indexed by Project Entity ID");
    assert_eq!(annotation_entry.kind(), EntityKind::AnnotationObject);
    assert_eq!(annotation_entry.view_reference(), Some("view-ground-plan"));
    assert_eq!(
        annotation_entry.dependency_references(),
        &["wall-001".to_string()]
    );

    let override_entry = snapshot
        .index()
        .entity("override-wall-graphics")
        .expect("view override should be indexed by Project Entity ID");
    assert_eq!(override_entry.kind(), EntityKind::ViewOverride);
    assert_eq!(override_entry.view_reference(), Some("view-ground-plan"));
    assert_eq!(
        override_entry.dependency_references(),
        &["wall-001".to_string()]
    );

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert!(
        report.is_success(),
        "expected fixture validation to succeed, got {:?}",
        report.diagnostics()
    );
}

#[test]
fn validation_reports_stale_documentation_as_warnings() {
    let snapshot =
        load_project(fixture_path("stale-documentation-warning")).expect("fixture should load");
    let report = validate_project(&snapshot);
    let messages = diagnostic_messages(&report);

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert!(report.is_success());
    assert!(
        messages.contains(&(
            ValidationSeverity::Warning,
            Some(PathBuf::from(
                "views/view-ground-plan/annotations/annotation-stale-wall-note.json"
            )),
            "annotation annotation-stale-wall-note is stale: related 3D Object wall-001 changed"
                .to_string(),
        ))
    );
    assert!(messages.contains(&(
        ValidationSeverity::Warning,
        Some(PathBuf::from(
            "views/view-ground-plan/overrides/override-stale-wall-graphics.json"
        )),
        "view override override-stale-wall-graphics is stale: related 3D Object wall-001 changed"
            .to_string(),
    )));
}

#[test]
fn validation_reports_orphaned_documentation_as_warnings() {
    let snapshot =
        load_project(fixture_path("orphaned-documentation-warning")).expect("fixture should load");
    let report = validate_project(&snapshot);
    let messages = diagnostic_messages(&report);

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert!(report.is_success());
    assert!(messages.contains(&(
        ValidationSeverity::Warning,
        Some(PathBuf::from(
            "views/view-ground-plan/annotations/annotation-orphaned-door-note.json"
        )),
        "annotation annotation-orphaned-door-note is orphaned: related 3D Object door-missing is missing"
            .to_string(),
    )));
    assert!(messages.contains(&(
        ValidationSeverity::Warning,
        Some(PathBuf::from(
            "views/view-ground-plan/overrides/override-orphaned-window-graphics.json"
        )),
        "view override override-orphaned-window-graphics is orphaned: related 3D Object window-missing is missing"
            .to_string(),
    )));
}

#[test]
fn project_record_path_formatting_uses_forward_slashes_for_cli_output() {
    let path = PathBuf::from("objects")
        .join("wall-001")
        .join("object.json");

    assert_eq!(
        format_project_record_path(&path),
        "objects/wall-001/object.json"
    );
}

fn minimal_fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/minimal-valid-project")
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn assert_invalid_fixture_reports(fixture_name: &str, expected_message: &str) {
    let snapshot = load_project(fixture_path(fixture_name)).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert!(
        report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message() == expected_message),
        "expected diagnostic {:?}, got {:?}",
        expected_message,
        report.diagnostics()
    );
}

fn diagnostic_messages(
    report: &project_kernel::ValidationReport,
) -> Vec<(ValidationSeverity, Option<PathBuf>, String)> {
    report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.severity(),
                diagnostic.path().map(Path::to_path_buf),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}
