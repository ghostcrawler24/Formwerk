//! The mesh cache and the scenes built with it: the bodies of each component in memory under
//! its cache key, and from them the scene of each Storey and of all Storeys together.

use std::collections::{HashMap, HashSet};

use geometry::{CUT_PLANE_HEIGHT, GeometryEngine};
use project_kernel::{
    ProjectSnapshot, WallParameters, derive_surfaces, derive_wall_parameters,
    objects_locked_for_ai, objects_on_hidden_layers, objects_on_locked_layers,
    objects_on_wireframe_layers,
};

use super::plan::PlanAttributes;
use super::source::{ComponentSource, ComponentSources};
use super::types::{
    AllStoreysScene, GeometryHint, SceneMesh, SceneSurface, SceneWall, StoreyScene,
};
use super::wall::WallSource;
use crate::plan_pen_sets::PlanPenSets;

/// The scenes of a loaded project and its geometry hints.
pub(crate) struct ProjectScenes {
    /// One scene per Storey, in the order of the project's Storeys.
    pub(crate) per_storey: Vec<StoreyScene>,
    /// The scene of all Storeys together, for the 3D view.
    pub(crate) all_storeys: AllStoreysScene,
    /// The components the engine rejected, in the order of the project's walls and then of
    /// the other components.
    pub(crate) geometry_hints: Vec<GeometryHint>,
}

/// The bodies of each component in memory, or the hint why they could not be built, under
/// the component's cache key.
#[derive(Default)]
pub(crate) struct MeshCache {
    built: HashMap<String, Result<Vec<SceneMesh>, GeometryHint>>,
}

impl MeshCache {
    /// The scenes and geometry hints of `snapshot`: its walls, then the components of the
    /// kinds among `sources`. Only components whose Base Storey is a Storey of the project
    /// and whose Layer is shown are built, and only those with a new cache key go to the
    /// engine; a rejection is kept like a mesh until the component changes. Components
    /// that no longer exist or have changed leave the memory. The floor plan of each Storey
    /// is drawn with the Pen Set `pen_sets` give it (#185).
    pub(crate) fn scenes(
        &mut self,
        engine: &dyn GeometryEngine,
        snapshot: &ProjectSnapshot,
        pen_sets: &PlanPenSets,
        sources: &ComponentSources,
    ) -> ProjectScenes {
        let storeys = snapshot.storeys();
        let on_a_storey =
            |base_storey: &str| storeys.iter().any(|storey| storey.id() == base_storey);
        let hidden = objects_on_hidden_layers(snapshot);
        // Corners join with every wall on a Storey; whether a hidden partner is cut against
        // is the kernel's intersected connections (#173), not this filter.
        let all_walls: Vec<WallParameters> = derive_wall_parameters(snapshot)
            .into_iter()
            .filter(|wall| on_a_storey(wall.base_storey()))
            .collect();
        let walls: Vec<&WallParameters> = all_walls
            .iter()
            .filter(|wall| !hidden.contains(wall.entity_id()))
            .collect();
        let wall_sources: Vec<WallSource> = walls
            .iter()
            .map(|wall| WallSource::new(wall, &all_walls))
            .collect();
        let others = sources.of(snapshot);
        let components: Vec<&dyn ComponentSource> = wall_sources
            .iter()
            .map(|wall| wall as &dyn ComponentSource)
            .chain(
                others
                    .iter()
                    .map(Box::as_ref)
                    .filter(|component| on_a_storey(component.base_storey()))
                    .filter(|component| !hidden.contains(component.entity_id())),
            )
            .collect();

        let current_keys: HashSet<&str> = components
            .iter()
            .map(|component| component.cache_key())
            .collect();
        self.built
            .retain(|key, _| current_keys.contains(key.as_str()));
        for component in &components {
            self.built
                .entry(component.cache_key().to_string())
                .or_insert_with(|| component.bodies(engine));
        }

        let built = |component: &dyn ComponentSource| &self.built[component.cache_key()];
        // From the Layers as they are now, not from the cache (#171, #172).
        let wireframe = objects_on_wireframe_layers(snapshot);
        let locked = objects_on_locked_layers(snapshot);
        let locked_for_ai = objects_locked_for_ai(snapshot);
        let on_storey = |storey_id: &str| -> Vec<&dyn ComponentSource> {
            components
                .iter()
                .copied()
                .filter(|component| component.base_storey() == storey_id)
                .collect()
        };
        let meshes_of = |components: &[&dyn ComponentSource]| -> Vec<SceneMesh> {
            components
                .iter()
                .filter_map(|component| built(*component).as_ref().ok())
                .flatten()
                .map(|mesh| {
                    mesh.as_shown(&wireframe)
                        .with_lock(&locked)
                        .with_ai_access(&locked_for_ai)
                })
                .collect()
        };
        let surfaces = derive_surfaces(snapshot);
        let all_meshes = meshes_of(&components);
        ProjectScenes {
            per_storey: storeys
                .iter()
                .map(|storey| {
                    let of_storey = on_storey(storey.id());
                    let meshes = meshes_of(&of_storey);
                    let shown: Vec<&dyn ComponentSource> = of_storey
                        .into_iter()
                        .filter(|component| built(*component).is_ok())
                        .collect();
                    // With the pens of the Pen Set of the Storey's floor plan (#185).
                    let pen_set_id = pen_sets.of(snapshot, storey.id());
                    let plan = PlanAttributes::of(snapshot, pen_set_id)
                        .plan(&shown, storey.elevation() + CUT_PLANE_HEIGHT);
                    StoreyScene {
                        pen_set_id: pen_set_id.map(str::to_string),
                        cut_polygons: plan.cut_polygons,
                        outlines: plan.outlines,
                        hatch_patterns: plan.hatch_patterns,
                        pens: plan.pens,
                        lines: plan.lines,
                        line_types: plan.line_types,
                        storey_id: storey.id().to_string(),
                        surfaces: surfaces_of(&meshes, &surfaces),
                        walls: walls
                            .iter()
                            .filter(|wall| wall.base_storey() == storey.id())
                            .map(|wall| {
                                SceneWall::from(*wall)
                                    .with_lock(&locked)
                                    .with_ai_access(&locked_for_ai)
                            })
                            .collect(),
                        meshes,
                    }
                })
                .collect(),
            all_storeys: AllStoreysScene {
                surfaces: surfaces_of(&all_meshes, &surfaces),
                meshes: all_meshes,
            },
            geometry_hints: components
                .iter()
                .filter_map(|component| built(*component).as_ref().err().cloned())
                .collect(),
        }
    }

    /// Forgets every component, e.g. when the project is closed.
    pub(crate) fn clear(&mut self) {
        self.built.clear();
    }
}

/// The Surfaces among `surfaces` that `meshes` and their groups name, each once, in the
/// order of their first mesh.
fn surfaces_of(meshes: &[SceneMesh], surfaces: &[project_kernel::Surface]) -> Vec<SceneSurface> {
    let mut used: Vec<&str> = Vec::new();
    let named = meshes.iter().flat_map(|mesh| {
        mesh.surface_id.iter().chain(
            mesh.groups
                .iter()
                .filter_map(|group| group.surface_id.as_ref()),
        )
    });
    for surface in named.map(String::as_str) {
        if !used.contains(&surface) {
            used.push(surface);
        }
    }
    used.iter()
        .filter_map(|id| surfaces.iter().find(|surface| surface.id() == *id))
        .map(SceneSurface::from)
        .collect()
}
