//! The switch to the Main ID when a branch is merged into `main` (#458, ADR 0019) at Seam A:
//! three project states from `fixtures/merge/<case>/`. Until the finish the merge shows the
//! Branch IDs; finishing into `main` gives each entity of the result with a Branch ID the next
//! Main ID, hosts and entities without host first, then the subblocks, each group by its
//! creation time (which the orchestrator gives), and rewrites its folder or entry, `id` and
//! every reference field; the old ID stays as `branchId` and in `mainIds` of the Provenance
//! file. A merge into another branch keeps the Branch IDs; the same Branch ID new on both
//! sides with different records stops the merge.

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use project_fixture::ProjectFixture;
use project_kernel::{
    MergeError, MergeInfo, MergeOutcome, MergeSession, ProjectSnapshot, ValidationSeverity,
    current_id, load_project, read_merge_logs, resolve_old_id, validate_project,
    write_merge_outcome,
};
use serde_json::{Value, json};

#[test]
fn a_wall_with_window_comment_and_layer_of_a_branch_gets_main_ids_when_it_arrives_in_main() {
    let mut session = start("branch-ids-nach-main", "main");
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    let shown: Vec<&str> = state.step2().iter().map(|item| item.entity_id()).collect();
    assert_eq!(
        shown,
        [
            "wall~DV-7f3k9q",
            "window~DV-2m8x4p",
            "layer~DV-9n5w2z",
            "comment~DV-q4r8st"
        ],
        "the merge shows the Branch IDs until the finish"
    );
    let mut records = session.records_with_branch_ids().unwrap();
    records.sort();
    assert_eq!(
        records
            .iter()
            .map(|(id, path)| (id.as_str(), path_text(path)))
            .collect::<Vec<_>>(),
        [
            (
                "comment~DV-q4r8st",
                "comments/comment~DV-q4r8st.json".to_string()
            ),
            ("layer~DV-9n5w2z", "cad/layers.json".to_string()),
            (
                "wall~DV-7f3k9q",
                "objects/wall~DV-7f3k9q/object.json".to_string()
            ),
            (
                "window~DV-2m8x4p",
                "objects/wall~DV-7f3k9q/window~DV-2m8x4p.json".to_string()
            ),
        ]
    );

    // The window was drawn before the wall's comment, but a subblock comes after the hosts.
    let outcome = session
        .finish_into_main(
            "2026-11-23T10:00:00Z",
            "k3f9",
            &times(&[
                ("layer~DV-9n5w2z", 100),
                ("wall~DV-7f3k9q", 200),
                ("window~DV-2m8x4p", 300),
                ("comment~DV-q4r8st", 400),
            ]),
        )
        .unwrap();

    let written = written(&outcome);
    assert_eq!(
        written
            .iter()
            .map(|(path, json)| (path.as_str(), json.is_some()))
            .collect::<Vec<_>>(),
        [
            ("cad/layers.json", true),
            ("comments/comment-001.json", true),
            ("id-counters.json", true),
            ("objects/wall-001/object.json", true),
            ("objects/wall-003/object.json", true),
            ("objects/wall-003/window-001.json", true),
            ("provenance/merge/2026-11-23T10-00-00Z-k3f9.json", true),
        ],
        "the target has none of the old paths, so nothing is deleted"
    );
    let json = |path: &str| {
        written
            .iter()
            .find(|(written, _)| written == path)
            .and_then(|(_, json)| json.clone())
            .unwrap_or_else(|| panic!("{path} is written"))
    };
    let wall = json("objects/wall-003/object.json");
    assert_eq!(
        wall.as_object().unwrap().keys().take(2).collect::<Vec<_>>(),
        ["id", "branchId"],
        "branchId comes directly after id"
    );
    assert_eq!(wall["id"], "wall-003", "after wall-002 of main");
    assert_eq!(wall["branchId"], "wall~DV-7f3k9q");
    assert_eq!(wall["layerRef"], "layer-002");
    assert_eq!(
        wall["references"]["connections"],
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(
        json("objects/wall-001/object.json")["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
    let window = json("objects/wall-003/window-001.json");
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
    let comment = json("comments/comment-001.json");
    assert_eq!(
        (&comment["id"], &comment["branchId"]),
        (&json!("comment-001"), &json!("comment~DV-q4r8st"))
    );
    assert_eq!(comment["references"]["objectRefs"], json!(["wall-003"]));
    assert_eq!(
        comment["entries"]["20261119T102000Z-i001"]["text"], "Ist #wall~DV-7f3k9q hoch genug?",
        "texts are never rewritten"
    );
    assert_eq!(
        json("cad/layers.json")["entries"][1],
        json!({ "id": "layer-002", "branchId": "layer~DV-9n5w2z", "name": "Wand Variante", "visible": true })
    );
    assert_eq!(
        json("id-counters.json")["counters"],
        json!({ "comment": 1, "layer": 2, "wall": 3, "window": 1 })
    );
    assert_eq!(
        json("provenance/merge/2026-11-23T10-00-00Z-k3f9.json")["mainIds"],
        json!([
            { "branchId": "layer~DV-9n5w2z", "mainId": "layer-002" },
            { "branchId": "wall~DV-7f3k9q", "mainId": "wall-003" },
            { "branchId": "comment~DV-q4r8st", "mainId": "comment-001" },
            { "branchId": "window~DV-2m8x4p", "mainId": "window-001" },
        ])
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge dachvariante in main\n\n\
         - layer~DV-9n5w2z heißt jetzt layer-002\n\
         - wall~DV-7f3k9q heißt jetzt wall-003\n\
         - comment~DV-q4r8st heißt jetzt comment-001\n\
         - window~DV-2m8x4p heißt jetzt window-001\n"
    );

    let project = side_copy("branch-ids-nach-main", "target");
    write_merge_outcome(project.path(), &outcome).unwrap();
    let merged = load_project(project.path()).unwrap();
    let report = validate_project(&merged.with_id_scheme(project_kernel::IdScheme::Main));
    assert!(report.is_success(), "{report:?}");
}

#[test]
fn two_new_walls_get_their_main_ids_in_the_order_they_were_created() {
    let incoming = side_copy("branch-ids-nach-main", "incoming");
    let north = fs::read_to_string(
        case("branch-ids-nach-main").join("incoming/objects/wall~DV-7f3k9q/object.json"),
    )
    .unwrap()
    .replace("wall~DV-7f3k9q", "wall~DV-b3c4d5");
    let mut north: Value = serde_json::from_str(&north).unwrap();
    north["placement"]["axis"] = json!([[0.0, 12.0, 0.0], [6.0, 12.0, 0.0]]);
    north["references"]
        .as_object_mut()
        .unwrap()
        .remove("connections");
    incoming.write(
        "objects/wall~DV-b3c4d5/object.json",
        serde_json::to_string_pretty(&north).unwrap(),
    );
    let mut session = start_with(
        "branch-ids-nach-main",
        load_project(incoming.path()).unwrap(),
        "main",
    );
    session.keep_all();
    session.take_all_without_conflict();

    // wall~DV-b3c4d5 was drawn first, though its Branch ID comes later.
    let outcome = session
        .finish_into_main(
            "2026-11-23T10:00:00Z",
            "k3f9",
            &times(&[("wall~DV-b3c4d5", 100), ("wall~DV-7f3k9q", 200)]),
        )
        .unwrap();

    let walls: Vec<(String, Value)> = written(&outcome)
        .into_iter()
        .filter(|(path, _)| path.ends_with("/object.json") && !path.contains("wall-001"))
        .map(|(path, json)| (path, json.unwrap()["branchId"].clone()))
        .collect();
    assert_eq!(
        walls,
        [
            (
                "objects/wall-003/object.json".to_string(),
                json!("wall~DV-b3c4d5")
            ),
            (
                "objects/wall-004/object.json".to_string(),
                json!("wall~DV-7f3k9q")
            ),
        ]
    );
    // Without times the Branch IDs decide.
    let outcome = session
        .finish_into_main("2026-11-23T10:00:00Z", "k3f9", &BTreeMap::new())
        .unwrap();
    assert!(
        outcome.commit_message().contains(
            "- wall~DV-7f3k9q heißt jetzt wall-003\n- wall~DV-b3c4d5 heißt jetzt wall-004\n"
        ),
        "{}",
        outcome.commit_message()
    );
}

#[test]
fn a_merge_into_another_branch_keeps_the_branch_ids() {
    let mut session = start("branch-ids-nach-main", "dachvariante-2");
    session.keep_all();
    session.take_all_without_conflict();

    let outcome = session.finish("2026-11-23T10:00:00Z", "k3f9").unwrap();

    let paths: Vec<String> = written(&outcome)
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    assert_eq!(
        paths,
        [
            "cad/layers.json",
            "comments/comment~DV-q4r8st.json",
            "objects/wall-001/object.json",
            "objects/wall~DV-7f3k9q/object.json",
            "objects/wall~DV-7f3k9q/window~DV-2m8x4p.json",
            "provenance/merge/2026-11-23T10-00-00Z-k3f9.json",
        ],
        "no Main ID, so id-counters.json stays"
    );
    let provenance = written(&outcome)
        .into_iter()
        .find(|(path, _)| path.starts_with("provenance/"))
        .and_then(|(_, json)| json)
        .unwrap();
    assert_eq!(provenance["mainIds"], json!([]));
    assert!(provenance.get("renumbered").is_none());
    assert_eq!(
        outcome.commit_message(),
        "Merge dachvariante in dachvariante-2\n"
    );
}

#[test]
fn the_same_branch_id_new_on_both_sides_with_another_record_stops_the_merge() {
    let target = side_copy("branch-ids-nach-main", "target");
    let wall = fs::read_to_string(
        case("branch-ids-nach-main").join("incoming/objects/wall~DV-7f3k9q/object.json"),
    )
    .unwrap()
    .replace("Aussenwand Ost", "Andere Wand");
    target.write("objects/wall~DV-7f3k9q/object.json", wall);
    let load = |side: &str| load_project(case("branch-ids-nach-main").join(side)).unwrap();

    let error = MergeSession::start(
        load("base"),
        load_project(target.path()).unwrap(),
        load("incoming"),
        info("main"),
    )
    .unwrap_err();

    assert_eq!(
        error,
        MergeError::SameNewId {
            entity_id: "wall~DV-7f3k9q".to_string()
        }
    );
    assert_eq!(
        error.to_string(),
        "Der Merge bricht ab: wall~DV-7f3k9q ist auf beiden Seiten neu angelegt, aber nicht \
         dasselbe Objekt."
    );

    // The same layer entry with another name stops it too.
    let target = side_copy("branch-ids-nach-main", "target");
    target.write(
        "cad/layers.json",
        fs::read_to_string(case("branch-ids-nach-main").join("incoming/cad/layers.json"))
            .unwrap()
            .replace("Wand Variante", "Andere Variante"),
    );
    let error = MergeSession::start(
        load("base"),
        load_project(target.path()).unwrap(),
        load("incoming"),
        info("main"),
    )
    .unwrap_err();
    assert_eq!(
        error,
        MergeError::SameNewId {
            entity_id: "layer~DV-9n5w2z".to_string()
        }
    );
}

#[test]
fn a_branch_id_resolves_to_its_main_id_and_an_old_renumbering_as_before() {
    let mut session = start("branch-ids-nach-main", "main");
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-11-23T10:00:00Z", "k3f9", &BTreeMap::new())
        .unwrap();
    let project = side_copy("branch-ids-nach-main", "target");
    write_merge_outcome(project.path(), &outcome).unwrap();
    // A file from M8 with a renumbering and no `mainIds`.
    project.write(
        "provenance/merge/2026-11-19T10-12-00Z-alt1.json",
        r#"{
  "time": "2026-11-19T10:12:00Z",
  "target": "main",
  "source": "variante",
  "baseCommit": "bbbbbbb",
  "targetCommit": "ttttttt",
  "sourceCommit": "sssssss",
  "renumbered": [{ "from": "wall-002", "to": "wall-005", "branch": "variante" }],
  "answers": { "step1": [], "step2": [], "fixes": [] }
}
"#,
    );

    let snapshot = load_project(project.path()).unwrap();
    let logs = read_merge_logs(&snapshot);

    assert_eq!(logs.len(), 2, "both files are valid entries");
    assert_eq!(current_id(&logs, "wall~DV-7f3k9q"), "wall-003");
    assert_eq!(current_id(&logs, "window~DV-2m8x4p"), "window-001");
    assert_eq!(current_id(&logs, "wall-001"), "wall-001");
    assert_eq!(current_id(&logs, "wall~DV-zzzzzz"), "wall~DV-zzzzzz");
    assert_eq!(resolve_old_id(&logs, "wall-002", "variante"), "wall-005");
    assert_eq!(resolve_old_id(&logs, "wall-002", "main"), "wall-002");
    let report = validate_project(&snapshot);
    assert!(report.is_success(), "{report:?}");
    assert_eq!(
        report.diagnostics_of(ValidationSeverity::Warning).count(),
        0,
        "{report:?}"
    );
}

fn times(pairs: &[(&str, i64)]) -> BTreeMap<String, i64> {
    pairs
        .iter()
        .map(|(id, time)| (id.to_string(), *time))
        .collect()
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

/// The merge of `dachvariante` into `target` with the states of the case `name`.
fn start(name: &str, target: &str) -> MergeSession {
    try_start(name, target).expect("the merge starts")
}

fn try_start(name: &str, target: &str) -> Result<MergeSession, MergeError> {
    let load = |side: &str| load_project(case(name).join(side)).expect("fixture should load");
    MergeSession::start(load("base"), load("target"), load("incoming"), info(target))
}

/// The merge of `incoming` into `target` with the common state and target of the case `name`.
fn start_with(name: &str, incoming: ProjectSnapshot, target: &str) -> MergeSession {
    let load = |side: &str| load_project(case(name).join(side)).expect("fixture should load");
    MergeSession::start(load("base"), load("target"), incoming, info(target)).unwrap()
}

fn info(target: &str) -> MergeInfo {
    MergeInfo {
        target: target.to_string(),
        source: "dachvariante".to_string(),
        base_commit: "b".repeat(40),
        target_commit: "t".repeat(40),
        source_commit: "s".repeat(40),
    }
}

fn case(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/merge")
        .join(name)
}

/// A temporary project folder with the files of `side` of the case `name`.
fn side_copy(name: &str, side: &str) -> ProjectFixture {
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
    let root = case(name).join(side);
    copy(&fixture, &root, &root);
    fixture
}

fn path_text(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
