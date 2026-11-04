//! Felder der Wand als Tabelle (#263): one entry per field of the wall with its definition,
//! the path of its value, its standard value and the value of a new wall, at the interface of
//! the table. The parameter list, reading, the standard values of a new wall and the bounds
//! that validation checks come from the entries.

use project_kernel::{
    ComponentKind, ComponentModule, ParameterSchema, ParameterValue, ProjectRecord,
    ProjectSnapshot, component_module, load_project, wall_fields,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn wall() -> &'static dyn ComponentModule {
    component_module(&ComponentKind::Wall).expect("the wall has a module")
}

fn table() -> ParameterSchema {
    wall_fields()
}

#[test]
fn every_parameter_of_the_wall_is_an_entry_of_the_table_in_its_order() {
    let list = wall()
        .parameter_list()
        .expect("the wall has a parameter list");

    assert_eq!(list, table().parameter_list());
    let keys = list
        .iter()
        .map(|parameter| parameter.key.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            "height",
            "referenceSide",
            "referenceLayerBoundary",
            "referenceOffset",
            "arcAngle",
            "inclination",
            "baseStorey",
            "baseOffset",
            "topStorey",
            "topOffset",
            "structure",
            "thickness",
            "materialRef",
            "assemblyRef",
            "layerRef",
            "hatchOrientation",
            "cutContourPen",
            "cutContourLineTypeRef",
            "boundaryPen",
            "boundaryLineTypeRef",
            "surface",
            "separateSides",
            "sideSurfaces.left",
            "sideSurfaces.right",
            "sideSurfaces.start",
            "sideSurfaces.end",
            "sideSurfaces.top",
            "sideSurfaces.bottom",
        ]
    );
}

/// The project of the wall `wall-001` with `parameters` (JSON) and `placement` after its axis
/// (JSON, with a leading comma), 4 m long on the ground storey.
fn project(placement: &str, parameters: &str) -> (ProjectFixture, ProjectSnapshot) {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        format!(
            r#"{{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[0,0,0],[4,0,0]]{placement}}},"parameters":{parameters}}}"#
        ),
    );
    let snapshot = load_project(fixture.path()).expect("the project loads");
    (fixture, snapshot)
}

fn wall_record(snapshot: &ProjectSnapshot) -> (&ProjectRecord, &Value) {
    let object = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == "wall-001")
        .expect("the wall is in the project");
    let record = snapshot
        .record(object.record_path())
        .expect("the wall has a record");
    (record, record.json().expect("the record is JSON"))
}

fn messages(snapshot: &ProjectSnapshot) -> Vec<String> {
    let (record, json) = wall_record(snapshot);
    wall()
        .validate(snapshot, record, json)
        .iter()
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn a_new_wall_starts_with_the_values_of_the_entries() {
    let (_fixture, snapshot) = project("", r#"{"height":2.8,"thickness":0.24}"#);

    let standard = wall()
        .standard_values(&snapshot)
        .expect("the wall has standard values");

    assert_eq!(standard, table().initial_values(&snapshot));
    let value = |key: &str| {
        standard
            .iter()
            .find(|setting| setting.key == key)
            .and_then(|setting| setting.value.clone())
    };
    assert_eq!(value("height"), Some(ParameterValue::Number(2.8)));
    assert_eq!(value("thickness"), Some(ParameterValue::Number(0.24)));
    assert_eq!(value("inclination"), Some(ParameterValue::Number(0.0)));
    assert_eq!(value("topStorey"), None);
}

#[test]
fn a_field_the_record_lacks_reads_as_the_standard_value_of_its_entry() {
    let (_fixture, snapshot) = project("", r#"{"height":2.8,"thickness":0.24}"#);
    let (_, json) = wall_record(&snapshot);
    let table = table();

    for (key, standard) in [
        ("referenceSide", ParameterValue::Text("center".to_string())),
        ("arcAngle", ParameterValue::Number(0.0)),
        ("inclination", ParameterValue::Number(0.0)),
        ("baseOffset", ParameterValue::Number(0.0)),
        (
            "hatchOrientation",
            ParameterValue::Text("global".to_string()),
        ),
        ("cutContourPen", ParameterValue::Number(1.0)),
    ] {
        let field = table.field(key).expect("the field has an entry");
        assert_eq!(field.standard, Some(standard.clone()), "{key}");
        assert_eq!(wall().read(&snapshot, json, key), Some(standard), "{key}");
    }
    assert_eq!(wall().read(&snapshot, json, "boundaryPen"), None);
}

#[test]
fn validation_checks_the_bounds_of_the_entries() {
    let table = table();
    let bounds = |key: &str| {
        table
            .definition(key)
            .expect("the field has an entry")
            .bounds_text()
    };
    assert_eq!(bounds("height"), "greater than zero");
    assert_eq!(bounds("inclination"), "greater than -90 and less than 90");
    assert_eq!(bounds("arcAngle"), "greater than -360 and less than 360");
    assert_eq!(bounds("cutContourPen"), "from 1 to 255");

    let (_fixture, inside) = project(
        r#","arcAngle":-359.5"#,
        r#"{"height":0.01,"thickness":0.24,"inclination":0}"#,
    );
    assert_eq!(messages(&inside), Vec::<String>::new());
    let (_fixture, beyond) = project(
        r#","arcAngle":360"#,
        r#"{"height":0,"thickness":0.24,"inclination":90}"#,
    );
    assert_eq!(
        messages(&beyond),
        [
            "wall wall-001 placement.arcAngle must be a number of degrees greater than -360 and less than 360",
            "wall wall-001 parameters.height must be greater than zero",
            "wall wall-001 parameters.inclination must be a number of degrees greater than -90 and less than 90",
        ]
    );
    let (_fixture, leaning) = project("", r#"{"height":2.8,"thickness":0.24,"inclination":89.5}"#);
    assert_eq!(messages(&leaning), Vec::<String>::new());
}
