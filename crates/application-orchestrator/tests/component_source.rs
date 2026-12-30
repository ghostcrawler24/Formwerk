//! A component kind beside the wall in the scene, at Seam B (ADR 0001): a fake Bauteil-Quelle
//! gives the scene its bodies and its pieces of the floor plan through the same interface as
//! the wall (#266), and the mesh cache keeps its bodies under the key it names.

use std::sync::{Arc, Mutex};

use application_orchestrator::{
    AiAccess, ComponentMesh, ComponentSource, GeometryHint, LineKind, MeshGeometry, OutlineKind,
    PlanAttributes, PlanPieces, SceneCutPolygon, SceneFaceGroup, SceneHatchOrientation, SceneLine,
    SceneMesh, SceneOutline, ScenePen,
};
use geometry::GeometryEngine;
use project_kernel::ProjectSnapshot;

mod support;
use support::{FakeEngine, UserDataFolder, geometry_of, orchestrator_with};

/// What the fake slabs record, shared by all clones.
#[derive(Clone, Default)]
struct Record {
    /// The cache key every fake slab names.
    cache_key: Arc<Mutex<String>>,
    /// The IDs of the slabs whose bodies the scene asked for, in order.
    built: Arc<Mutex<Vec<String>>>,
    /// The heights of the cut planes the scene asked for pieces of the floor plan at.
    cut_heights: Arc<Mutex<Vec<f64>>>,
}

/// A component that is not a wall: a slab with one triangle as its body and a square cut
/// at every cut plane.
struct FakeSlab {
    entity_id: String,
    base_storey: String,
    cache_key: String,
    record: Record,
}

impl FakeSlab {
    fn new(entity_id: &str, base_storey: &str, record: &Record) -> Self {
        Self {
            entity_id: entity_id.to_string(),
            base_storey: base_storey.to_string(),
            cache_key: format!("{entity_id}:{}", record.cache_key.lock().unwrap()),
            record: record.clone(),
        }
    }
}

const SQUARE: [[f64; 2]; 4] = [[10.0, 0.0], [12.0, 0.0], [12.0, 2.0], [10.0, 2.0]];

impl ComponentSource for FakeSlab {
    fn entity_id(&self) -> &str {
        &self.entity_id
    }

    fn base_storey(&self) -> &str {
        &self.base_storey
    }

    fn cache_key(&self) -> &str {
        &self.cache_key
    }

    fn bodies(&self, _engine: &dyn GeometryEngine) -> Result<Vec<ComponentMesh>, GeometryHint> {
        self.record
            .built
            .lock()
            .unwrap()
            .push(self.entity_id.clone());
        Ok(vec![ComponentMesh {
            surface_id: Some("surface-concrete".to_string()),
            geometry: slab_geometry(),
        }])
    }

    fn plan_pieces(&self, cut_z: f64, _attributes: &PlanAttributes) -> PlanPieces {
        self.record.cut_heights.lock().unwrap().push(cut_z);
        let mut closed = SQUARE.to_vec();
        closed.push(SQUARE[0]);
        PlanPieces {
            cut_polygons: vec![SceneCutPolygon {
                entity_id: self.entity_id.clone(),
                layers: vec![0],
                points: SQUARE.to_vec(),
                hatch_pattern_id: "hatch-diagonal".to_string(),
                foreground_pen: 1,
                background_pen: Some(9),
                hatch_orientation: SceneHatchOrientation {
                    origin: [0.0, 0.0],
                    x_axis: [1.0, 0.0],
                    y_axis: [0.0, 1.0],
                },
            }],
            outlines: vec![SceneOutline {
                entity_id: self.entity_id.clone(),
                points: SQUARE.to_vec(),
                pen: 5,
                kind: OutlineKind::Cut,
            }],
            lines: vec![SceneLine {
                entity_id: self.entity_id.clone(),
                points: closed,
                pen: 5,
                kind: LineKind::Contour,
                layer: None,
                line_type: None,
            }],
            symbols: Vec::new(),
            areas: Vec::new(),
        }
    }
}

/// The geometry of a fake slab: a triangle with the Surface of concrete.
fn slab_geometry() -> MeshGeometry {
    MeshGeometry {
        positions: vec![10.0, 0.0, 0.0, 12.0, 0.0, 0.0, 12.0, 2.0, 0.0],
        normals: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
        indices: vec![0, 1, 2],
        groups: vec![SceneFaceGroup {
            name: "top".to_string(),
            start: 0,
            count: 3,
            surface_id: Some("surface-concrete".to_string()),
        }],
        edges: vec![10.0, 0.0, 0.0, 12.0, 0.0, 0.0],
    }
}

/// The one mesh of a fake slab under the Mesh Key `mesh_key`.
fn slab_mesh(entity_id: &str, mesh_key: &str) -> SceneMesh {
    SceneMesh {
        entity_id: entity_id.to_string(),
        mesh_key: mesh_key.to_string(),
        layer_index: 0,
        surface_id: Some("surface-concrete".to_string()),
        wireframe: false,
        locked: false,
        ai_access: AiAccess::Free,
        proposed: None,
    }
}

/// The sources of the fake slabs: `slab-fake-001` on the ground Storey of the fixture and
/// `slab-fake-002` on a Storey the project does not have.
fn fake_slabs(record: Record) -> impl Fn(&ProjectSnapshot) -> Vec<Box<dyn ComponentSource>> {
    move |_snapshot| {
        vec![
            Box::new(FakeSlab::new("slab-fake-001", "storey-ground", &record)),
            Box::new(FakeSlab::new("slab-fake-002", "storey-missing", &record)),
        ]
    }
}

#[test]
fn a_component_source_beside_the_wall_gives_the_scene_its_bodies_and_its_floor_plan() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let record = Record::default();
    orchestrator.add_component_sources(fake_slabs(record.clone()));

    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.diagnostics, []);
    assert_eq!(
        *record.built.lock().unwrap(),
        ["slab-fake-001"],
        "only the slab on a Storey of the project is built"
    );
    assert_eq!(
        *record.cut_heights.lock().unwrap(),
        [1.1],
        "the floor plan of the ground Storey cuts 1.10 m above its elevation"
    );
    let scene = &state.scenes[0];
    assert_eq!(
        scene
            .meshes
            .iter()
            .map(|mesh| mesh.entity_id.as_str())
            .collect::<Vec<_>>(),
        [
            "wall-assembly-001",
            "wall-assembly-001",
            "wall-assembly-001",
            "wall-direct-001",
            "slab-assembly-001",
            "slab-direct-001",
            "slab-fake-001",
        ],
        "the slabs' bodies after the walls' layers (the two slabs of the fixture since #303)"
    );
    let mesh_key = &scene.meshes[6].mesh_key;
    assert_eq!(scene.meshes[6], slab_mesh("slab-fake-001", mesh_key));
    assert_eq!(
        *geometry_of(&orchestrator.mesh_store(), &scene.meshes[6]),
        slab_geometry()
    );
    assert!(
        scene
            .surfaces
            .iter()
            .any(|surface| surface.id == "surface-concrete"),
        "the table of the Surfaces holds the slab's"
    );
    assert_eq!(
        scene
            .walls
            .iter()
            .map(|wall| wall.entity_id.as_str())
            .collect::<Vec<_>>(),
        ["wall-assembly-001", "wall-direct-001"],
        "the slab is no wall of the scene"
    );
    assert_eq!(
        scene.cut_polygons.last().map(|polygon| (
            polygon.entity_id.as_str(),
            polygon.points.clone(),
            polygon.hatch_pattern_id.as_str()
        )),
        Some(("slab-fake-001", SQUARE.to_vec(), "hatch-diagonal"))
    );
    assert_eq!(
        scene
            .outlines
            .last()
            .map(|outline| (outline.entity_id.as_str(), outline.pen)),
        Some(("slab-fake-001", 5))
    );
    assert_eq!(
        scene
            .lines
            .last()
            .map(|line| (line.entity_id.as_str(), line.kind)),
        Some(("slab-fake-001", LineKind::Contour))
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
                number: 5,
                color: "#000000".to_string(),
                width: 0.5,
            },
            ScenePen {
                number: 9,
                color: "#ffffff".to_string(),
                width: 0.1,
            },
        ],
        "the table of the pens holds the slab's pen 5 beside those of the walls"
    );
    assert_eq!(
        state.all_storeys_scene.meshes.last(),
        Some(&slab_mesh("slab-fake-001", mesh_key)),
        "the 3D view shows the slab too"
    );
}

#[test]
fn the_mesh_cache_builds_a_component_source_again_only_under_a_new_cache_key() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let record = Record::default();
    *record.cache_key.lock().unwrap() = "first".to_string();
    orchestrator.add_component_sources(fake_slabs(record.clone()));
    orchestrator.open_project(project.path()).unwrap();

    let first = orchestrator.open_project(project.path()).unwrap();
    assert_eq!(
        *record.built.lock().unwrap(),
        ["slab-fake-001"],
        "under the same key the slab's body comes from memory"
    );

    *record.cache_key.lock().unwrap() = "second".to_string();
    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(
        *record.built.lock().unwrap(),
        ["slab-fake-001", "slab-fake-001"],
        "under a new key it is built again"
    );
    let [before, after] =
        [&first, &state].map(|state| state.scenes[0].meshes.last().expect("the slab is shown"));
    assert_ne!(
        after.mesh_key, before.mesh_key,
        "and has another Mesh Key (#618)"
    );
    assert_eq!(*after, slab_mesh("slab-fake-001", &after.mesh_key));
}
