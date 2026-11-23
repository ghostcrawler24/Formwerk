//! Recognising an object by its `branchId` in every merge (#459, ADR 0019) at Seam A: three
//! project states from `fixtures/merge/branch-id-erkannt/`. The branch `dachvariante` was
//! merged into `main` at the common state `base`, where it still has the wall
//! `wall~DV-7f3k9q` with its window, its comment and its layer; `main` (`incoming`) has them
//! since with their Main IDs, the Branch IDs as `branchId`. Before the three-way comparison
//! the merge gives the sides that still have a Branch ID the Main ID: one component, no pair of
//! „gelöscht“ and „angelegt“, no duplicate.

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use project_fixture::ProjectFixture;
use project_kernel::{
    MergeInfo, MergeItemKind, MergeSession, load_project, validate_project, write_merge_outcome,
};
use serde_json::{Value, json};

#[test]
fn updating_the_branch_gives_it_the_main_ids_main_gave_its_objects() {
    let mut session = start(["base", "base", "incoming"], "dachvariante");

    let state = session.state();
    assert_eq!(items(state.step1()), [], "the branch changed nothing");
    assert_eq!(
        items(state.step2()),
        [("wall-002", MergeItemKind::Created)],
        "the wall of the branch is in main under its Main ID: no „gelöscht“, no „angelegt“"
    );
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session.finish("2026-11-23T11:00:00Z", "m4n5").unwrap();

    let project = side_copy("base");
    write_merge_outcome(project.path(), &outcome).unwrap();
    let merged = load_project(project.path()).unwrap();
    let report = validate_project(&merged);
    assert!(report.is_success(), "{report:?}");
    assert_eq!(
        object_folders(project.path()),
        ["wall-001", "wall-002", "wall-003"],
        "no duplicate of the wall under its Branch ID"
    );
    let json = |path: &str| read(project.path(), path);
    let wall = json("objects/wall-003/object.json");
    assert_eq!(
        (&wall["id"], &wall["branchId"]),
        (&json!("wall-003"), &json!("wall~DV-7f3k9q"))
    );
    assert_eq!(wall["layerRef"], "layer-002");
    assert_eq!(
        json("objects/wall-001/object.json")["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
    let window = json("objects/wall-003/window-001.json");
    assert_eq!(
        (&window["branchId"], &window["references"]["hostRef"]),
        (&json!("window~DV-2m8x4p"), &json!("wall-003"))
    );
    assert!(
        !project
            .path()
            .join("comments/comment~DV-q4r8st.json")
            .exists()
    );
    let comment = json("comments/comment-001.json");
    assert_eq!(comment["references"]["objectRefs"], json!(["wall-003"]));
    assert_eq!(
        comment["entries"]["20261119T102000Z-i001"]["text"], "Ist #wall~DV-7f3k9q hoch genug?",
        "texts are never rewritten"
    );
    assert_eq!(
        json("cad/layers.json")["entries"],
        json!([
            { "id": "layer-001", "name": "Wand", "visible": true },
            { "id": "layer-002", "branchId": "layer~DV-9n5w2z", "name": "Wand Variante", "visible": true },
        ])
    );
    assert_eq!(
        json("id-counters.json")["counters"],
        json!({ "comment": 1, "layer": 2, "wall": 3, "window": 1 })
    );
}

#[test]
fn a_change_of_the_branch_after_its_merge_into_main_goes_on_with_the_main_id() {
    let mut session = start(["base", "target-changed", "incoming"], "dachvariante");

    let state = session.state();
    assert_eq!(
        items(state.step1()),
        [("wall-003", MergeItemKind::Updated)],
        "the branch changed the wall it still has under its Branch ID"
    );
    assert_eq!(items(state.step2()), [("wall-002", MergeItemKind::Created)]);
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session.finish("2026-11-23T11:00:00Z", "m4n5").unwrap();

    let project = side_copy("target-changed");
    write_merge_outcome(project.path(), &outcome).unwrap();
    assert_eq!(
        object_folders(project.path()),
        ["wall-001", "wall-002", "wall-003"]
    );
    let wall = read(project.path(), "objects/wall-003/object.json");
    assert_eq!(wall["branchId"], "wall~DV-7f3k9q");
    assert_eq!(
        wall["parameters"]["height"], 3.1,
        "the change of the branch stays"
    );
}

#[test]
fn merged_into_main_again_the_change_of_the_branch_comes_to_the_main_id() {
    let mut session = start(["base", "incoming", "target-changed"], "main");

    let state = session.state();
    assert_eq!(items(state.step1()), [("wall-002", MergeItemKind::Created)]);
    assert_eq!(
        items(state.step2()),
        [("wall-003", MergeItemKind::Updated)],
        "the wall main has under its Main ID"
    );
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-11-23T12:00:00Z", "p7q8", &BTreeMap::new())
        .unwrap();

    assert!(
        !outcome.commit_message().contains("heißt jetzt"),
        "no entity arrives in main a second time: {}",
        outcome.commit_message()
    );
    let project = side_copy("incoming");
    write_merge_outcome(project.path(), &outcome).unwrap();
    assert_eq!(
        object_folders(project.path()),
        ["wall-001", "wall-002", "wall-003"]
    );
    let wall = read(project.path(), "objects/wall-003/object.json");
    assert_eq!(wall["branchId"], "wall~DV-7f3k9q");
    assert_eq!(wall["parameters"]["height"], 3.1);
    assert_eq!(
        read(project.path(), "id-counters.json")["counters"],
        json!({ "comment": 1, "layer": 2, "wall": 3, "window": 1 }),
        "no new number"
    );
}

/// `path` below the project folder `root` as JSON.
fn read(root: &Path, path: &str) -> Value {
    let text = fs::read_to_string(root.join(path)).unwrap_or_else(|_| panic!("{path} exists"));
    serde_json::from_str(&text).unwrap()
}

/// The folders under `objects/` of the project folder `root`, sorted.
fn object_folders(root: &Path) -> Vec<String> {
    let mut folders: Vec<String> = fs::read_dir(root.join("objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    folders.sort();
    folders
}

fn items(items: &[project_kernel::MergeItem]) -> Vec<(&str, MergeItemKind)> {
    items
        .iter()
        .map(|item| (item.entity_id(), item.kind()))
        .collect()
}

/// The merge of the sides `[base, target, incoming]` of the case into `target`; into `main`
/// started as the orchestrator starts it there ([`MergeSession::start_into_main`]).
fn start(sides: [&str; 3], target: &str) -> MergeSession {
    let load = |side: &str| load_project(case().join(side)).expect("fixture should load");
    let into_main = target == "main";
    let info = MergeInfo {
        target: target.to_string(),
        source: if into_main { "dachvariante" } else { "main" }.to_string(),
        base_commit: "b".repeat(40),
        target_commit: "t".repeat(40),
        source_commit: "s".repeat(40),
    };
    let [base, target, incoming] = sides.map(load);
    if into_main {
        MergeSession::start_into_main(base, target, incoming, info)
    } else {
        MergeSession::start(base, target, incoming, info)
    }
    .expect("the merge starts")
}

fn case() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/merge/branch-id-erkannt")
}

/// A temporary project folder with the files of `side` of the case.
fn side_copy(side: &str) -> ProjectFixture {
    fn copy(fixture: &ProjectFixture, root: &Path, folder: &Path) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                copy(fixture, root, &path);
            } else {
                let relative = path_text(path.strip_prefix(root).unwrap());
                fixture.write(&relative, fs::read(&path).unwrap());
            }
        }
    }
    let fixture = ProjectFixture::empty_folder("projekt");
    let root = case().join(side);
    copy(&fixture, &root, &root);
    fixture
}

fn path_text(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
