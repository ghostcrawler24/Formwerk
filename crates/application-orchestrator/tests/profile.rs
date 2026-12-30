//! The profile of an action (#491), at Seam B (ADR 0001): how often each stage ran, as the
//! code loads, validates and derives today, the hits and misses of the mesh cache against the
//! calls of the fake engine, and the line for the log.

use std::time::Duration;

use application_orchestrator::{
    ActionProfile, CadAttributeKind, ChangeStatus, NewSavedView, NewWindow, OpeningAnchor,
    Orchestrator, PROFILE_PREFIX, ParameterSetting, ProjectState, Stage, WallEnd, WallEndRef,
    WallSide,
};
use project_kernel::{complete_loaded_project, load_project};
use serde_json::Value;
use version_control::VersionControl;
use version_control_git::GitVersionControl;

mod support;
use support::{
    FakeEngine, M2_WALL, ProjectFixture, UserDataFolder, assert_accepted, combination,
    fixture_project, hide_machine_git_configuration, orchestrator, orchestrator_with, pen_set,
    project_from_m2, set_test_author, wall_from,
};

/// The supplied Umbau-Filter „Abbruch und Bestand“.
const DEMOLITION_AND_EXISTING: &str = "renovation-filter-003";

/// A project folder with two walls that do not touch, without a commit.
fn project_with_two_walls() -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    for y in [0.0, 5.0] {
        assert_accepted(
            &orchestrator
                .create_wall(&wall_from([0.0, y], [4.0, y]))
                .unwrap(),
        );
    }
    folder
}

/// An orchestrator with `folder` open, and its engine.
fn opened(folder: &ProjectFixture, user_data: &UserDataFolder) -> (Orchestrator, FakeEngine) {
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), user_data);
    orchestrator
        .profiled("open_project", |orchestrator| {
            orchestrator.open_project(folder.path())
        })
        .unwrap();
    (orchestrator, engine)
}

/// How often each stage the orchestrator measures ran: load, validate, derive, OCCT, state.
fn counts(profile: &ActionProfile) -> [u32; 5] {
    [
        Stage::Load,
        Stage::Validate,
        Stage::Derive,
        Stage::Occt,
        Stage::State,
    ]
    .map(|stage| profile.stage(stage).count)
}

#[test]
fn opening_counts_each_stage_as_often_as_it_ran() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();

    let (orchestrator, engine) = opened(&folder, &user_data);

    let profile = orchestrator.last_profile().expect("an action ran");
    assert_eq!(profile.action(), "open_project");
    // Loaded and validated once (#498): the project lacks nothing, so there is no completion
    // of the CAD Attributes to check; walls, slabs and openings share one derived model.
    assert_eq!(counts(profile), [1, 1, 1, 2, 1]);
    assert_eq!(engine.built_walls().len(), 2);
    assert_eq!((profile.cache_hits(), profile.cache_misses()), (0, 2));
    for stage in [Stage::Load, Stage::Validate, Stage::Derive, Stage::State] {
        assert!(
            profile.stage(stage).duration > Duration::ZERO,
            "{stage:?} should have taken time"
        );
    }
    assert!(profile.duration() >= profile.stage(Stage::Load).duration);
}

/// The completed state is the one the kernel checked, so neither the project nor its check
/// comes a second time.
#[test]
fn opening_a_project_from_m2_loads_it_once_and_validates_only_for_the_completion() {
    hide_machine_git_configuration();
    let folder = project_from_m2(&[M2_WALL, M2_WALL]);
    let user_data = UserDataFolder::new();

    let (orchestrator, _) = opened(&folder, &user_data);

    // The state with the completion and, for new errors, the one before it; then the one with the
    // Views (#579).
    let profile = orchestrator.last_profile().unwrap();
    assert_eq!(counts(profile), [1, 3, 1, 2, 1]);

    // The opening after it finds nothing to complete.
    let (orchestrator, _) = opened(&folder, &user_data);
    let profile = orchestrator.last_profile().unwrap();
    assert_eq!(counts(profile), [1, 1, 1, 2, 1]);
}

/// Branch IDs that arrive in a `main` without a commit (#544) cost one more check, of the state
/// after them; the project is not loaded again. The opening after it is one like every other.
#[test]
fn opening_a_copy_of_a_branch_folder_loads_it_once_and_validates_the_arrival() {
    hide_machine_git_configuration();
    let folder = fixture_project("merge/branch-ids-nach-main/incoming");
    complete_loaded_project(&load_project(folder.path()).unwrap()).unwrap();
    GitVersionControl.ensure_repository(folder.path()).unwrap();
    set_test_author(folder.path());
    let user_data = UserDataFolder::new();

    let (orchestrator, _) = opened(&folder, &user_data);
    let state = orchestrator.project_state().unwrap();
    assert_eq!(state.arrived_in_main.len(), 4);
    assert_eq!(counts(orchestrator.last_profile().unwrap())[..3], [1, 2, 1]);

    let (orchestrator, _) = opened(&folder, &user_data);
    assert_eq!(counts(orchestrator.last_profile().unwrap())[..3], [1, 1, 1]);
}

#[test]
fn opening_the_open_project_again_loads_and_validates_it_once() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);

    orchestrator
        .profiled("open_project", |orchestrator| {
            orchestrator.open_project(folder.path())
        })
        .unwrap();

    assert_eq!(
        counts(orchestrator.last_profile().unwrap()),
        [1, 1, 1, 0, 1]
    );
}

#[test]
fn a_change_sends_only_the_new_component_to_the_engine() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, engine) = opened(&folder, &user_data);
    let built_before = engine.built_walls().len();

    let result = orchestrator
        .profiled("create_wall", |orchestrator| {
            orchestrator.create_wall(&wall_from([0.0, 10.0], [4.0, 10.0]))
        })
        .unwrap();

    assert_accepted(&result);
    let profile = orchestrator.last_profile().unwrap();
    assert_eq!(profile.action(), "create_wall");
    // Loaded and validated by the kernel for the change; its state is the open one then (#499).
    assert_eq!(counts(profile), [1, 1, 1, 1, 1]);
    assert_eq!(engine.built_walls().len() - built_before, 1);
    assert_eq!((profile.cache_hits(), profile.cache_misses()), (2, 1));
}

#[test]
fn a_deletion_counts_the_checks_the_kernel_makes_of_the_state_before() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);

    let result = orchestrator
        .profiled("delete_objects", |orchestrator| {
            orchestrator.delete_objects(&["wall-001".to_string()])
        })
        .unwrap();

    assert_accepted(&result);
    // The state after it, and twice the state before it (for new errors and for the Change
    // Entry of the deleted wall).
    let profile = orchestrator.last_profile().unwrap();
    assert_eq!(counts(profile), [1, 3, 1, 0, 1]);
}

/// Rückgängig and Wiederholen are changes like any other; a blocked one leaves the open
/// project, so there is nothing to derive or to draw.
#[test]
fn undo_redo_and_a_blocked_change_load_the_project_once() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 10.0], [4.0, 10.0]))
            .unwrap(),
    );

    // The deletion of the wall validates as in the test before this one.
    let undone = orchestrator
        .profiled("undo", |orchestrator| orchestrator.undo())
        .unwrap();
    assert_accepted(&undone);
    let [load, _, derive, occt, state] = counts(orchestrator.last_profile().unwrap());
    assert_eq!([load, derive, occt, state], [1, 1, 0, 1]);

    let redone = orchestrator
        .profiled("redo", |orchestrator| orchestrator.redo())
        .unwrap();
    assert_accepted(&redone);
    assert_eq!(
        counts(orchestrator.last_profile().unwrap()),
        [1, 1, 1, 1, 1]
    );

    let blocked = orchestrator
        .profiled("create_wall", |orchestrator| {
            orchestrator.create_wall(&wall_from([1.0, 1.0], [1.0, 1.0]))
        })
        .unwrap();
    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert_eq!(
        counts(orchestrator.last_profile().unwrap()),
        [1, 1, 0, 0, 1]
    );
}

#[test]
fn a_view_drawn_differently_derives_the_open_project_no_second_time() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);

    orchestrator
        .profiled("change_saved_view", |orchestrator| {
            orchestrator.change_saved_view("view-001", &[pen_set("pen-set-003")])
        })
        .unwrap();
    assert_eq!(counts(orchestrator.last_profile().unwrap())[2], 0);

    let state = orchestrator
        .profiled("change_saved_view", |orchestrator| {
            let filter = combination(CadAttributeKind::RenovationFilter, DEMOLITION_AND_EXISTING);
            orchestrator.change_saved_view("view-001", &[filter])
        })
        .unwrap();
    assert_eq!(counts(orchestrator.last_profile().unwrap())[2], 0);
    // The walls are new, so the filter hides them.
    assert_eq!(state.scenes[0].walls, []);
}

/// One scene per open Saved View (#583): the bodies are those of the floor plan, so opening,
/// closing and another Pen Set build none, and a change builds each changed component once.
#[test]
fn a_component_is_built_once_however_many_saved_views_are_open() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);
    for name in ["Umbau", "Übersicht"] {
        assert_accepted(
            &orchestrator
                .create_saved_view(&NewSavedView {
                    view_id: "view-001".to_string(),
                    name: name.to_string(),
                    scale: 50.0,
                    region: None,
                    combinations: Vec::new(),
                    override_rules: Vec::new(),
                    own_of: None,
                    display_style: Default::default(),
                })
                .unwrap(),
        );
    }
    let step = |orchestrator: &mut Orchestrator,
                action: &dyn Fn(&mut Orchestrator) -> ProjectState| {
        let state = orchestrator.profiled("step", |orchestrator| action(orchestrator));
        (
            state.view_scenes.len(),
            counts(orchestrator.last_profile().unwrap()),
        )
    };

    for (open, id) in [(1, "saved-view-001"), (2, "saved-view-002")] {
        let (scenes, [load, _, derive, occt, _]) = step(&mut orchestrator, &|orchestrator| {
            orchestrator.open_saved_view(id).unwrap()
        });
        assert_eq!((scenes, [load, derive, occt]), (open, [0, 0, 0]));
    }
    let (_, [load, _, derive, occt, _]) = step(&mut orchestrator, &|orchestrator| {
        orchestrator
            .change_saved_view("saved-view-001", &[pen_set("pen-set-003")])
            .unwrap()
    });
    assert_eq!([load, derive, occt], [0, 0, 0]);

    let (scenes, [_, _, derive, occt, _]) = step(&mut orchestrator, &|orchestrator| {
        let created = orchestrator
            .create_wall(&wall_from([0.0, 10.0], [4.0, 10.0]))
            .unwrap();
        assert_accepted(&created);
        created.state
    });
    assert_eq!((scenes, [derive, occt]), (2, [1, 1]));

    let (scenes, [load, _, derive, occt, _]) = step(&mut orchestrator, &|orchestrator| {
        orchestrator.close_saved_view("saved-view-001").unwrap()
    });
    assert_eq!((scenes, [load, derive, occt]), (1, [0, 0, 0]));
}

#[test]
fn the_component_list_makes_its_quantities_once_per_state_and_derives_nothing() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);
    let window = |distance: f64| NewWindow {
        host_ref: "wall-001".to_string(),
        distance,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: vec![
            ParameterSetting::number("width", 1.0),
            ParameterSetting::number("height", 1.2),
        ],
    };
    // Every change derives its state once, with its checks and its meshes.
    let change = |orchestrator: &mut Orchestrator, distance: f64| {
        let result = orchestrator
            .profiled("create_window", |orchestrator| {
                orchestrator.create_window(&window(distance))
            })
            .unwrap();
        assert_accepted(&result);
        assert_eq!(counts(orchestrator.last_profile().unwrap())[2], 1);
    };
    // The windows of the list with quantities, and the runs of the stages.
    let list = |orchestrator: &mut Orchestrator| {
        let list = orchestrator
            .profiled("component_list", |orchestrator| {
                orchestrator.component_list()
            })
            .unwrap();
        let windows = list
            .iter()
            .filter(|entry| entry.object_type == "window")
            .filter(|entry| {
                let quantities = entry.quantities.as_ref().expect("a window has quantities");
                quantities["roughArea"] > 0.0
            })
            .count();
        let profile = orchestrator.last_profile().unwrap();
        assert_eq!(counts(profile), [0; 5]);
        let quantities = profile.stage(Stage::Quantities);
        assert!(quantities.duration > Duration::ZERO);
        (windows, quantities.count)
    };

    change(&mut orchestrator, 1.0);
    assert_eq!(list(&mut orchestrator), (1, 1));
    assert_eq!(list(&mut orchestrator), (1, 0), "the same state");
    // A new state has quantities of its own, not the old ones.
    change(&mut orchestrator, 3.0);
    assert_eq!(list(&mut orchestrator), (2, 1));
    orchestrator.undo().unwrap();
    assert_eq!(list(&mut orchestrator), (1, 1));
}

#[test]
fn the_working_changes_after_a_model_commit_load_nothing() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);
    set_test_author(folder.path());
    orchestrator.model_commit("Zwei Wände", "").unwrap();

    // The open state is the one of the commit, from the first ones on.
    for _ in 0..2 {
        let changes = orchestrator
            .profiled("working_changes", |orchestrator| {
                orchestrator.working_changes()
            })
            .unwrap();
        assert_eq!(changes.entries, []);
        let profile = orchestrator.last_profile().unwrap();
        assert_eq!(counts(profile), [0, 0, 0, 0, 0]);
    }
}

#[test]
fn each_action_starts_a_profile_of_its_own_and_other_operations_leave_the_last_one() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);

    orchestrator
        .profiled("project_state", |orchestrator| orchestrator.project_state())
        .unwrap();
    orchestrator.working_changes().unwrap();

    let profile = orchestrator.last_profile().unwrap();
    assert_eq!(profile.action(), "project_state");
    assert_eq!(counts(profile), [0, 0, 0, 0, 1]);
}

#[test]
fn the_log_line_is_the_prefix_and_a_json_object_with_the_stages_in_order() {
    hide_machine_git_configuration();
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (orchestrator, _) = opened(&folder, &user_data);
    let profile = orchestrator.last_profile().unwrap().clone();

    let line = profile
        .answered(Duration::from_micros(1500), 4711)
        .log_line();

    assert!(!line.contains('\n'));
    let json = line
        .strip_prefix(PROFILE_PREFIX)
        .and_then(|rest| rest.strip_prefix(' '))
        .expect("the line starts with the prefix");
    let entry: Value = serde_json::from_str(json).expect("the rest is JSON");
    assert_eq!(entry["action"], "open_project");
    assert!(entry["ms"].as_f64().unwrap() > 0.0);
    assert_eq!(entry["answerBytes"], 4711);
    let stages = entry["stages"].as_array().unwrap();
    assert_eq!(
        stages
            .iter()
            .map(|stage| stage["stage"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "load",
            "validate",
            "derive",
            "occt",
            "state",
            "quantities",
            "json"
        ]
    );
    assert_eq!(
        (&stages[3]["cacheHits"], &stages[3]["cacheMisses"]),
        (&Value::from(0), &Value::from(2))
    );
    assert_eq!(stages[0].get("cacheHits"), None);
    let records = load_project(folder.path()).unwrap().record_count();
    assert_eq!(stages[0]["filesRead"], records);
    assert_eq!(stages[3].get("filesRead"), None);
    // Two walls.
    assert_eq!(stages[2]["components"], 2);
    assert_eq!(stages[3].get("components"), None);
    assert_eq!(stages[6]["ms"], 1.5);
}

/// A change of a wall derives it and the walls connected to it, not the others (#631).
#[test]
fn a_change_derives_only_the_components_it_concerns() {
    let folder = project_with_two_walls();
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _) = opened(&folder, &user_data);
    assert_eq!(orchestrator.last_profile().unwrap().derived_components(), 2);

    let set_height = |orchestrator: &mut Orchestrator, height: f64| {
        let outcome = orchestrator.profiled("change", |orchestrator| {
            orchestrator.change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", height)],
            )
        });
        assert_accepted(&outcome.unwrap());
        orchestrator.last_profile().unwrap().derived_components()
    };
    assert_eq!(set_height(&mut orchestrator, 2.5), 1);

    // A wall from the end of the first one, connected to it.
    let mut wall = wall_from([4.0, 0.0], [4.0, 3.0]);
    wall.connections.start = vec![WallEndRef {
        wall_id: "wall-001".to_string(),
        end: WallEnd::End,
    }];
    let corner = orchestrator.profiled("create", |orchestrator| orchestrator.create_wall(&wall));
    assert_accepted(&corner.unwrap());
    assert_eq!(orchestrator.last_profile().unwrap().derived_components(), 2);
    assert_eq!(set_height(&mut orchestrator, 2.6), 2);
}
