//! Der Standardsatz an Fenster- und Türtypen (#346): ein neues Projekt bringt drei Fenstertypen
//! F01–F03 und drei Türtypen T01–T03 mit, als Daten; ein bestehendes Projekt bekommt sie nicht
//! von selbst. At Seam A (ADR 0001).

use project_kernel::{
    ChangeStatus, NewDoor, NewWall, NewWindow, OpeningAnchor, ParameterSetting, ParameterValue,
    ProjectChange, ValidationSeverity, WallSide, apply_change, create_project,
    derive_opening_parameters, load_project, validate_project,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

fn read(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

/// The code and name of each entry of the file `path`, in its order.
fn codes_and_names(fixture: &ProjectFixture, path: &str) -> Vec<(String, String)> {
    read(fixture, path)["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["code"].as_str().unwrap().to_string(),
                entry["name"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn pairs(list: [(&str, &str); 3]) -> Vec<(String, String)> {
    list.map(|(code, name)| (code.to_string(), name.to_string()))
        .to_vec()
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn accepted(fixture: &ProjectFixture, change: ProjectChange) {
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
}

#[test]
fn a_new_project_brings_three_window_types_and_three_door_types() {
    let fixture = new_project();

    assert_eq!(
        codes_and_names(&fixture, "cad/window-types.json"),
        pairs([
            ("F01", "Holz-Metall 1-flüglig"),
            ("F02", "Holz-Metall 2-flüglig"),
            ("F03", "Festverglasung"),
        ])
    );
    assert_eq!(
        codes_and_names(&fixture, "cad/door-types.json"),
        pairs([
            ("T01", "Innentür 80/200"),
            ("T02", "Wohnungseingang 90/210"),
            ("T03", "Glastür"),
        ])
    );
    let ids: Vec<String> = read(&fixture, "cad/window-types.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        ids,
        ["window-type-001", "window-type-002", "window-type-003"]
    );
    let counters = &read(&fixture, "id-counters.json")["counters"];
    assert_eq!(counters["window-type"], 3);
    assert_eq!(counters["door-type"], 3);
    assert_eq!(errors(&fixture), Vec::<String>::new());
}

#[test]
fn every_type_of_the_standard_set_fits_a_window_or_door_and_a_window_takes_its_values() {
    let fixture = new_project();
    accepted(
        &fixture,
        ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [10.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    );
    for (index, distance) in [1.5, 3.5, 5.5].into_iter().enumerate() {
        accepted(
            &fixture,
            ProjectChange::CreateWindow(NewWindow {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![
                    ParameterSetting::number("width", 1.4),
                    ParameterSetting::number("height", 1.2),
                    ParameterSetting::number("sillHeight", 0.9),
                    ParameterSetting {
                        key: "typeRef".to_string(),
                        value: Some(ParameterValue::Text(format!("window-type-00{}", index + 1))),
                    },
                ],
            }),
        );
    }
    for (index, distance) in [7.0, 7.8, 8.6].into_iter().enumerate() {
        accepted(
            &fixture,
            ProjectChange::CreateDoor(NewDoor {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                hinge_side: WallSide::Left,
                swing_side: WallSide::Left,
                parameters: vec![
                    ParameterSetting::number("width", 0.5),
                    ParameterSetting {
                        key: "typeRef".to_string(),
                        value: Some(ParameterValue::Text(format!("door-type-00{}", index + 1))),
                    },
                ],
            }),
        );
    }

    assert_eq!(errors(&fixture), Vec::<String>::new());
    let snapshot = load_project(fixture.path()).unwrap();
    let openings = derive_opening_parameters(&snapshot);
    let window = |id: &str| {
        openings
            .iter()
            .find(|opening| opening.entity_id() == id)
            .and_then(|opening| opening.window())
            .unwrap()
    };
    // F01: one tilt-and-turn sash; F02: two fields side by side; F03: one fixed field.
    let operations = |id: &str| -> Vec<String> {
        window(id)
            .division()
            .map(|division| {
                division
                    .fields()
                    .iter()
                    .flatten()
                    .map(|field| format!("{:?}", field.operation()))
                    .collect()
            })
            .unwrap_or_default()
    };
    assert_eq!(operations("window-001"), ["TiltTurn"]);
    assert_eq!(operations("window-002").len(), 2);
    assert_eq!(operations("window-003"), ["Fixed"]);
}

#[test]
fn an_existing_project_does_not_get_the_types_when_it_opens() {
    // A project from M5 so far: the standard set of M3 without types.
    let fixture = new_project();
    std::fs::remove_file(fixture.path().join("cad/window-types.json")).unwrap();
    std::fs::remove_file(fixture.path().join("cad/door-types.json")).unwrap();
    let mut counters = read(&fixture, "id-counters.json");
    for key in ["window-type", "door-type"] {
        counters["counters"]
            .as_object_mut()
            .unwrap()
            .shift_remove(key);
    }
    fixture.write(
        "id-counters.json",
        serde_json::to_string_pretty(&counters).unwrap() + "\n",
    );
    let before = fixture.files();

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), before);
}

#[test]
fn a_project_from_m2_without_any_cad_file_gets_the_standard_set_but_no_types() {
    let fixture = ProjectFixture::empty_folder("Altbau");
    fixture.write(
        "project.json",
        include_str!("../../../fixtures/minimal-valid-project/project.json"),
    );
    fixture.write(
        "storeys.json",
        include_str!("../../../fixtures/minimal-valid-project/storeys.json"),
    );

    apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert!(fixture.path().join("cad/layers.json").exists());
    assert!(!fixture.path().join("cad/window-types.json").exists());
    assert!(!fixture.path().join("cad/door-types.json").exists());
    assert!(
        read(&fixture, "id-counters.json")["counters"]
            .get("window-type")
            .is_none()
    );
}
