//! The mesh cache and the scenes built with it: the bodies of each component in memory under
//! its cache key, and from them the scene of each Storey and of all Storeys together. A floor
//! plan with a Layer Combination shows another state of the project ([`LayeredState`], #599):
//! what that has built otherwise, e.g. a wall that joins others, is in memory beside the bodies
//! of the project.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use geometry::CUT_PLANE_HEIGHT;
use project_kernel::{
    DerivedModel, LayerStates, ProjectSnapshot, Storey, derive_surfaces, objects_locked_for_ai,
    objects_on_locked_layers, objects_on_wireframe_layers,
};

use super::appearance::{Looks, component_appearances, scene_appearances};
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
    /// The state each Layer Combination of the views makes.
    layered: Vec<LayeredState>,
}

/// The state of the project drawn, with the Layers as the Layer Combination of a view says
/// (#599).
struct LayeredState {
    layers: LayerStates,
    /// The derived model of the state drawn: while that is the same one, so is this state, and
    /// it is made and derived once.
    base: Arc<DerivedModel>,
    /// That state; `None` if the Layers of the project already are as `layers` says.
    state: Option<(ProjectSnapshot, Arc<DerivedModel>)>,
    /// The cache keys of the components it was last drawn with.
    keys: HashSet<String>,
}

/// A state as the scenes draw it: that of the project, or one of its [`LayeredState`]s.
struct DrawnState<'s> {
    snapshot: &'s ProjectSnapshot,
    /// Its components on a Storey that 3D or the floor plan shows.
    components: Vec<Box<dyn ComponentSource>>,
    shown: ShownComponents<'s>,
    /// The components on a Layer shown as wireframe (#172).
    wireframe: BTreeSet<String>,
}

impl<'s> DrawnState<'s> {
    /// Of `snapshot` with its derived model `derived`: only components whose Base Storey is a
    /// Storey of the project and that are not on a hidden Layer (with `view`, of that state) nor
    /// hidden by the Umbau-Filter of the session (#326), or that an Override-Regel or a View
    /// Override shows in the plan, as `looks` say (#590, #591).
    fn of(
        painter: &'s StatePainter<'_>,
        snapshot: &'s ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        view: Option<&ProjectSnapshot>,
        looks: &'s Looks,
    ) -> Self {
        let storeys: HashSet<&str> = snapshot.storeys().iter().map(Storey::id).collect();
        let shown = ShownComponents::of(snapshot, view, &painter.renovation.hidden, looks);
        let components = painter
            .sources
            .of(snapshot, derived)
            .into_iter()
            .filter(|component| storeys.contains(component.base_storey()))
            .filter(|component| {
                let id = component.entity_id();
                shown.in_model(id) || shown.in_plan(id)
            })
            .collect();
        Self {
            snapshot,
            components,
            shown,
            wireframe: objects_on_wireframe_layers(snapshot),
        }
    }

    fn components(&self) -> impl Iterator<Item = &dyn ComponentSource> {
        self.components
            .iter()
            .map(|component| component.as_ref() as &dyn ComponentSource)
    }
}

/// The states the scenes of a project draw.
struct DrawnStates<'s> {
    /// The state itself, for 3D and every floor plan without a Layer Combination.
    own: DrawnState<'s>,
    /// Those with the Layers as a Layer Combination says, where that shows anything else.
    layered: Vec<(&'s LayerStates, DrawnState<'s>)>,
}

impl<'s> DrawnStates<'s> {
    /// The state a floor plan with `display` shows.
    fn of(&self, display: &PlanDisplay) -> &DrawnState<'s> {
        display
            .layers
            .as_ref()
            .and_then(|layers| self.layered.iter().find(|(states, _)| *states == layers))
            .map_or(&self.own, |(_, state)| state)
    }

    /// The components whose bodies the scenes need, each cache key once beside those of the
    /// state itself: a component the Layers of a view do not change is the same body.
    fn to_build(&self) -> Vec<&dyn ComponentSource> {
        let mut components: Vec<&dyn ComponentSource> = self.own.components().collect();
        let mut keys: HashSet<&str> = components
            .iter()
            .map(|component| component.cache_key())
            .collect();
        for (_, state) in &self.layered {
            components.extend(
                state
                    .components()
                    .filter(|component| keys.insert(component.cache_key())),
            );
        }
        components
    }
}

impl MeshCache {
    /// The scenes and geometry hints of `snapshot`, whose derived model is `derived`: the
    /// components of the kinds among `sources`, the walls first. Only components whose Base
    /// Storey is a Storey of the project and whose Layer is shown and that the Umbau-Filter
    /// `renovation` keeps are built, and those an Override-Regel or a View Override of
    /// `overrides` shows in the plan all the same (#590, #591, see [`ShownComponents`]), and
    /// only those with a new cache key go to the engine; a rejection is kept like a mesh until
    /// the component changes. Components that no longer exist or have changed leave the memory.
    /// The floor plan of each Storey, and of each open Saved View (#583), is drawn as the `views`
    /// of the painter say, e.g. with its Pen Set (#185), as `renovation` draws each status (#587)
    /// and as `overrides` say of what the rules hit and the View Overrides name; all with the
    /// same bodies. One with a Layer Combination (#599) shows the
    /// state with the Layers as that says, with bodies of its own only where a component joins
    /// others there. With `view`, the Layers of that state count for what is hidden instead of
    /// those of `snapshot`, e.g. for the commit a view compares with (#386). The floor plans are
    /// drawn with `options` (#588). `profiler` measures what is built by the engine and put
    /// together. All these come with the painter. The components done are reported to
    /// `progress`: from 0 to all that are shown.
    pub(crate) fn scenes(
        &mut self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        progress: Progress<'_>,
    ) -> ProjectScenes {
        let &StatePainter {
            engine,
            ref overrides,
            view,
            profiler,
            ..
        } = painter;
        // What the Layer Combinations of the views show, beside the state itself.
        self.layer(painter, snapshot, derived);
        let layers_drawn = painter.views.layers();
        let looks = overrides.looks(snapshot);
        let states = DrawnStates {
            own: DrawnState::of(painter, snapshot, derived, view, &looks),
            layered: self
                .layered
                .iter()
                .filter(|layered| layers_drawn.contains(&&layered.layers))
                .filter_map(|layered| {
                    let layers = &layered.layers;
                    // The Layers of the state a view shows are as the combination says too.
                    let view_as_shown = view.and_then(|view| view.with_layer_states(layers));
                    let (snapshot, derived) = match &layered.state {
                        Some((snapshot, derived)) => (snapshot, derived),
                        None if view_as_shown.is_some() => (snapshot, derived),
                        None => return None,
                    };
                    let view = view_as_shown.as_ref().or(view);
                    let state = DrawnState::of(painter, snapshot, derived, view, &looks);
                    Some((layers, state))
                })
                .collect(),
        };
        let components = states.to_build();

        let current_keys: HashSet<&str> = components
            .iter()
            .map(|component| component.cache_key())
            .chain(
                self.layered
                    .iter()
                    .flat_map(|layered| layered.keys.iter().map(String::as_str)),
            )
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

        let scenes = profiler.time_only(Stage::State, || {
            self.put_together(painter, &states, &components, &looks)
        });
        let keys: Vec<(LayerStates, HashSet<String>)> = states
            .layered
            .iter()
            .map(|(layers, state)| {
                let keys = state
                    .components()
                    .map(|component| component.cache_key().to_string());
                ((*layers).clone(), keys.collect())
            })
            .collect();
        drop(states);
        for (layers, keys) in keys {
            if let Some(layered) = self.layered.iter_mut().find(|state| state.layers == layers) {
                layered.keys = keys;
            }
        }
        scenes
    }

    /// Makes the states the Layer Combinations of the views of `painter` need of `snapshot`,
    /// whose derived model is `derived`, as far as they are not known yet. Of the others only
    /// those stay that a view shows of which no scene is asked for now.
    fn layer(
        &mut self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
    ) {
        let mut known = std::mem::take(&mut self.layered);
        known.retain(|layered| Arc::ptr_eq(&layered.base, derived));
        for layers in painter.views.layers() {
            let layered = match known.iter().position(|layered| layered.layers == *layers) {
                Some(index) => known.swap_remove(index),
                None => LayeredState {
                    layers: layers.clone(),
                    base: Arc::clone(derived),
                    state: snapshot.with_layer_states(layers).map(|state| {
                        let derived = painter.profiler.derived(&state);
                        (state, derived)
                    }),
                    keys: HashSet::new(),
                },
            };
            self.layered.push(layered);
        }
        known.retain(|layered| painter.views.kept.contains(&layered.layers));
        self.layered.append(&mut known);
    }

    /// The scenes and geometry hints of the `states` from the bodies in memory of their
    /// `components`; the plan with the `looks` of the Override-Regeln and View Overrides.
    fn put_together(
        &self,
        painter: &StatePainter<'_>,
        states: &DrawnStates<'_>,
        components: &[&dyn ComponentSource],
        looks: &Looks,
    ) -> ProjectScenes {
        let own = &states.own;
        let snapshot = own.snapshot;
        let storeys = snapshot.storeys();
        let built = |component: &dyn ComponentSource| &self.built[component.cache_key()];
        // From the Layers as they are now, not from the cache (#171, #172); the locks as the
        // project has them, whatever a view shows (#599).
        let locked = objects_on_locked_layers(snapshot);
        let locked_for_ai = objects_locked_for_ai(snapshot);
        let meshes_of = |state: &DrawnState<'_>, components: &[&dyn ComponentSource]| {
            components
                .iter()
                .filter_map(|component| built(*component).as_ref().ok())
                .flatten()
                .map(|mesh| {
                    mesh.as_shown(&state.wireframe)
                        .with_lock(&locked)
                        .with_ai_access(&locked_for_ai)
                })
                .collect::<Vec<SceneMesh>>()
        };
        let surfaces = derive_surfaces(snapshot);
        let views = &painter.views;
        let in_model: Vec<&dyn ComponentSource> = own
            .components()
            .filter(|component| own.shown.in_model(component.entity_id()))
            .collect();
        let all_meshes = meshes_of(own, &in_model);
        let slab_of = |component: &dyn ComponentSource| {
            let slab = component.scene_slab()?;
            Some(slab.with_lock(&locked).with_ai_access(&locked_for_ai))
        };
        let opening_of = |component: &dyn ComponentSource| {
            let opening = component.scene_opening()?;
            Some(opening.with_lock(&locked).with_ai_access(&locked_for_ai))
        };
        let of_storeys: HashMap<&str, &DrawnState<'_>> = storeys
            .iter()
            .map(|storey| (storey.id(), states.of(&views.of_storey(storey.id()))))
            .collect();
        let only_in_model = || {
            in_model.iter().copied().filter(|component| {
                !of_storeys[component.base_storey()]
                    .shown
                    .in_plan(component.entity_id())
            })
        };
        // The scene of a Storey, its floor plan drawn with `display`.
        let scene_of = |storey: &Storey, display: &PlanDisplay| {
            let state = states.of(display);
            let snapshot = state.snapshot;
            let of_storey: Vec<&dyn ComponentSource> = state
                .components()
                .filter(|component| component.base_storey() == storey.id())
                .filter(|component| state.shown.in_plan(component.entity_id()))
                .collect();
            let meshes = meshes_of(state, &of_storey);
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
            let layers = view.display.layers.as_ref();
            let scene_below = layers
                .and_then(|layers| Some((layers, storey_below(storeys, storey)?)))
                .map(|(layers, below)| {
                    let display = PlanDisplay {
                        layers: Some(layers.clone()),
                        ..views.of_storey(below.id())
                    };
                    scene_of(below, &display)
                });
            Some(ViewScene {
                view_id: view.id.clone(),
                scene: scene_of(storey, &view.display),
                scene_below,
            })
        };
        let hint_of = |component: &dyn ComponentSource| built(component).as_ref().err().cloned();
        let mut geometry_hints: Vec<GeometryHint> = own.components().filter_map(hint_of).collect();
        // Then those that only a view with a Layer Combination has.
        for hint in components.iter().copied().filter_map(hint_of) {
            if !geometry_hints
                .iter()
                .any(|known| known.entity_id == hint.entity_id)
            {
                geometry_hints.push(hint);
            }
        }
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
            geometry_hints,
        }
    }

    /// Forgets every component, e.g. when the project is closed.
    pub(crate) fn clear(&mut self) {
        self.built.clear();
        self.layered.clear();
    }
}

/// The Storey of `storeys` directly below `storey` by elevation, whatever their order; `None` for
/// the lowest.
fn storey_below<'s>(storeys: &'s [Storey], storey: &Storey) -> Option<&'s Storey> {
    storeys
        .iter()
        .filter(|other| other.elevation() < storey.elevation())
        .reduce(|highest, other| {
            if other.elevation() > highest.elevation() {
                other
            } else {
                highest
            }
        })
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
