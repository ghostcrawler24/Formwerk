//! CAD-Attribute in der Change Summary (#358): pro Eintrag und Feld, nicht pro Datei; ein
//! Stift eines Stiftsets ist ein Entry für sich; Umformatieren ergibt nichts. At Seam A
//! (ADR 0001).

use project_kernel::{
    ChangeEntry, ChangeOperation, ChangeSummary, ParameterState, load_project,
    summarize_project_change,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const LAYERS: &str = r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true, "locked": false },
    { "id": "layer-002", "name": "Decke", "visible": true, "locked": false }
  ]
}"#;

fn pen_set(color_of_pen_3: &str) -> String {
    format!(
        r##"{{ "recordSchemaVersion": 1, "entries": [ {{ "id": "pen-set-001", "name": "Standard",
  "pens": [
    {{ "number": 1, "color": "#000000", "width": 0.1 }},
    {{ "number": 2, "color": "#111111", "width": 0.2 }},
    {{ "number": 3, "color": "{color_of_pen_3}", "width": 0.3 }}
  ] }} ] }}"##
    )
}

fn summary_after(before_files: &[(&str, String)], after_files: &[(&str, String)]) -> ChangeSummary {
    let fixture = ProjectFixture::empty_project();
    for (path, text) in before_files {
        fixture.write(path, text);
    }
    let before = load_project(fixture.path()).unwrap();
    for (path, text) in after_files {
        fixture.write(path, text);
    }
    let after = load_project(fixture.path()).unwrap();
    summarize_project_change(&before, &after)
}

fn entry<'a>(summary: &'a ChangeSummary, id: &str) -> &'a ChangeEntry {
    summary
        .entries()
        .iter()
        .find(|entry| entry.entity_id() == id)
        .unwrap_or_else(|| panic!("no entry {id}: {summary:?}"))
}

#[test]
fn a_changed_layer_is_one_entry_named_after_it_with_its_field() {
    let summary = summary_after(
        &[("cad/layers.json", LAYERS.to_string())],
        &[(
            "cad/layers.json",
            LAYERS.replacen(r#""locked": false"#, r#""locked": true"#, 1),
        )],
    );

    assert_eq!(summary.entries().len(), 1, "{summary:?}");
    let layer = entry(&summary, "layer-001");
    assert_eq!(layer.operation(), ChangeOperation::Updated);
    assert_eq!(layer.attribute_name(), Some("Wand"));
    let change = &layer.parameter_changes()[0];
    assert_eq!(change.path(), "locked");
    assert_eq!(change.before(), &ParameterState::Set(json!(false)));
    assert_eq!(change.after(), &ParameterState::Set(json!(true)));
}

#[test]
fn a_new_line_type_is_a_created_entry() {
    let summary = summary_after(
        &[],
        &[(
            "cad/line-types.json",
            r#"{ "recordSchemaVersion": 1, "entries": [ { "id": "line-type-009", "name": "Gestrichelt" } ] }"#
                .to_string(),
        )],
    );

    let line_type = entry(&summary, "line-type-009");
    assert_eq!(line_type.operation(), ChangeOperation::Created);
    assert_eq!(line_type.attribute_name(), Some("Gestrichelt"));
}

#[test]
fn a_deleted_type_is_a_deleted_entry_with_the_other_types_of_its_file_untouched() {
    let types =
        |entries: &str| format!(r#"{{ "recordSchemaVersion": 1, "entries": [ {entries} ] }}"#);
    let f01 = r#"{ "id": "window-type-001", "code": "F01", "name": "Holz" }"#;
    let f02 = r#"{ "id": "window-type-002", "code": "F02", "name": "Alu" }"#;
    let summary = summary_after(
        &[("cad/window-types.json", types(&format!("{f01},{f02}")))],
        &[("cad/window-types.json", types(f02))],
    );

    assert_eq!(summary.entries().len(), 1, "{summary:?}");
    let deleted = entry(&summary, "window-type-001");
    assert_eq!(deleted.operation(), ChangeOperation::Deleted);
    assert_eq!(deleted.attribute_name(), Some("Holz"));
}

#[test]
fn of_a_pen_set_only_the_changed_pen_is_an_entry() {
    let summary = summary_after(
        &[("cad/pen-sets.json", pen_set("#222222"))],
        &[("cad/pen-sets.json", pen_set("#ff0000"))],
    );

    assert_eq!(summary.entries().len(), 1, "{summary:?}");
    let pen = entry(&summary, "pen-set-001/pen-3");
    assert_eq!(pen.operation(), ChangeOperation::Updated);
    assert_eq!(pen.attribute_name(), Some("Standard"));
    assert_eq!(pen.pen(), Some(3));
    let change = &pen.parameter_changes()[0];
    assert_eq!(change.path(), "color");
    assert_eq!(change.before(), &ParameterState::Set(json!("#222222")));
    assert_eq!(change.after(), &ParameterState::Set(json!("#ff0000")));
}

#[test]
fn a_changed_field_of_the_pen_set_and_of_a_pen_are_two_entries() {
    let renamed = pen_set("#ff0000").replace("Standard", "Plot");
    let summary = summary_after(
        &[("cad/pen-sets.json", pen_set("#222222"))],
        &[("cad/pen-sets.json", renamed)],
    );

    assert_eq!(summary.entries().len(), 2, "{summary:?}");
    assert_eq!(
        entry(&summary, "pen-set-001").parameter_changes()[0].path(),
        "name"
    );
    assert_eq!(entry(&summary, "pen-set-001/pen-3").pen(), Some(3));
}

#[test]
fn only_reformatting_a_cad_attribute_file_gives_nothing() {
    let reformatted = r#"{"entries":[{"locked":false,"visible":true,"name":"Wand","id":"layer-001"},
{"id":"layer-002","name":"Decke","visible":true,"locked":false}],"recordSchemaVersion":1}"#;
    let summary = summary_after(
        &[
            ("cad/layers.json", LAYERS.to_string()),
            ("cad/pen-sets.json", pen_set("#222222")),
        ],
        &[
            ("cad/layers.json", reformatted.to_string()),
            (
                "cad/pen-sets.json",
                pen_set("#222222").replace(", ", ",\n   "),
            ),
        ],
    );

    assert!(summary.is_empty(), "{summary:?}");
}
