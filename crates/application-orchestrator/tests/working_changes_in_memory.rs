//! The Working Changes from the states in memory (#500), at Seam B (ADR 0001): they compare
//! the open project with the state of the last commit without loading or validating either,
//! and are still those of the folder and the commit loaded anew. That they are, the
//! orchestrator of [`support`] checks in every test program each time they are asked for
//! ([`support::assert_fresh_working_changes`]); here are the cases made for it: everything that
//! moves `HEAD`, and edits by hand in the folder.

use std::fs::{self, File};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use application_orchestrator::{
    ChangeValidation, Orchestrator, OrchestratorError, ParameterSetting, PullOutcome, Stage,
    SwitchChoice, WorkingChanges, connect_remote, pull_remote, push_remote,
};
use git2::{Repository, RepositoryInitOptions};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration, orchestrator,
    set_test_author, wall_from,
};

const WALL_001: &str = "objects/wall-001/object.json";
const NONE: [&str; 0] = [];

/// A new project in `folder` with a Model Commit of the wall wall-001, 2.8 m high.
fn committed_project(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    draw_wall(&mut orchestrator, 0.0);
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}

fn draw_wall(orchestrator: &mut Orchestrator, y: f64) {
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, y], [6.0, y]))
            .unwrap(),
    );
}

fn set_height(orchestrator: &mut Orchestrator, height: f64) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", height)],
            )
            .unwrap(),
    );
}

/// The Working Changes, and how often they loaded and validated a state.
fn counted(orchestrator: &mut Orchestrator) -> (WorkingChanges, [u32; 2]) {
    let changes = orchestrator
        .profiled("working_changes", |orchestrator| {
            orchestrator.working_changes()
        })
        .unwrap();
    (changes, loads_and_validations(orchestrator))
}

/// How often the last action loaded and validated a state.
fn loads_and_validations(orchestrator: &Orchestrator) -> [u32; 2] {
    let profile = orchestrator.last_profile().unwrap();
    [Stage::Load, Stage::Validate].map(|stage| profile.stage(stage).count)
}

/// The Working Changes name `entities`, from the states in memory alone.
#[track_caller]
fn assert_from_memory<const N: usize>(orchestrator: &mut Orchestrator, entities: [&str; N]) {
    let (changes, counts) = counted(orchestrator);
    assert_eq!(ids(&changes), entities);
    assert_eq!(counts, [0, 0], "loads and validations");
}

/// The Working Changes name `entities` after `HEAD` moved: the new last commit is loaded once
/// and from then on in memory.
#[track_caller]
fn assert_after_head_moved<const N: usize>(orchestrator: &mut Orchestrator, entities: [&str; N]) {
    let (changes, counts) = counted(orchestrator);
    assert_eq!(ids(&changes), entities);
    assert_eq!(counts, [1, 0], "loads and validations");
    assert_from_memory(orchestrator, entities);
}

fn ids(changes: &WorkingChanges) -> Vec<&str> {
    changes
        .entries
        .iter()
        .map(|entry| entry.entity_id.as_str())
        .collect()
}

/// Edits the file `path` in the project folder by hand: `from` becomes `to`.
fn edit_by_hand(folder: &ProjectFixture, path: &str, from: &str, to: &str) {
    let text = fs::read_to_string(folder.path().join(path)).unwrap();
    assert!(text.contains(from), "{text}");
    folder.write(path, text.replace(from, to));
}

#[test]
fn after_every_change_the_working_changes_load_and_validate_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    assert_after_head_moved(&mut orchestrator, NONE);

    set_height(&mut orchestrator, 3.0);
    assert_from_memory(&mut orchestrator, ["wall-001"]);
    draw_wall(&mut orchestrator, 3.0);
    assert_from_memory(&mut orchestrator, ["wall-001", "wall-002"]);
    assert_accepted(&orchestrator.undo().unwrap());
    assert_accepted(&orchestrator.undo().unwrap());
    assert_from_memory(&mut orchestrator, NONE);
    assert_accepted(&orchestrator.redo().unwrap());
    assert_from_memory(&mut orchestrator, ["wall-001"]);
}

#[test]
fn before_the_first_commit_everything_is_created_without_loading_anything() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    draw_wall(&mut orchestrator, 0.0);

    let (changes, counts) = counted(&mut orchestrator);

    assert_eq!(counts, [0, 0]);
    assert!(ids(&changes).contains(&"wall-001"));
    assert!(
        changes
            .entries
            .iter()
            .all(|entry| { entry.operation == application_orchestrator::ChangeOperation::Created })
    );
}

/// The check of a deleted component is the one it had in the commit, which is validated for
/// the first one deleted and not again.
#[test]
fn the_last_commit_is_validated_once_for_all_deletions() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    assert_after_head_moved(&mut orchestrator, NONE);
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-001".to_string()])
            .unwrap(),
    );

    let (changes, counts) = counted(&mut orchestrator);

    assert_eq!(ids(&changes), ["wall-001"]);
    assert_eq!(counts, [0, 1]);
    assert_from_memory(&mut orchestrator, ["wall-001"]);
    draw_wall(&mut orchestrator, 3.0);
    assert_from_memory(&mut orchestrator, ["wall-002", "wall-001"]);
}

#[test]
fn a_commit_a_switch_a_discard_and_a_merge_give_the_working_changes_since_the_new_last_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    assert_after_head_moved(&mut orchestrator, NONE);

    set_height(&mut orchestrator, 3.0);
    orchestrator.model_commit("Wand höher", "").unwrap();
    assert_after_head_moved(&mut orchestrator, NONE);

    // The first commit of the branch, for its Branch Code; a Working Change comes along.
    set_height(&mut orchestrator, 3.1);
    orchestrator.create_branch("variante", None).unwrap();
    assert_after_head_moved(&mut orchestrator, ["wall-001"]);
    orchestrator
        .switch_branch("main", Some(SwitchChoice::Discard))
        .unwrap();
    assert_after_head_moved(&mut orchestrator, NONE);

    draw_wall(&mut orchestrator, 3.0);
    let commit = SwitchChoice::Commit {
        title: "Zweite Wand".to_string(),
        description: String::new(),
    };
    orchestrator
        .switch_branch("variante", Some(commit))
        .unwrap();
    set_height(&mut orchestrator, 3.2);
    assert_after_head_moved(&mut orchestrator, ["wall-001"]);
    orchestrator.model_commit("Noch höher", "").unwrap();

    orchestrator.switch_branch("main", None).unwrap();
    assert_after_head_moved(&mut orchestrator, NONE);
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    assert_from_memory(&mut orchestrator, NONE);
    orchestrator.merge_finish().unwrap();
    assert_after_head_moved(&mut orchestrator, NONE);
    set_height(&mut orchestrator, 2.5);
    assert_from_memory(&mut orchestrator, ["wall-001"]);
}

/// Nobody tells Formwerk of a commit made with `git` beside it; the last commit is asked for
/// each time.
#[test]
fn a_commit_made_outside_formwerk_counts_at_once() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    set_height(&mut orchestrator, 3.0);
    assert_after_head_moved(&mut orchestrator, ["wall-001"]);

    let repository = Repository::open(folder.path()).unwrap();
    let mut index = repository.index().unwrap();
    index.add_path(Path::new(WALL_001)).unwrap();
    index.write().unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let head = repository.head().unwrap().peel_to_commit().unwrap();
    let author = repository.signature().unwrap();
    repository
        .commit(Some("HEAD"), &author, &author, "Von Hand", &tree, &[&head])
        .unwrap();

    assert_after_head_moved(&mut orchestrator, NONE);
}

#[test]
fn a_pull_gives_the_working_changes_since_the_commit_pulled() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = ProjectFixture::empty_folder("remote.git");
    let address = remote.path().to_string_lossy().into_owned();
    Repository::init_opts(
        remote.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    let mine = Mutex::new(committed_project(&user_data, &folder));
    connect_remote(&mine, &address).unwrap();
    // The second computer changes the wall.
    let other_folder = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&address, other_folder.path()).unwrap();
    set_test_author(other_folder.path());
    let mut other = orchestrator(&user_data);
    other.open_project(other_folder.path()).unwrap();
    set_height(&mut other, 3.0);
    other.model_commit("Wand höher", "").unwrap();
    push_remote(&Mutex::new(other)).unwrap();
    assert_after_head_moved(&mut mine.lock().unwrap(), NONE);
    set_height(&mut mine.lock().unwrap(), 2.5);

    let pulled = pull_remote(&mine, Some(SwitchChoice::Discard)).unwrap();

    assert!(matches!(pulled, PullOutcome::FastForwarded { .. }));
    let mut mine = mine.into_inner().unwrap();
    assert_after_head_moved(&mut mine, NONE);
    set_height(&mut mine, 2.8);
    assert_from_memory(&mut mine, ["wall-001"]);
}

/// Another project has its own last commit and its own files.
#[test]
fn another_project_opened_has_the_working_changes_of_its_own() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    set_height(&mut orchestrator, 3.0);
    assert_after_head_moved(&mut orchestrator, ["wall-001"]);
    let other = ProjectFixture::empty_folder("Anbau");

    orchestrator.create_project(other.path()).unwrap();
    let (changes, counts) = counted(&mut orchestrator);
    assert!(!ids(&changes).contains(&"wall-001"), "{changes:?}");
    assert_eq!(counts, [0, 0]);

    orchestrator.open_project(folder.path()).unwrap();
    assert_after_head_moved(&mut orchestrator, ["wall-001"]);
}

/// As before #500: what was edited in the folder shows at the next look, also straight after a
/// change of Formwerk and with a text of the same size.
#[test]
fn edits_by_hand_show_in_the_working_changes_and_load_the_folder_until_the_next_change() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    set_height(&mut orchestrator, 3.0);
    assert_after_head_moved(&mut orchestrator, ["wall-001"]);
    let ids_after_an_edit = |orchestrator: &mut Orchestrator| {
        let (changes, counts) = counted(orchestrator);
        assert_eq!(counts, [1, 1], "the folder is loaded and validated");
        ids(&changes)
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };

    // Back to the height of the commit: nothing is changed any more.
    edit_by_hand(&folder, WALL_001, "3.0", "2.8");
    assert_eq!(ids_after_an_edit(&mut orchestrator), NONE);
    edit_by_hand(&folder, WALL_001, "2.8", "2.6");
    assert_eq!(ids_after_an_edit(&mut orchestrator), ["wall-001"]);

    // A new and a deleted file.
    let wall = fs::read_to_string(folder.path().join(WALL_001)).unwrap();
    folder.write(
        "objects/wall-007/object.json",
        wall.replace("wall-001", "wall-007"),
    );
    assert_eq!(
        ids_after_an_edit(&mut orchestrator),
        ["wall-001", "wall-007"]
    );
    fs::remove_dir_all(folder.path().join("objects/wall-007")).unwrap();
    assert_eq!(ids_after_an_edit(&mut orchestrator), ["wall-001"]);

    // The next change takes the edits into the open project.
    draw_wall(&mut orchestrator, 3.0);
    assert_from_memory(&mut orchestrator, ["wall-001", "wall-002"]);
}

/// The commit records the folder, so the check before it reads every file: even an edit that
/// left size and time of change of the file does not get an error into the history.
#[test]
fn a_model_commit_notices_an_error_written_by_hand_that_left_size_and_time_of_the_file() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    set_height(&mut orchestrator, 3.0);
    let file = folder.path().join(WALL_001);
    let time = SystemTime::now() - Duration::from_secs(3600);
    let set_time = || {
        let file = File::options().write(true).open(&file).unwrap();
        file.set_modified(time).unwrap();
    };
    set_time();
    assert_after_head_moved(&mut orchestrator, ["wall-001"]);
    let head = orchestrator.history(0, 1).unwrap()[0].id.clone();

    edit_by_hand(&folder, WALL_001, "\"height\"", "\"heigth\"");
    set_time();
    let refused = orchestrator.model_commit("Kaputte Wand", "").unwrap_err();

    assert_eq!(refused, OrchestratorError::CommitBlocked { error_count: 1 });
    assert_eq!(orchestrator.history(0, 1).unwrap()[0].id, head);
    // The Working Changes know of it from then on.
    let (changes, _) = counted(&mut orchestrator);
    assert!(changes.commit_blocked.is_some());
}

#[test]
fn a_model_commit_of_the_open_state_loads_and_validates_nothing_and_one_of_an_edit_does() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let commit = |orchestrator: &mut Orchestrator, title: &str| {
        orchestrator
            .profiled("model_commit", |orchestrator| {
                orchestrator.model_commit(title, "")
            })
            .unwrap();
        loads_and_validations(orchestrator)
    };

    set_height(&mut orchestrator, 3.0);
    assert_eq!(commit(&mut orchestrator, "Wand höher"), [0, 0]);

    edit_by_hand(&folder, WALL_001, "3.0", "2.6");
    assert_eq!(commit(&mut orchestrator, "Von Hand"), [1, 1]);
    let (changes, _) = counted(&mut orchestrator);
    assert_eq!(ids(&changes), NONE);
}

/// A Branch ID on `main`, e.g. after a merge made on GitHub, is an error of the open state, but
/// blocked no Model Commit before #500 and does not now, so that the project can go on.
#[test]
fn a_branch_id_on_main_still_blocks_no_model_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let wall = fs::read_to_string(folder.path().join(WALL_001)).unwrap();
    folder.write(
        "objects/wall~VA-m23ynw/object.json",
        wall.replace("wall-001", "wall~VA-m23ynw"),
    );
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(state.diagnostics.len(), 1, "{:?}", state.diagnostics);

    let (changes, counts) = counted(&mut orchestrator);

    assert_eq!(counts, [1, 0]);
    assert_eq!(ids(&changes), ["wall~VA-m23ynw"]);
    assert_eq!(changes.entries[0].validation, ChangeValidation::Valid);
    assert_eq!(changes.commit_blocked, None);
    orchestrator
        .model_commit("Wand aus dem Branch", "")
        .unwrap();
}
