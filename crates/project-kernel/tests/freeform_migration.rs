//! The migration of the old Freeforms (#553) at Seam A (ADR 0001), with
//! `fixtures/old-freeform/`: a project from before M5.3 with a wall, a box „Pflanzentrog“ that is
//! a `genericObject` with `parameters.kind` `primitive`, an imported mesh, and a Comment Thread
//! and a Note about the box.

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use project_fixture::ProjectFixture;
use project_kernel::{
    ChangeStatus, ChangedRecord, IdAlias, MergeInfo, MergeLogKind, MergeSession, ProjectChange,
    ProjectSnapshot, TakeOver, apply_change, current_id, freeform_ids, has_old_freeforms,
    id_aliases, load_project, migrate_freeforms, migrate_freeforms_in_folder, read_merge_logs,
    validate_project, with_migrated_freeforms,
};
use serde_json::{Value, json};

const TIME: &str = "2026-12-29T10:00:00Z";
const OLD: &str = "objects/generic-001/object.json";
const NEW: &str = "objects/freeform-001/object.json";

#[test]
fn an_old_freeform_becomes_one_of_its_own_kind_and_keeps_everything_else() {
    let old = load_project(fixture()).unwrap();
    assert!(!validate_project(&old).is_success());

    let (renamed, after) = migrated(&old);

    assert_eq!(renamed, map(&[("generic-001", "freeform-001")]));
    assert_eq!(validate_project(&after).diagnostics(), []);
    assert!(!has_old_freeforms(&after));
    assert!(after.record(OLD).is_none());
    assert_eq!(
        after.record(NEW).unwrap().text(),
        r#"{
  "id": "freeform-001",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "block",
  "name": "Pflanzentrog",
  "layerRef": "layer-002",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "origin": [
      1.0,
      2.0,
      0.0
    ]
  },
  "parameters": {
    "size": [
      2.0,
      0.5,
      0.75
    ],
    "bepflanzung": "Lavendel"
  },
  "lieferant": "Gartenbau Muster"
}
"#
    );
    assert_eq!(
        json_of(&after, "id-counters.json")["counters"],
        json!({
            "comment": 1, "freeform": 1, "generic": 2, "line-type": 4, "note": 1, "wall": 1
        }),
        "generic-001 is never given out again"
    );
}

#[test]
fn references_follow_and_texts_and_the_imported_mesh_stay() {
    let old = load_project(fixture()).unwrap();
    let (_, after) = migrated(&old);

    let comment = json_of(&after, "comments/comment-001.json");
    assert_eq!(
        comment["references"]["objectRefs"],
        json!(["freeform-001"]),
        "{comment}"
    );
    assert_eq!(
        comment["entries"],
        json_of(&old, "comments/comment-001.json")["entries"]
    );
    for path in [
        "notes/note-001.json",
        "objects/generic-002/object.json",
        "objects/wall-001/object.json",
    ] {
        assert_eq!(
            after.record(path).unwrap().text(),
            old.record(path).unwrap().text(),
            "{path}"
        );
    }
}

#[test]
fn the_zuordnungstabelle_lists_the_new_id_and_the_old_one_resolves() {
    let old = load_project(fixture()).unwrap();
    let (_, after) = migrated(&old);

    let logs = read_merge_logs(&after);
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].kind(), MergeLogKind::Freeform);
    assert_eq!(
        logs[0].record_path(),
        Path::new("provenance/merge/2026-12-29T10-00-00Z-k3f9.json")
    );
    assert_eq!(current_id(&logs, "generic-001"), "freeform-001");
    let aliases = id_aliases(&after, &[]);
    let alias = IdAlias::find(&aliases, "generic-001").unwrap();
    assert_eq!(
        (alias.current(), alias.record_id(), alias.pending()),
        ("freeform-001", "freeform-001", false)
    );
    assert!(id_aliases(&old, &logs).is_empty(), "still under its old ID");
}

/// Nothing is made up: validation reports the box without a readable size.
#[test]
fn an_old_freeform_without_a_readable_size_is_migrated_and_reported() {
    for size in [None, Some(json!("gross"))] {
        let folder = copy();
        change_record(&folder, OLD, |json| {
            let parameters = json["parameters"].as_object_mut().unwrap();
            parameters.shift_remove("size");
            if let Some(size) = &size {
                parameters.insert("size".to_string(), size.clone());
            }
        });

        let (_, after) = migrated(&load_project(folder.path()).unwrap());

        let freeform = json_of(&after, NEW);
        assert_eq!(freeform["type"], "freeform");
        assert_eq!(freeform["parameters"].get("size"), size.as_ref());
        let report = validate_project(&after);
        assert!(!report.is_success());
        assert!(
            report
                .diagnostics()
                .iter()
                .all(|diagnostic| diagnostic.project_entity_id() == Some("freeform-001")),
            "{:?}",
            report.diagnostics()
        );
    }
}

/// `parameters` of an Object that a primitive never used go too.
#[test]
fn the_fields_only_the_object_has_go() {
    let folder = copy();
    change_record(&folder, OLD, |json| {
        json["parameters"]["assetRef"] = Value::Null;
        json["parameters"]["scale"] = json!([1.0, 1.0, 1.0]);
    });

    let (_, after) = migrated(&load_project(folder.path()).unwrap());

    assert_eq!(
        json_of(&after, NEW)["parameters"],
        json!({ "size": [2.0, 0.5, 0.75], "bepflanzung": "Lavendel" })
    );
}

#[test]
fn a_branch_id_keeps_its_code_and_its_random_part() {
    let folder = copy();
    add_box(&folder, "generic~DV-7f3k9q", None);

    let (renamed, after) = migrated(&load_project(folder.path()).unwrap());

    assert_eq!(
        renamed,
        map(&[
            ("generic-001", "freeform-001"),
            ("generic~DV-7f3k9q", "freeform~DV-7f3k9q"),
        ])
    );
    assert!(
        after
            .record("objects/freeform~DV-7f3k9q/object.json")
            .is_some()
    );
}

/// An object that arrived in `main` before: its `branchId` gets the ID it has as a Freeform, by
/// which a branch that still has the Branch ID is recognised, and every earlier ID resolves.
#[test]
fn an_old_freeform_that_arrived_in_main_is_known_by_all_its_ids() {
    let folder = copy();
    add_box(&folder, "generic-003", Some("generic~DV-7f3k9q"));

    let (_, after) = migrated(&load_project(folder.path()).unwrap());

    let freeform = json_of(&after, "objects/freeform-002/object.json");
    assert_eq!(freeform["branchId"], "freeform~DV-7f3k9q");
    let logs = read_merge_logs(&after);
    let aliases = id_aliases(&after, &[]);
    for id in ["generic-003", "generic~DV-7f3k9q", "freeform~DV-7f3k9q"] {
        assert_eq!(current_id(&logs, id), "freeform-002");
        assert_eq!(
            IdAlias::find(&aliases, id).unwrap().current(),
            "freeform-002",
            "{id}"
        );
    }
}

/// The numbers go on after the highest Freeform of any state, `main` first; an ID the
/// Zuordnungstabelle lists stays the same.
#[test]
fn the_same_old_freeform_gets_the_same_new_id_in_every_state() {
    let main = copy();
    let branch = copy();
    add_box(&branch, "generic-000", None);
    let [main, branch] = [&main, &branch].map(|folder| load_project(folder.path()).unwrap());

    let ids = freeform_ids(&[&main, &branch]);

    assert_eq!(
        ids,
        map(&[
            ("generic-000", "freeform-002"),
            ("generic-001", "freeform-001"),
        ])
    );
    let (renamed, records) = migrate_freeforms(&branch, &ids, TIME, "k3f9");
    assert_eq!(renamed, ids);
    let branch_after = applied(&branch, &records);
    let later = freeform_ids(&[&main, &branch_after]);
    assert_eq!(later, ids, "main is migrated later");
}

#[test]
fn a_state_without_an_old_freeform_has_nothing_to_migrate() {
    let folder = copy();
    migrate_freeforms_in_folder(&load_project(folder.path()).unwrap(), TIME, "k3f9")
        .unwrap()
        .unwrap();
    let files = folder.files();
    let after = load_project(folder.path()).unwrap();
    assert_eq!(validate_project(&after).diagnostics(), []);
    assert!(after.record(NEW).is_some());

    assert!(
        migrate_freeforms_in_folder(&after, TIME, "k3f9")
            .unwrap()
            .is_none()
    );

    assert_eq!(folder.files(), files);
    assert!(freeform_ids(&[&load_project(imported_mesh()).unwrap()]).is_empty());
}

/// Two branches migrated in one go, then changed: the merge compares the same Freeform.
#[test]
fn a_merge_of_two_migrated_branches_has_one_freeform() {
    let base = load_project(fixture()).unwrap();
    let ids = freeform_ids(&[&base]);
    let after = applied(&base, &migrate_freeforms(&base, &ids, TIME, "k3f9").1);
    let incoming = renamed_box(&after, NEW, "Hochbeet");

    let merged = merge(&base, &after, &incoming);

    assert_eq!(
        objects(&merged),
        ["freeform-001", "generic-002", "wall-001"]
    );
    assert_eq!(json_of(&merged, NEW)["name"], "Hochbeet");
    assert_eq!(validate_project(&merged).diagnostics(), []);
}

/// A branch nobody migrated, e.g. an old one of the Remote, merges into a migrated one, and the
/// other way round.
#[test]
fn a_merge_of_an_old_and_a_migrated_branch_has_one_freeform() {
    let base = load_project(fixture()).unwrap();
    let (_, new) = migrated(&base);
    let old = renamed_box(&base, OLD, "Hochbeet");

    for (target, incoming) in [(&new, &old), (&old, &new)] {
        let merged = merge(&base, target, incoming);

        assert_eq!(
            objects(&merged),
            ["freeform-001", "generic-002", "wall-001"]
        );
        assert_eq!(json_of(&merged, NEW)["name"], "Hochbeet");
        assert_eq!(validate_project(&merged).diagnostics(), []);
    }
}

/// An old Freeform that comes with a merge for the first time gets its ID there, and the
/// Zuordnungstabelle lists it.
#[test]
fn a_merge_gives_a_new_old_freeform_its_id() {
    let base = load_project(fixture()).unwrap();
    let (_, target) = migrated(&base);
    let folder = copy();
    add_box(&folder, "generic-003", None);

    let merged = merge(&base, &target, &load_project(folder.path()).unwrap());

    assert_eq!(
        objects(&merged),
        ["freeform-001", "freeform-002", "generic-002", "wall-001"]
    );
    assert_eq!(
        current_id(&read_merge_logs(&merged), "generic-003"),
        "freeform-002"
    );
    assert_eq!(
        json_of(&merged, "id-counters.json")["counters"]["freeform"],
        2
    );
}

/// „Aus Branch übernehmen“ from a branch that still has the old format replaces the same
/// Freeform.
#[test]
fn taking_over_an_old_freeform_replaces_the_migrated_one() {
    let folder = copy();
    let common = load_project(folder.path()).unwrap();
    migrate_freeforms_in_folder(&common, TIME, "k3f9").unwrap();
    let take_over = TakeOver {
        other: renamed_box(&common, OLD, "Hochbeet"),
        common,
        entity_ids: vec!["generic-001".to_string()],
        info: info(),
        time: "2026-12-30T10:00:00Z".to_string(),
        short_id: "a1b2".to_string(),
        creation_times: Some(BTreeMap::new()),
    };

    let outcome = apply_change(
        folder.path(),
        &ProjectChange::TakeOverFromBranch(Box::new(take_over)),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let after = load_project(folder.path()).unwrap();
    assert_eq!(objects(&after), ["freeform-001", "generic-002", "wall-001"]);
    assert_eq!(json_of(&after, NEW)["name"], "Hochbeet");
}

#[test]
fn the_state_after_the_migration_is_known_before_it() {
    let old = load_project(fixture()).unwrap();
    assert!(validate_project(&with_migrated_freeforms(&old)).is_success());
}

/// `snapshot` migrated on its own.
fn migrated(snapshot: &ProjectSnapshot) -> (BTreeMap<String, String>, ProjectSnapshot) {
    let ids = freeform_ids(&[snapshot]);
    let (renamed, records) = migrate_freeforms(snapshot, &ids, TIME, "k3f9");
    (renamed, applied(snapshot, &records))
}

/// `snapshot` after `records`, read from a folder of its own.
fn applied(snapshot: &ProjectSnapshot, records: &[ChangedRecord]) -> ProjectSnapshot {
    let folder = in_a_folder(snapshot);
    for record in records {
        match record.after() {
            Some(text) => folder.write(record.path().to_str().unwrap(), text),
            None => std::fs::remove_file(folder.path().join(record.path())).unwrap(),
        }
    }
    load_project(folder.path()).unwrap()
}

/// `target` after the merge of `incoming` without a contradiction.
fn merge(
    base: &ProjectSnapshot,
    target: &ProjectSnapshot,
    incoming: &ProjectSnapshot,
) -> ProjectSnapshot {
    let mut session =
        MergeSession::start(base.clone(), target.clone(), incoming.clone(), info()).unwrap();
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session.finish("2026-12-30T10:00:00Z", "a1b2c3d").unwrap();
    applied(target, outcome.records())
}

fn info() -> MergeInfo {
    MergeInfo {
        target: "main".to_string(),
        source: "variante".to_string(),
        base_commit: "base".to_string(),
        target_commit: "target".to_string(),
        source_commit: "source".to_string(),
    }
}

/// `snapshot` with the name `name` in the record at `path`.
fn renamed_box(snapshot: &ProjectSnapshot, path: &str, name: &str) -> ProjectSnapshot {
    let folder = in_a_folder(snapshot);
    change_record(&folder, path, |json| json["name"] = json!(name));
    load_project(folder.path()).unwrap()
}

/// Another box like „Pflanzentrog“ with the ID `id`.
fn add_box(folder: &ProjectFixture, id: &str, branch_id: Option<&str>) {
    let mut json: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.path().join(OLD)).unwrap()).unwrap();
    json["id"] = json!(id);
    if let Some(branch_id) = branch_id {
        json["branchId"] = json!(branch_id);
    }
    folder.write(
        &format!("objects/{id}/object.json"),
        serde_json::to_string_pretty(&json).unwrap(),
    );
}

fn change_record(folder: &ProjectFixture, path: &str, change: impl FnOnce(&mut Value)) {
    let text = std::fs::read_to_string(folder.path().join(path)).unwrap();
    let mut json = serde_json::from_str(&text).unwrap();
    change(&mut json);
    folder.write(path, serde_json::to_string_pretty(&json).unwrap());
}

/// The IDs of the 3D Objects, sorted.
fn objects(snapshot: &ProjectSnapshot) -> Vec<&str> {
    let mut ids: Vec<&str> = snapshot
        .objects()
        .iter()
        .map(|object| object.id())
        .collect();
    ids.sort_unstable();
    ids
}

fn json_of(snapshot: &ProjectSnapshot, path: &str) -> Value {
    serde_json::from_str(snapshot.record(path).unwrap().text()).unwrap()
}

fn map(ids: &[(&str, &str)]) -> BTreeMap<String, String> {
    ids.iter()
        .map(|(old, new)| (old.to_string(), new.to_string()))
        .collect()
}

/// The old project in a folder of its own.
fn copy() -> ProjectFixture {
    in_a_folder(&load_project(fixture()).unwrap())
}

fn in_a_folder(snapshot: &ProjectSnapshot) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Garten");
    for record in snapshot.records() {
        folder.write(record.relative_path().to_str().unwrap(), record.text());
    }
    folder
}

fn fixture() -> PathBuf {
    fixtures().join("old-freeform")
}

fn imported_mesh() -> PathBuf {
    fixtures().join("valid-generic-object-asset-reference")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}
