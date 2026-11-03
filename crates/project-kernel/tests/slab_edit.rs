//! Decke bearbeiten (#306) at Seam A (ADR 0001): „Verschieben“, „Drehen“, „Spiegeln“,
//! „Multiplizieren“ and „Erhöhen“ treat `placement.outline` of a slab like the axis of a wall
//! and write nothing but its record; a mirror image turns the bulges round; a locked Layer
//! blocks them; „Auf Geschoss verschieben/kopieren“ and „Löschen“ work on a slab as on any
//! 3D Object.

use project_kernel::{
    ChangeOutcome, ChangeStatus, ObjectTransform, ProjectChange, Transformation, apply_change,
    load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// A slab of 4 × 2 m from the origin. (Bulges come with #304, until then they are a Validation
/// Error: the turning of bulges has its unit test in `component/placement.rs`.)
fn project_with_a_slab() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        SLAB_001,
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","name":"Decke","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0},{"point":[4.0,0.0],"bulge":0.0},{"point":[4.0,2.0],"bulge":0.0},{"point":[0.0,2.0],"bulge":0.0}]},"parameters":{"thickness":0.25,"baseOffset":0.1}}"#,
    );
    fixture
}

fn transform(entity_ids: &[&str], transformation: Transformation, copies: u32) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation,
        copies,
    })
}

fn move_slab(offset: [f64; 2]) -> ProjectChange {
    ProjectChange::MoveObjects {
        entity_ids: vec!["slab-001".to_string()],
        offset,
    }
}

#[track_caller]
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

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

fn record(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

/// The `[x, y]` and bulge of every point of the outline of `slab`, rounded to 1e-6.
fn outline(slab: &Value) -> Vec<(f64, f64, f64)> {
    let round = |value: &Value| (value.as_f64().unwrap() * 1e6).round() / 1e6;
    slab["placement"]["outline"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                round(&entry["point"][0]),
                round(&entry["point"][1]),
                round(&entry["bulge"]),
            )
        })
        .collect()
}

#[test]
fn moving_a_slab_moves_its_outline_and_writes_nothing_but_its_record() {
    let fixture = project_with_a_slab();

    let outcome = accept(&fixture, &move_slab([1.0, -2.0]));

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    let slab = record(&fixture, SLAB_001);
    assert_eq!(
        outline(&slab),
        [
            (1.0, -2.0, 0.0),
            (5.0, -2.0, 0.0),
            (5.0, 0.0, 0.0),
            (1.0, 0.0, 0.0)
        ]
    );
    // Everything else stays.
    assert_eq!(slab["parameters"]["baseOffset"], json!(0.1));
}

#[test]
fn rotating_a_slab_turns_its_outline_and_keeps_its_bulges_as_they_are() {
    let fixture = project_with_a_slab();

    let outcome = accept(
        &fixture,
        &transform(
            &["slab-001"],
            Transformation::Rotate {
                centre: [0.0, 0.0],
                angle: 90.0,
            },
            0,
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    assert_eq!(
        outline(&record(&fixture, SLAB_001)),
        [
            (0.0, 0.0, 0.0),
            (0.0, 4.0, 0.0),
            (-2.0, 4.0, 0.0),
            (-2.0, 0.0, 0.0)
        ]
    );
}

#[test]
fn mirroring_a_slab_mirrors_its_points_and_keeps_their_order() {
    let fixture = project_with_a_slab();

    let outcome = accept(
        &fixture,
        &transform(
            &["slab-001"],
            Transformation::Mirror {
                axis: [[0.0, 0.0], [0.0, 1.0]],
            },
            0,
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    // The edges keep their numbers, so edge-4 is still the one back to the origin.
    assert_eq!(
        outline(&record(&fixture, SLAB_001)),
        [
            (0.0, 0.0, 0.0),
            (-4.0, 0.0, 0.0),
            (-4.0, 2.0, 0.0),
            (0.0, 2.0, 0.0)
        ]
    );
}

#[test]
fn raising_a_slab_changes_its_base_offset_and_not_its_outline() {
    let fixture = project_with_a_slab();

    let outcome = accept(
        &fixture,
        &transform(&["slab-001"], Transformation::Raise { difference: 0.4 }, 0),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    let slab = record(&fixture, SLAB_001);
    assert_eq!(slab["parameters"]["baseOffset"], json!(0.5));
    assert_eq!(outline(&slab)[1], (4.0, 0.0, 0.0));
}

#[test]
fn a_slab_without_base_offset_gets_one_when_raised() {
    let fixture = project_with_a_slab();
    let text = std::fs::read_to_string(fixture.path().join(SLAB_001))
        .unwrap()
        .replace(r#","baseOffset":0.1"#, "");
    fixture.write(SLAB_001, text);

    accept(
        &fixture,
        &transform(&["slab-001"], Transformation::Raise { difference: 0.4 }, 0),
    );

    assert_eq!(
        record(&fixture, SLAB_001)["parameters"]["baseOffset"],
        json!(0.4)
    );
}

#[test]
fn multiplying_a_slab_writes_copies_with_new_ids_and_leaves_the_original() {
    let fixture = project_with_a_slab();
    let before = record(&fixture, SLAB_001);

    let outcome = accept(
        &fixture,
        &transform(
            &["slab-001"],
            Transformation::Move { offset: [0.0, 3.0] },
            2,
        ),
    );

    assert_eq!(
        changed_paths(&outcome),
        [
            "objects/slab-002/object.json",
            "objects/slab-003/object.json",
            "id-counters.json"
        ]
    );
    assert_eq!(record(&fixture, SLAB_001), before);
    let third = record(&fixture, "objects/slab-003/object.json");
    assert_eq!(third["id"], json!("slab-003"));
    assert_eq!(outline(&third)[0], (0.0, 6.0, 0.0));
}

#[test]
fn a_slab_on_a_locked_layer_is_not_moved_and_the_message_calls_it_a_slab() {
    let fixture = project_with_a_slab();
    fixture.write(
        "cad/layers.json",
        r#"{"recordSchemaVersion":1,"entries":[{"id":"layer-001","name":"Tragwerk","visible":true,"locked":true}]}"#,
    );

    let outcome = apply_change(fixture.path(), &move_slab([1.0, 0.0])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let messages: Vec<_> = outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message().to_string())
        .collect();
    assert_eq!(
        messages,
        ["Die Decke slab-001 liegt auf dem gesperrten Layer „Tragwerk“"]
    );
}

#[test]
fn a_slab_copied_to_another_storey_gets_a_new_id_and_stands_on_that_storey() {
    let fixture = project_with_a_slab();
    fixture.write(
        "storeys.json",
        r#"{"recordSchemaVersion":1,"type":"storeyCollection","storeys":[{"id":"storey-ground","name":"Erdgeschoss","elevation":0.0,"height":3.0},{"id":"storey-upper","name":"Obergeschoss","elevation":3.0,"height":3.0}]}"#,
    );

    let outcome = accept(
        &fixture,
        &ProjectChange::MoveToStoreys {
            entity_ids: vec!["slab-001".to_string()],
            storeys: vec!["storey-upper".to_string()],
            copy: true,
        },
    );

    assert_eq!(
        changed_paths(&outcome),
        ["objects/slab-002/object.json", "id-counters.json"]
    );
    let copy = record(&fixture, "objects/slab-002/object.json");
    assert_eq!(copy["references"]["baseStorey"], json!("storey-upper"));
    assert_eq!(copy["parameters"]["baseOffset"], json!(0.1));
    assert_eq!(
        record(&fixture, SLAB_001)["references"]["baseStorey"],
        json!("storey-ground")
    );
}

#[test]
fn a_slab_moved_to_another_storey_changes_only_its_base_storey() {
    let fixture = project_with_a_slab();
    fixture.write(
        "storeys.json",
        r#"{"recordSchemaVersion":1,"type":"storeyCollection","storeys":[{"id":"storey-ground","name":"Erdgeschoss","elevation":0.0,"height":3.0},{"id":"storey-upper","name":"Obergeschoss","elevation":3.0,"height":3.0}]}"#,
    );
    let before = record(&fixture, SLAB_001);

    let outcome = accept(
        &fixture,
        &ProjectChange::MoveToStoreys {
            entity_ids: vec!["slab-001".to_string()],
            storeys: vec!["storey-upper".to_string()],
            copy: false,
        },
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    let mut expected = before;
    expected["references"]["baseStorey"] = json!("storey-upper");
    assert_eq!(record(&fixture, SLAB_001), expected);
}

#[test]
fn deleting_a_slab_removes_its_record_and_the_project_stays_valid() {
    let fixture = project_with_a_slab();

    let outcome = accept(
        &fixture,
        &ProjectChange::DeleteObjects(vec!["slab-001".to_string()]),
    );

    assert_eq!(changed_paths(&outcome)[0], SLAB_001);
    assert!(!fixture.path().join(SLAB_001).exists());
    let snapshot = load_project(fixture.path()).unwrap();
    assert!(validate_project(&snapshot).is_success());
}
