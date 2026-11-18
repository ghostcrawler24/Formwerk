//! Working Changes of the open project, at Seam B (ADR 0001): the Change Summary since the
//! last commit of the current branch, with a temporary project folder, the real Project
//! Kernel and real libgit2. Like `model_commit.rs`, this test program hides the machine's
//! Git configuration and sets the author in each repository.

use application_orchestrator::{
    CadAttributeEdit, ChangeOperation, ChangeValidation, Orchestrator, ParameterKind,
    ParameterSetting, ParameterState, ParameterValue, WorkingChange,
};
use serde_json::json;

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

#[test]
fn before_the_first_commit_the_working_changes_hold_the_whole_project_as_created() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );

    let changes = orchestrator.working_changes().unwrap();

    assert!(
        changes
            .entries
            .iter()
            .all(|entry| entry.operation == ChangeOperation::Created),
        "{changes:?}"
    );
    let wall = entry(&changes.entries, "wall-001");
    assert_eq!(wall.name, "Wand");
    assert_eq!(wall.validation, ChangeValidation::Valid);
    assert!(wall.parameters.is_empty());
    assert_eq!(entry(&changes.entries, "storey-ground").name, "Geschoss");
}

#[test]
fn after_a_change_the_working_changes_name_the_component_with_its_changed_parameters() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    raise_wall_to_3_m(&mut orchestrator);
    let changes = orchestrator.working_changes().unwrap();

    assert_eq!(changes.entries.len(), 1, "{changes:?}");
    let wall = &changes.entries[0];
    assert_eq!(
        (
            wall.entity_id.as_str(),
            wall.operation,
            wall.name.as_str(),
            wall.host_id.as_deref()
        ),
        ("wall-001", ChangeOperation::Updated, "Wand", None)
    );
    assert_eq!(wall.validation, ChangeValidation::Valid);
    assert_eq!(
        wall.parameters
            .iter()
            .map(|parameter| (
                parameter.path.as_str(),
                parameter.before.clone(),
                parameter.after.clone()
            ))
            .collect::<Vec<_>>(),
        [(
            "parameters.height",
            ParameterState::Set { value: json!(2.8) },
            ParameterState::Set { value: json!(3.0) }
        )]
    );
}

#[test]
fn undoing_the_only_change_since_the_commit_leaves_no_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    raise_wall_to_3_m(&mut orchestrator);

    assert_accepted(&orchestrator.undo().unwrap());

    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
    assert_accepted(&orchestrator.redo().unwrap());
    assert_eq!(
        orchestrator
            .working_changes()
            .unwrap()
            .entries
            .iter()
            .map(|entry| entry.entity_id.as_str())
            .collect::<Vec<_>>(),
        ["wall-001"]
    );
}

#[test]
fn after_changing_a_layer_the_working_changes_name_the_layer_with_the_field() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    assert_accepted(
        &orchestrator
            .change_cad_attributes_named(
                &[CadAttributeEdit::Change {
                    id: "layer-001".to_string(),
                    settings: vec![ParameterSetting {
                        key: "locked".to_string(),
                        value: Some(ParameterValue::Switch(true)),
                    }],
                }],
                "Layer ändern",
            )
            .unwrap(),
    );
    let changes = orchestrator.working_changes().unwrap();

    assert_eq!(changes.entries.len(), 1, "{changes:?}");
    let layer = &changes.entries[0];
    assert_eq!(layer.entity_id, "layer-001");
    assert_eq!(layer.name, "Layer Wand");
    assert_eq!(layer.operation, ChangeOperation::Updated);
    assert_eq!(
        layer
            .parameters
            .iter()
            .map(|parameter| (
                parameter.path.as_str(),
                parameter.before.clone(),
                parameter.after.clone()
            ))
            .collect::<Vec<_>>(),
        [(
            "locked",
            ParameterState::Missing,
            ParameterState::Set { value: json!(true) }
        )]
    );
}

/// User stories 2 and 8: „Höhe 2.80 → 3.00“, „Layer Wand: gesperrt aus → an“. A parameter is
/// named like its field in the kernel's parameter list, with its kind; one that is no field
/// (the axis) keeps only its path.
#[test]
fn each_changed_parameter_has_the_label_and_kind_of_its_field() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    raise_wall_to_3_m(&mut orchestrator);
    assert_accepted(
        &orchestrator
            .move_objects(&["wall-001".to_string()], [0.0, 1.0])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .change_cad_attributes_named(
                &[CadAttributeEdit::Change {
                    id: "layer-001".to_string(),
                    settings: vec![ParameterSetting {
                        key: "locked".to_string(),
                        value: Some(ParameterValue::Switch(true)),
                    }],
                }],
                "Layer ändern",
            )
            .unwrap(),
    );

    let changes = orchestrator.working_changes().unwrap();

    let named = |entity_id: &str| {
        entry(&changes.entries, entity_id)
            .parameters
            .iter()
            .map(|parameter| {
                (
                    parameter.path.clone(),
                    parameter.label.clone(),
                    parameter.kind,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        named("wall-001"),
        [
            ("placement.axis".to_string(), None, None),
            (
                "parameters.height".to_string(),
                Some("Höhe".to_string()),
                Some(ParameterKind::Length)
            ),
        ]
    );
    assert_eq!(
        named("layer-001"),
        [(
            "locked".to_string(),
            Some("Gesperrt".to_string()),
            Some(ParameterKind::Switch)
        )]
    );
}

#[test]
fn a_model_commit_leaves_no_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    raise_wall_to_3_m(&mut orchestrator);

    orchestrator.model_commit("Wand höher", "").unwrap();

    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
}

/// A new project in `folder` with the wall wall-001 from (0, 0) to (4, 0), 2.8 m high, in its
/// first Model Commit.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
    orchestrator
}

/// „Einstellungen ändern“: wall-001 gets the height 3 m.
fn raise_wall_to_3_m(orchestrator: &mut Orchestrator) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
}

fn entry<'a>(entries: &'a [WorkingChange], entity_id: &str) -> &'a WorkingChange {
    entries
        .iter()
        .find(|entry| entry.entity_id == entity_id)
        .unwrap_or_else(|| panic!("expected a Working Change of {entity_id}, got {entries:?}"))
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator(user_data)
}
