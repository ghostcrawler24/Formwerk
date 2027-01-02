//! The mesh cache and the scenes built with it: the bodies of each component in memory under
//! its cache key, beside them the pieces of its floor plans (`plan_cache.rs`), and from them the
//! scene of each Storey and of all Storeys together. A floor
//! plan with a Layer Combination shows another state of the project ([`LayeredState`], #599):
//! what that has built otherwise, e.g. a wall that joins others, is in memory beside the bodies
//! of the project. What else a floor plan is drawn with only picks and draws those (#593), except
//! for a wall with a window or door that the Umbau-Filter of a view hides: without that hole it is
//! one more body, beside the one with all its holes (#655).

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use geometry::CUT_PLANE_HEIGHT;
use project_kernel::{
    DerivedModel, LayerStates, ProjectSnapshot, Storey, derive_surfaces, objects_locked_for_ai,
    objects_on_locked_layers, objects_on_wireframe_layers,
};

use super::appearance::{
    Looks, NO_LOOKS, OverrideDisplay, RenovationDisplay, component_appearances, scene_appearances,
};
use super::mesh_store::{KeptMesh, SceneGeometry};
use super::plan::PlanAttributes;
use super::plan_cache::PlanCache;
use super::source::ComponentSource;
use super::types::{
    AllStoreysScene, GeometryHint, SceneBelow, SceneMesh, SceneSurface, StoreyScene, ViewScene,
};
use super::visibility::ShownComponents;
use crate::AiAccess;
use crate::plan_views::{OpenView, PlanDisplay};
use crate::profile::Stage;
use crate::progress::Progress;
use crate::state_scene::StatePainter;

/// The scenes of a loaded project and its geometry hints.
pub(crate) struct ProjectScenes {
    /// Which drawing of the project this is (`sceneRevision`, #666): every new one of the same
    /// [`MeshCache`] has a higher number.
    pub(crate) revision: u32,
    /// One scene per Storey, in the order of the project's Storeys.
    pub(crate) per_storey: Vec<StoreyScene>,
    /// One scene per open Saved View (#583), in the order they were opened.
    pub(crate) per_view: Vec<ViewScene>,
    /// What shows through the floor plans of the Storeys, where that is not in `per_storey`.
    pub(crate) below: Vec<SceneBelow>,
    /// The scene of all Storeys together, for the 3D view.
    pub(crate) all_storeys: AllStoreysScene,
    /// The components the engine rejected, in the order of the project's walls and then of
    /// the other components.
    pub(crate) geometry_hints: Vec<GeometryHint>,
    /// The geometry of the meshes and the triangles of the floor plans of all these scenes, for the
    /// Mesh-Store once they go out.
    pub(crate) geometry: Arc<SceneGeometry>,
}

/// The Storey that shows through a floor plan and what it is drawn with there; `None` for the
/// lowest Storey and where it is drawn as in its own floor plan.
type ShownBelow<'s> = Option<(&'s Storey, PlanDisplay)>;

/// What shows through the floor plans to draw.
struct AllShownBelow<'s> {
    /// Through that of each Storey, in the order of the project's Storeys.
    storeys: Vec<ShownBelow<'s>>,
    /// Through each open Saved View, in the order they were opened.
    open: Vec<ShownBelow<'s>>,
}

/// The display meshes of each component, or the hint why it has none, by its cache key.
type Bodies = HashMap<String, Result<Vec<KeptMesh>, GeometryHint>>;

/// The bodies of each component in memory, or the hint why they could not be built, under
/// the component's cache key, and the pieces of the floor plans of each (#624).
#[derive(Default)]
pub(crate) struct MeshCache {
    built: Bodies,
    /// The keys in `built` of the bodies without some holes of a component (#655), each with the
    /// key of the component itself: they stay as long as it does, whatever the filters show.
    closed: HashMap<String, String>,
    plans: PlanCache,
    /// The state each Layer Combination of the views makes.
    layered: Vec<LayeredState>,
    /// The [`ProjectScenes::revision`] of the scenes drawn last. It never goes back, also not in
    /// [`Self::clear`].
    revision: u32,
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
    /// The cache keys of its components when it was last drawn, also of those nothing showed.
    keys: HashSet<String>,
}

/// What the Override-Regeln and View Overrides of the floor plans to draw say of the components,
/// once for each list of rules.
struct PlanLooks<'s>(Vec<(&'s OverrideDisplay, Looks)>);

impl<'s> PlanLooks<'s> {
    /// Of the components of `snapshot`, for floor plans with `displays`.
    fn of(snapshot: &ProjectSnapshot, displays: &[&'s PlanDisplay]) -> Self {
        let mut looks: Vec<(&OverrideDisplay, _)> = Vec::new();
        for display in displays {
            if !looks.iter().any(|(of, _)| **of == display.overrides) {
                looks.push((&display.overrides, display.overrides.looks(snapshot)));
            }
        }
        Self(looks)
    }

    /// What `overrides`, those of a floor plan to draw, say.
    fn by(&self, overrides: &OverrideDisplay) -> &Looks {
        self.0
            .iter()
            .find(|(of, _)| *of == overrides)
            .map(|(_, looks)| looks)
            .expect("they are those of a floor plan to draw")
    }
}

/// What the floor plans with the same Umbau-Filter and the same overrides show of a state.
struct ShownInPlan<'s> {
    renovation: &'s RenovationDisplay,
    overrides: &'s OverrideDisplay,
    shown: ShownComponents<'s>,
    /// See [`ShownComponents::closed_in_plan`].
    closed: BTreeSet<String>,
    closed_walls: ClosedWalls,
}

/// The components a view shows with other bodies than their own, since its Umbau-Filter hides
/// windows and doors in them ([`ComponentSource::with_closed_openings`], #655), by the cache key
/// of the component itself.
#[derive(Default)]
struct ClosedWalls(BTreeMap<String, Box<dyn ComponentSource>>);

impl ClosedWalls {
    /// Those of `components` in a view that hides the windows and doors `closed` by its filter and
    /// shows the components `shown` holds for.
    fn of(
        components: &[Box<dyn ComponentSource>],
        closed: &BTreeSet<String>,
        shown: impl Fn(&str) -> bool,
    ) -> Self {
        if closed.is_empty() {
            return Self::default();
        }
        Self(
            components
                .iter()
                .filter(|component| shown(component.entity_id()))
                .filter_map(|component| {
                    let whole = component.with_closed_openings(closed)?;
                    Some((component.cache_key().to_string(), whole))
                })
                .collect(),
        )
    }

    /// What the view shows of `component`: one of these or `component` itself.
    fn shown<'c>(&'c self, component: &'c dyn ComponentSource) -> &'c dyn ComponentSource {
        self.0
            .get(component.cache_key())
            .map_or(component, |closed| closed.as_ref())
    }

    /// Each with the cache key of the component itself.
    fn iter(&self) -> impl Iterator<Item = (&str, &dyn ComponentSource)> {
        self.0
            .iter()
            .map(|(own, closed)| (own.as_str(), closed.as_ref() as &dyn ComponentSource))
    }
}

/// A state as the scenes draw it: that of the project, or one of its [`LayeredState`]s.
struct DrawnState<'s> {
    snapshot: &'s ProjectSnapshot,
    /// Its components on a Storey that 3D or a floor plan shows.
    components: Vec<Box<dyn ComponentSource>>,
    /// The others on a Storey, which nothing shows.
    hidden: Vec<Box<dyn ComponentSource>>,
    /// What 3D shows; `None` for a state it does not draw.
    in_model: Option<ShownComponents<'s>>,
    closed_in_model: ClosedWalls,
    in_plans: Vec<ShownInPlan<'s>>,
    /// The components on a Layer shown as wireframe (#172).
    wireframe: BTreeSet<String>,
}

impl<'s> DrawnState<'s> {
    /// Of `snapshot` with its derived model `derived`: only components whose Base Storey is a
    /// Storey of the project and that a view shows: 3D with the Umbau-Filter `model`, if it draws
    /// the state, or a floor plan with one of `displays`, by its Umbau-Filter and what its
    /// Override-Regeln and the View Overrides say in `looks` (#590, #591). None on a hidden Layer
    /// (with `view`, of that state).
    fn of(
        painter: &StatePainter<'_>,
        snapshot: &'s ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        view: Option<&ProjectSnapshot>,
        model: Option<&'s RenovationDisplay>,
        displays: &[&'s PlanDisplay],
        looks: &'s PlanLooks<'s>,
    ) -> Self {
        let storeys: HashSet<&str> = snapshot.storeys().iter().map(Storey::id).collect();
        let in_model =
            model.map(|model| ShownComponents::of(snapshot, view, &model.hidden, &NO_LOOKS));
        let mut in_plans: Vec<ShownInPlan<'s>> = Vec::new();
        for display in displays {
            let PlanDisplay {
                renovation,
                overrides,
                ..
            } = *display;
            if !in_plans
                .iter()
                .any(|plan| plan.renovation == renovation && plan.overrides == overrides)
            {
                let looks = looks.by(overrides);
                let shown = ShownComponents::of(snapshot, view, &renovation.hidden, looks);
                in_plans.push(ShownInPlan {
                    renovation,
                    overrides,
                    closed: shown.closed_in_plan(),
                    shown,
                    closed_walls: ClosedWalls::default(),
                });
            }
        }
        let (components, hidden): (Vec<_>, Vec<_>) = painter
            .sources
            .of(snapshot, derived)
            .into_iter()
            .filter(|component| storeys.contains(component.base_storey()))
            .partition(|component| {
                let id = component.entity_id();
                in_model.as_ref().is_some_and(|shown| shown.in_model(id))
                    || in_plans.iter().any(|plan| plan.shown.in_plan(id))
            });
        for plan in &mut in_plans {
            plan.closed_walls =
                ClosedWalls::of(&components, &plan.closed, |id| plan.shown.in_plan(id));
        }
        let closed_in_model = in_model
            .as_ref()
            .map_or_else(ClosedWalls::default, |shown| {
                ClosedWalls::of(&components, shown.closed_in_model(), |id| {
                    shown.in_model(id)
                })
            });
        Self {
            snapshot,
            components,
            hidden,
            in_model,
            closed_in_model,
            in_plans,
            wireframe: objects_on_wireframe_layers(snapshot),
        }
    }

    fn components(&self) -> impl Iterator<Item = &dyn ComponentSource> {
        self.components
            .iter()
            .map(|component| component.as_ref() as &dyn ComponentSource)
    }

    /// All its components on a Storey, also those nothing shows.
    fn all_components(&self) -> impl Iterator<Item = &dyn ComponentSource> {
        let hidden = self.hidden.iter();
        self.components()
            .chain(hidden.map(|component| component.as_ref() as &dyn ComponentSource))
    }

    /// The components whose bodies its views need: each itself, also where every view closes a
    /// hole of it, so that its geometry hint does not hang on a filter, then those with other
    /// bodies in some view.
    fn to_build(&self) -> impl Iterator<Item = &dyn ComponentSource> {
        self.components()
            .chain(self.closed_walls().map(|(_, closed)| closed))
    }

    /// Those with other bodies in some view, each with the cache key of the component itself.
    fn closed_walls(&self) -> impl Iterator<Item = (&str, &dyn ComponentSource)> {
        let in_plans = self.in_plans.iter().map(|plan| &plan.closed_walls);
        std::iter::once(&self.closed_in_model)
            .chain(in_plans)
            .flat_map(ClosedWalls::iter)
    }

    /// Whether 3D shows the component `id`.
    fn in_model(&self, id: &str) -> bool {
        self.in_model
            .as_ref()
            .is_some_and(|shown| shown.in_model(id))
    }

    /// Whether the floor plan with `display`, one of those the state was made for, shows the
    /// component `id`.
    fn in_plan(&self, display: &PlanDisplay, id: &str) -> bool {
        self.plan_with(display)
            .is_some_and(|plan| plan.shown.in_plan(id))
    }

    /// The windows and doors whose hole the floor plan with `display`, one of those the state was
    /// made for, does not show.
    fn closed_in_plan(&self, display: &PlanDisplay) -> BTreeSet<String> {
        self.plan_with(display)
            .map(|plan| plan.closed.clone())
            .unwrap_or_default()
    }

    /// `component` with the bodies it has in the floor plan with `display`, one of those the
    /// state was made for.
    fn body_in_plan<'c>(
        &'c self,
        display: &PlanDisplay,
        component: &'c dyn ComponentSource,
    ) -> &'c dyn ComponentSource {
        self.plan_with(display)
            .map_or(component, |plan| plan.closed_walls.shown(component))
    }

    fn plan_with(&self, display: &PlanDisplay) -> Option<&ShownInPlan<'s>> {
        self.in_plans.iter().find(|plan| {
            *plan.renovation == display.renovation && *plan.overrides == display.overrides
        })
    }
}

/// The states the scenes of a project draw.
struct DrawnStates<'s> {
    /// The [`ProjectScenes::revision`] of their scenes.
    revision: u32,
    /// The state itself, for 3D and every floor plan without a Layer Combination.
    own: DrawnState<'s>,
    /// Those with the Layers as a Layer Combination says, where that shows anything else.
    layered: Vec<(&'s LayerStates, DrawnState<'s>)>,
}

impl<'s> DrawnStates<'s> {
    fn all(&self) -> impl Iterator<Item = &DrawnState<'s>> {
        std::iter::once(&self.own).chain(self.layered.iter().map(|(_, state)| state))
    }

    /// The state a floor plan with `display` shows.
    fn of(&self, display: &PlanDisplay) -> &DrawnState<'s> {
        display
            .layers
            .as_ref()
            .and_then(|layers| self.layered.iter().find(|(states, _)| *states == layers))
            .map_or(&self.own, |(_, state)| state)
    }

    /// The components whose bodies the scenes need, each cache key once beside those of the
    /// state itself: a component the Layers of a view do not change is the same body, and so is
    /// a wall in two views that close the same holes.
    fn to_build(&self) -> Vec<&dyn ComponentSource> {
        let mut components: Vec<&dyn ComponentSource> = self.own.components().collect();
        let mut keys: HashSet<&str> = components
            .iter()
            .map(|component| component.cache_key())
            .collect();
        let own = self.own.to_build().skip(components.len());
        let layered = self.layered.iter().flat_map(|(_, state)| state.to_build());
        components.extend(
            own.chain(layered)
                .filter(|component| keys.insert(component.cache_key())),
        );
        components
    }
}

impl MeshCache {
    /// The scenes and geometry hints of `snapshot`, whose derived model is `derived`: the
    /// components of the kinds among `sources`, the walls first. Only components whose Base
    /// Storey is a Storey of the project and that 3D or a floor plan shows (see
    /// [`ShownComponents`]) are built, and only those with a new cache key go to the engine; a
    /// rejection is kept like a mesh until the component changes. Components that no longer exist
    /// or have changed leave the memory; one that is only hidden stays, so that shown again it is
    /// not built anew (#666), and so do its bodies without the holes a filter closed. The floor plan of each Storey, and of each open Saved
    /// View (#583), is drawn as the `views` of the painter say, e.g. with its Pen Set (#185) and
    /// its Umbau-Filter (#593), 3D with the Umbau-Filter `renovation`; all with the same bodies,
    /// but for the walls in which such a filter hides a window or door (#655). One with a Layer
    /// Combination (#599) shows the state with the Layers as that says, with bodies of its own
    /// only where a component joins others there. With `view`, the Layers of that state count for
    /// what is hidden instead of those of `snapshot`, e.g. for the commit a view compares with
    /// (#386). `profiler` measures what is built by the engine and put together. All these come
    /// with the painter. The components done are reported to `progress`: from 0 to all that are
    /// shown.
    pub(crate) fn scenes(
        &mut self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        progress: Progress<'_>,
    ) -> ProjectScenes {
        let &StatePainter {
            engine,
            ref views,
            ref renovation,
            view,
            mesh_store,
            profiler,
            ..
        } = painter;
        let storeys = snapshot.storeys();
        let shown_below = |storey: &Storey, display: &PlanDisplay| {
            let below = storey_below(storeys, storey)?;
            Some((below, views.below(display, below, snapshot)?))
        };
        let below = AllShownBelow {
            storeys: storeys
                .iter()
                .map(|storey| shown_below(storey, views.of_storey(storey.id())))
                .collect(),
            open: views
                .open
                .iter()
                .map(|view| {
                    let storey = storeys
                        .iter()
                        .find(|storey| storey.id() == view.storey_id)?;
                    shown_below(storey, &view.display)
                })
                .collect(),
        };
        let displays: Vec<&PlanDisplay> = storeys
            .iter()
            .map(|storey| views.of_storey(storey.id()))
            .chain(views.open.iter().map(|view| &view.display))
            .chain(
                below
                    .storeys
                    .iter()
                    .chain(&below.open)
                    .flatten()
                    .map(|(_, display)| display),
            )
            .collect();
        // What the Layer Combinations of the views show, beside the state itself.
        self.layer(painter, snapshot, derived);
        let layers_drawn = views.layers();
        let looks = PlanLooks::of(snapshot, &displays);
        let layered: Vec<(&LayerStates, DrawnState<'_>)> = self
            .layered
            .iter()
            .filter(|layered| layers_drawn.contains(&&layered.layers))
            .filter_map(|layered| {
                let layers = &layered.layers;
                // The Layers of the state a view shows are as the combination says too.
                let view_as_shown =
                    view.and_then(|view| painter.profiler.with_layer_states(view, layers));
                let (snapshot, derived) = match &layered.state {
                    Some((snapshot, derived)) => (snapshot, derived),
                    None if view_as_shown.is_some() => (snapshot, derived),
                    None => return None,
                };
                let view = view_as_shown.as_ref().or(view);
                let displays: Vec<&PlanDisplay> = displays
                    .iter()
                    .copied()
                    .filter(|display| display.layers.as_ref() == Some(layers))
                    .collect();
                let state =
                    DrawnState::of(painter, snapshot, derived, view, None, &displays, &looks);
                Some((layers, state))
            })
            .collect();
        let of_own: Vec<&PlanDisplay> = displays
            .iter()
            .copied()
            .filter(|display| {
                !layered
                    .iter()
                    .any(|(layers, _)| display.layers.as_ref() == Some(*layers))
            })
            .collect();
        self.revision += 1;
        let states = DrawnStates {
            revision: self.revision,
            own: DrawnState::of(
                painter,
                snapshot,
                derived,
                view,
                Some(renovation),
                &of_own,
                &looks,
            ),
            layered,
        };
        let components = states.to_build();

        // Also what nothing shows at the moment, as far as it was built before (#666).
        let current_keys: HashSet<&str> = states
            .all()
            .flat_map(DrawnState::all_components)
            .map(|component| component.cache_key())
            .chain(
                self.layered
                    .iter()
                    .flat_map(|layered| layered.keys.iter().map(String::as_str)),
            )
            .collect();
        for (own, closed) in states.all().flat_map(DrawnState::closed_walls) {
            self.closed
                .insert(closed.cache_key().to_string(), own.to_string());
        }
        self.closed
            .retain(|_, own| current_keys.contains(own.as_str()));
        self.built.retain(|key, _| {
            current_keys.contains(key.as_str()) || self.closed.contains_key(key.as_str())
        });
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

        let scenes = profiler.time_only(Stage::State, || {
            put_together(
                &self.built,
                &mut self.plans,
                painter,
                &states,
                &components,
                &looks,
                &below,
            )
        });
        let keys: Vec<(LayerStates, HashSet<String>)> = states
            .layered
            .iter()
            .map(|(layers, state)| {
                let keys = state
                    .all_components()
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
    /// those stay that a view shows of which no scene is asked for now. After a change of the
    /// project the state of a view is derived from the one the same Layers made before it, a new
    /// one from `snapshot`, so only the components that are otherwise there (#631): what is cut
    /// against each other may differ in every view.
    fn layer(
        &mut self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
    ) {
        let (mut known, mut before): (Vec<_>, Vec<_>) = std::mem::take(&mut self.layered)
            .into_iter()
            .partition(|layered| Arc::ptr_eq(&layered.base, derived));
        for layers in painter.views.layers() {
            let layered = match known.iter().position(|layered| layered.layers == *layers) {
                Some(index) => known.swap_remove(index),
                None => LayeredState {
                    layers: layers.clone(),
                    base: Arc::clone(derived),
                    state: painter
                        .profiler
                        .with_layer_states(snapshot, layers)
                        .map(|state| {
                            let before = before
                                .iter_mut()
                                .find(|before| before.layers == *layers)
                                .and_then(|before| before.state.take());
                            let (from, model) = match &before {
                                Some((before, model)) => (before, model),
                                None => (snapshot, derived),
                            };
                            let derived = painter.profiler.derived(&state, Some((from, model)));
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

    /// Forgets every component, e.g. when the project is closed.
    pub(crate) fn clear(&mut self) {
        self.built.clear();
        self.closed.clear();
        self.plans.clear();
        self.layered.clear();
    }
}

/// The scenes and geometry hints of the `states` from the `bodies` in memory of their
/// `components` and the pieces of the floor plans kept in `plans`, for which this is the next
/// state: those no floor plan draws any more leave the memory, except those of a component that
/// none shows at the moment. The floor plans as the views of `painter` say, with the `looks` of the
/// Override-Regeln and View Overrides, and for each open Saved View what it shows of the Storey
/// `below`.
fn put_together(
    bodies: &Bodies,
    plans: &mut PlanCache,
    painter: &StatePainter<'_>,
    states: &DrawnStates<'_>,
    components: &[&dyn ComponentSource],
    looks: &PlanLooks<'_>,
    below: &AllShownBelow<'_>,
) -> ProjectScenes {
    let views = &painter.views;
    let own = &states.own;
    let snapshot = own.snapshot;
    let storeys = snapshot.storeys();
    let cut_plane = |storey: &Storey| storey.elevation() + CUT_PLANE_HEIGHT;
    let built = |component: &dyn ComponentSource| &bodies[component.cache_key()];
    plans.begin_state();
    let plans = RefCell::new(plans);
    let plan_geometry = RefCell::new(Vec::new());
    // From the Layers as they are now, not from the cache (#171, #172); the locks as the
    // project has them, whatever a view shows (#599).
    let locked = objects_on_locked_layers(snapshot);
    let locked_for_ai = objects_locked_for_ai(snapshot);
    let meshes_of = |state: &DrawnState<'_>, components: &[&dyn ComponentSource]| {
        components
            .iter()
            .filter_map(|component| {
                let meshes = built(*component).as_ref().ok()?;
                Some((component.entity_id(), meshes))
            })
            .flat_map(|(id, meshes)| {
                let wireframe = state.wireframe.contains(id);
                let locked = locked.contains(id);
                let ai_access = AiAccess::locked_if(locked_for_ai.contains(id));
                meshes
                    .iter()
                    .map(move |mesh| mesh.as_shown(id, wireframe, locked, ai_access))
            })
            .collect::<Vec<SceneMesh>>()
    };
    let kept_of = |components: &[&dyn ComponentSource]| -> Vec<&KeptMesh> {
        components
            .iter()
            .filter_map(|component| built(*component).as_ref().ok())
            .flatten()
            .collect()
    };
    let surfaces = derive_surfaces(snapshot);
    let in_model: Vec<&dyn ComponentSource> = own
        .components()
        .filter(|component| own.in_model(component.entity_id()))
        .collect();
    let model_bodies: Vec<&dyn ComponentSource> = in_model
        .iter()
        .map(|component| own.closed_in_model.shown(*component))
        .collect();
    let all_meshes = meshes_of(own, &model_bodies);
    let slab_of = |component: &dyn ComponentSource| {
        let slab = component.scene_slab()?;
        Some(slab.with_lock(&locked).with_ai_access(&locked_for_ai))
    };
    let opening_of = |component: &dyn ComponentSource| {
        let opening = component.scene_opening()?;
        Some(opening.with_lock(&locked).with_ai_access(&locked_for_ai))
    };
    let stair_of = |component: &dyn ComponentSource| {
        let stair = component.scene_stair()?;
        Some(stair.with_lock(&locked).with_ai_access(&locked_for_ai))
    };
    let only_in_model = || {
        in_model.iter().copied().filter(|component| {
            let display = views.of_storey(component.base_storey());
            !states.of(display).in_plan(display, component.entity_id())
        })
    };
    // The scene of a Storey, its floor plan drawn with `display`.
    let scene_of = |storey: &Storey, display: &PlanDisplay| {
        let state = states.of(display);
        let snapshot = state.snapshot;
        let of_storey: Vec<&dyn ComponentSource> = state
            .components()
            .filter(|component| component.base_storey() == storey.id())
            .filter(|component| state.in_plan(display, component.entity_id()))
            .collect();
        let body_of = |component| state.body_in_plan(display, component);
        let bodies: Vec<&dyn ComponentSource> = of_storey.iter().copied().map(body_of).collect();
        let meshes = meshes_of(state, &bodies);
        let used_surfaces = surfaces_of(&kept_of(&bodies), &surfaces);
        let walls = of_storey
            .iter()
            .filter_map(|component| component.scene_wall())
            .map(|wall| wall.with_lock(&locked).with_ai_access(&locked_for_ai))
            .collect();
        let slabs = of_storey.iter().copied().filter_map(slab_of).collect();
        let openings = of_storey.iter().copied().filter_map(opening_of).collect();
        let stairs = of_storey.iter().copied().filter_map(stair_of).collect();
        let drawn: Vec<&dyn ComponentSource> = of_storey
            .into_iter()
            .filter(|component| built(body_of(*component)).is_ok())
            .collect();
        let pen_set = display.pen_set(snapshot);
        let appearances = component_appearances(
            snapshot,
            pen_set.values,
            &display.renovation,
            looks.by(&display.overrides),
            &drawn,
        );
        let plan = PlanAttributes::of(snapshot, pen_set.values)
            .with_options(display.options.clone())
            .with_style(display.style)
            .with_closed_openings(state.closed_in_plan(display))
            .plan(
                &drawn,
                cut_plane(storey),
                &appearances,
                &mut plans.borrow_mut(),
                painter.mesh_store,
                painter.profiler,
            );
        plan_geometry.borrow_mut().extend(plan.geometry);
        StoreyScene {
            pen_set_id: pen_set.id.map(str::to_string),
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
            appearances: scene_appearances(&appearances),
            plan_keys: Some(plan.plan_keys),
            meshes,
        }
    };
    let scene_below = |below: &ShownBelow<'_>| {
        below
            .as_ref()
            .map(|(storey, display)| scene_of(storey, display))
    };
    let view_scene = |(view, below): (&OpenView, &ShownBelow<'_>)| {
        let storey = storeys
            .iter()
            .find(|storey| storey.id() == view.storey_id)?;
        Some(ViewScene {
            view_id: view.id.clone(),
            scene: scene_of(storey, &view.display),
            scene_below: scene_below(below),
        })
    };
    let hint_of = |component: &dyn ComponentSource| built(component).as_ref().err().cloned();
    let mut geometry_hints: Vec<GeometryHint> = own.components().filter_map(hint_of).collect();
    // Then those that only a view with a Layer Combination or a closed hole has.
    for hint in components.iter().copied().filter_map(hint_of) {
        if !geometry_hints
            .iter()
            .any(|known| known.entity_id == hint.entity_id)
        {
            geometry_hints.push(hint);
        }
    }
    let scenes = ProjectScenes {
        revision: states.revision,
        per_storey: storeys
            .iter()
            .map(|storey| scene_of(storey, views.of_storey(storey.id())))
            .collect(),
        per_view: views
            .open
            .iter()
            .zip(&below.open)
            .filter_map(view_scene)
            .collect(),
        below: storeys
            .iter()
            .zip(&below.storeys)
            .filter_map(|(storey, below)| {
                Some(SceneBelow {
                    storey_id: storey.id().to_string(),
                    scene: scene_below(below)?,
                })
            })
            .collect(),
        all_storeys: AllStoreysScene {
            surfaces: surfaces_of(&kept_of(&model_bodies), &surfaces),
            plan_hidden_slabs: only_in_model().filter_map(slab_of).collect(),
            plan_hidden_openings: only_in_model().filter_map(opening_of).collect(),
            meshes: all_meshes,
        },
        geometry_hints,
        geometry: Arc::new(SceneGeometry::of(
            &kept_of(components),
            plan_geometry.take(),
        )),
    };
    let on_storeys = states.all().flat_map(DrawnState::all_components);
    plans
        .borrow_mut()
        .end_state(on_storeys.filter_map(|component| {
            let storey = storeys
                .iter()
                .find(|storey| storey.id() == component.base_storey())?;
            Some((component.cache_key(), cut_plane(storey)))
        }));
    scenes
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
