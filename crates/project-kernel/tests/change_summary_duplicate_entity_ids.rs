use std::path::Path;

use project_kernel::{
    ChangeOperation, EntityKind, ValidationStatus, load_project, summarize_project_change,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const FIRST_DUPLICATE: &str = r#"{"id":"window-duplicate-001","recordSchemaVersion":1,"type":"window","role":"subblock","name":"First duplicate","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1},"sillHeight":0.5}}"#;
const CHANGED_FIRST_DUPLICATE: &str = r#"{"id":"window-duplicate-001","recordSchemaVersion":1,"type":"window","role":"subblock","name":"Changed first duplicate","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1},"sillHeight":0.5}}"#;
const LAST_DUPLICATE: &str = r#"{"id":"window-duplicate-001","recordSchemaVersion":1,"type":"window","role":"subblock","name":"Last duplicate","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1},"sillHeight":0.5}}"#;
const CREATED_OBJECT: &str = r#"{"id":"wall-created-001","recordSchemaVersion":1,"type":"wall","role":"block","name":"Created object","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"axis":[[0,0,0],[4,0,0]]},"parameters":{"height":2.8,"thickness":0.24}}"#;
const WINNING_VIEW: &str = r#"{"id":"window-duplicate-001","recordSchemaVersion":1,"type":"view","viewType":"plan","name":"Winning view","dependencies":{"objectRefs":["wall-001"]},"display":{"style":"hiddenLine"}}"#;

#[test]
fn changing_a_non_winning_duplicate_produces_no_change_entry() {
    let before_fixture = ProjectFixture::new();
    before_fixture.write(
        "objects/wall-001/window-duplicate-001.json",
        FIRST_DUPLICATE,
    );
    before_fixture.write("objects/z/window-duplicate-001.json", LAST_DUPLICATE);
    let after_fixture = ProjectFixture::new();
    after_fixture.write(
        "objects/wall-001/window-duplicate-001.json",
        CHANGED_FIRST_DUPLICATE,
    );
    after_fixture.write("objects/z/window-duplicate-001.json", LAST_DUPLICATE);

    let before = load_project(before_fixture.path()).expect("before Project Snapshot should load");
    let after = load_project(after_fixture.path()).expect("after Project Snapshot should load");

    let duplicate_evidence = |snapshot: &project_kernel::ProjectSnapshot| {
        snapshot
            .objects()
            .iter()
            .filter(|object| object.id() == "window-duplicate-001")
            .map(|object| {
                (
                    object.name().map(str::to_string),
                    object.record_path().to_path_buf(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        duplicate_evidence(&before),
        [
            (
                Some("First duplicate".to_string()),
                Path::new("objects/wall-001/window-duplicate-001.json").to_path_buf()
            ),
            (
                Some("Last duplicate".to_string()),
                Path::new("objects/z/window-duplicate-001.json").to_path_buf()
            ),
        ]
    );
    assert_eq!(
        duplicate_evidence(&after),
        [
            (
                Some("Changed first duplicate".to_string()),
                Path::new("objects/wall-001/window-duplicate-001.json").to_path_buf()
            ),
            (
                Some("Last duplicate".to_string()),
                Path::new("objects/z/window-duplicate-001.json").to_path_buf()
            ),
        ]
    );

    let summary = summarize_project_change(&before, &after);

    assert!(
        summary.entries().is_empty(),
        "the unchanged last duplicate remains the indexed winner"
    );
}

#[test]
fn removing_the_indexed_winner_updates_to_the_remaining_duplicate() {
    let before_fixture = ProjectFixture::new();
    before_fixture.write(
        "objects/wall-001/window-duplicate-001.json",
        FIRST_DUPLICATE,
    );
    before_fixture.write("objects/z/window-duplicate-001.json", LAST_DUPLICATE);
    let after_fixture = ProjectFixture::new();
    after_fixture.write(
        "objects/wall-001/window-duplicate-001.json",
        FIRST_DUPLICATE,
    );
    after_fixture.write("objects/wall-created-001/object.json", CREATED_OBJECT);

    let before = load_project(before_fixture.path()).expect("before Project Snapshot should load");
    let after = load_project(after_fixture.path()).expect("after Project Snapshot should load");

    let summary = summarize_project_change(&before, &after);

    assert_eq!(summary.entries().len(), 2);
    let duplicate = &summary.entries()[0];
    assert_eq!(duplicate.operation(), ChangeOperation::Updated);
    assert_eq!(duplicate.entity_kind(), EntityKind::Object3d);
    assert_eq!(duplicate.entity_id(), "window-duplicate-001");
    assert_eq!(
        duplicate.record_paths().before(),
        Some(Path::new("objects/z/window-duplicate-001.json"))
    );
    assert_eq!(
        duplicate.record_paths().after(),
        Some(Path::new("objects/wall-001/window-duplicate-001.json"))
    );
    assert_eq!(duplicate.validation_status(), ValidationStatus::Valid);
    assert!(duplicate.warning_references().is_empty());
    assert_eq!(
        duplicate.summary(),
        "Updated 3D Object window-duplicate-001 hosted by wall-001"
    );

    let created = &summary.entries()[1];
    assert_eq!(created.operation(), ChangeOperation::Created);
    assert_eq!(created.entity_kind(), EntityKind::Object3d);
    assert_eq!(created.entity_id(), "wall-created-001");
    assert_eq!(created.record_paths().before(), None);
    assert_eq!(
        created.record_paths().after(),
        Some(Path::new("objects/wall-created-001/object.json"))
    );
    assert_eq!(created.validation_status(), ValidationStatus::Valid);
    assert!(created.warning_references().is_empty());
    assert_eq!(created.summary(), "Created 3D Object wall-created-001");
}

#[test]
fn a_cross_kind_duplicate_winner_transition_uses_the_after_snapshot_winner() {
    let before_fixture = ProjectFixture::new();
    before_fixture.write(
        "objects/wall-001/window-duplicate-001.json",
        FIRST_DUPLICATE,
    );
    before_fixture.write("objects/z/window-duplicate-001.json", LAST_DUPLICATE);
    let after_fixture = ProjectFixture::new();
    after_fixture.write(
        "objects/wall-001/window-duplicate-001.json",
        FIRST_DUPLICATE,
    );
    after_fixture.write("objects/z/window-duplicate-001.json", LAST_DUPLICATE);
    after_fixture.write("views/window-duplicate-001/view.json", WINNING_VIEW);

    let before = load_project(before_fixture.path()).expect("before Project Snapshot should load");
    let after = load_project(after_fixture.path()).expect("after Project Snapshot should load");

    let summary = summarize_project_change(&before, &after);

    assert_eq!(summary.entries().len(), 1);
    let duplicate = &summary.entries()[0];
    assert_eq!(duplicate.operation(), ChangeOperation::Updated);
    assert_eq!(duplicate.entity_kind(), EntityKind::View);
    assert_eq!(duplicate.entity_id(), "window-duplicate-001");
    assert_eq!(
        duplicate.record_paths().before(),
        Some(Path::new("objects/z/window-duplicate-001.json"))
    );
    assert_eq!(
        duplicate.record_paths().after(),
        Some(Path::new("views/window-duplicate-001/view.json"))
    );
    assert_eq!(duplicate.validation_status(), ValidationStatus::Invalid);
    assert!(duplicate.warning_references().is_empty());
    assert_eq!(duplicate.summary(), "Updated View window-duplicate-001");
}
