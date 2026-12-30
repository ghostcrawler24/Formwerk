//! Plan-Geometrie-Schlüssel and the triangles of the floor plan (#662, ADR 0024) at Seam B
//! (ADR 0001): every scene names the form of each of its components by a key that knows nothing
//! of pens, colours and filters, the Mesh-Store gives the triangles of its cut areas and
//! outlines under it, and they are cut only for a form nobody has yet. Like `merge.rs`, this
//! test program hides the machine's Git configuration and sets the author in each repository.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, CompareBase, MergeAnswer, MeshStore, NewSlab,
    NewSlabCutout, Orchestrator, OrchestratorError, OutlinePoint, ParameterSetting, ParameterValue,
    PlanGeometry, PlanPolygon, ProjectState, SceneOutline, ScenePlanKey, StoreyScene,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination,
    hide_machine_git_configuration, orchestrator_with, pen_set, set_test_author, wall_from,
};

const GROUND: &str = "storey-ground";
/// The View of that Storey, which says what its floor plan is drawn with.
const GROUND_VIEW: &str = "view-001";
/// The supplied Umbau-Filter „Alle“.
const ALL: &str = "renovation-filter-001";
/// The supplied Umbau-Filter „Neu und Bestand“.
const NEW_AND_EXISTING: &str = "renovation-filter-002";

/// The Plan-Geometrie-Schlüssel of `plan_keys` by the component.
fn keys_in(plan_keys: &Option<Vec<ScenePlanKey>>) -> BTreeMap<String, String> {
    let plan_keys = plan_keys.as_ref().expect("the core sends the keys");
    plan_keys
        .iter()
        .map(|key| {
            let geometry_key = key.geometry_key.clone();
            let geometry_key = geometry_key.expect("the core sends the key of the form");
            (key.entity_id.clone(), geometry_key)
        })
        .collect()
}

/// Those of the first Storey of `state`.
fn keys(state: &ProjectState) -> BTreeMap<String, String> {
    keys_in(&state.scenes[0].plan_keys)
}

fn ids(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The area of the polygon through `points`, whatever its direction.
fn area(points: &[[f64; 2]]) -> f64 {
    let [x, y] = points[0];
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| (a[0] - x) * (b[1] - y) - (b[0] - x) * (a[1] - y))
        .sum::<f64>()
        .abs()
        / 2.0
}

/// `polygon` of `plan` has the points of `points` as its vertices, and triangles that together
/// have its area.
#[track_caller]
fn assert_fills(plan: &PlanGeometry, polygon: &PlanPolygon, points: &[[f64; 2]], what: &str) {
    let vertex = |index: usize| {
        let at = 2 * index;
        [0, 1].map(|axis| plan.anchor[axis] + f64::from(plan.positions[at + axis]))
    };
    let first = polygon.first_vertex as usize;
    assert_eq!(polygon.vertex_count as usize, points.len(), "{what}");
    for (index, point) in points.iter().enumerate() {
        let found = vertex(first + index);
        assert!(
            (0..2).all(|axis| (found[axis] - point[axis]).abs() < 1e-5),
            "{what}: {found:?} is {point:?}"
        );
    }
    let indices = &plan.indices[polygon.start as usize..][..polygon.count as usize];
    let own = first..first + points.len();
    assert!(
        indices.iter().all(|index| own.contains(&(*index as usize))),
        "{what}"
    );
    let filled: f64 = indices
        .chunks_exact(3)
        .map(|triangle| area(&[0, 1, 2].map(|corner| points[triangle[corner] as usize - first])))
        .sum();
    let expected = area(points);
    assert!(
        (filled - expected).abs() < 1e-9 * expected.max(1.0),
        "{what}: {filled} of {expected}"
    );
}

/// `store` has the triangles of every component of `scene`, one polygon for each of its cut areas
/// and outlines in their order.
#[track_caller]
fn assert_found(store: &MeshStore, scene: &StoreyScene, at: &str) {
    for (id, geometry_key) in keys_in(&scene.plan_keys) {
        let at = format!("{at}: {id}");
        let found = store.meshes(std::slice::from_ref(&geometry_key));
        let [(key, plan)] = &found.plans[..] else {
            panic!("{at}: one key gives one floor plan: {found:?}");
        };
        assert_eq!(key, &geometry_key);
        assert!(found.meshes.is_empty() && found.missing.is_empty(), "{at}");
        let fills = scene
            .cut_polygons
            .iter()
            .filter(|polygon| polygon.entity_id == id)
            .map(|polygon| &polygon.points);
        let outlines = scene
            .outlines
            .iter()
            .filter(|outline| outline.entity_id == id)
            .map(|outline| &outline.points);
        assert_eq!(plan.fills.len(), fills.clone().count(), "{at}");
        assert_eq!(plan.outlines.len(), outlines.clone().count(), "{at}");
        for (polygon, points) in plan.fills.iter().zip(fills) {
            assert_fills(plan, polygon, points, &format!("{at}, cut area"));
        }
        for (polygon, points) in plan.outlines.iter().zip(outlines) {
            assert_fills(plan, polygon, points, &format!("{at}, outline"));
        }
    }
}

/// `store` has the triangles of each of `outlines`, which come from another state, under the key
/// `plan_keys` has for its component.
#[track_caller]
fn assert_outlines_found(
    store: &MeshStore,
    outlines: &[SceneOutline],
    plan_keys: &Option<Vec<ScenePlanKey>>,
    expected: &[&str],
) {
    let keys = keys_in(plan_keys);
    assert_eq!(keys.keys().cloned().collect::<BTreeSet<_>>(), ids(expected));
    for (id, key) in keys {
        let found = store.meshes(&[key]);
        let own: Vec<_> = outlines
            .iter()
            .filter(|line| line.entity_id == id)
            .collect();
        assert_eq!(found.plans[0].1.outlines.len(), own.len(), "{id}");
        for (polygon, outline) in found.plans[0].1.outlines.iter().zip(own) {
            assert_fills(&found.plans[0].1, polygon, &outline.points, &id);
        }
    }
}

/// What `action` gives and for how many components it cut triangles.
fn cutting<T>(
    orchestrator: &mut Orchestrator,
    action: impl FnOnce(&mut Orchestrator) -> Result<T, OrchestratorError>,
) -> (T, u32) {
    let result = orchestrator.profiled("test", action).unwrap();
    let profile = orchestrator
        .last_profile()
        .expect("the action was measured");
    (result, profile.triangulated())
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting::number(key, value)
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn wall(orchestrator: &mut Orchestrator, start: [f64; 2], end: [f64; 2]) -> ProjectState {
    let created = orchestrator.create_wall(&wall_from(start, end)).unwrap();
    assert_accepted(&created);
    created.state
}

/// Gives the component `id` the values `settings` and gives the state after it.
fn set(orchestrator: &mut Orchestrator, id: &str, settings: &[ParameterSetting]) -> ProjectState {
    let changed = orchestrator
        .change_object_parameters(&[id.to_string()], settings)
        .unwrap();
    assert_accepted(&changed);
    changed.state
}

/// Deletes the component `id`.
fn delete(orchestrator: &mut Orchestrator, id: &str) {
    assert_accepted(&orchestrator.delete_objects(&[id.to_string()]).unwrap());
}

/// A new project with wall-001 from (0, 0) to (4, 0) and wall-002 from (0, 3) to (4, 3), its
/// folder with an author for commits.
fn two_walls(user_data: &UserDataFolder) -> (Orchestrator, ProjectFixture) {
    hide_machine_git_configuration();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]);
    (orchestrator, folder)
}

/// A ring through `corners`, each with the bulge of the edge from it on.
fn ring(corners: &[([f64; 2], f64)]) -> Vec<OutlinePoint> {
    corners
        .iter()
        .map(|&(point, bulge)| OutlinePoint {
            point,
            bulge,
            edge_angle: None,
        })
        .collect()
}

#[test]
fn only_a_change_of_form_cuts_triangles_and_only_for_the_components_that_have_it() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = two_walls(&user_data);
    let before = orchestrator.project_state().unwrap();

    let (moved, cut) = cutting(&mut orchestrator, |orchestrator| {
        orchestrator.move_objects(&["wall-001".to_string()], [0.0, -1.0])
    });
    assert_accepted(&moved);
    assert_eq!(cut, 1, "wall-002 stands where it stood");
    let (before, after) = (keys(&before), keys(&moved.state));
    assert_ne!(after["wall-001"], before["wall-001"]);
    assert_eq!(after["wall-002"], before["wall-002"]);

    let (undone, cut) = cutting(&mut orchestrator, |orchestrator| orchestrator.undo());
    assert_eq!(
        keys(&undone.state),
        before,
        "Rückgängig brings the key back"
    );
    assert_eq!(cut, 0, "and the store still has its triangles");
}

#[test]
fn another_pen_set_a_hatch_pattern_and_a_filter_cut_no_triangles() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = two_walls(&user_data);
    let state = set(
        &mut orchestrator,
        "wall-001",
        &[text("renovationStatus", "demolish")],
    );
    let before = keys(&state);
    let pattern = state.scenes[0].cut_polygons[0].hatch_pattern_id.clone();
    let plan_key = |state: &ProjectState| {
        let keys = state.scenes[0].plan_keys.as_ref().unwrap();
        keys[0].plan_key.clone()
    };

    // „Entwurf“ with other pens, „Umbau“ in the colours of the Renovation Status.
    for id in ["pen-set-003", "pen-set-004"] {
        let (drawn, cut) = cutting(&mut orchestrator, |orchestrator| {
            orchestrator.change_saved_view(GROUND_VIEW, &[pen_set(id)])
        });
        assert_ne!(plan_key(&drawn), plan_key(&state), "{id} draws anew");
        assert_eq!((keys(&drawn), cut), (before.clone(), 0), "{id}");
    }

    let (hatched, cut) = cutting(&mut orchestrator, |orchestrator| {
        orchestrator.change_cad_attributes(&[CadAttributeEdit::Change {
            id: pattern,
            settings: vec![number("opacity", 40.0)],
        }])
    });
    assert_accepted(&hatched);
    assert_eq!((keys(&hatched.state), cut), (before.clone(), 0));

    // Hidden for longer than the store remembers, wall-001 is back as it was.
    let filter = |id: &str| combination(CadAttributeKind::RenovationFilter, id);
    let (filtered, cut) = cutting(&mut orchestrator, |orchestrator| {
        orchestrator.change_saved_view(GROUND_VIEW, &[filter(NEW_AND_EXISTING)])
    });
    assert_eq!(
        keys(&filtered).into_keys().collect::<Vec<_>>(),
        ["wall-002"]
    );
    assert_eq!(cut, 0);
    for y in [6.0, 9.0, 12.0] {
        wall(&mut orchestrator, [0.0, y], [4.0, y]);
    }
    let (back, cut) = cutting(&mut orchestrator, |orchestrator| {
        orchestrator.change_saved_view(GROUND_VIEW, &[filter(ALL)])
    });
    assert_eq!(keys(&back)["wall-001"], before["wall-001"]);
    assert_eq!(cut, 0);
    assert_found(&orchestrator.mesh_store(), &back.scenes[0], "shown again");
}

#[test]
fn comparison_and_branch_cut_only_what_the_open_project_does_not_have() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = two_walls(&user_data);
    let store = orchestrator.mesh_store();
    let committed = keys(&orchestrator.project_state().unwrap());
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    delete(&mut orchestrator, "wall-002");

    let (compared, cut) = cutting(&mut orchestrator, |orchestrator| {
        orchestrator.compare_scene(GROUND, &CompareBase::LastCommit, None, None)
    });
    assert_eq!(cut, 0, "the state before still has wall-002");
    assert_eq!(
        keys_in(&compared.base_plan_keys),
        BTreeMap::from([("wall-002".to_string(), committed["wall-002"].clone())])
    );
    assert_outlines_found(
        &store,
        &compared.base_outlines,
        &compared.base_plan_keys,
        &["wall-002"],
    );

    orchestrator.undo().unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    let moved = orchestrator
        .move_objects(&["wall-001".to_string()], [0.0, -1.0])
        .unwrap();
    assert_accepted(&moved);
    orchestrator.model_commit("Verschoben", "").unwrap();
    // Far enough on, the open project no longer has wall-001 as `main` has it.
    for y in [6.0, 9.0, 12.0] {
        wall(&mut orchestrator, [0.0, y], [4.0, y]);
    }
    let (other, cut) = cutting(&mut orchestrator, |orchestrator| {
        orchestrator.branch_scene("main", GROUND, None)
    });
    assert_eq!(keys_in(&other.plan_keys), committed);
    assert!(cut <= 1, "wall-002 is that of the open project: {cut}");
    assert_found(&store, &other, "main");
}

#[test]
fn a_merge_names_the_triangles_of_what_it_draws_from_the_common_state() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = two_walls(&user_data);
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    delete(&mut orchestrator, "wall-002");
    orchestrator.model_commit("Ohne wall-002", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    wall(&mut orchestrator, [0.0, 6.0], [4.0, 6.0]);
    orchestrator.model_commit("Mit wall-003", "").unwrap();
    orchestrator.merge_start("variante").unwrap();
    orchestrator
        .merge_answer("new:wall-003", MergeAnswer::Keep)
        .unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();

    let scenes = orchestrator.merge_scene(GROUND).unwrap();

    let store = orchestrator.mesh_store();
    let result = scenes.result.expect("both steps are done");
    for (side, deleted) in [
        (&scenes.target, &[][..]),
        (&scenes.incoming, &["wall-002"][..]),
        (&result, &["wall-002"][..]),
    ] {
        assert_found(&store, &side.scene, "a side");
        assert_outlines_found(
            &store,
            &side.deleted_outlines,
            &side.deleted_plan_keys,
            deleted,
        );
    }
}

#[test]
fn the_preview_of_the_ai_has_its_triangles_in_the_store() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = two_walls(&user_data);
    let script = r#"[
        { "toolCalls": [
            { "name": "propose_change", "arguments": { "change": {
                "type": "deleteObjects", "entityIds": ["wall-002"] } } },
            { "name": "propose_change", "arguments": { "change": {
                "type": "moveObjects", "entityIds": ["wall-001"], "offset": [0.0, -2.0] } } }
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
        text: "Ohne wall-002, wall-001 tiefer".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };

    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let orchestrator = orchestrator.into_inner().unwrap();
    let preview = orchestrator.ai_open_set().expect("the set is open").preview;
    let scene = &preview.scenes[0];
    assert_eq!(
        keys_in(&scene.plan_keys)
            .into_keys()
            .collect::<BTreeSet<_>>(),
        ids(&["wall-001", "wall-002"])
    );
    assert_found(&orchestrator.mesh_store(), scene, "preview");
}

#[test]
fn a_slab_with_arcs_and_cut_outs_is_filled_without_them_and_its_outline_with_them() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // 6 × 4 m far from the origin, a half circle of radius 2 m on its right side.
    let [x, y] = [2_600_000.0, 1_200_000.0];
    let at = |corners: &[([f64; 2], f64)]| {
        let moved: Vec<_> = corners
            .iter()
            .map(|&([dx, dy], bulge)| ([x + dx, y + dy], bulge))
            .collect();
        ring(&moved)
    };
    let created = orchestrator
        .create_slab(&NewSlab {
            base_storey: GROUND.to_string(),
            outline: at(&[
                ([0.0, 0.0], 0.0),
                ([6.0, 0.0], 1.0),
                ([6.0, 4.0], 0.0),
                ([0.0, 4.0], 0.0),
            ]),
            parameters: vec![
                text("structure", "thickness"),
                number("thickness", 0.25),
                text("materialRef", "material-concrete"),
            ],
        })
        .unwrap();
    assert_accepted(&created);
    // The bridge to the second one ends on the first; the third is a circle of radius 0.5 m.
    for cutout in [
        at(&[
            ([1.0, 1.0], 0.0),
            ([2.0, 1.0], 0.0),
            ([2.0, 3.0], 0.0),
            ([1.0, 3.0], 0.0),
        ]),
        at(&[
            ([3.0, 1.5], 0.0),
            ([4.0, 1.5], 0.0),
            ([4.0, 2.5], 0.0),
            ([3.0, 2.5], 0.0),
        ]),
        at(&[([5.0, 2.0], 1.0), ([6.0, 2.0], 1.0)]),
    ] {
        let cut = orchestrator
            .create_slab_cutout(&NewSlabCutout {
                slab_id: "slab-001".to_string(),
                ring: cutout,
            })
            .unwrap();
        assert_accepted(&cut);
    }
    let plan_in = |state: &ProjectState, store: &MeshStore| {
        let scene = state
            .scenes
            .iter()
            .find(|scene| scene.storey_id == GROUND)
            .expect("the ground Storey has a scene");
        assert_found(store, scene, "slab");
        let found = store.meshes(&[keys_in(&scene.plan_keys)["slab-001"].clone()]);
        Arc::clone(&found.plans[0].1)
    };
    let triangles = |plan: &PlanGeometry, polygon: &PlanPolygon| -> Vec<[[f64; 2]; 3]> {
        plan.indices[polygon.start as usize..][..polygon.count as usize]
            .chunks_exact(3)
            .map(|triangle| {
                [0, 1, 2].map(|corner| {
                    let at = 2 * triangle[corner] as usize;
                    [0, 1].map(|axis| f64::from(plan.positions[at + axis]))
                })
            })
            .collect()
    };
    let store = orchestrator.mesh_store();

    // Without a hatch it has no cut area, but what a view fills leaves the cut-outs open (#664).
    let plain = plan_in(&orchestrator.project_state().unwrap(), &store);
    assert_eq!((plain.fills.len(), plain.areas.len()), (0, 1));
    let covers = |polygon: &PlanPolygon, [x, y]: [f64; 2]| {
        triangles(&plain, polygon).iter().any(|corners| {
            let side = |from: usize| {
                let ([ax, ay], [bx, by]) = (corners[from], corners[(from + 1) % 3]);
                (bx - ax) * (y - ay) - (by - ay) * (x - ax)
            };
            (0..3).all(|from| side(from) >= 0.0)
        })
    };
    for hole in [[1.4, 2.1], [3.4, 2.1], [5.4, 2.1]] {
        assert!(!covers(&plain.areas[0], hole), "{hole:?} lies in a hole");
        assert!(covers(&plain.outlines[0], hole), "a click hits {hole:?}");
    }
    assert!(covers(&plain.areas[0], [2.6, 0.7]));

    let state = set(
        &mut orchestrator,
        "slab-001",
        &[text("coverHatchRef", "hatch-diagonal")],
    );
    let plan = plan_in(&state, &store);
    assert_eq!(plan.areas, plan.fills, "both have the same triangles");
    let filled = |polygon: &PlanPolygon| -> f64 {
        triangles(&plan, polygon)
            .iter()
            .map(|corners| area(corners))
            .sum()
    };
    // Chords leave out a little of a circle.
    let circle = std::f64::consts::PI;
    let whole = 24.0 + 2.0 * circle;
    let open = 3.0 + 0.25 * circle;
    let [outline, fill] = [filled(&plan.outlines[0]), filled(&plan.fills[0])];
    assert!((outline - whole).abs() < 0.05, "{outline} of {whole}");
    assert!((outline - fill - open).abs() < 0.01, "{fill} of {outline}");
}

/// The Fixtures that open, with every Component Kind.
const FIXTURES: [&str; 14] = [
    "ai-example-projects/kreuzung",
    "ai-example-projects/raum",
    "ai-example-projects/raum-mit-decke",
    "ai-example-projects/raum-mit-oeffnungen",
    "ai-tasks/project",
    "minimal-valid-project",
    "missing-storey-reference",
    "old-freeform",
    "valid-freeform",
    "valid-generic-object-asset-reference",
    "valid-multilayer-joints",
    "valid-thickness-rules",
    "valid-two-storeys",
    "valid-wall-hosted-opening",
];

#[test]
fn every_component_of_every_fixture_has_its_triangles_under_a_key_of_its_own() {
    let user_data = UserDataFolder::new();
    let mut polygons = 0;
    for name in FIXTURES {
        let project = support::fixture_project(name);
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        let state = orchestrator
            .open_project(project.path())
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let mut known = BTreeSet::new();
        for scene in &state.scenes {
            assert_found(&orchestrator.mesh_store(), scene, name);
            polygons += scene.cut_polygons.len();
            for key in keys_in(&scene.plan_keys).into_values() {
                assert!(
                    key.len() == 32
                        && key
                            .bytes()
                            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
                    "{name}: {key}"
                );
                assert!(known.insert(key), "{name}: two components share a key");
            }
        }
    }
    assert!(polygons > 10, "only {polygons}");
}

#[test]
fn the_ids_of_hatch_patterns_do_not_enter_the_key() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-multilayer-joints");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let before = orchestrator.open_project(project.path()).unwrap();
    let entries = |kind: CadAttributeKind| -> Vec<String> {
        orchestrator
            .cad_attributes()
            .unwrap()
            .iter()
            .filter(|list| list.kind == kind)
            .flat_map(|list| list.entries.iter().map(|entry| entry.id.clone()))
            .collect()
    };
    let patterns = entries(CadAttributeKind::HatchPattern);
    let edits: Vec<_> = entries(CadAttributeKind::BuildingMaterial)
        .into_iter()
        .map(|id| CadAttributeEdit::Change {
            id,
            settings: vec![text("cutHatchRef", &patterns[0])],
        })
        .collect();

    let (changed, cut) = cutting(&mut orchestrator, |orchestrator| {
        orchestrator.change_cad_attributes(&edits)
    });

    assert_accepted(&changed);
    let scenes = |state: &ProjectState| state.scenes[0].cut_polygons.clone();
    assert_ne!(scenes(&changed.state), scenes(&before));
    assert_eq!(keys(&changed.state), keys(&before));
    assert_eq!(cut, 0);
}
