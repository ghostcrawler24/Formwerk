//! The scene of each Storey and the geometry hints in the project state, at Seam B
//! (ADR 0001), with a fake geometry engine.

use std::fs;

use application_orchestrator::{AiAccess, LineKind, SceneHatchOrientation, SceneLine};
use application_orchestrator::{
    CadAttributeEdit, ChangeStatus, GeometryHint, HatchKind, HatchScale, NewSlab, NewWall,
    OutlineKind, OutlinePoint, ParameterSetting, ParameterValue, ProjectState, SceneCutPolygon,
    SceneEmission, SceneFaceGroup, SceneHatchLine, SceneHatchPattern, SceneMesh, SceneOutline,
    ScenePen, SceneSurface, SceneWall, WallConnections, WallEnd, WallEndRef,
};
use application_orchestrator::{NewDoor, OpeningAnchor, WallSide};

mod support;
use support::{
    FakeEngine, ProjectFixture, REJECTION, UserDataFolder, geometry_of, orchestrator_with,
    scene_walls, wall_from,
};

#[test]
fn the_scene_of_a_storey_holds_the_meshes_of_its_walls_and_none_of_another_storey() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.diagnostics, []);
    assert_eq!(
        scene_walls(&state),
        [
            ("storey-ground", vec!["wall-001", "wall-003"]),
            ("storey-upper", vec!["wall-002"]),
        ]
    );
    assert_eq!(
        state.scenes[0].meshes[0],
        SceneMesh {
            entity_id: "wall-001".to_string(),
            mesh_key: state.scenes[0].meshes[0].mesh_key.clone(),
            layer_index: 0,
            surface_id: None,
            wireframe: false,
            locked: false,
            ai_access: AiAccess::Free,
            proposed: None,
        },
        "the scene names the engine's mesh"
    );
    let geometry = geometry_of(&orchestrator.mesh_store(), &state.scenes[0].meshes[0]);
    assert_eq!(
        geometry.positions,
        [0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 4.0, 0.0, 2.8],
        "the Mesh-Store holds it as number sequences in project coordinates"
    );
    assert_eq!(
        geometry.normals,
        [0.0, -1.0, 0.0, 0.0, -1.0, 0.0, 0.0, -1.0, 0.0]
    );
    assert_eq!(geometry.indices, [0, 1, 2].repeat(6));
    let groups: Vec<SceneFaceGroup> = ["right", "end", "left", "start", "bottom", "top"]
        .into_iter()
        .zip(0..)
        .map(|(name, index)| SceneFaceGroup {
            name: name.to_string(),
            start: index * 3,
            count: 3,
            surface_id: None,
        })
        .collect();
    assert_eq!(geometry.groups, groups);
}

#[test]
fn the_scene_of_a_storey_holds_axis_thickness_height_and_reference_line_of_each_of_its_walls() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(
        state.scenes[0].walls,
        [
            SceneWall {
                entity_id: "wall-001".to_string(),
                axis: [[0.0, 0.0], [4.0, 0.0]],
                arc_angle: 0.0,
                thickness: 0.24,
                height: 2.8,
                floor: 0.0,
                reference_offset: 0.12,
                connections: WallConnections::default(),
                locked: false,
                ai_access: AiAccess::Free,
                proposed: None,
            },
            SceneWall {
                entity_id: "wall-003".to_string(),
                axis: [[4.0, 0.0], [4.0, 3.0]],
                arc_angle: 0.0,
                thickness: 0.24,
                height: 2.8,
                floor: 0.0,
                reference_offset: 0.12,
                connections: WallConnections::default(),
                locked: false,
                ai_access: AiAccess::Free,
                proposed: None,
            },
        ],
        "the walls of the ground Storey in plan, without a Reference Side in the middle"
    );
    assert_eq!(
        state.scenes[1]
            .walls
            .iter()
            .map(|wall| wall.entity_id.as_str())
            .collect::<Vec<_>>(),
        ["wall-002"]
    );
}

#[test]
fn the_scene_holds_the_height_derived_from_the_top_storey_of_a_wall_bound_to_one() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    // wall-001 on the ground storey reaches up to 0.5 m below the upper storey at 3.0 m.
    project.write(
        "objects/wall-001/object.json",
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "layerRef": "layer-001",
  "references": { "baseStorey": "storey-ground", "topStorey": "storey-upper" },
  "placement": { "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
  "parameters": { "thickness": 0.24, "topOffset": -0.5 }
}
"#,
    );
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.diagnostics, []);
    let heights: Vec<_> = state.scenes[0]
        .walls
        .iter()
        .map(|wall| (wall.entity_id.as_str(), wall.height))
        .collect();
    assert_eq!(
        heights,
        [("wall-001", 2.5), ("wall-003", 2.8)],
        "wall-001 derives its height from the upper storey, wall-003 keeps its fixed one"
    );
}

#[test]
fn only_a_new_wall_goes_to_the_engine_and_without_a_change_none_does() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    assert_eq!(engine.built_walls(), ["wall-001"]);

    let state = orchestrator
        .create_wall(&wall_from([4.0, 0.0], [4.0, 3.0]))
        .unwrap()
        .state;

    assert_eq!(
        engine.built_walls(),
        ["wall-001", "wall-002"],
        "only the second wall is new"
    );
    assert_eq!(
        scene_walls(&state),
        [("storey-ground", vec!["wall-001", "wall-002"])]
    );

    let blocked = orchestrator
        .create_wall(&wall_from([1.0, 1.0], [1.0, 1.0]))
        .unwrap();
    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert_eq!(orchestrator.project_state(), Ok(state.clone()));
    orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(
        engine.built_walls(),
        ["wall-001", "wall-002"],
        "a blocked change, the project state and opening the open project again change no wall"
    );
}

#[test]
fn a_changed_wall_is_built_again_and_a_deleted_wall_is_forgotten() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([4.0, 0.0], [4.0, 3.0]))
        .unwrap();
    assert_eq!(engine.built_walls(), ["wall-001", "wall-002"]);
    let wall_002 = fs::read_to_string(project.path().join("objects/wall-002/object.json")).unwrap();

    // By hand: wall-001 becomes thicker, wall-002 is deleted.
    project.write(
        "objects/wall-001/object.json",
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json")
            .replace("0.24", "0.3"),
    );
    fs::remove_dir_all(project.path().join("objects/wall-002")).unwrap();
    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(engine.built_walls(), ["wall-001", "wall-002", "wall-001"]);
    assert_eq!(scene_walls(&state), [("storey-ground", vec!["wall-001"])]);

    // wall-002 comes back unchanged, but its mesh was dropped with it.
    project.write("objects/wall-002/object.json", wall_002);
    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(
        engine.built_walls(),
        ["wall-001", "wall-002", "wall-001", "wall-002"]
    );
    assert_eq!(
        scene_walls(&state),
        [("storey-ground", vec!["wall-001", "wall-002"])]
    );
}

#[test]
fn a_wall_whose_reference_side_alone_changes_is_built_again_with_it_and_the_scene_carries_it() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    assert_eq!(engine.built_walls(), ["wall-001"]);
    let wall_001 =
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");

    // By hand: only the Reference Side of wall-001 changes, from none (center) to left.
    project.write(
        "objects/wall-001/object.json",
        wall_001.replace(
            r#""thickness": 0.24"#,
            r#""thickness": 0.24, "referenceSide": "left""#,
        ),
    );
    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(engine.built_walls(), ["wall-001", "wall-001"]);
    // The wall lies right of its axis, below y = 0.
    support::assert_footprint(engine.last_built_footprint(), [0.0, -0.24], [4.0, 0.0]);
    assert_eq!(scene_reference_offsets(&state), [0.0]);

    // And to right.
    project.write(
        "objects/wall-001/object.json",
        wall_001.replace(
            r#""thickness": 0.24"#,
            r#""thickness": 0.24, "referenceSide": "right""#,
        ),
    );
    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(engine.built_walls(), ["wall-001", "wall-001", "wall-001"]);
    support::assert_footprint(engine.last_built_footprint(), [0.0, 0.0], [4.0, 0.24]);
    assert_eq!(scene_reference_offsets(&state), [0.24]);
}

#[test]
fn a_wall_the_engine_rejects_is_a_geometry_hint_and_the_other_walls_still_appear() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::rejecting("wall-002");
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();

    let result = orchestrator
        .create_wall(&wall_from([4.0, 0.0], [4.0, 3.0]))
        .unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "the kernel accepts the wall"
    );
    let state = result.state;
    assert_eq!(state.diagnostics, []);
    assert_eq!(
        state.geometry_hints,
        [GeometryHint {
            entity_id: "wall-002".to_string(),
            message: format!("geometry engine failed for `wall-002`: {REJECTION}"),
        }]
    );
    assert_eq!(scene_walls(&state), [("storey-ground", vec!["wall-001"])]);

    orchestrator.close_project();
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(
        engine.built_walls(),
        ["wall-001", "wall-002", "wall-001", "wall-002"],
        "closing the project forgets its walls"
    );
    assert_eq!(state.geometry_hints.len(), 1);
    assert_eq!(scene_walls(&state), [("storey-ground", vec!["wall-001"])]);
}

#[test]
fn the_scene_holds_one_mesh_per_layer_with_its_surface_and_the_table_of_the_surfaces() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    let scene = &state.scenes[0];
    assert_eq!(
        scene
            .meshes
            .iter()
            .map(|mesh| (
                mesh.entity_id.as_str(),
                mesh.layer_index,
                mesh.surface_id.as_deref()
            ))
            .collect::<Vec<_>>(),
        [
            ("wall-assembly-001", 0, Some("surface-plaster")),
            ("wall-assembly-001", 1, Some("surface-concrete")),
            ("wall-assembly-001", 2, Some("surface-plaster")),
            ("wall-direct-001", 0, Some("surface-plaster")),
            // The slabs of the fixture since #303, each the old 1 × 1 m of concrete.
            ("slab-assembly-001", 0, Some("surface-concrete")),
            ("slab-direct-001", 0, Some("surface-concrete")),
        ],
        "the exterior wall assembly has three layers, the wall with direct thickness one"
    );
    assert_eq!(
        scene
            .walls
            .iter()
            .map(|wall| (wall.entity_id.as_str(), wall.thickness))
            .collect::<Vec<_>>(),
        [("wall-assembly-001", 0.23), ("wall-direct-001", 0.24)],
        "the walls carry their total thickness"
    );
    assert_eq!(
        scene.surfaces,
        [
            SceneSurface {
                id: "surface-plaster".to_string(),
                name: "Putz".to_string(),
                color: "#f5f5f0".to_string(),
                texture: None,
                texture_size: [1.0, 1.0],
                roughness: 0.8,
                metalness: 0.0,
                transparency: 0.0,
                texture_alpha: false,
                emission: None,
            },
            SceneSurface {
                id: "surface-concrete".to_string(),
                name: "Beton".to_string(),
                color: "#a6a6a6".to_string(),
                texture: None,
                texture_size: [1.0, 1.0],
                roughness: 0.9,
                metalness: 0.0,
                transparency: 0.0,
                texture_alpha: false,
                emission: None,
            },
        ],
        "the Surfaces the meshes of the Storey use, in the order of first use"
    );
}

#[test]
fn a_surface_of_the_scene_carries_its_emission_and_whether_it_takes_the_alpha_of_its_texture() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let surfaces = fs::read_to_string(project.path().join("cad/surfaces.json")).unwrap();
    let plaster = r#""roughness": 0.8,"#;
    assert_eq!(surfaces.matches(plaster).count(), 1);
    project.write(
        "cad/surfaces.json",
        surfaces.replace(
            plaster,
            r##""roughness": 0.8, "textureAlpha": true,
      "emission": { "color": "#ffcc00", "strength": 2.5 },"##,
        ),
    );
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.diagnostics, []);
    let surfaces = &state.scenes[0].surfaces;
    assert_eq!(
        surfaces
            .iter()
            .map(|surface| (
                surface.id.as_str(),
                surface.texture_alpha,
                surface.emission.clone()
            ))
            .collect::<Vec<_>>(),
        [
            (
                "surface-plaster",
                true,
                Some(SceneEmission {
                    color: "#ffcc00".to_string(),
                    strength: 2.5
                })
            ),
            ("surface-concrete", false, None),
        ]
    );
    assert_eq!(&state.all_storeys_scene.surfaces, surfaces);
}

#[test]
fn after_a_change_of_a_building_material_only_the_walls_with_it_go_to_the_engine_again() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    assert_eq!(
        engine.built_walls(),
        [
            "wall-assembly-001",
            "wall-assembly-001",
            "wall-assembly-001",
            "wall-direct-001",
            "slab-assembly-001",
            "slab-direct-001"
        ],
        "one solid per layer"
    );
    let materials =
        include_str!("../../../fixtures/valid-thickness-rules/cad/building-materials.json");

    // By hand: concrete, among the walls only in the assembly of wall-assembly-001, gets
    // another priority; both slabs are of concrete (#303).
    project.write(
        "cad/building-materials.json",
        materials.replace(r#""priority": 900"#, r#""priority": 950"#),
    );
    orchestrator.open_project(project.path()).unwrap();

    assert_eq!(
        engine.built_walls()[6..],
        [
            "wall-assembly-001",
            "wall-assembly-001",
            "wall-assembly-001",
            "slab-assembly-001",
            "slab-direct-001"
        ]
    );
}

#[test]
fn the_floor_plan_holds_a_cut_polygon_per_layer_with_the_hatch_and_pens_of_its_material() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    let scene = &state.scenes[0];
    assert_eq!(
        scene
            .cut_polygons
            .iter()
            .map(|polygon| (
                polygon.entity_id.as_str(),
                polygon.layers.clone(),
                polygon.hatch_pattern_id.as_str(),
                polygon.foreground_pen,
                polygon.background_pen,
            ))
            .collect::<Vec<_>>(),
        [
            ("wall-assembly-001", vec![0], "hatch-solid", 1, None),
            ("wall-assembly-001", vec![1], "hatch-diagonal", 1, Some(9)),
            ("wall-assembly-001", vec![2], "hatch-solid", 1, None),
            ("wall-direct-001", vec![0], "hatch-solid", 1, None),
        ],
        "plaster, concrete, plaster and the plaster wall, each with the pens of its material"
    );
    assert_eq!(
        scene.cut_polygons[3],
        SceneCutPolygon {
            entity_id: "wall-direct-001".to_string(),
            layers: vec![0],
            points: vec![[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]],
            hatch_pattern_id: "hatch-solid".to_string(),
            foreground_pen: 1,
            background_pen: None,
            hatch_orientation: SceneHatchOrientation {
                origin: [0.0, 0.0],
                x_axis: [1.0, 0.0],
                y_axis: [0.0, 1.0],
            },
        }
    );
    // The outlines of the walls first, then those of the slabs (#303).
    assert_eq!(
        scene.outlines.get(3),
        Some(&SceneOutline {
            entity_id: "wall-direct-001".to_string(),
            points: vec![[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]],
            pen: 1,
            kind: OutlineKind::Cut,
        }),
        "each cut polygon has its outline in the contour pen, 1 without `cutContourPen`"
    );
    // Four of the walls' cut areas, then one view line of each slab.
    assert_eq!(scene.outlines.len(), 6);
    assert_eq!(
        scene.hatch_patterns,
        [
            SceneHatchPattern {
                id: "hatch-solid".to_string(),
                kind: HatchKind::Solid,
                lines: vec![],
                scale: HatchScale::Paper,
                opacity: 100.0,
            },
            SceneHatchPattern {
                id: "hatch-diagonal".to_string(),
                kind: HatchKind::Lines,
                lines: vec![SceneHatchLine {
                    angle: 45.0,
                    spacing: 2.0,
                    offset: 0.0,
                }],
                scale: HatchScale::Paper,
                opacity: 100.0,
            },
        ],
        "the hatch patterns the cut polygons use, in the order of first use"
    );
    assert_eq!(
        scene.pens,
        [
            ScenePen {
                number: 1,
                color: "#000000".to_string(),
                width: 0.25,
            },
            ScenePen {
                number: 9,
                color: "#ffffff".to_string(),
                width: 0.1,
            },
        ],
        "the pens the floor plan uses, by number"
    );
}

#[test]
fn a_wall_without_building_material_shows_only_its_outline_in_its_contour_pen() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    // Explicitly without Building Material (the standard one is the first of the project).
    let mut wall = wall_from([0.0, 0.0], [4.0, 0.0]);
    wall.parameters.push(ParameterSetting {
        key: "materialRef".to_string(),
        value: None,
    });
    let state = orchestrator.create_wall(&wall).unwrap().state;

    let scene = &state.scenes[0];
    assert_eq!(scene.cut_polygons, []);
    assert_eq!(scene.hatch_patterns, []);
    assert_eq!(
        scene.outlines,
        [SceneOutline {
            entity_id: "wall-001".to_string(),
            points: vec![[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]],
            pen: 1,
            kind: OutlineKind::Cut,
        }]
    );
    assert_eq!(
        scene.pens,
        [ScenePen {
            number: 1,
            color: "#000000".to_string(),
            width: 0.13,
        }],
        "pen 1 of the Pen Set „Standard“ of a new project"
    );

    // By hand: the contour pen becomes 5.
    let path = "objects/wall-001/object.json";
    let record = fs::read_to_string(folder.path().join(path)).unwrap();
    fs::write(
        folder.path().join(path),
        record.replace(r#""cutContourPen": 1"#, r#""cutContourPen": 5"#),
    )
    .unwrap();
    let state = orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(state.scenes[0].outlines[0].pen, 5);
    assert_eq!(state.scenes[0].pens[0].number, 5);
}

#[test]
fn a_new_wall_without_presets_is_the_white_solid_of_the_general_material() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let state = orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap()
        .state;

    let scene = &state.scenes[0];
    assert_eq!(scene.cut_polygons.len(), 1, "the material gives a hatch");
    let polygon = &scene.cut_polygons[0];
    assert_eq!(polygon.entity_id, "wall-001");
    assert_eq!(polygon.hatch_pattern_id, "hatch-007", "Vollfläche weiß");
    assert_eq!(polygon.foreground_pen, 9, "the white pen of „Standard“");
    assert_eq!(polygon.background_pen, None);
    assert_eq!(scene.hatch_patterns[0].kind, HatchKind::Solid);
    assert_eq!(scene.outlines[0].pen, 1, "contour pen 1");
}

#[test]
fn at_an_l_corner_concrete_runs_through_against_the_general_material() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();

    let result = orchestrator
        .create_wall(&NewWall {
            parameters: vec![
                ParameterSetting {
                    key: "materialRef".to_string(),
                    value: Some(ParameterValue::Text("material-001".to_string())),
                },
                ParameterSetting {
                    key: "height".to_string(),
                    value: Some(ParameterValue::Number(2.8)),
                },
                ParameterSetting {
                    key: "thickness".to_string(),
                    value: Some(ParameterValue::Number(0.24)),
                },
            ],
            connections: WallConnections {
                start: vec![WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                }],
                end: Vec::new(),
                ..WallConnections::default()
            },
            ..wall_from([4.0, 0.0], [4.0, 3.0])
        })
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted, "{:?}", result.report);
    let outline_of = |entity_id: &str| -> Vec<[f64; 2]> {
        result.state.scenes[0]
            .outlines
            .iter()
            .find(|outline| outline.entity_id == entity_id)
            .expect("the wall should have an outline")
            .points
            .iter()
            .map(|[x, y]| [(x * 1e6).round() / 1e6, (y * 1e6).round() / 1e6])
            .collect()
    };
    assert_eq!(
        outline_of("wall-002"),
        [[4.12, -0.12], [4.12, 3.0], [3.88, 3.0], [3.88, -0.12]],
        "the concrete wall keeps its full end"
    );
    assert_eq!(
        outline_of("wall-001"),
        [[0.0, -0.12], [3.88, -0.12], [3.88, 0.12], [0.0, 0.12]],
        "the wall of the general material stops at the concrete"
    );
}

#[test]
fn a_wall_below_the_cut_plane_shows_view_lines_and_one_above_it_nothing_in_plan() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let wall_001 =
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");

    // By hand: wall-001 is 1.0 m high, below the cut plane 1.10 m above the Storey.
    project.write(
        "objects/wall-001/object.json",
        wall_001.replace(r#""height": 2.8"#, r#""height": 1.0"#),
    );
    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.scenes[0].cut_polygons, []);
    assert_eq!(
        state.scenes[0].outlines,
        [SceneOutline {
            entity_id: "wall-001".to_string(),
            points: vec![[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]],
            pen: 1,
            kind: OutlineKind::View,
        }]
    );

    // By hand: wall-001 starts 2.0 m above the Storey.
    project.write(
        "objects/wall-001/object.json",
        wall_001.replace("0.0]", "2.0]"),
    );
    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.scenes[0].outlines, []);
    assert_eq!(
        scene_walls(&state),
        [("storey-ground", vec!["wall-001"])],
        "the wall keeps its mesh for 3D"
    );
}

#[test]
fn the_scene_of_all_storeys_holds_the_meshes_of_every_storey_at_their_elevation() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    let scene = &state.all_storeys_scene;
    assert_eq!(
        scene
            .meshes
            .iter()
            .map(|mesh| mesh.entity_id.as_str())
            .collect::<Vec<_>>(),
        ["wall-001", "wall-002", "wall-003"],
        "the walls of both Storeys, in the order of the project's 3D Objects"
    );
    assert_eq!(
        geometry_of(&orchestrator.mesh_store(), &scene.meshes[1]).positions[2],
        3.0,
        "wall-002 stands on the upper Storey, 3 m up"
    );
    assert_eq!(scene.meshes[0], state.scenes[0].meshes[0]);
    assert_eq!(scene.surfaces, []);
}

#[test]
fn the_scene_of_all_storeys_holds_one_mesh_per_layer_and_the_table_of_the_surfaces() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    let scene = &state.all_storeys_scene;
    assert_eq!(
        scene
            .meshes
            .iter()
            .map(|mesh| (
                mesh.entity_id.as_str(),
                mesh.layer_index,
                mesh.surface_id.as_deref()
            ))
            .collect::<Vec<_>>(),
        [
            ("wall-assembly-001", 0, Some("surface-plaster")),
            ("wall-assembly-001", 1, Some("surface-concrete")),
            ("wall-assembly-001", 2, Some("surface-plaster")),
            ("wall-direct-001", 0, Some("surface-plaster")),
            // The slabs of the fixture since #303, each the old 1 × 1 m of concrete.
            ("slab-assembly-001", 0, Some("surface-concrete")),
            ("slab-direct-001", 0, Some("surface-concrete")),
        ]
    );
    assert_eq!(
        scene
            .surfaces
            .iter()
            .map(|surface| (surface.id.as_str(), surface.color.as_str()))
            .collect::<Vec<_>>(),
        [
            ("surface-plaster", "#f5f5f0"),
            ("surface-concrete", "#a6a6a6")
        ],
        "the Surfaces the meshes use, each once, in the order of first use"
    );
}

#[test]
fn an_arc_wall_carries_its_arc_angle_and_its_plan_outline_follows_the_arc() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let path = project.path().join("objects/wall-001/object.json");
    let record = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        record.replace(
            r#""coordinateFrame": "project","#,
            r#""coordinateFrame": "project", "arcAngle": 90,"#,
        ),
    )
    .unwrap();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.diagnostics, []);
    let wall = &state.scenes[0].walls[0];
    assert_eq!(
        (wall.entity_id.as_str(), wall.arc_angle),
        ("wall-001", 90.0)
    );
    let outline = state.scenes[0]
        .outlines
        .iter()
        .find(|outline| outline.entity_id == "wall-001")
        .expect("the cut plane cuts wall-001");
    // A quarter circle of radius 2√2 around (2, −2) bulging to +y: the left face is 0.12
    // outside it, its apex 2√2 − 2 + 0.12 above the axis; the arcs are split into chords
    // no farther than 1 mm from them.
    assert!(outline.points.len() > 20, "{:?}", outline.points);
    let top = outline
        .points
        .iter()
        .map(|point| point[1])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((top - (8f64.sqrt() - 2.0 + 0.12)).abs() <= 0.001, "{top}");
}

#[test]
fn walls_connected_at_an_l_corner_are_cut_on_it_and_a_change_of_one_builds_both_again() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    // wall-001 runs along x to (4, 0), 0.24 thick around its axis; wall-002 turns left
    // there.
    let result = orchestrator
        .create_wall(&NewWall {
            connections: WallConnections {
                start: vec![WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                }],
                end: Vec::new(),
                ..WallConnections::default()
            },
            ..wall_from([4.0, 0.0], [4.0, 3.0])
        })
        .unwrap();
    assert_eq!(result.status, ChangeStatus::Accepted, "{:?}", result.report);
    let outline_of = |state: &ProjectState, entity_id: &str| -> Vec<[f64; 2]> {
        state.scenes[0]
            .outlines
            .iter()
            .find(|outline| outline.entity_id == entity_id)
            .expect("the wall should have an outline")
            .points
            .iter()
            .map(|[x, y]| [(x * 1e6).round() / 1e6, (y * 1e6).round() / 1e6])
            .collect()
    };
    // The two walls meet on the mitre from (3.88, 0.12) to (4.12, -0.12).
    assert_eq!(
        outline_of(&result.state, "wall-001"),
        [[0.0, -0.12], [4.12, -0.12], [3.88, 0.12], [0.0, 0.12]]
    );
    assert_eq!(
        outline_of(&result.state, "wall-002"),
        [[4.12, -0.12], [4.12, 3.0], [3.88, 3.0], [3.88, 0.12]]
    );
    let built = engine.built_walls().len();

    // By hand: wall-002 becomes thicker; the corner of wall-001 changes with it.
    let wall_002 = fs::read_to_string(project.path().join("objects/wall-002/object.json")).unwrap();
    project.write(
        "objects/wall-002/object.json",
        wall_002.replace("0.24", "0.3"),
    );
    let state = orchestrator.open_project(project.path()).unwrap();

    let mut rebuilt = engine.built_walls()[built..].to_vec();
    rebuilt.sort();
    assert_eq!(rebuilt, ["wall-001", "wall-002"]);
    assert_eq!(
        outline_of(&state, "wall-001"),
        [[0.0, -0.12], [4.15, -0.12], [3.85, 0.12], [0.0, 0.12]]
    );
}

#[test]
fn a_wall_is_not_cut_against_a_partner_on_a_storey_the_project_lacks() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let connected = orchestrator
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
    assert_eq!(connected.status, ChangeStatus::Accepted);
    // By hand: wall-002 stands on a Storey that does not exist, so no scene shows it.
    let path = "objects/wall-002/object.json";
    let wall_002 = fs::read_to_string(project.path().join(path)).unwrap();
    assert!(wall_002.contains("storey-ground"));
    project.write(path, wall_002.replace("storey-ground", "storey-missing"));

    let state = orchestrator.open_project(project.path()).unwrap();

    let outlines: Vec<_> = state.scenes[0]
        .outlines
        .iter()
        .map(|outline| (outline.entity_id.as_str(), outline.points.clone()))
        .collect();
    assert_eq!(
        outlines,
        [(
            "wall-001",
            vec![[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]]
        )]
    );
}

#[test]
fn the_meshes_of_a_wall_on_a_wireframe_layer_are_wireframe_and_switching_builds_no_wall() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    // wall-002 on the upper Storey lies on the Layer „Möbel“, shown as wireframe.
    project.write(
        "cad/layers.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true },
    { "id": "layer-002", "name": "Möbel", "visible": true, "wireframe": true }
  ]
}
"#,
    );
    let wall_002 = fs::read_to_string(project.path().join("objects/wall-002/object.json")).unwrap();
    project.write(
        "objects/wall-002/object.json",
        wall_002.replace("layer-001", "layer-002"),
    );
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let wireframe = |state: &ProjectState| -> Vec<(String, bool)> {
        state
            .all_storeys_scene
            .meshes
            .iter()
            .chain(state.scenes.iter().flat_map(|scene| &scene.meshes))
            .map(|mesh| (mesh.entity_id.clone(), mesh.wireframe))
            .collect()
    };
    let plans = |state: &ProjectState| -> Vec<(Vec<SceneCutPolygon>, Vec<SceneOutline>)> {
        state
            .scenes
            .iter()
            .map(|scene| (scene.cut_polygons.clone(), scene.outlines.clone()))
            .collect()
    };

    let opened = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(opened.diagnostics, []);
    let wall = |id: &str, wireframe: bool| (id.to_string(), wireframe);
    assert_eq!(
        wireframe(&opened),
        [
            // The scene of all Storeys, then the ground and the upper Storey.
            wall("wall-001", false),
            wall("wall-002", true),
            wall("wall-003", false),
            wall("wall-001", false),
            wall("wall-003", false),
            wall("wall-002", true),
        ]
    );
    let built = engine.built_walls();

    let changed = orchestrator
        .change_cad_attributes(&[
            CadAttributeEdit::Change {
                id: "layer-001".to_string(),
                settings: vec![ParameterSetting {
                    key: "wireframe".to_string(),
                    value: Some(ParameterValue::Switch(true)),
                }],
            },
            CadAttributeEdit::Change {
                id: "layer-002".to_string(),
                settings: vec![ParameterSetting {
                    key: "wireframe".to_string(),
                    value: Some(ParameterValue::Switch(false)),
                }],
            },
        ])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(
        wireframe(&changed.state),
        [
            wall("wall-001", true),
            wall("wall-002", false),
            wall("wall-003", true),
            wall("wall-001", true),
            wall("wall-003", true),
            wall("wall-002", false),
        ]
    );
    assert_eq!(
        engine.built_walls(),
        built,
        "switching the wireframe sends no wall to the engine"
    );
    assert_eq!(
        plans(&changed.state),
        plans(&opened),
        "the floor plan stays as it is"
    );
}

/// Where the reference line lies in each wall in the scene of the first Storey, from its
/// left face, in order.
fn scene_reference_offsets(state: &ProjectState) -> Vec<f64> {
    state.scenes[0]
        .walls
        .iter()
        .map(|wall| wall.reference_offset)
        .collect()
}

#[test]
fn the_floor_plan_holds_the_lines_of_each_wall_by_kind_and_layer_in_its_contour_pen() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    // wall-assembly-001: plaster, concrete, plaster with free ends; wall-direct-001: one
    // layer of plaster.
    let lines = &state.scenes[0].lines;
    let mut kinds: Vec<(&str, String)> = lines
        .iter()
        .map(|line| {
            (
                line.entity_id.as_str(),
                format!("{:?} {:?}", line.kind, line.layer),
            )
        })
        .collect();
    kinds.sort();
    let of = |id, kinds: &[&str]| -> Vec<(&str, String)> {
        kinds.iter().map(|kind| (id, kind.to_string())).collect()
    };
    let mut expected = of(
        "wall-assembly-001",
        &[
            "Contour None",
            "Contour None",
            "Boundary Some(0)",
            "Boundary Some(1)",
            "End Some(0)",
            "End Some(0)",
            "End Some(1)",
            "End Some(1)",
            "End Some(2)",
            "End Some(2)",
        ],
    );
    expected.extend(of(
        "wall-direct-001",
        &["Contour None", "Contour None", "End Some(0)", "End Some(0)"],
    ));
    // The slabs of the fixture since #303, below the cut plane.
    expected.extend(of("slab-assembly-001", &["View None"]));
    expected.extend(of("slab-direct-001", &["View None"]));
    expected.sort();
    assert_eq!(kinds, expected);

    let line = |points: Vec<[f64; 2]>, kind, layer| SceneLine {
        entity_id: "wall-direct-001".to_string(),
        points,
        pen: 1,
        kind,
        layer,
        line_type: None,
    };
    let mut direct: Vec<SceneLine> = lines
        .iter()
        .filter(|line| line.entity_id == "wall-direct-001")
        .cloned()
        .collect();
    direct.sort_by(|a, b| a.points.partial_cmp(&b.points).unwrap());
    assert_eq!(
        direct,
        [
            line(vec![[0.0, -0.12], [0.0, 0.12]], LineKind::End, Some(0)),
            line(vec![[0.0, -0.12], [4.0, -0.12]], LineKind::Contour, None),
            line(vec![[0.0, 0.12], [4.0, 0.12]], LineKind::Contour, None),
            line(vec![[4.0, -0.12], [4.0, 0.12]], LineKind::End, Some(0)),
        ],
        "each line in the contour pen, 1 without `cutContourPen`"
    );
}

#[test]
fn a_wall_below_the_cut_plane_shows_its_view_line_closed() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let wall_001 =
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");

    // By hand: wall-001 is 1.0 m high, below the cut plane 1.10 m above the Storey.
    project.write(
        "objects/wall-001/object.json",
        wall_001.replace(r#""height": 2.8"#, r#""height": 1.0"#),
    );
    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(
        state.scenes[0].lines,
        [SceneLine {
            entity_id: "wall-001".to_string(),
            points: vec![
                [0.0, -0.12],
                [4.0, -0.12],
                [4.0, 0.12],
                [0.0, 0.12],
                [0.0, -0.12]
            ],
            pen: 1,
            kind: LineKind::View,
            layer: None,
            line_type: None,
        }]
    );
}

#[test]
fn a_wall_standing_in_a_slab_of_concrete_shows_its_cut_layer_and_is_built_again_with_the_slab() {
    // #316: a slab of concrete, 0.25 m thick, its top raised to 0.1 m, and a wall of the
    // general material whose foot lies in it.
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(project.path()).unwrap();
    let outline = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
        .map(|point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .to_vec();
    let slab = orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline,
            parameters: vec![
                ParameterSetting::number("thickness", 0.25),
                ParameterSetting {
                    key: "materialRef".to_string(),
                    value: Some(ParameterValue::Text("material-001".to_string())),
                },
                ParameterSetting::number("baseOffset", 0.1),
            ],
        })
        .unwrap();
    assert_eq!(slab.status, ChangeStatus::Accepted, "{:?}", slab.report);

    let result = orchestrator
        .create_wall(&wall_from([0.5, 1.0], [3.5, 1.0]))
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted, "{:?}", result.report);
    let store = orchestrator.mesh_store();
    let face_names = |state: &ProjectState, entity_id: &str| -> Vec<String> {
        state.scenes[0]
            .meshes
            .iter()
            .filter(|mesh| mesh.entity_id == entity_id)
            .flat_map(|mesh| geometry_of(&store, mesh).groups.clone())
            .map(|group| group.name)
            .collect()
    };
    let notch = "notch".to_string();
    assert!(
        face_names(&result.state, "wall-001").contains(&notch),
        "the wall is cut by the concrete: {:?}",
        face_names(&result.state, "wall-001")
    );
    assert!(
        !face_names(&result.state, "slab-001").contains(&notch),
        "the concrete runs through: {:?}",
        face_names(&result.state, "slab-001")
    );
    let built = engine.built_walls().len();

    // By hand: the slab gets thicker; the wall it cuts is built again with it.
    let slab_001 = fs::read_to_string(project.path().join("objects/slab-001/object.json")).unwrap();
    assert_eq!(slab_001.matches("0.25").count(), 1, "{slab_001}");
    project.write(
        "objects/slab-001/object.json",
        slab_001.replace("0.25", "0.3"),
    );
    orchestrator.open_project(project.path()).unwrap();

    let mut rebuilt = engine.built_walls()[built..].to_vec();
    rebuilt.dedup();
    assert_eq!(rebuilt, ["wall-001", "slab-001"]);
}

#[test]
fn a_door_measured_from_the_slab_below_it_moves_in_the_scene_when_the_slab_changes() {
    // #348: a slab 0.25 m thick, its top raised to 0.1 m, a wall standing in it and a new door
    // with the Werkzeug-Voreinstellungen, which measure its threshold from the top of the slab.
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(project.path()).unwrap();
    let outline = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
        .map(|point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .to_vec();
    let slab = orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline,
            parameters: vec![
                ParameterSetting::number("thickness", 0.25),
                ParameterSetting::number("baseOffset", 0.1),
            ],
        })
        .unwrap();
    assert_eq!(slab.status, ChangeStatus::Accepted, "{:?}", slab.report);
    orchestrator
        .create_wall(&wall_from([0.5, 1.0], [3.5, 1.0]))
        .unwrap();
    let presets = orchestrator.tool_presets("door").unwrap();
    let door = orchestrator
        .create_door(&NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 1.5,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: presets,
        })
        .unwrap();
    assert_eq!(door.status, ChangeStatus::Accepted, "{:?}", door.report);
    let edges = |state: &ProjectState| -> Vec<[f64; 2]> {
        state.scenes[0]
            .openings
            .iter()
            .flatten()
            .map(|opening| [opening.bottom, opening.top])
            .collect()
    };
    assert_eq!(edges(&door.state), [[0.1, 2.2]]);

    let raised = orchestrator
        .change_object_parameters(
            &["slab-001".to_string()],
            &[ParameterSetting::number("baseOffset", 0.15)],
        )
        .unwrap();

    assert_eq!(raised.status, ChangeStatus::Accepted, "{:?}", raised.report);
    assert_eq!(edges(&raised.state), [[0.15, 2.25]]);
}
