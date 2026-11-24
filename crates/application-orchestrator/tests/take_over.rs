//! „Aus Branch übernehmen“ (#389), at Seam B (ADR 0001): with a temporary project folder, the
//! real Project Kernel and real libgit2. Components of the last commit of another Model Branch
//! come into the current one as the Undo Step „Aus Branch übernehmen“, without a checkout;
//! „Kopieren“ in the view on that branch and „Einfügen“ give copies with new IDs. Like
//! `merge.rs`, this test program hides the machine's Git configuration and sets the author in
//! each repository.

use std::path::Path;
use std::sync::Mutex;

use application_orchestrator::{
    ChangeStatus, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting, WallSide, update_branch,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from, walls_on,
};

#[test]
fn taking_over_from_a_branch_is_one_undo_step_with_the_same_wall_replaced() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    let before = project_files(folder.path());

    let result = orchestrator
        .take_over_from_branch("variante", &["wall-001".to_string()])
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Aus Branch übernehmen"));
    assert_eq!(
        walls_on(&result.state, "storey-ground"),
        ["wall-001", "wall-002", "wall-003"]
    );
    let changed: Vec<String> = project_files(folder.path())
        .into_iter()
        .filter(|file| !before.contains(file))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(
        changed,
        ["objects/wall-001/object.json"],
        "no counter: `variante` gives out Branch IDs"
    );
    assert_eq!(
        record(folder.path(), "objects/wall-001/object.json")["parameters"]["height"],
        3.0
    );
    // Nothing was checked out.
    assert_eq!(current_branch(&orchestrator), "main");

    assert_accepted(&orchestrator.undo().unwrap());
    assert_eq!(project_files(folder.path()), before);
}

#[test]
fn a_window_without_its_wall_is_not_taken_over() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    let before = project_files(folder.path());

    let error = orchestrator
        .take_over_from_branch("variante", &["window~VA-02smkj".to_string()])
        .unwrap_err();

    // The message the user acts on, without the prefix of an invalid change (#389).
    assert_eq!(
        error.to_string(),
        "Wand wall~VA-m23ynw fehlt in main; übernimm sie mit"
    );
    assert_eq!(project_files(folder.path()), before);
    assert!(
        orchestrator
            .take_over_from_branch("main", &["wall-001".to_string()])
            .is_err(),
        "nothing to take over from the current branch"
    );
}

#[test]
fn copying_in_the_view_on_a_branch_and_pasting_gives_a_copy_with_a_new_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    let before = project_files(folder.path());

    orchestrator
        .branch_copy_to_clipboard("variante", &["wall-001".to_string()])
        .unwrap();
    assert_eq!(
        project_files(folder.path()),
        before,
        "copying writes nothing"
    );
    let result = orchestrator.paste_from_clipboard("storey-ground").unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted);
    assert_eq!(
        walls_on(&result.state, "storey-ground"),
        ["wall-001", "wall-002", "wall-003", "wall-004"]
    );
    assert_eq!(
        record(folder.path(), "objects/wall-004/object.json")["parameters"]["height"],
        3.0,
        "the copy of wall-001 as variante has it"
    );
}

/// #460: a wall with its window, drawn in `variante` with Branch IDs, arrives in `main` for the
/// first time: both get their Main IDs in the Undo Step, a Provenance file `takeOver` lists them
/// as `mainIds`. Undo takes the take-over back but does not free the numbers: the next wall on
/// `main` gets the number after the ones taken over.
#[test]
fn taking_over_into_main_gives_main_ids_and_undo_does_not_free_them() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    let before = project_files(folder.path());

    let result = orchestrator
        .take_over_from_branch("variante", &["wall~VA-m23ynw".to_string()])
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Aus Branch übernehmen"));
    assert_eq!(
        walls_on(&result.state, "storey-ground"),
        ["wall-001", "wall-002", "wall-003", "wall-004"]
    );
    let wall = record(folder.path(), "objects/wall-004/object.json");
    assert_eq!(
        (&wall["id"], &wall["branchId"]),
        (&json!("wall-004"), &json!("wall~VA-m23ynw"))
    );
    let window = record(folder.path(), "objects/wall-004/window-001.json");
    assert_eq!(
        (&window["branchId"], &window["references"]["hostRef"]),
        (&json!("window~VA-02smkj"), &json!("wall-004"))
    );
    assert!(!folder.path().join("objects/wall~VA-m23ynw").exists());
    let provenance = take_over_provenance(folder.path());
    assert_eq!(provenance["kind"], "takeOver");
    assert_eq!(
        provenance["mainIds"],
        json!([
            { "branchId": "wall~VA-m23ynw", "mainId": "wall-004" },
            { "branchId": "window~VA-02smkj", "mainId": "window-001" },
        ])
    );
    assert_eq!(current_branch(&orchestrator), "main");

    assert_accepted(&orchestrator.undo().unwrap());
    let restored: Vec<String> = project_files(folder.path())
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    assert_eq!(
        restored,
        before
            .iter()
            .map(|(path, _)| path.clone())
            .collect::<Vec<_>>(),
        "the take-over is gone"
    );
    let result = orchestrator
        .create_wall(&wall_from([0.0, 12.0], [4.0, 12.0]))
        .unwrap();
    assert_accepted(&result);
    assert_eq!(
        walls_on(&result.state, "storey-ground"),
        ["wall-001", "wall-002", "wall-003", "wall-005"],
        "the number after the one taken over"
    );
}

/// #460, scenario „Kopieren, Duplizieren, Auswahl in main übernehmen“: a copy in `variante`
/// gets a new Branch ID; one wall is taken over into `main`; the whole branch merges into
/// `main` later: the wall taken over is there once, the copy gets the following number.
#[test]
fn a_wall_taken_over_is_not_doubled_when_the_whole_branch_merges_later() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    orchestrator.switch_branch("variante", None).unwrap();
    orchestrator
        .copy_to_clipboard(&["wall~VA-m23ynw".to_string()])
        .unwrap();
    let pasted = orchestrator.paste_from_clipboard("storey-ground").unwrap();
    assert_accepted(&pasted);
    assert!(
        walls_on(&pasted.state, "storey-ground").contains(&"wall~VA-gw3c9t".to_string()),
        "the copy has a Branch ID of its own: {:?}",
        walls_on(&pasted.state, "storey-ground")
    );
    orchestrator.model_commit("Kopie", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .take_over_from_branch("variante", &["wall~VA-m23ynw".to_string()])
            .unwrap(),
    );
    orchestrator.model_commit("Wand übernommen", "").unwrap();

    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();

    let walls: Vec<(String, Value)> = project_files(folder.path())
        .into_iter()
        .filter_map(|(path, bytes)| {
            let folder_name = path.strip_suffix("/object.json")?.to_string();
            Some((folder_name, serde_json::from_slice(&bytes).ok()?))
        })
        .filter(|(path, _)| path.starts_with("objects/"))
        .collect();
    let overview: Vec<(&str, Option<&str>)> = walls
        .iter()
        .map(|(path, json)| (path.as_str(), json["branchId"].as_str()))
        .collect();
    assert_eq!(
        overview,
        [
            ("objects/wall-001", None),
            ("objects/wall-002", None),
            ("objects/wall-003", None),
            ("objects/wall-004", Some("wall~VA-m23ynw")),
            ("objects/wall-005", Some("wall~VA-gw3c9t")),
        ],
        "the wall taken over once, the copy after it"
    );
}

/// #453, Stories 27 and 42: the wall taken over into `main` is changed in `variante`
/// afterwards; the whole branch merges into `main` later. A take-over makes no merge commit,
/// so the merge takes the state of the wall at the take-over as its common state: one
/// component, the change of the branch comes in, no abort.
#[test]
fn a_wall_changed_in_its_branch_after_the_take_over_merges_into_main() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    take_over_and_commit(&mut orchestrator);
    orchestrator.switch_branch("variante", None).unwrap();
    set_height(&mut orchestrator, "wall~VA-m23ynw", 3.5);
    orchestrator.model_commit("Neue Wand höher", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    let state = orchestrator.merge_start("variante").unwrap();

    assert!(
        state
            .step2
            .iter()
            .any(|item| item.key == "chg:wall-004" && item.conflicts.is_empty()),
        "{:?}",
        state.step2.iter().map(|item| &item.key).collect::<Vec<_>>()
    );
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
    assert_eq!(
        object_folders(folder.path()),
        ["wall-001", "wall-002", "wall-003", "wall-004"]
    );
    assert_eq!(
        record(folder.path(), "objects/wall-004/object.json")["parameters"]["height"],
        3.5
    );
}

/// #453, Story 42: `main` changes the wall it took over; „Branch aktualisieren“ in `variante`
/// recognises it by `branchId` and brings the change of `main`, no abort.
#[test]
fn a_wall_changed_in_main_after_the_take_over_comes_into_the_updated_branch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    take_over_and_commit(&mut orchestrator);
    set_height(&mut orchestrator, "wall-004", 3.2);
    orchestrator
        .model_commit("Übernommene Wand höher", "")
        .unwrap();
    orchestrator.switch_branch("variante", None).unwrap();
    let orchestrator = Mutex::new(orchestrator);

    let state = update_branch(&orchestrator).unwrap();

    assert!(
        state
            .step2
            .iter()
            .any(|item| item.key == "chg:wall-004" && item.conflicts.is_empty()),
        "{:?}",
        state.step2.iter().map(|item| &item.key).collect::<Vec<_>>()
    );
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
    let wall = record(folder.path(), "objects/wall-004/object.json");
    assert_eq!(
        (&wall["branchId"], &wall["parameters"]["height"]),
        (&json!("wall~VA-m23ynw"), &json!(3.2))
    );
    assert!(!folder.path().join("objects/wall~VA-m23ynw").exists());
}

/// #453: the wall taken over before and changed in `variante` since is taken over again: the
/// same component, its record replaced, nothing refused.
#[test]
fn a_wall_changed_in_its_branch_is_taken_over_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    take_over_and_commit(&mut orchestrator);
    orchestrator.switch_branch("variante", None).unwrap();
    set_height(&mut orchestrator, "wall~VA-m23ynw", 3.5);
    orchestrator.model_commit("Neue Wand höher", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    let result = orchestrator
        .take_over_from_branch("variante", &["wall~VA-m23ynw".to_string()])
        .unwrap();

    assert_accepted(&result);
    assert_eq!(
        walls_on(&result.state, "storey-ground"),
        ["wall-001", "wall-002", "wall-003", "wall-004"]
    );
    assert_eq!(
        record(folder.path(), "objects/wall-004/object.json")["parameters"]["height"],
        3.5
    );
}

/// Takes `wall~VA-m23ynw` with its window from `variante` into `main` (`wall-004`) and commits.
fn take_over_and_commit(orchestrator: &mut Orchestrator) {
    assert_accepted(
        &orchestrator
            .take_over_from_branch("variante", &["wall~VA-m23ynw".to_string()])
            .unwrap(),
    );
    orchestrator.model_commit("Wand übernommen", "").unwrap();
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

/// The folders under `objects/` of the project in `folder`, sorted.
fn object_folders(folder: &Path) -> Vec<String> {
    let mut folders: Vec<String> = std::fs::read_dir(folder.join("objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    folders.sort();
    folders
}

/// The newest Provenance file below `provenance/merge/` of the project in `folder`.
fn take_over_provenance(folder: &Path) -> Value {
    let files: Vec<_> = project_files(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/merge/"))
        .collect();
    let (_, bytes) = files.last().expect("a Provenance file of the take-over");
    serde_json::from_slice(bytes).unwrap()
}

/// A new project with the walls wall-001 from (0, 0) to (4, 0) and wall-002 from (0, 3) to
/// (4, 3), both 2.8 m high, in its first Model Commit on main; the branch variante (Branch Code
/// `VA`) from there, with wall-001 3 m high and a new wall wall~VA-m23ynw from (0, 6) to
/// (4, 6) with a window window~VA-02smkj, committed;
/// back on main, another wall-003 from (0, 9) to (4, 9), committed.
fn variante_with_a_new_wall_and_window(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    for (start, end) in [([0.0, 0.0], [4.0, 0.0]), ([0.0, 3.0], [4.0, 3.0])] {
        assert_accepted(&orchestrator.create_wall(&wall_from(start, end)).unwrap());
    }
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    orchestrator.create_branch("variante", Some("VA")).unwrap();
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall~VA-m23ynw".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            })
            .unwrap(),
    );
    orchestrator.model_commit("Höher, neue Wand", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 9.0], [4.0, 9.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Andere neue Wand", "").unwrap();
    orchestrator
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

fn record(folder: &Path, path: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(path)).unwrap()).unwrap()
}

/// The files of the project folder with their bytes, without the repository and without
/// `.cache/`, where the states of commits are kept.
fn project_files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with(".cache/"))
        .collect()
}
