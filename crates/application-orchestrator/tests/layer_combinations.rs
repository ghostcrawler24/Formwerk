//! Layer-Kombinationen (#176) at Seam B (ADR 0001): the orchestrator hands the combinations
//! on as a kind of CAD Attribute, and the Ebenen-Panel saves and applies them through
//! „Attribute ändern“ under a name of their own: applying changes exactly the Layers that
//! differ, in one Undo Step „Layer-Kombination anwenden“ with a Change Entry per Layer.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeEntry, ChangeOperation, ChangeStatus,
    ObjectParameter, ParameterSetting, ParameterValue,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

/// A row of a combination: the Layer and its `visible`, `locked`, `wireframe` and
/// `intersectionGroup`.
fn row(
    layer: &str,
    visible: bool,
    locked: bool,
    wireframe: bool,
    group: f64,
) -> Vec<ParameterSetting> {
    vec![
        set("layerRef", text(layer)),
        set("visible", ParameterValue::Switch(visible)),
        set("locked", ParameterValue::Switch(locked)),
        set("wireframe", ParameterValue::Switch(wireframe)),
        set("intersectionGroup", ParameterValue::Number(group)),
    ]
}

fn updated(layer: &str) -> ChangeEntry {
    ChangeEntry {
        entity_id: layer.to_string(),
        operation: ChangeOperation::Updated,
        record_path: "cad/layers.json".to_string(),
    }
}

#[test]
fn applying_a_combination_changes_exactly_the_layers_that_differ_in_one_named_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let new_layer = |name: &str| CadAttributeEdit::Create {
        kind: CadAttributeKind::Layer,
        settings: vec![
            set("name", text(name)),
            set("visible", ParameterValue::Switch(true)),
        ],
    };
    // „Wand“ (layer-001, the three walls), „Möbel“ (layer-002), „Stützen“ (layer-003).
    orchestrator
        .change_cad_attributes(&[new_layer("Möbel"), new_layer("Stützen")])
        .unwrap();

    let saved = orchestrator
        .change_cad_attributes_named(
            &[CadAttributeEdit::Create {
                kind: CadAttributeKind::LayerCombination,
                settings: vec![
                    set("name", text("Baueingabe")),
                    set(
                        "layers",
                        ParameterValue::Rows(vec![
                            row("layer-001", false, false, false, 1.0),
                            row("layer-002", true, true, true, 0.0),
                            // As it is: applying leaves it alone.
                            row("layer-003", true, false, false, 1.0),
                        ]),
                    ),
                ],
            }],
            "Layer-Kombination speichern",
        )
        .unwrap();

    assert_eq!(saved.status, ChangeStatus::Accepted, "{:?}", saved.message);
    assert_eq!(
        saved.state.undo.as_deref(),
        Some("Layer-Kombination speichern")
    );
    let attributes = orchestrator.cad_attributes().unwrap();
    let combinations = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::LayerCombination)
        .expect("the combinations should be a kind of their own");
    assert_eq!(combinations.entries.len(), 1);
    let baueingabe = &combinations.entries[0];
    assert_eq!(baueingabe.id, "layer-combination-001");
    assert_eq!(baueingabe.name, "Baueingabe");
    assert_eq!(baueingabe.usages, 0);
    // A combination naming a Layer is no use of it.
    let layers = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::Layer)
        .unwrap();
    let usages: Vec<u32> = layers.entries.iter().map(|entry| entry.usages).collect();
    assert_eq!(usages, [3, 0, 0]);

    // What the panel sends for „Anwenden“: each Layer that differs, with what differs.
    let applied = orchestrator
        .change_cad_attributes_named(
            &[
                CadAttributeEdit::Change {
                    id: "layer-001".to_string(),
                    settings: vec![set("visible", ParameterValue::Switch(false))],
                },
                CadAttributeEdit::Change {
                    id: "layer-002".to_string(),
                    settings: vec![
                        set("locked", ParameterValue::Switch(true)),
                        set("wireframe", ParameterValue::Switch(true)),
                        set("intersectionGroup", ParameterValue::Number(0.0)),
                    ],
                },
            ],
            "Layer-Kombination anwenden",
        )
        .unwrap();

    assert_eq!(
        applied.status,
        ChangeStatus::Accepted,
        "{:?}",
        applied.message
    );
    assert_eq!(
        applied.state.undo.as_deref(),
        Some("Layer-Kombination anwenden")
    );
    // The newest first.
    assert_eq!(
        applied.state.undo_steps,
        [
            "Layer-Kombination anwenden",
            "Layer-Kombination speichern",
            "Attribute ändern"
        ]
    );
    assert_eq!(
        applied.entries,
        [updated("layer-001"), updated("layer-002")]
    );
    // The walls of the hidden „Wand“ leave the scene.
    assert!(
        applied
            .state
            .scenes
            .iter()
            .all(|scene| scene.walls.is_empty())
    );
    let attributes = orchestrator.cad_attributes().unwrap();
    let layers = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::Layer)
        .unwrap();
    let value = |layer: usize, key: &str| {
        layers.entries[layer]
            .values
            .iter()
            .find(|value: &&ObjectParameter| value.key == key)
            .and_then(|value| value.value.clone())
    };
    assert_eq!(value(1, "wireframe"), Some(ParameterValue::Switch(true)));
    assert_eq!(
        value(1, "intersectionGroup"),
        Some(ParameterValue::Number(0.0))
    );
    assert_eq!(value(2, "locked"), Some(ParameterValue::Switch(false)));

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        undone.state.redo.as_deref(),
        Some("Layer-Kombination anwenden")
    );
    assert!(
        undone
            .state
            .scenes
            .iter()
            .any(|scene| !scene.walls.is_empty())
    );
}
