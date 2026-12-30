use std::path::Path;

use project_kernel::{
    CadAttributeKind, ChangeOperation, EntityKind, ProjectKernelError, ValidationReport,
    ValidationSeverity, ValidationStatus, derive_project_outputs, format_project_record_path,
    load_project, summarize_project_change, validate_project, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn diagnostic_tuples(
    report: &ValidationReport,
) -> Vec<(ValidationSeverity, Option<&Path>, Option<&str>, &str)> {
    report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.severity(),
                diagnostic.path(),
                diagnostic.project_entity_id(),
                diagnostic.message(),
            )
        })
        .collect()
}

#[test]
fn malformed_json_retains_exact_raw_evidence_but_has_no_projections_or_index_entries() {
    let fixture = ProjectFixture::new();
    let malformed = " \r\n{\"id\":\"raw-only\",\n  broken\n";
    let paths = [
        "assets/chair/asset.json",
        "cad/layers.json",
        "objects/wall-001/object.json",
        "project.json",
        "storeys.json",
        "unknown.json",
        "views/plan/annotations/note.json",
        "views/plan/overrides/graphics.json",
        "views/plan/view.json",
    ];
    for path in paths {
        fixture.write(path, malformed);
    }
    let snapshot = load_project(fixture.path()).expect("malformed JSON is not a loading error");
    assert_eq!(snapshot.record_count(), 9);
    for path in paths {
        let record = snapshot.record(path).unwrap();
        assert_eq!(record.text(), malformed);
        assert!(record.json().is_none(), "{path}");
    }
    assert!(snapshot.project_metadata().is_none());
    assert!(snapshot.storeys().is_empty());
    assert!(snapshot.assets().is_empty());
    assert!(snapshot.objects().is_empty());
    assert!(snapshot.views().is_empty());
    assert!(snapshot.annotation_objects().is_empty());
    assert!(snapshot.view_overrides().is_empty());
    assert_eq!(snapshot.index().entities().count(), 0);
    assert!(snapshot.index().entity("raw-only").is_none());
    assert!(snapshot.index().entity("wall-001").is_none());

    let report = validate_project(&snapshot);
    assert_eq!(report.status(), ValidationStatus::Invalid);
    // Existing required paths still count as present. Only parsing errors remain,
    // including the unrecognized JSON path, in sorted record order without IDs.
    assert_eq!(
        diagnostic_tuples(&report),
        paths.map(|path| (
            ValidationSeverity::Error,
            Some(Path::new(path)),
            None,
            "Project Record must contain valid JSON",
        ))
    );
}

#[test]
fn jsonl_content_is_not_json_validated_and_provenance_counts_nonblank_lines() {
    let fixture = ProjectFixture::new();
    fixture.write("provenance.jsonl", "\nnot JSON\n \t\n{\"id\":\"run\"}\n");
    fixture.write("unknown.jsonl", "also not JSON\n");
    let snapshot = load_project(fixture.path()).unwrap();
    assert!(
        snapshot
            .record("provenance.jsonl")
            .unwrap()
            .json()
            .is_none()
    );
    assert!(snapshot.record("unknown.jsonl").unwrap().json().is_none());
    assert_eq!(snapshot.provenance_logs().len(), 1);
    assert_eq!(snapshot.provenance_logs()[0].entry_count(), 2);
    assert!(validate_project(&snapshot).diagnostics().is_empty());
}

#[test]
fn missing_ids_skip_projections_while_raw_records_still_receive_validation() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "project.json",
        r#"{"recordSchemaVersion":1,"type":"formwerkProject"}"#,
    );
    fixture.write("storeys.json", r#"{"id":"collection-evidence","recordSchemaVersion":1,"type":"storeyCollection","storeys":[{"name":"No ID","elevation":3}]}"#);
    fixture.write(
        "objects/wall-001/object.json",
        r#"{"recordSchemaVersion":1}"#,
    );
    fixture.write(
        "assets/chair/asset.json",
        r#"{"recordSchemaVersion":1,"type":"importedAsset"}"#,
    );
    fixture.write(
        "cad/layers.json",
        r#"{"recordSchemaVersion":1,"entries":[{"name":"No ID","visible":true}]}"#,
    );
    fixture.write(
        "views/plan/view.json",
        r#"{"recordSchemaVersion":1,"type":"view","viewType":"plan"}"#,
    );
    fixture.write(
        "views/plan/annotations/note.json",
        r#"{"recordSchemaVersion":1,"type":"annotationObject","annotationType":"text"}"#,
    );
    fixture.write(
        "views/plan/overrides/graphics.json",
        r#"{"recordSchemaVersion":1,"type":"viewOverride","overrideType":"graphical"}"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(snapshot.record_count(), 8);
    assert!(
        snapshot
            .records()
            .iter()
            .all(|record| record.json().is_some())
    );
    assert!(snapshot.project_metadata().is_none());
    assert!(snapshot.storeys().is_empty());
    assert!(snapshot.assets().is_empty());
    assert!(snapshot.objects().is_empty());
    assert!(snapshot.views().is_empty());
    assert!(snapshot.annotation_objects().is_empty());
    assert!(snapshot.view_overrides().is_empty());
    assert_eq!(snapshot.index().entities().count(), 0);
    assert!(snapshot.index().entity("collection-evidence").is_none());
    let report = validate_project(&snapshot);
    assert!(!report.is_success());
    // The collection's top-level raw ID is diagnostic fallback evidence, not a
    // projected Storey or index entry. Diagnostics follow rule order, not path order.
    use ValidationSeverity::Error;
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                Error,
                Some(Path::new("project.json")),
                None,
                "project.json must contain the id field"
            ),
            (
                Error,
                Some(Path::new("storeys.json")),
                Some("collection-evidence"),
                "Storey records must contain stable id fields"
            ),
            (
                Error,
                Some(Path::new("cad/layers.json")),
                None,
                "Layer entries in cad/layers.json must contain stable id fields"
            ),
            (
                Error,
                Some(Path::new("assets/chair/asset.json")),
                None,
                "assets/chair/asset.json must contain the id field"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                None,
                "3D Object records must contain stable id fields"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                None,
                "3D Object <unknown> must declare layerRef"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                None,
                "3D Object records must contain a type field"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                None,
                "3D Object records must contain a role field"
            ),
            (
                Error,
                Some(Path::new("views/plan/view.json")),
                None,
                "views/plan/view.json must contain the id field"
            ),
            (
                Error,
                Some(Path::new("views/plan/annotations/note.json")),
                None,
                "views/plan/annotations/note.json must contain the id field"
            ),
            (
                Error,
                Some(Path::new("views/plan/overrides/graphics.json")),
                None,
                "views/plan/overrides/graphics.json must contain the id field"
            ),
        ]
    );
}

#[test]
fn retained_projections_default_missing_fields_without_implying_successful_validation() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "project.json",
        r#"{"id":"project-minimal","recordSchemaVersion":1,"type":"formwerkProject"}"#,
    );
    fixture.write("storeys.json", r#"{"recordSchemaVersion":1,"type":"storeyCollection","storeys":[{"id":"storey-ground"},{"id":"storey-wrong-types","name":42,"elevation":"3.5"}]}"#);
    fixture.write(
        "objects/wall-001/object.json",
        r#"{"id":"wall-001","recordSchemaVersion":1}"#,
    );
    fixture.write(
        "assets/chair/asset.json",
        r#"{"id":"chair","recordSchemaVersion":1,"type":"importedAsset"}"#,
    );
    fixture.write(
        "views/plan/view.json",
        r#"{"id":"plan","recordSchemaVersion":1,"type":"view"}"#,
    );
    fixture.write(
        "views/plan/annotations/note.json",
        r#"{"id":"note","recordSchemaVersion":1,"type":"annotationObject"}"#,
    );
    fixture.write(
        "views/plan/overrides/graphics.json",
        r#"{"id":"graphics","recordSchemaVersion":1,"type":"viewOverride"}"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(snapshot.project_metadata().unwrap().name(), "");
    assert_eq!(
        snapshot
            .storeys()
            .iter()
            .map(|storey| (
                storey.id(),
                storey.name(),
                storey.elevation(),
                storey.record_path()
            ))
            .collect::<Vec<_>>(),
        [
            ("storey-ground", "", 0.0, Path::new("storeys.json")),
            ("storey-wrong-types", "", 0.0, Path::new("storeys.json")),
        ]
    );
    let object = &snapshot.objects()[0];
    assert_eq!(object.id(), "wall-001");
    assert_eq!(object.object_type(), "");
    assert_eq!(object.role(), "");
    assert_eq!(object.name(), None);
    assert!(object.storey_references().is_empty());
    assert_eq!(object.host_reference(), None);
    assert!(object.asset_references().is_empty());
    assert_eq!(snapshot.assets()[0].name(), None);
    let view = &snapshot.views()[0];
    assert_eq!(view.view_type(), "");
    assert_eq!(view.name(), None);
    assert!(view.dependency_references().is_empty());
    let annotation = &snapshot.annotation_objects()[0];
    assert_eq!(annotation.annotation_type(), "");
    assert_eq!(annotation.view_reference(), None);
    assert_eq!(annotation.related_object_reference(), None);
    let view_override = &snapshot.view_overrides()[0];
    assert_eq!(view_override.override_type(), "");
    assert_eq!(view_override.view_reference(), None);
    assert_eq!(view_override.related_object_reference(), None);
    assert_eq!(
        snapshot
            .index()
            .entities()
            .map(|entry| (entry.id(), entry.kind()))
            .collect::<Vec<_>>(),
        [
            ("chair", EntityKind::Asset),
            ("graphics", EntityKind::ViewOverride),
            (
                "layer-001",
                EntityKind::CadAttribute(CadAttributeKind::Layer)
            ),
            ("note", EntityKind::AnnotationObject),
            ("plan", EntityKind::View),
            ("project-minimal", EntityKind::Project),
            ("storey-ground", EntityKind::Storey),
            ("storey-wrong-types", EntityKind::Storey),
            ("wall-001", EntityKind::Object3d),
        ]
    );
    // Defaults belong to projections; loading does not fill in the raw JSON.
    assert!(
        snapshot
            .record("objects/wall-001/object.json")
            .unwrap()
            .json()
            .unwrap()
            .get("type")
            .is_none()
    );
    let report = validate_project(&snapshot);
    assert_eq!(report.status(), ValidationStatus::Invalid);
    use ValidationSeverity::Error;
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                Error,
                Some(Path::new("storeys.json")),
                Some("storey-ground"),
                "Storey storey-ground must have a name that is not blank"
            ),
            (
                Error,
                Some(Path::new("storeys.json")),
                Some("storey-ground"),
                "Storey storey-ground elevation must be a finite number"
            ),
            (
                Error,
                Some(Path::new("storeys.json")),
                Some("storey-wrong-types"),
                "Storey storey-wrong-types must have a name that is not blank"
            ),
            (
                Error,
                Some(Path::new("storeys.json")),
                Some("storey-wrong-types"),
                "Storey storey-wrong-types elevation must be a finite number"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "3D Object wall-001 must declare layerRef"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "3D Object records must contain a type field"
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "3D Object records must contain a role field"
            ),
            (
                Error,
                Some(Path::new("views/plan/view.json")),
                Some("plan"),
                "views/plan/view.json must contain the viewType field"
            ),
            (
                Error,
                Some(Path::new("views/plan/annotations/note.json")),
                Some("note"),
                "views/plan/annotations/note.json must contain the annotationType field"
            ),
            (
                Error,
                Some(Path::new("views/plan/overrides/graphics.json")),
                Some("graphics"),
                "views/plan/overrides/graphics.json must contain the overrideType field"
            ),
            (
                ValidationSeverity::Warning,
                Some(Path::new("views/plan/overrides/graphics.json")),
                Some("graphics"),
                "View Override graphics names no component in targetObjectRef, so it changes nothing"
            ),
        ]
    );
}

#[test]
fn incomplete_snapshot_can_be_summarized_and_derived_with_the_missing_projection_omitted() {
    let fixture = ProjectFixture::new();
    let wall_text =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json")).unwrap();
    fixture.write(
        "objects/wall-lost/object.json",
        wall_text.replace("wall-001", "wall-lost"),
    );
    let before = load_project(fixture.path()).unwrap();
    assert!(validate_project(&before).is_success());

    fixture.write(
        "objects/wall-lost/object.json",
        "{\"id\":\"wall-lost\", broken\n",
    );
    let after = load_project(fixture.path()).unwrap();
    assert!(!validate_project(&after).is_success());
    assert!(after.record("objects/wall-lost/object.json").is_some());
    assert!(after.index().entity("wall-lost").is_none());
    // Losing a projection is reported as a deletion, even though its raw record
    // still exists. The deletion uses the valid before-side diagnostic context.
    let summary = summarize_project_change(&before, &after);
    assert_eq!(summary.entries().len(), 1);
    let entry = &summary.entries()[0];
    assert_eq!(entry.entity_id(), "wall-lost");
    assert_eq!(entry.entity_kind(), EntityKind::Object3d);
    assert_eq!(entry.operation(), ChangeOperation::Deleted);
    assert_eq!(entry.summary(), "Deleted 3D Object wall-lost");
    assert_eq!(entry.validation_status(), ValidationStatus::Valid);
    assert!(entry.warning_references().is_empty());
    assert_eq!(
        entry.record_paths().before(),
        Some(Path::new("objects/wall-lost/object.json"))
    );
    assert_eq!(entry.record_paths().after(), None);

    let outputs = derive_project_outputs(&after);
    assert_eq!(outputs.bounding_geometry().len(), 1);
    assert_eq!(outputs.bounding_geometry()[0].entity_id(), "wall-001");
    assert_eq!(
        outputs.bounding_geometry()[0].bounding_box().min(),
        &[0.0, -0.12, 0.0]
    );
    assert_eq!(
        outputs.bounding_geometry()[0].bounding_box().max(),
        &[4.0, 0.12, 2.8]
    );
    assert_eq!(outputs.quantity_summaries().len(), 1);
    assert_eq!(outputs.quantity_summaries()[0].entity_id(), "wall-001");
    assert_eq!(outputs.quantity_summaries()[0].quantity("count"), Some(1.0));
    assert_eq!(
        outputs.quantity_summaries()[0].quantity("volume"),
        Some(2.688)
    );
    assert!(outputs.generated_view_geometry().is_empty());
}

#[test]
fn non_directory_missing_path_and_invalid_utf8_are_loading_errors() {
    let fixture = ProjectFixture::new();
    let file_path = fixture.path().join("project.json");
    for result in [
        load_project(&file_path).map(|_| ()),
        validate_project_path(&file_path).map(|_| ()),
    ] {
        match result.unwrap_err() {
            ProjectKernelError::NotDirectory { path } => assert_eq!(path, file_path),
            error => panic!("expected NotDirectory, got {error:?}"),
        }
    }
    let missing_path = fixture.path().join("missing-project");
    match load_project(&missing_path).unwrap_err() {
        ProjectKernelError::ReadPath { path, source } => {
            assert_eq!(path, missing_path);
            assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
        }
        error => panic!("expected ReadPath for absent input, got {error:?}"),
    }
    // Invalid UTF-8 fails read_to_string deterministically on macOS and Windows;
    // no permissions, symlinks, races, or special devices are needed.
    fixture.write("objects/wall-001/object.json", [0xff]);
    for result in [
        load_project(fixture.path()).map(|_| ()),
        validate_project_path(fixture.path()).map(|_| ()),
    ] {
        match result.unwrap_err() {
            ProjectKernelError::ReadPath { path, source } => {
                assert_eq!(path, fixture.path().join("objects/wall-001/object.json"));
                assert_eq!(source.kind(), std::io::ErrorKind::InvalidData);
            }
            error => panic!("expected ReadPath for invalid UTF-8, got {error:?}"),
        }
    }
}

#[test]
fn discovers_sorted_records_and_classifies_paths_without_treating_every_record_as_an_entity() {
    let fixture = ProjectFixture::new();
    // Deliberately create records in reverse order, independently of discovery order.
    let records = [
        ("assets/chair/asset.json", "chair", Some(EntityKind::Asset)),
        ("assets/chair/other.json", "asset-lookalike", None),
        ("assets/deep/chair/asset.json", "deep-asset", None),
        ("nested/project.json", "nested-project", None),
        ("nested/storeys.json", "nested-storeys", None),
        ("objects/deep/child/object.json", "deep-object", None),
        ("objects/loose.json", "loose-object", None),
        (
            "objects/wall-001/child.json",
            "child",
            Some(EntityKind::Object3d),
        ),
        (
            "views/plan/annotations/note.json",
            "note",
            Some(EntityKind::AnnotationObject),
        ),
        ("views/plan/deep/view.json", "deep-view", None),
        ("views/plan/other.json", "view-lookalike", None),
        (
            "views/plan/overrides/graphics.json",
            "graphics",
            Some(EntityKind::ViewOverride),
        ),
        ("views/plan/view.json", "plan", Some(EntityKind::View)),
        ("z-unknown.json", "unknown", None),
    ];
    for (path, id, _) in records.iter().rev() {
        fixture.write(path, format!(r#"{{"id":"{id}"}}"#));
    }
    for path in [
        ".cache/objects/cached/object.json",
        ".cache/provenance.jsonl",
        "objects/wall-001/.cache/nested/sentinel.json",
    ] {
        fixture.write(path, r#"{"id":"cache-sentinel"}"#);
        assert!(
            fixture.path().join(path).is_file(),
            "cache sentinel must exist"
        );
    }
    fixture.write("ignored.JSON", "not JSON");
    fixture.write("ignored.txt", "not JSON");
    // JSONL is retained as text, even when its content is a valid JSON object.
    fixture.write(
        "objects/wall-001/unprojected.jsonl",
        r#"{"id":"jsonl-object"}"#,
    );
    fixture.write(
        "provenance.jsonl",
        "{\"id\":\"run-1\"}\n\n not JSON\n  \t\n",
    );
    fixture.write("provenance/nested/runs.jsonl", "{\"id\":\"run-2\"}\n");
    fixture.write("unknown.jsonl", "not JSON either\n");

    let snapshot = load_project(fixture.path()).expect("records should load");
    assert_eq!(snapshot.root(), fixture.path());
    assert_eq!(
        snapshot
            .records()
            .iter()
            .map(|record| format_project_record_path(record.relative_path()))
            .collect::<Vec<_>>(),
        [
            "assets/chair/asset.json",
            "assets/chair/other.json",
            "assets/deep/chair/asset.json",
            "cad/layers.json",
            "nested/project.json",
            "nested/storeys.json",
            "objects/deep/child/object.json",
            "objects/loose.json",
            "objects/wall-001/child.json",
            "objects/wall-001/object.json",
            "objects/wall-001/unprojected.jsonl",
            "project.json",
            "provenance/nested/runs.jsonl",
            "provenance.jsonl",
            "storeys.json",
            "unknown.jsonl",
            "views/plan/annotations/note.json",
            "views/plan/deep/view.json",
            "views/plan/other.json",
            "views/plan/overrides/graphics.json",
            "views/plan/view.json",
            "z-unknown.json",
        ]
    );
    assert_eq!(snapshot.record_count(), 22);
    for (path, id, kind) in records {
        let record = snapshot
            .record(path)
            .expect("JSON record should be retained");
        assert_eq!(record.json().unwrap()["id"], id);
        assert_eq!(
            snapshot.index().entity(id).map(|entry| entry.kind()),
            kind,
            "{path}"
        );
        if let Some(entry) = snapshot.index().entity(id) {
            assert_eq!(entry.record_path(), Path::new(path));
        }
    }
    assert_eq!(
        snapshot
            .objects()
            .iter()
            .map(|object| object.id())
            .collect::<Vec<_>>(),
        ["child", "wall-001"]
    );
    assert_eq!(
        snapshot
            .assets()
            .iter()
            .map(|asset| asset.id())
            .collect::<Vec<_>>(),
        ["chair"]
    );
    assert_eq!(
        snapshot
            .views()
            .iter()
            .map(|view| view.id())
            .collect::<Vec<_>>(),
        ["plan"]
    );
    assert_eq!(
        snapshot
            .annotation_objects()
            .iter()
            .map(|annotation| annotation.id())
            .collect::<Vec<_>>(),
        ["note"]
    );
    assert_eq!(
        snapshot
            .view_overrides()
            .iter()
            .map(|view_override| view_override.id())
            .collect::<Vec<_>>(),
        ["graphics"]
    );
    assert_eq!(snapshot.project_metadata().unwrap().id(), "project-minimal");
    assert_eq!(snapshot.storeys().len(), 1);
    assert!(snapshot.index().entity("cache-sentinel").is_none());
    assert!(snapshot.index().entity("jsonl-object").is_none());
    for path in [
        "objects/wall-001/unprojected.jsonl",
        "provenance.jsonl",
        "provenance/nested/runs.jsonl",
        "unknown.jsonl",
    ] {
        assert!(snapshot.record(path).unwrap().json().is_none());
    }
    assert_eq!(
        snapshot.record("provenance.jsonl").unwrap().text(),
        "{\"id\":\"run-1\"}\n\n not JSON\n  \t\n"
    );
    assert_eq!(
        snapshot
            .provenance_logs()
            .iter()
            .map(|log| (
                format_project_record_path(log.record_path()),
                log.entry_count()
            ))
            .collect::<Vec<_>>(),
        [
            ("provenance/nested/runs.jsonl".to_string(), 1),
            ("provenance.jsonl".to_string(), 2)
        ]
    );
}
