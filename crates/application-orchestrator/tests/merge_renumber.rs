//! The same new ID on both branches (#367, ADR 0016) at Seam B (ADR 0001): with a temporary
//! project folder, the real Project Kernel and real libgit2, the merge renumbers the wall of
//! the incoming branch, writes it with its window into its new folder and keeps the
//! renumbering in its Provenance file. Like `merge.rs`, this test program hides the machine's
//! Git configuration and sets the author in each repository.

use std::path::Path;

use application_orchestrator::{
    NewWindow, OpeningAnchor, Orchestrator, ParameterSetting, WallSide,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from,
};

#[test]
fn the_merge_writes_the_renumbered_wall_into_its_new_folder_and_keeps_the_renumbering() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    create_wall(&mut orchestrator, [0.0, 0.0], [6.0, 0.0]);
    orchestrator.model_commit("Erste Wand", "").unwrap();
    // Both branches create a wall-002, the one of `variante` with a window: without a Branch
    // Code it gives out Main IDs (#456).
    support::create_branch_without_code(&mut orchestrator, "variante");
    create_wall(&mut orchestrator, [0.0, 4.0], [6.0, 4.0]);
    assert_accepted(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-002".to_string(),
                distance: 3.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            })
            .unwrap(),
    );
    orchestrator
        .model_commit("Nordwand mit Fenster", "")
        .unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    create_wall(&mut orchestrator, [0.0, 8.0], [6.0, 8.0]);
    orchestrator.model_commit("Gartenwand", "").unwrap();

    let state = orchestrator.merge_start("variante").unwrap();
    assert_eq!(
        state
            .step2
            .iter()
            .map(|entry| (entry.key.as_str(), entry.renamed_from.as_deref()))
            .collect::<Vec<_>>(),
        [("new:wall-003", Some("wall-002")), ("new:window-001", None)]
    );
    assert_eq!(state.step1[0].renamed_from, None);
    orchestrator.merge_keep_all().unwrap();
    orchestrator
        .merge_answer("new:wall-003", application_orchestrator::MergeAnswer::Take)
        .unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();

    let wall = record(folder.path(), "objects/wall-003/object.json");
    assert_eq!(wall["id"], "wall-003");
    assert_eq!(wall["placement"]["axis"][0], json!([0.0, 4.0, 0.0]));
    let window = record(folder.path(), "objects/wall-003/window-001.json");
    assert_eq!(window["references"]["hostRef"], "wall-003");
    let main_wall = record(folder.path(), "objects/wall-002/object.json");
    assert_eq!(main_wall["placement"]["axis"][0], json!([0.0, 8.0, 0.0]));
    assert!(
        !folder
            .path()
            .join("objects/wall-002/window-001.json")
            .exists()
    );
    let counters = &record(folder.path(), "id-counters.json")["counters"];
    assert_eq!(
        (&counters["wall"], &counters["window"]),
        (&json!(3), &json!(1))
    );
    assert_eq!(
        merge_provenance(folder.path())["renumbered"],
        json!([{ "from": "wall-002", "to": "wall-003", "branch": "variante" }])
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
}

fn create_wall(orchestrator: &mut Orchestrator, start: [f64; 2], end: [f64; 2]) {
    assert_accepted(&orchestrator.create_wall(&wall_from(start, end)).unwrap());
}

/// The JSON of the record at `path` in the project folder `folder`.
fn record(folder: &Path, path: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(path)).unwrap()).unwrap()
}

/// The one Provenance file below `provenance/merge/` of the project in `folder`.
fn merge_provenance(folder: &Path) -> Value {
    let files: Vec<_> = folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/merge/"))
        .collect();
    let [(_, bytes)] = files.as_slice() else {
        panic!("one Provenance file of the merge: {files:?}");
    };
    serde_json::from_slice(bytes).unwrap()
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator_with(FakeEngine::new(), user_data)
}
