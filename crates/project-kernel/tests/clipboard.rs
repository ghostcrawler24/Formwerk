//! Kopieren und Einfügen (#325) at Seam A (ADR 0001): [`Clipboard::copy`] takes the
//! components as they are when copied, and „Einfügen“ (`ProjectChange::Paste`) puts copies of
//! them with new IDs on a Storey, at the same place in plan and with the same offset from it,
//! by the rules of „Auf Geschoss kopieren“.

use project_kernel::{
    ChangeStatus, Clipboard, ProjectChange, ProjectKernelError, apply_change, load_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// Three Storeys, 3.0 m apart.
const THREE_STOREYS: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
    { "id": "storey-upper", "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 },
    { "id": "storey-roof", "name": "Dachgeschoss", "elevation": 6.0, "height": 3.0 }
  ]
}
"#;

fn record_path(id: &str) -> String {
    format!("objects/{id}/object.json")
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

fn read(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    json(&std::fs::read_to_string(fixture.path().join(path)).unwrap())
}

fn ids(entity_ids: &[&str]) -> Vec<String> {
    entity_ids.iter().map(|id| id.to_string()).collect()
}

/// „Kopieren“ of `entity_ids` of the project as it is on disk now.
fn copy(fixture: &ProjectFixture, entity_ids: &[&str]) -> Result<Clipboard, ProjectKernelError> {
    Clipboard::copy(&load_project(fixture.path()).unwrap(), &ids(entity_ids))
}

/// „Einfügen“ of `clipboard` on `storey`.
fn paste(clipboard: &Clipboard, storey: &str) -> ProjectChange {
    ProjectChange::Paste {
        clipboard: clipboard.clone(),
        storey: storey.to_string(),
    }
}

/// The record of a straight wall `id` on the ground Storey with the offset 0.1 m, at z 0.1
/// from `start` to `end`, with `connections`.
fn wall(id: &str, [start, end]: [[f64; 2]; 2], connections: serde_json::Value) -> String {
    let record = serde_json::json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "name": "Wand",
        "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground", "connections": connections },
        "placement": {
            "coordinateFrame": "project",
            "axis": [[start[0], start[1], 0.1], [end[0], end[1], 0.1]]
        },
        "parameters": { "height": 2.8, "thickness": 0.24, "baseOffset": 0.1 }
    });
    serde_json::to_string_pretty(&record).unwrap() + "\n"
}

/// On the ground Storey: `wall-001` from (0,0) to (4,0) and `wall-002` from (4,0) to (4,3),
/// connected at the corner (4,0), and `wall-003` from (2,3) to (2,0), whose end butts
/// against the body of `wall-001` (T).
fn ground_plan() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        wall(
            "wall-001",
            [[0.0, 0.0], [4.0, 0.0]],
            serde_json::json!({
                "end": [{ "wallRef": "wall-002", "end": "start" }],
                "body": [{ "wallRef": "wall-003", "end": "end" }]
            }),
        ),
    );
    fixture.write(
        &record_path("wall-002"),
        wall(
            "wall-002",
            [[4.0, 0.0], [4.0, 3.0]],
            serde_json::json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] }),
        ),
    );
    fixture.write(
        &record_path("wall-003"),
        wall(
            "wall-003",
            [[2.0, 3.0], [2.0, 0.0]],
            serde_json::json!({ "end": [{ "wallRef": "wall-001", "end": "body" }] }),
        ),
    );
    fixture
}

#[test]
fn pasting_on_another_storey_puts_copies_with_new_ids_exactly_above_connected_among_themselves() {
    let fixture = ground_plan();
    let clipboard = copy(&fixture, &["wall-001", "wall-002"]).unwrap();
    let files_before = fixture.files();

    let outcome = apply_change(fixture.path(), &paste(&clipboard, "storey-upper")).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-004", "wall-005"]);
    // The originals stay as they were.
    let files_after = fixture.files();
    for file in &files_before {
        if file.0 != "id-counters.json" {
            assert!(files_after.contains(file), "{}", file.0);
        }
    }
    let first = read(&fixture, &record_path("wall-004"));
    assert_eq!(first["references"]["baseStorey"], "storey-upper");
    // Same place in plan, same offset from the Storey: 3.0 + 0.1.
    assert_eq!(
        first["placement"]["axis"],
        serde_json::json!([[0.0, 0.0, 3.1], [4.0, 0.0, 3.1]])
    );
    // The corner goes over to the copies, the T of wall-003, which is not copied, does not.
    assert_eq!(
        first["references"]["connections"],
        serde_json::json!({ "end": [{ "wallRef": "wall-005", "end": "start" }] })
    );
    let second = read(&fixture, &record_path("wall-005"));
    assert_eq!(
        second["references"]["connections"],
        serde_json::json!({ "start": [{ "wallRef": "wall-004", "end": "end" }] })
    );
    assert_eq!(read(&fixture, "id-counters.json")["counters"]["wall"], 5);
}

#[test]
fn pasting_on_the_storey_copied_from_puts_the_copies_on_their_originals() {
    let fixture = ground_plan();
    let clipboard = copy(&fixture, &["wall-001", "wall-002"]).unwrap();

    let outcome = apply_change(fixture.path(), &paste(&clipboard, "storey-ground")).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-004", "wall-005"]);
    for (copy, original) in [("wall-004", "wall-001"), ("wall-005", "wall-002")] {
        let copy = read(&fixture, &record_path(copy));
        let original = read(&fixture, &record_path(original));
        assert_eq!(copy["references"]["baseStorey"], "storey-ground");
        assert_eq!(copy["placement"], original["placement"]);
        assert_eq!(copy["parameters"], original["parameters"]);
    }
}

#[test]
fn the_clipboard_keeps_what_was_copied_after_the_originals_are_cut_and_pastes_anew_each_time() {
    let fixture = ground_plan();
    let clipboard = copy(&fixture, &["wall-002"]).unwrap();
    // „Ausschneiden“: copied, then deleted.
    let deleted = apply_change(
        fixture.path(),
        &ProjectChange::DeleteObjects(ids(&["wall-002"])),
    )
    .unwrap();
    assert_eq!(deleted.status(), ChangeStatus::Accepted);

    let first = apply_change(fixture.path(), &paste(&clipboard, "storey-roof")).unwrap();
    let second = apply_change(fixture.path(), &paste(&clipboard, "storey-roof")).unwrap();

    assert_eq!(first.status(), ChangeStatus::Accepted);
    assert_eq!(first.new_entity_ids(), ["wall-004"]);
    assert_eq!(second.new_entity_ids(), ["wall-005"]);
    let pasted = read(&fixture, &record_path("wall-004"));
    assert_eq!(
        pasted["placement"]["axis"],
        serde_json::json!([[4.0, 0.0, 6.1], [4.0, 3.0, 6.1]])
    );
    // Its corner partner wall-001 was not copied: no connection.
    assert_eq!(pasted["references"].get("connections"), None);
}

#[test]
fn a_wall_is_pasted_with_its_windows_and_a_slab_with_its_outline() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        wall("wall-001", [[0.0, 0.0], [4.0, 0.0]], serde_json::json!({})),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    fixture.write(
        &record_path("slab-001"),
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","name":"Decke","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0},{"point":[4.0,0.0],"bulge":0.0},{"point":[4.0,2.0],"bulge":0.0},{"point":[0.0,2.0],"bulge":0.0}]},"parameters":{"thickness":0.25,"baseOffset":0.1}}"#,
    );
    let clipboard = copy(&fixture, &["wall-001", "window-001", "slab-001"]).unwrap();
    assert_eq!(clipboard.entity_ids(), ["wall-001", "slab-001"]);

    let outcome = apply_change(fixture.path(), &paste(&clipboard, "storey-upper")).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(
        outcome.new_entity_ids(),
        ["wall-002", "window-002", "slab-002"]
    );
    let window = read(&fixture, "objects/wall-002/window-002.json");
    assert_eq!(window["references"]["hostRef"], "wall-002");
    let slab = read(&fixture, &record_path("slab-002"));
    let original = read(&fixture, &record_path("slab-001"));
    assert_eq!(slab["references"]["baseStorey"], "storey-upper");
    assert_eq!(slab["placement"], original["placement"]);
    assert_eq!(slab["parameters"]["baseOffset"], 0.1);
}

#[test]
fn a_copy_on_a_locked_layer_is_blocked_as_with_copying() {
    let fixture = ground_plan();
    let clipboard = copy(&fixture, &["wall-001"]).unwrap();
    // The Layer of wall-001 is locked after it was copied.
    fixture.write(
        "cad/layers.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [{ "id": "layer-001", "name": "Wand", "visible": true, "locked": true }]
}
"#,
    );
    let files_before = fixture.files();

    let outcome = apply_change(fixture.path(), &paste(&clipboard, "storey-upper")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        outcome
            .report()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message()
                == "Die Wand wall-004 liegt auf dem gesperrten Layer „Wand“"),
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn what_cannot_be_copied_or_pasted_is_an_invalid_change_naming_the_reason() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", THREE_STOREYS);
    fixture.write(
        &record_path("wall-001"),
        wall("wall-001", [[0.0, 0.0], [4.0, 0.0]], serde_json::json!({})),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    let reason = |error: ProjectKernelError| match error {
        ProjectKernelError::InvalidChange { reason } => reason,
        error => panic!("{error:?}"),
    };

    for (entity_ids, expected) in [
        (&[][..], "copying needs at least one 3D Object"),
        (&["wall-009"][..], "wall-009 is no 3D Object of the project"),
        (
            &["window-001"][..],
            "window-001 is a Subblock of wall-001 and goes to another storey only with its host",
        ),
    ] {
        assert_eq!(
            reason(copy(&fixture, entity_ids).unwrap_err()),
            expected,
            "{entity_ids:?}"
        );
    }

    let clipboard = copy(&fixture, &["wall-001"]).unwrap();
    let files_before = fixture.files();
    let error = apply_change(fixture.path(), &paste(&clipboard, "storey-cellar")).unwrap_err();
    assert_eq!(reason(error), "there is no Storey storey-cellar");
    assert_eq!(fixture.files(), files_before);
}
