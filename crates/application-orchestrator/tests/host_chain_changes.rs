//! The whole chain of hosts (`references.hostRef`, #639) in the open project, at Seam B
//! (ADR 0001): what sits in a window at any depth goes along with it or is copied with it in
//! one Undo Step, and Rückgängig brings every file and the Bauteil-Liste back.

use application_orchestrator::{
    MoveIntoBlock, MultiplyOpening, ObjectTransform, OpeningRehost, Orchestrator, Transformation,
    WallSplit,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, fixture_project,
    orchestrator_with, wall_from,
};

/// `valid-wall-nested-subblocks`, opened: `window-001` at 2.0 m in `wall-001` from (0, 0) to
/// (4, 0), in it `freeform-001`, and `freeform-002` in that; with `wall-002` at y = 3.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = fixture_project("valid-wall-nested-subblocks");
    orchestrator.open_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    folder
}

/// The files below `objects/`, sorted.
fn object_files(folder: &ProjectFixture) -> Vec<(String, String)> {
    folder
        .files()
        .into_iter()
        .filter(|(path, _)| path.starts_with("objects/"))
        .collect()
}

/// (ID, host) of the Subblocks in the Bauteil-Liste, sorted.
fn hosts(orchestrator: &mut Orchestrator) -> Vec<(String, String)> {
    let mut hosts: Vec<_> = orchestrator
        .component_list()
        .unwrap()
        .into_iter()
        .filter_map(|entry| Some((entry.id, entry.host_id?)))
        .collect();
    hosts.sort();
    hosts
}

/// The block whose folder holds a Subblock, the ID of the Subblock, its host.
type Placed = (&'static str, &'static str, &'static str);

#[test]
fn each_action_takes_the_chain_along_in_one_undo_step() {
    type Action = fn(&mut Orchestrator) -> application_orchestrator::ChangeResult;
    let actions: [(&str, Action, &[Placed]); 4] = [
        (
            "Öffnung in andere Wand verschieben",
            |orchestrator| {
                orchestrator
                    .rehost_opening(&OpeningRehost {
                        entity_id: "window-001".to_string(),
                        host_ref: "wall-002".to_string(),
                        center_distance: 1.0,
                    })
                    .unwrap()
            },
            &[
                ("wall-002", "freeform-001", "window-001"),
                ("wall-002", "freeform-002", "freeform-001"),
                ("wall-002", "window-001", "wall-002"),
            ],
        ),
        (
            "Öffnung multiplizieren",
            |orchestrator| {
                orchestrator
                    .multiply_opening(&MultiplyOpening {
                        entity_id: "window-001".to_string(),
                        count: 1,
                        distance: 1.2,
                    })
                    .unwrap()
            },
            &[
                ("wall-001", "freeform-001", "window-001"),
                ("wall-001", "freeform-002", "freeform-001"),
                ("wall-001", "freeform-003", "window-002"),
                ("wall-001", "freeform-004", "freeform-003"),
                ("wall-001", "window-001", "wall-001"),
                ("wall-001", "window-002", "wall-001"),
            ],
        ),
        (
            "Wand teilen",
            |orchestrator| {
                orchestrator
                    .split_wall(&WallSplit {
                        wall_id: "wall-001".to_string(),
                        distance: 1.0,
                        target: [1.0, 1.0],
                        connections: Vec::new(),
                    })
                    .unwrap()
            },
            &[
                ("wall-003", "freeform-001", "window-001"),
                ("wall-003", "freeform-002", "freeform-001"),
                ("wall-003", "window-001", "wall-003"),
            ],
        ),
        (
            "Spiegeln",
            |orchestrator| {
                orchestrator
                    .transform_objects(&ObjectTransform {
                        // With what sits in it two levels down, which goes along anyway.
                        entity_ids: vec!["freeform-001".to_string(), "wall-001".to_string()],
                        transformation: Transformation::Mirror {
                            axis: [[0.0, -1.0], [1.0, -1.0]],
                        },
                        copies: 0,
                    })
                    .unwrap()
            },
            &[
                ("wall-001", "freeform-001", "window-001"),
                ("wall-001", "freeform-002", "freeform-001"),
                ("wall-001", "window-001", "wall-001"),
            ],
        ),
    ];
    for (step, action, expected) in actions {
        let user_data = UserDataFolder::new();
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        let folder = project(&mut orchestrator);
        let (files, before) = (object_files(&folder), hosts(&mut orchestrator));

        let done = action(&mut orchestrator);

        assert_accepted(&done);
        assert_eq!(done.state.undo.as_deref(), Some(step));
        let expected_hosts: Vec<_> = expected
            .iter()
            .map(|(_, id, host)| (id.to_string(), host.to_string()))
            .collect();
        assert_eq!(hosts(&mut orchestrator), expected_hosts, "{step}");
        for (block, id, _) in expected {
            let path = format!("objects/{block}/{id}.json");
            assert!(folder.path().join(&path).exists(), "{step}: {path}");
        }

        orchestrator.undo().unwrap();

        assert_eq!(object_files(&folder), files, "{step}");
        assert_eq!(hosts(&mut orchestrator), before, "{step}");
    }
}

/// Moves `entity_id` into `host_ref`, out of its host without one; the change is accepted as the
/// Undo Step `step`.
fn move_into_block(
    orchestrator: &mut Orchestrator,
    entity_id: &str,
    host_ref: Option<&str>,
    step: &str,
) {
    let done = orchestrator
        .move_into_block(&MoveIntoBlock {
            entity_ids: vec![entity_id.to_string()],
            host_ref: host_ref.map(str::to_string),
        })
        .unwrap();
    assert_accepted(&done);
    assert_eq!(done.state.undo.as_deref(), Some(step));
}

#[test]
fn a_freeform_comes_out_of_its_window_and_goes_into_another_wall() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let folder = project(&mut orchestrator);
    let (files, before) = (object_files(&folder), hosts(&mut orchestrator));
    let host = |id: &str, host: &str| (id.to_string(), host.to_string());

    move_into_block(&mut orchestrator, "freeform-001", None, "Aus Block lösen");

    let list = orchestrator.component_list().unwrap();
    let released = list
        .iter()
        .find(|entry| entry.id == "freeform-001")
        .unwrap();
    assert_eq!(released.host_id, None);
    let wall = list.iter().find(|entry| entry.id == "wall-001").unwrap();
    assert_eq!(released.storey_id, wall.storey_id);
    assert!(
        folder
            .path()
            .join("objects/freeform-001/object.json")
            .exists()
    );
    assert!(
        folder
            .path()
            .join("objects/freeform-001/freeform-002.json")
            .exists()
    );

    move_into_block(
        &mut orchestrator,
        "freeform-001",
        Some("wall-002"),
        "In Block aufnehmen",
    );

    assert_eq!(
        hosts(&mut orchestrator),
        [
            host("freeform-001", "wall-002"),
            host("freeform-002", "freeform-001"),
            host("window-001", "wall-001"),
        ]
    );
    let summary = orchestrator.working_changes().unwrap();
    assert!(
        summary
            .entries
            .iter()
            .any(|entry| entry.entity_id == "freeform-001"),
        "{summary:?}"
    );

    orchestrator.undo().unwrap();
    orchestrator.undo().unwrap();

    assert_eq!(object_files(&folder), files);
    assert_eq!(hosts(&mut orchestrator), before);
}
