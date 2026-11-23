//! Moving up the own new objects on a Pull on `main` (#463, ADR 0019 rule 4) at Seam A: three
//! project states from `fixtures/merge/gleiche-main-id-pull/`. The local `main` (the target)
//! created `wall-002` with a window in it and has not pushed it; `origin/main` (incoming) gave
//! `wall-002` out for another wall meanwhile. Merging into `main`, the target's own wall
//! moves up to the next free number with its folder and every reference to it; the incoming
//! wall keeps its number. The Provenance file lists the move under `moved`, the merge commit
//! one line.

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use project_fixture::ProjectFixture;
use project_kernel::{
    IdScheme, MergeInfo, MergeOutcome, MergeSession, load_project, validate_project,
    write_merge_outcome,
};
use serde_json::{Value, json};

#[test]
fn the_own_new_wall_moves_up_when_origin_main_gave_out_its_id_for_another_wall() {
    let load = |side: &str| load_project(case().join(side)).expect("fixture should load");
    let mut session = MergeSession::start_into_main(
        load("base"),
        load("target"),
        load("incoming"),
        MergeInfo {
            target: "main".to_string(),
            source: "origin/main".to_string(),
            base_commit: "b".repeat(40),
            target_commit: "t".repeat(40),
            source_commit: "s".repeat(40),
        },
    )
    .expect("the merge starts");

    assert_eq!(
        session
            .moved()
            .iter()
            .map(|moved| (moved.from(), moved.to()))
            .collect::<Vec<_>>(),
        [("wall-002", "wall-003")]
    );
    let state = session.state();
    let ids = |items: &[project_kernel::MergeItem]| -> Vec<String> {
        items
            .iter()
            .map(|item| item.entity_id().to_string())
            .collect()
    };
    assert_eq!(
        ids(state.step2()),
        ["wall-002"],
        "the incoming wall keeps its number"
    );
    assert!(
        ids(state.step1()).contains(&"wall-003".to_string()),
        "the own wall shows its new number: {:?}",
        ids(state.step1())
    );

    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-11-23T10:00:00Z", "s1s1", &BTreeMap::new())
        .unwrap();

    let written = written(&outcome);
    assert_eq!(
        written
            .iter()
            .map(|(path, json)| (path.as_str(), json.is_some()))
            .collect::<Vec<_>>(),
        [
            ("id-counters.json", true),
            ("objects/wall-001/object.json", true),
            ("objects/wall-002/object.json", true),
            ("objects/wall-002/window-001.json", false),
            ("objects/wall-003/object.json", true),
            ("objects/wall-003/window-001.json", true),
            ("provenance/merge/2026-11-23T10-00-00Z-s1s1.json", true),
        ],
        "the own wall and its window move to the folder of the new number"
    );
    let json = |path: &str| {
        written
            .iter()
            .find(|(written, _)| written == path)
            .and_then(|(_, json)| json.clone())
            .unwrap_or_else(|| panic!("{path} is written"))
    };
    assert_eq!(json("objects/wall-002/object.json")["name"], "Gartenwand");
    let own = json("objects/wall-003/object.json");
    assert_eq!(
        (&own["id"], &own["name"]),
        (&json!("wall-003"), &json!("Aussenwand Ost"))
    );
    assert_eq!(own.get("branchId"), None, "a moved Main ID keeps no old ID");
    assert_eq!(
        json("objects/wall-003/window-001.json")["references"]["hostRef"],
        "wall-003"
    );
    assert_eq!(
        json("objects/wall-001/object.json")["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
    assert_eq!(
        json("id-counters.json")["counters"],
        json!({ "wall": 3, "window": 1 })
    );
    assert_eq!(
        json("provenance/merge/2026-11-23T10-00-00Z-s1s1.json")["moved"],
        json!([{ "from": "wall-002", "to": "wall-003" }])
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge origin/main in main\n\n- wall-002 heißt jetzt wall-003\n"
    );

    let project = side_copy("target");
    write_merge_outcome(project.path(), &outcome).unwrap();
    assert!(
        !project
            .path()
            .join("objects/wall-002/window-001.json")
            .exists(),
        "no window is left in the old folder"
    );
    let merged = load_project(project.path()).unwrap();
    let report = validate_project(&merged.with_id_scheme(IdScheme::Main));
    assert!(report.is_success(), "{report:?}");
}

/// The records of `outcome` by path, with their JSON after (`None`: deleted).
fn written(outcome: &MergeOutcome) -> Vec<(String, Option<Value>)> {
    outcome
        .records()
        .iter()
        .map(|record| {
            (
                path_text(record.path()),
                record
                    .after()
                    .map(|text| serde_json::from_str(text).unwrap()),
            )
        })
        .collect()
}

fn case() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/merge/gleiche-main-id-pull")
}

/// A temporary project folder with the files of `side`.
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
