//! Gesperrter Layer (#171) at Seam A (ADR 0001): a Layer may be `locked`, which is open
//! without the field, and „Änderung anwenden“ blocks every change to a 3D Object on a
//! locked Layer, except Wiederherstellen, CAD-Attribute ergänzen and Attribute ändern, and
//! except a change of nothing but its `references.connections`.

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, NewWall, ParameterSetting,
    ParameterValue, ProjectChange, ValidationSeverity, WallConnections, WallEnd, WallEndRef,
    apply_change, create_project, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// „Wand“ open, „Tragwerk“ locked and „Möbel“ without the field.
const LAYERS: &str = r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true },
    { "id": "layer-002", "name": "Tragwerk", "visible": true, "locked": true },
    { "id": "layer-003", "name": "Möbel", "visible": true }
  ]
}
"#;

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn a_layer_without_locked_is_open_and_locked_must_be_true_or_false() {
    let fixture = ProjectFixture::new();
    fixture.write("cad/layers.json", LAYERS);
    assert_eq!(errors(&fixture), Vec::<String>::new());

    fixture.write(
        "cad/layers.json",
        LAYERS.replace(r#""locked": true"#, r#""locked": "ja""#),
    );

    assert_eq!(
        errors(&fixture),
        ["Layer layer-002 locked must be true or false"]
    );
}

// --- The lock in „Änderung anwenden“ -----------------------------------------------------

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn switch(key: &str, value: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(value)),
    }
}

/// „Wand anlegen“ from `start` to `end` on the Layer `layer`, of the Building Material
/// `material-001` (Beton), with `connections`.
fn new_wall(
    start: [f64; 2],
    end: [f64; 2],
    layer: &str,
    connections: WallConnections,
) -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
            text("materialRef", "material-001"),
            text("layerRef", layer),
        ],
        connections,
    })
}

/// „Attribute ändern“ of the entry `id` with `settings`.
fn change_attribute(id: &str, settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
        id: id.to_string(),
        settings,
    }])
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

/// The errors that blocked `outcome`.
fn blocked(outcome: &ChangeOutcome) -> Vec<String> {
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

/// A new project with the Layer „Tragwerk“ (`layer-002`) beside „Wand“ (`layer-001`), and a
/// corner: `wall-001` on „Wand“ from (0, 0) to (4, 0), `wall-002` on „Tragwerk“ from its end
/// up to (4, 3), connected to it. „Tragwerk“ is still open.
fn project_with_a_corner() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    accept(
        &fixture,
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![text("name", "Tragwerk"), switch("visible", true)],
        }]),
    );
    accept(
        &fixture,
        &new_wall(
            [0.0, 0.0],
            [4.0, 0.0],
            "layer-001",
            WallConnections::default(),
        ),
    );
    accept(
        &fixture,
        &new_wall(
            [4.0, 0.0],
            [4.0, 3.0],
            "layer-002",
            WallConnections {
                start: vec![WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                }],
                ..WallConnections::default()
            },
        ),
    );
    fixture
}

/// „Tragwerk“ locked, through „Attribute ändern“, which a lock never blocks.
fn lock_tragwerk(fixture: &ProjectFixture) {
    accept(
        fixture,
        &change_attribute("layer-002", vec![switch("locked", true)]),
    );
}

#[test]
fn moving_a_wall_on_a_locked_layer_is_blocked_with_the_wall_and_the_layer_named() {
    let fixture = project_with_a_corner();
    lock_tragwerk(&fixture);
    let before = read(&fixture, WALL_002);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::MoveObjects {
            entity_ids: vec!["wall-002".to_string()],
            offset: [1.0, 0.0],
        },
    )
    .unwrap();

    assert_eq!(
        blocked(&outcome),
        ["Die Wand wall-002 liegt auf dem gesperrten Layer „Tragwerk“"]
    );
    assert_eq!(read(&fixture, WALL_002), before);
}

#[test]
fn offsetting_a_wall_whose_neighbour_on_a_locked_layer_would_follow_is_blocked() {
    let fixture = project_with_a_corner();
    lock_tragwerk(&fixture);
    let before = [WALL_001, WALL_002].map(|path| read(&fixture, path));

    // wall-002 is connected at the corner and would follow to y = 0.5.
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::OffsetWall {
            wall_id: "wall-001".to_string(),
            distance: 0.5,
        },
    )
    .unwrap();

    assert_eq!(
        blocked(&outcome),
        ["Die Wand wall-002 liegt auf dem gesperrten Layer „Tragwerk“"]
    );
    assert_eq!(
        [WALL_001, WALL_002].map(|path| read(&fixture, path)),
        before
    );
}

#[test]
fn deleting_a_wall_connected_to_a_locked_wall_is_allowed_and_dissolves_the_connection() {
    let fixture = project_with_a_corner();
    lock_tragwerk(&fixture);
    assert!(read(&fixture, WALL_002).contains("connections"));

    accept(
        &fixture,
        &ProjectChange::DeleteObjects(vec!["wall-001".to_string()]),
    );

    assert!(!fixture.path().join(WALL_001).exists());
    let locked: serde_json::Value = serde_json::from_str(&read(&fixture, WALL_002)).unwrap();
    assert_eq!(locked["references"].get("connections"), None);
    assert_eq!(
        locked["placement"]["axis"],
        serde_json::json!([[4.0, 0.0, 0.0], [4.0, 3.0, 0.0]])
    );
}

#[test]
fn deleting_a_locked_wall_is_blocked() {
    let fixture = project_with_a_corner();
    lock_tragwerk(&fixture);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::DeleteObjects(vec!["wall-002".to_string()]),
    )
    .unwrap();

    assert_eq!(
        blocked(&outcome),
        ["Die Wand wall-002 liegt auf dem gesperrten Layer „Tragwerk“"]
    );
    assert!(fixture.path().join(WALL_002).exists());
}

#[test]
fn a_new_wall_on_a_locked_layer_is_not_created() {
    let fixture = project_with_a_corner();
    lock_tragwerk(&fixture);

    let outcome = apply_change(
        fixture.path(),
        &new_wall(
            [0.0, 3.0],
            [4.0, 3.0],
            "layer-002",
            WallConnections::default(),
        ),
    )
    .unwrap();

    assert_eq!(
        blocked(&outcome),
        ["Die Wand wall-003 liegt auf dem gesperrten Layer „Tragwerk“"]
    );
    assert!(!fixture.path().join("objects/wall-003").exists());
}

#[test]
fn putting_a_wall_on_a_locked_layer_is_blocked() {
    let fixture = project_with_a_corner();
    lock_tragwerk(&fixture);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![text("layerRef", "layer-002")],
        },
    )
    .unwrap();

    assert_eq!(
        blocked(&outcome),
        ["Die Wand wall-001 liegt auf dem gesperrten Layer „Tragwerk“"]
    );
}

#[test]
fn rueckgaengig_brings_back_a_wall_on_a_locked_layer() {
    let fixture = project_with_a_corner();
    let before = read(&fixture, WALL_002);
    let deletion = accept(
        &fixture,
        &ProjectChange::DeleteObjects(vec!["wall-002".to_string()]),
    );
    lock_tragwerk(&fixture);

    accept(&fixture, deletion.undo().unwrap());

    assert_eq!(read(&fixture, WALL_002), before);
}

#[test]
fn attribute_changes_stay_allowed_unlocking_too_and_then_the_wall_moves_again() {
    let fixture = project_with_a_corner();
    lock_tragwerk(&fixture);

    // The Building Material of the locked wall.
    accept(
        &fixture,
        &change_attribute(
            "material-001",
            vec![ParameterSetting::number("priority", 900.0)],
        ),
    );
    accept(
        &fixture,
        &change_attribute("layer-002", vec![switch("locked", false)]),
    );

    accept(
        &fixture,
        &ProjectChange::MoveObjects {
            entity_ids: vec!["wall-002".to_string()],
            offset: [0.0, 1.0],
        },
    );
}
