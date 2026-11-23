//! Notes (#384) at Seam A (ADR 0001): „Notiz anlegen“, „Notiz ändern“ and „Notiz löschen“
//! (`ProjectChange::CreateNote`, `ChangeNote`, `DeleteNote`) write a Project Record of its
//! own under `notes/`, with the prefix and counter `note`, and are changes like any other: in
//! the Change Summary and taken back with Rückgängig. Two branches with different notes merge
//! without a contradiction.

use std::fs;
use std::path::Path;

use project_kernel::{
    ChangeOperation, ChangeStatus, EntityKind, MergeInfo, MergeSession, NewNote, NoteEdit,
    ProjectChange, ProjectKernelError, ValidationSeverity, apply_change, load_project,
    validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// „Notiz anlegen“ of Pascal Waas at 10:12:00 on 19.11.2026.
fn create(title: &str, text: &str) -> ProjectChange {
    ProjectChange::CreateNote(NewNote {
        title: title.to_string(),
        text: text.to_string(),
        author: "Pascal Waas".to_string(),
        created: "2026-11-19T10:12:00Z".to_string(),
    })
}

fn edit(id: &str, title: &str, text: &str) -> ProjectChange {
    ProjectChange::ChangeNote(NoteEdit {
        id: id.to_string(),
        title: title.to_string(),
        text: text.to_string(),
    })
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    fs::read_to_string(fixture.path().join(path)).unwrap()
}

#[test]
fn creating_a_note_writes_its_record_under_notes_with_the_next_id_of_its_counter() {
    let fixture = ProjectFixture::new();

    let outcome = apply_change(
        fixture.path(),
        &create("Besprechung", "Brüstung mit Bauherr klären"),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["note-001"]);
    assert_eq!(
        read(&fixture, "notes/note-001.json"),
        r#"{
  "id": "note-001",
  "recordSchemaVersion": 1,
  "type": "note",
  "title": "Besprechung",
  "text": "Brüstung mit Bauherr klären",
  "author": "Pascal Waas",
  "created": "2026-11-19T10:12:00Z"
}
"#
    );
    let counters: serde_json::Value =
        serde_json::from_str(&read(&fixture, "id-counters.json")).unwrap();
    assert_eq!(counters["counters"]["note"], 1);
    let snapshot = load_project(fixture.path()).unwrap();
    assert!(validate_project(&snapshot).is_success());
    let [note] = snapshot.notes() else {
        panic!("one note expected");
    };
    assert_eq!(
        (
            note.id(),
            note.title(),
            note.text(),
            note.author(),
            note.created()
        ),
        (
            "note-001",
            "Besprechung",
            "Brüstung mit Bauherr klären",
            "Pascal Waas",
            "2026-11-19T10:12:00Z"
        )
    );
}

#[test]
fn changing_a_note_keeps_author_and_creation_and_undo_restores_it() {
    let fixture = ProjectFixture::new();
    apply_change(fixture.path(), &create("Besprechung", "Alt")).unwrap();
    let before = fixture.files();

    let outcome = apply_change(fixture.path(), &edit("note-001", "Termin", "Neu")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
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
            "note-001",
            EntityKind::Note,
            ChangeOperation::Updated,
            "Updated Note note-001",
        )]
    );
    let json: serde_json::Value =
        serde_json::from_str(&read(&fixture, "notes/note-001.json")).unwrap();
    assert_eq!(json["title"], "Termin");
    assert_eq!(json["text"], "Neu");
    assert_eq!(json["author"], "Pascal Waas");
    assert_eq!(json["created"], "2026-11-19T10:12:00Z");

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(fixture.files(), before);
}

#[test]
fn deleting_a_note_removes_its_record_and_never_gives_its_id_out_again() {
    let fixture = ProjectFixture::new();
    apply_change(fixture.path(), &create("Besprechung", "Text")).unwrap();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::DeleteNote("note-001".to_string()),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(!fixture.path().join("notes/note-001.json").exists());
    assert_eq!(
        outcome
            .entries()
            .iter()
            .map(|entry| (entry.entity_id(), entry.operation()))
            .collect::<Vec<_>>(),
        [("note-001", ChangeOperation::Deleted)]
    );

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert!(fixture.path().join("notes/note-001.json").is_file());
    apply_change(
        fixture.path(),
        &ProjectChange::DeleteNote("note-001".to_string()),
    )
    .unwrap();
    let next = apply_change(fixture.path(), &create("Zweite", "")).unwrap();
    assert_eq!(next.new_entity_ids(), ["note-002"]);
}

#[test]
fn a_note_needs_a_title_and_an_existing_note_to_change_or_delete() {
    let fixture = ProjectFixture::new();
    apply_change(fixture.path(), &create("Besprechung", "")).unwrap();
    let files_before = fixture.files();

    for (change, reason) in [
        (create("  ", "Text"), "a note needs a title"),
        (edit("note-001", "", "Text"), "a note needs a title"),
        (edit("note-009", "Titel", ""), "note-009 is no note"),
        (edit("wall-001", "Titel", ""), "wall-001 is no note"),
        (
            ProjectChange::DeleteNote("wall-001".to_string()),
            "wall-001 is no note",
        ),
    ] {
        match apply_change(fixture.path(), &change) {
            Err(ProjectKernelError::InvalidChange { reason: given }) => assert_eq!(given, reason),
            other => panic!("expected an invalid change, got {other:?}"),
        }
    }
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn a_note_record_is_checked_like_every_project_record() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "notes/note-001.json",
        r#"{
  "id": "note-002",
  "recordSchemaVersion": 1,
  "type": "comment",
  "title": 3,
  "text": "ohne Autor"
}
"#,
    );

    let report = validate_project(&load_project(fixture.path()).unwrap());

    let errors = report
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    for expected in [
        "Note records must identify their type as note",
        "Note id note-002 must match its stable record filename",
        "Note note-002 must have a title, a text, an author and a creation time",
    ] {
        assert!(
            errors.iter().any(|message| message == expected),
            "{expected:?} missing in {errors:#?}"
        );
    }
}

#[test]
fn two_branches_with_different_notes_merge_without_a_contradiction() {
    let base = ProjectFixture::new();
    let target = ProjectFixture::empty_folder("main");
    let incoming = ProjectFixture::empty_folder("variante");
    apply_change(base.path(), &create("Erste", "Text 1")).unwrap();
    apply_change(base.path(), &create("Zweite", "Text 2")).unwrap();
    copy(base.path(), target.path());
    copy(base.path(), incoming.path());
    // The target changes one note and writes a new one, the incoming branch changes the other.
    apply_change(
        target.path(),
        &edit("note-001", "Erste, geändert", "Text 1"),
    )
    .unwrap();
    apply_change(target.path(), &create("Dritte", "Neu im Ziel")).unwrap();
    apply_change(
        incoming.path(),
        &edit("note-002", "Zweite", "Text 2, geändert"),
    )
    .unwrap();
    let load = |folder: &Path| load_project(folder).unwrap();
    let mut session = MergeSession::start(
        load(base.path()),
        load(target.path()),
        load(incoming.path()),
        MergeInfo {
            target: "main".to_string(),
            source: "variante".to_string(),
            base_commit: "b".repeat(40),
            target_commit: "t".repeat(40),
            source_commit: "s".repeat(40),
        },
    )
    .unwrap();
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    assert!(state.result().is_some(), "no contradiction is left open");
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    for record in outcome.records() {
        let path = target.path().join(record.path());
        match record.after() {
            Some(text) => {
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            }
            None => fs::remove_file(path).unwrap(),
        }
    }

    let merged = load_project(target.path()).unwrap();
    assert!(validate_project(&merged).is_success());
    let mut titles = merged
        .notes()
        .iter()
        .map(|note| note.title().to_string())
        .collect::<Vec<_>>();
    titles.sort();
    assert_eq!(titles, ["Dritte", "Erste, geändert", "Zweite"]);
    let second = merged.notes().iter().find(|note| note.id() == "note-002");
    assert_eq!(second.map(|note| note.text()), Some("Text 2, geändert"));
}

fn copy(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}
