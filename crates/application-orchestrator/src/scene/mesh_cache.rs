//! The mesh cache and the scenes built with it: the bodies of each component in memory under
//! its cache key, beside them the pieces of its floor plan (`plan_cache.rs`), and from them the
//! scene of each Storey and of all Storeys together.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use geometry::CUT_PLANE_HEIGHT;
use project_kernel::{
    DerivedModel, ProjectSnapshot, Storey, colors_by_renovation_status, derive_surfaces,
    objects_locked_for_ai, objects_on_hidden_layers, objects_on_layers_hidden_in,
    objects_on_locked_layers, objects_on_wireframe_layers,
};

use super::mesh_store::{KeptMesh, SceneGeometry};
use super::plan::{PlanAttributes, renovation_colors};
use super::plan_cache::PlanCache;
use super::source::ComponentSource;
use super::types::{AllStoreysScene, GeometryHint, SceneMesh, SceneSurface, StoreyScene};
use crate::AiAccess;
use crate::profile::Stage;
use crate::progress::Progress;
use crate::state_scene::StatePainter;

/// The scenes of a loaded project and its geometry hints.
pub(crate) struct ProjectScenes {
    /// One scene per Storey, in the order of the project's Storeys.
    pub(crate) per_storey: Vec<StoreyScene>,
    /// The scene of all Storeys together, for the 3D view.
    pub(crate) all_storeys: AllStoreysScene,
    /// The components the engine rejected, in the order of the project's walls and then of
    /// the other components.
    pub(crate) geometry_hints: Vec<GeometryHint>,
    /// The geometry of their meshes and the triangles of their floor plans, for the Mesh-Store once
    /// they go out.
    pub(crate) geometry: Arc<SceneGeometry>,
}

/// The bodies of each component in memory, or the hint why they could not be built, under
/// the component's cache key, and the pieces of the floor plan of each (#624).
#[derive(Default)]
pub(crate) struct MeshCache {
    built: HashMap<String, Result<Vec<KeptMesh>, GeometryHint>>,
    plans: PlanCache,
}

impl MeshCache {
    /// The scenes and geometry hints of `snapshot`, whose derived model is `derived`: the
    /// components of the kinds among `sources`, the walls first. Only components whose Base
    /// Storey is a Storey of the project and whose Layer is shown and that the Umbau-Filter
    /// `renovation_filter` keeps are built, and only those with a new cache key go to the
    /// engine; a rejection is kept like a mesh until the component changes. Components that no
    /// longer exist or have changed leave the memory. The floor plan of each Storey is drawn
    /// with the Pen Set `pen_sets` give it (#185). With `view`, the Layers of that state count
    /// for what is hidden instead of those of `snapshot`, e.g. for the commit a view compares
    /// with (#386). `profiler` measures what is built by the engine and put together. All these
    /// come with the painter. The components done are reported to `progress`: from 0 to all
    /// that are shown.
    pub(crate) fn scenes(
        &mut self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        progress: Progress<'_>,
    ) -> ProjectScenes {
        let &StatePainter {
            engine,
            sources,
            renovation_filter,
            view,
            mesh_store,
            profiler,
            ..
        } = painter;
        let storeys = snapshot.storeys();
        let on_a_storey =
            |base_storey: &str| storeys.iter().any(|storey| storey.id() == base_storey);
        // On a hidden Layer, or hidden by the Umbau-Filter of the session (#326).
        let mut hidden = match view {
            Some(view) => objects_on_layers_hidden_in(snapshot, view),
            None => objects_on_hidden_layers(snapshot),
        };
        hidden.extend(renovation_filter.hidden(snapshot));
        let all = sources.of(snapshot, derived);
        let (hidden, components): (Vec<&dyn ComponentSource>, Vec<_>) = all
            .iter()
            .map(Box::as_ref)
            .filter(|component| on_a_storey(component.base_storey()))
            .partition(|component| hidden.contains(component.entity_id()));

        let current_keys: HashSet<&str> = components
            .iter()
            .map(|component| component.cache_key())
            .collect();
        self.built
            .retain(|key, _| current_keys.contains(key.as_str()));
        let geometry_version = engine.geometry_version();
        progress.report(0, components.len());
        for (index, component) in components.iter().enumerate() {
            match self.built.entry(component.cache_key().to_string()) {
                Entry::Occupied(_) => profiler.cache_hit(),
                Entry::Vacant(entry) => {
                    let built = profiler.time(Stage::Occt, || component.bodies(engine));
                    entry.insert(built.map(|meshes| {
                        KeptMesh::of_component(
                            meshes,
                            component.cache_key(),
                            geometry_version,
                            mesh_store,
                        )
                    }));
                }
            }
            progress.report(index + 1, components.len());
        }

        profiler.time_only(Stage::State, || {
            self.put_together(painter, snapshot, &components, &hidden)
        })
    }

    /// The scenes and geometry hints of `snapshot` from the bodies in memory of its
    /// `components`, which are those shown on its Storeys. The pieces of their floor plans and of
    /// those `hidden` are kept for the next state, those no component has any more leave the
    /// memory.
    fn put_together(
        &mut self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        components: &[&dyn ComponentSource],
        hidden: &[&dyn ComponentSource],
    ) -> ProjectScenes {
        let storeys = snapshot.storeys();
        let cut_plane = |storey: &Storey| storey.elevation() + CUT_PLANE_HEIGHT;
        let bodies = &self.built;
        let built = |component: &dyn ComponentSource| &bodies[component.cache_key()];
        let plans = &mut self.plans;
        plans.begin_state();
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
                .filter_map(|component| {
                    let meshes = built(*component).as_ref().ok()?;
                    Some((component.entity_id(), meshes))
                })
                .flat_map(|(id, meshes)| {
                    let wireframe = wireframe.contains(id);
                    let locked = locked.contains(id);
                    let ai_access = AiAccess::locked_if(locked_for_ai.contains(id));
                    meshes
                        .iter()
                        .map(move |mesh| mesh.as_shown(id, wireframe, locked, ai_access))
                })
                .collect()
        };
        let kept_of = |components: &[&dyn ComponentSource]| -> Vec<&KeptMesh> {
            components
                .iter()
                .filter_map(|component| built(*component).as_ref().ok())
                .flatten()
                .collect()
        };
        let surfaces = derive_surfaces(snapshot);
        let all_kept = kept_of(components);
        let mut plan_geometry = Vec::new();
        let scenes = ProjectScenes {
            per_storey: storeys
                .iter()
                .map(|storey| {
                    let of_storey = on_storey(storey.id());
                    let meshes = meshes_of(&of_storey);
                    let used_surfaces = surfaces_of(&kept_of(&of_storey), &surfaces);
                    let walls = of_storey
                        .iter()
                        .filter_map(|component| component.scene_wall())
                        .map(|wall| wall.with_lock(&locked).with_ai_access(&locked_for_ai))
                        .collect();
                    let slabs = of_storey
                        .iter()
                        .filter_map(|component| component.scene_slab())
                        .map(|slab| slab.with_lock(&locked).with_ai_access(&locked_for_ai))
                        .collect();
                    let openings = of_storey
                        .iter()
                        .filter_map(|component| component.scene_opening())
                        .map(|opening| opening.with_lock(&locked).with_ai_access(&locked_for_ai))
                        .collect();
                    let stairs = of_storey
                        .iter()
                        .filter_map(|component| component.scene_stair())
                        .map(|stair| stair.with_lock(&locked).with_ai_access(&locked_for_ai))
                        .collect();
                    let shown: Vec<&dyn ComponentSource> = of_storey
                        .into_iter()
                        .filter(|component| built(*component).is_ok())
                        .collect();
                    // With the pens of the Pen Set of the Storey's floor plan (#185).
                    let pen_set_id = painter.pen_sets.of(snapshot, storey.id());
                    // „Umbau“ draws by the Renovation Status of the components (#327).
                    let renovation_colors = colors_by_renovation_status(snapshot, pen_set_id)
                        .then(|| renovation_colors(snapshot, &shown));
                    let plan = PlanAttributes::of(snapshot, pen_set_id).plan(
                        &shown,
                        cut_plane(storey),
                        renovation_colors.as_deref(),
                        plans,
                        painter.mesh_store,
                        painter.profiler,
                    );
                    plan_geometry.extend(plan.geometry);
                    StoreyScene {
                        pen_set_id: pen_set_id.map(str::to_string),
                        cut_polygons: plan.cut_polygons,
                        outlines: plan.outlines,
                        hatch_patterns: plan.hatch_patterns,
                        pens: plan.pens,
                        lines: plan.lines,
                        line_types: plan.line_types,
                        storey_id: storey.id().to_string(),
                        surfaces: used_surfaces,
                        walls,
                        slabs: Some(slabs),
                        openings: Some(openings),
                        stairs: Some(stairs),
                        renovation_colors,
                        plan_keys: Some(plan.plan_keys),
                        meshes,
                    }
                })
                .collect(),
            all_storeys: AllStoreysScene {
                surfaces: surfaces_of(&all_kept, &surfaces),
                meshes: meshes_of(components),
            },
            geometry_hints: components
                .iter()
                .filter_map(|component| built(*component).as_ref().err().cloned())
                .collect(),
            geometry: Arc::new(SceneGeometry::of(&all_kept, plan_geometry)),
        };
        plans.end_state(hidden.iter().filter_map(|component| {
            let on = |storey: &&Storey| storey.id() == component.base_storey();
            let storey = storeys.iter().find(on)?;
            Some((component.cache_key(), cut_plane(storey)))
        }));
        scenes
    }

    /// Forgets every component, e.g. when the project is closed.
    pub(crate) fn clear(&mut self) {
        self.built.clear();
        self.plans.clear();
    }
}

/// The Surfaces among `surfaces` that `meshes` and their groups name, each once, in the
/// order of their first mesh.
fn surfaces_of(meshes: &[&KeptMesh], surfaces: &[project_kernel::Surface]) -> Vec<SceneSurface> {
    let mut by_id: HashMap<&str, &project_kernel::Surface> = HashMap::new();
    for surface in surfaces {
        by_id.entry(surface.id()).or_insert(surface);
    }
    let named = meshes.iter().flat_map(|mesh| mesh.surface_ids());
    // Taken out of the map with its first mesh, so each comes once.
    named
        .filter_map(|id| by_id.remove(id))
        .map(SceneSurface::from)
        .collect()
}
