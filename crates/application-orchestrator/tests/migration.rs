//! The migration of a project in the old format to the ID system of ADR 0019 when it is opened
//! (#465), at Seam B (ADR 0001): with a temporary project folder, the real Project Kernel and
//! real libgit2. A project from before has local branches besides `main` without a Branch Code;
//! opening gives each one its code, a commit „ID-System umgestellt“ on `main` with the codes in
//! `branch-codes.json` and one on the branch in which what exists only there gets a Branch ID.
//! A project with `main` alone, or whose branches have their codes, is in the new format and
//! stays as it is. The random parts come from the fixed sequence with seed 1 (`m23ynw`,
//! `02smkj`, …). Like `merge.rs`, this test program hides the machine's Git configuration and
//! sets the author in each repository.

use std::path::Path;
use std::sync::Mutex;

use application_orchestrator::{
    ChangeOperation, ChangeResult, MergeIntoMain, NewWindow, OpeningAnchor, Orchestrator,
    ParameterSetting, ProjectState, SwitchChoice, WallSide, connect_remote, merge_into_main_finish,
    merge_into_main_start, pull_remote, update_branch,
};
use git2::build::CheckoutBuilder;
use git2::{
    BranchType, ConfigLevel, IndexAddOption, Oid, Repository, RepositoryInitOptions, Signature,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from,
};

/// Scenario *Migration*: `main` and a branch from before, with a wall (and a window in it) that
/// only the branch has and another wall with the same ID in `main`.
#[test]
fn opening_a_project_in_the_old_format_gives_what_only_a_branch_has_a_branch_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    let main_wall = std::fs::read(folder.path().join("objects/wall-002/object.json")).unwrap();
    orchestrator.close_project();
    check_out_by_git(folder.path(), "variante");

    let state = orchestrator.open_project(folder.path()).unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_eq!(
        current_branch(&orchestrator),
        "variante",
        "the branch open before"
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    let wall = record(folder.path(), "objects/wall~VA-m23ynw/object.json");
    assert_eq!(wall["id"], "wall~VA-m23ynw");
    assert!(wall.get("branchId").is_none(), "{wall}");
    let window = record(
        folder.path(),
        "objects/wall~VA-m23ynw/window~VA-02smkj.json",
    );
    assert_eq!(
        (&window["id"], &window["references"]["hostRef"]),
        (&json!("window~VA-02smkj"), &json!("wall~VA-m23ynw"))
    );
    assert!(!folder.path().join("objects/wall-002").exists());
    let counters = &record(folder.path(), "id-counters.json")["counters"];
    assert_eq!(
        (&counters["wall"], counters.get("window")),
        (&json!(1), None),
        "back to the common state: these numbers were never in main"
    );
    assert_eq!(
        record(folder.path(), "branch-codes.json")["codes"],
        json!({ "variante": "VA" })
    );
    assert_eq!(
        message_on(folder.path(), "variante"),
        "ID-System umgestellt\n\n\
         - wall-002 heißt jetzt wall~VA-m23ynw\n\
         - window-001 heißt jetzt window~VA-02smkj\n"
    );
    assert_eq!(message_on(folder.path(), "main"), "ID-System umgestellt\n");
    let codes_on_main: Value =
        serde_json::from_str(&file_on(folder.path(), "main", "branch-codes.json").unwrap())
            .unwrap();
    assert_eq!(codes_on_main["codes"], json!({ "variante": "VA" }));

    orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(
        std::fs::read(folder.path().join("objects/wall-002/object.json")).unwrap(),
        main_wall,
        "the IDs in main stay"
    );
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    let state = orchestrator.merge_finish().unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_eq!(
        walls(folder.path()),
        ["objects/wall-001", "objects/wall-002", "objects/wall-003"],
        "no duplicate"
    );
    assert_eq!(
        record(folder.path(), "objects/wall-003/object.json")["branchId"],
        "wall~VA-m23ynw"
    );
}

/// A migrated project opens without a further commit, and so does one with `main` alone, which
/// is in the new format already.
#[test]
fn a_project_in_the_new_format_is_not_migrated() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    orchestrator.close_project();
    orchestrator.open_project(folder.path()).unwrap();
    let migrated = [tip(folder.path(), "main"), tip(folder.path(), "variante")];
    orchestrator.close_project();

    orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(
        [tip(folder.path(), "main"), tip(folder.path(), "variante")],
        migrated
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());

    let alone = ProjectFixture::empty_folder("Nur main");
    orchestrator.create_project(alone.path()).unwrap();
    set_test_author(alone.path());
    std::fs::remove_file(alone.path().join("branch-codes.json")).unwrap();
    orchestrator.model_commit("Projekt angelegt", "").unwrap();
    let committed = tip(alone.path(), "main");
    orchestrator.close_project();

    orchestrator.open_project(alone.path()).unwrap();

    assert_eq!(tip(alone.path(), "main"), committed);
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    assert!(!alone.path().join("branch-codes.json").exists());
}

/// Working Changes in a branch from before: opening asks (the state names the branch) and
/// migrates the others; „Abbrechen“ (no call) leaves the branch in the old format until the
/// next opening, which asks again; „Verwerfen“ migrates it.
#[test]
fn working_changes_in_a_branch_from_before_are_asked_for() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    orchestrator.close_project();
    check_out_by_git(folder.path(), "variante");
    rename_wall(&folder);

    let state = orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    assert_eq!(message_on(folder.path(), "variante"), "Wand mit Fenster\n");
    assert_eq!(message_on(folder.path(), "main"), "ID-System umgestellt\n");
    let main_after_first_opening = tip(folder.path(), "main");
    assert!(!orchestrator.working_changes().unwrap().entries.is_empty());
    assert!(folder.path().join("objects/wall-002/object.json").exists());
    orchestrator.close_project();

    let state = orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    assert_eq!(tip(folder.path(), "main"), main_after_first_opening);

    let state = orchestrator
        .migrate_current_branch(Some(SwitchChoice::Discard))
        .unwrap();

    assert_eq!(state.id_migration_pending, None);
    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    assert!(
        message_on(folder.path(), "variante").starts_with("ID-System umgestellt\n"),
        "{}",
        message_on(folder.path(), "variante")
    );
    assert_eq!(tip(folder.path(), "main"), main_after_first_opening);
    assert_eq!(
        walls(folder.path()),
        ["objects/wall-001", "objects/wall~VA-m23ynw"]
    );
}

/// Without an author in the Git configuration nothing can be committed (#678): the project opens,
/// and the question stands with this reason at each opening, until trying again migrates the branch.
#[test]
fn a_migration_without_an_author_waits_with_the_reason() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    orchestrator.close_project();
    check_out_by_git(folder.path(), "variante");
    remove_author(folder.path());

    for _ in 0..2 {
        let state = orchestrator.open_project(folder.path()).unwrap();
        assert_waits_for_an_author(&state);
        orchestrator.close_project();
    }
    orchestrator.open_project(folder.path()).unwrap();
    let state = orchestrator.migrate_current_branch(None).unwrap();
    assert_waits_for_an_author(&state);
    assert_eq!(message_on(folder.path(), "variante"), "Wand mit Fenster\n");

    set_test_author(folder.path());
    let state = orchestrator.migrate_current_branch(None).unwrap();

    assert_eq!(state.id_migration_pending, None);
    assert_eq!(state.id_migration_failure, None);
    assert!(message_on(folder.path(), "variante").starts_with("ID-System umgestellt\n"));
    assert_eq!(
        walls(folder.path()),
        ["objects/wall-001", "objects/wall~VA-m23ynw"]
    );
}

/// With Working Changes too, the author comes first, because neither answer would help without one;
/// trying again keeps the changes and asks about them then.
#[test]
fn a_migration_without_an_author_asks_about_the_working_changes_afterwards() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    orchestrator.close_project();
    check_out_by_git(folder.path(), "variante");
    rename_wall(&folder);
    remove_author(folder.path());
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert_waits_for_an_author(&state);

    set_test_author(folder.path());
    let state = orchestrator.migrate_current_branch(None).unwrap();

    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    assert_eq!(state.id_migration_failure, None);
    let wall = record(folder.path(), "objects/wall-002/object.json");
    assert_eq!(wall["name"], "Nordwand");
}

/// After a switch the question stands as after opening.
#[test]
fn a_switch_without_an_author_waits_with_the_reason() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    remove_author(folder.path());

    let state = orchestrator.switch_branch("variante", None).unwrap();

    assert_waits_for_an_author(&state);
}

/// A branch of the Remote from before is migrated when it is first checked out.
#[test]
fn a_remote_branch_from_before_is_migrated_when_first_checked_out() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = old_project_with_a_branch(&user_data, &folder);
    drop(orchestrator);
    let remote = ProjectFixture::empty_folder("remote.git");
    Repository::init_opts(
        remote.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    Repository::open(folder.path())
        .unwrap()
        .remote_anonymous(&remote.path().to_string_lossy())
        .unwrap()
        .push(
            &[
                "refs/heads/main:refs/heads/main",
                "refs/heads/variante:refs/heads/variante",
            ],
            None,
        )
        .unwrap();
    let second = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&remote.path().to_string_lossy(), second.path()).unwrap();
    set_test_author(second.path());
    let mut orchestrator = support::orchestrator(&user_data);
    orchestrator.open_project(second.path()).unwrap();
    assert_eq!(message_on(second.path(), "main"), "Andere Wand\n");

    let state = orchestrator.switch_branch("variante", None).unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_eq!(
        message_on(second.path(), "variante"),
        "ID-System umgestellt\n\n\
         - wall-002 heißt jetzt wall~VA-m23ynw\n\
         - window-001 heißt jetzt window~VA-02smkj\n"
    );
    assert_eq!(
        record(second.path(), "objects/wall~VA-m23ynw/object.json")["id"],
        "wall~VA-m23ynw"
    );
    assert_eq!(
        orchestrator.current_branch_code().unwrap().as_deref(),
        Some("VA")
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
}

/// A branch from before that comes up while the project is open, e.g. of another Git tool, is
/// migrated when it is switched to, not only at the next opening.
#[test]
fn a_local_branch_from_before_is_migrated_when_switched_to() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);

    let state = orchestrator.switch_branch("variante", None).unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_eq!(state.id_migration_pending, None);
    assert_eq!(
        message_on(folder.path(), "variante"),
        "ID-System umgestellt\n\n\
         - wall-002 heißt jetzt wall~VA-m23ynw\n\
         - window-001 heißt jetzt window~VA-02smkj\n"
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
}

/// „Abbrechen“ of the question, then a switch with „Erst committen“ and back: the branch is
/// migrated with what was committed.
#[test]
fn after_an_aborted_question_a_switch_and_back_migrates_the_branch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    orchestrator.close_project();
    check_out_by_git(folder.path(), "variante");
    rename_wall(&folder);
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    created(&create_wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]));

    let choice = SwitchChoice::Commit {
        title: "Dritte Wand".to_string(),
        description: String::new(),
    };
    orchestrator.switch_branch("main", Some(choice)).unwrap();
    assert_eq!(message_on(folder.path(), "variante"), "Dritte Wand\n");
    let state = orchestrator.switch_branch("variante", None).unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert!(
        message_on(folder.path(), "variante").starts_with("ID-System umgestellt\n"),
        "{}",
        message_on(folder.path(), "variante")
    );
    assert_eq!(walls(folder.path()).len(), 3);
    assert!(!folder.path().join("objects/wall-002/object.json").exists());
}

/// „Neuer Branch“ from a branch whose question was aborted: the new branch takes the Working
/// Changes along and waits in its place, also after opening again; the answer migrates it to the
/// code it was given.
#[test]
fn a_new_branch_from_one_that_waits_is_migrated_too() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    orchestrator.close_project();
    check_out_by_git(folder.path(), "variante");
    rename_wall(&folder);
    orchestrator.open_project(folder.path()).unwrap();

    orchestrator.create_branch("neu", Some("NB")).unwrap();

    let state = orchestrator.project_state().unwrap();
    assert_eq!(state.id_migration_pending.as_deref(), Some("neu"));
    orchestrator.close_project();
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(state.id_migration_pending.as_deref(), Some("neu"));
    // `variante` has no Working Changes any more.
    assert!(message_on(folder.path(), "variante").starts_with("ID-System umgestellt\n"));

    let state = orchestrator
        .migrate_current_branch(Some(SwitchChoice::Commit {
            title: "Wand umbenannt".to_string(),
            description: String::new(),
        }))
        .unwrap();

    assert_eq!(state.id_migration_pending, None);
    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    let message = message_on(folder.path(), "neu");
    assert!(
        message.contains("- wall-002 heißt jetzt wall~NB-"),
        "{message}"
    );
    assert_eq!(walls(folder.path()).len(), 2);
    assert!(walls(folder.path())[1].starts_with("objects/wall~NB-"));
    assert_eq!(
        orchestrator.current_branch_code().unwrap().as_deref(),
        Some("NB")
    );
}

/// „Branch hier anlegen“ at a commit of a branch from before the ID system: what only this commit
/// has gets a Branch ID with the code of the new branch, after the commit that adds the code.
#[test]
fn a_new_branch_at_a_commit_from_before_gets_branch_ids() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    let before = tip(folder.path(), "variante");
    orchestrator.close_project();
    orchestrator.open_project(folder.path()).unwrap();

    let state = orchestrator
        .create_branch_at("rückblick", Some("RB"), &before, None)
        .unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    let message = message_on(folder.path(), "rückblick");
    assert!(
        message.starts_with("ID-System umgestellt\n\n- wall-002 heißt jetzt wall~RB-"),
        "{message}"
    );
    assert_eq!(walls(folder.path())[0], "objects/wall-001");
    assert!(walls(folder.path())[1].starts_with("objects/wall~RB-"));
    assert_eq!(
        orchestrator.current_branch_code().unwrap().as_deref(),
        Some("RB")
    );

    // At a commit of `main` every ID is a Main ID already: only the code is added.
    let before = tip(folder.path(), "main");
    orchestrator
        .create_branch_at("zweiter", Some("ZW"), &before, None)
        .unwrap();
    assert_eq!(
        message_on(folder.path(), "zweiter"),
        "Branch zweiter angelegt (Kürzel ZW)\n"
    );
}

/// #682: both sides have a new `wall-002`. The wall of `main` keeps its ID, and the one of the
/// branch from before gets a Branch ID first and the next Main ID with the merge.
#[test]
fn merging_a_branch_from_before_keeps_the_ids_of_main() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    let own = record(folder.path(), "objects/wall-002/object.json");

    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    let state = orchestrator.merge_finish().unwrap();

    assert!(state.moved_ids.is_empty(), "{:?}", state.moved_ids);
    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_arrived_beside(folder.path(), &own);
    assert_eq!(
        message_on(folder.path(), "variante"),
        "ID-System umgestellt\n\n\
         - wall-002 heißt jetzt wall~VA-m23ynw\n\
         - window-001 heißt jetzt window~VA-02smkj\n"
    );
}

/// The same with a Remote, whose `main` is ahead: „In main mergen“ brings it up first.
#[test]
fn merging_a_branch_from_before_into_main_with_a_remote_keeps_the_ids_of_main() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = Mutex::new(old_project_with_a_branch(&user_data, &folder));
    let own = record(folder.path(), "objects/wall-002/object.json");
    let remote = remote_ahead(&orchestrator);

    let started = merge_into_main_start(&orchestrator, "variante").unwrap();
    assert!(
        matches!(started, MergeIntoMain::Merging { .. }),
        "{started:?}"
    );
    {
        let mut orchestrator = orchestrator.lock().unwrap();
        orchestrator.merge_keep_all().unwrap();
        orchestrator.merge_take_all_without_conflict().unwrap();
    }
    let finished = merge_into_main_finish(&orchestrator).unwrap();

    let MergeIntoMain::Finished { project } = finished else {
        panic!("not finished: {finished:?}");
    };
    assert!(project.moved_ids.is_empty(), "{:?}", project.moved_ids);
    assert_arrived_beside(folder.path(), &own);
    assert_eq!(tip(remote.path(), "main"), tip(folder.path(), "main"));
}

/// Without an author the branch cannot be migrated: no merge starts, and no branch moves, not even
/// `main` to the Remote.
#[test]
fn a_merge_of_a_branch_from_before_that_cannot_be_migrated_is_refused_with_the_reason() {
    for with_remote in [false, true] {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let orchestrator = Mutex::new(old_project_with_a_branch(&user_data, &folder));
        let _remote = with_remote.then(|| remote_ahead(&orchestrator));
        remove_author(folder.path());
        let tips = || ["main", "variante"].map(|branch| tip(folder.path(), branch));
        let before = tips();

        let error = merge_into_main_start(&orchestrator, "variante")
            .unwrap_err()
            .to_string();

        for part in ["„variante“", "nicht umstellen", "Autor", "user.name"] {
            assert!(error.contains(part), "{part}: {error}");
        }
        assert_eq!(tips(), before, "with a Remote: {with_remote}");
        let orchestrator = orchestrator.lock().unwrap();
        assert_eq!(orchestrator.merge_state().unwrap(), None);
        assert!(orchestrator.working_changes().unwrap().entries.is_empty());
        assert_eq!(walls(folder.path()).len(), 2);
    }
}

/// A branch from before that has nothing `main` lacks stays as it is: there is nothing to merge.
#[test]
fn a_branch_from_before_with_nothing_to_merge_is_not_migrated() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    let repository = Repository::open(folder.path()).unwrap();
    let main = repository.head().unwrap().peel_to_commit().unwrap();
    repository.branch("alt", &main, false).unwrap();

    let error = orchestrator.merge_start("alt").unwrap_err().to_string();

    assert!(error.contains("nichts zu mergen"), "{error}");
    assert_eq!(tip(folder.path(), "alt"), main.id().to_string());
}

/// „Aus Branch übernehmen“ from a branch from before: the wall chosen by its ID from before comes
/// beside the one of `main` with the same ID, with its Branch ID as `branchId`.
#[test]
fn taking_over_from_a_branch_from_before_gives_the_wall_a_main_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    let own = record(folder.path(), "objects/wall-002/object.json");

    let result = orchestrator
        .take_over_from_branch("variante", &["wall-002".to_string()])
        .unwrap();

    assert_accepted(&result);
    assert_arrived_beside(folder.path(), &own);
}

/// #682: the kernel refuses the window without its wall after the branch was migrated. The view then
/// shows the new IDs, and the second try with them is taken over.
#[test]
fn a_take_over_refused_after_the_migration_works_the_second_time() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    let own = record(folder.path(), "objects/wall-002/object.json");

    let error = orchestrator
        .take_over_from_branch("variante", &["window-001".to_string()])
        .unwrap_err()
        .to_string();
    assert!(error.contains("fehlt in main"), "{error}");
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());

    let result = orchestrator
        .take_over_from_branch(
            "variante",
            &["wall~VA-m23ynw".to_string(), "window~VA-02smkj".to_string()],
        )
        .unwrap();

    assert_accepted(&result);
    assert_arrived_beside(folder.path(), &own);
}

/// Without an author the branch cannot be migrated, so nothing of it is taken over.
#[test]
fn a_take_over_from_a_branch_from_before_that_cannot_be_migrated_is_refused_with_the_reason() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    remove_author(folder.path());
    let before = tip(folder.path(), "variante");

    let error = orchestrator
        .take_over_from_branch("variante", &["wall-002".to_string()])
        .unwrap_err()
        .to_string();

    for part in ["„variante“", "nicht umstellen", "Autor", "user.name"] {
        assert!(error.contains(part), "{part}: {error}");
    }
    assert_eq!(tip(folder.path(), "variante"), before);
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    assert_eq!(walls(folder.path()).len(), 2);
}

/// Two clones: `origin/variante` has a commit this computer lacks, one from before or the migration
/// itself. Migrated here too, the same wall would get two Branch IDs. So neither a merge nor a
/// checkout nor „Branch aktualisieren“ migrates it, each says that the Pull comes first, and after
/// the Pull the wall is there once.
#[test]
fn a_branch_from_before_behind_its_upstream_is_migrated_only_after_the_pull() {
    for migrated_there in [false, true] {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let orchestrator = Mutex::new(old_project_with_a_branch(&user_data, &folder));
        let remote = ProjectFixture::empty_folder("remote.git");
        let bare = Repository::init_opts(
            remote.path(),
            RepositoryInitOptions::new().bare(true).initial_head("main"),
        )
        .unwrap();
        push_with_upstream(folder.path(), remote.path(), &["main", "variante"]);
        if migrated_there {
            let second = ProjectFixture::empty_folder("Zweiter Rechner");
            Repository::clone(&remote.path().to_string_lossy(), second.path()).unwrap();
            set_test_author(second.path());
            let mut there = support::orchestrator(&user_data);
            there.open_project(second.path()).unwrap();
            there.switch_branch("variante", None).unwrap();
            there.close_project();
            push_with_upstream(second.path(), remote.path(), &["variante"]);
        } else {
            let last = bare
                .find_reference("refs/heads/variante")
                .unwrap()
                .peel_to_commit()
                .unwrap();
            let author = Signature::now("Max", "max@example.invalid").unwrap();
            bare.commit(
                Some("refs/heads/variante"),
                &author,
                &author,
                "Von Max\n",
                &last.tree().unwrap(),
                &[&last],
            )
            .unwrap();
        }
        let before = tip(folder.path(), "variante");
        let assert_pull_first = |reason: &str| {
            for part in ["„origin/variante“", "Pull"] {
                assert!(reason.contains(part), "{part}: {reason}");
            }
            assert_eq!(tip(folder.path(), "variante"), before);
        };

        let refused = merge_into_main_start(&orchestrator, "variante").unwrap_err();
        assert_pull_first(&refused.to_string());
        let state = orchestrator
            .lock()
            .unwrap()
            .switch_branch("variante", None)
            .unwrap();
        assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
        assert_pull_first(state.id_migration_failure.as_deref().unwrap());
        let refused = update_branch(&orchestrator).unwrap_err();
        assert_pull_first(&refused.to_string());

        pull_remote(&orchestrator, None).unwrap();

        let state = orchestrator.lock().unwrap().project_state().unwrap();
        assert_eq!(state.id_migration_pending, None);
        assert_eq!(
            walls(folder.path()),
            ["objects/wall-001", "objects/wall~VA-m23ynw"],
            "migrated there: {migrated_there}"
        );
    }
}

/// Into another branch than `main` a branch from before merges as it did before #682: the second
/// merge knows the wall of the first one.
#[test]
fn a_second_merge_of_a_branch_from_before_into_another_branch_changes_the_same_wall() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
    let repository = Repository::open(folder.path()).unwrap();
    let variante = || {
        repository
            .find_branch("variante", BranchType::Local)
            .unwrap()
            .get()
            .peel_to_commit()
            .unwrap()
    };
    let first = variante().parent_id(0).unwrap().to_string();
    orchestrator
        .create_branch_at("bau", Some("BA"), &first, None)
        .unwrap();
    let merge = |orchestrator: &mut Orchestrator| {
        orchestrator.merge_start("variante").unwrap();
        orchestrator.merge_keep_all().unwrap();
        orchestrator.merge_take_all_without_conflict().unwrap();
        orchestrator.merge_finish().unwrap()
    };
    merge(&mut orchestrator);

    let path = Path::new("objects/wall-002/object.json");
    let last = variante();
    let tree = last.tree().unwrap();
    let blob = tree.get_path(path).unwrap().to_object(&repository).unwrap();
    let mut wall: Value = serde_json::from_slice(blob.as_blob().unwrap().content()).unwrap();
    wall["name"] = json!("Nordwand");
    let blob = repository.blob(format!("{wall:#}\n").as_bytes()).unwrap();
    let tree = git2::build::TreeUpdateBuilder::new()
        .upsert(path, blob, git2::FileMode::Blob)
        .create_updated(&repository, &tree)
        .unwrap();
    let author = repository.signature().unwrap();
    let renamed = repository
        .commit(
            Some("refs/heads/variante"),
            &author,
            &author,
            "Anderer Name\n",
            &repository.find_tree(tree).unwrap(),
            &[&last],
        )
        .unwrap();

    let project = merge(&mut orchestrator);

    assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
    assert_eq!(
        walls(folder.path()),
        ["objects/wall-001", "objects/wall-002"]
    );
    let wall = record(folder.path(), "objects/wall-002/object.json");
    assert_eq!(wall["name"], "Nordwand");
    assert_eq!(tip(folder.path(), "variante"), renamed.to_string());
}

/// Another branch that cannot be migrated, here because Git has it locked, is none of the current
/// one: without Working Changes that is migrated, and with them the question about them stands.
#[test]
fn another_branch_that_cannot_be_migrated_does_not_stop_the_current_one() {
    for with_working_changes in [false, true] {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let mut orchestrator = old_project_with_a_branch(&user_data, &folder);
        orchestrator.close_project();
        let repository = Repository::open(folder.path()).unwrap();
        let variante = Oid::from_str(&tip(folder.path(), "variante")).unwrap();
        let commit = repository.find_commit(variante).unwrap();
        repository.branch("alt", &commit, false).unwrap();
        check_out_by_git(folder.path(), "variante");
        std::fs::write(folder.path().join(".git/refs/heads/alt.lock"), "").unwrap();
        if with_working_changes {
            rename_wall(&folder);
        }

        let state = orchestrator.open_project(folder.path()).unwrap();

        assert_eq!(state.id_migration_failure, None);
        assert_eq!(tip(folder.path(), "alt"), variante.to_string());
        if with_working_changes {
            assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
            assert_eq!(tip(folder.path(), "variante"), variante.to_string());
        } else {
            assert_eq!(state.id_migration_pending, None);
            assert!(message_on(folder.path(), "variante").starts_with("ID-System umgestellt\n"));
        }
    }
}

/// Pushes `branches` of the project in `folder` to the Remote `origin` at `remote`, which is their
/// Upstream then, by Git alone.
fn push_with_upstream(folder: &Path, remote: &Path, branches: &[&str]) {
    let repository = Repository::open(folder).unwrap();
    let mut origin = repository
        .find_remote("origin")
        .or_else(|_| repository.remote("origin", &remote.to_string_lossy()))
        .unwrap();
    let refspecs: Vec<String> = branches
        .iter()
        .map(|branch| format!("refs/heads/{branch}:refs/heads/{branch}"))
        .collect();
    origin.push(&refspecs, None).unwrap();
    origin.fetch::<&str>(&[], None, None).unwrap();
    for branch in branches {
        repository
            .find_branch(branch, BranchType::Local)
            .unwrap()
            .set_upstream(Some(&format!("origin/{branch}")))
            .unwrap();
    }
}

/// A branch only the Remote has is not there for „Aus Branch übernehmen“, as for a merge.
#[test]
fn a_branch_only_the_remote_has_is_neither_taken_over_from_nor_merged() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = Mutex::new(old_project_with_a_branch(&user_data, &folder));
    let _remote = remote_ahead(&orchestrator);
    let repository = Repository::open(folder.path()).unwrap();
    let variante = Oid::from_str(&tip(folder.path(), "variante")).unwrap();
    repository
        .reference("refs/remotes/origin/fassade", variante, false, "Fetch")
        .unwrap();
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let branches = orchestrator.branches().unwrap();
    assert!(
        branches
            .iter()
            .any(|branch| branch.name == "fassade" && branch.remote_only),
        "{branches:?}"
    );

    let taken_over = orchestrator
        .take_over_from_branch("fassade", &["wall-002".to_string()])
        .unwrap_err();
    let merged = orchestrator.merge_start("fassade").unwrap_err();

    assert_eq!(
        taken_over.to_string(),
        "Einen Branch „fassade“ gibt es nicht."
    );
    assert_eq!(taken_over.to_string(), merged.to_string());
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
}

/// „Branch aktualisieren“ of a branch from before, whose migration waits: it is migrated first, so
/// `main` keeps its `wall-002` and the wall of the branch gets a Branch ID. The same with
/// `origin/main` and with a merge of `main` started from the list of the branches.
#[test]
fn updating_a_branch_from_before_keeps_the_ids_of_main() {
    for (with_remote, by_merge) in [(false, false), (true, false), (false, true)] {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let orchestrator = Mutex::new(old_project_with_a_branch(&user_data, &folder));
        let main_wall = record(folder.path(), "objects/wall-002/object.json");
        let _remote = with_remote.then(|| remote_ahead(&orchestrator));
        let main = tip(folder.path(), "main");
        open_on_the_branch_from_before(&orchestrator, folder.path());
        set_test_author(folder.path());

        let state = if by_merge {
            orchestrator.lock().unwrap().merge_start("main").unwrap()
        } else {
            update_branch(&orchestrator).unwrap()
        };

        let source = if with_remote { "origin/main" } else { "main" };
        assert_eq!(
            (state.source.as_str(), state.target.as_str()),
            (source, "variante")
        );
        assert_eq!(
            message_on(folder.path(), "variante"),
            "ID-System umgestellt\n\n\
             - wall-002 heißt jetzt wall~VA-m23ynw\n\
             - window-001 heißt jetzt window~VA-02smkj\n"
        );
        let mut orchestrator = orchestrator.lock().unwrap();
        let project = orchestrator.project_state().unwrap();
        assert_eq!(project.id_migration_pending, None);
        assert_eq!(project.id_migration_failure, None);
        orchestrator.merge_keep_all().unwrap();
        orchestrator.merge_take_all_without_conflict().unwrap();
        let project = orchestrator.merge_finish().unwrap();

        assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
        assert_eq!(
            walls(folder.path()),
            [
                "objects/wall-001",
                "objects/wall-002",
                "objects/wall~VA-m23ynw"
            ]
        );
        assert_eq!(
            record(folder.path(), "objects/wall-002/object.json"),
            main_wall
        );
        assert_eq!(tip(folder.path(), "main"), main);
    }
}

/// After an aborted update the open project is the migrated branch: a new wall gets a Branch ID.
#[test]
fn an_aborted_update_leaves_the_migrated_branch_open() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = Mutex::new(old_project_with_a_branch(&user_data, &folder));
    open_on_the_branch_from_before(&orchestrator, folder.path());
    set_test_author(folder.path());

    update_branch(&orchestrator).unwrap();

    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_abort();
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    assert_eq!(
        walls(folder.path()),
        ["objects/wall-001", "objects/wall~VA-m23ynw"]
    );
    let wall = created(&create_wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]));
    assert!(wall.starts_with("wall~VA-"), "{wall}");
}

/// Without an author nothing is updated, and with Working Changes the rule for them comes first:
/// neither moves a branch or changes a file.
#[test]
fn an_update_of_a_branch_from_before_that_cannot_be_migrated_is_refused_with_the_reason() {
    for with_working_changes in [false, true] {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let orchestrator = Mutex::new(old_project_with_a_branch(&user_data, &folder));
        open_on_the_branch_from_before(&orchestrator, folder.path());
        let parts: &[&str] = if with_working_changes {
            set_test_author(folder.path());
            rename_wall(&folder);
            &["Branch aktualisieren", "ohne Working Changes"]
        } else {
            &["„variante“", "nicht umstellen", "Autor", "user.name"]
        };
        let tips = || ["main", "variante"].map(|branch| tip(folder.path(), branch));
        let before = tips();
        let wall = record(folder.path(), "objects/wall-002/object.json");

        let error = update_branch(&orchestrator).unwrap_err().to_string();

        for part in parts {
            assert!(error.contains(part), "{part}: {error}");
        }
        assert_eq!(tips(), before);
        assert_eq!(record(folder.path(), "objects/wall-002/object.json"), wall);
        assert_eq!(
            walls(folder.path()),
            ["objects/wall-001", "objects/wall-002"]
        );
        assert_eq!(orchestrator.lock().unwrap().merge_state().unwrap(), None);
    }
}

/// Opens the project of [`old_project_with_a_branch`] on `variante` without an author, so that the
/// branch stays from before.
fn open_on_the_branch_from_before(orchestrator: &Mutex<Orchestrator>, folder: &Path) {
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.close_project();
    check_out_by_git(folder, "variante");
    remove_author(folder);
    let state = orchestrator.open_project(folder).unwrap();
    assert_waits_for_an_author(&state);
}

/// Beside the wall `own` of `main`, unchanged, the wall of `variante` arrived with its window, each
/// with a Main ID and the Branch ID the migration gave it.
#[track_caller]
fn assert_arrived_beside(folder: &Path, own: &Value) {
    assert_eq!(&record(folder, "objects/wall-002/object.json"), own);
    assert_eq!(
        walls(folder),
        ["objects/wall-001", "objects/wall-002", "objects/wall-003"]
    );
    let wall = record(folder, "objects/wall-003/object.json");
    assert_eq!(wall["branchId"], "wall~VA-m23ynw");
    let window = record(folder, "objects/wall-003/window-001.json");
    assert_eq!(window["branchId"], "window~VA-02smkj");
}

/// Connects the project with a new Remote, whose `main` then gets a commit more, without a change
/// of a file.
fn remote_ahead(orchestrator: &Mutex<Orchestrator>) -> ProjectFixture {
    let remote = ProjectFixture::empty_folder("remote.git");
    let repository = Repository::init_opts(
        remote.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    connect_remote(orchestrator, &remote.path().to_string_lossy()).unwrap();
    let main = repository
        .find_reference("refs/heads/main")
        .unwrap()
        .peel_to_commit()
        .unwrap();
    let author = Signature::now("Max", "max@example.invalid").unwrap();
    let tree = main.tree().unwrap();
    repository
        .commit(
            Some("refs/heads/main"),
            &author,
            &author,
            "Von Max\n",
            &tree,
            &[&main],
        )
        .unwrap();
    remote
}

/// An old project: a wall on `main`, committed; the branch `variante` made from there by Git
/// alone, as before #455 (no Branch Code, no `branch-codes.json`), with a wall `wall-002` and a
/// window `window-001` in it, committed; back on `main` another wall `wall-002`, committed.
/// The project stays open on `main`.
fn old_project_with_a_branch(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    std::fs::remove_file(folder.path().join("branch-codes.json")).unwrap();
    created(&create_wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]));
    orchestrator.model_commit("Erste Wand", "").unwrap();
    let wall = created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    let window = created(&create_window(&mut orchestrator, &wall));
    assert_eq!([wall.as_str(), window.as_str()], ["wall-002", "window-001"]);
    orchestrator.close_project();
    let variante = commit_beside_main(folder.path(), "Wand mit Fenster\n");
    orchestrator.open_project(folder.path()).unwrap();
    let wall = created(&create_wall(&mut orchestrator, [0.0, 6.0], [4.0, 6.0]));
    assert_eq!(wall, "wall-002");
    orchestrator.model_commit("Andere Wand", "").unwrap();
    // Last, so that Formwerk has not seen the branch yet.
    let repository = Repository::open(folder.path()).unwrap();
    let commit = repository.find_commit(variante).unwrap();
    repository.branch("variante", &commit, false).unwrap();
    orchestrator
}

/// Commits everything in `folder` after the last commit of `main`, but on no branch, and puts the
/// folder back to `main`, by Git alone; gives the ID of the commit.
fn commit_beside_main(folder: &Path, message: &str) -> Oid {
    let repository = Repository::open(folder).unwrap();
    let mut index = repository.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let author = repository.signature().unwrap();
    let main = repository.head().unwrap().peel_to_commit().unwrap();
    let commit = repository
        .commit(None, &author, &author, message, &tree, &[&main])
        .unwrap();
    repository
        .checkout_head(Some(CheckoutBuilder::new().force().remove_untracked(true)))
        .unwrap();
    commit
}

/// Gives the wall `wall-002` in `folder` another name, a Working Change.
fn rename_wall(folder: &ProjectFixture) {
    let path = "objects/wall-002/object.json";
    let mut wall = record(folder.path(), path);
    wall["name"] = json!("Nordwand");
    folder.write(path, format!("{wall:#}\n"));
}

/// Takes the author out of the configuration of the repository in `folder`.
fn remove_author(folder: &Path) {
    let config = Repository::open(folder).unwrap().config().unwrap();
    let mut config = config.open_level(ConfigLevel::Local).unwrap();
    for setting in ["user.name", "user.email"] {
        config.remove(setting).unwrap();
    }
}

/// `variante` waits because the Git configuration names no author.
#[track_caller]
fn assert_waits_for_an_author(state: &ProjectState) {
    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    let failure = state.id_migration_failure.as_deref().unwrap_or_default();
    for part in ["Autor", "user.name", "user.email"] {
        assert!(failure.contains(part), "{part}: {failure}");
    }
}

/// Checks the branch `name` out by Git alone, without Formwerk migrating it.
fn check_out_by_git(folder: &Path, name: &str) {
    let repository = Repository::open(folder).unwrap();
    repository.set_head(&format!("refs/heads/{name}")).unwrap();
    repository
        .checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();
}

fn create_wall(orchestrator: &mut Orchestrator, start: [f64; 2], end: [f64; 2]) -> ChangeResult {
    orchestrator.create_wall(&wall_from(start, end)).unwrap()
}

fn create_window(orchestrator: &mut Orchestrator, wall: &str) -> ChangeResult {
    orchestrator
        .create_window(&NewWindow {
            host_ref: wall.to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![ParameterSetting::number("width", 1.0)],
        })
        .unwrap()
}

/// The ID of the one Project Entity the accepted change `result` created.
fn created(result: &ChangeResult) -> String {
    assert_accepted(result);
    let created: Vec<String> = result
        .entries
        .iter()
        .filter(|entry| entry.operation == ChangeOperation::Created)
        .map(|entry| entry.entity_id.clone())
        .collect();
    assert_eq!(created.len(), 1, "{created:?}");
    created.into_iter().next().unwrap()
}

fn current_branch(orchestrator: &Orchestrator) -> String {
    orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .find(|branch| branch.current)
        .unwrap()
        .name
}

/// The JSON of the record at `path` in the project folder `folder`.
fn record(folder: &Path, path: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(path)).unwrap()).unwrap()
}

/// The folders of the walls in the project folder, sorted.
fn walls(folder: &Path) -> Vec<String> {
    folder_contents(folder)
        .into_iter()
        .filter_map(|(path, _)| {
            path.strip_suffix("/object.json")
                .filter(|folder| folder.starts_with("objects/wall"))
                .map(str::to_string)
        })
        .collect()
}

/// The message of the last commit of the local branch `branch`.
fn message_on(folder: &Path, branch: &str) -> String {
    let repository = Repository::open(folder).unwrap();
    let commit = repository
        .find_branch(branch, BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    commit.message().unwrap().to_string()
}

/// The last commit of the local branch `branch`.
fn tip(folder: &Path, branch: &str) -> String {
    let repository = Repository::open(folder).unwrap();
    let commit = repository
        .find_branch(branch, BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    commit.id().to_string()
}

/// The text of the file `path` in the last commit of the local branch `branch`.
fn file_on(folder: &Path, branch: &str, path: &str) -> Option<String> {
    let repository = Repository::open(folder).unwrap();
    let tree = repository
        .find_branch(branch, BranchType::Local)
        .unwrap()
        .get()
        .peel_to_tree()
        .unwrap();
    let entry = tree.get_path(Path::new(path)).ok()?;
    let blob = entry
        .to_object(&repository)
        .unwrap()
        .peel_to_blob()
        .unwrap();
    Some(String::from_utf8(blob.content().to_vec()).unwrap())
}
