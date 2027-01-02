//! Oberfläche pro Seite der Wand (#187) and der Decke (#478) in the scene: every group of
//! faces of a component's meshes carries the Surface it shows, the one `sideSurfaces` gives its side or else that of
//! its layer's Building Material, and the table of the Surfaces holds it. At Seam B (ADR
//! 0001), with the fake geometry engine, which gives every face name of a solid a triangle.

use std::sync::Arc;

use application_orchestrator::{
    ChangeResult, ChangeStatus, MeshGeometry, NewSlab, NewWall, Orchestrator, ParameterSetting,
    ParameterValue, ProjectState, SceneSurface,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, geometry_of, orchestrator_with};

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

/// The geometry of layer `layer` of `wall-assembly-001` (see [`layer_of`]).
fn wall_layer(orchestrator: &Orchestrator, state: &ProjectState, layer: u32) -> Arc<MeshGeometry> {
    layer_of(orchestrator, state, "wall-assembly-001", layer)
}

/// The geometry of layer `layer` of the component `id` in the scene of all Storeys of `state`,
/// which `orchestrator` answered.
fn layer_of(
    orchestrator: &Orchestrator,
    state: &ProjectState,
    id: &str,
    layer: u32,
) -> Arc<MeshGeometry> {
    let mesh = state
        .all_storeys_scene
        .meshes
        .iter()
        .find(|mesh| mesh.entity_id == id && mesh.layer_index == layer)
        .expect("the component should have a mesh per layer");
    geometry_of(&orchestrator.mesh_store(), mesh)
}

/// The groups of a mesh as name and Surface, sorted by name.
fn groups(mesh: &MeshGeometry) -> Vec<(&str, Option<&str>)> {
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
        groups(&wall_layer(&orchestrator, &opened, 0)),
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
        groups(&wall_layer(&orchestrator, state, 0)),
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
        groups(&wall_layer(&orchestrator, state, 1)),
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
        groups(&wall_layer(&orchestrator, state, 2)),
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
        geometry_of(&orchestrator.mesh_store(), mesh)
            .groups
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
        groups(&wall_layer(&orchestrator, &moved.state, 0))
            .contains(&("left", Some("surface-wood"))),
        "{:?}",
        groups(&wall_layer(&orchestrator, &moved.state, 0))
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
        groups(&wall_layer(&orchestrator, &changed.state, 0)),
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
        groups(&wall_layer(&orchestrator, &changed.state, 2)),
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

    let geometry = wall_layer(&orchestrator, &reopened, 0);
    let layer = groups(&geometry);
    assert!(
        layer.contains(&("top", Some("surface-concrete"))),
        "{layer:?}"
    );
    assert!(layer.contains(&("left", Some("surface-wood"))), "{layer:?}");
}

/// Writes `slab-assembly-001` with the three layers of the exterior wall (plaster, concrete,
/// plaster from the top), a cut-out and a slope divider, whose right area has a slope arrow.
fn write_slab(project: &ProjectFixture) {
    let ring = |points: &[[f64; 2]]| -> Value {
        points
            .iter()
            .map(|point| json!({ "point": point, "bulge": 0.0 }))
            .collect()
    };
    let record = json!({
        "id": "slab-assembly-001", "recordSchemaVersion": 1, "type": "slab", "role": "block",
        "layerRef": "layer-001", "references": { "baseStorey": "storey-ground" },
        "placement": {
            "coordinateFrame": "project",
            "outline": ring(&[[0.0, 10.0], [4.0, 10.0], [4.0, 13.0], [0.0, 13.0]]),
            "cutouts": [ring(&[[0.5, 11.0], [1.0, 11.0], [1.0, 12.0]])]
        },
        "parameters": {
            "assemblyRef": "assembly-exterior-wall",
            "slopes": [{ "start": [3.0, 11.0], "direction": [1.0, 0.0], "slope": 0.0 }],
            "slopeDividers": [{ "from": [2.0, 10.0], "to": [2.0, 13.0] }]
        }
    });
    project.write(
        "objects/slab-assembly-001/object.json",
        serde_json::to_string_pretty(&record).unwrap(),
    );
}

#[test]
fn a_slab_shows_the_surface_of_its_top_its_bottom_and_all_its_edges() {
    const PLASTER: Option<&str> = Some("surface-plaster");
    const CONCRETE: Option<&str> = Some("surface-concrete");
    const WOOD: Option<&str> = Some("surface-wood");
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    project.write("cad/surfaces.json", SURFACES);
    write_slab(&project);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let id = "slab-assembly-001";
    let opened = orchestrator.open_project(project.path()).unwrap();
    // The faces of a layer between `top` and `bottom`: along the outline and the cut-out
    // `edge`, those inside the slab `inside`.
    let layer = |ends: &[(&'static str, Option<&'static str>)],
                 edge: Option<&'static str>,
                 inside: Option<&'static str>| {
        let edges = [
            "cutout-1-edge-1",
            "cutout-1-edge-2",
            "cutout-1-edge-3",
            "edge-1",
            "edge-2",
            "edge-3",
            "edge-4",
        ];
        let mut faces = ends.to_vec();
        faces.extend(edges.map(|name| (name, edge)));
        faces.push(("slope-divider", inside));
        faces.sort();
        faces
    };
    assert_eq!(
        groups(&layer_of(&orchestrator, &opened, id, 0)),
        layer(
            &[("top", PLASTER), ("boundary-1", PLASTER)],
            PLASTER,
            PLASTER
        ),
        "without Surfaces every face shows its layer, as before"
    );

    let all_sides = orchestrator
        .change_object_parameters(&[id.to_string()], &[set("surface", "surface-wood")])
        .unwrap();

    support::assert_accepted(&all_sides);
    let state = &all_sides.state;
    assert_eq!(
        groups(&layer_of(&orchestrator, state, id, 0)),
        layer(&[("top", WOOD), ("boundary-1", PLASTER)], WOOD, PLASTER)
    );
    assert_eq!(
        groups(&layer_of(&orchestrator, state, id, 1)),
        layer(
            &[("boundary-1", CONCRETE), ("boundary-2", CONCRETE)],
            WOOD,
            CONCRETE
        ),
        "every layer has the edges, the inside keeps its material"
    );

    let separate = orchestrator
        .change_object_parameters(
            &[id.to_string()],
            &[
                ParameterSetting {
                    key: "separateSides".to_string(),
                    value: Some(ParameterValue::Switch(true)),
                },
                set("sideSurfaces.bottom", "surface-wood"),
                set("sideSurfaces.edge", "surface-concrete"),
            ],
        )
        .unwrap();

    support::assert_accepted(&separate);
    let state = &separate.state;
    assert_eq!(
        groups(&layer_of(&orchestrator, state, id, 0)),
        layer(
            &[("top", PLASTER), ("boundary-1", PLASTER)],
            CONCRETE,
            PLASTER
        ),
        "the top without a Surface of its own shows its layer"
    );
    assert_eq!(
        groups(&layer_of(&orchestrator, state, id, 2)),
        layer(
            &[("bottom", WOOD), ("boundary-2", PLASTER)],
            CONCRETE,
            PLASTER
        )
    );
    assert!(
        state
            .all_storeys_scene
            .surfaces
            .iter()
            .any(|surface| surface.id == "surface-wood"),
        "the table holds the Surface of the side"
    );
}

/// „Wand anlegen“ or „Decke anlegen“ (`tool`) with `parameters`, `offset` m to the north, in a
/// new project.
fn create(
    orchestrator: &mut Orchestrator,
    tool: &str,
    offset: f64,
    parameters: Vec<ParameterSetting>,
) -> ChangeResult {
    let result = if tool == "slab" {
        let slab: NewSlab = serde_json::from_value(json!({
            "baseStorey": "storey-ground",
            "outline": [
                { "point": [0.0, offset], "bulge": 0.0 },
                { "point": [4.0, offset], "bulge": 0.0 },
                { "point": [4.0, offset + 3.0], "bulge": 0.0 },
                { "point": [0.0, offset + 3.0], "bulge": 0.0 }
            ],
            "parameters": parameters,
        }))
        .unwrap();
        orchestrator.create_slab(&slab).unwrap()
    } else {
        orchestrator
            .create_wall(&NewWall {
                base_storey: "storey-ground".to_string(),
                start: [0.0, offset],
                end: [4.0, offset],
                parameters,
                connections: Default::default(),
            })
            .unwrap()
    };
    support::assert_accepted(&result);
    result
}

/// `surface` and `sideSurfaces` in the record of the component `id` in `folder`.
fn surfaces_of(folder: &ProjectFixture, id: &str) -> (Value, Value) {
    let text =
        std::fs::read_to_string(folder.path().join(format!("objects/{id}/object.json"))).unwrap();
    let record: Value = serde_json::from_str(&text).unwrap();
    (
        record["parameters"]["surface"].clone(),
        record["parameters"]["sideSurfaces"].clone(),
    )
}

/// The Pipette on the component `id`, as the UI does it: its values become the presets of
/// `tool`, without the empty ones of parameters that cannot be empty.
fn pick_up(orchestrator: &Orchestrator, tool: &str, id: &str) {
    let presets = orchestrator.tool_presets(tool).unwrap();
    let list = orchestrator.parameter_list(tool).unwrap();
    let settings: Vec<ParameterSetting> = orchestrator
        .object_parameters(&[id.to_string()])
        .unwrap()
        .into_iter()
        .filter(|parameter| presets.iter().any(|preset| preset.key == parameter.key))
        .filter(|parameter| {
            parameter.value.is_some()
                || list
                    .iter()
                    .any(|definition| definition.key == parameter.key && definition.optional)
        })
        .map(|parameter| ParameterSetting {
            key: parameter.key,
            value: parameter.value,
        })
        .collect();
    orchestrator.save_tool_presets(tool, &settings).unwrap();
}

#[test]
fn pipette_and_spritze_keep_the_surface_of_all_sides_beside_that_of_one_side() {
    for (tool, all) in [
        (
            "wall",
            json!({
                "left": "surface-001", "right": "surface-001", "start": "surface-001",
                "end": "surface-001", "top": "surface-002", "bottom": "surface-001"
            }),
        ),
        (
            "slab",
            json!({ "top": "surface-002", "bottom": "surface-001", "edge": "surface-001" }),
        ),
    ] {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        orchestrator.create_project(folder.path()).unwrap();
        let [first, second, third, fourth] = [1, 2, 3, 4].map(|n| format!("{tool}-00{n}"));
        let change = |orchestrator: &mut Orchestrator, id: &str, settings: &[ParameterSetting]| {
            let result = orchestrator
                .change_object_parameters(&[id.to_string()], settings)
                .unwrap();
            support::assert_accepted(&result);
        };
        let standard = orchestrator.tool_presets(tool).unwrap();
        create(&mut orchestrator, tool, 0.0, standard.clone());
        create(&mut orchestrator, tool, 5.0, standard.clone());
        change(&mut orchestrator, &first, &[set("surface", "surface-001")]);
        change(
            &mut orchestrator,
            &first,
            &[set("sideSurfaces.top", "surface-002")],
        );
        let both = (json!("surface-001"), json!({ "top": "surface-002" }));
        assert_eq!(surfaces_of(&folder, &first), both, "{tool}");

        pick_up(&orchestrator, tool, &first);
        let presets = orchestrator.tool_presets(tool).unwrap();
        create(&mut orchestrator, tool, 10.0, presets);
        support::assert_accepted(&orchestrator.spray_tool_presets(&second).unwrap());

        assert_eq!(
            surfaces_of(&folder, &third),
            (Value::Null, all.clone()),
            "{tool}: a new one"
        );
        assert_eq!(
            surfaces_of(&folder, &second),
            (Value::Null, all),
            "{tool}: the Spritze"
        );
        // The component picked up has them already: no Undo Step.
        support::assert_accepted(&orchestrator.spray_tool_presets(&first).unwrap());
        assert_eq!(surfaces_of(&folder, &first), both, "{tool}");

        // Presets with one side only leave the others to the Building Material, also where the
        // component had a Surface for all sides beside a side.
        create(&mut orchestrator, tool, 15.0, standard);
        change(
            &mut orchestrator,
            &fourth,
            &[
                ParameterSetting {
                    key: "separateSides".to_string(),
                    value: Some(ParameterValue::Switch(true)),
                },
                set("sideSurfaces.top", "surface-003"),
            ],
        );
        pick_up(&orchestrator, tool, &fourth);
        support::assert_accepted(&orchestrator.spray_tool_presets(&first).unwrap());
        assert_eq!(
            surfaces_of(&folder, &first),
            (Value::Null, json!({ "top": "surface-003" })),
            "{tool}"
        );
    }
}
