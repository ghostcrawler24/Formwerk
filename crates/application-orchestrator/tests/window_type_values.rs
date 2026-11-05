//! Typwerte überschreiben, in den Typ übernehmen, zurücksetzen, als Typ speichern (#345) at
//! Seam B (ADR 0001): the values of a window say which are overridden, and each of the three
//! commands is one Undo Step with a Change Entry per file, which Rückgängig and Wiederholen
//! take back and do again.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeEntry, ChangeOperation, ChangeResult, ChangeStatus,
    NewWindow, ObjectParameter, OpeningAnchor, OpeningTypeSave, OpeningTypeValue, Orchestrator,
    ParameterSetting, ParameterValue, ValueOrigin, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

fn set(key: &str, value: Option<ParameterValue>) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value,
    }
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

/// A new project (with the standard set F01–F03) with `wall-001` from (0, 0) to (6, 0), the
/// Window Type `window-type-004` „F04“ with a frame 9 cm deep, and the windows `window-001`
/// (centre at 1.5 m) and `window-002` (at 4.5 m) of that type.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Create {
                kind: CadAttributeKind::WindowType,
                settings: vec![
                    set("name", text("Holz-Metall")),
                    set("frame.depth", number(0.09)),
                ],
            }])
            .unwrap(),
    );
    for distance in [1.5, 4.5] {
        assert_accepted(
            &orchestrator
                .create_window(&NewWindow {
                    host_ref: "wall-001".to_string(),
                    distance,
                    anchor: OpeningAnchor::Center,
                    exterior_side: WallSide::Left,
                    parameters: vec![set("typeRef", text("window-type-004"))],
                })
                .unwrap(),
        );
    }
    folder
}

fn values(orchestrator: &Orchestrator, ids: &[&str]) -> Vec<ObjectParameter> {
    let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
    orchestrator.object_parameters(&ids).unwrap()
}

fn parameter<'p>(values: &'p [ObjectParameter], key: &str) -> &'p ObjectParameter {
    values
        .iter()
        .find(|parameter| parameter.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter"))
}

fn depth(orchestrator: &Orchestrator, id: &str) -> Option<ParameterValue> {
    parameter(&values(orchestrator, &[id]), "frame.depth")
        .value
        .clone()
}

fn override_depth(orchestrator: &mut Orchestrator, depth: f64) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["window-001".to_string()],
                &[set("frame.depth", number(depth))],
            )
            .unwrap(),
    );
}

fn depth_of_window_001() -> OpeningTypeValue {
    OpeningTypeValue {
        entity_id: "window-001".to_string(),
        key: "frame.depth".to_string(),
    }
}

/// The Change Entries of `result` as entity, operation and path.
fn entries(result: &ChangeResult) -> Vec<(String, ChangeOperation, String)> {
    result
        .entries
        .iter()
        .map(
            |ChangeEntry {
                 entity_id,
                 operation,
                 record_path,
             }| { (entity_id.clone(), *operation, record_path.clone()) },
        )
        .collect()
}

fn updated(id: &str, path: &str) -> (String, ChangeOperation, String) {
    (id.to_string(), ChangeOperation::Updated, path.to_string())
}

#[test]
fn the_values_of_a_window_say_which_come_from_its_type_and_which_it_overrides() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    override_depth(&mut orchestrator, 0.1);

    let own = values(&orchestrator, &["window-001"]);

    assert_eq!(
        parameter(&own, "frame.depth").origin,
        Some(ValueOrigin::Override)
    );
    assert_eq!(
        parameter(&own, "frame.width").origin,
        Some(ValueOrigin::Type)
    );
    assert_eq!(parameter(&own, "width").origin, None);
    // Of two windows a value is overridden if one of them overrides it.
    let both = values(&orchestrator, &["window-001", "window-002"]);
    assert_eq!(
        parameter(&both, "frame.depth").origin,
        Some(ValueOrigin::Override)
    );
    assert_eq!(
        parameter(&both, "frame.width").origin,
        Some(ValueOrigin::Type)
    );
}

#[test]
fn take_into_type_is_one_undo_step_over_the_type_and_the_window() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    override_depth(&mut orchestrator, 0.1);

    let done = orchestrator.take_into_type(&depth_of_window_001()).unwrap();

    assert_accepted(&done);
    assert_eq!(done.state.undo.as_deref(), Some("In Typ übernehmen"));
    assert_eq!(
        entries(&done),
        [
            updated("window-type-004", "cad/window-types.json"),
            updated("window-001", "objects/wall-001/window-001.json"),
        ]
    );
    assert_eq!(depth(&orchestrator, "window-002"), number(0.1));

    let undone = orchestrator.undo().unwrap();
    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(depth(&orchestrator, "window-002"), number(0.09));
    assert_eq!(
        parameter(&values(&orchestrator, &["window-001"]), "frame.depth").origin,
        Some(ValueOrigin::Override)
    );
    orchestrator.redo().unwrap();
    assert_eq!(depth(&orchestrator, "window-002"), number(0.1));
    assert_eq!(
        parameter(&values(&orchestrator, &["window-001"]), "frame.depth").origin,
        Some(ValueOrigin::Type)
    );
}

#[test]
fn reset_to_type_is_one_undo_step_of_the_window() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    override_depth(&mut orchestrator, 0.1);

    let done = orchestrator.reset_to_type(&depth_of_window_001()).unwrap();

    assert_accepted(&done);
    assert_eq!(done.state.undo.as_deref(), Some("Auf Typ zurücksetzen"));
    assert_eq!(
        entries(&done),
        [updated("window-001", "objects/wall-001/window-001.json")]
    );
    assert_eq!(depth(&orchestrator, "window-001"), number(0.09));

    orchestrator.undo().unwrap();
    assert_eq!(depth(&orchestrator, "window-001"), number(0.1));
    orchestrator.redo().unwrap();
    assert_eq!(depth(&orchestrator, "window-001"), number(0.09));
}

#[test]
fn save_as_type_is_one_undo_step_that_makes_a_type_and_gives_it_to_the_window() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    override_depth(&mut orchestrator, 0.1);

    let done = orchestrator
        .save_as_type(&OpeningTypeSave {
            entity_id: "window-001".to_string(),
            name: "Alu".to_string(),
        })
        .unwrap();

    assert_accepted(&done);
    assert_eq!(done.state.undo.as_deref(), Some("Als Typ speichern"));
    assert_eq!(
        entries(&done),
        [
            updated("window-001", "objects/wall-001/window-001.json"),
            (
                "window-type-005".to_string(),
                ChangeOperation::Created,
                "cad/window-types.json".to_string()
            ),
        ]
    );
    let saved = values(&orchestrator, &["window-001"]);
    assert_eq!(
        parameter(&saved, "typeRef").value.clone(),
        text("window-type-005")
    );
    assert_eq!(
        parameter(&saved, "frame.depth").origin,
        Some(ValueOrigin::Type)
    );
    assert_eq!(depth(&orchestrator, "window-001"), number(0.1));

    orchestrator.undo().unwrap();
    let undone = values(&orchestrator, &["window-001"]);
    assert_eq!(
        parameter(&undone, "typeRef").value.clone(),
        text("window-type-004")
    );
    orchestrator.redo().unwrap();
    assert_eq!(
        parameter(&values(&orchestrator, &["window-001"]), "typeRef")
            .value
            .clone(),
        text("window-type-005")
    );
}
