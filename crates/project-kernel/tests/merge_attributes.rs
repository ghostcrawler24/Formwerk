//! The merge of everything in the project beside the 3D Objects (#370, ADR 0016) at Seam A:
//! three project states from `fixtures/merge/<case>/`. CAD Attributes go per entry and field
//! in the same two steps as a component, a pen of a Pen Set per number as an entry of its
//! own; a new entry both branches gave the same ID gets a new ID in the incoming branch; the
//! Project Settings go per field; the files under `provenance/` are united; any other file
//! goes per file, a file both branches changed being a contradiction „wie Ziel / wie
//! hereinkommend“.

use std::fs;
use std::path::{Path, PathBuf};

use project_kernel::{
    CadAttributeKind, MergeAnswer, MergeInfo, MergeItem, MergeItemStatus, MergePart,
    MergeResultOperation, MergeSession, ParameterState, load_other_files, load_project,
    write_merge_outcome,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

#[test]
fn a_pen_both_branches_changed_is_a_contradiction_at_this_pen() {
    let mut session = start("gleicher-stift");

    let state = session.state();
    assert_eq!(
        rows(state.step1()),
        [(
            "chg:pen-set-001/pen-3".to_string(),
            vec![("width".to_string(), set(0.25), set(0.35))]
        )]
    );

    session.keep_all();
    session.take_all_without_conflict();
    let state = session.state();
    assert_eq!(
        rows(state.step2()),
        [
            (
                "chg:pen-set-001/pen-2".to_string(),
                vec![("color".to_string(), text("#000000"), text("#ff0000"))]
            ),
            (
                "chg:pen-set-001/pen-3".to_string(),
                vec![("width".to_string(), set(0.25), set(0.5))]
            ),
        ]
    );
    assert_eq!(
        conflicts(&state.step2()[1]),
        [("width".to_string(), set(0.25), set(0.35), set(0.5))]
    );
    assert_eq!(state.step2()[1].status(), &MergeItemStatus::Open);

    session
        .answer("chg:pen-set-001/pen-3|width", MergeAnswer::Incoming)
        .unwrap();
    let state = session.state();
    let result = state.result().expect("the contradiction is answered");
    assert_eq!(
        result_entries(result.entries()),
        [
            (
                "pen-set-001/pen-2".to_string(),
                MergeResultOperation::Updated
            ),
            (
                "pen-set-001/pen-3".to_string(),
                MergeResultOperation::Updated
            ),
        ]
    );

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    let written = written(&outcome);
    assert_eq!(
        written[0],
        (
            "cad/pen-sets.json".to_string(),
            Some(fixture_text("gleicher-stift/incoming/cad/pen-sets.json"))
        )
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- pen-set-001/pen-3 width: wie variante\n"
    );
}

#[test]
fn a_new_pen_set_is_one_entry_with_its_pens() {
    let incoming = ProjectFixture::empty_folder("variante");
    copy(&case("gleicher-stift/base"), incoming.path());
    let pen_sets = fixture_text("gleicher-stift/base/cad/pen-sets.json");
    let mut json: serde_json::Value = serde_json::from_str(&pen_sets).unwrap();
    let mut plan = json["entries"][0].clone();
    plan["id"] = json!("pen-set-002");
    plan["name"] = json!("Plan");
    json["entries"].as_array_mut().unwrap().push(plan);
    incoming.write(
        "cad/pen-sets.json",
        serde_json::to_string_pretty(&json).unwrap(),
    );
    let side = |name: &str| load_project(case("gleicher-stift").join(name)).unwrap();
    let mut session = MergeSession::start(
        side("base"),
        side("base"),
        load_project(incoming.path()).unwrap(),
        info(),
    );
    session.keep_all();

    let state = session.state();
    assert_eq!(keys(state.step2()), ["new:pen-set-002"]);
    assert_eq!(
        session.part("pen-set-002/pen-3"),
        Some(MergePart::CadAttribute {
            kind: CadAttributeKind::PenSet,
            name: "Plan".to_string(),
            pen: Some(3),
        })
    );

    session.take_all_without_conflict();
    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result_entries(result.entries()),
        [("pen-set-002".to_string(), MergeResultOperation::Created)]
    );
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    let written: serde_json::Value =
        serde_json::from_str(written(&outcome)[0].1.as_deref().unwrap()).unwrap();
    assert_eq!(written, json, "the new set with its 255 pens");
}

#[test]
fn a_new_layer_on_each_side_with_the_same_id_is_renumbered_in_the_incoming_branch() {
    let mut session = start("neuer-layer-auf-jeder-seite");
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    assert_eq!(
        keys(state.step1()),
        ["new:layer-002"],
        "the target's layer keeps its ID"
    );
    assert_eq!(keys(state.step2()), ["new:wall-002", "new:layer-003"]);
    assert_eq!(
        session.part("layer-003"),
        Some(MergePart::CadAttribute {
            kind: CadAttributeKind::Layer,
            name: "Innenwand".to_string(),
            pen: None,
        })
    );
    let result = state.result().expect("both steps are done");
    assert!(result.report().is_success());

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    let written = written(&outcome);
    let text_of = |path: &str| {
        written
            .iter()
            .find(|(written, _)| written == path)
            .and_then(|(_, text)| text.clone())
            .unwrap_or_else(|| panic!("{path} is written"))
    };
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text_of("cad/layers.json")).unwrap()["entries"],
        json!([
            { "id": "layer-001", "name": "Wand", "visible": true },
            { "id": "layer-002", "name": "Fassade", "visible": true },
            { "id": "layer-003", "name": "Innenwand", "visible": true },
        ])
    );
    let wall: serde_json::Value =
        serde_json::from_str(&text_of("objects/wall-002/object.json")).unwrap();
    assert_eq!(wall["layerRef"], "layer-003", "the reference follows");
    let counters: serde_json::Value = serde_json::from_str(&text_of("id-counters.json")).unwrap();
    assert_eq!(counters["counters"], json!({ "layer": 3, "wall": 2 }));
    let provenance: serde_json::Value =
        serde_json::from_str(&text_of("provenance/merge/2026-11-19T10-12-00Z-k3f9.json")).unwrap();
    assert_eq!(
        provenance["renumbered"],
        json!([{ "from": "layer-002", "to": "layer-003", "branch": "variante" }])
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- layer-002 aus variante heißt jetzt layer-003\n"
    );
}

#[test]
fn settings_go_per_field_provenance_is_united_and_other_files_go_per_file() {
    let folder = ProjectFixture::empty_folder("main");
    copy(&case("einstellungen-und-dateien/target"), folder.path());
    let side = |name: &str| case("einstellungen-und-dateien").join(name);
    let mut session = MergeSession::start(
        load_project(side("base")).unwrap(),
        load_project(folder.path()).unwrap(),
        load_project(side("incoming")).unwrap(),
        info(),
    )
    .with_other_files([
        load_other_files(side("base")).unwrap(),
        load_other_files(folder.path()).unwrap(),
        load_other_files(side("incoming")).unwrap(),
    ]);

    let state = session.state();
    assert_eq!(
        rows(state.step1()),
        [
            (
                "chg:project.json".to_string(),
                vec![("settings.minimumSlope".to_string(), set(1.5), set(2.0))]
            ),
            // A whole file lists no parameter; the new Provenance file is no entry.
            ("chg:notizen.txt".to_string(), Vec::new()),
        ]
    );
    assert_eq!(
        session.part("project.json"),
        Some(MergePart::ProjectSettings)
    );
    assert_eq!(session.part("notizen.txt"), Some(MergePart::File));

    session.keep_all();
    session.take_all_without_conflict();
    let state = session.state();
    assert_eq!(
        keys(state.step2()),
        ["chg:project.json", "chg:notizen.txt", "chg:skizze.txt"]
    );
    assert_eq!(
        conflicts(&state.step2()[0]),
        [(
            "settings.minimumSlope".to_string(),
            set(1.5),
            set(2.0),
            set(2.5)
        )]
    );
    // Both branches changed the file: a contradiction of the whole file.
    assert_eq!(
        conflicts(&state.step2()[1]),
        [(
            String::new(),
            text("Erdgeschoss\n"),
            text("Erdgeschoss mit Keller\n"),
            text("Erdgeschoss ohne Keller\n")
        )]
    );
    // Only the incoming branch changed it: taken without a question.
    assert_eq!(
        state.step2()[2].status(),
        &MergeItemStatus::Decided(MergeAnswer::Take)
    );

    session
        .answer(
            "chg:project.json|settings.minimumSlope",
            MergeAnswer::Target,
        )
        .unwrap();
    session
        .answer("chg:notizen.txt|", MergeAnswer::Incoming)
        .unwrap();
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- project.json settings.minimumSlope: wie main\n\
         - notizen.txt: wie variante\n"
    );
    write_merge_outcome(folder.path(), &outcome).unwrap();

    let files: Vec<(String, String)> = folder.files();
    let file = |path: &str| {
        files
            .iter()
            .find(|(file, _)| file == path)
            .map(|(_, text)| text.clone())
    };
    let project: serde_json::Value = serde_json::from_str(&file("project.json").unwrap()).unwrap();
    assert_eq!(
        project["name"], "Musterhaus",
        "the field without a contradiction comes along"
    );
    assert_eq!(project["settings"]["minimumSlope"], 2.0);
    assert_eq!(file("notizen.txt").unwrap(), "Erdgeschoss ohne Keller\n");
    assert_eq!(file("skizze.txt").unwrap(), "Skizze mit Massen\n");
    assert_eq!(
        file("provenance/ai/20261118-090000-a1b2c3.jsonl"),
        Some(fixture_text(
            "einstellungen-und-dateien/target/provenance/ai/20261118-090000-a1b2c3.jsonl"
        ))
    );
    assert_eq!(
        file("provenance/ai/20261118-100000-d4e5f6.jsonl"),
        Some(fixture_text(
            "einstellungen-und-dateien/incoming/provenance/ai/20261118-100000-d4e5f6.jsonl"
        )),
        "the Provenance file of the incoming branch comes along"
    );
    assert!(file("provenance/merge/2026-11-19T10-12-00Z-k3f9.json").is_some());
}

/// A merge of `variante` into `main` of the case `name`.
fn start(name: &str) -> MergeSession {
    let folder = case(name);
    let load = |side: &str| load_project(folder.join(side)).expect("fixture should load");
    MergeSession::start(load("base"), load("target"), load("incoming"), info())
}

fn info() -> MergeInfo {
    MergeInfo {
        target: "main".to_string(),
        source: "variante".to_string(),
        base_commit: "b".repeat(40),
        target_commit: "t".repeat(40),
        source_commit: "s".repeat(40),
    }
}

/// Copies every file of the folder `from` into `to`.
fn copy(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

fn case(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/merge")
        .join(name)
}

fn fixture_text(path: &str) -> String {
    fs::read_to_string(case(path))
        .unwrap()
        .replace("\r\n", "\n")
}

fn keys(items: &[MergeItem]) -> Vec<&str> {
    items.iter().map(MergeItem::key).collect()
}

type ParameterView = (String, ParameterState, ParameterState);

/// Key and changed parameters of each entry.
fn rows(items: &[MergeItem]) -> Vec<(String, Vec<ParameterView>)> {
    items
        .iter()
        .map(|item| {
            (
                item.key().to_string(),
                item.parameter_changes()
                    .iter()
                    .map(|change| {
                        (
                            change.path().to_string(),
                            change.before().clone(),
                            change.after().clone(),
                        )
                    })
                    .collect(),
            )
        })
        .collect()
}

fn conflicts(item: &MergeItem) -> Vec<(String, ParameterState, ParameterState, ParameterState)> {
    item.conflicts()
        .iter()
        .map(|conflict| {
            (
                conflict.path().to_string(),
                conflict.base().clone(),
                conflict.target().clone(),
                conflict.incoming().clone(),
            )
        })
        .collect()
}

fn result_entries(
    entries: &[project_kernel::MergeResultEntry],
) -> Vec<(String, MergeResultOperation)> {
    entries
        .iter()
        .map(|entry| (entry.entity_id().to_string(), entry.operation()))
        .collect()
}

fn set(value: f64) -> ParameterState {
    ParameterState::Set(json!(value))
}

fn text(value: &str) -> ParameterState {
    ParameterState::Set(json!(value))
}

/// The records the finish writes: path and text, `None` for one it deletes.
fn written(outcome: &project_kernel::MergeOutcome) -> Vec<(String, Option<String>)> {
    outcome
        .records()
        .iter()
        .map(|record| (path_text(record.path()), record.after().map(str::to_string)))
        .collect()
}

fn path_text(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
