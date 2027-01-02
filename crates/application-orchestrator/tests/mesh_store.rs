//! Mesh Key and Mesh-Store (#618) at Seam B (ADR 0001): every display mesh of every scene
//! names its geometry by a key, the same for the same component and geometry wherever it is
//! drawn, and the store gives the geometry of the keys a view may still have. Like `merge.rs`,
//! this test program hides the machine's Git configuration and sets the author in each
//! repository.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiDecision, AiMode, AiOrder, AiOrderStatus, AiProposed, run_ai_order,
};
use application_orchestrator::{
    AiAccess, CadAttributeEdit, CadAttributeKind, ChangeOperation, CompareBase, MergeAnswer,
    MergeSceneSide, MeshStore, NewSlab, NewWall, Orchestrator, OutlinePoint, ParameterSetting,
    ParameterValue, ProjectState, SceneMesh, WallConnections, WallEnd, WallEndRef,
};
use geometry::{DisplayMesh, GeometryEngine, GeometryError, Solid};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, WholeState, assert_accepted, geometry_of,
    hide_machine_git_configuration, orchestrator_with, pen_set, set_test_author, wall_from,
};

/// The supplied Umbau-Filters „Alle“, „Neu und Bestand“ and „Abbruch und Bestand“.
const ALL: &str = "renovation-filter-001";
const NEW_AND_EXISTING: &str = "renovation-filter-002";
const DEMOLITION_AND_EXISTING: &str = "renovation-filter-003";

/// The Mesh Key of every mesh of the 3D view of `state`, by component and layer. The floor
/// plans name the same ones.
fn keys(state: &ProjectState) -> BTreeMap<(String, u32), String> {
    let model = keys_of(&state.all_storeys_scene.meshes);
    let plans = keys_of(state.scenes.iter().flat_map(|scene| &scene.meshes));
    assert_eq!(plans, model, "the Storeys have the keys of the 3D view");
    model
}

fn keys_of<'m>(meshes: impl IntoIterator<Item = &'m SceneMesh>) -> BTreeMap<(String, u32), String> {
    meshes
        .into_iter()
        .map(|mesh| {
            let layer = (mesh.entity_id.clone(), mesh.layer_index);
            (layer, mesh.mesh_key.clone())
        })
        .collect()
}

/// The components with another key in `after` than in `before`, or in only one of them.
fn changed(
    before: &BTreeMap<(String, u32), String>,
    after: &BTreeMap<(String, u32), String>,
) -> BTreeSet<String> {
    before
        .keys()
        .chain(after.keys())
        .filter(|layer| before.get(layer) != after.get(layer))
        .map(|(entity_id, _)| entity_id.clone())
        .collect()
}

fn ids(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// `store` has the geometry of each of `meshes` under its key: triangles whose vertices have a
/// normal each, all of them in the groups of the faces, and the model edges.
#[track_caller]
fn assert_found<'m>(store: &MeshStore, meshes: impl IntoIterator<Item = &'m SceneMesh>) {
    let meshes: Vec<&SceneMesh> = meshes.into_iter().collect();
    assert!(!meshes.is_empty(), "there is something to look for");
    for mesh in meshes {
        let found = store.meshes(std::slice::from_ref(&mesh.mesh_key));
        assert_eq!(found.missing, [""; 0], "of {}", mesh.entity_id);
        let [(key, geometry)] = &found.meshes[..] else {
            panic!("one key gives one mesh: {found:?}");
        };
        assert_eq!(key, &mesh.mesh_key);
        assert!(!geometry.positions.is_empty() && geometry.positions.len() % 9 == 0);
        assert_eq!(geometry.normals.len(), geometry.positions.len());
        let in_groups: u32 = geometry.groups.iter().map(|group| group.count).sum();
        assert!(in_groups > 0 && in_groups as usize == geometry.indices.len());
        assert!(!geometry.edges.is_empty() && geometry.edges.len() % 6 == 0);
    }
}

/// A new project open in an orchestrator, its folder with an author for commits.
fn new_project(user_data: &UserDataFolder) -> (Orchestrator, ProjectFixture) {
    hide_machine_git_configuration();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    (orchestrator, folder)
}

/// Creates a wall from `start` to `end` and gives the state after it.
fn wall(orchestrator: &mut Orchestrator, start: [f64; 2], end: [f64; 2]) -> ProjectState {
    let created = orchestrator.create_wall(&wall_from(start, end)).unwrap();
    assert_accepted(&created);
    created.state
}

/// Gives the wall `wall_id` the height `height` and gives the state after it.
fn heighten(orchestrator: &mut Orchestrator, wall_id: &str, height: f64) -> ProjectState {
    let changed = orchestrator
        .change_object_parameters(
            &[wall_id.to_string()],
            &[ParameterSetting::number("height", height)],
        )
        .unwrap();
    assert_accepted(&changed);
    changed.state
}

/// Creates a slab of concrete, 5 × 4 m from (`x`, -0.5), its top 0.1 m above the Storey, so the
/// walls on it stand in it (#316).
fn slab(orchestrator: &mut Orchestrator, x: f64) {
    let outline = [[x, -0.5], [x + 5.0, -0.5], [x + 5.0, 3.5], [x, 3.5]]
        .map(|point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .to_vec();
    let created = orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline,
            parameters: vec![
                ParameterSetting::number("thickness", 0.25),
                setting(
                    "materialRef",
                    ParameterValue::Text("material-001".to_string()),
                ),
                ParameterSetting::number("baseOffset", 0.1),
            ],
        })
        .unwrap();
    assert_accepted(&created);
}

/// Creates the visible Layer „Möbel“ and gives its ID.
fn new_layer(orchestrator: &mut Orchestrator) -> String {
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
    created
        .entries
        .iter()
        .find(|entry| {
            entry.record_path.starts_with("cad/") && entry.operation == ChangeOperation::Created
        })
        .map(|entry| entry.entity_id.clone())
        .expect("a new Layer")
}

fn setting(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

#[test]
fn moving_a_wall_at_an_l_corner_changes_the_keys_of_it_its_partner_and_their_slab_only() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    // wall-001 and wall-002 meet at (4, 0) and stand in slab-001; wall-003 stands in slab-002,
    // wall-004 in none.
    slab(&mut orchestrator, -0.5);
    slab(&mut orchestrator, 19.5);
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let corner = orchestrator
        .create_wall(&NewWall {
            connections: WallConnections {
                start: vec![WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                }],
                ..WallConnections::default()
            },
            ..wall_from([4.0, 0.0], [4.0, 3.0])
        })
        .unwrap();
    assert_accepted(&corner);
    wall(&mut orchestrator, [20.0, 1.0], [24.0, 1.0]);
    let before = keys(&wall(&mut orchestrator, [40.0, 0.0], [44.0, 0.0]));

    let moved = orchestrator
        .move_objects(&["wall-002".to_string()], [-0.5, 0.0])
        .unwrap();

    assert_accepted(&moved);
    assert_eq!(
        changed(&before, &keys(&moved.state)),
        ids(&["wall-001", "wall-002", "slab-001"])
    );
    let undone = orchestrator.undo().unwrap();
    assert_eq!(keys(&undone.state), before, "Rückgängig brings them back");
}

/// How many bytes of the answer to a change a wall may take at most, everything about it
/// together: its data for the tools, its two references to its mesh and its floor plan. It was
/// 1,374 when the numbers of the meshes left the state (#623), before `planKeys` (#624) came in,
/// 1,649 with the key of the form of the plan (#662), and is 1,822 with the wall among the `parts`
/// of its floor plan and of 3D and the height of its floor (#667).
const BYTES_PER_WALL: usize = 1_870;

/// How long the answer to moving `wall-001` is as JSON in a project with `count` walls beside
/// each other.
fn answer_to_a_move(count: u32) -> usize {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    for index in 0..count {
        let y = f64::from(index);
        wall(&mut orchestrator, [0.0, y], [4.0, y]);
    }

    let moved = orchestrator
        .move_objects(&["wall-001".to_string()], [-0.5, 0.0])
        .unwrap();

    assert_accepted(&moved);
    assert_eq!(keys(&moved.state).len(), count as usize);
    let answer = serde_json::to_string(&moved).unwrap();
    for numbers in ["positions", "normals", "indices", "groups", "edges"] {
        assert!(
            !answer.contains(&format!("\"{numbers}\":")),
            "the answer names the meshes, it does not hold their {numbers}"
        );
    }
    answer.len()
}

#[test]
fn the_answer_to_moving_a_wall_holds_no_numbers_of_a_mesh_and_grows_little_with_each_wall() {
    let [few, many] = [10, 30].map(answer_to_a_move);

    let per_wall = (many - few) / 20;
    assert!(
        per_wall <= BYTES_PER_WALL,
        "{per_wall} bytes for each wall, {BYTES_PER_WALL} at most"
    );
}

#[test]
fn a_mesh_key_is_128_bits_as_hex_and_no_two_components_or_layers_share_one() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // Two walls that differ in nothing but their ID: one on the other.
    wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]);
    let state = wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]);

    let keys = keys(&state);

    assert!(
        keys.keys()
            .any(|(id, layer)| id == "wall-assembly-001" && *layer == 2),
        "a wall with several layers is there: {keys:?}"
    );
    let different: BTreeSet<&String> = keys.values().collect();
    assert_eq!(different.len(), keys.len());
    for key in different {
        assert_eq!(key.len(), 32, "{key}");
        assert!(
            key.bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
            "{key}"
        );
    }
}

#[test]
fn a_locked_layer_wireframe_and_ai_access_leave_the_keys_as_they_are() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    slab(&mut orchestrator, -0.5);
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let layer = new_layer(&mut orchestrator);
    let on_layer = orchestrator
        .change_object_parameters(
            &["wall-001".to_string()],
            &[setting("layerRef", ParameterValue::Text(layer.clone()))],
        )
        .unwrap();
    assert_accepted(&on_layer);
    let before = keys(&on_layer.state);
    let mesh = |state: &ProjectState| -> SceneMesh {
        let meshes = &state.all_storeys_scene.meshes;
        let mesh = meshes.iter().find(|mesh| mesh.entity_id == "wall-001");
        mesh.cloned().expect("wall-001 is shown")
    };

    let locked = orchestrator
        .change_ai_access(&["wall-001".to_string()], AiAccess::Locked)
        .unwrap();
    assert_accepted(&locked);
    assert_eq!(mesh(&locked.state).ai_access, AiAccess::Locked);
    assert_eq!(keys(&locked.state), before, "AI Access");

    let marked = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: layer,
            settings: vec![
                setting("locked", ParameterValue::Switch(true)),
                setting("wireframe", ParameterValue::Switch(true)),
            ],
        }])
        .unwrap();
    assert_accepted(&marked);
    let shown = mesh(&marked.state);
    assert!(shown.locked && shown.wireframe);
    assert_eq!(keys(&marked.state), before, "lock and wireframe");
}

/// [`FakeEngine`] after a change to how it triangulates.
struct LaterEngine(FakeEngine);

impl GeometryEngine for LaterEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        self.0.tessellate(solid, entity_id)
    }

    fn geometry_version(&self) -> u32 {
        self.0.geometry_version() + 1
    }
}

#[test]
fn an_engine_with_another_geometry_version_gives_every_mesh_another_key() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let open =
        |mut orchestrator: Orchestrator| keys(&orchestrator.open_project(project.path()).unwrap());

    let before = open(orchestrator_with(FakeEngine::new(), &user_data));
    let again = open(orchestrator_with(FakeEngine::new(), &user_data));
    let later = open(orchestrator_with(
        LaterEngine(FakeEngine::new()),
        &user_data,
    ));

    assert_eq!(again, before, "another session gives the same keys");
    assert_eq!(
        changed(&before, &later),
        ids(&["wall-001", "wall-002", "wall-003"])
    );
}

#[test]
fn the_store_gives_every_mesh_of_the_last_two_states_and_names_an_unknown_key_as_missing() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let store = orchestrator.mesh_store();
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let first = wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]);
    let second = heighten(&mut orchestrator, "wall-001", 3.0);

    assert_found(&store, &second.all_storeys_scene.meshes);
    assert_found(&store, &first.all_storeys_scene.meshes);

    // Asking again, another Pen Set and a change that is blocked give no further geometry, so
    // the state before stays.
    orchestrator.project_state().unwrap();
    orchestrator
        .show_view("view-001", &[pen_set("pen-set-003")])
        .unwrap();
    orchestrator
        .change_object_parameters(
            &["wall-001".to_string()],
            &[ParameterSetting::number("height", -1.0)],
        )
        .unwrap();
    assert_found(&store, &first.all_storeys_scene.meshes);

    let third = heighten(&mut orchestrator, "wall-001", 3.2);
    assert_found(&store, &third.all_storeys_scene.meshes);
    assert_found(&store, &second.all_storeys_scene.meshes);

    // wall-001 as it was in the first state is gone, wall-002 still the same.
    let [gone, still] =
        ["wall-001", "wall-002"].map(|id| keys(&first)[&(id.to_string(), 0)].clone());
    let unknown = "0".repeat(32);
    let found = store.meshes(&[
        unknown.clone(),
        still.clone(),
        gone.clone(),
        still.clone(),
        unknown.clone(),
    ]);
    assert_eq!(found.missing, [unknown, gone]);
    let given: Vec<&String> = found.meshes.iter().map(|(key, _)| key).collect();
    assert_eq!(given, [&still], "each key is answered once");

    orchestrator.close_project();
    assert_eq!(store.meshes(std::slice::from_ref(&still)).missing, [still]);
}

#[test]
fn a_mesh_that_stays_is_the_same_geometry_in_memory_after_a_change_and_in_a_state_drawn_beside() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let store = orchestrator.mesh_store();
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let before = wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]);
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    let wall_002 = |meshes: &[SceneMesh]| {
        let mesh = meshes.iter().find(|mesh| mesh.entity_id == "wall-002");
        geometry_of(&store, mesh.expect("wall-002 is shown"))
    };
    let first = wall_002(&before.all_storeys_scene.meshes);

    orchestrator.create_branch("variante", None).unwrap();
    let after = heighten(&mut orchestrator, "wall-001", 3.0);
    let main = orchestrator.branch_model_scene("main").unwrap();

    for meshes in [&after.all_storeys_scene.meshes, &main.meshes] {
        assert!(
            Arc::ptr_eq(&first, &wall_002(meshes)),
            "shared with the mesh caches, not copied"
        );
    }
}

#[test]
fn project_comparison_and_branch_give_the_same_key_and_there_and_back_the_same_keys() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let store = orchestrator.mesh_store();
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let committed = keys(&wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    let higher = keys(&heighten(&mut orchestrator, "wall-001", 3.0));
    assert_eq!(changed(&committed, &higher), ids(&["wall-001"]));

    // The old state of wall-001 comes from the commit, under the key the project had for it.
    let model = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();
    let plan = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();
    let old = ("wall-001".to_string(), 0);
    let expected = BTreeMap::from([(old.clone(), committed[&old].clone())]);
    assert_eq!(keys_of(&model.base_meshes), expected);
    assert_eq!(keys_of(&plan.base_meshes), expected);

    orchestrator.model_commit("Höher", "").unwrap();
    let back = orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(keys(&back), committed);
    let branch_model = orchestrator.branch_model_scene("variante").unwrap();
    let branch_plan = orchestrator
        .branch_scene("variante", "storey-ground", None)
        .unwrap();
    assert_eq!(keys_of(&branch_model.meshes), higher);
    assert_eq!(keys_of(&branch_plan.meshes), higher);
    let there = orchestrator.switch_branch("variante", None).unwrap();
    assert_eq!(keys(&there), higher);

    // However often the open project changes, the views on other states keep their meshes, and
    // however many of those are drawn, the open project keeps its own.
    let mut last = Vec::new();
    for height in [3.1, 3.2, 3.3] {
        last.push(heighten(&mut orchestrator, "wall-002", height));
        orchestrator
            .compare_model_scene(&CompareBase::LastCommit, Some("main"))
            .unwrap();
        orchestrator.branch_model_scene("main").unwrap();
    }
    assert_found(&store, &model.base_meshes);
    assert_found(&store, &plan.base_meshes);
    assert_found(&store, &branch_model.meshes);
    assert_found(&store, &branch_plan.meshes);
    assert_found(&store, &last[1].all_storeys_scene.meshes);
    assert_found(&store, &last[2].all_storeys_scene.meshes);
}

#[test]
fn a_commit_drawn_for_views_that_hide_different_parts_keeps_the_meshes_of_all_of_them() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let store = orchestrator.mesh_store();
    let layer = new_layer(&mut orchestrator);
    for (id, y, status) in [
        ("wall-001", 0.0, "existing"),
        ("wall-002", 3.0, "demolish"),
        ("wall-003", 6.0, "new"),
    ] {
        wall(&mut orchestrator, [0.0, y], [4.0, y]);
        let mut settings = vec![setting(
            "renovationStatus",
            ParameterValue::Text(status.to_string()),
        )];
        if id == "wall-002" {
            settings.push(setting("layerRef", ParameterValue::Text(layer.clone())));
        }
        let changed = orchestrator
            .change_object_parameters(&[id.to_string()], &settings)
            .unwrap();
        assert_accepted(&changed);
    }
    orchestrator.model_commit("Umbau", "").unwrap();

    let views = [NEW_AND_EXISTING, DEMOLITION_AND_EXISTING].map(|filter| {
        orchestrator.show_in_model(filter).unwrap();
        orchestrator.branch_model_scene("main").unwrap()
    });
    // The Layer of wall-002 hidden and the walls deleted: the commit is drawn once more for the
    // Compare Mode, with wall-001 alone, and the open project shows none of them any more.
    let hidden = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: layer,
            settings: vec![setting("visible", ParameterValue::Switch(false))],
        }])
        .unwrap();
    assert_accepted(&hidden);
    let all = ["wall-001", "wall-002", "wall-003"].map(str::to_string);
    assert_accepted(&orchestrator.delete_objects(&all).unwrap());
    let compared = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();
    orchestrator.show_in_model(ALL).unwrap();
    wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]);
    wall(&mut orchestrator, [0.0, 12.0], [4.0, 12.0]);

    let shown = |meshes: &[SceneMesh]| -> BTreeSet<String> {
        meshes.iter().map(|mesh| mesh.entity_id.clone()).collect()
    };
    assert_eq!(shown(&views[0].meshes), ids(&["wall-001", "wall-003"]));
    assert_eq!(shown(&views[1].meshes), ids(&["wall-001", "wall-002"]));
    assert_eq!(shown(&compared.base_meshes), ids(&["wall-001"]));
    assert_found(&store, &views[0].meshes);
    assert_found(&store, &views[1].meshes);
    assert_found(&store, &compared.base_meshes);
}

#[test]
fn the_store_has_every_mesh_of_every_side_of_a_merge() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let store = orchestrator.mesh_store();
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let common = keys(&wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    orchestrator.model_commit("Ohne wall-002", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    let target = keys(&heighten(&mut orchestrator, "wall-001", 3.0));
    orchestrator.model_commit("Höher", "").unwrap();
    orchestrator.merge_start("variante").unwrap();

    let plans = orchestrator.merge_scene("storey-ground").unwrap();
    let [of_target, of_incoming] = [MergeSceneSide::Target, MergeSceneSide::Incoming]
        .map(|side| orchestrator.merge_model_scene(side).unwrap().unwrap());

    assert_eq!(keys_of(&plans.target.scene.meshes), target);
    assert_eq!(keys_of(&of_target.scene.meshes), target);
    // What the incoming branch deleted is drawn from the common state, under its key there.
    let deleted = ("wall-002".to_string(), 0);
    let expected = BTreeMap::from([(deleted.clone(), common[&deleted].clone())]);
    assert_eq!(keys_of(&plans.incoming.deleted_meshes), expected);
    assert_eq!(keys_of(&of_incoming.deleted_meshes), expected);

    // An answer draws the target anew, without what it changed. What a view shows until then, in
    // the floor plan and in 3D, it can still fetch (#622).
    orchestrator
        .merge_answer("chg:wall-001", MergeAnswer::Revert)
        .unwrap();
    let answered = orchestrator.merge_scene("storey-ground").unwrap();
    assert_eq!(
        changed(&target, &keys_of(&answered.target.scene.meshes)),
        ids(&["wall-001"])
    );
    for side in [MergeSceneSide::Target, MergeSceneSide::Incoming] {
        orchestrator.merge_model_scene(side).unwrap();
    }
    assert_found(&store, &answered.target.scene.meshes);
    assert_found(&store, &plans.target.scene.meshes);
    assert_found(&store, &plans.incoming.scene.meshes);
    assert_found(&store, &plans.incoming.deleted_meshes);
    assert_found(&store, &of_target.scene.meshes);
    assert_found(&store, &of_incoming.scene.meshes);
    assert_found(&store, &of_incoming.deleted_meshes);
}

#[test]
fn the_preview_of_the_ai_has_the_keys_of_the_project_and_its_meshes_are_in_the_store() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let store = orchestrator.mesh_store();
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let before = keys(&wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    let script = r#"[
        { "toolCalls": [
            { "name": "propose_change", "arguments": { "change": {
                "type": "changeObjectParameters", "entityIds": ["wall-001"],
                "settings": [ { "key": "height", "value": 3.0 } ] } } },
            { "name": "propose_change", "arguments": { "change": {
                "type": "deleteObjects", "entityIds": ["wall-002"] } } }
        ] },
        { "text": "Vorschlag fertig." }
    ]"#;
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(ScriptedProvider::from_json(script).unwrap()),
    );
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Höher, ohne wall-002".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let mut orchestrator = orchestrator.into_inner().unwrap();

    let preview = orchestrator.ai_open_set().expect("the set is open").preview;

    let meshes = &preview.all_storeys_scene.meshes;
    let marks: BTreeMap<&str, _> = meshes
        .iter()
        .map(|mesh| (mesh.entity_id.as_str(), mesh.proposed))
        .collect();
    assert_eq!(
        marks,
        BTreeMap::from([
            ("wall-001", Some(AiProposed::Updated)),
            ("wall-002", Some(AiProposed::Deleted)),
        ])
    );
    let proposed = keys_of(meshes);
    assert_eq!(
        keys_of(preview.scenes.iter().flat_map(|scene| &scene.meshes)),
        proposed
    );
    assert_eq!(
        changed(&before, &proposed),
        ids(&["wall-001"]),
        "`proposed` leaves the key of wall-002 as it is"
    );
    assert_found(&store, meshes);

    // Accepted, the wall has the key its preview had: no view asks for it again.
    let accepted = orchestrator
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    assert_accepted(&accepted);
    assert_eq!(keys(&accepted.state), proposed);

    // However often the project changes before a view fetches them, the preview keeps its meshes
    // (#622).
    for height in [3.1, 3.2, 3.3] {
        heighten(&mut orchestrator, "wall-001", height);
    }
    assert_found(&store, meshes);
}
