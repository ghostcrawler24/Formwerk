//! „Wand anlegen“ on the open project, at Seam B (ADR 0001).

use application_orchestrator::{
    AiAccess, ChangeStatus, DiagnosticSeverity, NewWall, OrchestratorError, ProjectDiagnostic,
    SceneWall, WallConnections, WallEnd, WallEndRef,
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

#[test]
fn a_wall_connected_to_the_end_of_another_is_written_and_the_scene_shows_the_connection_in_both_walls()
 {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();

    let end_of = |wall_id: &str, end| WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    };
    let result = orchestrator
        .create_wall(&NewWall {
            connections: WallConnections {
                start: vec![end_of("wall-001", WallEnd::End)],
                end: Vec::new(),
                ..WallConnections::default()
            },
            ..wall_from([4.0, 0.0], [4.0, 3.0])
        })
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted, "{:?}", result.report);
    assert_eq!(
        result.state.scenes[0].walls,
        [
            SceneWall {
                entity_id: "wall-001".to_string(),
                axis: [[0.0, 0.0], [4.0, 0.0]],
                arc_angle: 0.0,
                thickness: 0.24,
                height: 2.8,
                reference_offset: 0.12,
                connections: WallConnections {
                    start: Vec::new(),
                    end: vec![end_of("wall-002", WallEnd::Start)],
                    ..WallConnections::default()
                },
                locked: false,
                ai_access: AiAccess::Free,
                proposed: None,
            },
            SceneWall {
                entity_id: "wall-002".to_string(),
                axis: [[4.0, 0.0], [4.0, 3.0]],
                arc_angle: 0.0,
                thickness: 0.24,
                height: 2.8,
                reference_offset: 0.12,
                connections: WallConnections {
                    start: vec![end_of("wall-001", WallEnd::End)],
                    end: Vec::new(),
                    ..WallConnections::default()
                },
                locked: false,
                ai_access: AiAccess::Free,
                proposed: None,
            },
        ]
    );
}

#[test]
fn a_wall_whose_end_lies_on_the_body_of_another_is_connected_as_t_and_ends_at_its_near_face_in_plan()
 {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
        .unwrap();

    let result = orchestrator
        .create_wall(&NewWall {
            connections: WallConnections {
                end_on_body: vec!["wall-001".to_string()],
                ..WallConnections::default()
            },
            ..wall_from([3.0, 3.0], [3.0, 0.0])
        })
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted, "{:?}", result.report);
    let scene = &result.state.scenes[0];
    assert_eq!(
        scene.walls[0].connections.body,
        [WallEndRef {
            wall_id: "wall-002".to_string(),
            end: WallEnd::End,
        }]
    );
    assert_eq!(scene.walls[1].connections.end_on_body, ["wall-001"]);
    // 0.24 thick around the axes: wall-002 ends at the near face y = 0.12 of wall-001.
    let outline = scene
        .outlines
        .iter()
        .find(|outline| outline.entity_id == "wall-002")
        .expect("wall-002 should have an outline");
    let expected = [[2.88, 3.0], [2.88, 0.12], [3.12, 0.12], [3.12, 3.0]];
    assert!(
        outline.points.len() == expected.len()
            && outline
                .points
                .iter()
                .zip(expected)
                .all(|(a, e)| (a[0] - e[0]).abs() < 1e-9 && (a[1] - e[1]).abs() < 1e-9),
        "{:?}",
        outline.points
    );
}

/// A wall on the ground Storey of a new project with the wall tool's start values.
fn wall_from(start: [f64; 2], end: [f64; 2]) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            application_orchestrator::ParameterSetting::number("height", 2.8),
            application_orchestrator::ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    }
}
