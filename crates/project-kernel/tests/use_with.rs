//! „Verwenden mit“ of Hatch Patterns and Assemblies at Seam A (ADR 0001, #181): the field
//! `useWith` as switches of the parameter list, its standard for entries without it, its
//! Validation Errors, and the references that must name an entry of the right use: the cut
//! fill of a Building Material and the Assembly of a wall.

use std::path::Path;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, ParameterSetting,
    ParameterValue, ProjectChange, ValidationSeverity, apply_change, cad_attribute_values,
    create_project, load_project, new_cad_attribute_values, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A new project with the standard set of CAD Attributes, whose entries have no `useWith`.
fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

fn switch(key: &str, on: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(on)),
    }
}

fn change(id: &str, settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
        id: id.to_string(),
        settings,
    }])
}

/// The messages of the diagnostics of `outcome`.
fn messages(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// The entry `id` of the file `path` of the project in `root`.
fn entry(root: &Path, path: &str, id: &str) -> Value {
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join(path)).unwrap()).unwrap();
    json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

/// Gives the entry `id` of the file `path` of the project of `fixture` the field `field`
/// with `value`, past the kernel.
fn set_field(fixture: &ProjectFixture, path: &str, id: &str, field: &str, value: Value) {
    let file = fixture.path().join(path);
    let mut json: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let entry = json["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["id"] == id)
        .unwrap();
    entry[field] = value;
    fixture.write(path, serde_json::to_string_pretty(&json).unwrap());
}

/// The messages of the Validation Errors of the project in `root`.
fn errors(root: &Path) -> Vec<String> {
    validate_project(&load_project(root).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// The values of the switches `useWith.…` of the entry `id` of the project in `root`.
fn use_with_values(root: &Path, id: &str) -> Vec<ParameterSetting> {
    let snapshot = load_project(root).unwrap();
    let entry = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == id)
        .unwrap();
    cad_attribute_values(entry)
        .into_iter()
        .filter(|setting| setting.key.starts_with("useWith."))
        .collect()
}

#[test]
fn a_hatch_pattern_or_assembly_without_use_with_is_for_everything() {
    let fixture = new_project();

    assert_eq!(
        use_with_values(fixture.path(), "hatch-001"),
        [
            switch("useWith.drafting", true),
            switch("useWith.cut", true),
            switch("useWith.cover", true),
        ]
    );
    assert_eq!(
        use_with_values(fixture.path(), "assembly-001"),
        [
            switch("useWith.wall", true),
            switch("useWith.slab", true),
            switch("useWith.roof", true),
        ]
    );
}

#[test]
fn switching_a_use_off_writes_the_list_use_with_of_the_others() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change("hatch-001", vec![switch("useWith.cover", false)]),
    )
    .unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
    assert_eq!(
        entry(fixture.path(), "cad/hatch-patterns.json", "hatch-001"),
        json!({
            "id": "hatch-001", "name": "Vollfläche schwarz", "kind": "solid", "scale": "paper",
            "foregroundPen": 1, "backgroundPen": null, "opacity": 100,
            "useWith": ["drafting", "cut"]
        })
    );

    // The next change keeps the uses it does not name.
    apply_change(
        fixture.path(),
        &change(
            "hatch-001",
            vec![
                switch("useWith.drafting", false),
                switch("useWith.cover", true),
            ],
        ),
    )
    .unwrap();
    assert_eq!(
        entry(fixture.path(), "cad/hatch-patterns.json", "hatch-001")["useWith"],
        json!(["cut", "cover"])
    );
    assert_eq!(
        use_with_values(fixture.path(), "hatch-001"),
        [
            switch("useWith.drafting", false),
            switch("useWith.cut", true),
            switch("useWith.cover", true),
        ]
    );
}

#[test]
fn use_with_names_at_least_one_use_of_its_kind() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change(
            "hatch-001",
            vec![
                switch("useWith.drafting", false),
                switch("useWith.cut", false),
                switch("useWith.cover", false),
            ],
        ),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        messages(&outcome),
        ["Hatch Pattern hatch-001 useWith must name at least one of drafting, cut, cover"]
    );

    set_field(
        &fixture,
        "cad/assemblies.json",
        "assembly-002",
        "useWith",
        json!(["wall", "floor"]),
    );
    set_field(
        &fixture,
        "cad/hatch-patterns.json",
        "hatch-001",
        "useWith",
        json!("cut"),
    );
    assert_eq!(
        errors(fixture.path()),
        [
            "Hatch Pattern hatch-001 useWith must name at least one of drafting, cut, cover",
            "Assembly assembly-002 useWith floor is none of wall, slab, roof",
        ]
    );
}

#[test]
fn the_cut_fill_of_a_building_material_is_a_hatch_pattern_for_the_cut() {
    let fixture = new_project();

    // Beton cuts with Kreuzschraffur 45°, which cannot stop being for the cut.
    let outcome = apply_change(
        fixture.path(),
        &change("hatch-004", vec![switch("useWith.cut", false)]),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        messages(&outcome),
        ["Building Material material-001 cutHatchRef hatch-004 is no Hatch Pattern used with cut"]
    );

    // Nor can a Building Material take a Hatch Pattern that is not for the cut.
    apply_change(
        fixture.path(),
        &change("hatch-001", vec![switch("useWith.cut", false)]),
    )
    .unwrap();
    let outcome = apply_change(
        fixture.path(),
        &change(
            "material-002",
            vec![ParameterSetting {
                key: "cutHatchRef".to_string(),
                value: Some(ParameterValue::Text("hatch-001".to_string())),
            }],
        ),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        messages(&outcome),
        ["Building Material material-002 cutHatchRef hatch-001 is no Hatch Pattern used with cut"]
    );
}

/// `objects/wall-001/object.json`: a straight wall of 4 m on `layer-001` with the Assembly
/// `assembly`.
fn wall_with_assembly(assembly: &str) -> String {
    serde_json::to_string_pretty(&json!({
        "id": "wall-001",
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "name": "Wand",
        "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground" },
        "placement": {
            "coordinateFrame": "project",
            "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
        },
        "parameters": { "height": 2.8, "assemblyRef": assembly }
    }))
    .unwrap()
}

#[test]
fn the_assembly_of_a_wall_is_one_for_walls() {
    let fixture = new_project();
    fixture.write(
        "objects/wall-001/object.json",
        wall_with_assembly("assembly-002"),
    );
    // An old project: the Assembly without `useWith` is for walls too.
    assert_eq!(errors(fixture.path()), Vec::<String>::new());

    let outcome = apply_change(
        fixture.path(),
        &change("assembly-002", vec![switch("useWith.wall", false)]),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        messages(&outcome),
        ["wall wall-001 parameters.assemblyRef assembly-002 is no Assembly used with wall"]
    );

    // A slab Assembly is fine as long as no wall uses it.
    let outcome = apply_change(
        fixture.path(),
        &change("assembly-001", vec![switch("useWith.wall", false)]),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
}

#[test]
fn a_new_entry_is_for_every_use_and_a_new_building_material_cuts_with_a_cut_fill() {
    let fixture = new_project();
    apply_change(
        fixture.path(),
        &change("hatch-001", vec![switch("useWith.cut", false)]),
    )
    .unwrap();
    let snapshot = load_project(fixture.path()).unwrap();
    let value = |kind, key: &str| {
        new_cad_attribute_values(&snapshot, kind)
            .into_iter()
            .find(|setting| setting.key == key)
            .and_then(|setting| setting.value)
    };

    assert_eq!(
        value(CadAttributeKind::BuildingMaterial, "cutHatchRef"),
        Some(ParameterValue::Text("hatch-002".to_string()))
    );
    for (kind, key) in [
        (CadAttributeKind::HatchPattern, "useWith.drafting"),
        (CadAttributeKind::HatchPattern, "useWith.cut"),
        (CadAttributeKind::HatchPattern, "useWith.cover"),
        (CadAttributeKind::Assembly, "useWith.wall"),
        (CadAttributeKind::Assembly, "useWith.slab"),
        (CadAttributeKind::Assembly, "useWith.roof"),
    ] {
        assert_eq!(
            value(kind, key),
            Some(ParameterValue::Switch(true)),
            "{key}"
        );
    }
}

#[test]
fn an_error_of_the_wrong_use_names_the_file_and_the_id_of_the_referring_entry() {
    let fixture = new_project();
    fixture.write(
        "objects/wall-001/object.json",
        wall_with_assembly("assembly-002"),
    );
    // Past the kernel: Beton cuts with hatch-004, the wall uses assembly-002.
    set_field(
        &fixture,
        "cad/hatch-patterns.json",
        "hatch-004",
        "useWith",
        json!(["drafting"]),
    );
    set_field(
        &fixture,
        "cad/assemblies.json",
        "assembly-002",
        "useWith",
        json!(["slab"]),
    );

    let report = validate_project(&load_project(fixture.path()).unwrap());
    let errors: Vec<_> = report
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| {
            (
                diagnostic
                    .path()
                    .map(|path| path.to_string_lossy().replace('\\', "/")),
                diagnostic.project_entity_id().map(str::to_string),
                diagnostic.message().to_string(),
            )
        })
        .collect();
    let at = |path: &str, id: &str, message: &str| {
        (
            Some(path.to_string()),
            Some(id.to_string()),
            message.to_string(),
        )
    };
    assert_eq!(
        errors,
        [
            at(
                "cad/building-materials.json",
                "material-001",
                "Building Material material-001 cutHatchRef hatch-004 is no Hatch Pattern used \
                 with cut"
            ),
            at(
                "objects/wall-001/object.json",
                "wall-001",
                "wall wall-001 parameters.assemblyRef assembly-002 is no Assembly used with wall"
            ),
        ]
    );
}
