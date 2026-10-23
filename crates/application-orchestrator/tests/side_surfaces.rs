//! Oberfläche pro Seite der Wand (#187) in the scene: every group of faces of a wall's
//! meshes carries the Surface it shows, the one `sideSurfaces` gives its side or else that of
//! its layer's Building Material, and the table of the Surfaces holds it. At Seam B (ADR
//! 0001), with the fake geometry engine, which gives every face name of a solid a triangle.

use application_orchestrator::{
    ChangeStatus, NewWall, ParameterSetting, ParameterValue, ProjectState, SceneSurface,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// The Surfaces of `valid-thickness-rules` and `surface-wood`, which no Building Material
/// uses.
const SURFACES: &str = r##"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "surface-concrete", "name": "Beton", "color": "#a6a6a6", "texture": null, "textureSize": [1.0, 1.0], "roughness": 0.9, "metalness": 0.0, "transparency": 0.0 },
    { "id": "surface-plaster", "name": "Putz", "color": "#f5f5f0", "texture": null, "textureSize": [1.0, 1.0], "roughness": 0.8, "metalness": 0.0, "transparency": 0.0 },
    { "id": "surface-wood", "name": "Holz", "color": "#a0703c", "texture": "builtin:holz", "textureSize": [1.0, 1.0], "roughness": 0.7, "metalness": 0.0, "transparency": 0.0 }
  ]
}
"##;

fn set(key: &str, surface: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(surface.to_string())),
    }
}

/// The groups of the mesh of layer `layer` of `wall-assembly-001` in the scene of all
/// Storeys, as name and Surface, sorted by name.
fn groups(state: &ProjectState, layer: u32) -> Vec<(&str, Option<&str>)> {
    let mesh = state
        .all_storeys_scene
        .meshes
        .iter()
        .find(|mesh| mesh.entity_id == "wall-assembly-001" && mesh.layer_index == layer)
        .expect("the wall should have a mesh per layer");
    let mut groups: Vec<(&str, Option<&str>)> = mesh
        .groups
        .iter()
        .map(|group| (group.name.as_str(), group.surface_id.as_deref()))
        .collect();
    groups.sort();
    groups
}

#[test]
fn every_group_of_faces_shows_the_surface_of_its_side_or_else_that_of_its_layer() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    project.write("cad/surfaces.json", SURFACES);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    assert_eq!(
        groups(&opened, 0),
        [
            ("bottom", Some("surface-plaster")),
            ("boundary-1", Some("surface-plaster")),
            ("end", Some("surface-plaster")),
            ("left", Some("surface-plaster")),
            ("start", Some("surface-plaster")),
            ("top", Some("surface-plaster")),
        ],
        "without overrides every face shows the Surface of its layer"
    );

    let changed = orchestrator
        .change_object_parameters(
            &["wall-assembly-001".to_string()],
            &[
                set("sideSurfaces.left", "surface-wood"),
                set("sideSurfaces.start", "surface-concrete"),
            ],
        )
        .unwrap();

    assert_eq!(changed.status, ChangeStatus::Accepted);
    let state = &changed.state;
    // The exterior wall: plaster, concrete, plaster from the left face.
    assert_eq!(
        groups(state, 0),
        [
            ("bottom", Some("surface-plaster")),
            ("boundary-1", Some("surface-plaster")),
            ("end", Some("surface-plaster")),
            ("left", Some("surface-wood")),
            ("start", Some("surface-concrete")),
            ("top", Some("surface-plaster")),
        ],
        "the left face of the first layer"
    );
    assert_eq!(
        groups(state, 1),
        [
            ("bottom", Some("surface-concrete")),
            ("boundary-1", Some("surface-concrete")),
            ("boundary-2", Some("surface-concrete")),
            ("end", Some("surface-concrete")),
            ("start", Some("surface-concrete")),
            ("top", Some("surface-concrete")),
        ]
    );
    assert_eq!(
        groups(state, 2),
        [
            ("bottom", Some("surface-plaster")),
            ("boundary-2", Some("surface-plaster")),
            ("end", Some("surface-plaster")),
            ("right", Some("surface-plaster")),
            ("start", Some("surface-concrete")),
            ("top", Some("surface-plaster")),
        ],
        "the start of every layer, the inside stays with the material"
    );
    let surfaces = |surfaces: &[SceneSurface]| {
        surfaces
            .iter()
            .map(|surface| surface.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        surfaces(&state.all_storeys_scene.surfaces),
        ["surface-plaster", "surface-wood", "surface-concrete"],
        "the table holds the Surface of the side, in the order of first use"
    );
    assert_eq!(
        surfaces(&state.scenes[0].surfaces),
        surfaces(&state.all_storeys_scene.surfaces)
    );
    let mesh = &state.all_storeys_scene.meshes[0];
    assert_eq!(
        mesh.surface_id.as_deref(),
        Some("surface-plaster"),
        "the mesh keeps the Surface of its layer"
    );
    assert_eq!(
        mesh.groups
            .iter()
            .map(|group| (group.start, group.count))
            .collect::<Vec<_>>(),
        [(0, 3), (3, 3), (6, 3), (9, 3), (12, 3), (15, 3)],
        "each group is the engine's range of the indices, one triangle each here"
    );
}

#[test]
fn an_override_stays_when_the_wall_is_built_again() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    project.write("cad/surfaces.json", SURFACES);
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .change_object_parameters(
            &["wall-assembly-001".to_string()],
            &[set("sideSurfaces.left", "surface-wood")],
        )
        .unwrap();
    let built = engine.built_walls().len();

    let moved = orchestrator
        .change_object_parameters(
            &["wall-assembly-001".to_string()],
            &[ParameterSetting {
                key: "height".to_string(),
                value: Some(ParameterValue::Number(3.0)),
            }],
        )
        .unwrap();

    assert!(
        engine.built_walls().len() > built,
        "the new height builds the wall again"
    );
    assert!(
        groups(&moved.state, 0).contains(&("left", Some("surface-wood"))),
        "{:?}",
        groups(&moved.state, 0)
    );
}

#[test]
fn a_new_wall_takes_the_sides_of_the_presets_and_a_surface_the_project_lacks_falls_back() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let result = orchestrator
        .create_wall(&NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![
                ParameterSetting {
                    key: "height".to_string(),
                    value: Some(ParameterValue::Number(2.8)),
                },
                ParameterSetting {
                    key: "thickness".to_string(),
                    value: Some(ParameterValue::Number(0.24)),
                },
                set("sideSurfaces.left", "surface-001"),
                set("sideSurfaces.right", "surface-099"),
            ],
            connections: Default::default(),
        })
        .unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    let record: Value = serde_json::from_str(
        &std::fs::read_to_string(folder.path().join("objects/wall-001/object.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        record["parameters"]["sideSurfaces"],
        json!({ "left": "surface-001" })
    );
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Die Oberfläche „surface-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Seite zeigt die Oberfläche des Baustoffs."
        )
    );
}

#[test]
fn a_surface_for_all_sides_shows_on_every_side_and_a_side_goes_before_it() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    project.write("cad/surfaces.json", SURFACES);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let changed = orchestrator
        .change_object_parameters(
            &["wall-assembly-001".to_string()],
            &[set("surface", "surface-wood")],
        )
        .unwrap();

    assert_eq!(changed.status, ChangeStatus::Accepted);
    assert_eq!(
        groups(&changed.state, 0),
        [
            ("bottom", Some("surface-wood")),
            ("boundary-1", Some("surface-plaster")),
            ("end", Some("surface-wood")),
            ("left", Some("surface-wood")),
            ("start", Some("surface-wood")),
            ("top", Some("surface-wood")),
        ],
        "Oberfläche für alle Seiten (#196): every side, the inside keeps its material"
    );
    assert_eq!(
        groups(&changed.state, 2),
        [
            ("bottom", Some("surface-wood")),
            ("boundary-2", Some("surface-plaster")),
            ("end", Some("surface-wood")),
            ("right", Some("surface-wood")),
            ("start", Some("surface-wood")),
            ("top", Some("surface-wood")),
        ]
    );

    // A side beside all sides, as in a file edited by hand.
    let path = "objects/wall-assembly-001/object.json";
    let mut json: Value =
        serde_json::from_str(&std::fs::read_to_string(project.path().join(path)).unwrap()).unwrap();
    json["parameters"]["sideSurfaces"] = json!({ "top": "surface-concrete" });
    project.write(
        path,
        format!("{}\n", serde_json::to_string_pretty(&json).unwrap()),
    );
    let reopened = orchestrator.open_project(project.path()).unwrap();

    let layer = groups(&reopened, 0);
    assert!(
        layer.contains(&("top", Some("surface-concrete"))),
        "{layer:?}"
    );
    assert!(layer.contains(&("left", Some("surface-wood"))), "{layer:?}");
}
