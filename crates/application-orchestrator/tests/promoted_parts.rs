//! Promoted details (`part`, ADR 0022) in the scene (#646) at Seam B (ADR 0001): the geometry
//! of a window stays as it is, and `parts` says which of its face groups belong to
//! which `part`, with what holds for it now. The Compare Mode, a merge and the preview of an AI
//! Change Set mark the `part` for itself and draw it from the base with its window.

use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiMode, AiOpenSet, AiOrder, AiOrderStatus, AiProposed, run_ai_order,
};
use application_orchestrator::{
    AiAccess, AllStoreysScene, CompareBase, CompareMark, CompareMarkChange, MergeMarkChange,
    MergeSceneSide, MeshGeometry, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting,
    ParameterValue, ProjectState, SceneMesh, SceneMeshPart, ScenePlanKey, StoreyScene, WallSide,
};
use project_kernel::{ChangeStatus, PartPromotion, ProjectChange, apply_change};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, geometry_of,
    hide_machine_git_configuration, orchestrator_with, set_test_author, wall_from,
};

/// A new project with `wall-001`, 4 m long, and in its middle `window-001` with a sill outside.
fn project(user_data: &UserDataFolder) -> (Orchestrator, ProjectFixture) {
    hide_machine_git_configuration();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-001".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting {
                    key: "sillExterior".to_string(),
                    value: Some(ParameterValue::Switch(true)),
                }],
            })
            .unwrap(),
    );
    (orchestrator, folder)
}

/// „Detail fördern“ of the detail `part` of `window-001` in `folder`; it opens again.
fn promote(orchestrator: &mut Orchestrator, folder: &Path, part: &str) -> ProjectState {
    change(
        orchestrator,
        folder,
        &ProjectChange::PromotePart(PartPromotion {
            entity_id: "window-001".to_string(),
            part: part.to_string(),
        }),
    )
}

/// `change` in the files of `folder`, which opens again.
fn change(orchestrator: &mut Orchestrator, folder: &Path, change: &ProjectChange) -> ProjectState {
    let outcome = apply_change(folder, change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    orchestrator.open_project(folder).unwrap()
}

/// Locks the component `id`, a record at `path` of `folder`, for the AI.
fn lock_for_ai(folder: &ProjectFixture, path: &str) {
    let text = std::fs::read_to_string(folder.path().join(path)).unwrap();
    let mut record: serde_json::Value = serde_json::from_str(&text).unwrap();
    record["aiAccess"] = "locked".into();
    folder.write(path, serde_json::to_string_pretty(&record).unwrap() + "\n");
}

/// The one mesh of `window-001` among `meshes`.
fn window(meshes: &[SceneMesh]) -> &SceneMesh {
    let mut found = meshes.iter().filter(|mesh| mesh.entity_id == "window-001");
    let mesh = found.next().expect("the window has a mesh");
    assert!(found.next().is_none(), "one mesh of the window");
    mesh
}

fn part(id: &str, groups: &[&str], ai_access: AiAccess) -> SceneMeshPart {
    SceneMeshPart {
        entity_id: id.to_string(),
        groups: groups.iter().map(ToString::to_string).collect(),
        ai_access,
        proposed: None,
    }
}

/// The `parts` of `mesh`, each with what is proposed for it.
fn proposed_parts(mesh: &SceneMesh) -> Vec<(&str, Option<AiProposed>)> {
    mesh.parts
        .iter()
        .flatten()
        .map(|part| (part.entity_id.as_str(), part.proposed))
        .collect()
}

/// The scenes of `state` without `parts`, with the geometry their meshes name in place of the
/// name: the record of a detail is in the cache key of its window and wall (ADR 0022), so
/// promoting it gives them other Mesh Keys.
fn without_parts(
    orchestrator: &Orchestrator,
    mut state: ProjectState,
) -> (Vec<StoreyScene>, AllStoreysScene, Vec<Arc<MeshGeometry>>) {
    let store = orchestrator.mesh_store();
    let mut geometry = Vec::new();
    for mesh in state
        .scenes
        .iter_mut()
        .flat_map(|scene| &mut scene.meshes)
        .chain(&mut state.all_storeys_scene.meshes)
    {
        geometry.push(geometry_of(&store, mesh));
        mesh.mesh_key.clear();
        mesh.parts = None;
    }
    (state.scenes, state.all_storeys_scene, geometry)
}

#[test]
fn the_groups_of_a_promoted_detail_carry_its_id_and_the_geometry_stays_as_it_is() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, folder) = project(&user_data);
    let before = orchestrator.open_project(folder.path()).unwrap();
    let plain = window(&before.all_storeys_scene.meshes).clone();
    assert_eq!(plain.parts, None);
    let json = serde_json::to_value(&plain).unwrap();
    assert!(json.get("parts").is_none(), "left out without a part");

    let before = without_parts(&orchestrator, before);

    promote(&mut orchestrator, folder.path(), "frame");
    let state = promote(&mut orchestrator, folder.path(), "sill-exterior");

    let mesh = window(&state.all_storeys_scene.meshes);
    assert_eq!(
        mesh.parts,
        Some(vec![
            part("part-001", &["frame"], AiAccess::Free),
            part("part-002", &["sill-exterior"], AiAccess::Free),
        ])
    );
    assert_eq!(window(&state.scenes[0].meshes).parts, mesh.parts);
    // The same geometry, and nothing else of the scene is another.
    assert_eq!(without_parts(&orchestrator, state), before);
}

#[test]
fn a_detail_the_window_does_not_draw_is_in_no_mesh() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, folder) = project(&user_data);
    promote(&mut orchestrator, folder.path(), "sill-exterior");
    // An interior sill that is not there cannot be promoted, one of a depth of nothing draws
    // no faces: the glazing of a window that became empty since.
    let path = "objects/wall-001/window-001.json";
    let text = std::fs::read_to_string(folder.path().join(path)).unwrap();
    let mut record: serde_json::Value = serde_json::from_str(&text).unwrap();
    record["parameters"]["windowKind"] = "empty".into();
    folder.write(path, serde_json::to_string_pretty(&record).unwrap() + "\n");

    let state = orchestrator.open_project(folder.path()).unwrap();

    let mesh = window(&state.all_storeys_scene.meshes);
    assert_eq!(
        mesh.parts,
        Some(vec![part("part-001", &["sill-exterior"], AiAccess::Free)])
    );
}

#[test]
fn the_ai_lock_of_the_window_holds_for_its_part_and_that_of_the_part_for_it_alone() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, folder) = project(&user_data);
    promote(&mut orchestrator, folder.path(), "frame");

    lock_for_ai(&folder, "objects/wall-001/part-001.json");
    let state = orchestrator.open_project(folder.path()).unwrap();
    let mesh = window(&state.all_storeys_scene.meshes);
    assert_eq!(mesh.ai_access, AiAccess::Free);
    assert_eq!(
        mesh.parts,
        Some(vec![part("part-001", &["frame"], AiAccess::Locked)])
    );

    promote(&mut orchestrator, folder.path(), "glazing");
    lock_for_ai(&folder, "objects/wall-001/window-001.json");
    let state = orchestrator.open_project(folder.path()).unwrap();
    let mesh = window(&state.all_storeys_scene.meshes);
    assert_eq!(mesh.ai_access, AiAccess::Locked);
    assert_eq!(
        mesh.parts,
        Some(vec![
            part("part-001", &["frame"], AiAccess::Locked),
            part("part-002", &["glass"], AiAccess::Locked),
        ])
    );
}

/// `part-001`, the frame of `window-001`, 0.02 m wider than before.
fn wider_frame(orchestrator: &mut Orchestrator) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["part-001".to_string()],
                &[ParameterSetting::number("frame.width", 0.09)],
            )
            .unwrap(),
    );
}

#[test]
fn the_floor_plan_of_a_window_with_a_part_gets_new_plan_keys_whenever_it_is_drawn_otherwise() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, folder) = project(&user_data);
    let keys = |state: ProjectState| state.scenes[0].plan_keys.clone().unwrap();
    let keys_of_all = |folder: &Path| {
        let user_data = UserDataFolder::new();
        let mut anew = orchestrator_with(FakeEngine::new(), &user_data);
        keys(anew.open_project(folder).unwrap())
    };
    let plain = keys(orchestrator.open_project(folder.path()).unwrap());
    let promoted = keys(promote(&mut orchestrator, folder.path(), "frame"));
    assert_eq!(promoted, plain, "the same floor plan");

    // The part of the window, then the wall two levels above the part.
    let mut before = promoted;
    for (id, key, value) in [
        ("part-001", "frame.width", 0.09),
        ("wall-001", "thickness", 0.5),
    ] {
        let result = orchestrator
            .change_object_parameters(&[id.to_string()], &[ParameterSetting::number(key, value)])
            .unwrap();
        assert_accepted(&result);
        let after = keys(result.state);
        let of_window = |keys: &[ScenePlanKey]| {
            let mut keys = keys.iter();
            keys.find(|key| key.entity_id == "window-001").cloned()
        };
        assert_ne!(of_window(&after), of_window(&before), "{key} of {id}");
        assert_eq!(after, keys_of_all(folder.path()), "{key} of {id}");
        before = after;
    }
}

#[test]
fn the_compare_mode_marks_a_changed_part_alone_and_draws_its_window_from_the_commit() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, folder) = project(&user_data);
    promote(&mut orchestrator, folder.path(), "frame");
    orchestrator.model_commit("Fenster", "").unwrap();
    wider_frame(&mut orchestrator);

    let plan = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();
    let model = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();

    let marks = [CompareMark {
        entity_id: "part-001".to_string(),
        change: CompareMarkChange::Changed,
    }];
    assert_eq!(plan.marks, marks);
    assert_eq!(model.marks, marks);
    for meshes in [&plan.base_meshes, &model.base_meshes] {
        assert_eq!(meshes.len(), 1);
        assert_eq!(
            window(meshes).parts,
            Some(vec![part("part-001", &["frame"], AiAccess::Free)])
        );
    }
    assert!(!plan.base_outlines.is_empty());
    assert!(
        plan.base_outlines
            .iter()
            .all(|outline| outline.entity_id == "window-001")
    );
}

#[test]
fn a_merge_marks_a_part_the_incoming_branch_changed_or_deleted() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, folder) = project(&user_data);
    promote(&mut orchestrator, folder.path(), "frame");
    promote(&mut orchestrator, folder.path(), "glazing");
    orchestrator.model_commit("Fenster", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    wider_frame(&mut orchestrator);
    change(
        &mut orchestrator,
        folder.path(),
        &ProjectChange::DemotePart("part-002".to_string()),
    );
    orchestrator.model_commit("Rahmen breiter", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Zweite Wand", "").unwrap();
    orchestrator.merge_start("variante").unwrap();

    let plan = orchestrator.merge_scene("storey-ground").unwrap().incoming;
    let model = orchestrator
        .merge_model_scene(MergeSceneSide::Incoming)
        .unwrap()
        .unwrap();

    for marks in [&plan.marks, &model.marks] {
        let of_parts: Vec<_> = marks
            .iter()
            .filter(|mark| mark.entity_id.starts_with("part-"))
            .map(|mark| (mark.entity_id.as_str(), mark.change))
            .collect();
        assert_eq!(
            of_parts,
            [
                ("part-001", MergeMarkChange::Updated),
                ("part-002", MergeMarkChange::Deleted),
            ]
        );
    }
    // The window is still there; the glazing it had for itself is drawn from the common state.
    for (meshes, deleted) in [
        (&plan.scene.meshes, &plan.deleted_meshes),
        (&model.scene.meshes, &model.deleted_meshes),
    ] {
        assert_eq!(proposed_parts(window(meshes)), [("part-001", None)]);
        assert_eq!(
            proposed_parts(window(deleted)),
            [("part-001", None), ("part-002", None)]
        );
    }
}

/// The preview of the AI Change Set after an order in which the AI proposes `call`.
fn preview(call: &str) -> AiOpenSet {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, folder) = project(&user_data);
    promote(&mut orchestrator, folder.path(), "frame");
    promote(&mut orchestrator, folder.path(), "glazing");
    let script = format!(
        r#"[ {{ "toolCalls": [{{ "name": "propose_change", "arguments": {{ "change": {call} }} }}] }},
             {{ "text": "Vorschlag fertig." }} ]"#
    );
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(ScriptedProvider::from_json(&script).unwrap()),
    );
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Ändere das Fenster".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let set = orchestrator.lock().unwrap().ai_open_set();
    set.expect("the proposal is open")
}

#[test]
fn the_preview_of_the_ai_marks_the_part_it_changes_not_its_neighbour() {
    let set = preview(
        r#"{ "type": "changeObjectParameters", "entityIds": ["part-001"],
             "settings": [ { "key": "frame.width", "value": 0.09 } ] }"#,
    );

    for meshes in [
        &set.preview.all_storeys_scene.meshes,
        &set.preview.scenes[0].meshes,
    ] {
        let mesh = window(meshes);
        // What sits in a component changes it (Story 32).
        assert_eq!(mesh.proposed, Some(AiProposed::Updated));
        assert_eq!(
            proposed_parts(mesh),
            [("part-001", Some(AiProposed::Updated)), ("part-002", None)]
        );
    }
}

#[test]
fn the_preview_of_the_ai_marks_the_parts_of_a_window_it_deletes_deleted() {
    let set = preview(r#"{ "type": "deleteObjects", "entityIds": ["window-001"] }"#);

    let mesh = window(&set.preview.all_storeys_scene.meshes);
    assert_eq!(mesh.proposed, Some(AiProposed::Deleted));
    assert_eq!(
        proposed_parts(mesh),
        [
            ("part-001", Some(AiProposed::Deleted)),
            ("part-002", Some(AiProposed::Deleted)),
        ]
    );
}
