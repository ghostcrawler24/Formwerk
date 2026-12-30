//! The Renovation Status of a component (`renovationStatus`, #319) at Seam A (ADR 0001):
//! `existing`, `demolish` or `new` in the frame of the record of every 3D Object, a field of
//! the element in the parameter list of every Component Kind and in the
//! Werkzeug-Voreinstellungen, and a criterion of the selection. Without the field a component is new.

use project_kernel::{
    ChangeStatus, Criterion, NewWall, ParameterGroup, ParameterKind, ParameterSetting,
    ParameterValue, ProjectChange, ProjectKernelError, ValidationSeverity, WallConnections,
    apply_change, check_tool_setting, load_project, object_parameters, parameter_list,
    preset_parameter_list, select_by_criteria, tool_standard_values, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// `wall-001` with a field the kernel does not know beside its name, in the layout the kernel
/// writes.
const WALL: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Aussenwand Nord",
  "comment": "drawn by hand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        4.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
"#;

fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, WALL);
    fixture
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

fn set(ids: &[&str], status: Option<&str>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        settings: vec![ParameterSetting {
            key: "renovationStatus".to_string(),
            value: status.and_then(text),
        }],
    }
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

/// The Renovation Status of the component `id` as its parameters give it.
fn status(fixture: &ProjectFixture, id: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, id)
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == "renovationStatus")
        .expect("every component has the Renovation Status in its list")
        .value
}

#[test]
fn the_parameter_list_of_every_kind_has_the_renovation_status_once_before_the_description() {
    for tool in [
        "wall",
        "slab",
        "window",
        "door",
        "freeform",
        "genericObject",
        "stair",
    ] {
        let list = parameter_list(tool).expect("every kind has a parameter list");
        let keys = list
            .iter()
            .map(|parameter| parameter.key.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            keys.iter()
                .filter(|key| **key == "renovationStatus")
                .count(),
            1,
            "{tool}"
        );
        assert_eq!(&keys[keys.len() - 2..], ["renovationStatus", "description"]);
        let parameter = list
            .iter()
            .find(|parameter| parameter.key == "renovationStatus")
            .unwrap();
        assert_eq!(parameter.label, "Umbau-Status", "{tool}");
        assert_eq!(parameter.group, ParameterGroup::General, "{tool}");
        assert!(!parameter.optional, "{tool}");
        let ParameterKind::Choice(options) = &parameter.kind else {
            panic!("{tool}: a choice, not {:?}", parameter.kind);
        };
        assert_eq!(
            options
                .iter()
                .map(|option| (option.value.as_str(), option.label.as_str()))
                .collect::<Vec<_>>(),
            [
                ("existing", "Bestand"),
                ("demolish", "Abbruch"),
                ("new", "Neu")
            ],
            "{tool}"
        );
    }
}

#[test]
fn a_component_without_the_field_is_new_and_the_field_is_written_in_the_frame_after_the_name() {
    let fixture = project();
    let files_before = fixture.files();
    assert_eq!(status(&fixture, "wall-001"), text("new"));

    let outcome = apply_change(fixture.path(), &set(&["wall-001"], Some("demolish"))).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        read(&fixture, WALL_001),
        WALL.replace(
            "  \"name\": \"Aussenwand Nord\",\n",
            "  \"name\": \"Aussenwand Nord\",\n  \"renovationStatus\": \"demolish\",\n",
        ),
        "beside the name, every other field in its place"
    );
    assert_eq!(status(&fixture, "wall-001"), text("demolish"));

    let existing = apply_change(fixture.path(), &set(&["wall-001"], Some("existing"))).unwrap();
    assert_eq!(status(&fixture, "wall-001"), text("existing"));

    let new = apply_change(fixture.path(), &set(&["wall-001"], Some("new"))).unwrap();
    assert_eq!(new.status(), ChangeStatus::Accepted);
    assert_eq!(
        read(&fixture, WALL_001),
        WALL,
        "new is the standard: the field goes, an old record stays as it was"
    );
    assert_eq!(status(&fixture, "wall-001"), text("new"));

    apply_change(fixture.path(), new.undo().unwrap()).unwrap();
    apply_change(fixture.path(), existing.undo().unwrap()).unwrap();
    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn the_status_stands_after_a_description_whichever_is_set_first() {
    let fixture = project();
    apply_change(fixture.path(), &set(&["wall-001"], Some("existing"))).unwrap();
    apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![ParameterSetting {
                key: "description".to_string(),
                value: text("tragend"),
            }],
        },
    )
    .unwrap();

    let json: Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
    let keys = json.as_object().unwrap().keys().take(6).collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            "id",
            "recordSchemaVersion",
            "type",
            "role",
            "name",
            "description"
        ]
    );
    assert_eq!(json["renovationStatus"], "existing");
    assert_eq!(status(&fixture, "wall-001"), text("existing"));
}

#[test]
fn a_value_that_is_not_a_status_is_an_invalid_change_and_an_empty_one_too() {
    let fixture = project();

    for value in [Some("ruin"), None] {
        let error = apply_change(fixture.path(), &set(&["wall-001"], value)).unwrap_err();
        assert!(
            matches!(error, ProjectKernelError::InvalidChange { .. }),
            "{value:?}: {error:?}"
        );
    }
    let error = apply_change(fixture.path(), &set(&["wall-001"], Some("ruin"))).unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid change: renovationStatus takes one of existing, demolish, new"
    );
    assert_eq!(read(&fixture, WALL_001), WALL);
}

#[test]
fn a_status_in_the_record_that_is_none_of_the_three_is_a_validation_error() {
    let fixture = project();
    for (value, valid) in [
        (r#""existing""#, true),
        (r#""demolish""#, true),
        (r#""new""#, true),
        (r#""ruin""#, false),
        ("1", false),
    ] {
        fixture.write(
            WALL_001,
            WALL.replace(
                "  \"comment\"",
                &format!("  \"renovationStatus\": {value},\n  \"comment\""),
            ),
        );

        let report = validate_project(&load_project(fixture.path()).unwrap());

        let errors = report
            .diagnostics()
            .iter()
            .map(|diagnostic| (diagnostic.severity(), diagnostic.message().to_string()))
            .collect::<Vec<_>>();
        if valid {
            assert!(errors.is_empty(), "{value}: {errors:?}");
        } else {
            assert_eq!(
                errors,
                [(
                    ValidationSeverity::Error,
                    "wall wall-001 renovationStatus must be existing, demolish or new".to_string()
                )],
                "{value}"
            );
        }
    }
}

#[test]
fn the_werkzeug_voreinstellungen_have_the_status_new_as_standard_value_and_take_one() {
    let snapshot = ProjectFixture::empty_project();
    let snapshot = load_project(snapshot.path()).unwrap();

    let values = tool_standard_values(&snapshot, "wall").unwrap();
    let list = preset_parameter_list("wall").unwrap();
    assert_eq!(
        values.iter().map(|value| &value.key).collect::<Vec<_>>(),
        list.iter()
            .map(|parameter| &parameter.key)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        values.last().unwrap(),
        &ParameterSetting {
            key: "renovationStatus".to_string(),
            value: text("new")
        }
    );
    assert!(list.iter().all(|parameter| parameter.key != "description"));

    let setting = |value: &str| ParameterSetting {
        key: "renovationStatus".to_string(),
        value: text(value),
    };
    assert!(check_tool_setting("wall", &setting("demolish")).is_ok());
    assert!(check_tool_setting("wall", &setting("ruin")).is_err());
}

fn new_wall(status: Option<&str>) -> NewWall {
    let mut parameters = vec![
        ParameterSetting::number("height", 2.8),
        ParameterSetting::number("thickness", 0.24),
    ];
    if let Some(status) = status {
        parameters.push(ParameterSetting {
            key: "renovationStatus".to_string(),
            value: text(status),
        });
    }
    NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 0.0],
        end: [4.0, 0.0],
        parameters,
        connections: WallConnections::default(),
    }
}

#[test]
fn a_new_wall_gets_the_status_of_its_parameters_and_new_leaves_the_record_as_it_was() {
    for (status, written) in [
        (Some("demolish"), Some("demolish")),
        (Some("existing"), Some("existing")),
        (Some("new"), None),
        (None, None),
    ] {
        let fixture = ProjectFixture::empty_project();

        let outcome =
            apply_change(fixture.path(), &ProjectChange::CreateWall(new_wall(status))).unwrap();

        assert_eq!(
            outcome.status(),
            ChangeStatus::Accepted,
            "{status:?}: {:?}",
            outcome.report()
        );
        let json: Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
        assert_eq!(
            json.get("renovationStatus").and_then(Value::as_str),
            written,
            "{status:?}"
        );
    }
}

#[test]
fn a_new_wall_with_an_unknown_status_is_an_invalid_change() {
    let fixture = ProjectFixture::empty_project();

    let error = apply_change(
        fixture.path(),
        &ProjectChange::CreateWall(new_wall(Some("ruin"))),
    )
    .unwrap_err();

    assert!(
        matches!(error, ProjectKernelError::InvalidChange { .. }),
        "{error:?}"
    );
}

fn criterion(operator: &str, value: Value) -> Criterion {
    Criterion {
        field: "renovationStatus".to_string(),
        operator: operator.to_string(),
        value,
    }
}

/// `wall-001` demolished, `wall-002` existing and `wall-003` without the field.
fn three_walls() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for (number, status) in [(1, Some("demolish")), (2, Some("existing")), (3, None)] {
        let id = format!("wall-00{number}");
        let mut json: Value = serde_json::from_str(WALL).unwrap();
        json["id"] = json!(id);
        if let Some(status) = status {
            json.as_object_mut()
                .unwrap()
                .insert("renovationStatus".to_string(), json!(status));
        }
        fixture.write(
            &format!("objects/{id}/object.json"),
            serde_json::to_string_pretty(&json).unwrap() + "\n",
        );
    }
    fixture
}

#[test]
fn the_criterion_renovation_status_selects_the_walls_with_that_status_and_no_field_is_new() {
    let fixture = three_walls();
    let snapshot = load_project(fixture.path()).unwrap();
    let selected = |criteria: &[Criterion]| select_by_criteria(&snapshot, criteria, None).unwrap();

    assert_eq!(
        selected(&[criterion("is", json!("demolish"))]),
        ["wall-001"]
    );
    assert_eq!(
        selected(&[criterion("is", json!("existing"))]),
        ["wall-002"]
    );
    assert_eq!(selected(&[criterion("is", json!("new"))]), ["wall-003"]);
    assert_eq!(
        selected(&[criterion("isNot", json!("demolish"))]),
        ["wall-002", "wall-003"]
    );
}

#[test]
fn the_criterion_renovation_status_needs_one_of_the_three_as_value_and_only_is_and_is_not() {
    let fixture = three_walls();
    let snapshot = load_project(fixture.path()).unwrap();
    let reason = |criterion: Criterion| match select_by_criteria(&snapshot, &[criterion], None) {
        Err(ProjectKernelError::InvalidCriteria { reason }) => reason,
        other => panic!("the criterion should be invalid: {other:?}"),
    };

    assert_eq!(
        reason(criterion("is", json!("ruin"))),
        "criterion 1: the value of \"renovationStatus\" needs to be existing, demolish or new, not \"ruin\""
    );
    assert_eq!(
        reason(criterion("is", Value::Null)),
        "criterion 1: the value of \"renovationStatus\" needs to be existing, demolish or new, not null"
    );
    assert_eq!(
        reason(criterion("contains", json!("new"))),
        "criterion 1: the field \"renovationStatus\" has no operator \"contains\"; it has is, isNot"
    );
}
