//! A view on a Model Branch (#385, „View auf Branch, nur lesbar“), at Seam B (ADR 0001): with a
//! temporary project folder, the real Project Kernel and real libgit2. The orchestrator draws
//! the floor plan of a Storey on another branch from the state of its last commit, without a
//! checkout, and gives the values of its components to look at: the project folder, the current
//! branch and the open project stay as they are. Like `merge.rs`, this test program hides the
//! machine's Git configuration and sets the author in each repository.

use std::path::Path;

use application_orchestrator::{
    AllStoreysScene, CadAttributeEdit, CadAttributeKind, CadAttributeList, ObjectParameter,
    Orchestrator, ParameterDefinition, ParameterSetting, ParameterValue, StoreyEntry, StoreyScene,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from, walls_on,
};

#[test]
fn the_view_on_another_branch_shows_its_last_commit_without_a_checkout() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_higher_without_wall_002(&user_data, &folder);
    let files = project_files(folder.path());

    let scene = orchestrator
        .branch_scene("variante", "storey-ground", None)
        .expect("variante has the ground Storey");
    let values = orchestrator
        .branch_object_parameters("variante", &["wall-001".to_string()])
        .expect("variante has wall-001");

    // variante made wall-001 3 m high and deleted wall-002; wall-003 is a Working Change of
    // main, which the commit of variante does not have.
    assert_eq!(walls(&scene), ["wall-001"]);
    assert_eq!(height(&scene, "wall-001"), 3.0);
    assert_eq!(number(&values, "height"), Some(3.0));
    // Nothing was checked out: the folder, the current branch and the open project stay.
    assert_eq!(project_files(folder.path()), files);
    let current: Vec<String> = orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .filter(|branch| branch.current)
        .map(|branch| branch.name)
        .collect();
    assert_eq!(current, ["main"]);
    assert_eq!(
        walls_on(&orchestrator.project_state().unwrap(), "storey-ground"),
        ["wall-001", "wall-002", "wall-003"]
    );
    assert_eq!(
        number(
            &orchestrator
                .object_parameters(&["wall-001".to_string()])
                .unwrap(),
            "height"
        ),
        Some(2.8)
    );
}

#[test]
fn the_view_on_the_current_branch_shows_its_last_commit_without_the_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_higher_without_wall_002(&user_data, &folder);

    let scene = orchestrator
        .branch_scene("main", "storey-ground", None)
        .unwrap();

    assert_eq!(walls(&scene), ["wall-001", "wall-002"]);
}

#[test]
fn overlaid_branches_each_give_the_scene_of_their_own_commit_again_and_again() {
    // A view that overlays several branches (#392) asks for each one's scene with every new
    // state of the project: the kept states of the branches must not mix them up.
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_higher_without_wall_002(&user_data, &folder);
    let files = project_files(folder.path());

    for _ in 0..3 {
        let variante = orchestrator
            .branch_scene("variante", "storey-ground", None)
            .unwrap();
        let main = orchestrator
            .branch_scene("main", "storey-ground", None)
            .unwrap();
        assert_eq!(walls(&variante), ["wall-001"]);
        assert_eq!(height(&variante, "wall-001"), 3.0);
        assert_eq!(walls(&main), ["wall-001", "wall-002"]);
        assert_eq!(height(&main, "wall-001"), 2.8);
    }

    assert_eq!(project_files(folder.path()), files);
}

#[test]
fn a_view_needs_a_branch_with_a_commit_and_a_storey_of_its_state() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    // Before the first Model Commit main points at nothing.
    assert_eq!(
        error(orchestrator.branch_scene("main", "storey-ground", None)),
        "Der Branch „main“ hat noch keinen Commit."
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Eine Wand", "").unwrap();
    assert_eq!(
        error(orchestrator.branch_scene("variante", "storey-ground", None)),
        "Einen Branch „variante“ gibt es nicht."
    );
    assert_eq!(
        error(orchestrator.branch_object_parameters("variante", &["wall-001".to_string()])),
        "Einen Branch „variante“ gibt es nicht."
    );
    assert_eq!(
        error(orchestrator.branch_scene("main", "storey-x", None)),
        "Auf dem Branch „main“ gibt es keinen Storey „storey-x“."
    );
}

#[test]
fn the_3d_view_of_a_branch_shows_its_last_commit_and_a_new_commit_gives_the_new_state() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_higher_without_wall_002(&user_data, &folder);
    let files = project_files(folder.path());

    let before = orchestrator.branch_model_scene("variante").unwrap();

    // variante deleted wall-002; wall-003 is a Working Change of main, not in its last commit.
    assert_eq!(shown(&before), ["wall-001"]);
    assert_eq!(
        shown(&orchestrator.branch_model_scene("main").unwrap()),
        ["wall-001", "wall-002"]
    );
    assert_eq!(project_files(folder.path()), files);

    // A new commit on variante gives its new state at the next call.
    orchestrator.model_commit("Dritte Wand", "").unwrap();
    orchestrator.switch_branch("variante", None).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 9.0], [4.0, 9.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Eine Wand mehr", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();

    // The new wall of variante has a Branch ID (#456).
    assert_eq!(
        shown(&orchestrator.branch_model_scene("variante").unwrap()),
        ["wall-001", "wall~VA-m23ynw"]
    );
    assert_eq!(
        error(orchestrator.branch_model_scene("skizze")),
        "Einen Branch „skizze“ gibt es nicht."
    );
}

#[test]
fn the_comments_of_a_branch_are_those_of_its_last_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_higher_without_wall_002(&user_data, &folder);
    orchestrator.model_commit("Dritte Wand", "").unwrap();
    orchestrator.switch_branch("variante", None).unwrap();
    orchestrator
        .create_comment(&["wall-001".to_string()], "Höhe prüfen")
        .unwrap();
    orchestrator.model_commit("Kommentar", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    // A thread of main that is not committed yet is not one of main.
    orchestrator
        .create_comment(&["wall-002".to_string()], "Nur in der Arbeitskopie")
        .unwrap();

    let on_variante = orchestrator.branch_comment_threads("variante").unwrap();
    let on_main = orchestrator.branch_comment_threads("main").unwrap();

    assert_eq!(on_variante.len(), 1);
    assert_eq!(on_variante[0].object_refs, ["wall-001"]);
    assert_eq!(on_variante[0].entries[0].text, "Höhe prüfen");
    assert!(on_main.is_empty());
    assert_eq!(orchestrator.comment_threads().unwrap().len(), 1);
    assert_eq!(
        error(orchestrator.branch_comment_threads("skizze")),
        "Einen Branch „skizze“ gibt es nicht."
    );
}

#[test]
fn the_parameter_list_and_the_cad_attributes_of_a_branch_name_what_its_last_commit_has() {
    // What the settings dialog of a view on a branch shows (#472): a Surface and a Storey only
    // the branch has, and the name it gave a Layer, not that of the open project.
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_higher_without_wall_002(&user_data, &folder);
    orchestrator.model_commit("Dritte Wand", "").unwrap();
    orchestrator.switch_branch("variante", None).unwrap();
    // A new Surface as the editor sends it: the values it starts with, under another name.
    let mut surface: Vec<ParameterSetting> = orchestrator
        .cad_attributes()
        .unwrap()
        .into_iter()
        .filter(|list| list.kind == CadAttributeKind::Surface)
        .flat_map(|list| list.new_values)
        .filter(|value| value.key != "name")
        .map(|ObjectParameter { key, value, .. }| ParameterSetting { key, value })
        .collect();
    surface.push(named("Parkett Eiche"));
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[
                CadAttributeEdit::Create {
                    kind: CadAttributeKind::Surface,
                    settings: surface,
                },
                CadAttributeEdit::Change {
                    id: "layer-001".to_string(),
                    settings: vec![named("Wände Variante")],
                },
            ])
            .unwrap(),
    );
    let storey = |id: Option<&str>, name: &str, elevation| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 3.0,
    };
    assert_accepted(
        &orchestrator
            .change_storeys(&[
                storey(Some("storey-ground"), "Erdgeschoss", 0.0),
                storey(None, "Dachgeschoss", 3.0),
            ])
            .unwrap(),
    );
    orchestrator.model_commit("Namen", "").unwrap();
    // On the branch itself both queries answer like those of the open project.
    let list = orchestrator.parameter_list("wall").unwrap();
    let attributes = orchestrator.cad_attributes().unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    let files = project_files(folder.path());

    let list_on_variante = orchestrator
        .branch_parameter_list("variante", "wall")
        .unwrap();
    let attributes_on_variante = orchestrator.branch_cad_attributes("variante").unwrap();

    assert_eq!(list_on_variante, list);
    assert_eq!(attributes_on_variante, attributes);
    let list_on_main = orchestrator.parameter_list("wall").unwrap();
    for (key, label) in [
        ("surface", "Parkett Eiche"),
        ("layerRef", "Wände Variante"),
        ("topStorey", "Dachgeschoss"),
    ] {
        assert!(options(&list_on_variante, key).contains(&label), "{key}");
        assert!(!options(&list_on_main, key).contains(&label), "{key}");
    }
    let surfaces = |lists: &[CadAttributeList]| -> Vec<String> {
        lists
            .iter()
            .filter(|list| list.kind == CadAttributeKind::Surface)
            .flat_map(|list| list.entries.iter().map(|entry| entry.name.clone()))
            .collect()
    };
    assert!(surfaces(&attributes_on_variante).contains(&"Parkett Eiche".to_string()));
    assert!(
        !surfaces(&orchestrator.cad_attributes().unwrap()).contains(&"Parkett Eiche".to_string())
    );
    assert_eq!(project_files(folder.path()), files);
}

#[test]
fn the_parameter_list_of_a_branch_needs_the_branch_and_a_tool_with_a_list() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = variante_higher_without_wall_002(&user_data, &folder);

    for refused in [
        error(orchestrator.branch_parameter_list("skizze", "wall")),
        error(orchestrator.branch_cad_attributes("skizze")),
    ] {
        assert_eq!(refused, "Einen Branch „skizze“ gibt es nicht.");
    }
    assert_eq!(
        error(orchestrator.branch_parameter_list("variante", "roof")),
        error(orchestrator.parameter_list("roof"))
    );
}

/// The setting of the name of a CAD Attribute.
fn named(name: &str) -> ParameterSetting {
    ParameterSetting {
        key: "name".to_string(),
        value: Some(ParameterValue::Text(name.to_string())),
    }
}

/// The labels of the options of the parameter `key` in `list`.
fn options<'a>(list: &'a [ParameterDefinition], key: &str) -> Vec<&'a str> {
    list.iter()
        .find(|parameter| parameter.key == key)
        .unwrap_or_else(|| panic!("the list has no {key}"))
        .options
        .iter()
        .map(|option| option.label.as_str())
        .collect()
}

/// A new project with the walls wall-001 from (0, 0) to (4, 0) and wall-002 from (0, 3) to
/// (4, 3), both 2.8 m high, in its first Model Commit on main; the branch variante from there,
/// with wall-001 3 m high and without wall-002, committed; back on main, wall-003 from (0, 6) to
/// (4, 6) as a Working Change.
fn variante_higher_without_wall_002(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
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
    orchestrator
        .model_commit("Höher, ohne wall-002", "")
        .unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
            .unwrap(),
    );
    orchestrator
}

/// The message of `result`, which must be an error.
fn error<T: std::fmt::Debug>(
    result: Result<T, application_orchestrator::OrchestratorError>,
) -> String {
    result.unwrap_err().to_string()
}

/// The files of the project folder with their bytes, without the repository and without
/// `.cache/`, where the states of commits are kept.
fn project_files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with(".cache/"))
        .collect()
}

/// The IDs of the walls the floor plan shows, in its order.
fn walls(scene: &StoreyScene) -> Vec<&str> {
    scene
        .walls
        .iter()
        .map(|wall| wall.entity_id.as_str())
        .collect()
}

fn height(scene: &StoreyScene, entity_id: &str) -> f64 {
    scene
        .walls
        .iter()
        .find(|wall| wall.entity_id == entity_id)
        .unwrap()
        .height
}

/// The number `key` of `values`, if it is one.
fn number(values: &[ObjectParameter], key: &str) -> Option<f64> {
    match values.iter().find(|value| value.key == key)?.value {
        Some(ParameterValue::Number(number)) => Some(number),
        _ => None,
    }
}

/// The IDs of the components the 3D view shows, in its order.
fn shown(scene: &AllStoreysScene) -> Vec<&str> {
    let mut ids: Vec<&str> = scene
        .meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}
