//! „Branch aktualisieren“ and recognising an object by its `branchId` (#459, ADR 0019), at
//! Seam B (ADR 0001): with temporary project folders, the real Project Kernel and real
//! libgit2; the Remote is a local bare repository, a second folder cloned from it the second
//! computer. Updating a branch merges `main` (with a Remote the fetched `origin/main`) into it
//! per component; an object that arrived in `main` since is recognised by its `branchId` and
//! gets its Main ID in the branch too, without a duplicate. The random parts come from the
//! fixed sequence with seed 1 (`m23ynw`, `02smkj`, `gw3c9t`, …). Like `merge.rs`, this test
//! program hides the machine's Git configuration and sets the author in each repository.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use application_orchestrator::{
    ChangeOperation, ChangeResult, MergeEntry, MergeState, NewWindow, OpeningAnchor, Orchestrator,
    ParameterSetting, WallSide, connect_remote, push_remote, update_branch,
};
use git2::{BranchType, Repository, RepositoryInitOptions};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

/// Scenario „main in den Branch“ without a Remote.
#[test]
fn updating_the_branch_after_its_merge_into_main_takes_the_main_ids_without_a_duplicate() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let wall = created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    created(&create_window(&mut orchestrator, &wall));
    orchestrator.model_commit("Wand mit Fenster", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    merge_all(&mut orchestrator, "dachvariante");
    created(&create_wall(&mut orchestrator, [0.0, 6.0], [4.0, 6.0]));
    orchestrator.model_commit("Wand auf main", "").unwrap();
    orchestrator.switch_branch("dachvariante", None).unwrap();
    set_height(&mut orchestrator, "wall~DV-m23ynw", 3.1);
    orchestrator.model_commit("Wand höher", "").unwrap();
    let orchestrator = Mutex::new(orchestrator);

    let state = update_branch(&orchestrator).unwrap();

    assert_eq!(
        (state.source.as_str(), state.target.as_str()),
        ("main", "dachvariante")
    );
    assert_eq!(
        keys(&state),
        (vec!["chg:wall-002"], vec!["new:wall-003"]),
        "the wall of the branch is wall-002 of main: one component, changed in the branch"
    );
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    let project = orchestrator.merge_finish().unwrap();

    assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    assert_eq!(
        object_folders(folder.path()),
        ["wall-001", "wall-002", "wall-003"]
    );
    let wall = record(folder.path(), "objects/wall-002/object.json");
    assert_eq!(wall["branchId"], "wall~DV-m23ynw");
    assert_eq!(
        wall["parameters"]["height"],
        json!(3.1),
        "the change in the branch goes on with the Main ID"
    );
    assert_eq!(
        record(folder.path(), "objects/wall-002/window-001.json")["references"]["hostRef"],
        "wall-002"
    );
    assert_eq!(
        head_message(folder.path()).lines().next(),
        Some("main in dachvariante aktualisiert")
    );
    let wall = created(&create_wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]));
    assert!(
        wall.starts_with("wall~DV-"),
        "the branch stays a branch: {wall}"
    );
}

/// Scenario „main in den Branch“ with a Remote: after the Fetch the commits of `origin/main`
/// come in, which the local `main` does not have yet.
#[test]
fn with_a_remote_updating_merges_origin_main_after_a_fetch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    orchestrator
        .lock()
        .unwrap()
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let mine = head(folder.path());
    let theirs = wall_on_a_second_computer(&user_data, &remote);

    let state = update_branch(&orchestrator).unwrap();

    assert_eq!(
        (state.source.as_str(), state.target.as_str()),
        ("origin/main", "dachvariante")
    );
    assert_eq!(keys(&state), (vec![], vec!["new:wall-002"]));
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();

    assert_eq!(
        head_message(folder.path()).lines().next(),
        Some("main in dachvariante aktualisiert")
    );
    let repository = Repository::open(folder.path()).unwrap();
    let merge_commit = repository.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(
        merge_commit
            .parent_ids()
            .map(|id| id.to_string())
            .collect::<Vec<_>>(),
        [mine, theirs]
    );
    assert_eq!(object_folders(folder.path()), ["wall-001", "wall-002"]);
}

/// A branch merged into `main` a second time: the wall it changed since is recognised by its
/// `branchId` as wall-002 of `main`, a change and no new Main ID.
#[test]
fn a_branch_merged_into_main_again_changes_the_wall_under_its_main_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Wand", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    merge_all(&mut orchestrator, "dachvariante");
    orchestrator.switch_branch("dachvariante", None).unwrap();
    set_height(&mut orchestrator, "wall~DV-m23ynw", 3.1);
    orchestrator.model_commit("Wand höher", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    let state = orchestrator.merge_start("dachvariante").unwrap();

    assert_eq!(keys(&state), (vec![], vec!["chg:wall-002"]));
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    let project = orchestrator.merge_finish().unwrap();
    assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
    assert_eq!(object_folders(folder.path()), ["wall-001", "wall-002"]);
    let wall = record(folder.path(), "objects/wall-002/object.json");
    assert_eq!(wall["branchId"], "wall~DV-m23ynw");
    assert_eq!(wall["parameters"]["height"], json!(3.1));
    assert_eq!(
        record(folder.path(), "id-counters.json")["counters"]["wall"],
        json!(2),
        "no new number"
    );
}

/// Scenario „Branch in Branch“: a wall of `dachvariante` merged into `dachvariante-2` keeps
/// its Branch ID there, a new wall there gets the code of `dachvariante-2`; once the wall has
/// its Main ID in `main`, updating `dachvariante-2` recognises it.
#[test]
fn a_wall_merged_from_branch_to_branch_keeps_its_branch_id_until_main_gives_it_its_main_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    // Both merges of dachvariante name the same source commit: only their times keep the two
    // Provenance files apart, so the clock runs a second on with each merge (#540).
    let seconds = AtomicU64::new(1_800_000_000);
    orchestrator.set_merge_clock(move || {
        UNIX_EPOCH + Duration::from_secs(seconds.fetch_add(1, Ordering::SeqCst))
    });
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let wall = created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Wand DV", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    orchestrator
        .create_branch("dachvariante-2", Some("DV2"))
        .unwrap();
    let own = created(&create_wall(&mut orchestrator, [0.0, 6.0], [4.0, 6.0]));
    orchestrator.model_commit("Wand DV2", "").unwrap();

    merge_all(&mut orchestrator, "dachvariante");
    let newer = created(&create_wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]));
    orchestrator.model_commit("Noch eine Wand DV2", "").unwrap();

    assert_eq!(
        [wall.as_str(), own.as_str(), newer.as_str()],
        ["wall~DV-m23ynw", "wall~DV2-02smkj", "wall~DV2-gw3c9t"],
        "the wall of dachvariante keeps its Branch ID, new ones carry DV2"
    );
    assert_eq!(
        object_folders(folder.path()),
        [
            "wall-001",
            "wall~DV-m23ynw",
            "wall~DV2-02smkj",
            "wall~DV2-gw3c9t"
        ]
    );

    orchestrator.switch_branch("main", None).unwrap();
    merge_all(&mut orchestrator, "dachvariante");
    orchestrator.switch_branch("dachvariante-2", None).unwrap();
    let orchestrator = Mutex::new(orchestrator);
    let state = update_branch(&orchestrator).unwrap();
    assert!(state.step2.is_empty(), "{:?}", state.step2);
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    let project = orchestrator.merge_finish().unwrap();

    assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
    assert_eq!(
        object_folders(folder.path()),
        ["wall-001", "wall-002", "wall~DV2-02smkj", "wall~DV2-gw3c9t"]
    );
    assert_eq!(
        record(folder.path(), "objects/wall-002/object.json")["branchId"],
        "wall~DV-m23ynw"
    );
}

/// Scenario „Rebase auf der Konsole“: the branch rebuilt onto `main` by libgit2, as `git
/// rebase main` would, opens as before: the IDs and references stand in the files.
#[test]
fn a_branch_rebased_on_the_console_opens_with_its_ids_and_references_unchanged() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let wall = created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    let window = created(&create_window(&mut orchestrator, &wall));
    orchestrator.model_commit("Wand mit Fenster", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    created(&create_wall(&mut orchestrator, [0.0, 6.0], [4.0, 6.0]));
    orchestrator.model_commit("Wand auf main", "").unwrap();
    orchestrator.switch_branch("dachvariante", None).unwrap();
    drop(orchestrator);

    rebase_onto_main(folder.path(), "dachvariante");

    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), &user_data);
    let project = orchestrator.open_project(folder.path()).unwrap();
    assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
    assert_eq!(
        object_folders(folder.path()),
        ["wall-001", "wall-002", "wall~DV-m23ynw"]
    );
    assert_eq!(
        record(folder.path(), &format!("objects/{wall}/{window}.json"))["references"]["hostRef"],
        json!(wall)
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    let next = created(&create_wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]));
    assert!(next.starts_with("wall~DV-"), "{next}");
}

#[test]
fn on_main_there_is_nothing_to_update() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));

    let error = update_branch(&orchestrator).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Branch aktualisieren holt main in einen anderen Branch; main selbst ist schon aktuell."
    );
}

/// Rebuilds the commits of the branch `name` onto `main` with libgit2, as `git rebase main`
/// on the console would, and leaves it checked out.
fn rebase_onto_main(folder: &Path, name: &str) {
    let repository = Repository::open(folder).unwrap();
    let branch = repository
        .reference_to_annotated_commit(
            repository
                .find_branch(name, BranchType::Local)
                .unwrap()
                .get(),
        )
        .unwrap();
    let main = repository
        .reference_to_annotated_commit(
            repository
                .find_branch("main", BranchType::Local)
                .unwrap()
                .get(),
        )
        .unwrap();
    let signature = repository.signature().unwrap();
    let mut rebase = repository
        .rebase(Some(&branch), Some(&main), None, None)
        .unwrap();
    while let Some(operation) = rebase.next() {
        operation.unwrap();
        rebase.commit(None, &signature, None).unwrap();
    }
    rebase.finish(Some(&signature)).unwrap();
}

/// A second computer clones `remote`, draws a wall on `main`, commits and pushes it. Returns
/// the ID of that commit.
fn wall_on_a_second_computer(user_data: &UserDataFolder, remote: &ProjectFixture) -> String {
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&address(remote), folder.path()).unwrap();
    set_test_author(folder.path());
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.open_project(folder.path()).unwrap();
    created(&create_wall(&mut orchestrator, [10.0, 0.0], [14.0, 0.0]));
    orchestrator.model_commit("Wand von Max", "").unwrap();
    push_remote(&Mutex::new(orchestrator)).unwrap();
    head(folder.path())
}

/// A new empty bare repository, as GitHub makes one: its `HEAD` names `main`.
fn bare_repository() -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("remote.git");
    Repository::init_opts(
        folder.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    folder
}

/// The address of the repository in `folder` as a Remote: its path.
fn address(folder: &ProjectFixture) -> String {
    folder.path().to_string_lossy().into_owned()
}

/// ID of the last commit of the current branch in `folder`.
fn head(folder: &Path) -> String {
    Repository::open(folder)
        .unwrap()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string()
}

/// Merges `source` into the current branch, every entry kept and taken.
fn merge_all(orchestrator: &mut Orchestrator, source: &str) {
    orchestrator.merge_start(source).unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
}

/// The keys of the entries of step 1 and step 2.
fn keys(state: &MergeState) -> (Vec<&str>, Vec<&str>) {
    fn keys(entries: &[MergeEntry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.key.as_str()).collect()
    }
    (keys(&state.step1), keys(&state.step2))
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

fn set_height(orchestrator: &mut Orchestrator, wall: &str, height: f64) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &[wall.to_string()],
                &[ParameterSetting::number("height", height)],
            )
            .unwrap(),
    );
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

/// The JSON of the record at `path` in the project folder `folder`.
fn record(folder: &Path, path: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(path)).unwrap()).unwrap()
}

/// The folders under `objects/` of the project folder `folder`, sorted.
fn object_folders(folder: &Path) -> Vec<String> {
    let mut folders: Vec<String> = std::fs::read_dir(folder.join("objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    folders.sort();
    folders
}

fn head_message(folder: &Path) -> String {
    Repository::open(folder)
        .unwrap()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .message()
        .unwrap()
        .to_string()
}

/// A new project in `folder` with the wall wall-001 in its first Model Commit on `main`.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    created(&create_wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]));
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}
