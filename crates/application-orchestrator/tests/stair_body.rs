//! The body of a stair in the scene (#605) at Seam B (ADR 0001): one mesh per stair with its own
//! ID on its Base Storey, its groups of faces each with the Surface of the Building Material of
//! its part, and the areas of its runs and landings in the floor plan, which a click hits. What the
//! floor plan draws of it: `stair_plan.rs`.

use application_orchestrator::{OutlineKind, ProjectState, SceneMesh, StoreyScene};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, UserDataFolder, fixture_project, orchestrator_with};

const STAIR: &str = include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json");

/// The project `valid-stair` as the scene shows it with `engine`, its stair along
/// `walking_line`: its treads of `material-001` with `surface-001`, its waist of `material-002`
/// with `surface-002`, its landings of `material-003` with `surface-003`, and the parameters
/// `more` besides.
fn state_with(engine: FakeEngine, walking_line: Value, more: Value) -> ProjectState {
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
    orchestrator.open_project(project.path()).unwrap()
}

fn state(walking_line: Value, more: Value) -> ProjectState {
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

/// The names of the groups of `mesh` with the number of their Surface.
fn surfaces(mesh: &SceneMesh) -> Vec<(&str, Option<&str>)> {
    mesh.groups
        .iter()
        .map(|group| (group.name.as_str(), group.surface_id.as_deref()))
        .collect()
}

#[test]
fn a_stair_is_one_mesh_on_its_base_storey_with_the_surface_of_each_part() {
    let state = state(l_shape(), json!({}));

    assert_eq!(state.geometry_hints, []);
    let ground = scene(&state, "storey-ground");
    let [mesh] = ground.meshes.as_slice() else {
        panic!("one mesh of the stair: {:?}", ground.meshes);
    };
    assert_eq!(mesh.entity_id, "stair-001");
    // The boards of closed risers are of the Building Material of the treads.
    assert_eq!(
        surfaces(mesh),
        [
            ("riser", Some("surface-001")),
            ("tread", Some("surface-001")),
            ("landing-edge", Some("surface-003")),
            ("landing-bottom", Some("surface-003")),
            ("landing-top", Some("surface-003")),
            ("waist", Some("surface-002")),
            ("soffit", Some("surface-002")),
        ]
    );
    assert_eq!(ground.surfaces.len(), 3, "the table names all three");
    assert!(scene(&state, "storey-upper").meshes.is_empty());
    assert_eq!(state.all_storeys_scene.meshes.len(), 1);
}

#[test]
fn between_the_treads_of_open_risers_the_waist_shows() {
    let state = state(
        json!([[1.0, 2.0], [5.2, 2.0]]),
        json!({ "riser": { "closed": false } }),
    );

    assert_eq!(
        surfaces(&scene(&state, "storey-ground").meshes[0]),
        [
            ("tread", Some("surface-001")),
            ("riser", Some("surface-002")),
            ("waist", Some("surface-002")),
            ("soffit", Some("surface-002")),
        ]
    );
}

#[test]
fn stringers_show_the_surface_of_their_own_building_material() {
    let state = state(
        l_shape(),
        json!({
            "construction": "stringer",
            "stringer": { "materialRef": "material-002" }
        }),
    );

    assert_eq!(state.geometry_hints, []);
    assert_eq!(
        surfaces(&scene(&state, "storey-ground").meshes[0]),
        [
            ("riser", Some("surface-001")),
            ("tread", Some("surface-001")),
            ("landing-edge", Some("surface-003")),
            ("landing-bottom", Some("surface-003")),
            ("landing-top", Some("surface-003")),
            ("stringer-left", Some("surface-002")),
            ("stringer-right", Some("surface-002")),
        ]
    );
}

#[test]
fn the_handrail_shows_the_surface_of_its_own_building_material() {
    let state = state(
        l_shape(),
        json!({ "handrail": { "enabled": true, "materialRef": "material-002" } }),
    );

    assert_eq!(state.geometry_hints, []);
    assert_eq!(
        surfaces(&scene(&state, "storey-ground").meshes[0]).last(),
        Some(&("handrail", Some("surface-002")))
    );
}

#[test]
fn in_the_floor_plan_a_click_hits_runs_and_landings_on_the_base_storey() {
    let state = state(l_shape(), json!({}));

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
    let state = state_with(FakeEngine::rejecting("stair-001"), l_shape(), json!({}));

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
        let state = state(line.clone(), parameters);
        assert_eq!(state.geometry_hints, []);
        let ground = scene(&state, "storey-ground");
        let groups = surfaces(&ground.meshes[0]);
        let groups = groups
            .into_iter()
            .map(|(name, surface)| (name.to_string(), surface.map(str::to_string)));
        // 15 steps and the column, which a click hits as well.
        assert_eq!(ground.outlines.len(), 16);
        assert_eq!(ground.outlines[15].points.len(), 24);
        groups.collect::<Vec<_>>()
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
