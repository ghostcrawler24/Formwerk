//! The description of a component (`description`, #283) at Seam A (ADR 0001): a free text at
//! the top of the record of every 3D Object, beside `name`, a field of the element in the
//! parameter list of every Component Kind, read and written through „Einstellungen ändern“ like any other.

use project_kernel::{
    ChangeStatus, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue, ProjectChange,
    ValidationSeverity, apply_change, load_project, object_parameters, parameter_list,
    validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WINDOW_001: &str = "objects/wall-001/window-001.json";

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

/// The project of [`WALL`] with the window `window-001` of `valid-wall-hosted-opening` in it.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, WALL);
    fixture.write(
        WINDOW_001,
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    fixture
}

fn describe(ids: &[&str], description: Option<&str>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        settings: vec![ParameterSetting {
            key: "description".to_string(),
            value: description.map(|text| ParameterValue::Text(text.to_string())),
        }],
    }
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

/// The description of the component `id` as its parameters give it.
fn description(fixture: &ProjectFixture, id: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, id)
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == "description")
        .expect("every component has the description in its list")
        .value
}

#[test]
fn the_parameter_list_of_every_kind_has_the_description_once() {
    for tool in [
        "wall",
        "slab",
        "window",
        "door",
        "freeform",
        "genericObject",
        "part",
        "stair",
    ] {
        let list = parameter_list(tool).expect("every kind has a parameter list");
        let descriptions = list
            .iter()
            .filter(|parameter| parameter.key == "description")
            .collect::<Vec<_>>();
        assert_eq!(descriptions.len(), 1, "{tool}");
        let parameter = descriptions[0];
        assert_eq!(parameter.label, "Beschreibung", "{tool}");
        assert_eq!(parameter.group, ParameterGroup::General, "{tool}");
        assert_eq!(parameter.kind, ParameterKind::Text, "{tool}");
        assert!(parameter.optional, "{tool}");
    }
    assert_eq!(parameter_list("roof"), None);
}

#[test]
fn the_description_is_written_beside_the_name_an_empty_one_goes_and_undo_restores_it() {
    let fixture = project();
    let files_before = fixture.files();
    assert_eq!(description(&fixture, "wall-001"), None);

    let outcome = apply_change(
        fixture.path(),
        &describe(
            &["wall-001", "window-001"],
            Some("Aussenwand Nord, tragend"),
        ),
    )
    .unwrap();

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
            "  \"name\": \"Aussenwand Nord\",\n  \"description\": \"Aussenwand Nord, tragend\",\n",
        ),
        "beside the name, every other field in its place"
    );
    for id in ["wall-001", "window-001"] {
        assert_eq!(
            description(&fixture, id),
            Some(ParameterValue::Text("Aussenwand Nord, tragend".to_string())),
            "{id}"
        );
    }

    let emptied = apply_change(fixture.path(), &describe(&["wall-001"], Some(""))).unwrap();

    assert_eq!(emptied.status(), ChangeStatus::Accepted);
    assert_eq!(read(&fixture, WALL_001), WALL, "an empty text is left out");
    let removed = apply_change(fixture.path(), &describe(&["window-001"], None)).unwrap();
    assert_eq!(removed.status(), ChangeStatus::Accepted);
    assert_eq!(description(&fixture, "window-001"), None);

    apply_change(fixture.path(), removed.undo().unwrap()).unwrap();
    apply_change(fixture.path(), emptied.undo().unwrap()).unwrap();
    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(fixture.files(), files_before);
}

#[test]
fn a_description_that_is_no_text_or_longer_than_500_characters_is_a_validation_error() {
    let fixture = project();
    let with_description = |value: &str| {
        WALL.replace(
            "  \"comment\"",
            &format!("  \"description\": {value},\n  \"comment\""),
        )
    };
    fixture.write(
        WALL_001,
        with_description(&format!("\"{}\"", "ä".repeat(500))),
    );
    let report = validate_project(&load_project(fixture.path()).unwrap());
    assert!(report.diagnostics().is_empty(), "{report:?}");

    for (value, message) in [
        (
            format!("\"{}\"", "ä".repeat(501)),
            "wall wall-001 description must be a text of at most 500 characters",
        ),
        ("42".to_string(), "wall wall-001 description must be a text"),
    ] {
        fixture.write(WALL_001, with_description(&value));

        let report = validate_project(&load_project(fixture.path()).unwrap());

        let errors = report
            .diagnostics()
            .iter()
            .map(|diagnostic| {
                (
                    diagnostic.severity(),
                    diagnostic
                        .path()
                        .map(|path| path.to_str().unwrap().to_string()),
                    diagnostic.message().to_string(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            errors,
            [(
                ValidationSeverity::Error,
                Some(WALL_001.to_string()),
                message.to_string()
            )],
            "{value}"
        );
    }
}
