//! Der Oberflächen-Katalog (#189) at Seam B (ADR 0001): the list of the Surfaces brings the
//! catalogue as its supplied entries; „Übernehmen“ creates the chosen one as one new entry
//! with an ID of its own, in one Undo Step „Oberfläche übernehmen“, and nothing else of the
//! catalogue goes into the project.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, CadAttributeList, ChangeStatus, ParameterSetting,
    ParameterValue,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn surfaces(attributes: &[CadAttributeList]) -> &CadAttributeList {
    attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::Surface)
        .unwrap()
}

#[test]
fn uebernehmen_creates_one_surface_of_the_catalogue_in_the_undo_step_oberflaeche_uebernehmen() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let attributes = orchestrator.cad_attributes().unwrap();
    let before = surfaces(&attributes);
    let catalogue: Vec<&str> = before
        .supplied
        .iter()
        .map(|supplied| supplied.name.as_str())
        .collect();
    assert_eq!(catalogue.len(), 30, "{catalogue:?}");
    assert!(catalogue.contains(&"Lochblech verzinkt"), "{catalogue:?}");
    assert!(
        before
            .entries
            .iter()
            .all(|entry| !catalogue.contains(&entry.name.as_str())),
        "{:?}",
        before.entries
    );
    let chosen = before
        .supplied
        .iter()
        .find(|supplied| supplied.name == "Lochblech verzinkt")
        .unwrap();
    let settings = chosen
        .values
        .iter()
        .map(|value| ParameterSetting {
            key: value.key.clone(),
            value: value.value.clone(),
        })
        .collect();

    let taken = orchestrator
        .change_cad_attributes_named(
            &[CadAttributeEdit::Create {
                kind: CadAttributeKind::Surface,
                settings,
            }],
            "Oberfläche übernehmen",
        )
        .unwrap();

    assert_eq!(taken.status, ChangeStatus::Accepted, "{:?}", taken.message);
    assert_eq!(taken.state.undo_steps, ["Oberfläche übernehmen"]);
    let attributes = orchestrator.cad_attributes().unwrap();
    let after = surfaces(&attributes);
    assert_eq!(after.entries.len(), before.entries.len() + 1);
    let new = after.entries.last().unwrap();
    assert_eq!(new.name, "Lochblech verzinkt");
    assert!(
        before.entries.iter().all(|entry| entry.id != new.id),
        "{}",
        new.id
    );
    let value = |key: &str| {
        new.values
            .iter()
            .find(|value| value.key == key)
            .and_then(|value| value.value.clone())
    };
    assert_eq!(
        value("texture"),
        Some(ParameterValue::Text("builtin:lochblech".to_string()))
    );
    assert_eq!(value("textureAlpha"), Some(ParameterValue::Switch(true)));
    // The other Surfaces of the catalogue stay out of the project.
    assert_eq!(
        after
            .entries
            .iter()
            .filter(|entry| catalogue.contains(&entry.name.as_str()))
            .count(),
        1
    );
}
