//! „Detail fördern“ and „Detail zurücknehmen“ (#647, ADR 0022) on the open project, at Seam B
//! (ADR 0001): the details a window has, one Undo Step each, and what „Löschen“ of a promoted
//! detail says.

use application_orchestrator::{
    ChangeResult, ChangeStatus, MoveIntoBlock, Orchestrator, PartPromotion,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, fixture_project, orchestrator_with,
};

const FRAME_BACK: &str =
    "Detail zurückgenommen statt gelöscht: Rahmen von window-001. Seine Werte stehen wieder dort.";

/// `valid-wall-nested-subblocks`, opened: `window-001` in `wall-001`, in it `freeform-001`.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = fixture_project("valid-wall-nested-subblocks");
    orchestrator.open_project(folder.path()).unwrap();
    folder
}

fn promote(orchestrator: &mut Orchestrator, part: &str) -> ChangeResult {
    let result = orchestrator
        .promote_part(&PartPromotion {
            entity_id: "window-001".to_string(),
            part: part.to_string(),
        })
        .unwrap();
    assert_accepted(&result);
    result
}

/// The details of `window-001` with the ID of the `part` of each.
fn details(orchestrator: &Orchestrator) -> Vec<(String, Option<String>)> {
    orchestrator
        .opening_details("window-001")
        .unwrap()
        .into_iter()
        .map(|detail| (detail.name, detail.part_id))
        .collect()
}

fn detail(name: &str, part: Option<&str>) -> (String, Option<String>) {
    (name.to_string(), part.map(str::to_string))
}

#[test]
fn a_detail_is_promoted_and_taken_back_in_one_undo_step_each() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::default(), &user_data);
    let folder = project(&mut orchestrator);
    let before = folder.files();
    // No sill is on.
    assert_eq!(
        details(&orchestrator),
        [detail("frame", None), detail("glazing", None)]
    );
    let frame = &orchestrator.opening_details("window-001").unwrap()[0];
    assert_eq!(frame.label, "Rahmen");
    assert_eq!(frame.mesh_groups, ["frame", "mullion", "transom", "sash"]);

    let promoted = promote(&mut orchestrator, "frame");
    assert_eq!(promoted.state.undo.as_deref(), Some("Detail fördern"));
    assert_eq!(
        details(&orchestrator),
        [detail("frame", Some("part-001")), detail("glazing", None)]
    );

    let back = orchestrator.demote_part("part-001").unwrap();
    assert_accepted(&back);
    assert_eq!(back.state.undo.as_deref(), Some("Detail zurücknehmen"));
    assert_eq!(details(&orchestrator)[0], detail("frame", None));
    orchestrator.undo().unwrap();
    orchestrator.undo().unwrap();
    let objects = |files: Vec<(String, String)>| -> Vec<_> {
        files
            .into_iter()
            .filter(|(path, _)| path.starts_with("objects/"))
            .collect()
    };
    assert_eq!(objects(folder.files()), objects(before));

    let error = orchestrator.opening_details("wall-001").unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid change: wall-001 is no window or door of the project"
    );
}

#[test]
fn deleting_a_promoted_detail_says_that_it_was_taken_back() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::default(), &user_data);
    let _folder = project(&mut orchestrator);
    promote(&mut orchestrator, "frame");
    let moved = orchestrator
        .move_into_block(&MoveIntoBlock {
            entity_ids: vec!["freeform-001".to_string()],
            host_ref: Some("part-001".to_string()),
        })
        .unwrap();
    assert_accepted(&moved);
    assert!(orchestrator.demote_part("part-001").is_err());

    let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    let deleted = orchestrator.delete_objects(&ids(&["part-001"])).unwrap();
    assert_eq!(deleted.status, ChangeStatus::Accepted);
    assert_eq!(deleted.notice.as_deref(), Some(FRAME_BACK));

    promote(&mut orchestrator, "glazing");
    promote(&mut orchestrator, "frame");
    let both = orchestrator
        .delete_objects(&ids(&["part-003", "part-002", "part-003"]))
        .unwrap();
    assert_eq!(
        both.notice.as_deref(),
        Some(
            "Details zurückgenommen statt gelöscht: Rahmen von window-001, Verglasung von \
             window-001. Ihre Werte stehen wieder dort."
        )
    );

    // With its window, or the wall of that, the detail is gone.
    promote(&mut orchestrator, "frame");
    for with in ["window-001", "wall-001"] {
        let gone = orchestrator
            .delete_objects(&ids(&["part-004", with]))
            .unwrap();
        assert_eq!(gone.notice, None, "{with}");
        orchestrator.undo().unwrap();
    }
}
