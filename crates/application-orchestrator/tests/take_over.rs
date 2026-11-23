//! „Aus Branch übernehmen“ (#389), at Seam B (ADR 0001): with a temporary project folder, the
//! real Project Kernel and real libgit2. Components of the last commit of another Model Branch
//! come into the current one as the Undo Step „Aus Branch übernehmen“, without a checkout;
//! „Kopieren“ in the view on that branch and „Einfügen“ give copies with new IDs. Like
//! `merge.rs`, this test program hides the machine's Git configuration and sets the author in
//! each repository.

use std::path::Path;

use application_orchestrator::{
    ChangeStatus, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting, WallSide,
};
use serde_json::Value;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from, walls_on,
};

#[test]
fn taking_over_from_a_branch_is_one_undo_step_with_the_same_wall_replaced_and_a_new_one_renumbered()
{
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    let before = project_files(folder.path());

    let result = orchestrator
        .take_over_from_branch(
            "variante",
            &["wall-001".to_string(), "wall-003".to_string()],
        )
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Aus Branch übernehmen"));
    assert_eq!(
        walls_on(&result.state, "storey-ground"),
        ["wall-001", "wall-002", "wall-003", "wall-004"]
    );
    let changed: Vec<String> = project_files(folder.path())
        .into_iter()
        .filter(|file| !before.contains(file))
        .map(|(path, _)| path)
        .collect();
    let [counters, wall_001, wall_004, window, provenance] = changed.as_slice() else {
        panic!("{changed:?}");
    };
    assert_eq!(counters, "id-counters.json");
    assert_eq!(wall_001, "objects/wall-001/object.json");
    assert_eq!(wall_004, "objects/wall-004/object.json");
    assert_eq!(window, "objects/wall-004/window-001.json");
    assert!(
        provenance.starts_with("provenance/merge/") && provenance.ends_with(".json"),
        "{provenance}"
    );
    assert_eq!(record(folder.path(), wall_001)["parameters"]["height"], 3.0);
    let provenance = record(folder.path(), provenance);
    assert_eq!(provenance["kind"], "takeOver");
    assert_eq!(provenance["target"], "main");
    assert_eq!(provenance["source"], "variante");
    assert_eq!(
        provenance["renumbered"],
        serde_json::json!([{ "from": "wall-003", "to": "wall-004", "branch": "variante" }])
    );
    // Nothing was checked out.
    assert_eq!(current_branch(&orchestrator), "main");

    assert_accepted(&orchestrator.undo().unwrap());
    // Like every Undo Step, Rückgängig gives no ID out again: only the counters stay.
    let without_counters = |files: Vec<(String, Vec<u8>)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != "id-counters.json")
            .collect::<Vec<_>>()
    };
    assert_eq!(
        without_counters(project_files(folder.path())),
        without_counters(before)
    );
}

#[test]
fn a_window_without_its_wall_is_not_taken_over() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_with_a_new_wall_and_window(&user_data, &folder);
    let before = project_files(folder.path());

    let error = orchestrator
        .take_over_from_branch("variante", &["window-001".to_string()])
        .unwrap_err();

    // The message the user acts on, without the prefix of an invalid change (#389).
    assert_eq!(
        error.to_string(),
        "Wand wall-003 fehlt in main; übernimm sie mit"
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

/// A new project with the walls wall-001 from (0, 0) to (4, 0) and wall-002 from (0, 3) to
/// (4, 3), both 2.8 m high, in its first Model Commit on main; the branch variante from there,
/// with wall-001 3 m high and a new wall-003 from (0, 6) to (4, 6) with a window, committed;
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
    // Without a Branch Code `variante` gives out Main IDs, so both start a wall-003 (#456).
    support::create_branch_without_code(&mut orchestrator, "variante");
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
                host_ref: "wall-003".to_string(),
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
