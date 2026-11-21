//! Comment Threads (#383) at Seam B (ADR 0001): „Kommentar anlegen“ with the author of the
//! Git configuration, as an Undo Step and in the Working Changes, with a temporary project
//! folder, the real Project Kernel and real libgit2. Like `working_changes.rs`, this test
//! program hides the machine's Git configuration and sets the author in each repository.

use application_orchestrator::{
    ChangeOperation, ChangedEntityKind, Orchestrator, OrchestratorError, WorkingChange,
};

mod support;
use support::{
    AUTHOR_NAME, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_author, set_test_author, wall_from,
};

#[test]
fn a_comment_takes_its_author_from_the_git_configuration_and_is_one_undo_step() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_wall(&user_data, &folder);

    let result = orchestrator
        .create_comment(&["wall-001".to_string()], "Brüstung prüfen")
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Kommentar anlegen"));
    let threads = orchestrator.comment_threads().unwrap();
    let [thread] = threads.as_slice() else {
        panic!("one thread expected: {threads:?}");
    };
    assert_eq!(thread.id, "comment-001");
    assert_eq!(thread.object_refs, ["wall-001"]);
    assert!(!thread.resolved);
    let [entry] = thread.entries.as_slice() else {
        panic!("one entry expected: {thread:?}");
    };
    assert_eq!(
        (entry.author.as_str(), entry.text.as_str()),
        (AUTHOR_NAME, "Brüstung prüfen")
    );
    // RFC 3339 in UTC with whole seconds; the key is that time and a short ID.
    assert_eq!(entry.time.len(), "2026-11-19T10:12:00Z".len(), "{entry:?}");
    assert!(entry.time.ends_with('Z'), "{entry:?}");
    let compact = entry.time.replace(['-', ':'], "");
    assert!(
        entry.key.starts_with(&format!("{compact}-")) && entry.key.len() > compact.len() + 1,
        "{entry:?}"
    );

    assert_accepted(&orchestrator.undo().unwrap());
    assert_eq!(orchestrator.comment_threads().unwrap(), []);
    assert!(!folder.path().join("comments/comment-001.json").exists());
}

#[test]
fn a_new_comment_is_a_working_change_and_comes_with_the_model_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_wall(&user_data, &folder);
    orchestrator.model_commit("Erste Wand", "").unwrap();

    assert_accepted(
        &orchestrator
            .create_comment(&["wall-001".to_string()], "Höhe?")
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
            "comment-001",
            ChangedEntityKind::CommentThread,
            "Kommentar",
            ChangeOperation::Created
        )]
    );
    orchestrator.model_commit("Kommentar", "").unwrap();
    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
    let repository = git2::Repository::open(folder.path()).unwrap();
    let tree = repository.head().unwrap().peel_to_tree().unwrap();
    assert!(
        tree.get_path(std::path::Path::new("comments/comment-001.json"))
            .is_ok()
    );
}

#[test]
fn without_a_name_in_the_git_configuration_no_comment_is_written() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_wall(&user_data, &folder);
    // An empty name counts as missing, as with `git commit`.
    set_author(folder.path(), Some(" "), None);

    let refused = orchestrator.create_comment(&["wall-001".to_string()], "Höhe?");

    assert_eq!(refused, Err(OrchestratorError::AuthorNameMissing));
    assert_eq!(
        OrchestratorError::AuthorNameMissing.to_string(),
        "Für den Autor fehlt in der Git-Konfiguration user.name."
    );
    assert!(!folder.path().join("comments").exists());
}

/// A new project „Musterhaus“ with the test author and one wall `wall-001`, not committed.
fn project_with_a_wall(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator
}

#[test]
fn a_reply_takes_its_author_from_the_git_configuration_and_is_one_undo_step() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_wall(&user_data, &folder);
    assert_accepted(
        &orchestrator
            .create_comment(&["wall-001".to_string()], "Höhe?")
            .unwrap(),
    );

    let result = orchestrator
        .reply_to_comment("comment-001", "Ja, 2.60")
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Antworten"));
    let threads = orchestrator.comment_threads().unwrap();
    let entries = &threads[0].entries;
    let mut texts = entries
        .iter()
        .map(|entry| (entry.author.as_str(), entry.text.as_str()))
        .collect::<Vec<_>>();
    // Entries of the same second are ordered by their random short ID, so only the set is fixed.
    texts.sort();
    assert_eq!(texts, [(AUTHOR_NAME, "Höhe?"), (AUTHOR_NAME, "Ja, 2.60")]);
    assert_ne!(entries[0].key, entries[1].key);

    assert_accepted(&orchestrator.undo().unwrap());
    assert_eq!(orchestrator.comment_threads().unwrap()[0].entries.len(), 1);
}

#[test]
fn resolving_and_reopening_are_undo_steps_of_their_own() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_wall(&user_data, &folder);
    assert_accepted(
        &orchestrator
            .create_comment(&["wall-001".to_string()], "Höhe?")
            .unwrap(),
    );

    let done = orchestrator.resolve_comment("comment-001", true).unwrap();
    assert_accepted(&done);
    assert_eq!(done.state.undo.as_deref(), Some("Kommentar erledigen"));
    assert!(orchestrator.comment_threads().unwrap()[0].resolved);

    let reopened = orchestrator.resolve_comment("comment-001", false).unwrap();
    assert_accepted(&reopened);
    assert_eq!(
        reopened.state.undo.as_deref(),
        Some("Kommentar wieder öffnen")
    );
    assert!(!orchestrator.comment_threads().unwrap()[0].resolved);

    assert_accepted(&orchestrator.undo().unwrap());
    assert!(orchestrator.comment_threads().unwrap()[0].resolved);
}

#[test]
fn a_reply_without_a_name_in_the_git_configuration_is_refused() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_wall(&user_data, &folder);
    assert_accepted(
        &orchestrator
            .create_comment(&["wall-001".to_string()], "Höhe?")
            .unwrap(),
    );
    set_author(folder.path(), Some(" "), None);

    assert_eq!(
        orchestrator.reply_to_comment("comment-001", "Ja"),
        Err(OrchestratorError::AuthorNameMissing)
    );
    assert_eq!(orchestrator.comment_threads().unwrap()[0].entries.len(), 1);
}
