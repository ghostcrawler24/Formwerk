//! The merge of everything beside the 3D Objects (#370, ADR 0016) at Seam B (ADR 0001): with a
//! temporary project folder, the real Project Kernel and real libgit2. A Layer, a new
//! Provenance file of the AI and a file the kernel does not know, from the incoming branch,
//! are written by the merge and come into the merge commit.

use std::fs;

use application_orchestrator::{
    CadAttributeEdit, MergeEntryKind, Orchestrator, ParameterSetting, ParameterValue,
};
use git2::Repository;
use serde_json::Value;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

/// One valid line of a Provenance Log of the AI.
const AI_LINE: &str = r#"{"time":"2026-11-18T10:00:00Z","provider":"claude","model":"claude-opus-5-5","mode":"approval","request":"Lege eine Wand an","result":{"entries":[{"entityId":"wall-002","operation":"created","decision":"accepted","title":"Wand anlegen"}]},"repairAttempts":0,"tokens":{"input":1200,"output":340}}"#;

const AI_LOG: &str = "provenance/ai/20261118-100000-d4e5f6.jsonl";

#[test]
fn a_merge_writes_a_changed_layer_a_new_provenance_file_of_the_ai_and_a_new_file() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Change {
                id: "layer-001".to_string(),
                settings: vec![ParameterSetting {
                    key: "name".to_string(),
                    value: Some(ParameterValue::Text("Aussenwand".to_string())),
                }],
            }])
            .unwrap(),
    );
    fs::create_dir_all(folder.path().join("provenance/ai")).unwrap();
    fs::write(folder.path().join(AI_LOG), format!("{AI_LINE}\n")).unwrap();
    fs::write(folder.path().join("notizen.txt"), "Erdgeschoss\n").unwrap();
    orchestrator.model_commit("Layer umbenannt", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
    orchestrator.model_commit("Höher", "").unwrap();

    let state = orchestrator.merge_start("variante").unwrap();

    assert_eq!(
        state
            .step2
            .iter()
            .map(|entry| (entry.key.as_str(), entry.name.as_str(), entry.kind))
            .collect::<Vec<_>>(),
        [
            ("chg:layer-001", "Layer Wand", MergeEntryKind::Updated),
            ("new:notizen.txt", "Datei", MergeEntryKind::Created),
        ],
        "the Provenance file is no entry"
    );
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();

    let layers: Value =
        serde_json::from_str(&fs::read_to_string(folder.path().join("cad/layers.json")).unwrap())
            .unwrap();
    let layer = layers["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["id"] == "layer-001")
        .unwrap();
    assert_eq!(layer["name"], "Aussenwand");
    assert_eq!(
        fs::read_to_string(folder.path().join(AI_LOG)).unwrap(),
        format!("{AI_LINE}\n")
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("notizen.txt")).unwrap(),
        "Erdgeschoss\n"
    );
    assert!(
        orchestrator.working_changes().unwrap().entries.is_empty(),
        "everything is in the merge commit"
    );
    let repository = Repository::open(folder.path()).unwrap();
    let head = repository.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2);
    assert!(head.tree().unwrap().get_name("notizen.txt").is_some());
}

#[test]
fn a_saved_view_stands_in_the_merge_by_its_name() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    folder.write(
        "saved-views/saved-view~V-02smkj.json",
        r#"{"id":"saved-view~V-02smkj","recordSchemaVersion":1,"type":"savedView","name":"Umbau 1:50","viewRef":"view-001","scale":50}"#,
    );
    orchestrator.open_project(folder.path()).unwrap();
    orchestrator.model_commit("Saved View", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    let state = orchestrator.merge_start("variante").unwrap();

    assert_eq!(
        state
            .step2
            .iter()
            .map(|entry| (entry.name.as_str(), entry.kind))
            .collect::<Vec<_>>(),
        [("Saved View Umbau 1:50", MergeEntryKind::Created)]
    );
}

/// A new project in `folder` with the wall wall-001 from (0, 0) to (4, 0), 2.8 m high, in its
/// first Model Commit on `main`.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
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
