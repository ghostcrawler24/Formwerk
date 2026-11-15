//! Der Baustoff „Allgemein“ (#214): die weiße Vollfläche im Standardsatz, seine Ergänzung
//! beim Öffnen eines älteren Projekts und seine Rolle als Standard-Baustoff der Wand, an
//! Seam A (ADR 0001).

use project_kernel::{
    ChangeStatus, ParameterValue, ProjectChange, apply_change, create_project, load_project,
    tool_standard_values,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

fn read_json(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

fn standard_material(fixture: &ProjectFixture) -> Option<String> {
    let snapshot = load_project(fixture.path()).unwrap();
    tool_standard_values(&snapshot, "wall")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == "materialRef")
        .and_then(|setting| match setting.value {
            Some(ParameterValue::Text(text)) => Some(text),
            _ => None,
        })
}

fn entry(file: &Value, id: &str) -> Value {
    file["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .unwrap_or_else(|| panic!("no entry {id}"))
        .clone()
}

#[test]
fn a_new_project_has_the_general_material_as_a_white_solid_with_priority_500_and_the_wall_starts_with_it()
 {
    let fixture = new_project();

    let materials = read_json(&fixture, "cad/building-materials.json");
    let general = entry(&materials, "material-006");
    assert_eq!(general["name"], "Allgemein");
    assert_eq!(general["priority"], 500);
    assert_eq!(general["cutHatchRef"], "hatch-007");
    assert_eq!(general["surfaceRef"], "surface-006");
    assert_eq!(general["cutForegroundPen"], 9, "the cut is drawn in white");
    let hatch = entry(&read_json(&fixture, "cad/hatch-patterns.json"), "hatch-007");
    assert_eq!(hatch["kind"], "solid");
    assert_eq!(hatch["foregroundPen"], 9);
    let surface = entry(&read_json(&fixture, "cad/surfaces.json"), "surface-006");
    assert_eq!(surface["name"], "Weiß");
    assert_eq!(surface["color"], "#ffffff");
    assert_eq!(surface["texture"], Value::Null);
    assert_eq!(entry(&materials, "material-001")["name"], "Beton");

    assert_eq!(standard_material(&fixture), Some("material-006".into()));
    let report = project_kernel::validate_project(&load_project(fixture.path()).unwrap());
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
}

/// A project of M3.4: the standard set without the general material.
fn project_without_general_material() -> ProjectFixture {
    let fixture = new_project();
    for (path, id) in [
        ("cad/building-materials.json", "material-006"),
        ("cad/hatch-patterns.json", "hatch-007"),
        ("cad/surfaces.json", "surface-006"),
    ] {
        let mut file = read_json(&fixture, path);
        file["entries"]
            .as_array_mut()
            .unwrap()
            .retain(|e| e["id"] != id);
        fixture.write(path, serde_json::to_string_pretty(&file).unwrap() + "\n");
    }
    let mut counters = read_json(&fixture, "id-counters.json");
    for (prefix, number) in [("material", 5), ("hatch", 6), ("surface", 5)] {
        counters["counters"][prefix] = json!(number);
    }
    fixture.write(
        "id-counters.json",
        serde_json::to_string_pretty(&counters).unwrap() + "\n",
    );
    fixture
}

#[test]
fn opening_an_older_project_adds_the_general_material_and_leaves_the_other_ids() {
    let fixture = project_without_general_material();
    assert_eq!(standard_material(&fixture), Some("material-001".into()));
    let before = read_json(&fixture, "cad/building-materials.json");

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let materials = read_json(&fixture, "cad/building-materials.json");
    // The fixture is a new project, so „Glas“ (#302, material-007) stays in place and
    // „Allgemein“ follows it with the next free ID.
    assert_eq!(materials["entries"][6]["id"], "material-008");
    assert_eq!(materials["entries"][6]["name"], "Allgemein");
    assert_eq!(
        materials["entries"].as_array().unwrap()[..6],
        before["entries"].as_array().unwrap()[..]
    );
    assert_eq!(
        read_json(&fixture, "id-counters.json")["counters"]["material"],
        8
    );
    assert_eq!(standard_material(&fixture), Some("material-008".into()));

    // Opening again adds nothing more.
    let again = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();
    assert!(again.changed_records().is_empty());
}

#[test]
fn without_the_general_material_and_no_way_to_add_it_the_wall_starts_with_the_first_material() {
    let fixture = project_without_general_material();
    // The file of Hatch Patterns is not readable, so the material cannot get its hatch.
    fixture.write("cad/hatch-patterns.json", "not json");
    let before = read_json(&fixture, "cad/building-materials.json");

    let _ = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes);

    assert_eq!(
        read_json(&fixture, "cad/building-materials.json"),
        before,
        "nothing is added"
    );
    assert_eq!(standard_material(&fixture), Some("material-001".into()));
}
