//! Model Branches of the open project (#360), at Seam B (ADR 0001): creating a branch and
//! switching to another one, with a temporary project folder, the real Project Kernel and
//! real libgit2. Switching loads the project again as opening it does: the Undo Steps are
//! empty, an open AI Change Set lapses with „Branch gewechselt“, and the Zwischenablage
//! stays. Like `model_commit.rs`, this test program hides the machine's Git configuration
//! and sets the author in each repository.

use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{
    ModelBranch, Orchestrator, OrchestratorError, ParameterSetting, SwitchChoice,
};
use project_kernel::{ProvenanceDecision, load_project};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from, walls_on,
};

#[test]
fn a_new_project_is_on_main_without_a_commit_and_a_branch_needs_a_first_model_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();

    assert_eq!(
        orchestrator.branches().unwrap(),
        [ModelBranch {
            name: "main".to_string(),
            commit_id: None,
            current: true,
            upstream: None,
            remote_only: false,
            branch_code: None,
        }]
    );
    let error = orchestrator.create_branch("variante", None).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Ein neuer Branch braucht einen ersten Model Commit."
    );
}

#[test]
fn a_new_branch_becomes_the_current_one_and_the_working_changes_and_undo_steps_come_along() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let commit = head(&orchestrator);
    raise_wall_to_3_m(&mut orchestrator);

    let branches = orchestrator.create_branch("variante", None).unwrap();

    // The branch has a first commit of its own for its Branch Code (#455).
    let entry = head(&orchestrator);
    assert_ne!(entry, commit);
    assert_eq!(
        branches,
        [
            branch("main", &commit, false),
            ModelBranch {
                branch_code: Some("VA".to_string()),
                ..branch("variante", &entry, true)
            }
        ]
    );
    assert_eq!(orchestrator.branches().unwrap(), branches);
    assert_eq!(changed_entities(&orchestrator), ["wall-001"]);
    assert_eq!(
        orchestrator.project_state().unwrap().undo.as_deref(),
        Some("Einstellungen ändern")
    );
}

#[test]
fn an_invalid_or_existing_name_creates_no_branch_and_says_why() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    let invalid = orchestrator
        .create_branch("neue variante", None)
        .unwrap_err();
    let existing = orchestrator.create_branch("main", None).unwrap_err();

    assert_eq!(
        invalid.to_string(),
        "„neue variante“ ist kein gültiger Name für einen Branch: Der Name darf keine Leerzeichen enthalten."
    );
    assert_eq!(existing.to_string(), "Einen Branch „main“ gibt es schon.");
    assert_eq!(
        orchestrator
            .branches()
            .unwrap()
            .iter()
            .map(|branch| branch.name.as_str())
            .collect::<Vec<_>>(),
        ["main"]
    );
}

#[test]
fn switching_loads_the_other_branch_with_empty_undo_steps_and_keeps_the_zwischenablage() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let on_main = project_files(folder.path());
    orchestrator.create_branch("variante", None).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Zweite Wand", "").unwrap();
    raise_wall_to_3_m(&mut orchestrator);
    orchestrator.model_commit("Wand höher", "").unwrap();
    let on_variante = project_files(folder.path());
    orchestrator
        .copy_to_clipboard(&["wall~VA-m23ynw".to_string()])
        .unwrap();
    let storey = orchestrator.project_state().unwrap().storeys[0].id.clone();

    let state = orchestrator.switch_branch("main", None).unwrap();

    assert_eq!(walls_on(&state, &storey), ["wall-001"]);
    assert_eq!(state.undo, None);
    assert_eq!(state.undo_steps, Vec::<String>::new());
    assert_eq!(
        orchestrator.undo().unwrap_err(),
        OrchestratorError::NothingToUndo
    );
    assert_eq!(project_files(folder.path()), on_main);
    assert_eq!(changed_entities(&orchestrator), Vec::<String>::new());
    assert_eq!(
        orchestrator
            .branches()
            .unwrap()
            .iter()
            .map(|branch| (branch.name.as_str(), branch.current))
            .collect::<Vec<_>>(),
        [("main", true), ("variante", false)]
    );
    // The Zwischenablage belongs to the session: the wall of `variante` (with its Branch ID,
    // #456) goes into `main`.
    assert_accepted(&orchestrator.paste_from_clipboard(&storey).unwrap());
    assert_eq!(
        walls_on(&orchestrator.project_state().unwrap(), &storey).len(),
        2
    );

    orchestrator.model_commit("Eingefügt", "").unwrap();
    let state = orchestrator.switch_branch("variante", None).unwrap();

    assert_eq!(walls_on(&state, &storey), ["wall-001", "wall~VA-m23ynw"]);
    assert_eq!(project_files(folder.path()), on_variante);
}

#[test]
fn working_changes_block_the_switch_and_nothing_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    raise_wall_to_3_m(&mut orchestrator);
    let before = project_files(folder.path());

    let error = orchestrator.switch_branch("main", None).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Der Branch „main“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind."
    );
    assert_eq!(project_files(folder.path()), before);
    assert_eq!(current_branch(&orchestrator), "variante");
    assert_eq!(
        orchestrator.project_state().unwrap().undo.as_deref(),
        Some("Einstellungen ändern")
    );
}

#[test]
fn switching_to_an_unknown_branch_names_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    let error = orchestrator.switch_branch("gibtsnicht", None).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Einen Branch „gibtsnicht“ gibt es nicht."
    );
}

/// Story 23: the open AI Change Set lapses on switching as on closing the project, with
/// „Branch gewechselt“; its Provenance Log stays in the project folder, a Working Change that
/// comes along into the other branch. It does not block the switch.
#[test]
fn an_open_ai_change_set_lapses_with_branch_gewechselt_and_its_log_comes_along() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    let mut orchestrator = with_an_open_ai_change_set(orchestrator);

    orchestrator.switch_branch("main", None).unwrap();

    assert_eq!(current_branch(&orchestrator), "main");
    assert!(orchestrator.ai_open_set().is_none());
    let logs = load_project(folder.path()).unwrap();
    let [log] = logs.provenance_logs() else {
        panic!("one Provenance Log: {:?}", logs.provenance_logs());
    };
    let entry = &log.entries()[0].result.entries[0];
    assert_eq!(entry.decision, ProvenanceDecision::Rejected);
    assert_eq!(
        entry.message.as_deref(),
        Some("verfallen: Branch gewechselt")
    );
}

/// #402: `AGENTS.md`, `schema/` and `id-counters.json` are files Formwerk writes itself, e.g.
/// the Agent-Doku of an earlier Formwerk or the counter of a note created and deleted again. The
/// panel shows them as no Working Changes, so alone they block no switch either: they go
/// back to the last commit and the switch is made.
#[test]
fn files_formwerk_writes_itself_alone_block_no_switch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let committed = project_files(folder.path());
    orchestrator.create_branch("variante", None).unwrap();
    write_files_formwerk_writes_itself(folder.path());
    assert_eq!(orchestrator.working_changes().unwrap().entries, []);

    orchestrator.switch_branch("main", None).unwrap();

    assert_eq!(current_branch(&orchestrator), "main");
    assert_eq!(project_files(folder.path()), committed);
}

/// #402: beside a real Working Change the files Formwerk writes itself change nothing: the
/// switch without a choice is refused and every file stays.
#[test]
fn beside_a_changed_wall_files_formwerk_writes_itself_still_block_the_switch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    raise_wall_to_3_m(&mut orchestrator);
    write_files_formwerk_writes_itself(folder.path());
    let before = project_files(folder.path());

    let error = orchestrator.switch_branch("main", None).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Der Branch „main“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind."
    );
    assert_eq!(project_files(folder.path()), before);
    assert_eq!(current_branch(&orchestrator), "variante");
}

/// #403: a branch whose commits hold the Agent-Doku an earlier Formwerk wrote. Switching to
/// it removes the Agent-Doku again, and alone that removal blocks no switch back (#402).
#[test]
fn switching_to_a_branch_with_the_agent_guide_removes_it_and_the_switch_back_needs_no_choice() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("alt", None).unwrap();
    write_agent_guide_of_an_earlier_formwerk(folder.path());
    commit_everything(folder.path(), "Agent-Doku");
    orchestrator.switch_branch("main", None).unwrap();
    let on_main = project_files(folder.path());

    orchestrator.switch_branch("alt", None).unwrap();

    assert!(!folder.path().join("AGENTS.md").exists());
    assert!(!folder.path().join("schema").exists());
    assert_eq!(orchestrator.working_changes().unwrap().entries, []);

    orchestrator.switch_branch("main", None).unwrap();

    assert_eq!(current_branch(&orchestrator), "main");
    assert_eq!(project_files(folder.path()), on_main);

    orchestrator.switch_branch("alt", None).unwrap();

    assert_eq!(current_branch(&orchestrator), "alt");
    assert!(!folder.path().join("AGENTS.md").exists());
    assert!(!folder.path().join("schema").exists());
}

/// #402: alone, the files Formwerk writes itself block no merge either.
#[test]
fn files_formwerk_writes_itself_alone_block_no_merge() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    raise_wall_to_3_m(&mut orchestrator);
    orchestrator.model_commit("Höher", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    write_files_formwerk_writes_itself(folder.path());

    orchestrator.merge_start("variante").unwrap();
}

/// Story 74: the Provenance Log a lapsed AI Change Set left is a new file under
/// `provenance/`. Alone it blocks no further switch: it stays in the folder, comes along and
/// goes into the next Model Commit.
#[test]
fn the_log_of_a_lapsed_ai_change_set_alone_blocks_no_further_switch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    let mut orchestrator = with_an_open_ai_change_set(orchestrator);
    orchestrator.switch_branch("main", None).unwrap();
    let logs = provenance_files(folder.path());
    assert_eq!(logs.len(), 1, "{logs:?}");

    orchestrator.switch_branch("variante", None).unwrap();

    assert_eq!(current_branch(&orchestrator), "variante");
    assert_eq!(provenance_files(folder.path()), logs);
    orchestrator.model_commit("Mit Log", "").unwrap();
    // Committed on `variante`, the log leaves with it and comes back with it.
    orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(provenance_files(folder.path()), []);
    orchestrator.switch_branch("variante", None).unwrap();
    assert_eq!(provenance_files(folder.path()), logs);
}

/// Beside other Working Changes, the log of a lapsed AI Change Set is one of them: the
/// switch stays blocked until the user chooses, and „Erst committen“ takes the log along.
#[test]
fn the_log_of_a_lapsed_ai_change_set_beside_other_working_changes_is_one_of_them() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    let mut orchestrator = with_an_open_ai_change_set(orchestrator);
    orchestrator.switch_branch("main", None).unwrap();
    let logs = provenance_files(folder.path());
    raise_wall_to_3_m(&mut orchestrator);
    let before = project_files(folder.path());

    let error = orchestrator.switch_branch("variante", None).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Der Branch „variante“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind."
    );
    assert_eq!(current_branch(&orchestrator), "main");
    assert_eq!(project_files(folder.path()), before);

    orchestrator
        .switch_branch(
            "variante",
            Some(SwitchChoice::Commit {
                title: "Wand höher".to_string(),
                description: String::new(),
            }),
        )
        .unwrap();
    assert_eq!(provenance_files(folder.path()), []);
    orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(provenance_files(folder.path()), logs);
}

/// Story 20: Working Changes block a switch without a choice („Abbrechen“ in the dialog);
/// nothing changes, and the open AI Change Set stays open.
#[test]
fn a_switch_refused_for_working_changes_keeps_the_open_ai_change_set() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    raise_wall_to_3_m(&mut orchestrator);
    let mut orchestrator = with_an_open_ai_change_set(orchestrator);

    let error = orchestrator.switch_branch("main", None).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Der Branch „main“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind."
    );
    assert_eq!(current_branch(&orchestrator), "variante");
    assert!(orchestrator.ai_open_set().is_some());
    assert!(
        load_project(folder.path())
            .unwrap()
            .provenance_logs()
            .is_empty()
    );
}

/// „Erst committen“: the Working Changes become a Model Commit on the branch they were made
/// on, then the project loads the other one. Switching back finds them there.
#[test]
fn switching_with_commit_commits_the_working_changes_on_the_old_branch_first() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let on_main = project_files(folder.path());
    orchestrator.create_branch("variante", None).unwrap();
    raise_wall_to_3_m(&mut orchestrator);
    let on_variante = project_files(folder.path());
    let storey = orchestrator.project_state().unwrap().storeys[0].id.clone();

    let state = orchestrator
        .switch_branch(
            "main",
            Some(SwitchChoice::Commit {
                title: "Wand höher".to_string(),
                description: "Auf 3 m.".to_string(),
            }),
        )
        .unwrap();

    assert_eq!(walls_on(&state, &storey), ["wall-001"]);
    assert_eq!(state.undo_steps, Vec::<String>::new());
    assert_eq!(current_branch(&orchestrator), "main");
    assert_eq!(project_files(folder.path()), on_main);
    assert_eq!(changed_entities(&orchestrator), Vec::<String>::new());

    orchestrator.switch_branch("variante", None).unwrap();

    assert_eq!(project_files(folder.path()), on_variante);
    assert_ne!(on_variante, on_main);
    assert_eq!(changed_entities(&orchestrator), Vec::<String>::new());
}

#[test]
fn a_commit_that_fails_cancels_the_switch_and_keeps_the_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    raise_wall_to_3_m(&mut orchestrator);
    let before = project_files(folder.path());

    let error = orchestrator
        .switch_branch(
            "main",
            Some(SwitchChoice::Commit {
                title: "  ".to_string(),
                description: String::new(),
            }),
        )
        .unwrap_err();

    assert_eq!(error, OrchestratorError::EmptyCommitMessage);
    assert_eq!(current_branch(&orchestrator), "variante");
    assert_eq!(project_files(folder.path()), before);
    assert_eq!(changed_entities(&orchestrator), ["wall-001"]);
    assert_eq!(
        orchestrator.project_state().unwrap().undo.as_deref(),
        Some("Einstellungen ändern")
    );
}

/// „Verwerfen und wechseln“: the folder goes back to the last commit of the old branch, also
/// the new files, then the project loads the other branch; `.cache/` stays. An open AI Change
/// Set lapses only then, as on closing: its Provenance Log stays.
#[test]
fn switching_with_discard_drops_the_working_changes_including_new_files() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let on_main = project_files(folder.path());
    orchestrator.create_branch("variante", None).unwrap();
    let on_variante = project_files(folder.path());
    raise_wall_to_3_m(&mut orchestrator);
    let mut orchestrator = with_an_open_ai_change_set(orchestrator);
    std::fs::create_dir_all(folder.path().join(".cache")).unwrap();
    std::fs::write(folder.path().join(".cache/kept.txt"), "bleibt").unwrap();

    let state = orchestrator
        .switch_branch("main", Some(SwitchChoice::Discard))
        .unwrap();

    assert_eq!(state.undo_steps, Vec::<String>::new());
    assert_eq!(current_branch(&orchestrator), "main");
    assert_eq!(
        load_project(folder.path()).unwrap().provenance_logs().len(),
        1,
        "the log of the lapsed AI Change Set stays"
    );
    assert_eq!(
        project_files(folder.path())
            .into_iter()
            .filter(|(path, _)| !path.starts_with("provenance/"))
            .collect::<Vec<_>>(),
        on_main
    );
    assert_eq!(
        std::fs::read_to_string(folder.path().join(".cache/kept.txt")).unwrap(),
        "bleibt"
    );
    // `variante` itself did not change: back there the wall has the height of its commit.
    orchestrator
        .switch_branch("variante", Some(SwitchChoice::Discard))
        .unwrap();
    // The log stays under `provenance/` (Story 74); everything else is as committed.
    assert_eq!(
        project_files(folder.path())
            .into_iter()
            .filter(|(path, _)| !path.starts_with("provenance/"))
            .collect::<Vec<_>>(),
        on_variante
    );
    assert_eq!(provenance_files(folder.path()).len(), 1);
    assert_eq!(changed_entities(&orchestrator), Vec::<String>::new());
}

/// Story 74: „Verwerfen“ with real changes beside the log of a lapsed AI Change Set removes
/// the changes and leaves the log where it is.
#[test]
fn discarding_leaves_the_log_of_a_lapsed_ai_change_set_in_the_folder() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    let on_variante = project_files(folder.path())
        .into_iter()
        .filter(|(path, _)| !path.starts_with("provenance/"))
        .collect::<Vec<_>>();
    let mut orchestrator = with_an_open_ai_change_set(orchestrator);
    orchestrator.switch_branch("main", None).unwrap();
    let logs = provenance_files(folder.path());
    assert_eq!(logs.len(), 1, "{logs:?}");
    raise_wall_to_3_m(&mut orchestrator);

    orchestrator
        .switch_branch("variante", Some(SwitchChoice::Discard))
        .unwrap();

    assert_eq!(current_branch(&orchestrator), "variante");
    assert_eq!(provenance_files(folder.path()), logs);
    assert_eq!(
        project_files(folder.path())
            .into_iter()
            .filter(|(path, _)| !path.starts_with("provenance/"))
            .collect::<Vec<_>>(),
        on_variante
    );
}

#[test]
fn a_choice_on_the_current_branch_changes_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    raise_wall_to_3_m(&mut orchestrator);
    let before = project_files(folder.path());

    orchestrator
        .switch_branch("main", Some(SwitchChoice::Discard))
        .unwrap();

    assert_eq!(project_files(folder.path()), before);
}

#[test]
fn a_choice_without_working_changes_commits_and_discards_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let commit = head(&orchestrator);
    orchestrator.create_branch("variante", None).unwrap();

    orchestrator
        .switch_branch(
            "main",
            Some(SwitchChoice::Commit {
                title: "Nichts".to_string(),
                description: String::new(),
            }),
        )
        .unwrap();

    assert_eq!(current_branch(&orchestrator), "main");
    assert_eq!(head(&orchestrator), commit);
}

#[test]
fn a_branch_is_deleted_and_the_list_shows_the_others() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let commit = head(&orchestrator);
    orchestrator.create_branch("variante", None).unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    let branches = orchestrator.delete_branch("variante").unwrap();

    assert_eq!(branches, [branch("main", &commit, true)]);
    assert_eq!(orchestrator.branches().unwrap(), branches);
}

#[test]
fn the_current_branch_and_main_are_not_deleted() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();

    let current = orchestrator.delete_branch("variante").unwrap_err();
    assert_eq!(
        current.to_string(),
        "Der Branch „variante“ ist der aktuelle und lässt sich nicht löschen."
    );
    let main = orchestrator.delete_branch("main").unwrap_err();
    assert_eq!(
        main.to_string(),
        "Der Branch „main“ lässt sich nicht löschen."
    );
    orchestrator.switch_branch("main", None).unwrap();
    let main = orchestrator.delete_branch("main").unwrap_err();
    assert_eq!(
        main.to_string(),
        "Der Branch „main“ lässt sich nicht löschen."
    );
    let missing = orchestrator.delete_branch("gibtsnicht").unwrap_err();
    assert_eq!(
        missing.to_string(),
        "Einen Branch „gibtsnicht“ gibt es nicht."
    );

    assert_eq!(orchestrator.branches().unwrap().len(), 2);
}

#[test]
fn the_commits_that_stand_in_no_other_branch_are_counted_before_deleting() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    // The commit of its Branch Code (#455) stands in no other branch.
    assert_eq!(orchestrator.unmerged_commits("variante").unwrap(), 1);
    raise_wall_to_3_m(&mut orchestrator);
    orchestrator.model_commit("Höher", "").unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Zweite Wand", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    assert_eq!(orchestrator.unmerged_commits("variante").unwrap(), 3);
    assert_eq!(orchestrator.unmerged_commits("main").unwrap(), 0);

    orchestrator.delete_branch("variante").unwrap();

    assert_eq!(orchestrator.branches().unwrap().len(), 1);
}

/// Runs a scripted AI order in Approval mode on `orchestrator`, which proposes a wall and
/// leaves the AI Change Set open.
fn with_an_open_ai_change_set(mut orchestrator: Orchestrator) -> Orchestrator {
    let storey = orchestrator.project_state().unwrap().storeys[0].id.clone();
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(
            ScriptedProvider::from_json(&format!(
                r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Fertig." }} ]"#,
                propose_wall_on(&storey)
            ))
            .unwrap(),
        ),
    );
    let orchestrator = Mutex::new(orchestrator);
    let end = run_ai_order(
        &orchestrator,
        &AiOrder {
            max_rounds: None,
            text: "Lege eine Wand an".to_string(),
            mode: AiMode::Approval,
            provider: None,
            model: Some("modell-x".to_string()),
        },
        &AiCancel::new(),
    );
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let orchestrator = orchestrator.into_inner().unwrap();
    assert!(orchestrator.ai_open_set().is_some());
    orchestrator
}

/// „Änderung vorschlagen“ of a wall from (0, 6) to (4, 6) on the Storey `storey`, as JSON for
/// the script.
fn propose_wall_on(storey: &str) -> String {
    format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "createWall", "baseStorey": "{storey}",
            "start": [0, 6], "end": [4, 6],
            "parameters": [
                {{ "key": "height", "value": 2.8 }},
                {{ "key": "thickness", "value": 0.24 }}
            ]
        }} }} }}"#
    )
}

/// A new project in `folder` with the wall wall-001 from (0, 0) to (4, 0), 2.8 m high, in its
/// first Model Commit on `main`.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}

/// „Einstellungen ändern“: wall-001 gets the height 3 m.
fn raise_wall_to_3_m(orchestrator: &mut Orchestrator) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
}

fn branch(name: &str, commit_id: &str, current: bool) -> ModelBranch {
    ModelBranch {
        name: name.to_string(),
        commit_id: Some(commit_id.to_string()),
        current,
        upstream: None,
        remote_only: false,
        branch_code: None,
    }
}

/// ID of the last commit of the current branch.
fn head(orchestrator: &Orchestrator) -> String {
    orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .find(|branch| branch.current)
        .and_then(|branch| branch.commit_id)
        .expect("a current branch with a commit")
}

fn current_branch(orchestrator: &Orchestrator) -> String {
    orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .find(|branch| branch.current)
        .expect("a current branch")
        .name
}

/// Changes the files Formwerk writes itself as an earlier Formwerk and a note created and
/// deleted again leave them: the Agent-Doku (`AGENTS.md`, a file under `schema/`) and the
/// counter `note` in `id-counters.json`.
fn write_files_formwerk_writes_itself(folder: &std::path::Path) {
    write_agent_guide_of_an_earlier_formwerk(folder);
    let counters = folder.join("id-counters.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&counters).unwrap()).unwrap();
    json["counters"]["note"] = serde_json::json!(1);
    std::fs::write(&counters, serde_json::to_string_pretty(&json).unwrap()).unwrap();
}

/// Writes the Agent-Doku as an earlier Formwerk wrote it into the project folder (#288):
/// `AGENTS.md` with its head and a JSON Schema under `schema/`.
fn write_agent_guide_of_an_earlier_formwerk(folder: &std::path::Path) {
    std::fs::write(
        folder.join("AGENTS.md"),
        "<!-- Erzeugt von Formwerk, nicht von Hand ändern. -->\n\
         <!-- Version der Agent-Doku: 3 -->\n\n# Formwerk-Projekt für Agents\n",
    )
    .unwrap();
    std::fs::create_dir_all(folder.join("schema")).unwrap();
    std::fs::write(
        folder.join("schema/project.schema.json"),
        "{\n  \"title\": \"Formwerk: project.json\"\n}\n",
    )
    .unwrap();
}

/// Commits every file of the project folder with Git itself, as an earlier Formwerk did with
/// the Agent-Doku in a Model Commit.
fn commit_everything(folder: &std::path::Path, message: &str) {
    let repository = git2::Repository::open(folder).unwrap();
    let mut index = repository.index().unwrap();
    index
        .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repository.head().unwrap().peel_to_commit().unwrap();
    let signature = repository.signature().unwrap();
    repository
        .commit(
            Some("HEAD"),
            &signature,
            &signature,
            message,
            &tree,
            &[&parent],
        )
        .unwrap();
}

/// Every file of the project in `folder` with its bytes, without the repository and
/// `.cache/`.
fn project_files(folder: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with(".cache/"))
        .collect()
}

/// The files under `provenance/` of the project in `folder`, with their bytes.
fn provenance_files(folder: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    project_files(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/"))
        .collect()
}

/// IDs of the entities in the Working Changes.
fn changed_entities(orchestrator: &Orchestrator) -> Vec<String> {
    orchestrator
        .working_changes()
        .unwrap()
        .entries
        .into_iter()
        .map(|entry| entry.entity_id)
        .collect()
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator_with(FakeEngine::new(), user_data)
}
