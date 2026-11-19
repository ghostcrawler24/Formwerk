//! Comment Threads (#383) at Seam A (ADR 0001): „Kommentar anlegen“
//! (`ProjectChange::CreateComment`) writes a Project Record of its own under `comments/`,
//! with the prefix and counter `comment`, and is a change like any other: in the Change
//! Summary and taken back with Rückgängig.

use project_kernel::{
    ChangeOperation, ChangeStatus, EntityKind, NewComment, NewCommentEntry, ProjectChange,
    ProjectKernelError, ValidationSeverity, apply_change, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// „Kommentar anlegen“ at `object_refs` with the text `text` of Pascal Waas at 10:12:00 on
/// 19.11.2026, short ID `k3f9`.
fn comment(object_refs: &[&str], text: &str) -> ProjectChange {
    ProjectChange::CreateComment(NewComment {
        object_refs: object_refs.iter().map(|id| id.to_string()).collect(),
        entry: NewCommentEntry {
            author: "Pascal Waas".to_string(),
            time: "2026-11-19T10:12:00Z".to_string(),
            short_id: "k3f9".to_string(),
            text: text.to_string(),
        },
    })
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

#[test]
fn creating_a_comment_writes_its_thread_under_comments_with_the_next_id_of_its_counter() {
    let fixture = ProjectFixture::new();

    let outcome = apply_change(
        fixture.path(),
        &comment(&["wall-001"], "Brüstung prüfen, #window-003 auch?"),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["comment-001"]);
    assert_eq!(
        read(&fixture, "comments/comment-001.json"),
        r#"{
  "id": "comment-001",
  "recordSchemaVersion": 1,
  "type": "commentThread",
  "references": {
    "objectRefs": [
      "wall-001"
    ]
  },
  "resolved": false,
  "entries": {
    "20261119T101200Z-k3f9": {
      "author": "Pascal Waas",
      "time": "2026-11-19T10:12:00Z",
      "text": "Brüstung prüfen, #window-003 auch?"
    }
  }
}
"#
    );
    let counters: serde_json::Value =
        serde_json::from_str(&read(&fixture, "id-counters.json")).unwrap();
    assert_eq!(counters["counters"]["comment"], 1);
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn a_created_thread_is_one_entry_of_the_change_summary_and_undo_removes_it() {
    let fixture = ProjectFixture::new();
    let files_before = fixture.files();

    let outcome = apply_change(fixture.path(), &comment(&["wall-001"], "Höhe?")).unwrap();

    let entries = outcome
        .entries()
        .iter()
        .map(|entry| {
            (
                entry.entity_id(),
                entry.entity_kind(),
                entry.operation(),
                entry.summary(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        entries,
        [(
            "comment-001",
            EntityKind::CommentThread,
            ChangeOperation::Created,
            "Created Comment Thread comment-001",
        )]
    );

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(undone.status(), ChangeStatus::Accepted);
    // `id-counters.json` stays, so comment-001 is never given out again.
    let files_after = fixture
        .files()
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect::<Vec<_>>();
    assert_eq!(files_after, files_before);
    let next = apply_change(fixture.path(), &comment(&["wall-001"], "Noch einmal")).unwrap();
    assert_eq!(next.new_entity_ids(), ["comment-002"]);
}

#[test]
fn a_comment_needs_components_of_the_project_and_a_text() {
    let fixture = ProjectFixture::new();
    let files_before = fixture.files();

    for (change, reason) in [
        (
            comment(&[], "Höhe?"),
            "a comment needs at least one component",
        ),
        (comment(&["wall-009"], "Höhe?"), "wall-009 is no 3D Object"),
        (
            comment(&["storey-ground"], "Höhe?"),
            "storey-ground is no 3D Object",
        ),
        (comment(&["wall-001"], "  "), "a comment needs a text"),
    ] {
        match apply_change(fixture.path(), &change) {
            Err(ProjectKernelError::InvalidChange { reason: given }) => assert_eq!(given, reason),
            other => panic!("expected an invalid change, got {other:?}"),
        }
    }
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn a_thread_stays_valid_when_its_component_is_gone_and_lists_its_entries_by_time() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "comments/comment-004.json",
        r#"{
  "id": "comment-004",
  "recordSchemaVersion": 1,
  "type": "commentThread",
  "references": { "objectRefs": ["wall-001", "wall-077"] },
  "resolved": true,
  "entries": {
    "20261119T104500Z-a81c": { "author": "Max", "time": "2026-11-19T10:45:00Z", "text": "Ja, beide auf 0.90" },
    "20261119T101200Z-k3f9": { "author": "Pascal Waas", "time": "2026-11-19T10:12:00Z", "text": "Brüstung prüfen" }
  }
}
"#,
    );

    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(validate_project(&snapshot).diagnostics(), []);
    let [thread] = snapshot.comment_threads() else {
        panic!("one thread expected");
    };
    assert_eq!(thread.id(), "comment-004");
    assert_eq!(thread.object_refs(), ["wall-001", "wall-077"]);
    assert!(thread.resolved());
    let entries = thread
        .entries()
        .iter()
        .map(|entry| (entry.key(), entry.author(), entry.time(), entry.text()))
        .collect::<Vec<_>>();
    assert_eq!(
        entries,
        [
            (
                "20261119T101200Z-k3f9",
                "Pascal Waas",
                "2026-11-19T10:12:00Z",
                "Brüstung prüfen"
            ),
            (
                "20261119T104500Z-a81c",
                "Max",
                "2026-11-19T10:45:00Z",
                "Ja, beide auf 0.90"
            ),
        ]
    );
    assert_eq!(
        snapshot
            .index()
            .entity("comment-004")
            .map(|entry| entry.kind()),
        Some(EntityKind::CommentThread)
    );
}

#[test]
fn a_thread_record_is_checked_like_every_project_record() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "comments/comment-001.json",
        r#"{
  "id": "comment-002",
  "recordSchemaVersion": 1,
  "type": "comment",
  "references": { "objectRefs": "wall-001" },
  "resolved": "nein",
  "entries": { "20261119T101200Z-k3f9": { "author": "Pascal Waas", "text": "Höhe?" } }
}
"#,
    );
    fixture.write(
        "comments/wall-001.json",
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "commentThread",
  "references": { "objectRefs": [] },
  "resolved": false,
  "entries": {}
}
"#,
    );

    let report = validate_project(&load_project(fixture.path()).unwrap());

    let errors = report
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| {
            (
                diagnostic
                    .path()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
                diagnostic.message(),
            )
        })
        .collect::<Vec<_>>();
    let at = |path: &str, message: &'static str| (path.to_string(), message);
    for expected in [
        at(
            "comments/comment-001.json",
            "Comment Thread records must identify their type as commentThread",
        ),
        at(
            "comments/comment-001.json",
            "Comment Thread id comment-002 must match its stable record filename",
        ),
        at(
            "comments/comment-001.json",
            "Comment Thread comment-002 must list its components in references.objectRefs",
        ),
        at(
            "comments/comment-001.json",
            "Comment Thread comment-002 resolved must be true or false",
        ),
        at(
            "comments/comment-001.json",
            "Comment Thread comment-002 entry 20261119T101200Z-k3f9 must have an author, a time and a text",
        ),
        at(
            "comments/wall-001.json",
            "Comment Thread id wall-001 must begin with comment-",
        ),
        at(
            "comments/wall-001.json",
            "Project Entity ID wall-001 is already used by objects/wall-001/object.json",
        ),
    ] {
        assert!(
            errors.contains(&expected),
            "{expected:?} missing in {errors:#?}"
        );
    }
    assert_eq!(errors.len(), 7, "{errors:#?}");
}

#[test]
fn a_project_with_an_error_can_be_commented_on() {
    let fixture = ProjectFixture::new();
    // A Layer the wall names is missing: an error of the project before the comment.
    fixture.write(
        "cad/layers.json",
        r#"{ "recordSchemaVersion": 1, "entries": [] }
"#,
    );
    assert!(!validate_project(&load_project(fixture.path()).unwrap()).is_success());

    let outcome = apply_change(fixture.path(), &comment(&["wall-001"], "Layer fehlt")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(fixture.path().join("comments/comment-001.json").is_file());
}
