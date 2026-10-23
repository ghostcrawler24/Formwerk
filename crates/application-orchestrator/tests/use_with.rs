//! „Verwenden mit“ at Seam B (ADR 0001, #181): a reference with a filter offers only the
//! entries for its use, the cut fill of a Building Material only Hatch Patterns for the
//! cut, the Assembly of a wall only Assemblies for walls; a preset Assembly that is not for
//! walls falls back like a missing one.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeOperation, ChangeStatus, NewWall, Orchestrator,
    ParameterSetting, ParameterValue,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

/// The IDs `orchestrator` offers for the cut fill of a Building Material and for the
/// Assembly of a wall.
fn offered(orchestrator: &Orchestrator) -> (Vec<String>, Vec<String>) {
    let values = |options: &[application_orchestrator::ParameterOption]| {
        options
            .iter()
            .map(|option| option.value.clone())
            .collect::<Vec<_>>()
    };
    let attributes = orchestrator.cad_attributes().unwrap();
    let materials = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::BuildingMaterial)
        .unwrap();
    let cut_fill = materials
        .parameters
        .iter()
        .find(|parameter| parameter.key == "cutHatchRef")
        .unwrap();
    let wall = orchestrator.parameter_list("wall").unwrap();
    let assembly = wall
        .iter()
        .find(|parameter| parameter.key == "assemblyRef")
        .unwrap();
    (values(&cut_fill.options), values(&assembly.options))
}

#[test]
fn the_cut_fill_and_the_assembly_of_a_wall_offer_only_entries_for_their_use() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // Without `useWith` every entry is for every use.
    assert_eq!(
        offered(&orchestrator),
        (
            // „Allgemein“ (#214) was added on opening, with its Hatch Pattern.
            vec![
                "hatch-solid".to_string(),
                "hatch-diagonal".to_string(),
                "hatch-001".to_string()
            ],
            vec![
                "assembly-exterior-wall".to_string(),
                "assembly-floor-slab".to_string()
            ]
        )
    );

    let text = |id: &str| ParameterValue::Text(id.to_string());
    let changed = orchestrator
        .change_cad_attributes(&[
            CadAttributeEdit::Change {
                id: "material-white-plaster".to_string(),
                settings: vec![set("cutHatchRef", text("hatch-diagonal"))],
            },
            CadAttributeEdit::Change {
                id: "hatch-solid".to_string(),
                settings: vec![set("useWith.cut", ParameterValue::Switch(false))],
            },
            CadAttributeEdit::Change {
                id: "assembly-floor-slab".to_string(),
                settings: vec![set("useWith.wall", ParameterValue::Switch(false))],
            },
        ])
        .unwrap();
    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );

    assert_eq!(
        offered(&orchestrator),
        (
            vec!["hatch-diagonal".to_string(), "hatch-001".to_string()],
            vec!["assembly-exterior-wall".to_string()]
        )
    );
}

#[test]
fn a_preset_assembly_that_is_not_for_walls_falls_back_to_the_thickness_with_a_notice() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "assembly-floor-slab".to_string(),
            settings: vec![set("useWith.wall", ParameterValue::Switch(false))],
        }])
        .unwrap();
    assert_eq!(changed.status, ChangeStatus::Accepted);

    let text = |id: &str| ParameterValue::Text(id.to_string());
    let result = orchestrator
        .create_wall(&NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 10.0],
            end: [4.0, 10.0],
            parameters: vec![
                set("height", ParameterValue::Number(2.8)),
                set("thickness", ParameterValue::Number(0.3)),
                set("structure", text("assembly")),
                set("assemblyRef", text("assembly-floor-slab")),
            ],
            connections: Default::default(),
        })
        .unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Der Aufbau „assembly-floor-slab“ der Voreinstellung ist nicht für Wände; \
             die Wand hat die Dicke 0,30 m ohne Baustoff."
        )
    );
    let created = result
        .entries
        .iter()
        .find(|entry| entry.operation == ChangeOperation::Created)
        .unwrap();
    let path = project.path().join(&created.record_path);
    let record: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(record["parameters"]["thickness"], json!(0.3));
    assert_eq!(record["parameters"].get("assemblyRef"), None);
}
