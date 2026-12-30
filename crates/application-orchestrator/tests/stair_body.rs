//! The body of a stair in the scene (#605) at Seam B (ADR 0001): one mesh per stair with its own
//! ID on its Base Storey, its groups of faces each with the Surface of the Building Material of
//! its part, and the areas of its runs and landings in the floor plan, which a click hits. What the
//! floor plan draws of it: `stair_plan.rs`.

use application_orchestrator::{MeshStore, OutlineKind, ProjectState, StoreyScene};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, UserDataFolder, fixture_project, geometry_of, orchestrator_with};

const STAIR: &str = include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json");

/// The project `valid-stair` as the scene shows it with `engine`, its stair along
/// `walking_line`: its treads of `material-001` with `surface-001`, its waist of `material-002`
/// with `surface-002`, its landings of `material-003` with `surface-003`, and the parameters
/// `more` besides; with the Mesh-Store that has its geometry.
fn state_with(engine: FakeEngine, walking_line: Value, more: Value) -> (ProjectState, MeshStore) {
    let project = fixture_project("valid-stair");
    let entries =
        |entries: Vec<Value>| json!({ "recordSchemaVersion": 1, "entries": entries }).to_string();
    let surface = |number: u32| {
        json!({
            "id": format!("surface-00{number}"), "name": format!("Oberfläche {number}"),
            "color": "#cccccc", "texture": null, "textureSize": [1.0, 1.0],
            "roughness": 1.0, "metalness": 0.0, "transparency": 0.0
        })
    };
    let material = |number: u32| {
        json!({
            "id": format!("material-00{number}"), "name": format!("Baustoff {number}"),
            "cutHatchRef": null, "cutForegroundPen": 1, "cutBackgroundPen": null,
            "surfaceRef": format!("surface-00{number}"), "priority": 500
        })
    };
    project.write("cad/surfaces.json", entries((1..=3).map(surface).collect()));
    project.write(
        "cad/building-materials.json",
        entries((1..=3).map(material).collect()),
    );
    let mut stair: Value = serde_json::from_str(STAIR).unwrap();
    stair["placement"]["walkingLine"] = walking_line;
    let parameters = &mut stair["parameters"];
    parameters["tread"] = json!({ "materialRef": "material-001" });
    parameters["waist"] = json!({ "materialRef": "material-002" });
    parameters["landing"] = json!({ "materialRef": "material-003" });
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    project.write("objects/stair-001/object.json", stair.to_string());
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(engine, &user_data);
    let state = orchestrator.open_project(project.path()).unwrap();
    (state, orchestrator.mesh_store())
}

fn state(walking_line: Value, more: Value) -> (ProjectState, MeshStore) {
    state_with(FakeEngine::new(), walking_line, more)
}

fn l_shape() -> Value {
    json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]])
}

fn scene<'s>(state: &'s ProjectState, storey_id: &str) -> &'s StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == storey_id)
        .expect("the Storey has a scene")
}

/// The names of the groups of the one mesh of `stair-001` in `state`, whose geometry is in
/// `store`, each with its Surface.
fn surfaces((state, store): &(ProjectState, MeshStore)) -> Vec<(String, Option<String>)> {
    let [mesh] = scene(state, "storey-ground").meshes.as_slice() else {
        panic!("one mesh of the stair: {:?}", state.scenes);
    };
    assert_eq!(mesh.entity_id, "stair-001");
    geometry_of(store, mesh)
        .groups
        .iter()
        .map(|group| (group.name.clone(), group.surface_id.clone()))
        .collect()
}

/// The groups `groups` as [`surfaces`] gives them.
fn named(groups: &[(&str, &str)]) -> Vec<(String, Option<String>)> {
    groups
        .iter()
        .map(|(name, surface)| (name.to_string(), Some(surface.to_string())))
        .collect()
}

#[test]
fn a_stair_is_one_mesh_on_its_base_storey_with_the_surface_of_each_part() {
    let shown = state(l_shape(), json!({}));

    // The boards of closed risers are of the Building Material of the treads.
    assert_eq!(
        surfaces(&shown),
        named(&[
            ("riser", "surface-001"),
            ("tread", "surface-001"),
            ("landing-edge", "surface-003"),
            ("landing-bottom", "surface-003"),
            ("landing-top", "surface-003"),
            ("waist", "surface-002"),
            ("soffit", "surface-002"),
        ])
    );
    let (state, store) = shown;
    assert_eq!(state.geometry_hints, []);
    let ground = scene(&state, "storey-ground");
    assert_eq!(ground.surfaces.len(), 3, "the table names all three");
    // The model edges of its body (#617).
    let geometry = geometry_of(&store, &ground.meshes[0]);
    assert!(!geometry.edges.is_empty());
    assert_eq!(geometry.edges.len() % 6, 0, "two ends per edge");
    assert!(scene(&state, "storey-upper").meshes.is_empty());
    assert_eq!(state.all_storeys_scene.meshes.len(), 1);
}

#[test]
fn between_the_treads_of_open_risers_the_waist_shows() {
    let shown = state(
        json!([[1.0, 2.0], [5.2, 2.0]]),
        json!({ "riser": { "closed": false } }),
    );

    assert_eq!(
        surfaces(&shown),
        named(&[
            ("tread", "surface-001"),
            ("riser", "surface-002"),
            ("waist", "surface-002"),
            ("soffit", "surface-002"),
        ])
    );
}

#[test]
fn stringers_show_the_surface_of_their_own_building_material() {
    let shown = state(
        l_shape(),
        json!({
            "construction": "stringer",
            "stringer": { "materialRef": "material-002" }
        }),
    );

    assert_eq!(shown.0.geometry_hints, []);
    assert_eq!(
        surfaces(&shown),
        named(&[
            ("riser", "surface-001"),
            ("tread", "surface-001"),
            ("landing-edge", "surface-003"),
            ("landing-bottom", "surface-003"),
            ("landing-top", "surface-003"),
            ("stringer-left", "surface-002"),
            ("stringer-right", "surface-002"),
        ])
    );
}

#[test]
fn the_handrail_shows_the_surface_of_its_own_building_material() {
    let shown = state(
        l_shape(),
        json!({ "handrail": { "enabled": true, "materialRef": "material-002" } }),
    );

    assert_eq!(shown.0.geometry_hints, []);
    assert_eq!(
        surfaces(&shown).last(),
        named(&[("handrail", "surface-002")]).last()
    );
}

#[test]
fn in_the_floor_plan_a_click_hits_runs_and_landings_on_the_base_storey() {
    let (state, _) = state(l_shape(), json!({}));

    let ground = scene(&state, "storey-ground");
    let outlines: Vec<(Vec<[f64; 2]>, OutlineKind)> = ground
        .outlines
        .iter()
        .map(|outline| (outline.points.clone(), outline.kind))
        .collect();
    let run = |points: [[f64; 2]; 4]| (points.to_vec(), OutlineKind::Cut);
    assert_eq!(
        outlines,
        [
            run([[0.0, -0.5], [1.96, -0.5], [1.96, 0.5], [0.0, 0.5]]),
            run([[2.96, 0.5], [2.96, 2.46], [1.96, 2.46], [1.96, 0.5]]),
            run([[1.96, -0.5], [2.96, -0.5], [2.96, 0.5], [1.96, 0.5]]),
        ]
    );
    assert!(scene(&state, "storey-upper").outlines.is_empty());
}

#[test]
fn a_stair_the_engine_cannot_build_is_a_hint_and_has_no_mesh() {
    let (state, _) = state_with(FakeEngine::rejecting("stair-001"), l_shape(), json!({}));

    let hinted: Vec<&str> = state
        .geometry_hints
        .iter()
        .map(|hint| hint.entity_id.as_str())
        .collect();
    assert_eq!(hinted, ["stair-001"]);
    assert!(scene(&state, "storey-ground").meshes.is_empty());
}

#[test]
fn a_spiral_stair_shows_its_column_with_the_surface_of_what_carries_its_steps() {
    let line = json!([[0.0, 0.0], [0.0, 0.7]]);
    let shown = |more: Value| {
        let mut parameters = json!({ "form": "spiral" });
        for (key, value) in more.as_object().unwrap() {
            parameters[key] = value.clone();
        }
        let shown = state(line.clone(), parameters);
        assert_eq!(shown.0.geometry_hints, []);
        let ground = scene(&shown.0, "storey-ground");
        // 15 steps and the column, which a click hits as well.
        assert_eq!(ground.outlines.len(), 16);
        assert_eq!(ground.outlines[15].points.len(), 24);
        surfaces(&shown)
    };
    let of = |name: &str, surface: &str| (name.to_string(), Some(surface.to_string()));

    let solid = shown(json!({}));
    assert!(solid.contains(&of("column", "surface-002")), "{solid:?}");
    // Its stringer stands on the outer side only.
    let stringer = shown(json!({
        "construction": "stringer",
        "stringer": { "materialRef": "material-003" }
    }));
    assert!(
        stringer.contains(&of("column", "surface-003")),
        "{stringer:?}"
    );
    assert!(stringer.contains(&of("stringer-right", "surface-003")));
    assert!(stringer.iter().all(|(name, _)| name != "stringer-left"));
}
