//! The floor plans of the tab *Merge* (#368, ADR 0016), at Seam B (ADR 0001): with a
//! temporary project folder, the real Project Kernel and real libgit2. The orchestrator gives
//! the scene of a Storey for the target, the incoming branch and the result, each with the
//! mark of every component against the common state: created, updated or deleted, and whether
//! an answer confirmed it. Taken back or not taken, a component stands as in the common state
//! again and has no mark. The 3D view of a side (#379) shows all Storeys of its state with
//! the same marks. Like `merge.rs`, this test program hides the machine's Git configuration
//! and sets the author in each repository.

use application_orchestrator::{
    CadAttributeKind, DisplayStyle, MergeAnswer, MergeMark, MergeMarkChange, MergeModelScene,
    MergeScene, MergeSceneSide, Orchestrator, ParameterSetting, SavedViewSetting,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, geometry_of,
    hide_machine_git_configuration, set_test_author, wall_from,
};

#[test]
fn the_scenes_of_a_merge_mark_each_component_against_the_common_state_and_follow_the_answers() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_deletes_main_adds(&user_data, &folder);
    orchestrator.merge_start("variante").unwrap();

    let scenes = orchestrator.merge_scene("storey-ground").unwrap();

    // main made wall-001 higher and added wall-003; nothing is answered yet.
    assert_eq!(
        marks(&scenes.target),
        [
            mark("wall-001", MergeMarkChange::Updated, false),
            mark("wall-003", MergeMarkChange::Created, false),
        ]
    );
    assert_eq!(walls(&scenes.target), ["wall-001", "wall-002", "wall-003"]);
    assert_eq!(height(&scenes.target, "wall-001"), 3.0);
    // variante deleted wall-002: it is not in the scene, only drawn from the common state.
    assert_eq!(
        marks(&scenes.incoming),
        [mark("wall-002", MergeMarkChange::Deleted, false)]
    );
    assert_eq!(walls(&scenes.incoming), ["wall-001"]);
    assert_eq!(deleted(&scenes.incoming), ["wall-002"]);
    assert!(scenes.result.is_none(), "the result waits for both steps");

    // Taken back, wall-001 stands as in the common state again; kept, wall-003 is grey.
    orchestrator
        .merge_answer("chg:wall-001", MergeAnswer::Revert)
        .unwrap();
    orchestrator
        .merge_answer("new:wall-003", MergeAnswer::Keep)
        .unwrap();
    let scenes = orchestrator.merge_scene("storey-ground").unwrap();
    assert_eq!(
        marks(&scenes.target),
        [mark("wall-003", MergeMarkChange::Created, true)]
    );
    assert_eq!(height(&scenes.target, "wall-001"), 2.8);
    assert!(scenes.result.is_none());

    orchestrator.merge_take_all_without_conflict().unwrap();
    let scenes = orchestrator.merge_scene("storey-ground").unwrap();
    assert_eq!(
        marks(&scenes.incoming),
        [mark("wall-002", MergeMarkChange::Deleted, true)]
    );
    let result = scenes.result.expect("both steps are done");
    assert_eq!(
        marks(&result),
        [
            mark("wall-002", MergeMarkChange::Deleted, false),
            mark("wall-003", MergeMarkChange::Created, false),
        ]
    );
    assert_eq!(walls(&result), ["wall-001", "wall-003"]);
    assert_eq!(deleted(&result), ["wall-002"]);
    assert_eq!(height(&result, "wall-001"), 2.8);
}

/// The plans of a merge show everything, whatever the floor plan and 3D are shown with (#593).
#[test]
fn the_plans_of_a_merge_go_by_no_view() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_deletes_main_adds(&user_data, &folder);
    // „Abbruch und Bestand“ hides the walls, which are new, in the floor plan and in 3D.
    let filter = "renovation-filter-003";
    orchestrator.choose_renovation_filter(filter).unwrap();
    let settings = [
        combination(CadAttributeKind::RenovationFilter, filter),
        SavedViewSetting::Style {
            value: DisplayStyle::Wireframe,
        },
    ];
    let state = orchestrator
        .change_saved_view("view-001", &settings)
        .unwrap();
    assert_eq!(state.scenes[0].walls, []);

    orchestrator.merge_start("variante").unwrap();
    let scenes = orchestrator.merge_scene("storey-ground").unwrap();

    assert_eq!(walls(&scenes.target), ["wall-001", "wall-002", "wall-003"]);
    assert!(!scenes.target.scene.cut_polygons.is_empty());
}

#[test]
fn not_taken_a_deletion_of_the_incoming_branch_stands_as_in_the_common_state() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_deletes_main_adds(&user_data, &folder);
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();

    orchestrator
        .merge_answer("del:wall-002", MergeAnswer::Skip)
        .unwrap();

    let scenes = orchestrator.merge_scene("storey-ground").unwrap();
    assert_eq!(marks(&scenes.incoming), []);
    assert_eq!(walls(&scenes.incoming), ["wall-001", "wall-002"]);
    assert!(deleted(&scenes.incoming).is_empty());
    assert_eq!(
        marks(scenes.result.as_ref().unwrap()),
        [
            mark("wall-001", MergeMarkChange::Updated, false),
            mark("wall-003", MergeMarkChange::Created, false),
        ]
    );
}

#[test]
fn the_3d_scene_of_each_side_marks_each_component_against_the_common_state_and_follows_the_answers()
{
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_deletes_main_adds(&user_data, &folder);
    orchestrator.merge_start("variante").unwrap();
    let side =
        |orchestrator: &mut Orchestrator, side| orchestrator.merge_model_scene(side).unwrap();

    // main made wall-001 higher and added wall-003; nothing is answered yet.
    let target = side(&mut orchestrator, MergeSceneSide::Target).expect("the target has one");
    assert_eq!(
        target.marks,
        [
            mark("wall-001", MergeMarkChange::Updated, false),
            mark("wall-003", MergeMarkChange::Created, false),
        ]
    );
    assert_eq!(shown(&target), ["wall-001", "wall-002", "wall-003"]);
    assert!(deleted_3d(&target).is_empty());
    // variante deleted wall-002: it is not in the scene, only drawn from the common state.
    let incoming = side(&mut orchestrator, MergeSceneSide::Incoming).unwrap();
    assert_eq!(
        incoming.marks,
        [mark("wall-002", MergeMarkChange::Deleted, false)]
    );
    assert_eq!(shown(&incoming), ["wall-001"]);
    assert_eq!(deleted_3d(&incoming), ["wall-002"]);
    assert!(
        side(&mut orchestrator, MergeSceneSide::Result).is_none(),
        "the result waits for both steps"
    );

    // Taken back, wall-001 stands as in the common state again; kept, wall-003 is grey.
    orchestrator
        .merge_answer("chg:wall-001", MergeAnswer::Revert)
        .unwrap();
    orchestrator
        .merge_answer("new:wall-003", MergeAnswer::Keep)
        .unwrap();
    let target = side(&mut orchestrator, MergeSceneSide::Target).unwrap();
    assert_eq!(
        target.marks,
        [mark("wall-003", MergeMarkChange::Created, true)]
    );
    assert!((top(&orchestrator, &target, "wall-001") - 2.8).abs() < 1e-4);

    orchestrator.merge_take_all_without_conflict().unwrap();
    let incoming = side(&mut orchestrator, MergeSceneSide::Incoming).unwrap();
    assert_eq!(
        incoming.marks,
        [mark("wall-002", MergeMarkChange::Deleted, true)]
    );
    let result = side(&mut orchestrator, MergeSceneSide::Result).expect("both steps are done");
    assert_eq!(
        result.marks,
        [
            mark("wall-002", MergeMarkChange::Deleted, false),
            mark("wall-003", MergeMarkChange::Created, false),
        ]
    );
    assert_eq!(shown(&result), ["wall-001", "wall-003"]);
    assert_eq!(deleted_3d(&result), ["wall-002"]);
}

#[test]
fn the_scenes_of_a_merge_need_a_running_merge_and_a_storey_of_the_target() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_deletes_main_adds(&user_data, &folder);

    assert_eq!(
        orchestrator
            .merge_scene("storey-ground")
            .unwrap_err()
            .to_string(),
        "Es läuft kein Merge."
    );
    assert_eq!(
        orchestrator
            .merge_model_scene(MergeSceneSide::Target)
            .unwrap_err()
            .to_string(),
        "Es läuft kein Merge."
    );
    orchestrator.merge_start("variante").unwrap();
    assert_eq!(
        orchestrator
            .merge_scene("storey-x")
            .unwrap_err()
            .to_string(),
        "Einen Storey „storey-x“ gibt es nicht."
    );
}

/// A new project with the walls wall-001 from (0, 0) to (4, 0) and wall-002 from (0, 3) to
/// (4, 3), both 2.8 m high, in its first Model Commit; then the branch `variante`, which deletes
/// wall-002, and `main`, which makes wall-001 3 m high and adds wall-003 from (0, 6) to (4, 6),
/// each committed; `main` is current.
fn variante_deletes_main_adds(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    for (start, end) in [([0.0, 0.0], [4.0, 0.0]), ([0.0, 3.0], [4.0, 3.0])] {
        assert_accepted(&orchestrator.create_wall(&wall_from(start, end)).unwrap());
    }
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    orchestrator.model_commit("Ohne wall-002", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Höher, wall-003", "").unwrap();
    orchestrator
}

fn mark(entity_id: &str, change: MergeMarkChange, confirmed: bool) -> MergeMark {
    MergeMark {
        entity_id: entity_id.to_string(),
        change,
        confirmed,
    }
}

fn marks(scene: &MergeScene) -> Vec<MergeMark> {
    scene.marks.clone()
}

/// The IDs of the walls the scene shows, in its order.
fn walls(scene: &MergeScene) -> Vec<&str> {
    scene
        .scene
        .walls
        .iter()
        .map(|wall| wall.entity_id.as_str())
        .collect()
}

/// The IDs of the components drawn from the common state because the side deleted them.
fn deleted(scene: &MergeScene) -> Vec<&str> {
    let mut ids: Vec<&str> = scene
        .deleted_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}

fn height(scene: &MergeScene, entity_id: &str) -> f64 {
    scene
        .scene
        .walls
        .iter()
        .find(|wall| wall.entity_id == entity_id)
        .unwrap()
        .height
}

/// The IDs of the components the 3D scene shows, each once, in its order.
fn shown(scene: &MergeModelScene) -> Vec<&str> {
    let mut ids: Vec<&str> = scene
        .scene
        .meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}

/// The IDs of the components the 3D scene draws from the common state because the side
/// deleted them.
fn deleted_3d(scene: &MergeModelScene) -> Vec<&str> {
    let mut ids: Vec<&str> = scene
        .deleted_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}

/// The highest point of the meshes of `entity_id` in the 3D scene, which `orchestrator`
/// answered, in metres.
fn top(orchestrator: &Orchestrator, scene: &MergeModelScene, entity_id: &str) -> f64 {
    let store = orchestrator.mesh_store();
    scene
        .scene
        .meshes
        .iter()
        .filter(|mesh| mesh.entity_id == entity_id)
        .flat_map(|mesh| geometry_of(&store, mesh).positions.clone())
        .skip(2)
        .step_by(3)
        .map(f64::from)
        .fold(f64::NEG_INFINITY, f64::max)
}
