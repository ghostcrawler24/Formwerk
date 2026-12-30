//! „Lauflinie bearbeiten“ (#610) at Seam B (ADR 0001): what the Pet Palette does to the Walking
//! Line and the width of a stair, each one Undo Step.

use application_orchestrator::{
    ChangeResult, ChangeStatus, Orchestrator, ParameterSetting, ParameterValue, WalkingLineEdit,
    WalkingLineOperation,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, fixture_project, orchestrator_with,
};

/// The project `valid-stair`, open: `stair-001` on the Walking Line (1, 2) to (5.2, 2), 1 m wide.
fn open_stair() -> (Orchestrator, ProjectFixture, UserDataFolder) {
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-stair");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    (orchestrator, project, user_data)
}

fn edit(orchestrator: &mut Orchestrator, operation: WalkingLineOperation) -> ChangeResult {
    orchestrator
        .edit_walking_line(&WalkingLineEdit {
            stair_id: "stair-001".to_string(),
            operation,
        })
        .unwrap()
}

fn walking_line(project: &ProjectFixture) -> Value {
    let path = project.path().join("objects/stair-001/object.json");
    let stair: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    stair["placement"]["walkingLine"].clone()
}

#[test]
fn each_operation_on_the_walking_line_is_one_undo_step() {
    let (mut orchestrator, project, _user_data) = open_stair();

    for (operation, title, line) in [
        (
            WalkingLineOperation::InsertPoint {
                segment: 0,
                point: [3.5, 2.0],
            },
            "Knick einfügen",
            json!([[1.0, 2.0], [3.5, 2.0], [5.2, 2.0]]),
        ),
        (
            WalkingLineOperation::MovePoint {
                index: 2,
                to: [3.5, 5.0],
            },
            "Punkt der Lauflinie verschieben",
            json!([[1.0, 2.0], [3.5, 2.0], [3.5, 5.0]]),
        ),
        (
            WalkingLineOperation::DeletePoint { index: 1 },
            "Knick löschen",
            json!([[1.0, 2.0], [3.5, 5.0]]),
        ),
    ] {
        let result = edit(&mut orchestrator, operation);

        assert_accepted(&result);
        assert_eq!(result.state.undo.as_deref(), Some(title));
        assert_eq!(walking_line(&project), line);
        let scene = serde_json::to_value(&result.state.scenes[0].stairs).unwrap();
        assert_eq!(scene[0]["walkingLine"], line);
    }

    let undone = orchestrator.undo().unwrap();
    assert_eq!(undone.state.redo.as_deref(), Some("Knick löschen"));
    assert_eq!(
        walking_line(&project),
        json!([[1.0, 2.0], [3.5, 2.0], [3.5, 5.0]])
    );
}

#[test]
fn a_walking_line_without_room_for_a_landing_is_blocked_with_the_reason() {
    let (mut orchestrator, project, _user_data) = open_stair();

    let result = edit(
        &mut orchestrator,
        WalkingLineOperation::InsertPoint {
            segment: 0,
            point: [1.2, 2.2],
        },
    );

    assert_eq!(result.status, ChangeStatus::Blocked);
    let message = result.message.unwrap();
    assert!(
        message.starts_with("Der Knick wurde nicht eingefügt: "),
        "{message}"
    );
    assert!(message.contains("placement.walkingLine"), "{message}");
    assert_eq!(result.state.undo, None);
    assert_eq!(walking_line(&project), json!([[1.0, 2.0], [5.2, 2.0]]));
}

#[test]
fn one_of_the_last_two_points_cannot_be_deleted() {
    let (mut orchestrator, project, _user_data) = open_stair();

    let error = orchestrator
        .edit_walking_line(&WalkingLineEdit {
            stair_id: "stair-001".to_string(),
            operation: WalkingLineOperation::DeletePoint { index: 1 },
        })
        .unwrap_err();

    assert!(
        error.to_string().contains("at least 2 points must stay"),
        "{error}"
    );
    assert_eq!(walking_line(&project), json!([[1.0, 2.0], [5.2, 2.0]]));
}

/// The width at the edge of the run is the parameter `width`: the Walking Line stays, and the
/// scene gives the new width for the next preview.
#[test]
fn a_new_width_leaves_the_walking_line_where_it_is() {
    let (mut orchestrator, project, _user_data) = open_stair();

    let result = orchestrator
        .change_object_parameters(
            &["stair-001".to_string()],
            &[ParameterSetting {
                key: "width".to_string(),
                value: Some(ParameterValue::Number(1.4)),
            }],
        )
        .unwrap();

    assert_accepted(&result);
    assert_eq!(walking_line(&project), json!([[1.0, 2.0], [5.2, 2.0]]));
    let scene = serde_json::to_value(&result.state.scenes[0].stairs).unwrap();
    assert_eq!(scene[0]["shape"]["width"], json!(1.4));
}
