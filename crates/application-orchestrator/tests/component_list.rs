//! Die Bauteil-Liste (#224) of the open project, at Seam B (ADR 0001): the orchestrator
//! lists every 3D Object with ID, type, name, Storey and host, straight from the Project
//! Kernel's snapshot, and changes nothing.

use application_orchestrator::{AiAccess, ComponentEntry, OrchestratorError};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn entry(
    id: &str,
    object_type: &str,
    name: Option<&str>,
    storey_id: Option<&str>,
    host_id: Option<&str>,
) -> ComponentEntry {
    ComponentEntry {
        id: id.to_string(),
        object_type: object_type.to_string(),
        name: name.map(str::to_string),
        storey_id: storey_id.map(str::to_string),
        host_id: host_id.map(str::to_string),
        ai_access: AiAccess::Free,
    }
}

#[test]
fn the_list_has_id_type_name_and_storey_of_every_component_without_changing_anything() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(
        orchestrator.component_list(),
        Err(OrchestratorError::NoOpenProject)
    );
    orchestrator.open_project(project.path()).unwrap();
    let files_before = support::folder_contents(project.path());

    let list = orchestrator.component_list().unwrap();

    assert_eq!(
        list,
        [
            entry(
                "wall-001",
                "wall",
                Some("Ground Wall South"),
                Some("storey-ground"),
                None
            ),
            entry(
                "wall-002",
                "wall",
                Some("Upper Wall South"),
                Some("storey-upper"),
                None
            ),
            entry(
                "wall-003",
                "wall",
                Some("Ground Wall East"),
                Some("storey-ground"),
                None
            ),
        ]
    );
    let state = orchestrator.project_state().unwrap();
    assert!(state.undo_steps.is_empty());
    assert_eq!(support::folder_contents(project.path()), files_before);
}

#[test]
fn a_subblock_names_its_host_and_has_no_storey_of_its_own() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let list = orchestrator.component_list().unwrap();

    let wall = entry(
        "wall-001",
        "wall",
        Some("Wall With Hosted Openings"),
        Some("storey-ground"),
        None,
    );
    let door = entry(
        "door-001",
        "door",
        Some("Hosted Door"),
        None,
        Some("wall-001"),
    );
    assert_eq!(list.len(), 3);
    assert!(list.contains(&wall));
    assert!(list.contains(&door));
    assert!(list.iter().any(|entry| entry.id == "window-001"
        && entry.object_type == "window"
        && entry.host_id.as_deref() == Some("wall-001")));
}
