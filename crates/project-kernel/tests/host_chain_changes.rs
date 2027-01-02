//! The whole chain of hosts (`references.hostRef`, ADR 0022) in the changes that move or copy
//! the files of components, at Seam A (ADR 0001): what sits in a window at any depth goes along
//! into the folder of the new Block, and copies of it get IDs and hosts of their own.

use project_kernel::{
    ChangeOperation, ChangeOutcome, ChangeStatus, Clipboard, MergeInfo, MergeSession,
    MultiplyOpening, NewWall, NewWindow, ObjectTransform, OpeningAnchor, OpeningRehost,
    ParameterSetting, ProjectChange, ProjectSnapshot, TakeOver, Transformation, WallSide,
    WallSplit, apply_change, load_project, validate_project_path, write_merge_outcome,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `wall-001` from (0, 0) to (6, 0) and `wall-002` from (0, 3) to (6, 3). In `wall-001` the
/// 1.0 m wide `window-001` at 1.5 m and, without a place along the wall, `freeform-003`; in the
/// window `freeform-001` and in that `freeform-002`, so three levels under the wall.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for y in [0.0, 3.0] {
        accept(
            &fixture,
            &ProjectChange::CreateWall(NewWall {
                base_storey: "storey-ground".to_string(),
                start: [0.0, y],
                end: [6.0, y],
                parameters: vec![
                    ParameterSetting::number("height", 2.8),
                    ParameterSetting::number("thickness", 0.24),
                ],
                connections: Default::default(),
            }),
        );
    }
    accept(
        &fixture,
        &ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 1.5,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![ParameterSetting::number("width", 1.0)],
        }),
    );
    for (id, host) in [
        ("freeform-001", "window-001"),
        ("freeform-002", "freeform-001"),
        ("freeform-003", "wall-001"),
    ] {
        freeform(&fixture, "wall-001", id, host);
    }
    assert_valid(&fixture);
    fixture
}

/// Writes the Subblock `id` in `host` into the folder of the Block `block`.
fn freeform(fixture: &ProjectFixture, block: &str, id: &str, host: &str) {
    let record = json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "freeform",
        "role": "subblock",
        "name": format!("Name of {id}"),
        "layerRef": "layer-001",
        "references": { "hostRef": host },
        "placement": { "coordinateFrame": "host" },
        "parameters": { "size": [0.8, 0.2, 0.2] }
    });
    fixture.write(&format!("objects/{block}/{id}.json"), record.to_string());
}

fn accept(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    outcome
}

fn assert_valid(fixture: &ProjectFixture) {
    let report = validate_project_path(fixture.path()).unwrap();
    assert!(report.is_success(), "{report:?}");
}

/// The Subblocks of the project: path below `objects/` and host, by path.
fn subblocks(fixture: &ProjectFixture) -> Vec<(String, String)> {
    fixture
        .files()
        .into_iter()
        .filter_map(|(path, text)| {
            let path = path.strip_prefix("objects/")?.to_string();
            let json: Value = serde_json::from_str(&text).unwrap();
            let host = json["references"]["hostRef"].as_str()?.to_string();
            Some((path, host))
        })
        .collect()
}

fn placed(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(path, host)| (path.to_string(), host.to_string()))
        .collect()
}

fn text(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&text(fixture, path)).unwrap()
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// Rückgängig of `outcome` gives every file but the counters back as in `before`, Wiederholen
/// as after it.
fn assert_undo_and_redo(
    fixture: &ProjectFixture,
    outcome: &ChangeOutcome,
    before: &[(String, String)],
) {
    let but_counters = |files: &[(String, String)]| {
        files
            .iter()
            .filter(|(path, _)| path != "id-counters.json")
            .cloned()
            .collect::<Vec<_>>()
    };
    let after = fixture.files();
    accept(fixture, outcome.undo().unwrap());
    assert_eq!(but_counters(&fixture.files()), but_counters(before));
    accept(fixture, outcome.redo().unwrap());
    assert_eq!(but_counters(&fixture.files()), but_counters(&after));
}

fn rehost(center_distance: f64) -> ProjectChange {
    ProjectChange::RehostOpening(OpeningRehost {
        entity_id: "window-001".to_string(),
        host_ref: "wall-002".to_string(),
        center_distance,
    })
}

#[test]
fn a_window_into_another_wall_takes_all_that_sits_in_it_into_the_folder_of_that_wall() {
    let fixture = project();
    let before = fixture.files();
    let nested = ["freeform-001", "freeform-002"]
        .map(|id| text(&fixture, &format!("objects/wall-001/{id}.json")));

    let outcome = accept(&fixture, &rehost(3.0));

    assert_eq!(
        subblocks(&fixture),
        placed(&[
            ("wall-001/freeform-003.json", "wall-001"),
            ("wall-002/freeform-001.json", "window-001"),
            ("wall-002/freeform-002.json", "freeform-001"),
            ("wall-002/window-001.json", "wall-002"),
        ])
    );
    let entries = outcome
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.operation()))
        .collect::<Vec<_>>();
    assert_eq!(
        entries,
        ["freeform-001", "freeform-002", "window-001"].map(|id| (id, ChangeOperation::Updated))
    );
    let moved = ["freeform-001", "freeform-002"]
        .map(|id| json_of(&fixture, &format!("objects/wall-002/{id}.json")));
    assert_eq!(
        moved,
        nested.map(|text| serde_json::from_str::<Value>(&text).unwrap())
    );
    assert_valid(&fixture);
    assert_undo_and_redo(&fixture, &outcome, &before);
}

#[test]
fn a_new_centre_in_the_same_wall_leaves_what_sits_in_the_window_alone() {
    let fixture = project();

    let outcome = accept(
        &fixture,
        &ProjectChange::RehostOpening(OpeningRehost {
            entity_id: "window-001".to_string(),
            host_ref: "wall-001".to_string(),
            center_distance: 3.0,
        }),
    );

    let paths = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect::<Vec<_>>();
    assert_eq!(paths, ["objects/wall-001/window-001.json"]);
}

#[test]
fn each_copy_of_a_multiplied_window_has_a_chain_of_its_own() {
    let fixture = project();
    let before = fixture.files();

    let outcome = accept(
        &fixture,
        &ProjectChange::MultiplyOpening(MultiplyOpening {
            entity_id: "window-001".to_string(),
            count: 2,
            distance: 1.5,
        }),
    );

    assert_eq!(
        outcome.new_entity_ids(),
        [
            "window-002",
            "freeform-004",
            "freeform-005",
            "window-003",
            "freeform-006",
            "freeform-007"
        ]
    );
    assert_eq!(
        subblocks(&fixture),
        placed(&[
            ("wall-001/freeform-001.json", "window-001"),
            ("wall-001/freeform-002.json", "freeform-001"),
            ("wall-001/freeform-003.json", "wall-001"),
            ("wall-001/freeform-004.json", "window-002"),
            ("wall-001/freeform-005.json", "freeform-004"),
            ("wall-001/freeform-006.json", "window-003"),
            ("wall-001/freeform-007.json", "freeform-006"),
            ("wall-001/window-001.json", "wall-001"),
            ("wall-001/window-002.json", "wall-001"),
            ("wall-001/window-003.json", "wall-001"),
        ])
    );
    let copy = json_of(&fixture, "objects/wall-001/freeform-007.json");
    assert_eq!(copy["name"], "Name of freeform-002");
    assert_valid(&fixture);
    assert_undo_and_redo(&fixture, &outcome, &before);
}

#[test]
fn a_split_wall_keeps_what_has_no_place_along_it_and_gives_the_window_on_with_its_chain() {
    let fixture = project();
    let without_place = text(&fixture, "objects/wall-001/freeform-003.json");
    // A second level under a Subblock without a place stays with it.
    freeform(&fixture, "wall-001", "freeform-004", "freeform-003");
    let before = fixture.files();

    let outcome = accept(
        &fixture,
        &ProjectChange::SplitWall(WallSplit {
            wall_id: "wall-001".to_string(),
            distance: 0.5,
            target: [0.5, 1.0],
            connections: Vec::new(),
        }),
    );

    assert_eq!(outcome.new_entity_ids(), ["wall-003"]);
    assert_eq!(
        subblocks(&fixture),
        placed(&[
            ("wall-001/freeform-003.json", "wall-001"),
            ("wall-001/freeform-004.json", "freeform-003"),
            ("wall-003/freeform-001.json", "window-001"),
            ("wall-003/freeform-002.json", "freeform-001"),
            ("wall-003/window-001.json", "wall-003"),
        ])
    );
    assert_eq!(
        text(&fixture, "objects/wall-001/freeform-003.json"),
        without_place
    );
    assert_valid(&fixture);
    assert_undo_and_redo(&fixture, &outcome, &before);
}

fn mirror(entity_ids: &[&str], copies: u32) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: ids(entity_ids),
        transformation: Transformation::Mirror {
            axis: [[0.0, -1.0], [1.0, -1.0]],
        },
        copies,
    })
}

#[test]
fn a_mirrored_copy_of_a_wall_has_the_whole_chain_with_new_ids() {
    let fixture = project();

    accept(&fixture, &mirror(&["wall-001"], 1));

    assert_eq!(
        subblocks(&fixture)
            .into_iter()
            .filter(|(path, _)| path.starts_with("wall-003/"))
            .collect::<Vec<_>>(),
        placed(&[
            ("wall-003/freeform-004.json", "wall-003"),
            ("wall-003/freeform-005.json", "window-002"),
            ("wall-003/freeform-006.json", "freeform-005"),
            ("wall-003/window-002.json", "wall-003"),
        ])
    );
    // Counted from the new start of the wall of 6 m.
    assert_eq!(
        json_of(&fixture, "objects/wall-003/window-002.json")["parameters"]["opening"]["centerDistanceAlongHost"],
        json!(4.5)
    );
    assert_valid(&fixture);
}

/// A change of the listed components.
type ChangeOf = dyn Fn(&[&str]) -> ProjectChange;

#[test]
fn a_selection_of_a_wall_and_what_sits_in_it_at_any_depth_goes_as_the_wall() {
    // The window between them is not listed.
    let selection = ["freeform-002", "wall-001", "freeform-001"];
    let changes: [&ChangeOf; 4] = [
        &|entity_ids| ProjectChange::MoveObjects {
            entity_ids: ids(entity_ids),
            offset: [0.0, 1.0],
        },
        &|entity_ids| mirror(entity_ids, 0),
        &|entity_ids| mirror(entity_ids, 1),
        &|entity_ids| ProjectChange::MoveToStoreys {
            entity_ids: ids(entity_ids),
            storeys: ids(&["storey-ground"]),
            copy: true,
        },
    ];
    for change in changes {
        let [alone, with_more] = [&["wall-001"][..], &selection].map(|entity_ids| {
            let fixture = project();
            accept(&fixture, &change(entity_ids));
            fixture.files()
        });
        assert_eq!(with_more, alone);
    }

    let fixture = project();
    let snapshot = load_project(fixture.path()).unwrap();
    let clipboard = Clipboard::copy(&snapshot, &ids(&selection)).unwrap();
    assert_eq!(clipboard.entity_ids(), ["wall-001"]);
    let pasted = accept(
        &fixture,
        &ProjectChange::Paste {
            clipboard,
            storey: "storey-ground".to_string(),
        },
    );
    assert_eq!(pasted.new_entity_ids().len(), 5);
    assert_valid(&fixture);
}

#[test]
fn a_selection_without_the_block_still_names_the_host_that_is_missing() {
    let fixture = project();

    let error = apply_change(
        fixture.path(),
        &ProjectChange::MoveObjects {
            entity_ids: ids(&["freeform-002", "window-001"]),
            offset: [0.0, 1.0],
        },
    )
    .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("window-001 is a Subblock of wall-001 and moves only with its host"),
        "{error}"
    );
}

/// The states common to two branches, of the one that moved the window into `wall-002`, and of
/// the one that made it wider and put `freeform-009` into `freeform-002`.
fn branches() -> [(ProjectFixture, ProjectSnapshot); 3] {
    let common = project();
    let moved = project();
    accept(&moved, &rehost(3.0));
    let edited = project();
    let path = "objects/wall-001/window-001.json";
    let mut window = json_of(&edited, path);
    window["parameters"]["opening"]["width"] = json!(1.2);
    edited.write(path, window.to_string());
    freeform(&edited, "wall-001", "freeform-009", "freeform-002");
    [common, moved, edited].map(|fixture| {
        let snapshot = load_project(fixture.path()).unwrap();
        (fixture, snapshot)
    })
}

/// The Subblocks once the window with `freeform-009` in its chain sits in `wall-002`.
fn all_in_the_new_wall() -> Vec<(String, String)> {
    placed(&[
        ("wall-001/freeform-003.json", "wall-001"),
        ("wall-002/freeform-001.json", "window-001"),
        ("wall-002/freeform-002.json", "freeform-001"),
        ("wall-002/freeform-009.json", "freeform-002"),
        ("wall-002/window-001.json", "wall-002"),
    ])
}

fn info() -> MergeInfo {
    MergeInfo {
        source: "entwurf".to_string(),
        target: "main".to_string(),
        source_commit: "1".repeat(40),
        target_commit: "2".repeat(40),
        base_commit: "3".repeat(40),
    }
}

/// The folder of `target` once `incoming` is merged into it, with every entry taken.
fn merged(
    common: ProjectSnapshot,
    (folder, target): (ProjectFixture, ProjectSnapshot),
    incoming: ProjectSnapshot,
) -> ProjectFixture {
    let mut session = MergeSession::start(common, target, incoming, info()).unwrap();
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    write_merge_outcome(folder.path(), &outcome).unwrap();
    folder
}

#[test]
fn a_merge_brings_what_one_branch_put_into_the_window_into_the_folder_the_other_gave_it() {
    let [common, moved, edited] = branches();
    let into_moved = merged(common.1, moved, edited.1);
    assert_eq!(subblocks(&into_moved), all_in_the_new_wall());
    assert_valid(&into_moved);

    let [common, moved, edited] = branches();
    let into_edited = merged(common.1, edited, moved.1);
    assert_eq!(subblocks(&into_edited), all_in_the_new_wall());
    assert_valid(&into_edited);
}

#[test]
fn a_window_taken_over_in_another_wall_takes_the_own_subblocks_in_it_along() {
    let [common, moved, edited] = branches();
    let project = &edited.0;

    let outcome = accept(
        project,
        &ProjectChange::TakeOverFromBranch(Box::new(TakeOver {
            other: moved.1,
            common: common.1,
            entity_ids: ids(&["window-001"]),
            info: info(),
            time: "2026-11-19T10:12:00Z".to_string(),
            short_id: "k3f9".to_string(),
            creation_times: None,
        })),
    );

    assert_eq!(subblocks(project), all_in_the_new_wall());
    assert_valid(project);
    assert!(outcome.new_entity_ids().is_empty());
}
