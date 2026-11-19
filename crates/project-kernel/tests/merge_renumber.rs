//! The same new ID in both branches (#367, ADR 0016) at Seam A: the incoming component is
//! renumbered without a question when the merge starts, with every reference to it, its
//! folder under `objects/` and the counters; the Provenance file of the merge keeps the
//! renumbering with its branch, and the kernel maps an old ID with the branch or commit it
//! was written on to today's ID.

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;

use std::fs;
use std::path::{Path, PathBuf};

use project_fixture::ProjectFixture;
use project_kernel::{
    MergeAnswer, MergeInfo, MergeItemStatus, MergeResultOperation, MergeSession,
    ValidationSeverity, load_project, read_merge_logs, resolve_old_id, validate_project,
    write_merge_outcome,
};
use serde_json::{Value, json};

#[test]
fn the_incoming_wall_with_the_same_new_id_gets_the_next_number_with_its_window_and_join() {
    let mut session = start();

    assert_eq!(
        session
            .renumbered()
            .iter()
            .map(|renumbering| (renumbering.from(), renumbering.to(), renumbering.branch()))
            .collect::<Vec<_>>(),
        [("wall-003", "wall-004", "variante")],
        "the counters and IDs of both branches end at wall-003"
    );
    let state = session.state();
    assert_eq!(
        state
            .step1()
            .iter()
            .map(|item| (item.key(), item.renamed_from()))
            .collect::<Vec<_>>(),
        [("new:wall-003", None)],
        "the target keeps its wall-003"
    );
    assert_eq!(
        state
            .step2()
            .iter()
            .map(|item| (item.key(), item.renamed_from(), item.host_id()))
            .collect::<Vec<_>>(),
        [
            ("new:wall-004", Some("wall-003"), None),
            ("new:window-001", None, Some("wall-004")),
        ],
        "the join of wall-002 to the new wall is no row of its own"
    );
    assert!(state.step2()[0].conflicts().is_empty(), "no contradiction");

    session.keep_all();
    session.answer("new:wall-004", MergeAnswer::Take).unwrap();
    session.take_all_without_conflict();
    let state = session.state();
    assert_eq!(
        state.step2()[1].status(),
        &MergeItemStatus::Decided(MergeAnswer::Take)
    );
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result
            .entries()
            .iter()
            .map(|entry| (entry.entity_id(), entry.operation()))
            .collect::<Vec<_>>(),
        [
            ("wall-002", MergeResultOperation::Updated),
            ("wall-003", MergeResultOperation::Created),
            ("wall-004", MergeResultOperation::Created),
            ("window-001", MergeResultOperation::Created),
        ]
    );
    assert!(result.report().is_success(), "{:?}", result.report());

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    let written: Vec<(String, Option<Value>)> = outcome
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
        .collect();
    let paths: Vec<&str> = written.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "id-counters.json",
            "objects/wall-002/object.json",
            "objects/wall-004/object.json",
            "objects/wall-004/window-001.json",
            "provenance/merge/2026-11-19T10-12-00Z-k3f9.json",
        ],
        "the wall-003 of the target stays as it is"
    );
    let json = |path: &str| {
        written
            .iter()
            .find(|(written, _)| written == path)
            .and_then(|(_, json)| json.clone())
            .unwrap()
    };
    assert_eq!(
        json("id-counters.json")["counters"],
        json!({ "wall": 4, "window": 1 })
    );
    assert_eq!(
        json("objects/wall-002/object.json")["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-004", "end": "start" }] })
    );
    let wall = json("objects/wall-004/object.json");
    assert_eq!(wall["id"], "wall-004");
    assert_eq!(wall["name"], "Aussenwand Nord");
    assert_eq!(
        wall["references"]["connections"],
        json!({ "start": [{ "wallRef": "wall-002", "end": "end" }] })
    );
    let window = json("objects/wall-004/window-001.json");
    assert_eq!(window["id"], "window-001");
    assert_eq!(window["references"]["hostRef"], "wall-004");
    assert_eq!(
        json("provenance/merge/2026-11-19T10-12-00Z-k3f9.json")["renumbered"],
        json!([{ "from": "wall-003", "to": "wall-004", "branch": "variante" }])
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- wall-003 aus variante heißt jetzt wall-004\n"
    );
}

#[test]
fn a_renumbered_id_is_none_of_the_ids_of_the_three_states_even_with_free_ids_of_the_prefix() {
    // IDs like generic-box-001 are valid for the prefix `generic` (#356), though the
    // counters do not count them; both branches created another generic-box-002 and a
    // generic-003, the target one at counter 3.
    let box_of = |id: &str, size: f64| {
        json!({
            "id": id, "recordSchemaVersion": 1, "type": "genericObject", "role": "block",
            "name": "Box", "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": { "coordinateFrame": "project" },
            "parameters": { "kind": "primitive", "primitiveType": "box", "size": [size, 1.0, 1.0] }
        })
        .to_string()
    };
    let [base, target, incoming] = ["base", "target", "incoming"].map(side_copy);
    for side in [&base, &target, &incoming] {
        side.write(
            "objects/generic-box-001/object.json",
            box_of("generic-box-001", 1.0),
        );
    }
    for (side, size) in [(&target, 2.0), (&incoming, 3.0)] {
        side.write(
            "objects/generic-box-002/object.json",
            box_of("generic-box-002", size),
        );
        side.write(
            "objects/generic-003/object.json",
            box_of("generic-003", size),
        );
    }
    target.write(
        "id-counters.json",
        "{\n  \"recordSchemaVersion\": 1,\n  \"type\": \"idCounters\",\n  \"counters\": { \"generic\": 3, \"wall\": 3 }\n}\n",
    );
    let load = |side: &ProjectFixture| load_project(side.path()).unwrap();
    let session = MergeSession::start(
        load(&base),
        load(&target),
        load(&incoming),
        MergeInfo {
            target: "main".to_string(),
            source: "variante".to_string(),
            base_commit: "b".repeat(40),
            target_commit: "t".repeat(40),
            source_commit: "s".repeat(40),
        },
    );

    let renumbered: Vec<(&str, &str)> = session
        .renumbered()
        .iter()
        .map(|renumbering| (renumbering.from(), renumbering.to()))
        .collect();
    assert_eq!(
        renumbered,
        [
            ("generic-003", "generic-004"),
            ("generic-box-002", "generic-005"),
            ("wall-003", "wall-004"),
        ]
    );
    let existing: Vec<String> = [&base, &target, &incoming]
        .into_iter()
        .flat_map(|side| {
            load(side)
                .objects()
                .iter()
                .map(|object| object.id().to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    for (_, to) in renumbered {
        assert!(
            !existing.iter().any(|id| id == to),
            "{to} is an ID of a state"
        );
    }
}

/// Story 52: „Alle ohne Widerspruch übernehmen“ takes the rest at once, also a window whose new
/// wall comes in by the same answer.
#[test]
fn taking_all_without_a_contradiction_takes_a_new_wall_and_its_window_at_once() {
    let mut session = start();
    session.keep_all();

    session.take_all_without_conflict();

    let state = session.state();
    assert_eq!(
        state
            .step2()
            .iter()
            .map(|item| (item.key(), item.status().clone()))
            .collect::<Vec<_>>(),
        [
            ("new:wall-004", MergeItemStatus::Decided(MergeAnswer::Take)),
            (
                "new:window-001",
                MergeItemStatus::Decided(MergeAnswer::Take)
            ),
        ]
    );
    assert!(state.result().is_some());
}

#[test]
fn an_old_id_with_its_branch_or_commit_maps_to_the_id_of_today() {
    let mut session = start();
    session.keep_all();
    session.answer("new:wall-004", MergeAnswer::Take).unwrap();
    session.take_all_without_conflict();
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    let project = side_copy("target");
    write_merge_outcome(project.path(), &outcome).unwrap();

    let snapshot = load_project(project.path()).unwrap();
    let logs = read_merge_logs(&snapshot);
    assert_eq!(
        logs.iter()
            .map(|log| (path_text(log.record_path()), log.source(), log.target()))
            .collect::<Vec<_>>(),
        [(
            "provenance/merge/2026-11-19T10-12-00Z-k3f9.json".to_string(),
            "variante",
            "main"
        )]
    );
    // „#wall-003“ in an issue written on `variante` meant the wall that is wall-004 today.
    assert_eq!(resolve_old_id(&logs, "wall-003", "variante"), "wall-004");
    assert_eq!(
        resolve_old_id(&logs, "wall-003", &"s".repeat(40)),
        "wall-004"
    );
    // On `main` it was and is the wall of the target.
    assert_eq!(resolve_old_id(&logs, "wall-003", "main"), "wall-003");
    assert_eq!(resolve_old_id(&logs, "wall-001", "variante"), "wall-001");
    assert!(
        validate_project(&snapshot).is_success(),
        "{:?}",
        validate_project(&snapshot)
    );
}

#[test]
fn an_invalid_merge_provenance_file_is_a_warning_at_the_log() {
    let project = side_copy("target");
    project.write(
        "provenance/merge/2026-11-19T10-12-00Z-kaputt.json",
        "{ nicht json",
    );
    project.write(
        "provenance/merge/2026-11-20T08-00-00Z-leer.json",
        "{\n  \"time\": \"2026-11-20T08:00:00Z\"\n}\n",
    );

    let snapshot = load_project(project.path()).unwrap();
    assert!(read_merge_logs(&snapshot).is_empty());
    let report = validate_project(&snapshot);
    assert_eq!(
        report.diagnostics_of(ValidationSeverity::Error).count(),
        0,
        "{report:?}"
    );
    let warnings: Vec<String> = report
        .diagnostics_of(ValidationSeverity::Warning)
        .map(|warning| path_text(warning.path().expect("the warning names the file")))
        .collect();
    assert_eq!(
        warnings,
        [
            "provenance/merge/2026-11-19T10-12-00Z-kaputt.json",
            "provenance/merge/2026-11-20T08-00-00Z-leer.json",
        ]
    );
}

/// The merge of `variante` into `main` in which both branches created a `wall-003`; the one
/// of `variante` has a window and a join to `wall-002`.
fn start() -> MergeSession {
    let load = |side: &str| load_project(case().join(side)).expect("fixture should load");
    MergeSession::start(
        load("base"),
        load("target"),
        load("incoming"),
        MergeInfo {
            target: "main".to_string(),
            source: "variante".to_string(),
            base_commit: "b".repeat(40),
            target_commit: "t".repeat(40),
            source_commit: "s".repeat(40),
        },
    )
}

fn case() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/merge/gleiche-neue-id")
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
