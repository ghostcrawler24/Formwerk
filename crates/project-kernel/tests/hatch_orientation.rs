//! Orientation of a wall's cut hatch at Seam A (ADR 0001, #182): `parameters.hatchOrientation`
//! aligns the hatch of the wall's cut areas globally, at the project origin (`global`, the
//! standard, also without the field), or at the element, along its axis (`element`). The
//! parameter list offers it in the group *Darstellung*, the typed wall parameters carry it,
//! and any other value is a Validation Error.

use project_kernel::{
    ChangeStatus, HatchOrientation, ParameterGroup, ParameterKind, ParameterOption,
    ParameterSetting, ParameterValue, ProjectChange, ProjectSnapshot, ValidationSeverity,
    apply_change, derive_wall_parameters, load_project, object_parameters, parameter_list,
    tool_standard_values, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// `wall-001`, slanted from (1, 2) to (4, 6), with `parameters`.
fn write_wall(fixture: &ProjectFixture, parameters: &str) {
    fixture.write(
        WALL_001,
        format!(
            r#"{{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[1,2,0],[4,6,0]]}},"parameters":{parameters}}}"#
        ),
    );
}

fn hatch_orientation_of(snapshot: &ProjectSnapshot) -> Option<HatchOrientation> {
    derive_wall_parameters(snapshot)
        .iter()
        .find(|wall| wall.entity_id() == "wall-001")
        // A wall with direct thickness has one layer (#195: the orientation is per layer).
        .map(|wall| wall.layers()[0].hatch_orientation())
}

/// The value of `hatchOrientation` in the settings of wall-001.
fn setting_of(snapshot: &ProjectSnapshot) -> Option<ParameterValue> {
    object_parameters(snapshot, "wall-001")
        .expect("the wall has values")
        .into_iter()
        .find(|setting| setting.key == "hatchOrientation")
        .and_then(|setting| setting.value)
}

fn text(value: &str) -> ParameterValue {
    ParameterValue::Text(value.to_string())
}

/// Error messages of wall-001.
fn errors_of(snapshot: &ProjectSnapshot) -> Vec<String> {
    validate_project(snapshot)
        .diagnostics()
        .iter()
        .filter(|diagnostic| {
            diagnostic.severity() == ValidationSeverity::Error
                && diagnostic.project_entity_id() == Some("wall-001")
        })
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// „Einstellungen ändern“ of wall-001 to the orientation `value`.
fn change_to(fixture: &ProjectFixture, value: &str) {
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![ParameterSetting {
                key: "hatchOrientation".to_string(),
                value: Some(text(value)),
            }],
        },
    )
    .expect("the change applies");
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

#[test]
fn the_wall_offers_the_orientation_of_its_cut_hatch_in_darstellung_global_by_standard() {
    let list = parameter_list("wall").expect("the wall has a parameter list");
    let orientation = list
        .iter()
        .find(|parameter| parameter.key == "hatchOrientation")
        .expect("the wall has an orientation of its cut hatch");

    assert_eq!(orientation.label, "Ausrichtung der Schnittschraffur");
    assert_eq!(orientation.group, ParameterGroup::Display);
    assert_eq!(
        orientation.kind,
        ParameterKind::Choice(vec![
            ParameterOption::new("global", "Global"),
            ParameterOption::new("element", "Am Element"),
        ])
    );
    // Empty is „aus dem Aufbau“ at a wall with Assembly (#195), global at one without.
    assert!(orientation.optional);

    let fixture = ProjectFixture::empty_project();
    write_wall(&fixture, r#"{"height":2.8,"thickness":0.24}"#);
    let snapshot = load_project(fixture.path()).expect("test project should load");
    let standard = tool_standard_values(&snapshot, "wall")
        .expect("the wall has standard values")
        .into_iter()
        .find(|setting| setting.key == "hatchOrientation")
        .and_then(|setting| setting.value);
    assert_eq!(standard, Some(text("global")), "a new wall aligns globally");
    assert_eq!(
        setting_of(&snapshot),
        Some(text("global")),
        "a wall without the field shows global"
    );
    assert_eq!(
        hatch_orientation_of(&snapshot),
        Some(HatchOrientation::Global)
    );
    assert_eq!(errors_of(&snapshot), Vec::<String>::new());
}

#[test]
fn einstellungen_aendern_aligns_the_hatch_at_the_element_and_global_removes_the_field_again() {
    let fixture = ProjectFixture::empty_project();
    write_wall(&fixture, r#"{"height":2.8,"thickness":0.24}"#);

    change_to(&fixture, "element");

    let written = std::fs::read_to_string(fixture.path().join(WALL_001)).unwrap();
    assert!(
        written.contains(r#""hatchOrientation": "element""#),
        "{written}"
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");
    assert_eq!(setting_of(&snapshot), Some(text("element")));
    assert_eq!(
        hatch_orientation_of(&snapshot),
        Some(HatchOrientation::Element)
    );
    assert_eq!(errors_of(&snapshot), Vec::<String>::new());

    change_to(&fixture, "global");

    let written = std::fs::read_to_string(fixture.path().join(WALL_001)).unwrap();
    assert!(
        !written.contains("hatchOrientation"),
        "global is the standard, like a missing field: {written}"
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");
    assert_eq!(
        hatch_orientation_of(&snapshot),
        Some(HatchOrientation::Global)
    );
}

#[test]
fn an_orientation_other_than_global_or_element_is_a_validation_error_and_the_wall_aligns_globally()
{
    for orientation in [r#""diagonal""#, "1", "true"] {
        let fixture = ProjectFixture::empty_project();
        write_wall(
            &fixture,
            &format!(r#"{{"height":2.8,"thickness":0.24,"hatchOrientation":{orientation}}}"#),
        );
        let snapshot = load_project(fixture.path()).expect("test project should load");

        assert_eq!(
            errors_of(&snapshot),
            ["wall wall-001 parameters.hatchOrientation must be global or element"],
            "{orientation}"
        );
        assert_eq!(
            hatch_orientation_of(&snapshot),
            Some(HatchOrientation::Global),
            "the wall keeps its parameters and its hatch stays at the project origin"
        );
    }
}
