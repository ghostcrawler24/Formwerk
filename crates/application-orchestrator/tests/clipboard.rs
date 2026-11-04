//! Kopieren und Einfügen (#325) in the open project, at Seam B (ADR 0001): „Kopieren“ fills
//! the Zwischenablage of the orchestrator, „Einfügen“ passes it on to the Project Kernel as
//! the Undo Step „Einfügen“ and reloads the scenes. The Zwischenablage holds over changes of
//! the project, not over another project.

use application_orchestrator::{ChangeOperation, ChangeResult, ChangeStatus};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with, walls_on};

fn ids(entity_ids: &[&str]) -> Vec<String> {
    entity_ids.iter().map(|id| id.to_string()).collect()
}

/// The IDs the change created, as the UI selects them after „Einfügen“.
fn created(result: &ChangeResult) -> Vec<&str> {
    result
        .entries
        .iter()
        .filter(|entry| entry.operation == ChangeOperation::Created)
        .map(|entry| entry.entity_id.as_str())
        .collect()
}

#[test]
fn walls_copied_on_the_ground_storey_are_pasted_on_the_upper_one_as_the_undo_step_einfuegen() {
    let user_data = UserDataFolder::new();
    // wall-001 and wall-003 on the ground Storey, wall-002 on the upper one.
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    orchestrator
        .copy_to_clipboard(&ids(&["wall-001", "wall-003"]))
        .unwrap();
    let pasted = orchestrator.paste_from_clipboard("storey-upper").unwrap();

    assert_eq!(
        pasted.status,
        ChangeStatus::Accepted,
        "{:?}",
        pasted.message
    );
    assert_eq!(pasted.state.undo.as_deref(), Some("Einfügen"));
    assert_eq!(created(&pasted), ["wall-004", "wall-005"]);
    assert_eq!(
        walls_on(&pasted.state, "storey-ground"),
        ["wall-001", "wall-003"]
    );
    assert_eq!(
        walls_on(&pasted.state, "storey-upper"),
        ["wall-002", "wall-004", "wall-005"]
    );
}

#[test]
fn pasted_on_the_same_storey_the_copies_lie_on_their_originals_and_rueckgaengig_takes_them_back() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    orchestrator.copy_to_clipboard(&ids(&["wall-001"])).unwrap();

    let pasted = orchestrator.paste_from_clipboard("storey-ground").unwrap();

    assert_eq!(pasted.status, ChangeStatus::Accepted);
    let ground = pasted
        .state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .unwrap();
    let axis_of = |id: &str| {
        ground
            .walls
            .iter()
            .find(|wall| wall.entity_id == id)
            .unwrap()
            .axis
    };
    assert_eq!(axis_of("wall-004"), axis_of("wall-001"));

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn cut_walls_paste_as_they_were_copied_and_the_clipboard_holds_for_the_next_paste() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    // „Ausschneiden“ of the UI: copied, then deleted.
    orchestrator.copy_to_clipboard(&ids(&["wall-003"])).unwrap();
    orchestrator.delete_objects(&ids(&["wall-003"])).unwrap();
    let first = orchestrator.paste_from_clipboard("storey-upper").unwrap();
    let second = orchestrator.paste_from_clipboard("storey-upper").unwrap();

    assert_eq!(created(&first), ["wall-004"]);
    assert_eq!(created(&second), ["wall-005"]);
    assert_eq!(walls_on(&second.state, "storey-ground"), ["wall-001"]);
    assert_eq!(
        walls_on(&second.state, "storey-upper"),
        ["wall-002", "wall-004", "wall-005"]
    );
}

#[test]
fn without_anything_copied_and_after_opening_a_project_the_clipboard_is_empty() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let empty = orchestrator
        .paste_from_clipboard("storey-ground")
        .unwrap_err();
    assert_eq!(empty.to_string(), "Die Zwischenablage ist leer.");

    let unknown = orchestrator
        .copy_to_clipboard(&ids(&["wall-009"]))
        .unwrap_err();
    assert_eq!(
        unknown.to_string(),
        "invalid change: wall-009 is no 3D Object of the project"
    );

    orchestrator.copy_to_clipboard(&ids(&["wall-001"])).unwrap();
    orchestrator.close_project();
    orchestrator.open_project(project.path()).unwrap();

    let reopened = orchestrator
        .paste_from_clipboard("storey-ground")
        .unwrap_err();
    assert_eq!(reopened.to_string(), "Die Zwischenablage ist leer.");
}
