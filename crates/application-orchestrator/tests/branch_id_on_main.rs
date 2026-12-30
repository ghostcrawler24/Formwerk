//! A Branch ID on `main` blocks the Model Commit (#544, ADR 0019), at Seam B (ADR 0001): the
//! Validation Error `branchIdOnMain` (#457) counts for the Model Commit and the Working Changes
//! like every other, also after an edit by hand. The ways by which Formwerk itself brings
//! objects of a branch to `main` give them Main IDs, so they block nothing: a merge, a take-over
//! and the first opening of a folder with Branch IDs whose `main` has no commit yet.

use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, UNIX_EPOCH};

use application_orchestrator::{
    DiagnosticSeverity, MovedId, Orchestrator, OrchestratorError, ProjectDiagnostic, ProjectState,
    Stage, SwitchChoice, WorkingChanges,
};
use git2::{ConfigLevel, Repository};
use project_kernel::{complete_loaded_project, current_id, load_project, read_merge_logs};
use serde_json::{Value, json};
use version_control::VersionControl;
use version_control_git::GitVersionControl;

mod support;
use support::{
    AUTHOR_EMAIL, AUTHOR_NAME, ProjectFixture, RemovalLock, UserDataFolder, assert_accepted,
    fixture_project, folder_contents, hide_machine_git_configuration, orchestrator, set_author,
    set_test_author, wall_from,
};

const BLOCKED: &str = "Kein Model Commit möglich: Das Projekt hat 1 Fehler.";
const BRANCH_WALL: &str = "wall~DV-m23ynw";

/// A new project in `folder` with the wall wall-001 in a Model Commit on `main`, and in the
/// branch `dachvariante` one with the wall [`BRANCH_WALL`]; that branch is the current one.
fn project_with_a_branch(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    machine_with_an_author();
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    draw_wall(&mut orchestrator, 0.0);
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    draw_wall(&mut orchestrator, 3.0);
    assert!(has_object(folder.path(), BRANCH_WALL));
    orchestrator
        .model_commit("Wand der Dachvariante", "")
        .unwrap();
    orchestrator
}

fn draw_wall(orchestrator: &mut Orchestrator, y: f64) {
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, y], [6.0, y]))
            .unwrap(),
    );
}

fn has_object(folder: &Path, id: &str) -> bool {
    folder.join("objects").join(id).exists()
}

/// Writes a copy of the wall wall-001 as [`BRANCH_WALL`] into the folder by hand.
fn write_branch_wall(folder: &ProjectFixture) {
    let wall = fs::read_to_string(folder.path().join("objects/wall-001/object.json")).unwrap();
    folder.write(
        &format!("objects/{BRANCH_WALL}/object.json"),
        wall.replace("wall-001", BRANCH_WALL),
    );
}

#[track_caller]
fn assert_blocked(orchestrator: &Orchestrator) {
    let changes = orchestrator.working_changes().unwrap();
    assert_eq!(changes.commit_blocked.as_deref(), Some(BLOCKED));
    assert_eq!(
        orchestrator.model_commit("Wand aus dem Branch", ""),
        Err(OrchestratorError::CommitBlocked { error_count: 1 })
    );
}

/// The project goes on: nothing blocks the next Model Commit.
#[track_caller]
fn assert_commits(orchestrator: &mut Orchestrator) {
    draw_wall(orchestrator, 9.0);
    assert_eq!(orchestrator.working_changes().unwrap().commit_blocked, None);
    orchestrator.model_commit("Weiter", "").unwrap();
}

fn merge_all(orchestrator: &mut Orchestrator, source: &str) {
    orchestrator.merge_start(source).unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
}

/// Moves the reference `reference` to the last commit of `dachvariante`, as a merge on GitHub
/// does with a branch `main` has nothing new to.
fn move_to_the_branch(folder: &Path, reference: &str) {
    let repository = Repository::open(folder).unwrap();
    let tip = repository.refname_to_id("refs/heads/dachvariante").unwrap();
    repository.reference(reference, tip, true, "").unwrap();
}

/// What `git switch main` and `git merge --ff-only dachvariante` do beside Formwerk: `main` and
/// the project folder have the state of `dachvariante`, the Working Changes stay.
fn merge_into_main_outside(folder: &Path) {
    move_to_the_branch(folder, "refs/heads/main");
    switch_outside(folder, "main");
}

/// The project of [`project_with_a_branch`], open on `main` with [`BRANCH_WALL`] in the last
/// commit and a Working Change.
fn open_on_main_with_the_error(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    let mut orchestrator = project_with_a_branch(user_data, folder);
    merge_into_main_outside(folder.path());
    let record = "objects/wall-001/object.json";
    let wall = fs::read_to_string(folder.path().join(record)).unwrap();
    folder.write(record, wall.replace("2.8", "3.0"));
    orchestrator.open_project(folder.path()).unwrap();
    orchestrator
}

/// What `git switch <branch>` does beside Formwerk where `branch` has the same last commit.
fn switch_outside(folder: &Path, branch: &str) {
    let repository = Repository::open(folder).unwrap();
    repository
        .set_head(&format!("refs/heads/{branch}"))
        .unwrap();
}

/// How often `action` loaded and validated a state, and what it gave.
fn counted<T>(
    orchestrator: &mut Orchestrator,
    action: impl FnOnce(&mut Orchestrator) -> Result<T, OrchestratorError>,
) -> (Result<T, OrchestratorError>, [u32; 2]) {
    let answer = orchestrator.profiled("action", action);
    let profile = orchestrator.last_profile().unwrap();
    let counts = [Stage::Load, Stage::Validate].map(|stage| profile.stage(stage).count);
    (answer, counts)
}

fn working_changes(orchestrator: &mut Orchestrator) -> (WorkingChanges, [u32; 2]) {
    let (changes, counts) = counted(orchestrator, |orchestrator| orchestrator.working_changes());
    (changes.unwrap(), counts)
}

fn branch_ids_on_main(state: &ProjectState) -> usize {
    let on_main =
        |diagnostic: &&ProjectDiagnostic| diagnostic.code.as_deref() == Some("branchIdOnMain");
    state.diagnostics.iter().filter(on_main).count()
}

/// The records in the folder stay those in memory, but `main` is the current branch now: the
/// open state is validated once with its ID-Schema, not loaded.
#[test]
fn a_switch_to_main_outside_formwerk_blocks_the_model_commit_of_branch_ids() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_branch(&user_data, &folder);
    draw_wall(&mut orchestrator, 9.0);
    // The first look makes the state of the last commit. As long as the branch is the current
    // one, nothing is loaded or validated from then on.
    working_changes(&mut orchestrator);
    let (changes, counts) = working_changes(&mut orchestrator);
    assert_eq!((changes.commit_blocked, counts), (None, [0, 0]));

    merge_into_main_outside(folder.path());

    let blocked = Some("Kein Model Commit möglich: Das Projekt hat 2 Fehler.".to_string());
    let (changes, counts) = working_changes(&mut orchestrator);
    assert_eq!((changes.commit_blocked, counts), (blocked.clone(), [0, 1]));
    let (changes, counts) = working_changes(&mut orchestrator);
    assert_eq!((changes.commit_blocked, counts), (blocked, [0, 0]));
    let before = messages(folder.path());
    let (commit, counts) = counted(&mut orchestrator, |orchestrator| {
        orchestrator.model_commit("Wand aus dem Branch", "")
    });
    let refused = Err(OrchestratorError::CommitBlocked { error_count: 2 });
    assert_eq!((commit, counts), (refused, [0, 0]));
    assert_eq!(messages(folder.path()), before);
}

/// The Model Commit does not rely on the Working Changes having been asked for.
#[test]
fn a_model_commit_right_after_a_switch_to_main_outside_formwerk_is_refused() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_branch(&user_data, &folder);
    draw_wall(&mut orchestrator, 9.0);
    merge_into_main_outside(folder.path());

    let (commit, counts) = counted(&mut orchestrator, |orchestrator| {
        orchestrator.model_commit("Wand aus dem Branch", "")
    });

    let refused = Err(OrchestratorError::CommitBlocked { error_count: 2 });
    assert_eq!((commit, counts), (refused, [0, 1]));
}

/// The other way round: open on `main` with the error, the branch is the current one now.
#[test]
fn a_switch_from_main_to_the_branch_outside_formwerk_unblocks_the_model_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = open_on_main_with_the_error(&user_data, &folder);
    assert_blocked(&orchestrator);

    switch_outside(folder.path(), "dachvariante");

    let (changes, counts) = working_changes(&mut orchestrator);
    assert_eq!((changes.commit_blocked, counts), (None, [0, 1]));
    let (commit, counts) = counted(&mut orchestrator, |orchestrator| {
        orchestrator.model_commit("Weiter", "")
    });
    commit.unwrap();
    assert_eq!(counts, [0, 0]);
}

/// The same without the Working Changes before the commit.
#[test]
fn a_model_commit_right_after_a_switch_to_the_branch_outside_formwerk_is_made() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = open_on_main_with_the_error(&user_data, &folder);

    switch_outside(folder.path(), "dachvariante");

    orchestrator.model_commit("Weiter", "").unwrap();
}

/// The Prüfung shows the errors that block the commit, both ways, and shows them once Formwerk
/// gives the state again, without a change.
#[test]
fn the_state_shows_the_errors_of_the_branch_that_is_current_now() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = project_with_a_branch(&user_data, &folder);
    assert_eq!(
        branch_ids_on_main(&orchestrator.project_state().unwrap()),
        0
    );

    merge_into_main_outside(folder.path());
    assert_eq!(
        branch_ids_on_main(&orchestrator.project_state().unwrap()),
        1
    );

    switch_outside(folder.path(), "dachvariante");
    assert_eq!(
        branch_ids_on_main(&orchestrator.project_state().unwrap()),
        0
    );
}

#[test]
fn a_branch_id_on_main_blocks_the_model_commit_also_when_written_by_hand() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_branch(&user_data, &folder);
    orchestrator.switch_branch("main", None).unwrap();

    // By hand while the project is open: the folder is loaded anew.
    write_branch_wall(&folder);
    assert_blocked(&orchestrator);
    // And as the open state.
    orchestrator.open_project(folder.path()).unwrap();
    assert_blocked(&orchestrator);

    fs::remove_dir_all(folder.path().join("objects").join(BRANCH_WALL)).unwrap();
    orchestrator.open_project(folder.path()).unwrap();
    assert_commits(&mut orchestrator);
}

#[test]
fn in_another_branch_and_on_a_detached_head_a_branch_id_blocks_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_branch(&user_data, &folder);
    assert_commits(&mut orchestrator);

    let repository = Repository::open(folder.path()).unwrap();
    let head = repository.head().unwrap().target().unwrap();
    repository.set_head_detached(head).unwrap();
    orchestrator.open_project(folder.path()).unwrap();
    assert_commits(&mut orchestrator);
}

#[test]
fn a_merge_into_main_and_a_take_over_leave_no_branch_id_that_blocks() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_branch(&user_data, &folder);
    orchestrator.switch_branch("main", None).unwrap();

    assert_accepted(
        &orchestrator
            .take_over_from_branch("dachvariante", &[BRANCH_WALL.to_string()])
            .unwrap(),
    );
    assert_commits(&mut orchestrator);

    merge_all(&mut orchestrator, "dachvariante");
    assert!(!has_object(folder.path(), BRANCH_WALL));
    assert_commits(&mut orchestrator);
}

/// The way out of a `main` with Branch IDs in its last commit (a merge made on GitHub): the
/// Working Changes go into a new branch, and its merge into `main` gives the Main IDs.
#[test]
fn a_new_branch_merged_into_main_gives_the_branch_ids_there_main_ids() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = project_with_a_branch(&user_data, &folder);
    move_to_the_branch(folder.path(), "refs/heads/main");
    orchestrator.switch_branch("main", None).unwrap();
    let record = "objects/wall-001/object.json";
    let wall = fs::read_to_string(folder.path().join(record)).unwrap();
    folder.write(record, wall.replace("2.8", "3.0"));
    assert_blocked(&orchestrator);

    orchestrator.create_branch("aufraeumen", None).unwrap();
    orchestrator
        .switch_branch(
            "main",
            Some(SwitchChoice::Commit {
                title: "Wand höher".to_string(),
                description: String::new(),
            }),
        )
        .unwrap();
    merge_all(&mut orchestrator, "aufraeumen");

    assert!(!has_object(folder.path(), BRANCH_WALL));
    assert_commits(&mut orchestrator);
}

/// A project folder with Branch IDs in every kind of record and no repository, e.g. a copy of the
/// folder of a branch without `.git` or a ZIP from GitHub: its objects arrive in `main`.
#[test]
fn opening_a_copy_of_a_branch_folder_gives_exactly_the_branch_ids_main_ids_in_a_commit() {
    machine_with_an_author();
    let user_data = UserDataFolder::new();
    let folder = complete_project(COPY_OF_A_BRANCH);
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.set_merge_clock(|| UNIX_EPOCH + Duration::from_secs(1_767_000_000));

    let state = orchestrator.open_project(folder.path()).unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    let expected = [
        ("comment~DV-q4r8st", "comment-001"),
        ("layer~DV-9n5w2z", "layer-002"),
        ("wall~DV-7f3k9q", "wall-002"),
        ("window~DV-2m8x4p", "window-001"),
    ];
    assert_eq!(arrived(&state), expected, "hosts first, then by Branch ID");
    let wall = record(folder.path(), "objects/wall-002/object.json");
    assert_eq!(
        [&wall["id"], &wall["branchId"], &wall["layerRef"]],
        ["wall-002", "wall~DV-7f3k9q", "layer-002"]
    );
    let window = record(folder.path(), "objects/wall-002/window-001.json");
    assert_eq!(window["references"]["hostRef"], "wall-002");
    let neighbour = record(folder.path(), "objects/wall-001/object.json");
    assert_eq!(
        neighbour["references"]["connections"]["end"][0]["wallRef"],
        "wall-002"
    );
    assert!(
        neighbour.get("branchId").is_none(),
        "it had its Main ID before"
    );
    let comment = record(folder.path(), "comments/comment-001.json");
    assert_eq!(comment["branchId"], "comment~DV-q4r8st");
    assert!(!has_object(folder.path(), "wall~DV-7f3k9q"));
    assert_eq!(
        record(folder.path(), "id-counters.json")["counters"],
        json!({
            "comment": 1, "layer": 2, "line-type": 4, "model-view-options": 2,
            "renovation-filter": 10, "view": 1, "wall": 2, "window": 1
        }),
        "the Line Types come from the completion, the View and what is supplied with it from #579"
    );

    // The table of the Main IDs, as after a merge.
    let logs = read_merge_logs(&load_project(folder.path()).unwrap());
    assert_eq!(logs.len(), 1);
    assert_eq!((logs[0].target(), logs[0].source()), ("main", ""));
    assert_eq!(logs[0].time(), "2025-12-29T09:20:00Z");
    for (branch_id, main_id) in expected {
        assert_eq!(current_id(&logs, branch_id), main_id);
    }

    // One commit, the first one, with the whole project.
    assert_eq!(
        messages(folder.path()),
        ["Branch-IDs in main übernommen\n\n\
          - comment~DV-q4r8st heißt jetzt comment-001\n\
          - layer~DV-9n5w2z heißt jetzt layer-002\n\
          - wall~DV-7f3k9q heißt jetzt wall-002\n\
          - window~DV-2m8x4p heißt jetzt window-001\n"]
    );
    let changes = orchestrator.working_changes().unwrap();
    assert!(changes.entries.is_empty(), "{:?}", changes.entries);
    assert!(
        !GitVersionControl
            .has_working_changes(folder.path())
            .unwrap()
    );

    // It goes on, and the next opening finds nothing to do.
    draw_wall(&mut orchestrator, 20.0);
    assert!(has_object(folder.path(), "wall-003"));
    orchestrator.model_commit("Weiter", "").unwrap();
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert!(arrived(&state).is_empty());
    assert_eq!(messages(folder.path()).len(), 2);
}

/// The hint stays with the open project, also after a change, until it is opened again.
#[test]
fn the_state_names_the_arrived_objects_until_the_project_is_opened_again() {
    machine_with_an_author();
    let user_data = UserDataFolder::new();
    let folder = complete_project(COPY_OF_A_BRANCH);
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(folder.path()).unwrap();

    draw_wall(&mut orchestrator, 20.0);

    let state = orchestrator.project_state().unwrap();
    assert_eq!(arrived(&state).len(), 4);
}

/// A repository an earlier version set up on opening: `main` has no commit yet.
#[test]
fn a_repository_without_a_commit_on_main_is_no_dead_end() {
    machine_with_an_author();
    let user_data = UserDataFolder::new();
    let folder = complete_project(COPY_OF_A_BRANCH);
    GitVersionControl.ensure_repository(folder.path()).unwrap();
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(folder.path()).unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_eq!(messages(folder.path()).len(), 1);
    draw_wall(&mut orchestrator, 20.0);
    orchestrator.model_commit("Weiter", "").unwrap();
}

#[test]
fn without_an_author_nothing_is_rewritten_and_the_next_opening_tries_again() {
    machine_with_an_author();
    let user_data = UserDataFolder::new();
    let folder = complete_project(COPY_OF_A_BRANCH);
    GitVersionControl.ensure_repository(folder.path()).unwrap();
    set_author(folder.path(), Some(""), Some(""));
    let before = folder_contents(folder.path());
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(folder.path()).unwrap();

    assert_waits(&folder, &before, &state, "user.name");
    // Blocked by the four Branch IDs, as the Prüfung shows.
    let changes = orchestrator.working_changes().unwrap();
    assert!(changes.commit_blocked.is_some());

    set_test_author(folder.path());
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(arrived(&state).len(), 4);
    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_eq!(messages(folder.path()).len(), 1);
}

#[test]
fn a_failed_write_leaves_the_folder_as_it_was_and_the_next_opening_tries_again() {
    machine_with_an_author();
    let user_data = UserDataFolder::new();
    let folder = complete_project(COPY_OF_A_BRANCH);
    let before = folder_contents(folder.path());
    let mut orchestrator = orchestrator(&user_data);
    let lock = RemovalLock::new(&folder.path().join("objects/wall~DV-7f3k9q/object.json"));

    let state = orchestrator.open_project(folder.path()).unwrap();

    drop(lock);
    assert_waits(&folder, &before, &state, "object.json");
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(arrived(&state).len(), 4);
    assert_eq!(messages(folder.path()).len(), 1);
}

#[test]
fn a_project_with_other_errors_is_not_committed_and_arrives_once_they_are_mended() {
    machine_with_an_author();
    let user_data = UserDataFolder::new();
    let folder = complete_project(COPY_OF_A_BRANCH);
    let path = "objects/wall-001/object.json";
    let valid = fs::read_to_string(folder.path().join(path)).unwrap();
    folder.write(path, valid.replace("layer-001", "layer-099"));
    let before = folder_contents(folder.path());
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(folder.path()).unwrap();

    assert_waits(&folder, &before, &state, "andere Fehler (1)");

    folder.write(path, valid);
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert_eq!(arrived(&state).len(), 4);
}

#[test]
fn a_folder_without_a_repository_and_without_branch_ids_gets_no_commit() {
    machine_with_an_author();
    let user_data = UserDataFolder::new();
    let folder = complete_project("merge/branch-ids-nach-main/base");
    let before = folder_contents(folder.path());
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(folder.path()).unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert!(arrived(&state).is_empty());
    assert_eq!(records_of(&folder_contents(folder.path())), before);
    assert!(messages(folder.path()).is_empty());
}

/// The state of a branch with Branch IDs of a wall, a window in it, a Layer and a comment.
const COPY_OF_A_BRANCH: &str = "merge/branch-ids-nach-main/incoming";

/// The fixture `name` with what opening adds to every project that lacks it, e.g. the Line
/// Types, so that nothing but the arrival changes its files.
fn complete_project(name: &str) -> ProjectFixture {
    let folder = fixture_project(name);
    complete_loaded_project(&load_project(folder.path()).unwrap()).unwrap();
    folder
}

/// Hides the machine's Git configuration and gives this test program one of its own with an
/// author, as on the computer of a user: a repository Formwerk makes on opening has no other.
/// The first call of every test here.
fn machine_with_an_author() {
    static CONFIGURED: OnceLock<ProjectFixture> = OnceLock::new();
    hide_machine_git_configuration();
    CONFIGURED.get_or_init(|| {
        let home = ProjectFixture::empty_folder("home");
        home.write(
            ".gitconfig",
            format!("[user]\n\tname = {AUTHOR_NAME}\n\temail = {AUTHOR_EMAIL}\n"),
        );
        // SAFETY: as in `hide_machine_git_configuration`.
        unsafe { git2::opts::set_search_path(ConfigLevel::Global, home.path()) }.unwrap();
        home
    });
}

/// Nothing arrived: the files are `before`, `main` has no commit, the project is open with the
/// errors of its Branch IDs, and a warning says why, with `reason`.
#[track_caller]
fn assert_waits(
    folder: &ProjectFixture,
    before: &[(String, Vec<u8>)],
    state: &ProjectState,
    reason: &str,
) {
    assert_eq!(
        records_of(&folder_contents(folder.path())),
        records_of(before)
    );
    assert!(messages(folder.path()).is_empty());
    assert!(arrived(state).is_empty());
    assert_eq!(branch_ids_on_main(state), 4);
    let warnings: Vec<&str> = state
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Warning)
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("Die Branch-IDs haben noch keine Main-IDs: ")
            && warnings[0].contains(reason),
        "{warnings:?}"
    );
}

fn arrived(state: &ProjectState) -> Vec<(&str, &str)> {
    let ids = state.arrived_in_main.iter();
    ids.map(|MovedId { from, to }| (from.as_str(), to.as_str()))
        .collect()
}

/// `contents` without what a repository brings (`.git/`, `.gitignore`) and `.cache/`.
fn records_of(contents: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    contents
        .iter()
        .filter(|(path, _)| !path.starts_with(".git") && !path.starts_with(".cache/"))
        .cloned()
        .collect()
}

/// The JSON of the record at `path` in the project folder `folder`.
fn record(folder: &Path, path: &str) -> Value {
    serde_json::from_slice(&fs::read(folder.join(path)).unwrap()).unwrap()
}

/// The messages of the commits of `main`, the newest first; empty before the first one.
fn messages(folder: &Path) -> Vec<String> {
    let repository = Repository::open(folder).unwrap();
    let Ok(tip) = repository.refname_to_id("refs/heads/main") else {
        return Vec::new();
    };
    let mut walk = repository.revwalk().unwrap();
    walk.push(tip).unwrap();
    walk.map(|id| {
        let commit = repository.find_commit(id.unwrap()).unwrap();
        commit.message().unwrap().to_string()
    })
    .collect()
}
