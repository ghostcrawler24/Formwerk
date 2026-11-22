//! Fenster- und Türtypen (#344): two kinds of CAD Attributes, `cad/window-types.json` and
//! `cad/door-types.json`, whose entries hold a code, a name and the values of a window or a
//! door without its position, size, side and height; a window or door that names one in
//! `references.typeRef` takes from it every value its own record lacks. At Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, NewDoor, NewWall, NewWindow,
    OpeningAnchor, OpeningParameters, ParameterSetting, ParameterValue, ProjectChange,
    ProjectKernelError, ValidationSeverity, WallSide, apply_change, cad_attribute_parameter_list,
    cad_attribute_usages, derive_opening_parameters, derive_wall_parameters, load_project,
    new_cad_attribute_values, object_parameters, validate_project,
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

/// „Attribute ändern“ that creates an entry of `kind` with the values of a new one.
fn create_new(fixture: &ProjectFixture, kind: CadAttributeKind) -> ChangeOutcome {
    let snapshot = load_project(fixture.path()).unwrap();
    accepted(
        fixture,
        ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Create {
            kind,
            settings: new_cad_attribute_values(&snapshot, kind),
        }]),
    )
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn keys(kind: CadAttributeKind) -> Vec<String> {
    cad_attribute_parameter_list(kind)
        .into_iter()
        .map(|parameter| parameter.key)
        .collect()
}

#[test]
fn a_type_has_a_code_a_name_and_the_values_of_its_kind_without_position_size_side_and_height() {
    let window = keys(CadAttributeKind::WindowType);
    let door = keys(CadAttributeKind::DoorType);

    assert_eq!(window[..2], ["code", "name"]);
    assert_eq!(door[..2], ["code", "name"]);
    for key in [
        "windowKind",
        "frame.sides",
        "frame.width",
        "frame.depth",
        "frame.materialRef",
        "glazing.thickness",
        "glazing.panes",
        "sillInterior",
        "sillExterior.projection",
    ] {
        assert!(
            window.iter().any(|field| field == key),
            "{key} in {window:?}"
        );
    }
    for key in ["leaf.thickness", "doorFrame.width", "doorFrame.materialRef"] {
        assert!(door.iter().any(|field| field == key), "{key} in {door:?}");
    }
    // Lage, Maße, Seite und Höhe stay with the window or door, and what is computed.
    for key in [
        "width",
        "height",
        "installationGap",
        "frameWidth",
        "sillHeight",
        "exteriorSide",
        "insetReference",
        "insetOffset",
        "layerRef",
        "typeRef",
    ] {
        assert!(
            !window.iter().any(|field| field == key),
            "{key} in {window:?}"
        );
    }
    for key in [
        "width",
        "clearWidth",
        "thresholdHeight",
        "hingeSide",
        "swingSide",
        "handing",
        "layerRef",
        "typeRef",
    ] {
        assert!(!door.iter().any(|field| field == key), "{key} in {door:?}");
    }
}

#[test]
fn a_new_type_gets_the_next_code_after_the_highest_of_the_pattern_and_its_values() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "cad/window-types.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "window-type-001", "code": "F01", "name": "Holz", "values": {} },
    { "id": "window-type-002", "code": "F07", "name": "Alu", "values": {} },
    { "id": "window-type-003", "code": "Sonder", "name": "Sonder", "values": {} }
  ]
}
"#,
    );

    let window = create_new(&fixture, CadAttributeKind::WindowType);
    let door = create_new(&fixture, CadAttributeKind::DoorType);

    assert_eq!(window.new_entity_ids(), ["window-type-004"]);
    let snapshot = load_project(fixture.path()).unwrap();
    let code = |id: &str| {
        snapshot
            .cad_attributes()
            .iter()
            .find(|entry| entry.id() == id)
            .and_then(|entry| entry.json().get("code"))
            .and_then(|code| code.as_str())
            .map(str::to_string)
    };
    // Gaps are not filled: after F07 comes F08, whatever F02 to F06.
    assert_eq!(code("window-type-004").as_deref(), Some("F08"));
    assert_eq!(door.new_entity_ids(), ["door-type-001"]);
    assert_eq!(
        read(&fixture, "cad/door-types.json"),
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "door-type-001",
      "code": "T01",
      "name": "Neuer Türtyp",
      "values": {
        "doorKind": "single",
        "leaf": {
          "kind": "plain",
          "thickness": 0.04
        },
        "undercut": 0.01,
        "handle": true,
        "doorFrame": {
          "kind": "block",
          "width": 0.05,
          "depth": 0.1
        },
        "swingSymbol": {
          "angle": 90.0,
          "arc": "solid"
        }
      }
    }
  ]
}
"#
    );
}

#[test]
fn new_types_without_a_code_get_the_next_ones_also_two_in_one_change() {
    let fixture = ProjectFixture::empty_project();
    let named = |name: &str| CadAttributeEdit::Create {
        kind: CadAttributeKind::WindowType,
        settings: vec![text("name", name)],
    };

    accepted(
        &fixture,
        ProjectChange::ChangeCadAttributes(vec![named("Holz"), named("Alu")]),
    );

    let snapshot = load_project(fixture.path()).unwrap();
    let codes: Vec<&str> = snapshot
        .cad_attributes()
        .iter()
        .filter_map(|entry| entry.json().get("code")?.as_str())
        .collect();
    assert_eq!(codes, ["F01", "F02"]);
    assert!(read(&fixture, "cad/window-types.json").contains(
        r#"      "id": "window-type-001",
      "code": "F01",
      "name": "Holz""#
    ));
}

/// The empty project with the wall `wall-001` from (0, 0) to (4, 0), 0.24 m thick and 2.8 m
/// high, the window `window-001` in it (centre at 2 m, 1.2 × 1.4 m, 0.8 m above the floor of
/// the wall), and the Window Type `window-type-001` „F01“ with a frame 9 cm wide and 8 cm
/// deep, a glazing 44 mm thick and an outside sill of 10 cm projection.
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
            end: [4.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    );
    accepted(
        &fixture,
        ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![
                ParameterSetting::number("width", 1.2),
                ParameterSetting::number("height", 1.4),
                ParameterSetting::number("sillHeight", 0.8),
            ],
        }),
    );
    fixture
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// „Einstellungen ändern“ of `window-001` with `settings`.
fn change_window(settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["window-001".to_string()],
        settings,
    }
}

/// The value of the parameter `key` of `window-001` in `fixture`.
fn value(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, "window-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of the window"))
        .value
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

/// The record of `window-001` in `fixture` as JSON.
fn window_record(fixture: &ProjectFixture) -> serde_json::Value {
    serde_json::from_str(&read(fixture, "objects/wall-001/window-001.json")).unwrap()
}

/// The typed opening parameters of the one window of `fixture`.
fn the_window(fixture: &ProjectFixture) -> OpeningParameters {
    let snapshot = load_project(fixture.path()).unwrap();
    let mut openings = derive_opening_parameters(&snapshot);
    assert_eq!(openings.len(), 1, "{openings:?}");
    openings.remove(0)
}

#[test]
fn a_window_given_a_type_takes_its_values_and_keeps_its_position_size_side_and_height() {
    let fixture = project();

    let outcome = accepted(
        &fixture,
        change_window(vec![text("typeRef", "window-type-001")]),
    );

    let paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(paths, ["objects/wall-001/window-001.json"]);
    let record = window_record(&fixture);
    assert_eq!(record["references"]["typeRef"], "window-type-001");
    let parameters = record["parameters"].as_object().unwrap();
    for key in [
        "windowKind",
        "frame",
        "glazing",
        "sillInterior",
        "sillExterior",
    ] {
        assert!(!parameters.contains_key(key), "{key} in {parameters:?}");
    }
    for key in ["opening", "sillHeight", "exteriorSide", "installationGap"] {
        assert!(parameters.contains_key(key), "{key} not in {parameters:?}");
    }
    // From the type, else the standard value of the field; the rough opening of the window.
    assert_eq!(value(&fixture, "frame.width"), number(0.09));
    assert_eq!(value(&fixture, "frame.depth"), number(0.08));
    assert_eq!(value(&fixture, "glazing.thickness"), number(0.044));
    assert_eq!(value(&fixture, "glazing.panes"), number(2.0));
    assert_eq!(
        value(&fixture, "sillExterior"),
        Some(ParameterValue::Switch(true))
    );
    assert_eq!(value(&fixture, "sillExterior.projection"), number(0.1));
    assert_eq!(value(&fixture, "sillExterior.thickness"), number(0.03));
    assert_eq!(
        value(&fixture, "typeRef"),
        Some(ParameterValue::Text("window-type-001".to_string()))
    );
    assert_eq!(value(&fixture, "width"), number(1.2));
    let window = the_window(&fixture);
    let parts = window.window().expect("a window has its parts");
    assert_eq!(parts.frame().map(|frame| frame.depth()), Some(0.08));
    assert_eq!(parts.frame().map(|frame| frame.widths()), Some([0.09; 4]));
    assert_eq!(
        parts.sill_exterior().map(|sill| sill.projection()),
        Some(0.1)
    );
}

#[test]
fn a_value_the_window_has_itself_wins_over_its_type() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![text("typeRef", "window-type-001")]),
    );

    accepted(
        &fixture,
        change_window(vec![ParameterSetting::number("frame.depth", 0.1)]),
    );

    assert_eq!(window_record(&fixture)["parameters"]["frame"]["depth"], 0.1);
    assert_eq!(value(&fixture, "frame.depth"), number(0.1));
    assert_eq!(value(&fixture, "frame.width"), number(0.09));
    let window = the_window(&fixture);
    let frame = window.window().and_then(|parts| parts.frame()).unwrap();
    assert_eq!((frame.depth(), frame.widths()[0]), (0.1, 0.09));
}

#[test]
fn a_door_given_a_door_type_takes_its_leaf_and_frame_and_keeps_its_sides() {
    let fixture = project();
    fixture.write(
        "cad/door-types.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "door-type-001", "code": "T01", "name": "Wohnungseingang",
      "values": { "leaf": { "thickness": 0.065 }, "doorFrame": { "width": 0.06 } }
    }
  ]
}
"#,
    );
    accepted(
        &fixture,
        ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 0.8,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Right,
            swing_side: WallSide::Left,
            parameters: vec![ParameterSetting::number("width", 1.0)],
        }),
    );

    accepted(
        &fixture,
        ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["door-001".to_string()],
            settings: vec![text("typeRef", "door-type-001")],
        },
    );

    let record: serde_json::Value =
        serde_json::from_str(&read(&fixture, "objects/wall-001/door-001.json")).unwrap();
    assert_eq!(record["references"]["typeRef"], "door-type-001");
    assert!(record["parameters"].get("leaf").is_none(), "{record}");
    assert_eq!(record["parameters"]["hingeSide"], "right");
    let snapshot = load_project(fixture.path()).unwrap();
    let door = derive_opening_parameters(&snapshot)
        .into_iter()
        .find(|opening| opening.entity_id() == "door-001")
        .unwrap();
    let parts = door.door().expect("a door has its parts");
    assert_eq!(parts.leaf().thickness(), 0.065);
    // The frame of the type, its depth the standard value; the side of the door.
    assert_eq!((parts.frame().width(), parts.frame().depth()), (0.06, 0.1));
    assert_eq!(parts.hinge_side(), WallSide::Right);
    assert_eq!(errors(&fixture), Vec::<String>::new());
}

#[test]
fn a_change_to_a_type_changes_only_its_file_and_the_cache_keys_of_its_windows_and_their_walls() {
    let fixture = project();
    accepted(
        &fixture,
        ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 3.4,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![ParameterSetting::number("width", 0.8)],
        }),
    );
    accepted(
        &fixture,
        change_window(vec![text("typeRef", "window-type-001")]),
    );
    let keys = |fixture: &ProjectFixture| {
        let snapshot = load_project(fixture.path()).unwrap();
        let openings: Vec<(String, String, f64)> = derive_opening_parameters(&snapshot)
            .into_iter()
            .map(|opening| {
                let depth = opening
                    .window()
                    .and_then(|parts| parts.frame())
                    .map_or(0.0, |frame| frame.depth());
                (
                    opening.entity_id().to_string(),
                    opening.metadata().cache_key().to_string(),
                    depth,
                )
            })
            .collect();
        let wall = derive_wall_parameters(&snapshot)[0]
            .metadata()
            .cache_key()
            .to_string();
        (openings, wall)
    };
    let (before, wall_before) = keys(&fixture);

    let outcome = accepted(
        &fixture,
        ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
            id: "window-type-001".to_string(),
            settings: vec![ParameterSetting::number("frame.depth", 0.12)],
        }]),
    );

    let paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(paths, ["cad/window-types.json"]);
    let (after, wall_after) = keys(&fixture);
    assert_eq!(after[0].0, "window-001");
    assert_ne!(after[0].1, before[0].1, "the window of the type");
    assert_eq!(after[0].2, 0.12);
    assert_eq!(after[1], before[1], "the window without type");
    assert_ne!(
        wall_after, wall_before,
        "the wall of the window of the type"
    );
}

#[test]
fn a_new_window_with_a_type_has_only_its_own_values_and_one_without_keeps_what_it_resolved_to() {
    let fixture = project();

    let outcome = accepted(
        &fixture,
        ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 3.4,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Right,
            // As the Werkzeug-Voreinstellungen send them: every value, the type among them.
            parameters: vec![
                ParameterSetting::number("width", 0.8),
                text("typeRef", "window-type-001"),
                ParameterSetting::number("frame.width", 0.07),
                ParameterSetting::number("glazing.thickness", 0.024),
            ],
        }),
    );

    assert_eq!(outcome.new_entity_ids(), ["window-002"]);
    let record: serde_json::Value =
        serde_json::from_str(&read(&fixture, "objects/wall-001/window-002.json")).unwrap();
    assert_eq!(record["references"]["typeRef"], "window-type-001");
    for key in [
        "windowKind",
        "frame",
        "glazing",
        "sillInterior",
        "sillExterior",
    ] {
        assert!(record["parameters"].get(key).is_none(), "{key} in {record}");
    }
    assert_eq!(record["parameters"]["exteriorSide"], "right");
    assert_eq!(record["parameters"]["opening"]["width"], 0.8);

    let without = ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["window-002".to_string()],
        settings: vec![ParameterSetting {
            key: "typeRef".to_string(),
            value: None,
        }],
    };
    accepted(&fixture, without);

    let record: serde_json::Value =
        serde_json::from_str(&read(&fixture, "objects/wall-001/window-002.json")).unwrap();
    assert!(record["references"].get("typeRef").is_none(), "{record}");
    assert_eq!(record["parameters"]["frame"]["width"], 0.09);
    assert_eq!(record["parameters"]["sillExterior"]["projection"], 0.1);
}

#[test]
fn a_type_counts_as_used_once_per_window_or_door_that_names_it() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![text("typeRef", "window-type-001")]),
    );

    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());

    assert_eq!(usages.get("window-type-001"), Some(&1));
}

#[test]
fn the_division_and_the_reveal_come_from_the_type_and_the_height_stays_with_the_window() {
    let fixture = project();
    edit_types(&fixture, |json| {
        json["entries"][0]["values"]["division"] = serde_json::json!({
            "mullions": [{ "position": 0.59, "width": 0.08 }],
            "fields": [[{ "operation": "turn", "hinge": "left" }, { "operation": "fixed" }]]
        });
        json["entries"][0]["values"]["reveal"] = serde_json::json!({ "interiorAngle": 10 });
    });
    assert!(
        !keys(CadAttributeKind::WindowType).iter().any(|key| [
            "heightReference",
            "heightAnchor",
            "headHeight"
        ]
        .contains(&key.as_str())),
        "the height reference and anchor belong to the window"
    );

    accepted(
        &fixture,
        change_window(vec![text("typeRef", "window-type-001")]),
    );

    let window = the_window(&fixture);
    let division = window
        .window()
        .and_then(|parts| parts.division())
        .expect("the window is divided by its type");
    assert_eq!(division.mullions()[0].position(), 0.59);
    assert_eq!(division.fields()[0].len(), 2);
    assert_eq!(window.reveal().interior_angle(), 10.0);
    assert_eq!(
        value(&fixture, "division"),
        Some(ParameterValue::Switch(true))
    );
    assert_eq!(value(&fixture, "interiorAngle"), number(10.0));
    // 0.8 m above the floor of the wall, as the window had it.
    assert_eq!(window.bottom(), 0.8);
    assert_eq!(errors(&fixture), Vec::<String>::new());
}

#[test]
fn a_door_of_a_double_door_type_takes_its_leaves_and_overrides_the_share_of_its_active_leaf() {
    let fixture = project();
    fixture.write(
        "cad/door-types.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "door-type-001", "code": "T01", "name": "Zweiflügelig",
      "values": { "doorKind": "double", "activeLeafShare": 0.6 }
    }
  ]
}
"#,
    );
    accepted(
        &fixture,
        ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 0.8,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: vec![
                ParameterSetting::number("width", 1.2),
                text("typeRef", "door-type-001"),
            ],
        }),
    );
    let door_value = |key: &str| {
        let snapshot = load_project(fixture.path()).unwrap();
        object_parameters(&snapshot, "door-001")
            .unwrap()
            .into_iter()
            .find(|setting| setting.key == key)
            .unwrap_or_else(|| panic!("{key} is a parameter of the door"))
            .value
    };
    assert_eq!(
        door_value("doorKind"),
        Some(ParameterValue::Text("double".to_string()))
    );
    assert_eq!(door_value("activeLeafShare"), number(0.6));

    // The share applies by the kind of the type, which the door does not have itself.
    accepted(
        &fixture,
        ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["door-001".to_string()],
            settings: vec![ParameterSetting::number("activeLeafShare", 0.7)],
        },
    );

    let record: serde_json::Value =
        serde_json::from_str(&read(&fixture, "objects/wall-001/door-001.json")).unwrap();
    assert_eq!(record["parameters"]["activeLeafShare"], 0.7);
    assert!(record["parameters"].get("doorKind").is_none(), "{record}");
    assert_eq!(door_value("activeLeafShare"), number(0.7));
}

/// The Validation Errors of the project in `fixture`.
fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// `fixture` with `edit` made to `cad/window-types.json`, as a text editor might.
fn edit_types(fixture: &ProjectFixture, edit: impl FnOnce(&mut serde_json::Value)) {
    let mut json: serde_json::Value =
        serde_json::from_str(&read(fixture, "cad/window-types.json")).unwrap();
    edit(&mut json);
    fixture.write(
        "cad/window-types.json",
        serde_json::to_string_pretty(&json).unwrap(),
    );
}

#[test]
fn a_type_ref_to_a_missing_type_and_wrong_values_of_a_type_are_validation_errors() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![text("typeRef", "window-type-001")]),
    );
    assert_eq!(errors(&fixture), Vec::<String>::new());

    edit_types(&fixture, |json| {
        let entries = json["entries"].as_array_mut().unwrap();
        // A frame too wide for the window, its position and height, and a code twice.
        entries[0]["values"]["frame"]["width"] = serde_json::json!(0.7);
        entries[0]["values"]["sillHeight"] = serde_json::json!(0.5);
        entries[0]["values"]["glazing"]["thickness"] = serde_json::json!(0.0);
        entries.push(serde_json::json!({
            "id": "window-type-002", "code": "F01", "name": "Kopie", "values": {}
        }));
    });

    assert_eq!(
        errors(&fixture),
        [
            "Window Type window-type-001 values.sillHeight is no value of a Window Type",
            "Window Type window-type-001 values.glazing.thickness must be greater than zero",
            "Window Type window-type-002 code F01 is already used by window-type-001",
            "window opening window-001 glazing.thickness must be greater than zero",
            "window opening window-001 frame.width must be less than half the frame width 1.18",
        ]
    );

    edit_types(&fixture, |json| {
        json["entries"].as_array_mut().unwrap().remove(0);
    });

    assert!(
        errors(&fixture).contains(
            &"window window-001 references.typeRef references missing Window Type window-type-001"
                .to_string()
        ),
        "{:?}",
        errors(&fixture)
    );
}

#[test]
fn changing_opening_types_changes_window_and_door_types_like_attribute_aendern_and_no_other_kind() {
    let fixture = project();
    accepted(
        &fixture,
        change_window(vec![text("typeRef", "window-type-001")]),
    );

    let outcome = accepted(
        &fixture,
        ProjectChange::ChangeOpeningTypes(vec![
            CadAttributeEdit::Change {
                id: "window-type-001".to_string(),
                settings: vec![ParameterSetting::number("frame.depth", 0.12)],
            },
            CadAttributeEdit::Create {
                kind: CadAttributeKind::DoorType,
                settings: vec![text("name", "Innentür")],
            },
        ]),
    );

    assert_eq!(outcome.new_entity_ids(), ["door-type-001"]);
    let paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(
        paths,
        [
            "cad/window-types.json",
            "cad/door-types.json",
            "id-counters.json"
        ]
    );
    assert_eq!(value(&fixture, "frame.depth"), number(0.12));

    for (edit, reason) in [
        (
            CadAttributeEdit::Change {
                id: "layer-001".to_string(),
                settings: vec![text("name", "Öffnungen")],
            },
            "layer-001 is of the kind Layer, not a Window Type or Door Type",
        ),
        (
            CadAttributeEdit::Delete {
                id: "layer-001".to_string(),
            },
            "layer-001 is of the kind Layer, not a Window Type or Door Type",
        ),
        (
            CadAttributeEdit::Create {
                kind: CadAttributeKind::Assembly,
                settings: Vec::new(),
            },
            "a new entry is of the kind Assembly, not a Window Type or Door Type",
        ),
    ] {
        let window_types = read(&fixture, "cad/window-types.json");
        let error = apply_change(
            fixture.path(),
            &ProjectChange::ChangeOpeningTypes(vec![
                CadAttributeEdit::Change {
                    id: "window-type-001".to_string(),
                    settings: vec![ParameterSetting::number("frame.depth", 0.06)],
                },
                edit,
            ]),
        )
        .unwrap_err();

        match error {
            ProjectKernelError::InvalidChange { reason: given } => assert_eq!(given, reason),
            other => panic!("expected an invalid change, got {other:?}"),
        }
        assert_eq!(read(&fixture, "cad/window-types.json"), window_types);
    }
}
