//! The arrival in `main` without a merge (#544, ADR 0019) at Seam A: the state of a branch from
//! `fixtures/merge/branch-ids-nach-main/`, as in a copy of its folder. Every entity with a
//! Branch ID gets the next Main ID, hosts first; what has a Main ID keeps it. The files change
//! only with `write`, and `take_back` gives them back their text.

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;

use std::path::{Path, PathBuf};

use project_fixture::ProjectFixture;
use project_kernel::{
    MergeLogKind, ProjectSnapshot, arrive_in_main, load_project, read_merge_logs, validate_project,
};

const TIME: &str = "2026-12-29T10:00:00Z";

#[test]
fn every_entity_with_a_branch_id_gets_its_main_id_and_the_provenance_file_lists_them() {
    let snapshot = load_project(case("incoming")).unwrap();

    let arrival = arrive_in_main(&snapshot, TIME, "k3f9").unwrap();

    let main_ids: Vec<_> = arrival
        .main_ids()
        .iter()
        .map(|id| (id.earlier_id(), id.main_id()))
        .collect();
    assert_eq!(
        main_ids,
        [
            ("comment~DV-q4r8st", "comment-001"),
            ("layer~DV-9n5w2z", "layer-002"),
            ("wall~DV-7f3k9q", "wall-002"),
            ("window~DV-2m8x4p", "window-001"),
        ]
    );
    let after = arrival.after();
    assert_eq!(validate_project(after).diagnostics(), []);
    let logs = read_merge_logs(after);
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].kind(), MergeLogKind::Arrival);
    assert_eq!(logs[0].main_ids(), arrival.main_ids());
    assert_eq!(
        logs[0].record_path(),
        Path::new("provenance/merge/2026-12-29T10-00-00Z-k3f9.json")
    );
    assert!(
        arrive_in_main(after, TIME, "k3f9").is_none(),
        "nothing is left to arrive"
    );
}

/// The fields and their order are the file format; no branch and no commit is the source.
#[test]
fn the_provenance_file_is_written_byte_for_byte_like_this() {
    let snapshot = load_project(case("incoming")).unwrap();

    let arrival = arrive_in_main(&snapshot, TIME, "k3f9").unwrap();

    let path = Path::new("provenance/merge/2026-12-29T10-00-00Z-k3f9.json");
    assert_eq!(
        arrival.after().record(path).unwrap().text(),
        r#"{
  "kind": "arrival",
  "time": "2026-12-29T10:00:00Z",
  "target": "main",
  "source": "",
  "baseCommit": "",
  "targetCommit": "",
  "sourceCommit": "",
  "mainIds": [
    {
      "branchId": "comment~DV-q4r8st",
      "mainId": "comment-001"
    },
    {
      "branchId": "layer~DV-9n5w2z",
      "mainId": "layer-002"
    },
    {
      "branchId": "wall~DV-7f3k9q",
      "mainId": "wall-002"
    },
    {
      "branchId": "window~DV-2m8x4p",
      "mainId": "window-001"
    }
  ]
}
"#
    );
}

#[test]
fn a_state_without_branch_ids_has_nothing_to_arrive() {
    let snapshot = load_project(case("base")).unwrap();
    assert!(arrive_in_main(&snapshot, TIME, "k3f9").is_none());
}

#[test]
fn writing_it_gives_the_state_after_it_and_taking_it_back_the_one_before() {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    for record in load_project(case("incoming")).unwrap().records() {
        folder.write(record.relative_path().to_str().unwrap(), record.text());
    }
    let before = folder.files();
    let arrival = arrive_in_main(&load_project(folder.path()).unwrap(), TIME, "k3f9").unwrap();
    assert_eq!(folder.files(), before, "only in memory until then");

    arrival.write().unwrap();
    let written = load_project(folder.path()).unwrap();
    assert_eq!(texts(&written), texts(arrival.after()));

    arrival.take_back().unwrap();
    assert_eq!(folder.files(), before);
}

fn case(state: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/merge/branch-ids-nach-main")
        .join(state)
}

fn texts(snapshot: &ProjectSnapshot) -> Vec<(&Path, &str)> {
    let records = snapshot.records().iter();
    records
        .map(|record| (record.relative_path(), record.text()))
        .collect()
}
