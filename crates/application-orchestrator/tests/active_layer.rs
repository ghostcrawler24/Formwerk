//! Aktive Ebene (#177) at Seam B (ADR 0001): a new wall that lands on a hidden Layer, with
//! the Layer the UI sends (the active Layer or that of the Werkzeug-Voreinstellungen) or the
//! one it falls back to, is accepted, and the result carries a notice naming that Layer.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, NewWall, Orchestrator, ParameterSetting,
    ParameterValue, WallChain,
};

mod support;
use support::{ProjectFixture, UserDataFolder, orchestrator};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

/// A new project (its standard set has the Layer „Wand“, `layer-001`) with the hidden Layer
/// „Möbel“ (`layer-002`).
fn project_with_hidden_layer(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    let created = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![
                set("name", text("Möbel")),
                set("visible", ParameterValue::Switch(false)),
            ],
        }])
        .unwrap();
    assert_eq!(
        created.status,
        ChangeStatus::Accepted,
        "{:?}",
        created.message
    );
    folder
}

/// A wall on the ground Storey from `start` to `end` on the Layer `layer`.
fn wall_on(layer: &str, start: [f64; 2], end: [f64; 2]) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
            set("layerRef", text(layer)),
        ],
        connections: Default::default(),
    }
}

#[test]
fn a_new_wall_on_a_hidden_layer_is_created_with_a_notice_naming_the_layer() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let folder = project_with_hidden_layer(&mut orchestrator);

    let hidden = orchestrator
        .create_wall(&wall_on("layer-002", [0.0, 0.0], [4.0, 0.0]))
        .unwrap();

    assert_eq!(
        hidden.status,
        ChangeStatus::Accepted,
        "{:?}",
        hidden.message
    );
    assert!(folder.path().join("objects/wall-001/object.json").is_file());
    assert_eq!(
        hidden.notice.as_deref(),
        Some("Die neue Wand liegt auf dem ausgeblendeten Layer „Möbel“ und ist nicht zu sehen.")
    );

    let shown = orchestrator
        .create_wall(&wall_on("layer-001", [0.0, 2.0], [4.0, 2.0]))
        .unwrap();

    assert_eq!(shown.status, ChangeStatus::Accepted, "{:?}", shown.message);
    assert_eq!(shown.notice, None);
}

#[test]
fn the_walls_of_a_rectangle_on_a_hidden_layer_carry_the_notice_once() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let _folder = project_with_hidden_layer(&mut orchestrator);
    let rectangle = [
        ([0.0, 0.0], [5.0, 0.0]),
        ([5.0, 0.0], [5.0, 4.0]),
        ([5.0, 4.0], [0.0, 4.0]),
        ([0.0, 4.0], [0.0, 0.0]),
    ]
    .map(|(start, end)| wall_on("layer-002", start, end));

    let result = orchestrator
        .create_walls(&rectangle, WallChain::Closed)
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
            "Die neuen Wände liegen auf dem ausgeblendeten Layer „Möbel“ und sind nicht zu sehen."
        )
    );
}

#[test]
fn a_missing_layer_falls_back_to_the_first_layer_and_the_notice_says_that_one_is_hidden() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let _folder = project_with_hidden_layer(&mut orchestrator);
    let hidden = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "layer-001".to_string(),
            settings: vec![set("visible", ParameterValue::Switch(false))],
        }])
        .unwrap();
    assert_eq!(
        hidden.status,
        ChangeStatus::Accepted,
        "{:?}",
        hidden.message
    );

    let result = orchestrator
        .create_wall(&wall_on("layer-009", [0.0, 0.0], [4.0, 0.0]))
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
            "Den Layer „layer-009“ der Voreinstellung gibt es im Projekt nicht; die Wand liegt \
             auf „Wand“. Die neue Wand liegt auf dem ausgeblendeten Layer „Wand“ und ist nicht \
             zu sehen."
        )
    );
}
