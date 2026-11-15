//! Typwerte überschreiben, in den Typ übernehmen, zurücksetzen, als Typ speichern (#345,
//! ADR 0015): a window or door with a type overrides a value of it by having the field in its
//! own file; „In Typ übernehmen“ moves the value into the type, „Auf Typ zurücksetzen“ removes
//! the field from the file, „Als Typ speichern“ makes a new type of the values of the window.
//! At Seam A (ADR 0001).

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewDoor, NewWall, NewWindow, OpeningAnchor, OpeningTypeSave,
    OpeningTypeValue, ParameterSetting, ParameterValue, ProjectChange, ProjectKernelError,
    ValueOrigin, WallSide, apply_change, load_project, object_parameters, parameter_origins,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `change` applied to `fixture`, which must be accepted.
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

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn json(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

/// The empty project with the wall `wall-001` from (0, 0) to (6, 0), 0.24 m thick and 2.8 m
/// high, the windows `window-001` (centre at 1.5 m) and `window-002` (at 4.5 m), each
/// 1.2 × 1.4 m, 0.8 m above the floor of the wall, both of the Window Type `window-type-001`
/// „F01 Holz-Metall“ with a frame 9 cm wide and 8 cm deep, a glazing 44 mm thick and an
/// outside sill of 10 cm projection.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "cad/window-types.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001",
      "code": "F01",
      "name": "Holz-Metall",
      "values": {
        "frame": { "width": 0.09, "depth": 0.08 },
        "glazing": { "thickness": 0.044 },
        "sillExterior": { "projection": 0.1 }
      }
    }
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
    for distance in [1.5, 4.5] {
        accepted(
            &fixture,
            ProjectChange::CreateWindow(NewWindow {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![
                    ParameterSetting::number("width", 1.2),
                    ParameterSetting::number("height", 1.4),
                    ParameterSetting::number("sillHeight", 0.8),
                    text("typeRef", "window-type-001"),
                ],
            }),
        );
    }
    fixture
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn switch(key: &str, on: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(on)),
    }
}

/// „Einstellungen ändern“ of `window-001` with `settings`.
fn change_window(settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["window-001".to_string()],
        settings,
    }
}

/// The value of the parameter `key` of the window `id` in `fixture`.
fn value_of(fixture: &ProjectFixture, id: &str, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, id)
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of the window"))
        .value
}

fn value(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    value_of(fixture, "window-001", key)
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

/// `parameters` of the record of `window-001` in `fixture`.
fn own_parameters(fixture: &ProjectFixture) -> serde_json::Value {
    json(fixture, "objects/wall-001/window-001.json")["parameters"].clone()
}

#[test]
fn switching_off_a_sill_the_type_has_overrides_it_at_the_window() {
    let fixture = project();
    let types = read(&fixture, "cad/window-types.json");

    let outcome = accepted(&fixture, change_window(vec![switch("sillExterior", false)]));

    assert_eq!(
        value(&fixture, "sillExterior"),
        Some(ParameterValue::Switch(false))
    );
    assert_eq!(
        own_parameters(&fixture)["sillExterior"],
        serde_json::Value::Null
    );
    assert!(own_parameters(&fixture).get("sillExterior").is_some());
    assert_eq!(outcome.changed_records().len(), 1);
    assert_eq!(read(&fixture, "cad/window-types.json"), types);
    // The other window keeps the sill of the type.
    assert_eq!(
        value_of(&fixture, "window-002", "sillExterior"),
        Some(ParameterValue::Switch(true))
    );
}

#[test]
fn a_value_of_a_sill_the_type_switches_on_is_written_into_the_file_of_the_window() {
    let fixture = project();

    accepted(
        &fixture,
        change_window(vec![ParameterSetting::number(
            "sillExterior.thickness",
            0.04,
        )]),
    );

    assert_eq!(
        own_parameters(&fixture)["sillExterior"],
        serde_json::json!({ "thickness": 0.04 })
    );
    assert_eq!(value(&fixture, "sillExterior.thickness"), number(0.04));
    assert_eq!(value(&fixture, "sillExterior.projection"), number(0.1));
}

/// Where the values of the type of the window `id` in `fixture` come from, by key.
fn origins(fixture: &ProjectFixture, id: &str) -> Vec<(String, ValueOrigin)> {
    let snapshot = load_project(fixture.path()).unwrap();
    parameter_origins(&snapshot, id).unwrap()
}

fn origin(fixture: &ProjectFixture, key: &str) -> Option<ValueOrigin> {
    origins(fixture, "window-001")
        .into_iter()
        .find(|(of, _)| of == key)
        .map(|(_, origin)| origin)
}

#[test]
fn the_parameters_say_for_each_value_of_the_type_whether_it_comes_from_the_type_or_is_overridden() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![
            ParameterSetting::number("frame.depth", 0.1),
            switch("sillExterior", false),
            switch("sillInterior", true),
        ]),
    );

    assert_eq!(origin(&fixture, "frame.depth"), Some(ValueOrigin::Override));
    assert_eq!(origin(&fixture, "frame.width"), Some(ValueOrigin::Type));
    assert_eq!(origin(&fixture, "glazing.panes"), Some(ValueOrigin::Type));
    // A sill the type has, off at the window, and one it lacks, on at the window.
    assert_eq!(
        origin(&fixture, "sillExterior"),
        Some(ValueOrigin::Override)
    );
    assert_eq!(
        origin(&fixture, "sillInterior"),
        Some(ValueOrigin::Override)
    );
    assert_eq!(
        origin(&fixture, "sillInterior.thickness"),
        Some(ValueOrigin::Type)
    );
    // Position, size, side and height are no values of a type.
    for key in ["width", "sillHeight", "exteriorSide", "layerRef", "typeRef"] {
        assert_eq!(origin(&fixture, key), None, "{key}");
    }
    // The other window takes all of them from the type.
    let other = origins(&fixture, "window-002");
    assert!(!other.is_empty());
    assert!(other.iter().all(|(_, origin)| *origin == ValueOrigin::Type));
}

#[test]
fn a_window_without_a_type_has_no_value_from_a_type() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![ParameterSetting {
            key: "typeRef".to_string(),
            value: None,
        }]),
    );

    assert_eq!(origins(&fixture, "window-001"), []);
}

fn type_value(key: &str) -> OpeningTypeValue {
    OpeningTypeValue {
        entity_id: "window-001".to_string(),
        key: key.to_string(),
    }
}

/// The paths of the files `outcome` changed, with slashes.
fn paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

fn invalid_reason(fixture: &ProjectFixture, change: ProjectChange) -> String {
    match apply_change(fixture.path(), &change).unwrap_err() {
        ProjectKernelError::InvalidChange { reason } => reason,
        other => panic!("expected an invalid change, got {other:?}"),
    }
}

#[test]
fn reset_to_type_removes_the_field_from_the_file_of_the_window() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![
            ParameterSetting::number("frame.depth", 0.1),
            switch("sillExterior", false),
        ]),
    );
    let types = read(&fixture, "cad/window-types.json");

    let outcome = accepted(
        &fixture,
        ProjectChange::ResetToType(type_value("frame.depth")),
    );

    assert_eq!(paths(&outcome), ["objects/wall-001/window-001.json"]);
    // The frame object, empty without the depth, goes with it.
    assert!(own_parameters(&fixture).get("frame").is_none());
    assert_eq!(value(&fixture, "frame.depth"), number(0.08));
    assert_eq!(origin(&fixture, "frame.depth"), Some(ValueOrigin::Type));

    accepted(
        &fixture,
        ProjectChange::ResetToType(type_value("sillExterior")),
    );

    assert!(own_parameters(&fixture).get("sillExterior").is_none());
    assert_eq!(
        value(&fixture, "sillExterior"),
        Some(ParameterValue::Switch(true))
    );
    assert_eq!(read(&fixture, "cad/window-types.json"), types);
}

/// The values of `window-type-001` in `fixture`.
fn type_values(fixture: &ProjectFixture) -> serde_json::Value {
    json(fixture, "cad/window-types.json")["entries"][0]["values"].clone()
}

#[test]
fn take_into_type_moves_the_value_into_the_type_and_out_of_the_window_in_one_change() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![
            ParameterSetting::number("frame.depth", 0.1),
            ParameterSetting::number("glazing.thickness", 0.05),
        ]),
    );

    let outcome = accepted(
        &fixture,
        ProjectChange::TakeIntoType(type_value("frame.depth")),
    );

    assert_eq!(
        paths(&outcome),
        ["cad/window-types.json", "objects/wall-001/window-001.json"]
    );
    assert_eq!(
        type_values(&fixture)["frame"],
        serde_json::json!({ "width": 0.09, "depth": 0.1 })
    );
    assert!(own_parameters(&fixture).get("frame").is_none());
    assert_eq!(own_parameters(&fixture)["glazing"]["thickness"], 0.05);
    // Every window of the type that does not override it gets the value.
    assert_eq!(value(&fixture, "frame.depth"), number(0.1));
    assert_eq!(value_of(&fixture, "window-002", "frame.depth"), number(0.1));
    assert_eq!(
        value_of(&fixture, "window-002", "glazing.thickness"),
        number(0.044)
    );
}

#[test]
fn a_sill_switched_off_at_the_window_taken_into_the_type_switches_it_off_for_all() {
    let fixture = project();
    accepted(&fixture, change_window(vec![switch("sillExterior", false)]));

    accepted(
        &fixture,
        ProjectChange::TakeIntoType(type_value("sillExterior")),
    );

    assert!(type_values(&fixture).get("sillExterior").is_none());
    assert!(own_parameters(&fixture).get("sillExterior").is_none());
    assert_eq!(
        value_of(&fixture, "window-002", "sillExterior"),
        Some(ParameterValue::Switch(false))
    );
}

#[test]
fn a_value_that_does_not_apply_to_the_type_is_not_taken_into_it() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![
            switch("sillInterior", true),
            ParameterSetting::number("sillInterior.thickness", 0.04),
        ]),
    );

    assert_eq!(
        invalid_reason(
            &fixture,
            ProjectChange::TakeIntoType(type_value("sillInterior.thickness"))
        ),
        "sillInterior.thickness does not apply to Window Type window-type-001"
    );
}

/// All values of the parameter list of the window `id` in `fixture`.
fn all_values(fixture: &ProjectFixture, id: &str) -> Vec<ParameterSetting> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, id)
        .unwrap()
        .into_iter()
        .filter(|setting| setting.key != "typeRef")
        .collect()
}

#[test]
fn save_as_type_makes_a_type_with_the_next_code_of_the_values_of_the_window_and_empties_it() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![
            ParameterSetting::number("frame.depth", 0.1),
            switch("sillExterior", false),
            switch("sillInterior", true),
        ]),
    );
    let before = all_values(&fixture, "window-001");

    let outcome = accepted(
        &fixture,
        ProjectChange::SaveAsType(OpeningTypeSave {
            entity_id: "window-001".to_string(),
            name: "Alu".to_string(),
        }),
    );

    assert_eq!(outcome.new_entity_ids(), ["window-type-002"]);
    assert_eq!(
        paths(&outcome),
        [
            "cad/window-types.json",
            "objects/wall-001/window-001.json",
            "id-counters.json"
        ]
    );
    let entry = &json(&fixture, "cad/window-types.json")["entries"][1];
    assert_eq!(
        *entry,
        serde_json::json!({
            "id": "window-type-002",
            "code": "F02",
            "name": "Alu",
            "values": {
                "frame": { "depth": 0.1, "width": 0.09 },
                "glazing": { "thickness": 0.044 },
                "sillInterior": {}
            }
        })
    );
    let record = json(&fixture, "objects/wall-001/window-001.json");
    assert_eq!(record["references"]["typeRef"], "window-type-002");
    for key in ["frame", "glazing", "sillInterior", "sillExterior"] {
        assert!(record["parameters"].get(key).is_none(), "{key} in {record}");
    }
    // It looks as before.
    assert_eq!(all_values(&fixture, "window-001"), before);
}

#[test]
fn a_window_that_loses_its_type_keeps_a_sill_it_switched_off_without_a_null() {
    let fixture = project();
    accepted(&fixture, change_window(vec![switch("sillExterior", false)]));

    accepted(
        &fixture,
        change_window(vec![ParameterSetting {
            key: "typeRef".to_string(),
            value: None,
        }]),
    );

    assert!(own_parameters(&fixture).get("sillExterior").is_none());
    assert_eq!(
        value(&fixture, "sillExterior"),
        Some(ParameterValue::Switch(false))
    );
    assert_eq!(own_parameters(&fixture)["frame"]["depth"], 0.08);
}

#[test]
fn a_door_is_saved_as_a_door_type_and_overrides_and_resets_a_value_of_it() {
    let fixture = project();
    accepted(
        &fixture,
        ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 3.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: vec![ParameterSetting::number("leaf.thickness", 0.065)],
        }),
    );

    let outcome = accepted(
        &fixture,
        ProjectChange::SaveAsType(OpeningTypeSave {
            entity_id: "door-001".to_string(),
            name: "Wohnungseingang".to_string(),
        }),
    );
    accepted(
        &fixture,
        ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["door-001".to_string()],
            settings: vec![ParameterSetting::number("leaf.thickness", 0.04)],
        },
    );
    accepted(
        &fixture,
        ProjectChange::ResetToType(OpeningTypeValue {
            entity_id: "door-001".to_string(),
            key: "leaf.thickness".to_string(),
        }),
    );

    assert_eq!(outcome.new_entity_ids(), ["door-type-001"]);
    let entry = &json(&fixture, "cad/door-types.json")["entries"][0];
    assert_eq!(entry["code"], "T01");
    assert_eq!(entry["values"]["leaf"]["thickness"], 0.065);
    let record = json(&fixture, "objects/wall-001/door-001.json");
    assert!(record["parameters"].get("leaf").is_none(), "{record}");
    assert_eq!(
        value_of(&fixture, "door-001", "leaf.thickness"),
        number(0.065)
    );
}

#[test]
fn only_a_value_of_the_type_of_a_window_with_a_type_is_reset() {
    let fixture = project();

    assert_eq!(
        invalid_reason(&fixture, ProjectChange::ResetToType(type_value("width"))),
        "width is no value of a Window Type"
    );
    accepted(
        &fixture,
        change_window(vec![ParameterSetting {
            key: "typeRef".to_string(),
            value: None,
        }]),
    );
    assert_eq!(
        invalid_reason(
            &fixture,
            ProjectChange::ResetToType(type_value("frame.depth"))
        ),
        "window-001 has no type"
    );
}
