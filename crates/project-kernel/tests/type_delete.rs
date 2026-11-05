//! Benutzten Typ löschen (#346): Löscht „Attribute ändern“ einen Fenster- oder Türtyp, den
//! Fenster oder Türen nennen, bekommen sie die Werte des Typs in ihre Datei und verlieren
//! `typeRef`, in derselben Änderung; nichts geht kaputt. At Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, NewDoor, NewWall, NewWindow,
    OpeningAnchor, ParameterSetting, ParameterValue, ProjectChange, ValidationSeverity, WallSide,
    apply_change, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn accepted(fixture: &ProjectFixture, change: ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

fn read(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn give_type(fixture: &ProjectFixture, id: &str, type_id: &str) {
    accepted(
        fixture,
        ProjectChange::ChangeObjectParameters {
            entity_ids: vec![id.to_string()],
            settings: vec![text("typeRef", type_id)],
        },
    );
}

/// The wall `wall-001`, the windows `window-001` and `window-002` and the door `door-001` in
/// it, the Window Type `window-type-001` „F01“ (frame 9 × 8 cm, glazing 44 mm) and the Door
/// Type `door-type-001` „T01“ (leaf 65 mm); all three name their type. `window-002` has a
/// frame 7 cm wide of its own.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "cad/window-types.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001", "code": "F01", "name": "Holz-Metall",
      "values": { "frame": { "width": 0.09, "depth": 0.08 }, "glazing": { "thickness": 0.044 } }
    }
  ]
}
"#,
    );
    fixture.write(
        "cad/door-types.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "door-type-001", "code": "T01", "name": "Innentür", "values": { "leaf": { "thickness": 0.065 } } }
  ]
}
"#,
    );
    accepted(
        &fixture,
        ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [6.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    );
    for distance in [1.5, 3.5] {
        accepted(
            &fixture,
            ProjectChange::CreateWindow(NewWindow {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![
                    ParameterSetting::number("width", 1.0),
                    ParameterSetting::number("height", 1.2),
                    ParameterSetting::number("sillHeight", 0.9),
                ],
            }),
        );
    }
    accepted(
        &fixture,
        ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 5.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: vec![ParameterSetting::number("width", 0.9)],
        }),
    );
    give_type(&fixture, "window-001", "window-type-001");
    give_type(&fixture, "window-002", "window-type-001");
    give_type(&fixture, "door-001", "door-type-001");
    accepted(
        &fixture,
        ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["window-002".to_string()],
            settings: vec![ParameterSetting::number("frame.width", 0.07)],
        },
    );
    fixture
}

fn delete(id: &str) -> ProjectChange {
    ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Delete { id: id.to_string() }])
}

fn sorted_paths(outcome: &ChangeOutcome) -> Vec<String> {
    let mut paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect();
    paths.sort();
    paths
}

#[test]
fn deleting_a_used_window_type_writes_its_values_into_each_window_and_removes_typeref() {
    let fixture = project();

    let outcome = accepted(&fixture, delete("window-type-001"));

    // One change, one entry per file: the type and each window; not the door or the wall.
    assert_eq!(
        sorted_paths(&outcome),
        [
            "cad/window-types.json",
            "id-counters.json",
            "objects/wall-001/window-001.json",
            "objects/wall-001/window-002.json",
        ]
    );
    let first = read(&fixture, "objects/wall-001/window-001.json");
    assert!(first["references"].get("typeRef").is_none(), "{first}");
    assert_eq!(first["parameters"]["frame"]["width"], 0.09);
    assert_eq!(first["parameters"]["frame"]["depth"], 0.08);
    assert_eq!(first["parameters"]["glazing"]["thickness"], 0.044);
    // The value the window had itself wins; the rest comes from the type.
    let second = read(&fixture, "objects/wall-001/window-002.json");
    assert!(second["references"].get("typeRef").is_none(), "{second}");
    assert_eq!(second["parameters"]["frame"]["width"], 0.07);
    assert_eq!(second["parameters"]["frame"]["depth"], 0.08);
    // The door names another type and keeps it.
    let door = read(&fixture, "objects/wall-001/door-001.json");
    assert_eq!(door["references"]["typeRef"], "door-type-001");
    assert_eq!(
        read(&fixture, "cad/window-types.json")["entries"],
        serde_json::json!([])
    );
    let report = validate_project(&load_project(fixture.path()).unwrap());
    assert_eq!(
        report
            .diagnostics_of(ValidationSeverity::Error)
            .map(|diagnostic| diagnostic.message().to_string())
            .collect::<Vec<_>>(),
        Vec::<String>::new()
    );
}

#[test]
fn deleting_a_used_door_type_does_the_same_for_its_doors() {
    let fixture = project();

    accepted(&fixture, delete("door-type-001"));

    let door = read(&fixture, "objects/wall-001/door-001.json");
    assert!(door["references"].get("typeRef").is_none(), "{door}");
    assert_eq!(door["parameters"]["leaf"]["thickness"], 0.065);
    let window = read(&fixture, "objects/wall-001/window-001.json");
    assert_eq!(window["references"]["typeRef"], "window-type-001");
}

#[test]
fn deleting_an_unused_type_changes_only_its_file() {
    let fixture = project();
    accepted(
        &fixture,
        ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::WindowType,
            settings: vec![text("name", "Leer")],
        }]),
    );

    let outcome = accepted(&fixture, delete("window-type-002"));

    assert_eq!(sorted_paths(&outcome), ["cad/window-types.json"]);
}
