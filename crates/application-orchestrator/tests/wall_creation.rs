//! „Wand anlegen“ on the open project, at Seam B (ADR 0001).

use application_orchestrator::{
    ChangeStatus, DiagnosticSeverity, NewWall, OrchestratorError, ProjectDiagnostic,
};

mod support;
use support::{ProjectFixture, UserDataFolder, orchestrator};

#[test]
fn creating_a_wall_in_a_new_project_writes_its_object_record_and_leaves_no_diagnostics() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let result = orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .expect("a wall can be created in an open project");

    assert_eq!(result.status, ChangeStatus::Accepted);
    assert_eq!(result.report, []);
    assert_eq!(result.message, None);
    assert!(
        folder.path().join("objects/wall-001/object.json").is_file(),
        "the wall's object record should be written"
    );
    assert_eq!(result.state.name, "Musterhaus");
    assert_eq!(result.state.diagnostics, []);
    assert_eq!(orchestrator.project_state(), Ok(result.state));
}

#[test]
fn a_wall_without_length_is_blocked_with_its_validation_error_and_changes_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    let state_before = orchestrator.create_project(folder.path()).unwrap();
    let contents_before = support::folder_contents(folder.path());

    let result = orchestrator
        .create_wall(&wall_from([2.0, 1.0], [2.0, 1.0]))
        .expect("a blocked change is a result, not an error");

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert_eq!(
        result.report,
        [ProjectDiagnostic {
            severity: DiagnosticSeverity::Error,
            entity_id: Some("wall-001".to_string()),
            record_path: Some("objects/wall-001/object.json".to_string()),
            message: "wall wall-001 placement.axis must have a length greater than zero in plan"
                .to_string(),
        }]
    );
    assert_eq!(
        result.message.as_deref(),
        Some(
            "Die Wand wurde nicht angelegt: \
             wall wall-001 placement.axis must have a length greater than zero in plan."
        )
    );
    assert_eq!(support::folder_contents(folder.path()), contents_before);
    assert_eq!(result.state, state_before);
    assert_eq!(orchestrator.project_state(), Ok(state_before));
}

#[test]
fn the_message_of_a_blocked_wall_names_every_validation_error_but_no_warning() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    fixture.write(
        "views/view-ground-plan/view.json",
        include_str!(
            "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/view.json"
        ),
    );
    fixture.write(
        "views/view-ground-plan/annotations/annotation-orphaned-door-note.json",
        include_str!(
            "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/annotations/annotation-orphaned-door-note.json"
        ),
    );
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();

    let result = orchestrator
        .create_wall(&NewWall {
            base_storey: "storey-upper".to_string(),
            ..wall_from([1.0, 1.0], [1.0, 1.0])
        })
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert!(
        result
            .report
            .iter()
            .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Warning),
        "the report keeps the project's warning"
    );
    assert_eq!(
        result.message.as_deref(),
        Some(
            "Die Wand wurde nicht angelegt: \
             baseStorey references missing Storey storey-upper; \
             wall wall-002 placement.axis must have a length greater than zero in plan."
        )
    );
}

#[test]
fn creating_a_wall_without_an_open_project_is_an_error_and_writes_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    let wall = wall_from([0.0, 0.0], [4.0, 0.0]);

    assert_eq!(
        orchestrator.create_wall(&wall),
        Err(OrchestratorError::NoOpenProject)
    );

    orchestrator.create_project(folder.path()).unwrap();
    orchestrator.close_project();
    let contents_before = support::folder_contents(folder.path());
    assert_eq!(
        orchestrator.create_wall(&wall),
        Err(OrchestratorError::NoOpenProject)
    );
    assert_eq!(support::folder_contents(folder.path()), contents_before);
}

/// A wall on the ground Storey of a new project with the wall tool's start values.
fn wall_from(start: [f64; 2], end: [f64; 2]) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        thickness: 0.24,
        height: 2.8,
    }
}
