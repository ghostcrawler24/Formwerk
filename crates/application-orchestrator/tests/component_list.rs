//! Die Bauteil-Liste (#224) of the open project, at Seam B (ADR 0001): the orchestrator
//! lists every 3D Object with ID, type, name, Storey and host, straight from the Project
//! Kernel's snapshot, and changes nothing.

use application_orchestrator::{
    AiAccess, ComponentEntry, NewDoor, NewWindow, OpeningAnchor, OrchestratorError,
    ParameterSetting, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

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
        quantities: None,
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
fn a_subblock_names_its_host_and_the_storey_of_its_topmost_block() {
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
        Some("storey-ground"),
        Some("wall-001"),
    );
    assert_eq!(list.len(), 3);
    assert!(list.contains(&wall));
    // The door lists its quantities too (#349); the rest of the entry is as before.
    assert!(list.iter().any(|listed| ComponentEntry {
        quantities: None,
        ..listed.clone()
    } == door));
    assert!(list.iter().any(|entry| entry.id == "window-001"
        && entry.object_type == "window"
        && entry.host_id.as_deref() == Some("wall-001")));

    // At any depth (#640).
    let nested = support::fixture_project("valid-wall-nested-subblocks");
    orchestrator.open_project(nested.path()).unwrap();
    let list = orchestrator.component_list().unwrap();
    let hosts: Vec<_> = (list.iter())
        .map(|entry| {
            assert_eq!(entry.storey_id.as_deref(), Some("storey-ground"));
            (entry.id.as_str(), entry.host_id.as_deref())
        })
        .collect();
    assert_eq!(
        hosts,
        [
            ("freeform-001", Some("window-001")),
            ("freeform-002", Some("freeform-001")),
            ("wall-001", None),
            ("window-001", Some("wall-001")),
        ]
    );
}

#[test]
fn a_slab_lists_its_quantities_and_a_wall_none() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let list = orchestrator.component_list().unwrap();

    let slab = list
        .iter()
        .find(|entry| entry.id == "slab-direct-001")
        .expect("the slab should be listed");
    let quantities = slab.quantities.as_ref().expect("a slab lists quantities");
    // 1 × 1 m, 0.3 m thick: derived, nothing of it stored.
    assert_eq!(quantities.get("areaGross"), Some(&1.0));
    assert_eq!(quantities.get("areaNet"), Some(&1.0));
    assert_eq!(quantities.get("perimeter"), Some(&4.0));
    assert_eq!(quantities.get("edgeArea"), Some(&1.2));
    assert_eq!(quantities.get("volumeNet"), Some(&0.3));
    assert_eq!(quantities.get("layer1Volume"), Some(&0.3));
    assert!(
        list.iter()
            .filter(|entry| entry.object_type != "slab")
            .all(|entry| entry.quantities.is_none())
    );
}

#[test]
fn a_window_and_a_door_list_their_quantities_never_stored() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-001".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![
                    ParameterSetting::number("width", 1.2),
                    ParameterSetting::number("height", 1.4),
                ],
            })
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_door(&NewDoor {
                host_ref: "wall-001".to_string(),
                distance: 4.5,
                anchor: OpeningAnchor::Center,
                hinge_side: WallSide::Left,
                swing_side: WallSide::Left,
                parameters: vec![
                    ParameterSetting::number("width", 0.9),
                    ParameterSetting::number("height", 2.1),
                ],
            })
            .unwrap(),
    );

    let list = orchestrator.component_list().unwrap();

    let quantities = |id: &str| {
        list.iter()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.quantities.clone())
            .unwrap_or_else(|| panic!("{id} lists quantities"))
    };
    let window = quantities("window-001");
    // 1.2 × 1.4 m rough, 1 cm of gap all round, an undivided window all glass inside the
    // frame (7 cm): 1.04 × 1.24 m.
    assert_eq!(window.get("roughArea"), Some(&1.68));
    assert_eq!(window.get("frameWidth"), Some(&1.18));
    assert_eq!(window.get("glassArea"), Some(&1.2896));
    assert_eq!(window.get("clearWidth"), None);
    let door = quantities("door-001");
    assert_eq!(door.get("roughArea"), Some(&1.89));
    assert_eq!(door.get("clearWidth"), Some(&0.78));
    assert_eq!(door.get("clearHeight"), Some(&2.04));
    assert!(
        list.iter()
            .filter(|entry| entry.object_type == "wall")
            .all(|entry| entry.quantities.is_none())
    );
}
