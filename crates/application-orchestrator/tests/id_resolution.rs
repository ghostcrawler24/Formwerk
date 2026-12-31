//! Showing the current ID for an old one (#461, ADR 0019), at Seam B (ADR 0001): with a
//! temporary project folder, the real Project Kernel and real libgit2. After a merge into
//! `main` an object has its Main ID and keeps the Branch ID as `branchId`; a branch that is
//! not updated yet still has the Branch ID in its records, and `main` knows the Main ID. The
//! state of the open project lists for each such object the earlier and the current ID, so
//! that the UI shows the current one wherever an older one is written. The random parts come
//! from the fixed sequence with seed 1 (`m23ynw`, `02smkj`, …).

use application_orchestrator::{
    ChangeOperation, ChangeResult, Criterion, IdResolution, Orchestrator, ProjectIdAlias, WallEnd,
    WallEndRef,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

/// After the merge into `main` the record has the Main ID and the Branch ID is „früher“; before
/// it, in the branch, there is nothing to resolve.
#[test]
fn after_a_merge_into_main_the_branch_id_resolves_to_the_main_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let wall = created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Wand", "").unwrap();
    assert_eq!(wall, "wall~DV-m23ynw");
    assert!(orchestrator.project_state().unwrap().id_aliases.is_empty());
    orchestrator.switch_branch("main", None).unwrap();

    merge_all(&mut orchestrator, "dachvariante");

    assert_eq!(
        orchestrator.project_state().unwrap().id_aliases,
        [alias("wall~DV-m23ynw", "wall-002", false)]
    );
    assert_eq!(
        orchestrator.resolve_id("wall~DV-m23ynw").unwrap(),
        IdResolution {
            current: "wall-002".into(),
            earlier: Some("wall~DV-m23ynw".into()),
            record: "wall-002".into(),
        }
    );
    assert_eq!(
        orchestrator.resolve_id("wall-002").unwrap(),
        orchestrator.resolve_id("wall~DV-m23ynw").unwrap(),
        "either form gives the same answer"
    );
    assert_eq!(
        orchestrator.resolve_id("wall-001").unwrap(),
        IdResolution {
            current: "wall-001".into(),
            earlier: None,
            record: "wall-001".into(),
        }
    );
}

/// A branch not updated since the merge shows the Main ID `main` gave its object, while its
/// record keeps the Branch ID.
#[test]
fn a_branch_not_updated_yet_resolves_through_main() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Wand", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    merge_all(&mut orchestrator, "dachvariante");

    orchestrator.switch_branch("dachvariante", None).unwrap();

    let state = orchestrator.project_state().unwrap();
    assert_eq!(
        state.id_aliases,
        [alias("wall~DV-m23ynw", "wall-002", true)]
    );
    assert!(
        folder
            .path()
            .join("objects/wall~DV-m23ynw/object.json")
            .is_file(),
        "the record stays as it is until the branch is updated"
    );
    assert_eq!(
        orchestrator.resolve_id("wall-002").unwrap(),
        IdResolution {
            current: "wall-002".into(),
            earlier: Some("wall~DV-m23ynw".into()),
            record: "wall~DV-m23ynw".into(),
        },
        "the Main ID names the object the branch still has under its Branch ID"
    );
    assert_eq!(
        orchestrator.resolve_id("wall~DV-m23ynw").unwrap().current,
        "wall-002"
    );
}

/// The criterion `id` (and `host` and `block`) finds an object by either form, also in a branch
/// that still has the Branch ID in its records.
#[test]
fn the_criterion_id_finds_an_object_by_its_main_id_and_its_earlier_branch_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Wand", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    merge_all(&mut orchestrator, "dachvariante");

    // The wall is its own topmost Block (#640).
    let forms = ["id", "block"]
        .into_iter()
        .flat_map(|field| ["wall-002", "wall~DV-m23ynw"].map(|id| (field, id)))
        .collect::<Vec<_>>();
    let named = |field: &str, id: &str| Criterion {
        field: field.to_string(),
        ..id_is(id)
    };
    for &(field, id) in &forms {
        assert_eq!(
            orchestrator
                .select_by_criteria(&[named(field, id)], None, None)
                .unwrap(),
            ["wall-002"],
            "on main: {field} {id}"
        );
    }
    orchestrator.switch_branch("dachvariante", None).unwrap();
    for &(field, id) in &forms {
        assert_eq!(
            orchestrator
                .select_by_criteria(&[named(field, id)], None, None)
                .unwrap(),
            ["wall~DV-m23ynw"],
            "in the branch not updated: {field} {id}"
        );
    }
}

/// The criterion `connectedTo` takes either form too (#520); an ID of neither is an error.
#[test]
fn the_criterion_connected_to_takes_the_main_id_and_the_earlier_branch_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let first = created(&create_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    let mut second = wall_from([4.0, 3.0], [4.0, 6.0]);
    second.connections.start = vec![WallEndRef {
        wall_id: first.clone(),
        end: WallEnd::End,
    }];
    let second = created(&orchestrator.create_wall(&second).unwrap());
    orchestrator.model_commit("Wände", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    merge_all(&mut orchestrator, "dachvariante");
    let connected_to = |id: &str| Criterion {
        field: "connectedTo".to_string(),
        ..id_is(id)
    };

    let [first_on_main, second_on_main] =
        [&first, &second].map(|id| orchestrator.resolve_id(id).unwrap().current);
    assert_ne!(first_on_main, first);
    for id in [&first_on_main, &first] {
        assert_eq!(
            orchestrator
                .select_by_criteria(&[connected_to(id)], None, None)
                .unwrap(),
            [second_on_main.as_str()],
            "on main: {id}"
        );
    }
    orchestrator.switch_branch("dachvariante", None).unwrap();
    for id in [&first_on_main, &first] {
        assert_eq!(
            orchestrator
                .select_by_criteria(&[connected_to(id)], None, None)
                .unwrap(),
            [second.as_str()],
            "in the branch not updated: {id}"
        );
    }
    let unknown = orchestrator.select_by_criteria(&[connected_to("wall-999")], None, None);
    assert!(unknown.is_err(), "{unknown:?}");
}

fn id_is(id: &str) -> Criterion {
    Criterion {
        field: "id".into(),
        operator: "is".into(),
        value: id.into(),
    }
}

fn alias(earlier: &str, current: &str, pending: bool) -> ProjectIdAlias {
    ProjectIdAlias {
        earlier: earlier.into(),
        current: current.into(),
        pending,
    }
}

/// Merges `source` into the current branch, every entry kept and taken.
fn merge_all(orchestrator: &mut Orchestrator, source: &str) {
    orchestrator.merge_start(source).unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
}

fn create_wall(orchestrator: &mut Orchestrator, start: [f64; 2], end: [f64; 2]) -> ChangeResult {
    orchestrator.create_wall(&wall_from(start, end)).unwrap()
}

/// The ID of the one Project Entity the accepted change `result` created.
fn created(result: &ChangeResult) -> String {
    assert_accepted(result);
    let created: Vec<String> = result
        .entries
        .iter()
        .filter(|entry| entry.operation == ChangeOperation::Created)
        .map(|entry| entry.entity_id.clone())
        .collect();
    assert_eq!(created.len(), 1, "{created:?}");
    created.into_iter().next().unwrap()
}

fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    created(&create_wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]));
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}
