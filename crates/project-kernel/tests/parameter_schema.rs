//! The parameter schema (#262): fields with their definition, the path of their value in a
//! record, their standard value and bounds; reading, writing by path and checking, at the
//! interface of the module.

use project_kernel::{
    EmptyObjects, ParameterBound, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterSchema, ParameterSetting, ParameterValue, SchemaField,
};
use serde_json::json;

fn number(key: &str) -> ParameterDefinition {
    ParameterDefinition::new(key, key, ParameterGroup::General, ParameterKind::Number)
}

#[test]
fn a_field_is_read_at_its_path_and_has_its_standard_value_while_the_record_lacks_it() {
    let schema = ParameterSchema::new(
        "a Building Material",
        vec![
            SchemaField::new(number("physical.density")),
            SchemaField::new(number("priority")).standard(ParameterValue::Number(500.0)),
            SchemaField::new(number("height")).at("parameters.height"),
        ],
    );
    let record = json!({
        "physical": { "density": 2400 },
        "parameters": { "height": 2.8 },
    });

    assert_eq!(
        schema.read(&record, "physical.density"),
        Some(ParameterValue::Number(2400.0))
    );
    assert_eq!(
        schema.read(&record, "priority"),
        Some(ParameterValue::Number(500.0))
    );
    assert_eq!(
        schema.read(&record, "height"),
        Some(ParameterValue::Number(2.8))
    );
    assert_eq!(schema.read(&record, "unknown"), None);
}

fn optional(definition: ParameterDefinition) -> ParameterDefinition {
    ParameterDefinition {
        optional: true,
        ..definition
    }
}

fn set(key: &str, value: Option<ParameterValue>) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value,
    }
}

#[test]
fn a_setting_is_written_at_the_path_of_its_field_and_no_value_removes_it() {
    let schema = ParameterSchema::new(
        "a Surface",
        vec![
            SchemaField::new(number("textureSize.1")),
            SchemaField::new(optional(number("emission.strength"))),
            SchemaField::new(optional(ParameterDefinition::new(
                "texture",
                "Textur",
                ParameterGroup::General,
                ParameterKind::Text,
            )))
            .nullable(),
            SchemaField::new(number("height")).at("parameters.height"),
        ],
    );
    let mut record = json!({ "name": "Beton", "emission": { "strength": 2 } });

    for setting in [
        set("textureSize.1", Some(ParameterValue::Number(0.5))),
        set("emission.strength", None),
        set("texture", None),
        set("height", Some(ParameterValue::Number(2.8))),
    ] {
        schema.check(&setting).unwrap();
        schema.write(&mut record, &setting);
    }

    assert_eq!(
        record,
        json!({
            "name": "Beton",
            "textureSize": [0, 0.5],
            "texture": null,
            "parameters": { "height": 2.8 },
        })
    );
}

#[test]
fn a_schema_that_keeps_empty_objects_leaves_them_when_it_removes_their_last_field() {
    let schema = ParameterSchema::new(
        "the Project Settings",
        vec![SchemaField::new(number("client")).at("settings.projectInfo.client")],
    )
    .with_empty_objects(EmptyObjects::Keep);
    let mut record = json!({ "settings": { "projectInfo": { "client": "Muster" } } });

    schema.write(&mut record, &set("client", None));

    assert_eq!(record, json!({ "settings": { "projectInfo": {} } }));
}

#[test]
fn a_setting_of_the_wrong_kind_or_of_no_field_is_an_invalid_change() {
    let schema = ParameterSchema::new("a Layer", vec![SchemaField::new(number("priority"))]);

    let wrong_kind = schema
        .check(&set("priority", Some(ParameterValue::Switch(true))))
        .unwrap_err();
    let no_field = schema
        .check(&set("height", Some(ParameterValue::Number(1.0))))
        .unwrap_err();

    assert!(
        wrong_kind.to_string().contains("priority takes a number"),
        "{wrong_kind}"
    );
    assert!(
        no_field
            .to_string()
            .contains("height is no parameter of a Layer"),
        "{no_field}"
    );
}

#[test]
fn a_number_beyond_a_bound_of_its_field_breaks_it_and_the_bounds_read_as_text() {
    let bound = |value, inclusive| Some(ParameterBound { value, inclusive });
    let opacity = ParameterDefinition {
        min: bound(0.0, true),
        max: bound(100.0, true),
        ..number("opacity")
    };
    let spacing = ParameterDefinition {
        min: bound(0.0, false),
        ..number("spacing")
    };
    let schema = ParameterSchema::new(
        "a Hatch Pattern",
        vec![
            SchemaField::new(opacity),
            SchemaField::new(ParameterDefinition::new(
                "lines",
                "Linienscharen",
                ParameterGroup::General,
                ParameterKind::Table(vec![spacing]),
            )),
        ],
    );

    let opacity = schema.definition("opacity").unwrap();
    assert!(opacity.allows(0.0) && opacity.allows(100.0));
    assert!(!opacity.allows(100.5) && !opacity.allows(-1.0) && !opacity.allows(f64::NAN));
    assert_eq!(opacity.bounds_text(), "from 0 to 100");
    let spacing = schema.definition("lines.spacing").unwrap();
    assert!(spacing.allows(0.1));
    assert!(!spacing.allows(0.0) && !spacing.allows(f64::INFINITY));
    assert_eq!(spacing.bounds_text(), "greater than zero");
}
