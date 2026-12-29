//! „In main mergen“ with a Remote (#464, ADR 0019), at Seam B (ADR 0001): fetch, merge, push
//! in one step, so that a Main ID one sees is final. Two clones against a local bare
//! repository, with temporary project folders, the real Project Kernel and real libgit2. The
//! second computer pushes `main` through the hook between the merge commit and the Push
//! ([`Orchestrator::set_before_merge_push`]), as if it had pushed while the first merged.
//! The random parts come from the fixed sequence with seed 1 (`m23ynw`, `02smkj`, …). Like
//! `remote.rs`, this test program hides the machine's Git configuration and sets the author in
//! each repository.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use application_orchestrator::{
    MergeAnswer, MergeEntryStatus, MergeIntoMain, NewWindow, OpeningAnchor, Orchestrator,
    ParameterSetting, WallSide, connect_remote, merge_into_main_finish, merge_into_main_start,
    push_remote,
};
use git2::{Repository, RepositoryInitOptions};
use serde_json::{Value, json};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

/// Scenario „Push abgelehnt“: while A finishes „In main mergen“, B has pushed `main`; the
/// first Push of A is refused, the merge runs again on the new state and finishes by itself,
/// and the Main IDs of A follow those of B.
#[test]
fn a_refused_push_merges_again_on_the_new_main_and_the_main_ids_follow_the_other_computer() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let a = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&a, &address(&remote)).unwrap();
    let (_b_folder, b) = second_computer(&user_data, &remote);
    a.lock()
        .unwrap()
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    add_wall(&a, [0.0, 3.0], [4.0, 3.0]);
    add_window(&a, "wall~DV-m23ynw");
    model_commit(&a, "Wand mit Fenster");
    a.lock().unwrap().switch_branch("main", None).unwrap();
    let pushes = Arc::new(AtomicUsize::new(0));
    a.lock().unwrap().set_before_merge_push(Arc::new({
        let pushes = Arc::clone(&pushes);
        move || {
            if pushes.fetch_add(1, Ordering::SeqCst) == 0 {
                add_wall(&b, [10.0, 0.0], [14.0, 0.0]);
                model_commit(&b, "Wand von Max");
                push_remote(&b).unwrap();
            }
        }
    }));

    let started = merge_into_main_start(&a, "dachvariante").unwrap();
    let MergeIntoMain::Merging { merge, rejected } = started else {
        panic!("no merge: {started:?}");
    };
    assert!(merge.pushes, "the finish pushes");
    assert_eq!(rejected, 0);
    a.lock().unwrap().merge_keep_all().unwrap();
    a.lock().unwrap().merge_take_all_without_conflict().unwrap();
    let finished = merge_into_main_finish(&a).unwrap();

    let MergeIntoMain::Finished { project } = finished else {
        panic!("not finished: {finished:?}");
    };
    assert_eq!(
        pushes.load(Ordering::SeqCst),
        2,
        "refused once, then pushed"
    );
    assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
    let tip = remote_commit(&remote, "main");
    assert_eq!(tip, head_commit(folder.path()));
    let wall = remote_record(&remote, "objects/wall-003/object.json");
    assert_eq!(
        (&wall["id"], &wall["branchId"]),
        (&json!("wall-003"), &json!("wall~DV-m23ynw")),
        "after wall-002 of the other computer"
    );
    let window = remote_record(&remote, "objects/wall-003/window-001.json");
    assert_eq!(
        (&window["branchId"], &window["references"]["hostRef"]),
        (&json!("window~DV-02smkj"), &json!("wall-003"))
    );
    assert_eq!(
        remote_merge_provenance(&remote)["mainIds"],
        json!([
            { "branchId": "wall~DV-m23ynw", "mainId": "wall-003" },
            { "branchId": "window~DV-02smkj", "mainId": "window-001" },
        ])
    );
    assert!(
        remote_record(&remote, "objects/wall-002/object.json")["branchId"].is_null(),
        "the wall of the other computer keeps its number"
    );
}

/// The answers given before a refused Push stay for the merge on the new state; a
/// contradiction that came with the Push of the other computer stays open and waits for the
/// user, and the finish after the answer pushes.
#[test]
fn on_a_refused_push_the_answers_stay_and_a_new_contradiction_waits_for_the_user() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let a = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&a, &address(&remote)).unwrap();
    let (_b_folder, b) = second_computer(&user_data, &remote);
    a.lock()
        .unwrap()
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    set_wall_height(&a, 3.0);
    add_wall(&a, [0.0, 3.0], [4.0, 3.0]);
    model_commit(&a, "Höher, mit Anbau");
    a.lock().unwrap().switch_branch("main", None).unwrap();
    let pushes = Arc::new(AtomicUsize::new(0));
    a.lock().unwrap().set_before_merge_push(Arc::new({
        let pushes = Arc::clone(&pushes);
        move || {
            if pushes.fetch_add(1, Ordering::SeqCst) == 0 {
                set_wall_height(&b, 3.5);
                model_commit(&b, "Höher von Max");
                push_remote(&b).unwrap();
            }
        }
    }));
    merge_into_main_start(&a, "dachvariante").unwrap();
    {
        let mut a = a.lock().unwrap();
        a.merge_keep_all().unwrap();
        a.merge_answer("chg:wall-001", MergeAnswer::Take).unwrap();
        a.merge_answer("new:wall~DV-m23ynw", MergeAnswer::Skip)
            .unwrap();
    }

    let retried = merge_into_main_finish(&a).unwrap();

    let MergeIntoMain::Merging { merge, rejected } = retried else {
        panic!("no merge waiting: {retried:?}");
    };
    assert_eq!(rejected, 1);
    assert!(merge.pushes);
    let entry = |key: &str| {
        merge
            .step1
            .iter()
            .chain(&merge.step2)
            .rev()
            .find(|entry| entry.key == key)
            .unwrap_or_else(|| panic!("no entry {key}: {merge:?}"))
    };
    assert_eq!(
        entry("new:wall~DV-m23ynw").status,
        MergeEntryStatus::Decided {
            answer: MergeAnswer::Skip
        },
        "the answer stays"
    );
    let wall = entry("chg:wall-001");
    assert_eq!(
        wall.status,
        MergeEntryStatus::Open,
        "the new contradiction waits"
    );
    assert_eq!(
        wall.conflicts
            .iter()
            .map(|conflict| (conflict.path.as_str(), conflict.answer))
            .collect::<Vec<_>>(),
        [("parameters.height", None)]
    );
    assert!(merge.step1_done, "what Max pushed stays");
    assert_eq!(remote_commit(&remote, "main"), head_commit(folder.path()));

    a.lock()
        .unwrap()
        .merge_answer("chg:wall-001|parameters.height", MergeAnswer::Incoming)
        .unwrap();
    let finished = merge_into_main_finish(&a).unwrap();

    assert!(
        matches!(finished, MergeIntoMain::Finished { .. }),
        "{finished:?}"
    );
    assert_eq!(pushes.load(Ordering::SeqCst), 2);
    assert_eq!(remote_commit(&remote, "main"), head_commit(folder.path()));
    assert_eq!(
        remote_record(&remote, "objects/wall-001/object.json")["parameters"]["height"],
        json!(3.0)
    );
    assert!(remote_record(&remote, "objects/wall-002/object.json").is_null());
}

/// After three refused Pushes in a row the finish gives up: `main` stands as before the merge,
/// without a new Main ID, and the merge is gone.
#[test]
fn after_three_refused_pushes_main_stays_as_before_the_merge() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let a = Mutex::new(branch_with_a_wall(&user_data, &folder));
    connect_main_and_go_back(&a, &remote);
    let (_b_folder, b) = second_computer(&user_data, &remote);
    let pushes = Arc::new(AtomicUsize::new(0));
    a.lock().unwrap().set_before_merge_push(Arc::new({
        let pushes = Arc::clone(&pushes);
        move || {
            let y = 10.0 + pushes.fetch_add(1, Ordering::SeqCst) as f64;
            add_wall(&b, [0.0, y], [4.0, y]);
            model_commit(&b, "Noch eine Wand von Max");
            push_remote(&b).unwrap();
        }
    }));
    merge_into_main_start(&a, "dachvariante").unwrap();
    take_everything(&a);

    let refused = merge_into_main_finish(&a).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "Der Merge wurde nicht abgeschlossen: GitHub hat den Push dreimal abgelehnt, weil inzwischen jemand anderes main gepusht hat. main steht wie vor dem Merge."
    );
    assert_eq!(pushes.load(Ordering::SeqCst), 3);
    assert_main_as_before_the_merge(&a, folder.path());
}

/// A Remote out of reach: the start changes nothing, and a Push that fails after the merge
/// commit leaves `main` as before the merge, with the reason in the message.
#[test]
fn a_remote_out_of_reach_leaves_main_as_before_the_merge_and_says_why() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let a = Mutex::new(branch_with_a_wall(&user_data, &folder));
    connect_main_and_go_back(&a, &remote);
    let gone = ProjectFixture::empty_folder("weg.git");
    let gone_address = address(&gone);
    drop(gone);
    let set_origin = |address: &str| {
        Repository::open(folder.path())
            .unwrap()
            .remote_set_url("origin", address)
            .unwrap();
    };

    set_origin(&gone_address);
    let refused = merge_into_main_start(&a, "dachvariante").unwrap_err();
    assert_eq!(refused.to_string(), "Keine Verbindung zu GitHub");
    assert_eq!(a.lock().unwrap().merge_state().unwrap(), None);

    set_origin(&address(&remote));
    merge_into_main_start(&a, "dachvariante").unwrap();
    take_everything(&a);
    a.lock().unwrap().set_before_merge_push(Arc::new({
        let folder = folder.path().to_path_buf();
        move || {
            Repository::open(&folder)
                .unwrap()
                .remote_set_url("origin", &gone_address)
                .unwrap();
        }
    }));
    let refused = merge_into_main_finish(&a).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "Der Merge wurde nicht abgeschlossen, main steht wie vor dem Merge: Keine Verbindung zu GitHub"
    );
    assert_main_as_before_the_merge(&a, folder.path());
}

/// „Abbrechen“ during a Push that is refused: the finish does not start the merge again, and
/// `main` is as before it.
#[test]
fn an_abort_during_a_refused_push_ends_the_finish_with_main_as_before_the_merge() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let a = Arc::new(Mutex::new(branch_with_a_wall(&user_data, &folder)));
    connect_main_and_go_back(&a, &remote);
    let (_b_folder, b) = second_computer(&user_data, &remote);
    let pushes = Arc::new(AtomicUsize::new(0));
    a.lock().unwrap().set_before_merge_push(Arc::new({
        let a = Arc::downgrade(&a);
        let pushes = Arc::clone(&pushes);
        move || {
            pushes.fetch_add(1, Ordering::SeqCst);
            add_wall(&b, [10.0, 0.0], [14.0, 0.0]);
            model_commit(&b, "Wand von Max");
            push_remote(&b).unwrap();
            a.upgrade().unwrap().lock().unwrap().merge_abort();
        }
    }));
    merge_into_main_start(&a, "dachvariante").unwrap();
    take_everything(&a);

    let aborted = merge_into_main_finish(&a).unwrap_err();

    assert_eq!(
        aborted.to_string(),
        "Der Merge wurde abgebrochen. main steht wie vor dem Merge."
    );
    assert_eq!(pushes.load(Ordering::SeqCst), 1);
    assert_main_as_before_the_merge(&a, folder.path());
}

/// ADR 0008: the Push of the finish runs outside the lock of the orchestrator, so the user goes
/// on meanwhile. A change made during a Push that is refused stops the finish: `main` is not
/// put back (that would take the change with it), the merge commit stays in `main`, not pushed,
/// and the message says so.
#[test]
fn the_push_runs_outside_the_lock_and_a_change_meanwhile_stops_the_finish_without_putting_main_back()
 {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let a = Arc::new(Mutex::new(branch_with_a_wall(&user_data, &folder)));
    connect_main_and_go_back(&a, &remote);
    let (_b_folder, b) = second_computer(&user_data, &remote);
    let unlocked = Arc::new(AtomicUsize::new(0));
    a.lock().unwrap().set_before_merge_push(Arc::new({
        let a = Arc::downgrade(&a);
        let unlocked = Arc::clone(&unlocked);
        move || {
            add_wall(&b, [10.0, 0.0], [14.0, 0.0]);
            model_commit(&b, "Wand von Max");
            push_remote(&b).unwrap();
            // The orchestrator is free: reading and drawing go on during the Push.
            let a = a.upgrade().unwrap();
            if let Ok(mut orchestrator) = a.try_lock() {
                orchestrator.branches().unwrap();
                assert_accepted(
                    &orchestrator
                        .create_wall(&wall_from([0.0, 20.0], [4.0, 20.0]))
                        .unwrap(),
                );
                unlocked.fetch_add(1, Ordering::SeqCst);
            }
        }
    }));
    merge_into_main_start(&a, "dachvariante").unwrap();
    take_everything(&a);

    let stopped = merge_into_main_finish(&a).unwrap_err();

    assert_eq!(
        unlocked.load(Ordering::SeqCst),
        1,
        "not locked during the Push"
    );
    assert!(
        stopped.to_string().starts_with(
            "Der Merge-Commit steht in main, ist aber nicht gepusht, weil sich das Projekt während des Push geändert hat:"
        ),
        "{stopped}"
    );
    let repository = Repository::open(folder.path()).unwrap();
    let head = repository.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2, "the merge commit stays");
    assert_ne!(head_commit(folder.path()), remote_commit(&remote, "main"));
    let orchestrator = a.lock().unwrap();
    assert_eq!(orchestrator.merge_state().unwrap(), None);
    assert!(
        !orchestrator.working_changes().unwrap().entries.is_empty(),
        "the wall drawn during the Push is still there"
    );
}

/// With commits of its own on `main` that are not pushed and `origin/main` ahead, the Pull
/// with moving up runs first; after it, „In main mergen“ starts the merge of the branch.
#[test]
fn with_own_commits_on_main_and_origin_ahead_the_pull_runs_first() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let a = Mutex::new(branch_with_a_wall(&user_data, &folder));
    connect_main_and_go_back(&a, &remote);
    let (_b_folder, b) = second_computer(&user_data, &remote);
    add_wall(&b, [10.0, 0.0], [14.0, 0.0]);
    model_commit(&b, "Wand von Max");
    push_remote(&b).unwrap();
    add_wall(&a, [0.0, 6.0], [4.0, 6.0]);
    model_commit(&a, "Meine Wand auf main");

    let started = merge_into_main_start(&a, "dachvariante").unwrap();

    let MergeIntoMain::Pulling { merge, moved } = started else {
        panic!("no Pull: {started:?}");
    };
    assert_eq!(
        (merge.source.as_str(), merge.pushes),
        ("origin/main", false)
    );
    assert_eq!(
        moved
            .iter()
            .map(|moved| (moved.from.as_str(), moved.to.as_str()))
            .collect::<Vec<_>>(),
        [("wall-002", "wall-003")]
    );
    take_everything(&a);
    a.lock().unwrap().merge_finish().unwrap();
    let started = merge_into_main_start(&a, "dachvariante").unwrap();
    let MergeIntoMain::Merging { merge, .. } = started else {
        panic!("no merge: {started:?}");
    };
    assert_eq!(
        (merge.source.as_str(), merge.pushes),
        ("dachvariante", true)
    );
}

/// Without a Remote „In main mergen“ is the merge with the switch to Main IDs, final at once.
#[test]
fn without_a_remote_merging_into_main_is_final_at_once() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let a = Mutex::new(branch_with_a_wall(&user_data, &folder));
    a.lock().unwrap().switch_branch("main", None).unwrap();

    let started = merge_into_main_start(&a, "dachvariante").unwrap();
    let MergeIntoMain::Merging { merge, rejected } = started else {
        panic!("no merge: {started:?}");
    };
    assert!(!merge.pushes, "nothing to push to");
    assert_eq!(rejected, 0);
    take_everything(&a);
    let finished = merge_into_main_finish(&a).unwrap();

    let MergeIntoMain::Finished { project } = finished else {
        panic!("not finished: {finished:?}");
    };
    assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
    let wall: Value = serde_json::from_slice(
        &std::fs::read(folder.path().join("objects/wall-002/object.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(wall["branchId"], "wall~DV-m23ynw");
}

/// `main` of the project in `folder` stands as before the merge: its last commit is no merge
/// commit, no object has a Branch ID and no merge runs.
fn assert_main_as_before_the_merge(orchestrator: &Mutex<Orchestrator>, folder: &Path) {
    let repository = Repository::open(folder).unwrap();
    let head = repository.head().unwrap().peel_to_commit().unwrap();
    assert!(
        head.parent_count() <= 1,
        "a merge commit: {:?}",
        head.message()
    );
    assert_eq!(
        repository.head().unwrap().shorthand(),
        Some("main"),
        "still on main"
    );
    let objects: Vec<String> = std::fs::read_dir(folder.join("objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    for object in &objects {
        let record: Value = serde_json::from_slice(
            &std::fs::read(folder.join("objects").join(object).join("object.json")).unwrap(),
        )
        .unwrap();
        assert!(record["branchId"].is_null(), "{object} has a new Main ID");
    }
    let orchestrator = orchestrator.lock().unwrap();
    assert_eq!(orchestrator.merge_state().unwrap(), None);
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
}

/// Both steps answered: every entry kept and taken.
fn take_everything(orchestrator: &Mutex<Orchestrator>) {
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
}

/// A project in `folder` with wall-001 on `main` and the branch `dachvariante` (`DV`) with
/// the wall wall~DV-m23ynw in its Model Commit; the branch is the current one.
fn branch_with_a_wall(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    let orchestrator = Mutex::new(committed_project_with_a_wall(user_data, folder));
    orchestrator
        .lock()
        .unwrap()
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    add_wall(&orchestrator, [0.0, 3.0], [4.0, 3.0]);
    model_commit(&orchestrator, "Anbau");
    orchestrator.into_inner().unwrap()
}

/// Back on `main`, which goes to the empty `remote`.
fn connect_main_and_go_back(orchestrator: &Mutex<Orchestrator>, remote: &ProjectFixture) {
    orchestrator
        .lock()
        .unwrap()
        .switch_branch("main", None)
        .unwrap();
    connect_remote(orchestrator, &address(remote)).unwrap();
}

/// A second computer: clones `remote` into a new folder and opens it.
fn second_computer(
    user_data: &UserDataFolder,
    remote: &ProjectFixture,
) -> (ProjectFixture, Mutex<Orchestrator>) {
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&address(remote), folder.path()).unwrap();
    set_test_author(folder.path());
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.open_project(folder.path()).unwrap();
    (folder, Mutex::new(orchestrator))
}

/// A new project in `folder` with the wall wall-001 from (0, 0) to (4, 0) in its first Model
/// Commit on `main`.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator(user_data);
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

fn add_wall(orchestrator: &Mutex<Orchestrator>, start: [f64; 2], end: [f64; 2]) {
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .create_wall(&wall_from(start, end))
            .unwrap(),
    );
}

fn add_window(orchestrator: &Mutex<Orchestrator>, wall: &str) {
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .create_window(&NewWindow {
                host_ref: wall.to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            })
            .unwrap(),
    );
}

fn set_wall_height(orchestrator: &Mutex<Orchestrator>, height: f64) {
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", height)],
            )
            .unwrap(),
    );
}

fn model_commit(orchestrator: &Mutex<Orchestrator>, title: &str) {
    orchestrator
        .lock()
        .unwrap()
        .model_commit(title, "")
        .unwrap();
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

/// The last commit of the current branch of the project in `folder`.
fn head_commit(folder: &Path) -> Option<String> {
    Repository::open(folder)
        .unwrap()
        .head()
        .ok()
        .and_then(|head| head.target())
        .map(|oid| oid.to_string())
}

/// The last commit of the branch `name` in the bare repository `remote`.
fn remote_commit(remote: &ProjectFixture, name: &str) -> Option<String> {
    Repository::open_bare(remote.path())
        .unwrap()
        .find_reference(&format!("refs/heads/{name}"))
        .ok()
        .and_then(|reference| reference.target())
        .map(|oid| oid.to_string())
}

/// The JSON of the record at `path` in the last commit of `main` in the bare repository
/// `remote`; `null` if there is none.
fn remote_record(remote: &ProjectFixture, path: &str) -> Value {
    let repository = Repository::open_bare(remote.path()).unwrap();
    let tree = repository
        .find_reference("refs/heads/main")
        .unwrap()
        .peel_to_tree()
        .unwrap();
    match tree.get_path(Path::new(path)) {
        Ok(entry) => {
            let blob = entry
                .to_object(&repository)
                .unwrap()
                .peel_to_blob()
                .unwrap();
            serde_json::from_slice(blob.content()).unwrap()
        }
        Err(_) => Value::Null,
    }
}

/// The newest Provenance file below `provenance/merge/` in the last commit of `main` in the
/// bare repository `remote`.
fn remote_merge_provenance(remote: &ProjectFixture) -> Value {
    let repository = Repository::open_bare(remote.path()).unwrap();
    let tree = repository
        .find_reference("refs/heads/main")
        .unwrap()
        .peel_to_tree()
        .unwrap();
    let merge = tree
        .get_path(Path::new("provenance/merge"))
        .unwrap()
        .to_object(&repository)
        .unwrap()
        .peel_to_tree()
        .unwrap();
    let names: Vec<String> = merge
        .iter()
        .filter_map(|entry| entry.name().map(str::to_string))
        .collect();
    remote_record(
        remote,
        &format!(
            "provenance/merge/{}",
            names.last().expect("a Provenance file")
        ),
    )
}
