//! Notes (#384) at Seam B (ADR 0001): „Notiz anlegen“, „Notiz ändern“ and „Notiz löschen“
//! with the author of the Git configuration, each as an Undo Step and in the Working
//! Changes, with a temporary project folder, the real Project Kernel and real libgit2. Like
//! `comment_threads.rs`, this test program hides the machine's Git configuration and sets
//! the author in each repository.

use application_orchestrator::{
    ChangeOperation, ChangedEntityKind, Orchestrator, OrchestratorError, WorkingChange,
};

mod support;
use support::{
    AUTHOR_NAME, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_author, set_test_author,
};

#[test]
fn a_note_takes_its_author_from_the_git_configuration_and_each_change_is_one_undo_step() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = new_project(&user_data, &folder);

    let created = orchestrator
        .create_note("Besprechung", "Erster Entwurf")
        .unwrap();

    assert_accepted(&created);
    assert_eq!(created.state.undo.as_deref(), Some("Notiz anlegen"));
    let notes = orchestrator.notes().unwrap();
    let [note] = notes.as_slice() else {
        panic!("one note expected: {notes:?}");
    };
    assert_eq!(
        (
            note.id.as_str(),
            note.title.as_str(),
            note.text.as_str(),
            note.author.as_str()
        ),
        ("note-001", "Besprechung", "Erster Entwurf", AUTHOR_NAME)
    );
    // RFC 3339 in UTC with whole seconds.
    assert_eq!(note.created.len(), "2026-11-19T10:12:00Z".len(), "{note:?}");
    assert!(note.created.ends_with('Z'), "{note:?}");

    let changed = orchestrator
        .change_note("note-001", "Termin", "Zweiter Entwurf")
        .unwrap();
    assert_accepted(&changed);
    assert_eq!(changed.state.undo.as_deref(), Some("Notiz ändern"));
    let note = orchestrator.notes().unwrap().remove(0);
    assert_eq!(
        (note.title.as_str(), note.text.as_str()),
        ("Termin", "Zweiter Entwurf")
    );
    assert_eq!(note.author, AUTHOR_NAME);

    assert_accepted(&orchestrator.undo().unwrap());
    assert_eq!(orchestrator.notes().unwrap()[0].title, "Besprechung");

    let deleted = orchestrator.delete_note("note-001").unwrap();
    assert_accepted(&deleted);
    assert_eq!(deleted.state.undo.as_deref(), Some("Notiz löschen"));
    assert_eq!(orchestrator.notes().unwrap(), []);
    assert!(!folder.path().join("notes/note-001.json").exists());
    assert_accepted(&orchestrator.undo().unwrap());
    assert_eq!(orchestrator.notes().unwrap().len(), 1);
}

#[test]
fn a_changed_note_is_a_working_change_and_comes_with_the_model_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = new_project(&user_data, &folder);
    assert_accepted(&orchestrator.create_note("Besprechung", "").unwrap());
    orchestrator.model_commit("Erste Notiz", "").unwrap();

    assert_accepted(
        &orchestrator
            .change_note("note-001", "Besprechung", "Mit Text")
            .unwrap(),
    );

    let changes = orchestrator.working_changes().unwrap();
    let names = changes
        .entries
        .iter()
        .map(|entry: &WorkingChange| {
            (
                entry.entity_id.as_str(),
                entry.entity_kind,
                entry.name.as_str(),
                entry.operation,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [(
            "note-001",
            ChangedEntityKind::Note,
            "Notiz",
            ChangeOperation::Updated
        )]
    );
    orchestrator.model_commit("Notiz mit Text", "").unwrap();
    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
}

#[test]
fn a_note_without_a_title_or_a_name_in_the_git_configuration_is_not_written() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = new_project(&user_data, &folder);

    assert!(orchestrator.create_note(" ", "Text").is_err());
    assert!(orchestrator.change_note("note-009", "Titel", "").is_err());
    set_author(folder.path(), Some(" "), None);
    assert_eq!(
        orchestrator.create_note("Titel", ""),
        Err(OrchestratorError::AuthorNameMissing)
    );
    assert!(!folder.path().join("notes").exists());
}

/// A new project „Musterhaus“ with the test author.
fn new_project(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    orchestrator
}
