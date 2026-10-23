//! „Verwenden mit“ at Seam B (ADR 0001, #181): a reference with a filter offers only the
//! entries for its use, the cut fill of a Building Material only Hatch Patterns for the
//! cut, the Assembly of a wall only Assemblies for walls.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, Orchestrator, ParameterSetting,
    ParameterValue,
};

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
            vec!["hatch-solid".to_string(), "hatch-diagonal".to_string()],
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
            vec!["hatch-diagonal".to_string()],
            vec!["assembly-exterior-wall".to_string()]
        )
    );
}
