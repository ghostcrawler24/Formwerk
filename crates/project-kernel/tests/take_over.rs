//! „Aus Branch übernehmen“ (#389, Stories 25–33) at Seam A: components chosen in a read-only
//! view of another Model Branch come into the current one, as a change of the kernel with the
//! state of the other branch and the common state of both. The fixtures are the three states
//! of the merges of M8 A (`fixtures/merge/<case>/{base,target,incoming}`): the project folder
//! is one side, the other branch another, the common state `base`.

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use project_fixture::ProjectFixture;
use project_kernel::{
    ChangeStatus, MergeAnswer, MergeInfo, MergeItemKind, MergeSession, ProjectChange,
    ProjectKernelError, ProjectSnapshot, TakeOver, ValidationSeverity, apply_change,
    base_with_take_overs, load_project, validate_project, write_merge_outcome,
};
use serde_json::{Value, json};

/// Story 26: a wall both branches have since the common state gets the record of the other
/// branch, word for word; a window only the current branch has stays in it.
#[test]
fn the_same_component_gets_its_record_from_the_other_branch_and_keeps_its_own_new_windows() {
    let project = side_copy("verschiedene-parameter", "target");
    project.write(
        "objects/wall-001/window-009.json",
        window("window-009", "wall-001", 3.0).to_string(),
    );
    project.write(
        "id-counters.json",
        json!({ "recordSchemaVersion": 1, "type": "idCounters", "counters": { "wall": 1, "window": 9 } })
            .to_string(),
    );
    let before = project.files();

    let outcome = apply_change(
        project.path(),
        &take_over("verschiedene-parameter", "incoming", &["wall-001"]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        written(&outcome),
        ["objects/wall-001/object.json"],
        "no counter, no Provenance file"
    );
    assert_eq!(
        text(&project, "objects/wall-001/object.json"),
        fixture_text(
            "verschiedene-parameter",
            "incoming",
            "objects/wall-001/object.json"
        ),
        "the record of the other branch, word for word"
    );
    assert!(
        project
            .path()
            .join("objects/wall-001/window-009.json")
            .exists()
    );
    assert!(outcome.new_entity_ids().is_empty());

    apply_change(project.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(project.files(), before, "Rückgängig gives the folder back");
}

/// Stories 27 and 29: a wall the current branch lacks comes with its ID and its window as
/// the other branch has them; the wall it is joined to in the current branch joins it back.
#[test]
fn a_new_wall_comes_with_its_id_its_window_and_its_join() {
    let project = side_copy("neue-wand-mit-fenster", "incoming");

    let outcome = apply_change(
        project.path(),
        &take_over("neue-wand-mit-fenster", "target", &["wall-002"]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-002", "window-001"]);
    assert_eq!(
        written(&outcome),
        [
            "id-counters.json",
            "objects/wall-001/object.json",
            "objects/wall-002/object.json",
            "objects/wall-002/window-001.json",
        ]
    );
    for path in [
        "objects/wall-002/object.json",
        "objects/wall-002/window-001.json",
    ] {
        assert_eq!(
            text(&project, path),
            fixture_text("neue-wand-mit-fenster", "target", path)
        );
    }
    let wall = read(&project, "objects/wall-001/object.json");
    assert_eq!(
        wall["parameters"]["thickness"], 0.36,
        "its own change stays"
    );
    assert_eq!(
        wall["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        read(&project, "id-counters.json")["counters"],
        json!({ "wall": 2, "window": 1 }),
        "the highest counter of each key"
    );
    assert_valid(&project);
}

/// Story 30: a window whose wall the current branch lacks does not come alone.
#[test]
fn a_window_without_its_wall_in_the_current_branch_is_refused_naming_the_wall() {
    let project = side_copy("neue-wand-mit-fenster", "incoming");
    let before = project.files();

    let error = apply_change(
        project.path(),
        &take_over("neue-wand-mit-fenster", "target", &["window-001"]),
    )
    .unwrap_err();

    assert!(
        matches!(&error, ProjectKernelError::Refused { message }
            if message == "Wand wall-002 fehlt in main; übernimm sie mit"),
        "{error}"
    );
    assert_eq!(project.files(), before);
}

/// Story 28 with ADR 0019: both branches created another `wall-003`; with Branch IDs this
/// does not happen, and taking it over is refused instead of renumbering it.
#[test]
fn the_same_new_id_of_another_component_is_refused() {
    let project = side_copy("gleiche-neue-id", "target");
    let before = project.files();

    let error = apply_change(
        project.path(),
        &take_over("gleiche-neue-id", "incoming", &["wall-003"]),
    )
    .unwrap_err();

    assert!(
        matches!(&error, ProjectKernelError::Refused { message }
            if message == "wall-003 gibt es in main schon als anderes Bauteil."),
        "{error}"
    );
    assert_eq!(project.files(), before);
}

/// #460, Stories 26 and 27: a wall with a window, which the other branch created with Branch
/// IDs, arrives in `main` for the first time: wall and window get their Main IDs in the same
/// change, hosts first, with `id`, `branchId`, `hostRef` and the join of the wall next to it;
/// the Provenance file `takeOver` lists them under `mainIds`, and the counters count them.
#[test]
fn a_wall_with_window_taken_over_into_main_gets_main_ids() {
    let project = side_copy("uebernehmen-nach-main", "target");
    let before = project.files();

    let outcome = apply_change(
        project.path(),
        &take_over_into_main(
            "uebernehmen-nach-main",
            "incoming",
            &["wall~DV-7f3k9q"],
            &[("wall~DV-7f3k9q", 200), ("window~DV-2m8x4p", 100)],
        ),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-003", "window-001"]);
    assert_eq!(
        written(&outcome),
        [
            "id-counters.json",
            "objects/wall-001/object.json",
            "objects/wall-003/object.json",
            "objects/wall-003/window-001.json",
            "provenance/merge/2026-11-19T10-12-00Z-k3f9.json",
        ],
        "the Branch IDs are never on `main`"
    );
    let wall = read(&project, "objects/wall-003/object.json");
    assert_eq!(
        wall.as_object().unwrap().keys().take(2).collect::<Vec<_>>(),
        ["id", "branchId"]
    );
    assert_eq!(
        (&wall["id"], &wall["branchId"]),
        (&json!("wall-003"), &json!("wall~DV-7f3k9q"))
    );
    let window = read(&project, "objects/wall-003/window-001.json");
    assert_eq!(
        (
            &window["id"],
            &window["branchId"],
            &window["references"]["hostRef"]
        ),
        (
            &json!("window-001"),
            &json!("window~DV-2m8x4p"),
            &json!("wall-003")
        )
    );
    assert_eq!(
        read(&project, "objects/wall-001/object.json")["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
    assert_eq!(
        read(&project, "id-counters.json")["counters"],
        json!({ "wall": 3, "window": 1 })
    );
    let provenance = read(&project, "provenance/merge/2026-11-19T10-12-00Z-k3f9.json");
    assert_eq!(provenance["kind"], "takeOver");
    assert_eq!(
        provenance["mainIds"],
        json!([
            { "branchId": "wall~DV-7f3k9q", "mainId": "wall-003" },
            { "branchId": "window~DV-2m8x4p", "mainId": "window-001" },
        ])
    );
    assert!(provenance.get("renumbered").is_none());
    assert_valid(&project);

    apply_change(project.path(), outcome.undo().unwrap()).unwrap();
    let without_counters = |files: Vec<(String, String)>| -> Vec<(String, String)> {
        files
            .into_iter()
            .filter(|(path, _)| path != "id-counters.json")
            .collect()
    };
    assert_eq!(
        without_counters(project.files()),
        without_counters(before),
        "Rückgängig gives the folder back"
    );
    assert_eq!(
        read(&project, "id-counters.json")["counters"],
        json!({ "wall": 3, "window": 1 }),
        "but not the numbers"
    );
}

/// #460: into another branch than `main` the Branch IDs stay.
#[test]
fn taking_over_into_another_branch_keeps_the_branch_ids() {
    let project = side_copy("uebernehmen-nach-main", "target");

    let outcome = apply_change(
        project.path(),
        &take_over("uebernehmen-nach-main", "incoming", &["wall~DV-7f3k9q"]),
    )
    .unwrap();

    assert_eq!(
        outcome.new_entity_ids(),
        ["wall~DV-7f3k9q", "window~DV-2m8x4p"]
    );
    assert!(
        written(&outcome)
            .iter()
            .all(|path| !path.starts_with("provenance/")),
        "{:?}",
        written(&outcome)
    );
}

/// #460, Story 26: what arrived in `main` before is recognised by `branchId`, when the whole
/// branch comes later or the same wall is taken over again: it is not there twice.
#[test]
fn a_wall_taken_over_before_is_recognised_by_its_branch_id() {
    let project = side_copy("uebernehmen-nach-main", "target");
    let first = apply_change(
        project.path(),
        &take_over_into_main(
            "uebernehmen-nach-main",
            "incoming",
            &["wall~DV-7f3k9q"],
            &[("wall~DV-7f3k9q", 200), ("window~DV-2m8x4p", 100)],
        ),
    )
    .unwrap();
    assert_eq!(first.status(), ChangeStatus::Accepted);
    let after_first = project.files();

    let again = apply_change(
        project.path(),
        &take_over_into_main(
            "uebernehmen-nach-main",
            "incoming",
            &["wall~DV-7f3k9q"],
            &[("wall~DV-7f3k9q", 200), ("window~DV-2m8x4p", 100)],
        ),
    )
    .unwrap();

    assert_eq!(
        again.status(),
        ChangeStatus::Accepted,
        "{:?}",
        again.report()
    );
    assert!(
        again.new_entity_ids().is_empty(),
        "{:?}",
        again.new_entity_ids()
    );
    let walls = |files: Vec<(String, String)>| -> Vec<String> {
        files
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| path.starts_with("objects/wall"))
            .collect()
    };
    assert_eq!(walls(project.files()), walls(after_first), "no third wall");
    assert_valid(&project);
}

/// #453, Stories 27 and 42: a take-over makes no merge commit, so the common state of the
/// later merge of the whole branch lacks the wall. Changed in its branch after the take-over,
/// it is still one component: with its state at the take-over as common state, the change of
/// the branch comes in as a change of `wall-003`, without a question and without a new number.
#[test]
fn a_wall_changed_in_its_branch_after_the_take_over_comes_with_the_merge() {
    let project = taken_over_into_main();
    let branch = side_copy("uebernehmen-nach-main", "incoming");
    set_thickness(&branch, "objects/wall~DV-7f3k9q/object.json", 0.36);
    let target = load_project(project.path()).unwrap();
    let incoming = load_project(branch.path()).unwrap();
    let base = with_take_over_state(&target, &incoming);

    let mut session =
        MergeSession::start_into_main(base, target, incoming, merge_info()).expect("no abort");

    session.keep_all();
    let state = session.state();
    let walls: Vec<_> = state
        .step2()
        .iter()
        .filter(|item| item.entity_id().starts_with("wall-003"))
        .map(|item| (item.entity_id(), item.kind(), item.conflicts().len()))
        .collect();
    assert_eq!(
        walls,
        [("wall-003", MergeItemKind::Updated, 0)],
        "one component, changed by the branch, without a question"
    );
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-11-23T12:00:00Z", "p7q8", &BTreeMap::new())
        .unwrap();
    write_merge_outcome(project.path(), &outcome).unwrap();
    assert_eq!(
        read(&project, "objects/wall-003/object.json")["parameters"]["thickness"],
        0.36
    );
    assert!(!project.path().join("objects/wall~DV-7f3k9q").exists());
    assert_eq!(
        read(&project, "id-counters.json")["counters"],
        json!({ "wall": 3, "window": 1 }),
        "no new number"
    );
    assert_valid(&project);
}

/// #453, Story 27: `main` changed the wall it took over; the branch did not. The later merge
/// keeps the change of `main` as its own change of `wall-003`.
#[test]
fn a_wall_changed_in_main_after_the_take_over_keeps_the_change_in_the_merge() {
    let project = taken_over_into_main();
    set_thickness(&project, "objects/wall-003/object.json", 0.24);
    let target = load_project(project.path()).unwrap();
    let incoming = state("uebernehmen-nach-main", "incoming");
    let base = with_take_over_state(&target, &incoming);

    let mut session =
        MergeSession::start_into_main(base, target, incoming, merge_info()).expect("no abort");

    let state = session.state();
    assert!(
        merge_items(state.step1()).contains(&("wall-003", MergeItemKind::Updated)),
        "{:?}",
        merge_items(state.step1())
    );
    assert!(
        merge_items(state.step2())
            .iter()
            .all(|(id, _)| *id != "wall-003"),
        "{:?}",
        merge_items(state.step2())
    );
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-11-23T12:00:00Z", "p7q8", &BTreeMap::new())
        .unwrap();
    write_merge_outcome(project.path(), &outcome).unwrap();
    assert_eq!(
        read(&project, "objects/wall-003/object.json")["parameters"]["thickness"],
        0.24
    );
    assert_valid(&project);
}

/// #453: without the state at the take-over, a wall recognised by its `branchId` that both
/// sides have as new with different records is no reason to stop: each parameter they have
/// differently is a contradiction, answered „wie Ziel“ or „wie hereinkommend“.
#[test]
fn without_the_state_at_the_take_over_the_differences_are_contradictions() {
    let project = taken_over_into_main();
    let branch = side_copy("uebernehmen-nach-main", "incoming");
    set_thickness(&branch, "objects/wall~DV-7f3k9q/object.json", 0.36);

    let mut session = MergeSession::start_into_main(
        state("uebernehmen-nach-main", "base"),
        load_project(project.path()).unwrap(),
        load_project(branch.path()).unwrap(),
        merge_info(),
    )
    .expect("no abort");

    session.keep_all();
    let state = session.state();
    let wall = state
        .step2()
        .iter()
        .find(|item| item.entity_id() == "wall-003")
        .expect("one entry for the wall");
    let paths: Vec<&str> = wall
        .conflicts()
        .iter()
        .map(|conflict| conflict.path())
        .collect();
    assert_eq!(paths, ["parameters.thickness"]);
    let key = format!("{}|parameters.thickness", wall.key());
    session.answer(&key, MergeAnswer::Incoming).unwrap();
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-11-23T12:00:00Z", "p7q8", &BTreeMap::new())
        .unwrap();
    write_merge_outcome(project.path(), &outcome).unwrap();
    let wall = read(&project, "objects/wall-003/object.json");
    assert_eq!(wall["parameters"]["thickness"], 0.36);
    assert_eq!(wall["branchId"], "wall~DV-7f3k9q");
    assert_valid(&project);
}

/// #453: the wall taken over before and changed in its branch since is taken over again: it is
/// the same component, its record is replaced, nothing is refused.
#[test]
fn a_wall_changed_after_the_take_over_is_taken_over_again() {
    let project = taken_over_into_main();
    let branch = side_copy("uebernehmen-nach-main", "incoming");
    set_thickness(&branch, "objects/wall~DV-7f3k9q/object.json", 0.36);
    let ProjectChange::TakeOverFromBranch(mut change) = take_over_into_main(
        "uebernehmen-nach-main",
        "incoming",
        &["wall~DV-7f3k9q"],
        &[("wall~DV-7f3k9q", 200), ("window~DV-2m8x4p", 100)],
    ) else {
        unreachable!()
    };
    change.other = load_project(branch.path()).unwrap();

    let again = apply_change(project.path(), &ProjectChange::TakeOverFromBranch(change)).unwrap();

    assert_eq!(
        again.status(),
        ChangeStatus::Accepted,
        "{:?}",
        again.report()
    );
    assert!(again.new_entity_ids().is_empty());
    let wall = read(&project, "objects/wall-003/object.json");
    assert_eq!(wall["parameters"]["thickness"], 0.36);
    assert_eq!(wall["branchId"], "wall~DV-7f3k9q");
    assert_valid(&project);
}

/// Story 32: the join of the wall taken over to a wall the current branch deleted falls away.
#[test]
fn joins_to_walls_the_current_branch_lacks_fall_away() {
    let project = side_copy("wand-loeschen-mit-anschluss", "target");

    let outcome = apply_change(
        project.path(),
        &take_over("wand-loeschen-mit-anschluss", "incoming", &["wall-001"]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let wall = read(&project, "objects/wall-001/object.json");
    assert_eq!(wall["parameters"]["thickness"], 0.36);
    assert_eq!(wall["references"], json!({ "baseStorey": "storey-ground" }));
    assert!(!project.path().join("objects/wall-002").exists());
}

/// Story 31: the kernel checks the state after the take-over like after any change; a window
/// that does not touch the shorter wall of the current branch (ADR 0018) blocks it.
#[test]
fn a_validation_error_after_taking_over_blocks_it() {
    let project = side_copy("einzeln-passend-zusammen-nicht", "incoming");
    let before = project.files();

    let outcome = apply_change(
        project.path(),
        &take_over("einzeln-passend-zusammen-nicht", "target", &["window-001"]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .any(|error| error.project_entity_id() == Some("window-001")),
        "{:?}",
        outcome.report()
    );
    assert_eq!(project.files(), before);
}

/// „Aus Branch übernehmen“ of `entity_ids` from the side `other` of `case`, the common state
/// `base`, from `variante` into `main`.
fn take_over(case: &str, other: &str, entity_ids: &[&str]) -> ProjectChange {
    ProjectChange::TakeOverFromBranch(Box::new(TakeOver {
        other: state(case, other),
        common: state(case, "base"),
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        info: MergeInfo {
            target: "main".to_string(),
            source: "variante".to_string(),
            base_commit: "b".repeat(40),
            target_commit: "t".repeat(40),
            source_commit: "s".repeat(40),
        },
        time: "2026-11-19T10:12:00Z".to_string(),
        short_id: "k3f9".to_string(),
        creation_times: None,
    }))
}

/// Like [`take_over`], into `main`, with the creation times of the Branch IDs (#460).
fn take_over_into_main(
    case: &str,
    other: &str,
    entity_ids: &[&str],
    creation_times: &[(&str, i64)],
) -> ProjectChange {
    let ProjectChange::TakeOverFromBranch(mut change) = take_over(case, other, entity_ids) else {
        unreachable!()
    };
    change.creation_times = Some(
        creation_times
            .iter()
            .map(|(id, time)| (id.to_string(), *time))
            .collect(),
    );
    ProjectChange::TakeOverFromBranch(change)
}

/// The fields and their order are the file format.
#[test]
fn the_provenance_file_of_a_take_over_is_written_byte_for_byte_like_this() {
    let project = taken_over_into_main();

    let commit = |letter: &str| letter.repeat(40);
    let expected = r#"{
  "kind": "takeOver",
  "time": "2026-11-19T10:12:00Z",
  "target": "main",
  "source": "variante",
  "baseCommit": "<base>",
  "targetCommit": "<target>",
  "sourceCommit": "<source>",
  "entityIds": [
    "wall~DV-7f3k9q"
  ],
  "mainIds": [
    {
      "branchId": "wall~DV-7f3k9q",
      "mainId": "wall-003"
    },
    {
      "branchId": "window~DV-2m8x4p",
      "mainId": "window-001"
    }
  ]
}
"#
    .replace("<base>", &commit("b"))
    .replace("<target>", &commit("t"))
    .replace("<source>", &commit("s"));
    assert_eq!(
        text(&project, "provenance/merge/2026-11-19T10-12-00Z-k3f9.json"),
        expected
    );
}

/// The target of `uebernehmen-nach-main` with the wall `wall~DV-7f3k9q` and its window taken
/// over into `main` from `incoming` (source commit `s…`): `wall-003` and `window-001`.
fn taken_over_into_main() -> ProjectFixture {
    let project = side_copy("uebernehmen-nach-main", "target");
    let outcome = apply_change(
        project.path(),
        &take_over_into_main(
            "uebernehmen-nach-main",
            "incoming",
            &["wall~DV-7f3k9q"],
            &[("wall~DV-7f3k9q", 200), ("window~DV-2m8x4p", 100)],
        ),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    project
}

/// The common state of `uebernehmen-nach-main` with what the take-over brought, as its source
/// commit `s…` (the side `incoming`) had it.
fn with_take_over_state(target: &ProjectSnapshot, incoming: &ProjectSnapshot) -> ProjectSnapshot {
    base_with_take_overs(
        state("uebernehmen-nach-main", "base"),
        [target, incoming],
        |commit| {
            assert_eq!(commit, "s".repeat(40));
            Ok::<_, ()>(state("uebernehmen-nach-main", "incoming"))
        },
    )
    .unwrap()
}

/// The merge of the whole branch `variante` into `main` after the take-over.
fn merge_info() -> MergeInfo {
    MergeInfo {
        target: "main".to_string(),
        source: "variante".to_string(),
        base_commit: "b".repeat(40),
        target_commit: "m".repeat(40),
        source_commit: "v".repeat(40),
    }
}

fn set_thickness(project: &ProjectFixture, path: &str, thickness: f64) {
    let mut wall = read(project, path);
    wall["parameters"]["thickness"] = json!(thickness);
    project.write(path, serde_json::to_string_pretty(&wall).unwrap());
}

fn merge_items(items: &[project_kernel::MergeItem]) -> Vec<(&str, MergeItemKind)> {
    items
        .iter()
        .map(|item| (item.entity_id(), item.kind()))
        .collect()
}

fn window(id: &str, host: &str, center: f64) -> Value {
    json!({
        "id": id, "recordSchemaVersion": 1, "type": "window", "role": "subblock",
        "name": "Fenster", "layerRef": "layer-001",
        "references": { "hostRef": host },
        "placement": { "coordinateFrame": "host" },
        "parameters": {
            "opening": { "centerDistanceAlongHost": center, "width": 1.0, "height": 1.2 },
            "sillHeight": 0.9
        }
    })
}

fn assert_valid(project: &ProjectFixture) {
    let report = validate_project(&load_project(project.path()).unwrap());
    assert!(report.is_success(), "{report:?}");
}

fn written(outcome: &project_kernel::ChangeOutcome) -> Vec<String> {
    let mut paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| path_text(record.path()))
        .collect();
    paths.sort();
    paths
}

fn state(case: &str, side: &str) -> ProjectSnapshot {
    load_project(case_path(case).join(side)).expect("fixture should load")
}

fn text(project: &ProjectFixture, path: &str) -> String {
    fs::read_to_string(project.path().join(path)).unwrap()
}

fn read(project: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&text(project, path)).unwrap()
}

fn fixture_text(case: &str, side: &str, path: &str) -> String {
    fs::read_to_string(case_path(case).join(side).join(path)).unwrap()
}

fn case_path(case: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/merge")
        .join(case)
}

/// A temporary project folder with the files of `side` of `case`.
fn side_copy(case: &str, side: &str) -> ProjectFixture {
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
    let root = case_path(case).join(side);
    copy(&fixture, &root, &root);
    fixture
}

fn path_text(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
