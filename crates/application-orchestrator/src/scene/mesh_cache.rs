//! The mesh cache and the scenes built with it: the bodies of each component in memory under
//! its cache key, and from them the scene of each Storey and of all Storeys together.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use geometry::CUT_PLANE_HEIGHT;
use project_kernel::{
    Appearance, DerivedModel, ProjectSnapshot, Storey, derive_surfaces, objects_locked_for_ai,
    objects_on_locked_layers, objects_on_wireframe_layers,
};

use super::appearance::{component_appearances, scene_appearances};
use super::plan::PlanAttributes;
use super::source::ComponentSource;
use super::types::{
    AllStoreysScene, GeometryHint, SceneMesh, SceneSurface, StoreyScene, ViewScene,
};
use super::visibility::ShownComponents;
use crate::plan_views::{OpenView, PlanDisplay};
use crate::profile::Stage;
use crate::progress::Progress;
use crate::state_scene::StatePainter;

/// The scenes of a loaded project and its geometry hints.
pub(crate) struct ProjectScenes {
    /// One scene per Storey, in the order of the project's Storeys.
    pub(crate) per_storey: Vec<StoreyScene>,
    /// One scene per open Saved View (#583), in the order they were opened.
    pub(crate) per_view: Vec<ViewScene>,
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
    /// `renovation` keeps are built, and those an Override-Regel of `rules` shows in the plan all
    /// the same (#590, see [`ShownComponents`]), and only those with a new cache key go to the
    /// engine; a rejection is kept like a mesh until the component changes. Components that no
    /// longer exist or have changed leave the memory. The floor plan of each Storey, and
    /// of each open Saved View (#583), is drawn as the `views` of the painter say, e.g. with its
    /// Pen Set (#185), as `renovation` draws each status (#587) and as `rules` say of what their
    /// criteria hit; all with the same bodies.
    /// With `view`, the Layers of that state count
    /// for what is hidden instead of those of `snapshot`, e.g. for the commit a view compares
    /// with (#386). The floor plans are drawn with `options` (#588). `profiler` measures what is
    /// built by the engine and put together. All these come with the painter. The components
    /// done are reported to `progress`: from 0 to all that are shown.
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
            ref renovation,
            ref rules,
            view,
            profiler,
            ..
        } = painter;
        let storeys = snapshot.storeys();
        let on_a_storey =
            |base_storey: &str| storeys.iter().any(|storey| storey.id() == base_storey);
        // Not those on a hidden Layer or hidden by the Umbau-Filter of the session (#326), nor,
        // in the plan, by an Override-Regel (#590).
        let looks = rules.looks(snapshot);
        let shown = ShownComponents::of(snapshot, view, &renovation.hidden, &looks);
        let all = sources.of(snapshot, derived);
        let components: Vec<&dyn ComponentSource> = all
            .iter()
            .map(Box::as_ref)
            .filter(|component| on_a_storey(component.base_storey()))
            .filter(|component| {
                let id = component.entity_id();
                shown.in_model(id) || shown.in_plan(id)
            })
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
            self.put_together(painter, snapshot, storeys, &components, &shown, &looks)
        })
    }

    /// The scenes and geometry hints of `snapshot` from the bodies in memory of its
    /// `components` on its `storeys`, in 3D and in the plan those `shown` there; the plan with
    /// the `looks` of the Override-Regeln.
    fn put_together(
        &self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        storeys: &[Storey],
        components: &[&dyn ComponentSource],
        shown: &ShownComponents<'_>,
        looks: &BTreeMap<String, Appearance>,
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
                .filter(|component| shown.in_plan(component.entity_id()))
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
        let views = &painter.views;
        let in_model: Vec<&dyn ComponentSource> = components
            .iter()
            .copied()
            .filter(|component| shown.in_model(component.entity_id()))
            .collect();
        let all_meshes = meshes_of(&in_model);
        let slab_of = |component: &dyn ComponentSource| {
            let slab = component.scene_slab()?;
            Some(slab.with_lock(&locked).with_ai_access(&locked_for_ai))
        };
        let opening_of = |component: &dyn ComponentSource| {
            let opening = component.scene_opening()?;
            Some(opening.with_lock(&locked).with_ai_access(&locked_for_ai))
        };
        let only_in_model = || {
            in_model
                .iter()
                .copied()
                .filter(|component| !shown.in_plan(component.entity_id()))
        };
        // The scene of a Storey, its floor plan drawn with `display`.
        let scene_of = |storey: &Storey, display: &PlanDisplay| {
            let of_storey = on_storey(storey.id());
            let meshes = meshes_of(&of_storey);
            let walls = of_storey
                .iter()
                .filter_map(|component| component.scene_wall())
                .map(|wall| wall.with_lock(&locked).with_ai_access(&locked_for_ai))
                .collect();
            let slabs = of_storey.iter().copied().filter_map(slab_of).collect();
            let openings = of_storey.iter().copied().filter_map(opening_of).collect();
            let drawn: Vec<&dyn ComponentSource> = of_storey
                .into_iter()
                .filter(|component| built(*component).is_ok())
                .collect();
            let pen_set_id = display.pen_set(snapshot);
            let appearances =
                component_appearances(snapshot, pen_set_id, &painter.renovation, looks, &drawn);
            let plan = PlanAttributes::of(snapshot, pen_set_id)
                .with_options(painter.options.clone())
                .plan(&drawn, storey.elevation() + CUT_PLANE_HEIGHT, &appearances);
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
                appearances: scene_appearances(&appearances),
                meshes,
            }
        };
        let view_scene = |view: &OpenView| {
            let storey = storeys
                .iter()
                .find(|storey| storey.id() == view.storey_id)?;
            Some(ViewScene {
                view_id: view.id.clone(),
                scene: scene_of(storey, &view.display),
            })
        };
        ProjectScenes {
            per_storey: storeys
                .iter()
                .map(|storey| scene_of(storey, &views.of_storey(storey.id())))
                .collect(),
            per_view: views.open.iter().filter_map(view_scene).collect(),
            all_storeys: AllStoreysScene {
                surfaces: surfaces_of(&all_meshes, &surfaces),
                plan_hidden_slabs: only_in_model().filter_map(slab_of).collect(),
                plan_hidden_openings: only_in_model().filter_map(opening_of).collect(),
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
