//! The switch to the Main ID when a branch is merged into `main` (#458, ADR 0019), at Seam B
//! (ADR 0001): with a temporary project folder, the real Project Kernel and real libgit2,
//! without a Remote. What a branch drew has Branch IDs until the merge into `main` finishes;
//! then each object gets the next Main ID, hosts before subblocks, with its folder, its
//! references and `branchId`, the Provenance file lists the Main IDs and the merge commit
//! names them. The random parts come from the fixed sequence with seed 1 (`m23ynw`, `02smkj`,
//! `gw3c9t`, …). Like `merge.rs`, this test program hides the machine's Git configuration and
//! sets the author in each repository.

use std::path::Path;

use application_orchestrator::{
    ChangeOperation, ChangeResult, MergeAnswer, NewWindow, OpeningAnchor, Orchestrator,
    ParameterSetting, WallSide,
};
use git2::Repository;
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from,
};

/// Scenario „Branch anlegen und in main mergen“ without a Remote.
#[test]
fn a_branch_merged_into_main_gives_its_objects_main_ids_hosts_before_subblocks() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let wall = created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    let window = created(&create_window(&mut orchestrator, &wall));
    let comment = created(
        &orchestrator
            .create_comment(
                std::slice::from_ref(&wall),
                "Ist #wall~DV-m23ynw hoch genug?",
            )
            .unwrap(),
    );
    orchestrator.model_commit("Wand mit Fenster", "").unwrap();
    assert_eq!(
        [wall.as_str(), window.as_str(), comment.as_str()],
        ["wall~DV-m23ynw", "window~DV-02smkj", "comment~DV-gw3c9t"]
    );
    orchestrator.switch_branch("main", None).unwrap();

    let state = orchestrator.merge_start("dachvariante").unwrap();
    assert!(state.step1.is_empty(), "{:?}", state.step1);
    assert_eq!(
        state
            .step2
            .iter()
            .map(|entry| entry.key.as_str())
            .collect::<Vec<_>>(),
        [
            "new:wall~DV-m23ynw",
            "new:window~DV-02smkj",
            "new:comment~DV-gw3c9t"
        ],
        "the tab shows the Branch IDs until the finish"
    );
    orchestrator.merge_keep_all().unwrap();
    let state = orchestrator.merge_take_all_without_conflict().unwrap();
    let result = state.result.expect("both steps are done");
    assert!(result.can_finish);
    let state = orchestrator.merge_finish().unwrap();

    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    let wall = record(folder.path(), "objects/wall-002/object.json");
    assert_eq!(
        wall.as_object().unwrap().keys().take(2).collect::<Vec<_>>(),
        ["id", "branchId"]
    );
    assert_eq!(
        (&wall["id"], &wall["branchId"]),
        (&json!("wall-002"), &json!("wall~DV-m23ynw"))
    );
    let window = record(folder.path(), "objects/wall-002/window-001.json");
    assert_eq!(
        (&window["branchId"], &window["references"]["hostRef"]),
        (&json!("window~DV-02smkj"), &json!("wall-002"))
    );
    let comment = record(folder.path(), "comments/comment-001.json");
    assert_eq!(comment["branchId"], "comment~DV-gw3c9t");
    assert_eq!(comment["references"]["objectRefs"], json!(["wall-002"]));
    assert!(
        comment
            .to_string()
            .contains("Ist #wall~DV-m23ynw hoch genug?"),
        "the text stays as written"
    );
    assert!(!folder.path().join("objects/wall~DV-m23ynw").exists());
    let counters = &record(folder.path(), "id-counters.json")["counters"];
    assert_eq!(
        (&counters["wall"], &counters["window"], &counters["comment"]),
        (&json!(2), &json!(1), &json!(1))
    );
    assert_eq!(
        merge_provenance(folder.path())["mainIds"],
        json!([
            { "branchId": "comment~DV-gw3c9t", "mainId": "comment-001" },
            { "branchId": "wall~DV-m23ynw", "mainId": "wall-002" },
            { "branchId": "window~DV-02smkj", "mainId": "window-001" },
        ]),
        "created in one commit: by Branch ID, the window after its wall"
    );
    assert_eq!(
        head_message(folder.path()),
        "Merge dachvariante in main\n\n\
         - comment~DV-gw3c9t heißt jetzt comment-001\n\
         - wall~DV-m23ynw heißt jetzt wall-002\n\
         - window~DV-02smkj heißt jetzt window-001\n"
    );
}

/// Scenario „Zwei Branches gleichzeitig“: A arrives in `main` first and gets the next number,
/// B after it the following one; the number of A stays.
#[test]
fn two_branches_arrive_in_main_one_after_the_other_and_the_first_keeps_its_number() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante-a", Some("A")).unwrap();
    created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Wand A", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    orchestrator.create_branch("variante-b", Some("B")).unwrap();
    created(&create_wall(&mut orchestrator, [0.0, 6.0], [4.0, 6.0]));
    orchestrator.model_commit("Wand B", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    merge_all(&mut orchestrator, "variante-a");
    let wall_a = record(folder.path(), "objects/wall-002/object.json");
    merge_all(&mut orchestrator, "variante-b");

    assert_eq!(wall_a["branchId"], "wall~A-m23ynw");
    assert_eq!(
        record(folder.path(), "objects/wall-002/object.json"),
        wall_a,
        "the number of A stays"
    );
    assert_eq!(
        record(folder.path(), "objects/wall-003/object.json")["branchId"],
        "wall~B-02smkj"
    );
    assert_eq!(
        head_message(folder.path()),
        "Merge variante-b in main\n\n- wall~B-02smkj heißt jetzt wall-003\n"
    );
    assert_eq!(
        record(folder.path(), "id-counters.json")["counters"]["wall"],
        3
    );
}

/// Scenario „Im Branch gelöscht, beim Merge nicht übernommen“: neither uses a Main number.
#[test]
fn an_object_deleted_in_the_branch_or_not_taken_uses_no_main_number() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let deleted = created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    let skipped = created(&create_wall(&mut orchestrator, [0.0, 6.0], [4.0, 6.0]));
    assert_accepted(&orchestrator.delete_objects(&[deleted]).unwrap());
    let taken = created(&create_wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]));
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    orchestrator.merge_start("dachvariante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator
        .merge_answer(&format!("new:{skipped}"), MergeAnswer::Skip)
        .unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();

    assert_eq!(taken, "wall~DV-gw3c9t");
    assert_eq!(
        merge_provenance(folder.path())["mainIds"],
        json!([{ "branchId": "wall~DV-gw3c9t", "mainId": "wall-002" }])
    );
    assert_eq!(
        record(folder.path(), "id-counters.json")["counters"]["wall"],
        2
    );
    let walls: Vec<String> = folder_contents(folder.path())
        .into_iter()
        .filter(|(path, _)| path.starts_with("objects/"))
        .filter_map(|(path, _)| path.strip_suffix("/object.json").map(str::to_string))
        .collect();
    assert_eq!(walls, ["objects/wall-001", "objects/wall-002"]);
}

/// Merges `source` into the current branch, every entry kept and taken.
fn merge_all(orchestrator: &mut Orchestrator, source: &str) {
    orchestrator.merge_start(source).unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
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

/// The JSON of the record at `path` in the project folder `folder`.
fn record(folder: &Path, path: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(path)).unwrap()).unwrap()
}

/// The newest Provenance file below `provenance/merge/` of the project in `folder`.
fn merge_provenance(folder: &Path) -> Value {
    let files: Vec<_> = folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/merge/"))
        .collect();
    let (_, bytes) = files.last().expect("a Provenance file of the merge");
    serde_json::from_slice(bytes).unwrap()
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
