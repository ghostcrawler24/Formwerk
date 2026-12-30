//! The Compare Mode of a floor plan (#386), at Seam B (ADR 0001): with a temporary project
//! folder, the real Project Kernel and real libgit2. The orchestrator compares the open
//! project with the last commit of the current branch: the Change Summary per component and
//! parameter, and the mark of every component on the Storey (added, deleted, changed), what
//! was deleted and the old state of what was changed drawn from the commit. The base can be
//! another branch or a commit, and a view on another branch compares that branch (#394). Like
//! `merge.rs`,
//! this test program hides the machine's Git configuration and sets the author in each
//! repository.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeOperation, CompareBase, CompareMark,
    CompareMarkChange, CompareModelScene, CompareScene, NewWindow, OpeningAnchor, Orchestrator,
    ParameterSetting, ParameterValue, Stage, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination,
    hide_machine_git_configuration, pen_set, set_test_author, wall_from,
};

/// The supplied Umbau-Filter „Abbruch und Bestand“.
const DEMOLITION_AND_EXISTING: &str = "renovation-filter-003";

#[test]
fn the_compare_mode_marks_the_working_changes_against_the_last_commit_and_follows_each_change() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, commit) = committed_walls(&user_data, &folder);
    // wall-001 higher, wall-002 deleted with its window, wall-004 new.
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
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 9.0], [4.0, 9.0]))
            .unwrap(),
    );

    let compared = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();

    assert_eq!(compared.base_commit_id.as_deref(), Some(commit.as_str()));
    assert_eq!(
        changes(&compared),
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-004", ChangeOperation::Created),
            ("wall-002", ChangeOperation::Deleted),
        ]
    );
    assert_eq!(
        marks(&compared),
        [
            mark("wall-001", CompareMarkChange::Changed),
            mark("wall-004", CompareMarkChange::Added),
            mark("wall-002", CompareMarkChange::Deleted),
            mark("window-001", CompareMarkChange::Deleted),
        ]
    );
    // From the commit: the old state of wall-001 and what was deleted; wall-003 is unchanged.
    assert_eq!(from_base(&compared), ["wall-001", "wall-002", "window-001"]);
    assert_eq!(
        outlined_from_base(&compared),
        ["wall-001", "wall-002", "window-001"]
    );

    // Drawing on, the next comparison has the new change too.
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-003".to_string()])
            .unwrap(),
    );
    let compared = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();
    assert_eq!(
        marks(&compared),
        [
            mark("wall-001", CompareMarkChange::Changed),
            mark("wall-004", CompareMarkChange::Added),
            mark("wall-002", CompareMarkChange::Deleted),
            mark("window-001", CompareMarkChange::Deleted),
            mark("wall-003", CompareMarkChange::Deleted),
        ]
    );
    assert_eq!(
        from_base(&compared),
        ["wall-001", "wall-002", "wall-003", "window-001"]
    );
}

/// The commit is derived once (#496), however often the floor plan and the 3D view compare
/// with it; the open project has its own model since it was opened.
#[test]
fn the_commit_compared_with_is_derived_once_for_all_comparisons() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _) = committed_walls(&user_data, &folder);
    let derived = |orchestrator: &Orchestrator| {
        orchestrator
            .last_profile()
            .expect("an action ran")
            .stage(Stage::Derive)
            .count
    };

    orchestrator
        .profiled("compare_scene", |orchestrator| {
            orchestrator.compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        })
        .unwrap();
    assert_eq!(derived(&orchestrator), 1);

    orchestrator
        .profiled("compare_model_scene", |orchestrator| {
            orchestrator.compare_model_scene(&CompareBase::LastCommit, None)
        })
        .unwrap();
    assert_eq!(derived(&orchestrator), 0);
}

#[test]
fn what_the_umbau_filter_of_the_floor_plan_hides_is_hidden_in_the_commit_too() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _) = committed_walls(&user_data, &folder);
    // wall-001 exists, wall-002 is new; both are deleted.
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting {
                    key: "renovationStatus".to_string(),
                    value: Some(ParameterValue::Text("existing".to_string())),
                }],
            )
            .unwrap(),
    );
    orchestrator.model_commit("Bestand", "").unwrap();
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-001".to_string(), "wall-002".to_string()])
            .unwrap(),
    );
    orchestrator
        .change_saved_view(
            "view-001",
            &[combination(
                CadAttributeKind::RenovationFilter,
                DEMOLITION_AND_EXISTING,
            )],
        )
        .unwrap();

    let compared = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();

    // The list has every change; the floor plan only what the filter shows.
    assert_eq!(
        changes(&compared),
        [
            ("wall-001", ChangeOperation::Deleted),
            ("wall-002", ChangeOperation::Deleted),
        ]
    );
    assert_eq!(
        marks(&compared),
        [mark("wall-001", CompareMarkChange::Deleted)]
    );
    assert_eq!(from_base(&compared), ["wall-001"]);
}

/// Story 14: a Layer hidden only in the Working Changes hides what the view draws from the
/// commit too, deleted or the old state of a change, in the floor plan and in 3D.
#[test]
fn a_layer_hidden_in_the_working_changes_hides_what_comes_from_the_commit_too() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _) = committed_walls(&user_data, &folder);
    // wall-001, wall-002 and its window on the Layer „Möbel“, shown in the commit.
    let created = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![
                setting("name", ParameterValue::Text("Möbel".to_string())),
                setting("visible", ParameterValue::Switch(true)),
            ],
        }])
        .unwrap();
    assert_accepted(&created);
    let layer = created
        .entries
        .iter()
        .find(|entry| {
            entry.record_path.starts_with("cad/") && entry.operation == ChangeOperation::Created
        })
        .map(|entry| entry.entity_id.clone())
        .expect("a new Layer");
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &[
                    "wall-001".to_string(),
                    "wall-002".to_string(),
                    "window-001".to_string(),
                ],
                &[setting("layerRef", ParameterValue::Text(layer.clone()))],
            )
            .unwrap(),
    );
    orchestrator.model_commit("Möbel", "").unwrap();
    // Then wall-001 higher, wall-002 deleted with its window, and „Möbel“ hidden: all of it
    // only in the Working Changes.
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
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Change {
                id: layer,
                settings: vec![setting("visible", ParameterValue::Switch(false))],
            }])
            .unwrap(),
    );

    let compared = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();
    let model = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();

    // The list has every change; the view draws nothing of the hidden Layer from the commit.
    assert_eq!(
        changes(&compared)
            .into_iter()
            .filter(|(id, _)| id.starts_with("wall") || id.starts_with("window"))
            .collect::<Vec<_>>(),
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-002", ChangeOperation::Deleted),
        ]
    );
    assert!(
        from_base(&compared).is_empty(),
        "{:?}",
        from_base(&compared)
    );
    assert!(outlined_from_base(&compared).is_empty());
    assert!(
        model_from_base(&model).is_empty(),
        "{:?}",
        model_from_base(&model)
    );
}

/// Story 14: the Pen Set chosen for the floor plan holds for what comes from the commit too;
/// the base is drawn with it (its pens are those of the view) and nothing of it goes missing.
#[test]
fn the_pen_set_of_the_view_holds_for_what_comes_from_the_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _) = committed_walls(&user_data, &folder);
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    let mut standard = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();

    let state = orchestrator
        .change_saved_view("view-001", &[pen_set("pen-set-003")])
        .unwrap();
    let mut draft = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();

    assert_eq!(from_base(&draft), ["wall-002", "window-001"]);
    // The Plan Key names the look too, so it differs; the form does not (#662).
    let [drawn, before] = [&mut draft, &mut standard].map(|scene| {
        let keys = scene.base_plan_keys.take().unwrap();
        let forms = keys.into_iter().map(|key| key.geometry_key.unwrap());
        forms.collect::<Vec<_>>()
    });
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn, before);
    assert_eq!(draft, standard);
    // The outlines from the commit name pens the floor plan of „Entwurf“ has.
    let pens: Vec<u32> = state.scenes[0].pens.iter().map(|pen| pen.number).collect();
    assert!(
        draft
            .base_outlines
            .iter()
            .all(|outline| pens.contains(&outline.pen)),
        "{pens:?}"
    );
}

#[test]
fn before_the_first_commit_everything_is_added() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );

    let compared = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();

    assert_eq!(compared.base_commit_id, None);
    assert_eq!(
        marks(&compared),
        [mark("wall-001", CompareMarkChange::Added)]
    );
    assert!(from_base(&compared).is_empty());
}

#[test]
fn the_3d_view_marks_every_component_of_all_storeys_like_the_floor_plan() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, commit) = committed_walls(&user_data, &folder);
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
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 9.0], [4.0, 9.0]))
            .unwrap(),
    );

    let model = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();
    let plan = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();

    assert_eq!(model.base_commit_id.as_deref(), Some(commit.as_str()));
    // The same Change Summary and marks as the floor plan of the only Storey.
    assert_eq!(model.changes, plan.changes);
    assert_eq!(model.marks, plan.marks);
    // From the commit: the old state of wall-001 and what was deleted, in 3D too.
    assert_eq!(
        model_from_base(&model),
        ["wall-001", "wall-002", "window-001"]
    );

    // A change not committed is in the next one.
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-003".to_string()])
            .unwrap(),
    );
    let model = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();
    assert!(
        model
            .marks
            .contains(&mark("wall-003", CompareMarkChange::Deleted))
    );
    assert_eq!(
        model_from_base(&model),
        ["wall-001", "wall-002", "wall-003", "window-001"]
    );
}

#[test]
fn before_the_first_commit_the_3d_view_adds_everything() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );

    let model = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();

    assert_eq!(model.base_commit_id, None);
    assert_eq!(model.marks, [mark("wall-001", CompareMarkChange::Added)]);
    assert!(model.base_meshes.is_empty());
}

#[test]
fn the_compare_mode_needs_a_storey_of_the_open_project() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _) = committed_walls(&user_data, &folder);

    assert_eq!(
        orchestrator
            .compare_scene("storey-x", &CompareBase::LastCommit, None, None)
            .unwrap_err()
            .to_string(),
        "Einen Storey „storey-x“ gibt es nicht."
    );
}

#[test]
fn against_a_branch_the_open_project_is_compared_with_its_last_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _, variante) = with_variante(&user_data, &folder);

    let compared = orchestrator
        .compare_scene("storey-ground", &branch("variante"), None, None)
        .unwrap();

    assert_eq!(compared.base_commit_id.as_deref(), Some(variante.as_str()));
    // main has wall-001 as before, wall-003 still and wall-004 as a Working Change.
    assert_eq!(
        changes(&compared),
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-003", ChangeOperation::Created),
            ("wall-004", ChangeOperation::Created),
        ]
    );
    assert_eq!(
        marks(&compared),
        [
            mark("wall-001", CompareMarkChange::Changed),
            mark("wall-003", CompareMarkChange::Added),
            mark("wall-004", CompareMarkChange::Added),
        ]
    );
    // The old state of wall-001 is the one of variante.
    assert_eq!(from_base(&compared), ["wall-001"]);
    // In 3D, too.
    let model = orchestrator
        .compare_model_scene(&branch("variante"), None)
        .unwrap();
    assert_eq!(model.marks, compared.marks);
    assert_eq!(model_from_base(&model), ["wall-001"]);

    assert_eq!(
        orchestrator
            .compare_scene("storey-ground", &branch("skizze"), None, None)
            .unwrap_err()
            .to_string(),
        "Einen Branch „skizze“ gibt es nicht."
    );
}

#[test]
fn against_a_commit_of_the_history_everything_since_is_marked() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, first) = committed_walls(&user_data, &folder);
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    orchestrator.model_commit("Ohne wall-002", "").unwrap();
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );

    let compared = orchestrator
        .compare_scene(
            "storey-ground",
            &CompareBase::Commit { id: first.clone() },
            None,
            None,
        )
        .unwrap();

    assert_eq!(compared.base_commit_id.as_deref(), Some(first.as_str()));
    // The commit since and the Working Change.
    assert_eq!(
        marks(&compared),
        [
            mark("wall-001", CompareMarkChange::Changed),
            mark("wall-002", CompareMarkChange::Deleted),
            mark("window-001", CompareMarkChange::Deleted),
        ]
    );
    assert_eq!(from_base(&compared), ["wall-001", "wall-002", "window-001"]);
    // Against the last commit only the Working Change.
    let last = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();
    assert_eq!(marks(&last), [mark("wall-001", CompareMarkChange::Changed)]);
}

#[test]
fn a_view_on_another_branch_compares_its_last_commit_without_the_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, main, _) = with_variante(&user_data, &folder);

    let compared = orchestrator
        .compare_scene(
            "storey-ground",
            &CompareBase::LastCommit,
            Some("variante"),
            None,
        )
        .unwrap();

    // variante against the last commit of main, the current branch; wall-004 of the Working
    // Changes of main is not in it.
    assert_eq!(compared.base_commit_id.as_deref(), Some(main.as_str()));
    assert_eq!(
        changes(&compared),
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-003", ChangeOperation::Deleted),
        ]
    );
    assert_eq!(
        marks(&compared),
        [
            mark("wall-001", CompareMarkChange::Changed),
            mark("wall-003", CompareMarkChange::Deleted),
        ]
    );
    assert_eq!(from_base(&compared), ["wall-001", "wall-003"]);
    // Against main itself the same.
    let against_main = orchestrator
        .compare_scene("storey-ground", &branch("main"), Some("variante"), None)
        .unwrap();
    assert_eq!(against_main, compared);

    // The 3D view on variante (#393) the same, over all Storeys.
    let model = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, Some("variante"))
        .unwrap();
    assert_eq!(model.base_commit_id.as_deref(), Some(main.as_str()));
    assert_eq!(model.marks, compared.marks);
    assert_eq!(model_from_base(&model), ["wall-001", "wall-003"]);
    assert_eq!(
        orchestrator
            .compare_model_scene(&CompareBase::LastCommit, Some("skizze"))
            .unwrap_err()
            .to_string(),
        "Einen Branch „skizze“ gibt es nicht."
    );

    assert_eq!(
        orchestrator
            .compare_scene("storey-x", &CompareBase::LastCommit, Some("variante"), None)
            .unwrap_err()
            .to_string(),
        "Auf dem Branch „variante“ gibt es keinen Storey „storey-x“."
    );
}

/// A new project with the walls wall-001 from (0, 0) to (4, 0), wall-002 from (0, 3) to
/// (4, 3) with the window window-001 and wall-003 from (0, 6) to (4, 6), in its first Model
/// Commit, whose ID it returns.
fn committed_walls(user_data: &UserDataFolder, folder: &ProjectFixture) -> (Orchestrator, String) {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    for (start, end) in [
        ([0.0, 0.0], [4.0, 0.0]),
        ([0.0, 3.0], [4.0, 3.0]),
        ([0.0, 6.0], [4.0, 6.0]),
    ] {
        assert_accepted(&orchestrator.create_wall(&wall_from(start, end)).unwrap());
    }
    assert_accepted(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-002".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            })
            .unwrap(),
    );
    let commit = orchestrator
        .model_commit("Drei Wände", "")
        .unwrap()
        .commit_id;
    (orchestrator, commit)
}

/// [`committed_walls`] on main, then the branch variante with wall-001 3 m high and without
/// wall-003, committed; back on main, wall-004 from (0, 9) to (4, 9) as a Working Change.
/// Returns the IDs of the last commits of main and variante.
fn with_variante(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> (Orchestrator, String, String) {
    let (mut orchestrator, main) = committed_walls(user_data, folder);
    orchestrator.create_branch("variante", None).unwrap();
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
            .delete_objects(&["wall-003".to_string()])
            .unwrap(),
    );
    let variante = orchestrator
        .model_commit("Höher, ohne wall-003", "")
        .unwrap()
        .commit_id;
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 9.0], [4.0, 9.0]))
            .unwrap(),
    );
    (orchestrator, main, variante)
}

fn branch(name: &str) -> CompareBase {
    CompareBase::Branch {
        name: name.to_string(),
    }
}

fn mark(entity_id: &str, change: CompareMarkChange) -> CompareMark {
    CompareMark {
        entity_id: entity_id.to_string(),
        change,
    }
}

fn setting(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn marks(compared: &CompareScene) -> Vec<CompareMark> {
    compared.marks.clone()
}

/// The entries of the Change Summary: ID and operation, in its order.
fn changes(compared: &CompareScene) -> Vec<(&str, ChangeOperation)> {
    compared
        .changes
        .iter()
        .map(|change| (change.entity_id.as_str(), change.operation))
        .collect()
}

/// The IDs of the components drawn from the commit, each once, in their order.
fn from_base(compared: &CompareScene) -> Vec<&str> {
    let mut ids: Vec<&str> = compared
        .base_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}

/// The IDs of the components whose outlines in the floor plan come from the commit, each
/// once, in their order.
fn outlined_from_base(compared: &CompareScene) -> Vec<&str> {
    let mut ids: Vec<&str> = compared
        .base_outlines
        .iter()
        .map(|outline| outline.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}

/// The IDs of the components the 3D view draws from the commit, each once, in their order.
fn model_from_base(model: &CompareModelScene) -> Vec<&str> {
    let mut ids: Vec<&str> = model
        .base_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}
