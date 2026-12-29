//! The mesh cache and the scenes built with it: the bodies of each component in memory under
//! its cache key, and from them the scene of each Storey and of all Storeys together.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use geometry::{CUT_PLANE_HEIGHT, GeometryEngine};
use project_kernel::{
    DerivedModel, ProjectSnapshot, Storey, colors_by_renovation_status, derive_surfaces,
    objects_locked_for_ai, objects_on_hidden_layers, objects_on_layers_hidden_in,
    objects_on_locked_layers, objects_on_wireframe_layers, objects_with_renovation_status,
};

use super::plan::{PlanAttributes, renovation_colors};
use super::source::{ComponentSource, ComponentSources};
use super::types::{AllStoreysScene, GeometryHint, SceneMesh, SceneSurface, StoreyScene};
use crate::plan_pen_sets::PlanPenSets;
use crate::profile::{Profiler, Stage};
use crate::progress::Progress;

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
    /// The scenes and geometry hints of `snapshot`, whose derived model is `derived`: the
    /// components of the kinds among `sources`, the walls first. Only components whose Base
    /// Storey is a Storey of the project and whose Layer is shown and that the Umbau-Filter
    /// `renovation_filter` keeps are built, and only those with a new cache key go to the
    /// engine; a rejection is kept like a mesh until the component changes. Components that no
    /// longer exist or have changed leave the memory. The floor plan of each Storey is drawn
    /// with the Pen Set `pen_sets` give it (#185). With `view`, the Layers of that state count
    /// for what is hidden instead of those of `snapshot`, e.g. for the commit a view compares
    /// with (#386). `profiler` measures what is built by the engine and put together.
    // The profiler comes on top of everything the scenes are made of.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn scenes(
        &mut self,
        engine: &dyn GeometryEngine,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        view: Option<&ProjectSnapshot>,
        pen_sets: &PlanPenSets,
        hidden_statuses: &[&str],
        sources: &ComponentSources,
        profiler: &Profiler,
    ) -> ProjectScenes {
        self.scenes_with_progress(
            engine,
            snapshot,
            derived,
            view,
            pen_sets,
            hidden_statuses,
            sources,
            profiler,
            Progress::none(),
        )
    }

    /// [`Self::scenes`], with the components done reported to `progress`: from 0 to all that are
    /// shown.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn scenes_with_progress(
        &mut self,
        engine: &dyn GeometryEngine,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        view: Option<&ProjectSnapshot>,
        pen_sets: &PlanPenSets,
        hidden_statuses: &[&str],
        sources: &ComponentSources,
        profiler: &Profiler,
        progress: Progress<'_>,
    ) -> ProjectScenes {
        let storeys = snapshot.storeys();
        let on_a_storey =
            |base_storey: &str| storeys.iter().any(|storey| storey.id() == base_storey);
        // On a hidden Layer, or hidden by the Umbau-Filter of the session (#326).
        let mut hidden = match view {
            Some(view) => objects_on_layers_hidden_in(snapshot, view),
            None => objects_on_hidden_layers(snapshot),
        };
        if !hidden_statuses.is_empty() {
            hidden.extend(objects_with_renovation_status(snapshot, hidden_statuses));
        }
        let all = sources.of(snapshot, derived);
        let components: Vec<&dyn ComponentSource> = all
            .iter()
            .map(Box::as_ref)
            .filter(|component| on_a_storey(component.base_storey()))
            .filter(|component| !hidden.contains(component.entity_id()))
            .collect();

        let current_keys: HashSet<&str> = components
            .iter()
            .map(|component| component.cache_key())
            .collect();
        self.built
            .retain(|key, _| current_keys.contains(key.as_str()));
        progress.report(0, components.len());
        for (index, component) in components.iter().enumerate() {
            match self.built.entry(component.cache_key().to_string()) {
                Entry::Occupied(_) => profiler.cache_hit(),
                Entry::Vacant(entry) => {
                    entry.insert(profiler.time(Stage::Occt, || component.bodies(engine)));
                }
            }
            progress.report(index + 1, components.len());
        }

        profiler.time_only(Stage::State, || {
            self.put_together(snapshot, storeys, &components, pen_sets)
        })
    }

    /// The scenes and geometry hints of `snapshot` from the bodies in memory of its
    /// `components`, which are those shown on its `storeys`.
    fn put_together(
        &self,
        snapshot: &ProjectSnapshot,
        storeys: &[Storey],
        components: &[&dyn ComponentSource],
        pen_sets: &PlanPenSets,
    ) -> ProjectScenes {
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
        let all_meshes = meshes_of(components);
        ProjectScenes {
            per_storey: storeys
                .iter()
                .map(|storey| {
                    let of_storey = on_storey(storey.id());
                    let meshes = meshes_of(&of_storey);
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
                    let shown: Vec<&dyn ComponentSource> = of_storey
                        .into_iter()
                        .filter(|component| built(*component).is_ok())
                        .collect();
                    // With the pens of the Pen Set of the Storey's floor plan (#185).
                    let pen_set_id = pen_sets.of(snapshot, storey.id());
                    let plan = PlanAttributes::of(snapshot, pen_set_id)
                        .plan(&shown, storey.elevation() + CUT_PLANE_HEIGHT);
                    // „Umbau“ draws by the Renovation Status of the components (#327).
                    let renovation_colors = colors_by_renovation_status(snapshot, pen_set_id)
                        .then(|| renovation_colors(snapshot, &shown));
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
                        walls,
                        slabs: Some(slabs),
                        openings: Some(openings),
                        renovation_colors,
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
    let mut by_id: HashMap<&str, &project_kernel::Surface> = HashMap::new();
    for surface in surfaces {
        by_id.entry(surface.id()).or_insert(surface);
    }
    let named = meshes.iter().flat_map(|mesh| {
        mesh.surface_id.iter().chain(
            mesh.groups
                .iter()
                .filter_map(|group| group.surface_id.as_ref()),
        )
    });
    // Taken out of the map with its first mesh, so each comes once.
    named
        .filter_map(|id| by_id.remove(id.as_str()))
        .map(SceneSurface::from)
        .collect()
}
