//! Compatibility coverage for issue #29 through loaded snapshots and Change Entries.

use std::fs;
use std::path::Path;

use project_kernel::{
    ChangeEntry, ChangeOperation, ChangeSummary, EntityKind, ValidationSeverity, ValidationStatus,
    load_project, summarize_project_change, validate_project,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_PATH: &str = "objects/wall-001/object.json";
const WALL: &str =
    include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");
const STOREYS: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {"id": "storey-ground", "name": "Ground Storey", "elevation": 0.0},
    {"id": "storey-upper", "name": "Upper Storey", "elevation": 3.0}
  ]
}"#;
const ANNOTATION_PATH: &str = "views/view-ground-plan/annotations/annotation-note.json";

fn documentation_fixture() -> ProjectFixture {
    let fixture = shared_storey_fixture();
    fixture.write(
        "views/view-ground-plan/view.json",
        include_str!("../../../fixtures/valid-view-documentation/views/view-ground-plan/view.json"),
    );
    fixture
}

fn annotation(schema_version: i32, reason: &str) -> String {
    json!({
        "id": "annotation-note",
        "recordSchemaVersion": schema_version,
        "type": "annotationObject",
        "annotationType": "label",
        "references": {"viewRef": "view-ground-plan", "relatedObjectRef": "wall-001"},
        "status": {"state": "stale", "reason": reason},
        "parameters": {"text": "Wall note"}
    })
    .to_string()
}

fn warnings(entry: &ChangeEntry) -> Vec<(&Path, &str)> {
    entry
        .warning_references()
        .iter()
        .map(|warning| (warning.record_path(), warning.message()))
        .collect()
}

fn shared_storey_fixture() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write("storeys.json", STOREYS);
    fixture
}

fn entry<'a>(summary: &'a ChangeSummary, id: &str) -> &'a ChangeEntry {
    summary
        .entries()
        .iter()
        .find(|entry| entry.entity_id() == id)
        .unwrap_or_else(|| panic!("expected Change Entry for {id}, got {summary:?}"))
}

fn paths(entry: &ChangeEntry) -> (Option<&Path>, Option<&Path>) {
    (entry.record_paths().before(), entry.record_paths().after())
}

#[test]
fn identical_loaded_snapshots_have_no_change_entries() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    let after = load_project(fixture.path()).unwrap();

    let summary = summarize_project_change(&before, &after);
    assert!(summary.is_empty());
    assert!(summary.entries().is_empty());
}

#[test]
fn object_formatting_alone_is_an_update_even_when_parsed_json_is_identical() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    fixture.write(WALL_PATH, format!("\n{WALL}\n"));
    let after = load_project(fixture.path()).unwrap();
    assert_eq!(
        before.record(WALL_PATH).unwrap().json(),
        after.record(WALL_PATH).unwrap().json()
    );
    assert_ne!(
        before.record(WALL_PATH).unwrap().text(),
        after.record(WALL_PATH).unwrap().text()
    );

    let summary = summarize_project_change(&before, &after);
    assert_eq!(summary.entries().len(), 1);
    let wall = entry(&summary, "wall-001");
    assert_eq!(wall.entity_kind(), EntityKind::Object3d);
    assert_eq!(wall.operation(), ChangeOperation::Updated);
    assert_eq!(wall.summary(), "Updated 3D Object wall-001");
    assert_eq!(wall.validation_status(), ValidationStatus::Valid);
    assert!(wall.warning_references().is_empty());
    assert_eq!(
        paths(wall),
        (Some(Path::new(WALL_PATH)), Some(Path::new(WALL_PATH)))
    );
}

#[test]
fn storey_formatting_and_unprojected_fields_do_not_produce_change_entries() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    fixture.write("storeys.json", format!("\n{STOREYS}\n"));
    let formatted = load_project(fixture.path()).unwrap();
    assert!(summarize_project_change(&before, &formatted).is_empty());

    fixture.write(
        "storeys.json",
        STOREYS.replace(
            "\"elevation\": 3.0",
            "\"elevation\": 3.0, \"description\": \"Ignored note\"",
        ),
    );
    let after = load_project(fixture.path()).unwrap();
    assert_ne!(
        before.record("storeys.json").unwrap().text(),
        after.record("storeys.json").unwrap().text()
    );
    assert_eq!(before.storeys(), after.storeys());
    assert!(validate_project(&after).is_success());
    assert!(summarize_project_change(&before, &after).is_empty());
}

#[test]
fn editing_one_storey_in_a_shared_record_updates_only_that_project_entity() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    // A new elevation would also change the derived Storey height of the one below.
    fixture.write(
        "storeys.json",
        STOREYS.replace("Upper Storey", "Upper Storey Revised"),
    );
    let after = load_project(fixture.path()).unwrap();

    let summary = summarize_project_change(&before, &after);
    assert_eq!(summary.entries().len(), 1);
    let upper = entry(&summary, "storey-upper");
    assert_eq!(upper.entity_kind(), EntityKind::Storey);
    assert_eq!(upper.operation(), ChangeOperation::Updated);
    assert_eq!(upper.summary(), "Updated Storey storey-upper");
    assert_eq!(upper.validation_status(), ValidationStatus::Valid);
    assert!(upper.warning_references().is_empty());
    assert_eq!(
        paths(upper),
        (
            Some(Path::new("storeys.json")),
            Some(Path::new("storeys.json"))
        )
    );
}

#[test]
fn ambiguous_shared_record_errors_attach_by_path_to_each_changed_storey() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    fixture.write(
        "storeys.json",
        STOREYS.replace("\"recordSchemaVersion\": 1", "\"recordSchemaVersion\": 2"),
    );
    let record_only = load_project(fixture.path()).unwrap();
    // A record-level error alone does not change either Storey projection.
    assert!(summarize_project_change(&before, &record_only).is_empty());

    for (renamed, expected_ids) in [
        (
            STOREYS.replace("Upper Storey", "Upper Revised"),
            vec!["storey-upper"],
        ),
        (
            STOREYS.replace("Storey\"", "Revised\""),
            vec!["storey-ground", "storey-upper"],
        ),
    ] {
        fixture.write(
            "storeys.json",
            renamed.replace("\"recordSchemaVersion\": 1", "\"recordSchemaVersion\": 2"),
        );
        let after = load_project(fixture.path()).unwrap();
        let report = validate_project(&after);
        assert_eq!(report.status(), ValidationStatus::Invalid);
        assert_eq!(report.diagnostics().len(), 1);
        let diagnostic = &report.diagnostics()[0];
        assert_eq!(diagnostic.severity(), ValidationSeverity::Error);
        assert_eq!(diagnostic.path(), Some(Path::new("storeys.json")));
        assert_eq!(diagnostic.project_entity_id(), None);
        assert_eq!(
            diagnostic.message(),
            "storeys.json recordSchemaVersion must be integer 1"
        );

        let summary = summarize_project_change(&before, &after);
        assert_eq!(
            summary
                .entries()
                .iter()
                .map(ChangeEntry::entity_id)
                .collect::<Vec<_>>(),
            expected_ids
        );
        for changed in summary.entries() {
            assert_eq!(changed.operation(), ChangeOperation::Updated);
            assert_eq!(changed.entity_kind(), EntityKind::Storey);
            assert_eq!(changed.validation_status(), ValidationStatus::Invalid);
            assert!(changed.warning_references().is_empty());
            assert_eq!(
                paths(changed),
                (
                    Some(Path::new("storeys.json")),
                    Some(Path::new("storeys.json"))
                )
            );
        }
    }
}

#[test]
fn same_id_record_moves_are_updates_with_both_paths_even_without_text_changes() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    let moved_path = "objects/relocated/wall-001.json";
    fixture.write(moved_path, WALL);
    fs::remove_file(fixture.path().join(WALL_PATH)).unwrap();
    let after = load_project(fixture.path()).unwrap();
    assert_eq!(
        before.record(WALL_PATH).unwrap().text(),
        after.record(moved_path).unwrap().text()
    );

    let summary = summarize_project_change(&before, &after);
    assert_eq!(summary.entries().len(), 1);
    let wall = entry(&summary, "wall-001");
    assert_eq!(wall.entity_kind(), EntityKind::Object3d);
    assert_eq!(wall.operation(), ChangeOperation::Updated);
    assert_eq!(wall.summary(), "Updated 3D Object wall-001");
    assert_eq!(wall.validation_status(), ValidationStatus::Valid);
    assert!(wall.warning_references().is_empty());
    assert_eq!(
        paths(wall),
        (Some(Path::new(WALL_PATH)), Some(Path::new(moved_path)))
    );
}

#[test]
fn same_id_entity_kind_changes_use_the_after_kind_and_are_updates_in_both_directions() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    // Keep the same raw bytes at a differently classified path. The invalid
    // View projection is still summarized, using its after-side kind.
    let view_path = "views/wall-001/view.json";
    fixture.write(view_path, WALL);
    fs::remove_file(fixture.path().join(WALL_PATH)).unwrap();
    let after = load_project(fixture.path()).unwrap();
    assert_eq!(
        after.index().entity("wall-001").unwrap().kind(),
        EntityKind::View
    );

    let forward = summarize_project_change(&before, &after);
    assert_eq!(forward.entries().len(), 1);
    let view = entry(&forward, "wall-001");
    assert_eq!(view.entity_kind(), EntityKind::View);
    assert_eq!(view.operation(), ChangeOperation::Updated);
    assert_eq!(view.summary(), "Updated View wall-001");
    assert_eq!(view.validation_status(), ValidationStatus::Invalid);
    assert!(view.warning_references().is_empty());
    assert_eq!(
        paths(view),
        (Some(Path::new(WALL_PATH)), Some(Path::new(view_path)))
    );

    let reverse = summarize_project_change(&after, &before);
    assert_eq!(reverse.entries().len(), 1);
    let wall = entry(&reverse, "wall-001");
    assert_eq!(wall.entity_kind(), EntityKind::Object3d);
    assert_eq!(wall.operation(), ChangeOperation::Updated);
    assert_eq!(wall.summary(), "Updated 3D Object wall-001");
    assert_eq!(wall.validation_status(), ValidationStatus::Valid);
    assert!(wall.warning_references().is_empty());
    assert_eq!(
        paths(wall),
        (Some(Path::new(view_path)), Some(Path::new(WALL_PATH)))
    );
}

#[test]
fn dependency_errors_on_an_unchanged_object_do_not_create_an_entry_for_that_object() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    assert!(validate_project(&before).is_success());
    fixture.write(
        "storeys.json",
        STOREYS.replace("storey-ground", "storey-replacement"),
    );
    let after = load_project(fixture.path()).unwrap();
    let report = validate_project(&after);
    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(report.diagnostics().len(), 1);
    let diagnostic = &report.diagnostics()[0];
    assert_eq!(diagnostic.severity(), ValidationSeverity::Error);
    assert_eq!(diagnostic.project_entity_id(), Some("wall-001"));
    assert_eq!(diagnostic.path(), Some(Path::new(WALL_PATH)));
    assert_eq!(
        diagnostic.message(),
        "baseStorey references missing Storey storey-ground"
    );
    assert_eq!(
        before.record(WALL_PATH).unwrap().text(),
        after.record(WALL_PATH).unwrap().text()
    );

    let summary = summarize_project_change(&before, &after);
    assert_eq!(
        summary
            .entries()
            .iter()
            .map(|entry| (
                entry.entity_id(),
                entry.operation(),
                entry.validation_status(),
                entry.summary()
            ))
            .collect::<Vec<_>>(),
        [
            (
                "storey-replacement",
                ChangeOperation::Created,
                ValidationStatus::Valid,
                "Created Storey storey-replacement"
            ),
            (
                "storey-ground",
                ChangeOperation::Deleted,
                ValidationStatus::Valid,
                "Deleted Storey storey-ground"
            ),
        ]
    );
    assert_eq!(
        paths(entry(&summary, "storey-replacement")),
        (None, Some(Path::new("storeys.json")))
    );
    assert_eq!(
        paths(entry(&summary, "storey-ground")),
        (Some(Path::new("storeys.json")), None)
    );
    assert!(
        summary
            .entries()
            .iter()
            .all(|entry| entry.warning_references().is_empty())
    );
}

#[test]
fn project_only_and_unprojected_record_changes_have_no_change_entries() {
    let fixture = shared_storey_fixture();
    let before = load_project(fixture.path()).unwrap();
    fixture.write(
        "project.json",
        r#"{"id":"project-replacement","recordSchemaVersion":1,"type":"project","name":"Renamed"}"#,
    );
    let project_only = load_project(fixture.path()).unwrap();
    assert_ne!(
        before.project_metadata().unwrap().id(),
        project_only.project_metadata().unwrap().id()
    );
    assert!(summarize_project_change(&before, &project_only).is_empty());

    fixture.write(
        "objects/incomplete/object.json",
        r#"{"recordSchemaVersion":1,"type":"wall"}"#,
    );
    let unprojected = load_project(fixture.path()).unwrap();
    assert!(
        unprojected
            .record("objects/incomplete/object.json")
            .is_some()
    );
    assert_eq!(unprojected.objects().len(), 1);
    assert_eq!(
        validate_project(&unprojected).status(),
        ValidationStatus::Invalid
    );
    assert!(summarize_project_change(&project_only, &unprojected).is_empty());

    fixture.write("objects/incomplete/object.json", "{broken");
    let malformed = load_project(fixture.path()).unwrap();
    assert!(
        malformed
            .record("objects/incomplete/object.json")
            .unwrap()
            .json()
            .is_none()
    );
    assert!(summarize_project_change(&unprojected, &malformed).is_empty());
    fs::remove_file(fixture.path().join("objects/incomplete/object.json")).unwrap();
    let removed = load_project(fixture.path()).unwrap();
    assert!(summarize_project_change(&malformed, &removed).is_empty());
}

#[test]
fn created_and_deleted_entries_select_diagnostics_from_the_side_with_the_entity() {
    for (schema_version, expected_status) in
        [(1, ValidationStatus::Valid), (2, ValidationStatus::Invalid)]
    {
        let fixture = documentation_fixture();
        // The same path already has different errors and a warning, but no
        // Project Entity projection. Those diagnostics must not leak forward.
        fixture.write(
            ANNOTATION_PATH,
            r#"{"status":{"state":"stale","reason":"unprojected record"}}"#,
        );
        let before = load_project(fixture.path()).unwrap();
        assert!(before.annotation_objects().is_empty());
        assert_eq!(
            validate_project(&before).status(),
            ValidationStatus::Invalid
        );
        fixture.write(
            ANNOTATION_PATH,
            annotation(schema_version, "projected record"),
        );
        let after = load_project(fixture.path()).unwrap();

        let created = summarize_project_change(&before, &after);
        assert_eq!(created.entries().len(), 1);
        let note = entry(&created, "annotation-note");
        assert_eq!(note.operation(), ChangeOperation::Created);
        assert_eq!(note.entity_kind(), EntityKind::AnnotationObject);
        assert_eq!(
            note.summary(),
            "Created Annotation Object annotation-note in View view-ground-plan"
        );
        assert_eq!(note.validation_status(), expected_status);
        assert_eq!(
            warnings(note),
            [(
                Path::new(ANNOTATION_PATH),
                "annotation annotation-note is stale: projected record"
            )]
        );
        assert_eq!(paths(note), (None, Some(Path::new(ANNOTATION_PATH))));

        let deleted = summarize_project_change(&after, &before);
        assert_eq!(deleted.entries().len(), 1);
        let note = entry(&deleted, "annotation-note");
        assert_eq!(note.operation(), ChangeOperation::Deleted);
        assert_eq!(note.entity_kind(), EntityKind::AnnotationObject);
        assert_eq!(
            note.summary(),
            "Deleted Annotation Object annotation-note in View view-ground-plan"
        );
        assert_eq!(note.validation_status(), expected_status);
        assert_eq!(
            warnings(note),
            [(
                Path::new(ANNOTATION_PATH),
                "annotation annotation-note is stale: projected record"
            )]
        );
        assert_eq!(paths(note), (Some(Path::new(ANNOTATION_PATH)), None));
    }
}

#[test]
fn updated_entries_replace_before_errors_and_warnings_with_after_diagnostics() {
    let fixture = documentation_fixture();
    fixture.write(ANNOTATION_PATH, annotation(2, "before reason"));
    let before = load_project(fixture.path()).unwrap();
    fixture.write(ANNOTATION_PATH, annotation(1, "after reason"));
    let after = load_project(fixture.path()).unwrap();

    for (source, target, status, message) in [
        (
            &before,
            &after,
            ValidationStatus::Valid,
            "annotation annotation-note is stale: after reason",
        ),
        (
            &after,
            &before,
            ValidationStatus::Invalid,
            "annotation annotation-note is stale: before reason",
        ),
    ] {
        let summary = summarize_project_change(source, target);
        assert_eq!(summary.entries().len(), 1);
        let note = entry(&summary, "annotation-note");
        assert_eq!(note.operation(), ChangeOperation::Updated);
        assert_eq!(note.entity_kind(), EntityKind::AnnotationObject);
        assert_eq!(
            note.summary(),
            "Updated Annotation Object annotation-note in View view-ground-plan"
        );
        assert_eq!(note.validation_status(), status);
        assert_eq!(warnings(note), [(Path::new(ANNOTATION_PATH), message)]);
        assert_eq!(
            paths(note),
            (
                Some(Path::new(ANNOTATION_PATH)),
                Some(Path::new(ANNOTATION_PATH))
            )
        );
    }

    fixture.write(
        ANNOTATION_PATH,
        annotation(1, "after reason").replace("\"stale\"", "\"current\""),
    );
    let cleared = load_project(fixture.path()).unwrap();
    let summary = summarize_project_change(&before, &cleared);
    assert_eq!(summary.entries().len(), 1);
    let note = entry(&summary, "annotation-note");
    assert_eq!(note.operation(), ChangeOperation::Updated);
    assert_eq!(note.validation_status(), ValidationStatus::Valid);
    assert!(note.warning_references().is_empty());
}

#[test]
fn mixed_changes_order_by_operation_then_record_path_then_entity_id() {
    let fixture = shared_storey_fixture();
    fixture.write(
        "assets/z-asset/asset.json",
        r#"{"id":"z-asset","recordSchemaVersion":1,"type":"importedAsset","name":"Before"}"#,
    );
    fixture.write(
        "objects/wall-a-deleted/object.json",
        WALL.replace("wall-001", "wall-a-deleted"),
    );
    // Reverse input order of the deleted and created Storeys deliberately: ties are
    // ordered by identity, not by position within the shared Project Record.
    fixture.write(
        "storeys.json",
        json!({
            "recordSchemaVersion": 1, "type": "storeyCollection",
            "storeys": [
                {"id": "storey-ground", "name": "Ground", "elevation": 0.0},
                {"id": "storey-upper", "name": "Upper", "elevation": 3.0},
                {"id": "storey-z-deleted", "name": "Z", "elevation": 6.0},
                {"id": "storey-a-deleted", "name": "A", "elevation": 9.0}
            ]
        })
        .to_string(),
    );
    let before = load_project(fixture.path()).unwrap();

    fixture.write(
        "assets/z-asset/asset.json",
        r#"{"id":"z-asset","recordSchemaVersion":1,"type":"importedAsset","name":"After"}"#,
    );
    fixture.write(WALL_PATH, WALL.replace("Reference Wall", "Revised Wall"));
    fixture.write(
        "assets/a-created/asset.json",
        r#"{"id":"a-created","recordSchemaVersion":1,"type":"importedAsset"}"#,
    );
    fs::remove_file(fixture.path().join("objects/wall-a-deleted/object.json")).unwrap();
    fixture.write(
        "storeys.json",
        json!({
            "recordSchemaVersion": 1, "type": "storeyCollection",
            "storeys": [
                {"id": "storey-ground", "name": "Ground Revised", "elevation": 0.0},
                {"id": "storey-upper", "name": "Upper Revised", "elevation": 3.0},
                {"id": "storey-z-created", "name": "Z", "elevation": 6.0},
                {"id": "storey-a-created", "name": "A", "elevation": 9.0}
            ]
        })
        .to_string(),
    );
    let after = load_project(fixture.path()).unwrap();
    assert!(validate_project(&before).is_success());
    assert!(validate_project(&after).is_success());

    let summary = summarize_project_change(&before, &after);
    use ChangeOperation::{Created, Deleted, Updated};
    assert_eq!(
        summary
            .entries()
            .iter()
            .map(|entry| (entry.operation(), entry.summary()))
            .collect::<Vec<_>>(),
        [
            (Updated, "Updated Asset z-asset"),
            (Updated, "Updated 3D Object wall-001"),
            (Updated, "Updated Storey storey-ground"),
            (Updated, "Updated Storey storey-upper"),
            (Created, "Created Asset a-created"),
            (Created, "Created Storey storey-a-created"),
            (Created, "Created Storey storey-z-created"),
            (Deleted, "Deleted 3D Object wall-a-deleted"),
            (Deleted, "Deleted Storey storey-a-deleted"),
            (Deleted, "Deleted Storey storey-z-deleted"),
        ]
    );
    let storeys = Some(Path::new("storeys.json"));
    assert_eq!(
        summary.entries().iter().map(paths).collect::<Vec<_>>(),
        [
            (
                Some(Path::new("assets/z-asset/asset.json")),
                Some(Path::new("assets/z-asset/asset.json"))
            ),
            (Some(Path::new(WALL_PATH)), Some(Path::new(WALL_PATH))),
            (storeys, storeys),
            (storeys, storeys),
            (None, Some(Path::new("assets/a-created/asset.json"))),
            (None, storeys),
            (None, storeys),
            (Some(Path::new("objects/wall-a-deleted/object.json")), None),
            (storeys, None),
            (storeys, None),
        ]
    );
    assert!(
        summary
            .entries()
            .iter()
            .all(|entry| entry.validation_status() == ValidationStatus::Valid
                && entry.warning_references().is_empty())
    );
}
