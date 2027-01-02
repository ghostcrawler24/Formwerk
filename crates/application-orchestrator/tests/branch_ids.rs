//! Branch IDs when drawing in a branch (#456, ADR 0019), at Seam B (ADR 0001): the
//! orchestrator sets the ID-Schema of the open state from the Git branch and its Branch Code
//! in `branch-codes.json`, so what is created in a branch other than `main` gets a Branch ID
//! `<prefix>~<code>-<random>` and leaves `id-counters.json` untouched, while `main` goes on
//! with Main IDs. The random parts come from the fixed sequence with seed 1 (`m23ynw`,
//! `02smkj`, `gw3c9t`, `zck2fz`, …), which the orchestrator of the tests gets. Real Project
//! Kernel and libgit2; like `branches.rs`, this test program hides the machine's Git
//! configuration and sets the author in each repository.

use std::sync::Mutex;

use application_orchestrator::{
    CadAttributeEdit, CadAttributeEntry, CadAttributeKind, ChangeOperation, ChangeResult,
    MultiplyOpening, NewWindow, ObjectTransform, OpeningAnchor, Orchestrator, ParameterSetting,
    ParameterValue, PullOutcome, StoreyEntry, SwitchChoice, Transformation, WallSide,
    clone_project, connect_remote, pull_remote, push_remote,
};
use git2::{Repository, RepositoryInitOptions};
use project_kernel::{IdForm, IdRandom};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from, without_revision,
};

#[test]
fn a_wall_and_its_window_in_a_branch_get_branch_ids_and_main_goes_on_with_main_ids() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let counters = read(&folder, "id-counters.json");

    let wall = created(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    let presets = orchestrator.tool_presets("window").unwrap();
    let window = created(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: wall.clone(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: presets,
            })
            .unwrap(),
    );

    assert_eq!(wall, "wall~DV-m23ynw");
    assert_eq!(window, "window~DV-02smkj");
    let window_record = read(&folder, "objects/wall~DV-m23ynw/window~DV-02smkj.json");
    assert!(
        window_record.contains(r#""hostRef": "wall~DV-m23ynw""#),
        "{window_record}"
    );
    assert!(
        folder
            .path()
            .join("objects/wall~DV-m23ynw/object.json")
            .exists()
    );
    assert_eq!(read(&folder, "id-counters.json"), counters);
    assert!(orchestrator.project_state().unwrap().diagnostics.is_empty());

    // On `main` the next wall gets the next Main ID.
    orchestrator
        .switch_branch("main", Some(SwitchChoice::Discard))
        .unwrap();
    let wall = created(
        &orchestrator
            .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
            .unwrap(),
    );
    assert_eq!(wall, "wall-002");
}

/// The completion of the CAD Attributes on opening gives out IDs after the ID-Schema of the
/// branch, and the state it leaves in memory is the one of the folder.
#[test]
fn what_opening_completes_in_a_branch_gets_branch_ids() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    orchestrator.close_project();
    std::fs::remove_file(folder.path().join("cad/line-types.json")).unwrap();
    let counters = read(&folder, "id-counters.json");

    let state = orchestrator.open_project(folder.path()).unwrap();

    let line_types = read(&folder, "cad/line-types.json");
    assert!(
        line_types.contains(r#""id": "line-type~DV-m23ynw""#),
        "{line_types}"
    );
    assert_eq!(read(&folder, "id-counters.json"), counters);
    let loaded = support::orchestrator(&user_data)
        .open_project(folder.path())
        .unwrap();
    assert_eq!(without_revision(state), without_revision(loaded));
}

#[test]
fn copies_multiplied_openings_comments_notes_storeys_and_materials_in_a_branch_get_branch_ids() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let counters = read(&folder, "id-counters.json");
    let presets = orchestrator.tool_presets("window").unwrap();
    let window = created(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-001".to_string(),
                distance: 1.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: presets,
            })
            .unwrap(),
    );

    let copy = created_all(
        &orchestrator
            .transform_objects(&ObjectTransform {
                entity_ids: vec!["wall-001".to_string()],
                transformation: Transformation::Move { offset: [0.0, 5.0] },
                copies: 1,
            })
            .unwrap(),
    );
    let multiplied = created_all(
        &orchestrator
            .multiply_opening(&MultiplyOpening {
                entity_id: window.clone(),
                count: 1,
                distance: 1.5,
            })
            .unwrap(),
    );
    let comment = created(
        &orchestrator
            .create_comment(&["wall-001".to_string()], "Höhe?")
            .unwrap(),
    );
    let note = created(&orchestrator.create_note("Besprechung", "").unwrap());
    assert_accepted(
        &orchestrator
            .change_storeys(&[
                storey(Some("storey-ground"), "Erdgeschoss", 0.0, 3.0),
                storey(None, "Obergeschoss", 3.0, 3.0),
            ])
            .unwrap(),
    );
    // A Building Material with the values of the first one and a name of its own.
    let settings = materials(&orchestrator)[0]
        .values
        .iter()
        .map(|value| ParameterSetting {
            key: value.key.clone(),
            value: match value.key.as_str() {
                "name" => Some(ParameterValue::Text("Lehm".to_string())),
                _ => value.value.clone(),
            },
        })
        .collect();
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Create {
                kind: CadAttributeKind::BuildingMaterial,
                settings,
            }])
            .unwrap(),
    );

    assert_branch_id(&window, "window");
    // The copy of the wall takes its window along.
    assert_eq!(copy.len(), 2, "{copy:?}");
    for (id, prefix) in copy.iter().zip(["wall", "window"]) {
        assert_branch_id(id, prefix);
    }
    assert_eq!(multiplied.len(), 1, "{multiplied:?}");
    assert_branch_id(&multiplied[0], "window");
    assert_branch_id(&comment, "comment");
    assert_branch_id(&note, "note");
    let new_storey = orchestrator
        .project_state()
        .unwrap()
        .storeys
        .into_iter()
        .map(|storey| storey.id)
        .find(|id| id != "storey-ground")
        .expect("the new Storey");
    assert_branch_id(&new_storey, "storey");
    let new_material = materials(&orchestrator)
        .into_iter()
        .find(|entry| entry.name == "Lehm")
        .expect("the new Building Material")
        .id;
    assert_branch_id(&new_material, "material");
    assert_eq!(read(&folder, "id-counters.json"), counters);
}

#[test]
fn a_wall_undone_gives_no_number_back_on_main_and_its_branch_id_never_comes_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    let undone = created(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    assert_accepted(&orchestrator.undo().unwrap());
    let next = created(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    assert_eq!((undone.as_str(), next.as_str()), ("wall-002", "wall-003"));

    orchestrator
        .switch_branch("main", Some(SwitchChoice::Discard))
        .unwrap();
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let undone = created(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    assert_accepted(&orchestrator.undo().unwrap());
    let next = created(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    assert_eq!(
        (undone.as_str(), next.as_str()),
        ("wall~DV-m23ynw", "wall~DV-02smkj")
    );
}

#[test]
fn two_computers_on_one_branch_give_different_branch_ids_and_pull_merges_them_without_conflict() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    orchestrator
        .lock()
        .unwrap()
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    push_remote(&orchestrator).unwrap();

    // The second computer has a random sequence of its own.
    let second = ProjectFixture::empty_folder("Zweiter Rechner");
    let max = Mutex::new(orchestrator_seeded(&user_data, 2));
    clone_project(&max, &address(&remote), second.path()).unwrap();
    set_test_author(second.path());
    let theirs = {
        let mut max = max.lock().unwrap();
        max.switch_branch("dachvariante", None).unwrap();
        let wall = created(&max.create_wall(&wall_from([0.0, 6.0], [4.0, 6.0])).unwrap());
        max.model_commit("Wand von Max", "").unwrap();
        wall
    };
    push_remote(&max).unwrap();

    let mine = {
        let mut orchestrator = orchestrator.lock().unwrap();
        let wall = created(
            &orchestrator
                .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
                .unwrap(),
        );
        orchestrator.model_commit("Meine Wand", "").unwrap();
        wall
    };
    let pulled = pull_remote(&orchestrator, None).unwrap();

    assert_branch_id(&theirs, "wall");
    assert_eq!(mine, "wall~DV-m23ynw");
    assert_ne!(mine, theirs);
    let PullOutcome::Merging { merge, .. } = pulled else {
        panic!("no merge: {pulled:?}");
    };
    let entries = merge.step1.iter().chain(&merge.step2).collect::<Vec<_>>();
    assert!(
        entries.iter().all(|entry| entry.conflicts.is_empty()),
        "{entries:?}"
    );
    {
        let mut orchestrator = orchestrator.lock().unwrap();
        orchestrator.merge_keep_all().unwrap();
        orchestrator.merge_take_all_without_conflict().unwrap();
        orchestrator.merge_finish().unwrap();
    }
    let mut expected = vec!["wall-001".to_string(), mine, theirs];
    expected.sort();
    assert_eq!(object_folders(&folder), expected);
    push_remote(&orchestrator).unwrap();
}

#[test]
fn a_clone_has_the_ids_of_the_repository_also_the_branch_ids_of_a_remote_branch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    {
        let mut orchestrator = orchestrator.lock().unwrap();
        orchestrator
            .create_branch("dachvariante", Some("DV"))
            .unwrap();
        created(
            &orchestrator
                .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
                .unwrap(),
        );
        orchestrator.model_commit("Wand im Branch", "").unwrap();
    }
    push_remote(&orchestrator).unwrap();

    let second = ProjectFixture::empty_folder("Zweiter Rechner");
    let max = Mutex::new(orchestrator_seeded(&user_data, 2));
    clone_project(&max, &address(&remote), second.path()).unwrap();

    assert_eq!(object_folders(&second), ["wall-001"]);
    max.lock()
        .unwrap()
        .switch_branch("dachvariante", None)
        .unwrap();
    assert_eq!(object_folders(&second), ["wall-001", "wall~DV-m23ynw"]);
    assert_eq!(
        read(&second, "objects/wall~DV-m23ynw/object.json"),
        read(&folder, "objects/wall~DV-m23ynw/object.json")
    );
}

/// Asserts that `id` is a Branch ID with the prefix `prefix` and the Branch Code `DV`.
#[track_caller]
fn assert_branch_id(id: &str, prefix: &str) {
    assert!(
        matches!(
            IdForm::of(id),
            Some(IdForm::Branch { prefix: found, code: "DV", .. }) if found == prefix
        ),
        "{id} is no Branch ID {prefix}~DV-…"
    );
}

/// The IDs of the Project Entities the accepted change `result` created, in its order.
fn created_all(result: &ChangeResult) -> Vec<String> {
    assert_accepted(result);
    result
        .entries
        .iter()
        .filter(|entry| entry.operation == ChangeOperation::Created)
        .map(|entry| entry.entity_id.clone())
        .collect()
}

/// The Building Materials of the open project.
fn materials(orchestrator: &Orchestrator) -> Vec<CadAttributeEntry> {
    orchestrator
        .cad_attributes()
        .unwrap()
        .into_iter()
        .find(|list| list.kind == CadAttributeKind::BuildingMaterial)
        .expect("the Building Materials")
        .entries
}

fn storey(id: Option<&str>, name: &str, elevation: f64, height: f64) -> StoreyEntry {
    StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height,
    }
}

/// The names of the folders under `objects/` of the project in `folder`, sorted.
fn object_folders(folder: &ProjectFixture) -> Vec<String> {
    let mut names = std::fs::read_dir(folder.path().join("objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    names.sort();
    names
}

fn bare_repository() -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("remote.git");
    Repository::init_opts(
        folder.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    folder
}

/// The address of the repository in `folder` as a Remote: its path.
fn address(folder: &ProjectFixture) -> String {
    folder.path().to_string_lossy().into_owned()
}

/// An orchestrator whose Branch IDs take the fixed sequence with `seed`.
fn orchestrator_seeded(user_data: &UserDataFolder, seed: u32) -> Orchestrator {
    let mut orchestrator = orchestrator(user_data);
    orchestrator.set_id_random(IdRandom::seeded(seed));
    orchestrator
}

/// The ID of the one Project Entity the accepted change `result` created.
fn created(result: &ChangeResult) -> String {
    assert_accepted(result);
    let created = result
        .entries
        .iter()
        .filter(|entry| entry.operation == ChangeOperation::Created)
        .map(|entry| entry.entity_id.clone())
        .collect::<Vec<_>>();
    assert_eq!(created.len(), 1, "{created:?}");
    created.into_iter().next().unwrap()
}

fn read(folder: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(folder.path().join(path)).unwrap()
}

/// A new project in `folder` with the wall wall-001 in its first Model Commit on `main`.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator_with(FakeEngine::new(), user_data)
}
