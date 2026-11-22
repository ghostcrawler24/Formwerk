//! The Project Settings in `project.json` (`settings`: units, project info, reference
//! elevation) and „Projekt-Einstellungen ändern“ (`ChangeProjectSettings`): the kernel reads
//! them with their defaults, validates them, describes them as a parameter list and writes
//! only the named ones, at Seam A (ADR 0001).

use project_kernel::{
    AngleUnit, AreaUnit, ChangeStatus, LengthUnit, ParameterGroup, ParameterKind, ParameterSetting,
    ParameterValue, ProjectChange, ProjectKernelError, ProjectSettings, ProjectUnits, VolumeUnit,
    apply_change, load_project, project_settings, project_settings_parameter_list,
    validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `project.json` of the minimal project with `settings` as given, a field the kernel does
/// not know beside them and one inside them.
fn project_json(settings: &str) -> String {
    format!(
        r#"{{
  "id": "project-minimal",
  "recordSchemaVersion": 1,
  "type": "formwerkProject",
  "name": "Minimal Valid Project",
  "settings": {settings},
  "remark": "kept"
}}
"#
    )
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn set(key: &str, value: Option<ParameterValue>) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value,
    }
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

fn errors_of_project_json(fixture: &ProjectFixture) -> Vec<String> {
    validate_project_path(fixture.path())
        .unwrap()
        .diagnostics()
        .iter()
        .filter(|diagnostic| {
            diagnostic
                .path()
                .is_some_and(|path| path.ends_with("project.json"))
        })
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn a_project_without_settings_has_the_defaults() {
    let fixture = ProjectFixture::new();

    let settings = project_settings(&load_project(fixture.path()).unwrap());

    assert_eq!(
        settings,
        ProjectSettings {
            name: "Minimal Valid Project".to_string(),
            address: None,
            client: None,
            reference_elevation: 0.0,
            units: ProjectUnits {
                length: LengthUnit::Metre,
                length_decimals: 2,
                area: AreaUnit::SquareMetre,
                area_decimals: 2,
                volume: VolumeUnit::CubicMetre,
                volume_decimals: 2,
                angle: AngleUnit::Degree,
                angle_decimals: 1,
            },
            minimum_slope: 1.5,
            minimum_door_clear_width: 0.8,
            pocket_clearance: 0.01,
        }
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn missing_fields_take_the_defaults_and_given_ones_are_read() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "project.json",
        project_json(
            r#"{ "units": { "length": "cm", "angleDecimals": 3, "extra": 1 },
       "projectInfo": { "client": "Familie Muster" },
       "referenceElevation": 412.35 }"#,
        ),
    );

    let settings = project_settings(&load_project(fixture.path()).unwrap());

    assert_eq!(settings.units.length, LengthUnit::Centimetre);
    assert_eq!(settings.units.length_decimals, 2);
    assert_eq!(settings.units.angle_decimals, 3);
    assert_eq!(settings.client.as_deref(), Some("Familie Muster"));
    assert_eq!(settings.address, None);
    assert_eq!(settings.reference_elevation, 412.35);
    assert!(
        validate_project_path(fixture.path()).unwrap().is_success(),
        "{:?}",
        errors_of_project_json(&fixture)
    );
}

#[test]
fn unknown_values_of_the_settings_are_validation_errors() {
    for (settings, expected) in [
        (
            r#"{ "units": { "length": "ft" } }"#,
            "settings.units.length must be one of m, cm, mm",
        ),
        (
            r#"{ "units": { "area": "ha" } }"#,
            "settings.units.area must be one of m2",
        ),
        (
            r#"{ "units": { "volume": "l" } }"#,
            "settings.units.volume must be one of m3",
        ),
        (
            r#"{ "units": { "angle": "rad" } }"#,
            "settings.units.angle must be one of deg",
        ),
        (
            r#"{ "units": { "lengthDecimals": 2.5 } }"#,
            "settings.units.lengthDecimals must be a whole number from 0 to 6",
        ),
        (
            r#"{ "units": { "areaDecimals": 7 } }"#,
            "settings.units.areaDecimals must be a whole number from 0 to 6",
        ),
        (
            r#"{ "projectInfo": { "address": 12 } }"#,
            "settings.projectInfo.address must be a text",
        ),
        (
            r#"{ "referenceElevation": "hoch" }"#,
            "settings.referenceElevation must be a finite number",
        ),
        (r#"[]"#, "settings must be an object"),
        (r#"{ "units": 1 }"#, "settings.units must be an object"),
    ] {
        let fixture = ProjectFixture::new();
        fixture.write("project.json", project_json(settings));

        assert_eq!(
            errors_of_project_json(&fixture),
            [expected.to_string()],
            "for {settings}"
        );
    }
}

#[test]
fn the_parameter_list_of_the_project_settings_names_info_units_and_elevation() {
    let list = project_settings_parameter_list();

    let keys = list
        .iter()
        .map(|parameter| (parameter.key.as_str(), parameter.group))
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            ("name", ParameterGroup::ProjectInfo),
            ("projectInfo.address", ParameterGroup::ProjectInfo),
            ("projectInfo.client", ParameterGroup::ProjectInfo),
            ("units.length", ParameterGroup::Units),
            ("units.lengthDecimals", ParameterGroup::Units),
            ("units.area", ParameterGroup::Units),
            ("units.areaDecimals", ParameterGroup::Units),
            ("units.volume", ParameterGroup::Units),
            ("units.volumeDecimals", ParameterGroup::Units),
            ("units.angle", ParameterGroup::Units),
            ("units.angleDecimals", ParameterGroup::Units),
            ("referenceElevation", ParameterGroup::Elevation),
            ("minimumSlope", ParameterGroup::Slope),
            ("minimumDoorClearWidth", ParameterGroup::General),
            ("pocketClearance", ParameterGroup::General),
        ]
    );
    let length = list.iter().find(|p| p.key == "units.length").unwrap();
    let ParameterKind::Choice(options) = &length.kind else {
        panic!("the length unit is a choice");
    };
    let values = options.iter().map(|o| o.value.as_str()).collect::<Vec<_>>();
    assert_eq!(values, ["m", "cm", "mm"]);
    let address = list
        .iter()
        .find(|p| p.key == "projectInfo.address")
        .unwrap();
    assert_eq!(address.kind, ParameterKind::Text);
    assert!(address.optional);
    let elevation = list.iter().find(|p| p.key == "referenceElevation").unwrap();
    assert_eq!(elevation.kind, ParameterKind::Length);
    let decimals = list
        .iter()
        .find(|p| p.key == "units.lengthDecimals")
        .unwrap();
    assert_eq!(decimals.kind, ParameterKind::Integer);
    assert_eq!(
        decimals.min.map(|b| (b.value, b.inclusive)),
        Some((0.0, true))
    );
    assert_eq!(
        decimals.max.map(|b| (b.value, b.inclusive)),
        Some((6.0, true))
    );
}

#[test]
fn the_values_of_the_settings_follow_the_parameter_list() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "project.json",
        project_json(r#"{ "units": { "length": "mm" }, "projectInfo": { "address": "Gasse 1" } }"#),
    );

    let values = project_settings(&load_project(fixture.path()).unwrap()).values();

    assert_eq!(
        values,
        [
            set("name", text("Minimal Valid Project")),
            set("projectInfo.address", text("Gasse 1")),
            set("projectInfo.client", None),
            set("units.length", text("mm")),
            set("units.lengthDecimals", number(2.0)),
            set("units.area", text("m2")),
            set("units.areaDecimals", number(2.0)),
            set("units.volume", text("m3")),
            set("units.volumeDecimals", number(2.0)),
            set("units.angle", text("deg")),
            set("units.angleDecimals", number(1.0)),
            set("referenceElevation", number(0.0)),
            set("minimumSlope", number(1.5)),
            set("minimumDoorClearWidth", number(0.8)),
            set("pocketClearance", number(0.01)),
        ]
    );
}

#[test]
fn changing_the_units_writes_only_project_json_and_keeps_unknown_fields() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "project.json",
        project_json(r#"{ "units": { "length": "m", "extra": true } }"#),
    );
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeProjectSettings(vec![
            set("units.length", text("cm")),
            set("units.lengthDecimals", number(1.0)),
            set("projectInfo.client", text("Familie Muster")),
            set("referenceElevation", number(412.35)),
            set("name", text("Musterhaus")),
        ]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        read(&fixture, "project.json"),
        r#"{
  "id": "project-minimal",
  "recordSchemaVersion": 1,
  "type": "formwerkProject",
  "name": "Musterhaus",
  "settings": {
    "units": {
      "length": "cm",
      "extra": true,
      "lengthDecimals": 1
    },
    "projectInfo": {
      "client": "Familie Muster"
    },
    "referenceElevation": 412.35
  },
  "remark": "kept"
}
"#
    );
    let changed = fixture
        .files()
        .into_iter()
        .filter(|file| !files_before.contains(file))
        .map(|(path, _)| path)
        .collect::<Vec<_>>();
    assert_eq!(changed, ["project.json"]);
    let paths = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(paths, ["project.json"]);
}

#[test]
fn an_empty_value_removes_the_field_and_settings_appear_in_a_project_without_them() {
    let fixture = ProjectFixture::new();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeProjectSettings(vec![
            set("projectInfo.address", text("Gasse 1")),
            set("projectInfo.client", None),
        ]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        read(&fixture, "project.json"),
        r#"{
  "id": "project-minimal",
  "recordSchemaVersion": 1,
  "type": "formwerkProject",
  "name": "Minimal Valid Project",
  "settings": {
    "projectInfo": {
      "address": "Gasse 1"
    }
  }
}
"#
    );
}

#[test]
fn a_value_out_of_bounds_is_blocked_and_nothing_is_written() {
    let fixture = ProjectFixture::new();
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeProjectSettings(vec![set("units.lengthDecimals", number(9.0))]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), files_before);
    let messages = outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        ["settings.units.lengthDecimals must be a whole number from 0 to 6"]
    );
}

#[test]
fn an_unknown_key_a_value_of_the_wrong_kind_or_an_unknown_option_is_an_invalid_change() {
    for (setting, expected) in [
        (
            set("units.colour", text("blue")),
            "units.colour is no parameter of the Project Settings",
        ),
        (
            set("units.length", number(1.0)),
            "units.length takes a text",
        ),
        (
            set("units.length", text("ft")),
            "units.length takes one of m, cm, mm",
        ),
        (set("name", None), "name cannot be empty"),
    ] {
        let fixture = ProjectFixture::new();
        let files_before = fixture.files();

        let error = apply_change(
            fixture.path(),
            &ProjectChange::ChangeProjectSettings(vec![setting]),
        )
        .unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { .. }),
            "{error:?}"
        );
        assert!(error.to_string().ends_with(expected), "{error}");
        assert_eq!(fixture.files(), files_before);
    }
}
