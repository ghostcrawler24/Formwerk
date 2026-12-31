//! The migration of the old Freeforms when a project is opened (#553), at Seam B (ADR 0001): with
//! a temporary project folder, the real Project Kernel and real libgit2. The project is
//! `fixtures/old-freeform/` from before M5.3: a wall, a box „Pflanzentrog“ `generic-001` that is
//! a `genericObject` with `parameters.kind` `primitive`, an imported mesh `generic-002`, and a
//! Comment Thread and a Note about the box. Git alone makes its branches and commits, as
//! Formwerk refuses to commit the old format. Like `migration.rs`, this test program hides the
//! machine's Git configuration and sets the author in each repository.

use std::path::Path;
use std::sync::Mutex;

use application_orchestrator::{
    CompareBase, Orchestrator, OrchestratorError, ProjectState, PullOutcome, Stage, SwitchChoice,
    pull_remote,
};
use git2::build::CheckoutBuilder;
use git2::{BranchType, IndexAddOption, Repository, RepositoryInitOptions};
use serde_json::{Value, json};

mod support;
use support::{
    ProjectFixture, UserDataFolder, fixture_project, folder_contents,
    hide_machine_git_configuration, set_test_author,
};

const OLD: &str = "objects/generic-001/object.json";
const NEW: &str = "objects/freeform-001/object.json";
const MESSAGE: &str = "Freiform umgestellt\n\n- generic-001 heißt jetzt freeform-001\n";

#[test]
fn opening_a_project_with_an_old_freeform_migrates_it_in_a_commit() {
    let folder = old_project();
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(folder.path(), "main"), MESSAGE);
    assert_eq!(
        objects(folder.path()),
        ["freeform-001", "generic-002", "wall-001"]
    );
    let freeform = record(folder.path(), NEW);
    assert_eq!(freeform["type"], "freeform");
    assert_eq!(
        freeform["parameters"],
        json!({ "size": [2.0, 0.5, 0.75], "bepflanzung": "Lavendel" })
    );
    assert_eq!(freeform["placement"]["origin"], json!([1.0, 2.0, 0.0]));
    assert_eq!(freeform["layerRef"], "layer-002");
    assert_eq!(freeform["references"]["baseStorey"], "storey-ground");
    assert_eq!(freeform["lieferant"], "Gartenbau Muster");
    assert_eq!(
        record(folder.path(), "id-counters.json")["counters"]["freeform"],
        1
    );
    assert_eq!(
        record(folder.path(), "objects/generic-002/object.json")["type"],
        "genericObject",
        "an imported mesh stays an Object"
    );
}

/// The reference of the Comment Thread follows; the texts stay, and the old ID in them resolves.
#[test]
fn comments_and_notes_find_the_freeform_after_it() {
    let folder = old_project();
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    open(&mut orchestrator, &folder);

    let comment = record(folder.path(), "comments/comment-001.json");
    assert_eq!(comment["references"]["objectRefs"], json!(["freeform-001"]));
    let note = record(folder.path(), "notes/note-001.json");
    assert_eq!(note["text"], "Trog #generic-001 im Frühling bepflanzen");
    let resolved = orchestrator.resolve_id("generic-001").unwrap();
    assert_eq!(
        (resolved.current.as_str(), resolved.record.as_str()),
        ("freeform-001", "freeform-001")
    );
}

/// Each branch gets a commit of its own without a checkout, with the same new ID for the box
/// both have; a later merge has it once, with the change of the branch.
#[test]
fn a_freeform_in_several_branches_gets_one_id_and_merges_as_one() {
    let folder = old_project();
    branch_with(&folder, "variante", |folder| {
        change_record(folder, OLD, |json| json["name"] = json!("Hochbeet"));
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_new_format(&state, &orchestrator);
    assert_eq!(current_branch(&orchestrator), "main");
    for branch in ["main", "variante"] {
        assert_eq!(message_on(folder.path(), branch), MESSAGE, "{branch}");
        assert!(file_on(folder.path(), branch, OLD).is_none());
        assert!(file_on(folder.path(), branch, NEW).is_some());
    }

    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    let state = orchestrator.merge_finish().unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(
        objects(folder.path()),
        ["freeform-001", "generic-002", "wall-001"]
    );
    assert_eq!(record(folder.path(), NEW)["name"], "Hochbeet");
}

/// `main` gives out the numbers: it learns the one of a Freeform only a branch still has.
#[test]
fn main_keeps_the_number_of_a_freeform_only_a_branch_has() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    std::fs::remove_dir_all(folder.path().join("objects/generic-001")).unwrap();
    std::fs::remove_file(folder.path().join("comments/comment-001.json")).unwrap();
    commit_by_git(folder.path(), "Trog gelöscht");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(folder.path(), "variante"), MESSAGE);
    assert_eq!(message_on(folder.path(), "main"), "Freiform umgestellt\n");
    assert_eq!(objects(folder.path()), ["generic-002", "wall-001"]);
    assert_eq!(
        record(folder.path(), "id-counters.json")["counters"]["freeform"],
        1
    );
}

#[test]
fn a_second_opening_and_a_project_without_an_old_freeform_make_no_commit() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);
    let tips = [tip(folder.path(), "main"), tip(folder.path(), "variante")];
    orchestrator.close_project();

    let state = open(&mut orchestrator, &folder);

    assert_new_format(&state, &orchestrator);
    assert_eq!(
        [tip(folder.path(), "main"), tip(folder.path(), "variante")],
        tips
    );

    for name in ["valid-freeform", "valid-generic-object-asset-reference"] {
        let folder = fixture_project(name);
        repository(&folder);
        orchestrator.close_project();
        orchestrator
            .profiled("open_project", |orchestrator| {
                orchestrator.open_project(folder.path())
            })
            .unwrap();
        assert_eq!(
            message_on(folder.path(), "main"),
            "Projekt angelegt",
            "{name}"
        );
        // The last commit counts because opening adds the supplied CAD Attributes that the fixture
        // lacks: they are its Working Changes, which every state carries (#629).
        assert_eq!(
            orchestrator
                .last_profile()
                .unwrap()
                .stage(Stage::Load)
                .count,
            2,
            "{name}: the project and its last commit, but no state of a branch for the migration"
        );
    }
}

/// Working Changes: opening asks and commits nothing on `main`, nor on the other branches, whose
/// numbers `main` gives out; „Abbrechen“ (no call) leaves it so until the next opening.
#[test]
fn working_changes_are_asked_for_and_can_be_discarded() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    change_record(&folder, "notes/note-001.json", |json| {
        json["title"] = json!("Hof");
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    for _ in 0..2 {
        let state = open(&mut orchestrator, &folder);

        assert_eq!(state.id_migration_pending.as_deref(), Some("main"));
        assert_eq!(message_on(folder.path(), "main"), "Projekt angelegt");
        assert_eq!(message_on(folder.path(), "variante"), "variante");
        assert_eq!(record(folder.path(), "notes/note-001.json")["title"], "Hof");
        orchestrator.close_project();
    }
    open(&mut orchestrator, &folder);

    let state = orchestrator
        .migrate_current_branch(Some(SwitchChoice::Discard))
        .unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(
        record(folder.path(), "notes/note-001.json")["title"],
        "Garten"
    );
    for branch in ["main", "variante"] {
        assert_eq!(message_on(folder.path(), branch), MESSAGE, "{branch}");
    }
}

/// „Erst committen…“ works although the old format is a Validation Error by now; any other error
/// still blocks the commit.
#[test]
fn working_changes_can_be_committed_before_the_migration() {
    let folder = old_project();
    change_record(&folder, "notes/note-001.json", |json| {
        json["title"] = json!("Hof");
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);
    assert_eq!(orchestrator.working_changes().unwrap().commit_blocked, None);

    let state = orchestrator
        .migrate_current_branch(Some(commit("Notiz geändert")))
        .unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(folder.path(), "main"), MESSAGE);
    assert_eq!(parent_message_on(folder.path(), "main"), "Notiz geändert\n");
    assert_eq!(record(folder.path(), "notes/note-001.json")["title"], "Hof");

    let folder = old_project();
    change_record(&folder, OLD, |json| {
        json["parameters"]["size"] = json!("gross")
    });
    orchestrator.close_project();
    open(&mut orchestrator, &folder);
    assert!(
        orchestrator
            .working_changes()
            .unwrap()
            .commit_blocked
            .is_some()
    );
    let error = orchestrator
        .migrate_current_branch(Some(commit("Trog ohne Grösse")))
        .unwrap_err();
    assert!(
        matches!(error, OrchestratorError::CommitBlocked { .. }),
        "{error:?}"
    );
    assert_eq!(message_on(folder.path(), "main"), "Projekt angelegt");
}

/// A branch besides `main` waits alone; the box it shares with `main` gets the ID `main` has.
#[test]
fn a_branch_that_waits_gets_the_same_id_later() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    checkout(folder.path(), "variante");
    change_record(&folder, "notes/note-001.json", |json| {
        json["title"] = json!("Hof");
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    assert_eq!(message_on(folder.path(), "main"), MESSAGE);
    assert_eq!(message_on(folder.path(), "variante"), "variante");

    let state = orchestrator
        .migrate_current_branch(Some(commit("Notiz geändert")))
        .unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(folder.path(), "variante"), MESSAGE);
}

/// An old Freeform only in the Working Changes, e.g. of a tool that writes the old format.
#[test]
fn an_old_freeform_only_in_the_working_changes_is_asked_for() {
    let folder = fixture_project("valid-generic-object-asset-reference");
    repository(&folder);
    add_box(&folder, "generic-001");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);
    assert_eq!(state.id_migration_pending.as_deref(), Some("main"));

    let state = orchestrator
        .migrate_current_branch(Some(commit("Trog")))
        .unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(folder.path(), "main"), MESSAGE);
}

/// A project from before the ID system: the branch first gets its Branch Code and Branch IDs,
/// then its Freeforms, all in one opening. A Freeform only it has keeps its Branch ID but for the
/// prefix; the one it shares with `main` gets the ID of `main`.
#[test]
fn a_project_from_before_the_id_system_is_migrated_in_one_opening() {
    let folder = old_project();
    old_branch_with(&folder, "variante", |folder| add_box(folder, "generic-003"));
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(folder.path(), "main"), MESSAGE);
    assert_eq!(
        parent_message_on(folder.path(), "main"),
        "ID-System umgestellt\n"
    );
    let ids = parent_message_on(folder.path(), "variante");
    let branch_id = ids
        .strip_prefix("ID-System umgestellt\n\n- generic-003 heißt jetzt generic~")
        .unwrap_or_else(|| panic!("{ids}"))
        .trim_end();
    assert_eq!(
        message_on(folder.path(), "variante"),
        format!("{MESSAGE}- generic~{branch_id} heißt jetzt freeform~{branch_id}\n")
    );
    let state = orchestrator.switch_branch("variante", None).unwrap();
    assert_new_format(&state, &orchestrator);
    assert_eq!(
        objects(folder.path()),
        [
            "freeform-001",
            &format!("freeform~{branch_id}"),
            "generic-002",
            "wall-001"
        ]
    );
}

/// A branch of the Remote with an old Freeform is migrated when it is first checked out.
#[test]
fn a_remote_branch_is_migrated_when_first_checked_out() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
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
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &second);
    assert_eq!(message_on(second.path(), "main"), MESSAGE);

    let state = orchestrator.switch_branch("variante", None).unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(second.path(), "variante"), MESSAGE);
    assert_eq!(
        objects(second.path()),
        ["freeform-001", "generic-002", "wall-001"]
    );
}

/// „Branch hier anlegen“ at a commit from before the migration: the new branch has its Branch Code
/// first, then its Freeforms are migrated, with the IDs the other branches have.
#[test]
fn a_new_branch_at_a_commit_from_before_is_migrated() {
    let folder = old_project();
    let before = tip(folder.path(), "main");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);

    let state = orchestrator
        .create_branch_at("rückblick", Some("RB"), &before, None)
        .unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(current_branch(&orchestrator), "rückblick");
    assert_eq!(message_on(folder.path(), "rückblick"), MESSAGE);
    assert_eq!(
        parent_message_on(folder.path(), "rückblick"),
        "Branch rückblick angelegt (Kürzel RB)\n"
    );
    assert_eq!(
        objects(folder.path()),
        ["freeform-001", "generic-002", "wall-001"]
    );
}

/// „Abbrechen“ of the question, then a switch: each branch is migrated once it can be, and „Erst
/// committen“ of the switch works while the question waits.
#[test]
fn after_an_aborted_question_a_switch_and_back_migrates_the_branches() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    change_record(&folder, "notes/note-001.json", |json| {
        json["title"] = json!("Hof");
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    let state = open(&mut orchestrator, &folder);
    assert_eq!(state.id_migration_pending.as_deref(), Some("main"));

    let state = orchestrator
        .switch_branch("variante", Some(commit("Notiz geändert")))
        .unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(folder.path(), "variante"), MESSAGE);

    let state = orchestrator.switch_branch("main", None).unwrap();

    assert_new_format(&state, &orchestrator);
    assert_eq!(message_on(folder.path(), "main"), MESSAGE);
    assert_eq!(parent_message_on(folder.path(), "main"), "Notiz geändert\n");
    assert_eq!(record(folder.path(), "notes/note-001.json")["title"], "Hof");
}

/// „Neuer Branch“ takes the Working Changes along: the question waits on the new branch then.
#[test]
fn the_question_comes_along_into_a_new_branch() {
    let folder = old_project();
    change_record(&folder, "notes/note-001.json", |json| {
        json["title"] = json!("Hof");
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);

    orchestrator.create_branch("variante", None).unwrap();

    let state = orchestrator.project_state().unwrap();
    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    let state = orchestrator
        .migrate_current_branch(Some(commit("Notiz geändert")))
        .unwrap();
    assert_new_format(&state, &orchestrator);
    for branch in ["main", "variante"] {
        assert_eq!(message_on(folder.path(), branch), MESSAGE, "{branch}");
    }
}

/// A Pull that only moves the branch forward brings an old Freeform, e.g. of a computer with an
/// earlier Formwerk.
#[test]
fn an_old_freeform_a_pull_brings_is_migrated() {
    let folder = fixture_project("old-freeform");
    std::fs::remove_dir_all(folder.path().join("objects/generic-001")).unwrap();
    std::fs::remove_file(folder.path().join("comments/comment-001.json")).unwrap();
    repository(&folder);
    let remote = ProjectFixture::empty_folder("remote.git");
    Repository::init_opts(
        remote.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    push_main(folder.path(), &remote);
    let second = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&remote.path().to_string_lossy(), second.path()).unwrap();
    set_test_author(second.path());
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &second);
    add_box(&folder, "generic-007");
    commit_by_git(folder.path(), "Trog");
    push_main(folder.path(), &remote);
    let orchestrator = Mutex::new(orchestrator);

    let pulled = pull_remote(&orchestrator, None).unwrap();

    let PullOutcome::FastForwarded { project } = pulled else {
        panic!("{pulled:?}");
    };
    assert_new_format(&project, &orchestrator.lock().unwrap());
    assert_eq!(
        message_on(second.path(), "main"),
        "Freiform umgestellt\n\n- generic-007 heißt jetzt freeform-001\n"
    );
}

/// The Compare Mode with a commit from before the migration knows the Freeform by its new ID: only
/// what someone changed is marked, and one deleted before it keeps its old ID.
#[test]
fn comparing_with_a_commit_from_before_shows_only_real_changes() {
    let folder = old_project();
    add_box(&folder, "generic-005");
    commit_by_git(folder.path(), "Zweiter Trog");
    let base = CompareBase::Commit {
        id: tip(folder.path(), "main"),
    };
    std::fs::remove_dir_all(folder.path().join("objects/generic-005")).unwrap();
    commit_by_git(folder.path(), "Zweiter Trog gelöscht");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);

    let compared = orchestrator.compare_model_scene(&base, None).unwrap();

    let changed: Vec<&str> = compared
        .changes
        .iter()
        .map(|change| change.entity_id.as_str())
        .collect();
    assert_eq!(changed, ["generic-005"]);
}

/// A folder without a commit, e.g. a copy without its repository: migrated in place.
#[test]
fn a_folder_without_a_commit_is_migrated_in_place() {
    hide_machine_git_configuration();
    let folder = fixture_project("old-freeform");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_eq!(state.id_migration_pending, None);
    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_eq!(
        objects(folder.path()),
        ["freeform-001", "generic-002", "wall-001"]
    );
    set_test_author(folder.path());
    orchestrator.model_commit("Projekt angelegt", "").unwrap();
    assert_eq!(message_on(folder.path(), "main"), "Projekt angelegt\n");
}

/// Pushes `main` of `folder` to `remote`, by Git alone.
fn push_main(folder: &Path, remote: &ProjectFixture) {
    Repository::open(folder)
        .unwrap()
        .remote_anonymous(&remote.path().to_string_lossy())
        .unwrap()
        .push(&["refs/heads/main:refs/heads/main"], None)
        .unwrap();
}

fn open(orchestrator: &mut Orchestrator, folder: &ProjectFixture) -> ProjectState {
    orchestrator.open_project(folder.path()).unwrap()
}

/// The project has no Validation Error or Warning, nothing waits and nothing is uncommitted.
fn assert_new_format(state: &ProjectState, orchestrator: &Orchestrator) {
    assert_eq!(state.id_migration_pending, None);
    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
}

/// The old project with one commit „Projekt angelegt“ on `main`.
fn old_project() -> ProjectFixture {
    let folder = fixture_project("old-freeform");
    repository(&folder);
    folder
}

/// Makes `folder` a repository on `main` with everything in a commit „Projekt angelegt“.
fn repository(folder: &ProjectFixture) {
    hide_machine_git_configuration();
    folder.write(".gitignore", ".cache/\n");
    Repository::init_opts(
        folder.path(),
        RepositoryInitOptions::new().initial_head("main"),
    )
    .unwrap();
    set_test_author(folder.path());
    commit_by_git(folder.path(), "Projekt angelegt");
}

/// A branch `name` in the new ID system (with its Branch Code) from the last commit of `main`,
/// with `change` in a commit `name`; back on `main` then.
fn branch_with(folder: &ProjectFixture, name: &str, change: impl FnOnce(&ProjectFixture)) {
    old_branch_with(folder, name, |folder| {
        folder.write(
            "branch-codes.json",
            format!(
                "{{\n  \"recordSchemaVersion\": 1,\n  \"type\": \"branchCodes\",\n  \
                 \"codes\": {{\n    \"{name}\": \"VA\"\n  }}\n}}\n"
            ),
        );
        change(folder);
    });
}

/// [`branch_with`] from before the ID system, without a Branch Code.
fn old_branch_with(folder: &ProjectFixture, name: &str, change: impl FnOnce(&ProjectFixture)) {
    {
        let repository = Repository::open(folder.path()).unwrap();
        let head = repository.head().unwrap().peel_to_commit().unwrap();
        repository.branch(name, &head, false).unwrap();
    }
    checkout(folder.path(), name);
    change(folder);
    commit_by_git(folder.path(), name);
    checkout(folder.path(), "main");
}

fn checkout(folder: &Path, branch: &str) {
    let repository = Repository::open(folder).unwrap();
    repository
        .set_head(&format!("refs/heads/{branch}"))
        .unwrap();
    repository
        .checkout_head(Some(CheckoutBuilder::new().force().remove_untracked(true)))
        .unwrap();
}

/// Commits everything in `folder`, by Git alone.
fn commit_by_git(folder: &Path, message: &str) {
    let repository = Repository::open(folder).unwrap();
    let mut index = repository.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.update_all(["*"], None).unwrap();
    index.write().unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let author = repository.signature().unwrap();
    let parent = repository
        .head()
        .ok()
        .map(|head| head.peel_to_commit().unwrap());
    let parents: Vec<_> = parent.iter().collect();
    repository
        .commit(Some("HEAD"), &author, &author, message, &tree, &parents)
        .unwrap();
}

/// Another box in the old format with the ID `id`.
fn add_box(folder: &ProjectFixture, id: &str) {
    let mut json: Value = serde_json::from_str(include_str!(
        "../../../fixtures/old-freeform/objects/generic-001/object.json"
    ))
    .unwrap();
    json["id"] = json!(id);
    json["layerRef"] = json!("layer-001");
    folder.write(&format!("objects/{id}/object.json"), text_of(&json));
}

fn change_record(folder: &ProjectFixture, path: &str, change: impl FnOnce(&mut Value)) {
    let mut json = record(folder.path(), path);
    change(&mut json);
    folder.write(path, text_of(&json));
}

fn text_of(json: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(json).unwrap())
}

fn commit(title: &str) -> SwitchChoice {
    SwitchChoice::Commit {
        title: title.to_string(),
        description: String::new(),
    }
}

/// Name of the current branch.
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

/// The IDs of the 3D Objects in the project folder, sorted.
fn objects(folder: &Path) -> Vec<String> {
    let mut ids: Vec<String> = folder_contents(folder)
        .into_iter()
        .filter_map(|(path, _)| {
            path.strip_prefix("objects/")?
                .strip_suffix("/object.json")
                .map(str::to_string)
        })
        .collect();
    ids.sort();
    ids
}

/// The message of the last commit of the local branch `branch`.
fn message_on(folder: &Path, branch: &str) -> String {
    let repository = Repository::open(folder).unwrap();
    last_commit(&repository, branch)
        .message()
        .unwrap()
        .to_string()
}

/// The message of the commit before the last one of the local branch `branch`.
fn parent_message_on(folder: &Path, branch: &str) -> String {
    let repository = Repository::open(folder).unwrap();
    let parent = last_commit(&repository, branch).parent(0).unwrap();
    parent.message().unwrap().to_string()
}

/// The last commit of the local branch `branch`.
fn tip(folder: &Path, branch: &str) -> String {
    let repository = Repository::open(folder).unwrap();
    last_commit(&repository, branch).id().to_string()
}

fn last_commit<'a>(repository: &'a Repository, branch: &str) -> git2::Commit<'a> {
    repository
        .find_branch(branch, BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap()
}

/// The text of the file `path` in the last commit of the local branch `branch`.
fn file_on(folder: &Path, branch: &str, path: &str) -> Option<String> {
    let repository = Repository::open(folder).unwrap();
    let tree = last_commit(&repository, branch).tree().unwrap();
    let entry = tree.get_path(Path::new(path)).ok()?;
    let blob = entry
        .to_object(&repository)
        .unwrap()
        .peel_to_blob()
        .unwrap();
    Some(String::from_utf8(blob.content().to_vec()).unwrap())
}
