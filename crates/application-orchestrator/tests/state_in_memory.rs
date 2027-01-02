//! The state in memory after a change (#499), at Seam B (ADR 0001): the open project takes
//! over the state the kernel checked and wrote, without loading the folder again. What must
//! hold after every change, that this state is the one a fresh load of the folder gives, the
//! orchestrator of [`support`] checks in every test program ([`support::assert_as_on_disk`]);
//! here are the cases made for it: long sequences, a branch, edits by hand, a write that
//! fails. Before a change only the files that changed are read (#630): that they are few, and
//! all of them where nobody knows what changed, the cases at the end tell; so too that only
//! what a change concerns is checked again (#632).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeResult, ChangeStatus, NewDoor, NewSlab,
    NewSlabCutout, NewWindow, OpeningAnchor, Orchestrator, OutlinePoint, ParameterSetting,
    ParameterValue, ProjectState, WallSide,
};
use project_kernel::{is_branch_id, load_project};

mod support;
use support::{
    ProjectFixture, RemovalLock, UserDataFolder, assert_accepted, assert_as_on_disk,
    hide_machine_git_configuration, orchestrator, set_test_author, wall_from, without_revision,
};

const WALL_001: &str = "objects/wall-001/object.json";

/// A new project in `folder` with a Model Commit of the wall wall-001.
fn committed_project(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    draw_wall(&mut orchestrator, 0.0);
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}

/// „Wand anlegen“ along x at `y`; gives the ID of the wall.
fn draw_wall(orchestrator: &mut Orchestrator, y: f64) -> String {
    created(
        &orchestrator
            .create_wall(&wall_from([0.0, y], [6.0, y]))
            .unwrap(),
    )
}

/// The ID of the first entity the accepted change `result` created.
fn created(result: &ChangeResult) -> String {
    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    result
        .entries
        .iter()
        .find(|entry| entry.operation == application_orchestrator::ChangeOperation::Created)
        .expect("the change creates an entity")
        .entity_id
        .clone()
}

fn ring(points: &[[f64; 2]]) -> Vec<OutlinePoint> {
    points
        .iter()
        .map(|&point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .collect()
}

/// Creates, changes and deletes components of every kind, a CAD Attribute, a comment and a
/// note, with walls that are connected; every step is accepted. Gives how many Undo Steps
/// that makes.
fn edit_everything(orchestrator: &mut Orchestrator) -> usize {
    let before = orchestrator.project_state().unwrap().undo_steps.len();
    let south = draw_wall(orchestrator, 10.0);
    let east = created(
        &orchestrator
            .create_wall(&wall_from([7.0, 11.0], [7.0, 16.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .join_corners(&[south.clone(), east.clone()])
            .unwrap(),
    );
    let presets = orchestrator.tool_presets("window").unwrap();
    let window = created(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: south.clone(),
                distance: 1.5,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: presets,
            })
            .unwrap(),
    );
    let presets = orchestrator.tool_presets("door").unwrap();
    let door = created(
        &orchestrator
            .create_door(&NewDoor {
                host_ref: south.clone(),
                distance: 4.0,
                anchor: OpeningAnchor::Center,
                hinge_side: WallSide::Left,
                swing_side: WallSide::Right,
                parameters: presets,
            })
            .unwrap(),
    );
    let presets = orchestrator.tool_presets("slab").unwrap();
    let slab = created(
        &orchestrator
            .create_slab(&NewSlab {
                base_storey: "storey-ground".to_string(),
                outline: ring(&[[0.0, 10.0], [7.0, 10.0], [7.0, 16.0], [0.0, 16.0]]),
                parameters: presets,
            })
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_slab_cutout(&NewSlabCutout {
                slab_id: slab.clone(),
                ring: ring(&[[2.0, 12.0], [3.0, 12.0], [3.0, 13.0], [2.0, 13.0]]),
            })
            .unwrap(),
    );
    let layer = created(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Create {
                kind: CadAttributeKind::Layer,
                settings: vec![
                    ParameterSetting {
                        key: "name".to_string(),
                        value: Some(ParameterValue::Text("Möbel".to_string())),
                    },
                    ParameterSetting {
                        key: "visible".to_string(),
                        value: Some(ParameterValue::Switch(true)),
                    },
                ],
            }])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                std::slice::from_ref(&east),
                &[
                    ParameterSetting {
                        key: "layerRef".to_string(),
                        value: Some(ParameterValue::Text(layer)),
                    },
                    ParameterSetting::number("height", 3.1),
                ],
            )
            .unwrap(),
    );
    assert_accepted(&orchestrator.create_note("Besprechung", "Entwurf").unwrap());
    // With the wall goes its door, with the folder of the wall its records.
    assert_accepted(&orchestrator.delete_objects(&[window]).unwrap());
    assert_accepted(&orchestrator.delete_objects(&[south]).unwrap());
    let state = orchestrator.project_state().unwrap();
    assert!(
        state.scenes[0]
            .walls
            .iter()
            .all(|wall| wall.entity_id != door)
    );
    state.undo_steps.len() - before
}

/// The state `state` without what only the session knows: its Undo Steps and the number of
/// its drawing.
fn without_steps(state: ProjectState) -> ProjectState {
    ProjectState {
        undo: None,
        undo_steps: Vec::new(),
        redo: None,
        ..without_revision(state)
    }
}

/// The open project of `orchestrator` is, to the scenes and the diagnostics, the one a new
/// orchestrator opens from `folder`.
#[track_caller]
fn assert_as_opened_anew(orchestrator: &Orchestrator, folder: &Path) {
    let user_data = UserDataFolder::new();
    let opened = support::orchestrator(&user_data)
        .open_project(folder)
        .unwrap();
    assert_eq!(
        without_steps(orchestrator.project_state().unwrap()),
        without_steps(opened)
    );
}

/// Rückgängig of all `steps` and Wiederholen of all of them, each as on disk.
fn back_and_forth(orchestrator: &mut Orchestrator, folder: &Path, steps: usize) {
    for _ in 0..steps {
        assert_accepted(&orchestrator.undo().unwrap());
    }
    assert_as_opened_anew(orchestrator, folder);
    for _ in 0..steps {
        assert_accepted(&orchestrator.redo().unwrap());
    }
    assert_as_opened_anew(orchestrator, folder);
}

#[test]
fn after_every_change_rueckgaengig_and_wiederholen_the_state_is_the_one_on_disk() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let checked = Arc::new(AtomicUsize::new(0));
    let count = checked.clone();
    orchestrator.set_after_change(Arc::new(move |snapshot, report, derived| {
        assert_as_on_disk(snapshot, report, derived);
        count.fetch_add(1, Ordering::Relaxed);
    }));

    let steps = edit_everything(&mut orchestrator);
    assert_eq!(steps, 12);
    assert_as_opened_anew(&orchestrator, folder.path());
    back_and_forth(&mut orchestrator, folder.path(), steps);

    assert_eq!(checked.load(Ordering::Relaxed), 3 * steps);
}

#[test]
fn in_a_branch_the_state_is_the_one_on_disk_and_goes_on_with_its_branch_ids() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();

    let steps = edit_everything(&mut orchestrator);
    back_and_forth(&mut orchestrator, folder.path(), steps);

    let wall = draw_wall(&mut orchestrator, 30.0);
    assert!(
        is_branch_id(&wall) && wall.starts_with("wall~DV-"),
        "{wall}"
    );
}

/// Renames the wall wall-001 in its record by hand, outside Formwerk.
fn rename_by_hand(folder: &ProjectFixture, name: &str) {
    let path = folder.path().join(WALL_001);
    let text = fs::read_to_string(&path).unwrap();
    let renamed = text.replacen("\"Wand\"", &format!("\"{name}\""), 1);
    assert_ne!(renamed, text);
    fs::write(path, renamed).unwrap();
}

/// The name of the wall wall-001 in the open project.
fn name_of_wall_001(orchestrator: &Orchestrator) -> String {
    orchestrator
        .component_list()
        .unwrap()
        .into_iter()
        .find(|entry| entry.id == "wall-001")
        .and_then(|entry| entry.name)
        .expect("the project has wall-001 with its name")
}

#[test]
fn a_file_changed_by_hand_is_in_the_state_after_the_next_change() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    rename_by_hand(&folder, "Nordwand");
    assert_eq!(name_of_wall_001(&orchestrator), "Wand");

    draw_wall(&mut orchestrator, 3.0);

    assert_eq!(name_of_wall_001(&orchestrator), "Nordwand");
    assert_as_opened_anew(&orchestrator, folder.path());
}

/// The blocked change writes nothing, but it read the folder: as before #499 the state shows
/// what it found there, and without an edit stays as it was.
#[test]
fn a_blocked_change_leaves_the_state_and_takes_in_what_was_changed_by_hand() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let before = orchestrator.project_state().unwrap();
    let blocked = |orchestrator: &mut Orchestrator| {
        let result = orchestrator
            .create_wall(&wall_from([1.0, 1.0], [1.0, 1.0]))
            .unwrap();
        assert_eq!(result.status, ChangeStatus::Blocked);
        result.state
    };

    assert_eq!(blocked(&mut orchestrator), before);
    assert_eq!(orchestrator.project_state().unwrap(), before);

    rename_by_hand(&folder, "Nordwand");
    blocked(&mut orchestrator);
    assert_eq!(name_of_wall_001(&orchestrator), "Nordwand");
    assert_as_opened_anew(&orchestrator, folder.path());
}

/// `branch-codes.json` gives the ID-Schema, so the state after a change has the schema of the
/// file it read, not the one the change began with.
#[test]
fn a_branch_code_changed_by_hand_gives_the_id_schema_after_the_next_change() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let codes = folder.path().join("branch-codes.json");
    let text = fs::read_to_string(&codes).unwrap();
    fs::write(&codes, text.replace("\"DV\"", "\"DX\"")).unwrap();

    draw_wall(&mut orchestrator, 3.0);
    let wall = draw_wall(&mut orchestrator, 6.0);
    assert!(wall.starts_with("wall~DX-"), "{wall}");

    // Without the entry the branch has no code and gives out Main IDs, as one from before the
    // ID system does.
    fs::remove_file(&codes).unwrap();
    draw_wall(&mut orchestrator, 9.0);
    let wall = draw_wall(&mut orchestrator, 12.0);
    assert!(!is_branch_id(&wall), "{wall}");
}

/// Where a write fails, nobody knows for sure what is on disk: the project is loaded again.
#[test]
fn after_a_write_that_fails_the_state_is_loaded_from_disk_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let second = draw_wall(&mut orchestrator, 3.0);
    rename_by_hand(&folder, "Nordwand");
    let lock = RemovalLock::new(&folder.path().join(format!("objects/{second}/object.json")));

    orchestrator
        .delete_objects(&["wall-001".to_string(), second])
        .expect_err("the record of the second wall cannot be removed");
    drop(lock);

    assert_eq!(name_of_wall_001(&orchestrator), "Nordwand");
    assert_as_opened_anew(&orchestrator, folder.path());
    let on_disk = load_project(folder.path()).unwrap();
    assert!(on_disk.record(WALL_001).is_some());
    // The next change goes on from there.
    draw_wall(&mut orchestrator, 6.0);
}

/// Waits until the files in the project folder need not be read again once they were.
fn settle() {
    sleep(Duration::from_millis(3200));
}

/// How many files `action` read.
fn files_read<T>(
    orchestrator: &mut Orchestrator,
    action: impl FnOnce(&mut Orchestrator) -> T,
) -> usize {
    orchestrator.profiled("action", action);
    orchestrator.last_profile().unwrap().files_read()
}

fn record_count(folder: &ProjectFixture) -> usize {
    load_project(folder.path()).unwrap().record_count()
}

fn set_height(orchestrator: &mut Orchestrator, height: f64) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", height)],
            )
            .unwrap(),
    );
}

/// Already the first change after opening reads nothing, and one after it only the file the
/// change before wrote.
#[test]
fn a_change_of_a_wall_does_not_read_the_project() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    for y in 1..10 {
        draw_wall(&mut orchestrator, f64::from(y) * 3.0);
    }
    settle();
    let opening = files_read(&mut orchestrator, |orchestrator| {
        orchestrator.open_project(folder.path()).unwrap();
    });
    assert_eq!(opening, record_count(&folder));

    let first = files_read(&mut orchestrator, |orchestrator| {
        set_height(orchestrator, 3.0);
    });
    let second = files_read(&mut orchestrator, |orchestrator| {
        set_height(orchestrator, 3.1);
    });
    assert_eq!((first, second), (0, 1));

    rename_by_hand(&folder, "Nordwand");
    let blocked = files_read(&mut orchestrator, |orchestrator| {
        orchestrator
            .create_wall(&wall_from([1.0, 1.0], [1.0, 1.0]))
            .unwrap();
    });
    assert_eq!(blocked, 1);
    assert_eq!(name_of_wall_001(&orchestrator), "Nordwand");
}

/// The files are read once and then taken over from the state before: that each state is still
/// the one on disk, the hook of [`support`] checks after every step.
#[test]
fn with_files_that_are_not_read_again_the_state_is_the_one_on_disk() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    settle();
    let steps = edit_everything(&mut orchestrator);
    settle();
    back_and_forth(&mut orchestrator, folder.path(), steps);

    settle();
    draw_wall(&mut orchestrator, 30.0);
    rename_by_hand(&folder, "Nordwand");
    draw_wall(&mut orchestrator, 33.0);
    assert_eq!(name_of_wall_001(&orchestrator), "Nordwand");
    assert_as_opened_anew(&orchestrator, folder.path());
}

#[test]
fn after_a_write_that_fails_and_a_switch_of_the_branch_every_file_is_read() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let second = draw_wall(&mut orchestrator, 3.0);
    orchestrator.model_commit("Zweite Wand", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    settle();
    let height_and_back = |orchestrator: &mut Orchestrator| {
        set_height(orchestrator, 3.0);
        assert_accepted(&orchestrator.undo().unwrap());
    };
    // Now every file is known, so what is read again from here on is read on purpose.
    height_and_back(&mut orchestrator);
    let known = files_read(&mut orchestrator, height_and_back);
    assert!(known < record_count(&folder), "{known}");

    let lock = RemovalLock::new(&folder.path().join(format!("objects/{second}/object.json")));
    let failed = files_read(&mut orchestrator, |orchestrator| {
        orchestrator
            .delete_objects(&["wall-001".to_string(), second])
            .expect_err("the record of the second wall cannot be removed");
    });
    drop(lock);
    assert!(failed >= record_count(&folder), "{failed}");

    let switch = files_read(&mut orchestrator, |orchestrator| {
        orchestrator.switch_branch("main", None).unwrap();
    });
    assert!(switch >= record_count(&folder), "{switch}");
}

/// The validation goes on from that of the open project (#632): only the walls a change concerns
/// are checked again, those changed by hand too, and all of them where nobody knows what changed.
#[test]
fn a_change_checks_only_the_components_it_concerns_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let second = draw_wall(&mut orchestrator, 3.0);
    draw_wall(&mut orchestrator, 6.0);
    orchestrator.open_project(folder.path()).unwrap();
    let last = Arc::new(Mutex::new(Vec::new()));
    let checked = last.clone();
    orchestrator.set_after_change(Arc::new(move |snapshot, report, derived| {
        assert_as_on_disk(snapshot, report, derived);
        *checked.lock().unwrap() = report.checked_objects().map(Path::to_path_buf).collect();
    }));
    let checked = || last.lock().unwrap().clone();
    let record = |id: &str| PathBuf::from(format!("objects/{id}/object.json"));

    set_height(&mut orchestrator, 3.0);
    assert_eq!(checked(), [record("wall-001")]);
    assert_accepted(&orchestrator.undo().unwrap());
    assert_eq!(checked(), [record("wall-001")]);

    rename_by_hand(&folder, "Nordwand");
    let new = draw_wall(&mut orchestrator, 9.0);
    assert_eq!(checked(), [record("wall-001"), record(&new)]);

    let lock = RemovalLock::new(&folder.path().join(record(&second)));
    orchestrator
        .delete_objects(&["wall-001".to_string(), second])
        .expect_err("the record of the second wall cannot be removed");
    drop(lock);
    assert_eq!(checked().len(), 4);
}
