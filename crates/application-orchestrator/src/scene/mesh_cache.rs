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
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use geometry::{CUT_PLANE_HEIGHT, GeometryEngine};
use project_kernel::{
    DerivedModel, LayerStates, ProjectSnapshot, Storey, derive_surfaces, objects_locked_for_ai,
    objects_on_locked_layers, objects_on_wireframe_layers,
};

use super::appearance::{
    Looks, NO_LOOKS, OverrideDisplay, RenovationDisplay, component_appearances, scene_appearances,
};
use super::display_change::ScenePlace;
use super::mesh_store::{KeptMesh, MeshStore, SceneGeometry};
use super::pending::{Asked, PendingScenes, storey_below};
use super::plan::PlanAttributes;
use super::plan_cache::PlanCache;
use super::source::ComponentSource;
use super::types::{
    AllStoreysScene, GeometryHint, SceneBelow, SceneMesh, ScenePart, SceneSurface, StoreyScene,
    ViewScene,
};
use super::visibility::ShownComponents;
use crate::AiAccess;
use crate::plan_views::{OpenView, PlanDisplay, PlanViews};
use crate::profile::{Profiler, Stage};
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
    /// What of them is not computed yet (#667); `None` if nothing is missing.
    pub(crate) pending: Option<PendingScenes>,
    /// The geometry of the meshes and the triangles of the floor plans of all these scenes, for the
    /// Mesh-Store once they go out.
    pub(crate) geometry: Arc<SceneGeometry>,
}

/// The Storey that shows through a floor plan and what it is drawn with there; `None` for the
/// lowest Storey and where it is drawn as in its own floor plan.
type ShownBelow<'s> = Option<(&'s Storey, PlanDisplay)>;

/// The floor plans of the scenes, each with what shows through it.
struct ScenePlans<'s> {
    /// That of each Storey, in the order of the project's Storeys.
    storeys: Vec<(&'s Storey, ShownBelow<'s>)>,
    /// That of each open Saved View with the Storey it shows, in the order they were opened.
    open: Vec<(&'s OpenView, &'s Storey, ShownBelow<'s>)>,
    /// Those drawn in any case; of the others only those whose pieces are all in memory. `None`
    /// for all of them.
    now: Option<HashSet<ScenePlace>>,
    /// Whether they are not all there are, but that of one Storey alone.
    is_part: bool,
}

impl<'s> ScenePlans<'s> {
    /// Those of a project with `storeys` drawn as `views` say, where `below` says what shows
    /// through the floor plan of a Storey drawn with a display.
    fn of(
        asked: Asked<'_>,
        storeys: &'s [Storey],
        views: &'s PlanViews,
        below: impl Fn(&'s Storey, &PlanDisplay) -> ShownBelow<'s>,
    ) -> Self {
        if let Some(only) = asked.only_storey() {
            let storey = storeys.iter().filter(|storey| storey.id() == only);
            return Self {
                storeys: storey.map(|storey| (storey, None)).collect(),
                open: Vec::new(),
                now: None,
                is_part: true,
            };
        }
        let mut plans = Self {
            storeys: storeys
                .iter()
                .map(|storey| (storey, below(storey, views.of_storey(storey.id()))))
                .collect(),
            open: views
                .open
                .iter()
                .filter_map(|view| {
                    let mut storeys = storeys.iter();
                    let storey = storeys.find(|storey| storey.id() == view.storey_id)?;
                    Some((view, storey, below(storey, &view.display)))
                })
                .collect(),
            now: None,
            is_part: false,
        };
        plans.now = match asked {
            Asked::Plans(places) => {
                let places = places.iter().filter_map(|place| {
                    place.with_scene(
                        storeys,
                        |id| plans.storey_of_view(id),
                        |place| plans.has(place),
                    )
                });
                Some(places.collect())
            }
            Asked::Everything | Asked::Storey(_) => None,
        };
        plans
    }

    /// Whether `place` has a scene of its own.
    fn has(&self, place: &ScenePlace) -> bool {
        let of_storey = |id: &str| self.storeys.iter().find(|(storey, _)| storey.id() == id);
        let of_view = |id: &str| self.open.iter().find(|(view, ..)| view.id == id);
        match place {
            ScenePlace::Storey(id) => of_storey(id).is_some(),
            ScenePlace::BelowStorey(id) => of_storey(id).is_some_and(|(_, below)| below.is_some()),
            ScenePlace::View(id) => of_view(id).is_some(),
            ScenePlace::BelowView(id) => of_view(id).is_some_and(|(.., below)| below.is_some()),
        }
    }

    fn storey_of_view(&self, view_id: &str) -> Option<&str> {
        let mut open = self.open.iter();
        open.find(|(view, ..)| view.id == view_id)
            .map(|(_, storey, _)| storey.id())
    }

    /// What each of them is drawn with.
    fn displays(&self, views: &'s PlanViews) -> Vec<&PlanDisplay> {
        let storeys = self.storeys.iter();
        let below = storeys.clone().map(|(_, below)| below);
        storeys
            .map(|(storey, _)| views.of_storey(storey.id()))
            .chain(self.open.iter().map(|(view, ..)| &view.display))
            .chain(
                below
                    .chain(self.open.iter().map(|(.., below)| below))
                    .flatten()
                    .map(|(_, display)| display),
            )
            .collect()
    }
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
    /// The components of the state drawn last whose bodies were left out (#667), in their order.
    missing: VecDeque<Box<dyn ComponentSource>>,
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

    /// Its components whose bodies have one of the cache keys `keys`, each key once, in the order
    /// of [`Self::to_build`].
    fn into_components(self, mut keys: HashSet<String>) -> VecDeque<Box<dyn ComponentSource>> {
        std::iter::once(self.own)
            .chain(self.layered.into_iter().map(|(_, state)| state))
            .flat_map(|state| {
                let in_plans = state.in_plans.into_iter().map(|plan| plan.closed_walls);
                let closed = std::iter::once(state.closed_in_model).chain(in_plans);
                let closed: Vec<_> = closed.flat_map(|walls| walls.0.into_values()).collect();
                state.components.into_iter().chain(closed)
            })
            .filter(|component| keys.remove(component.cache_key()))
            .collect()
    }
}

/// The bodies of `component` built by `engine`, or the hint why they cannot be; geometry
/// `mesh_store` already holds is shared with it.
fn build(
    component: &dyn ComponentSource,
    engine: &dyn GeometryEngine,
    mesh_store: &MeshStore,
    profiler: &Profiler,
) -> Result<Vec<KeptMesh>, GeometryHint> {
    let built = profiler.time(Stage::Occt, || component.bodies(engine));
    built.map(|meshes| {
        let geometry_version = engine.geometry_version();
        KeptMesh::of_component(meshes, component.cache_key(), geometry_version, mesh_store)
    })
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
    ///
    /// Only what is `asked` is computed (#667); what of the scenes is missing then, they name as
    /// `pending`. Nothing in memory is forgotten for not being asked.
    pub(crate) fn scenes(
        &mut self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        asked: Asked<'_>,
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
        let plans = ScenePlans::of(asked, storeys, views, |storey, display| {
            let below = storey_below(storeys, storey)?;
            Some((below, views.below(display, below, snapshot)?))
        });
        let displays = plans.displays(views);
        // What the Layer Combinations of the views show, beside the state itself.
        let layers_drawn = views.layers(asked.only_storey());
        self.layer(painter, snapshot, derived, &layers_drawn);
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
                asked.only_storey().is_none().then_some(renovation),
                &of_own,
                &looks,
            ),
            layered,
        };
        let mut components = states.to_build();
        if let Some(only) = asked.only_storey() {
            components.retain(|component| component.base_storey() == only);
        }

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
        let with_bodies = !matches!(asked, Asked::Plans(_));
        let mut missing: HashSet<String> = HashSet::new();
        progress.report(0, components.len());
        for (index, component) in components.iter().enumerate() {
            match self.built.entry(component.cache_key().to_string()) {
                Entry::Occupied(_) => profiler.cache_hit(),
                Entry::Vacant(entry) if with_bodies => {
                    entry.insert(build(*component, engine, mesh_store, profiler));
                }
                Entry::Vacant(entry) => {
                    missing.insert(entry.into_key());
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
                &plans,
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
        self.missing = states.into_components(missing);
        for (layers, keys) in keys {
            if let Some(layered) = self.layered.iter_mut().find(|state| state.layers == layers) {
                layered.keys = keys;
            }
        }
        scenes
    }

    /// Builds bodies [`Self::scenes`] left out, in its order, for about `time` and at least one;
    /// how many are still missing. It goes on where it stopped, without putting a state together
    /// again. With the last one the floor plans and bodies of the state are to be asked for anew.
    pub(crate) fn build_missing(
        &mut self,
        engine: &dyn GeometryEngine,
        mesh_store: &MeshStore,
        profiler: &Profiler,
        time: Duration,
    ) -> usize {
        let start = Instant::now();
        while let Some(component) = self.missing.pop_front() {
            if let Entry::Vacant(entry) = self.built.entry(component.cache_key().to_string()) {
                entry.insert(build(component.as_ref(), engine, mesh_store, profiler));
            }
            if start.elapsed() >= time {
                break;
            }
        }
        self.missing.len()
    }

    /// Has the bodies and floor plans `other` has in memory too, so that the next state drawn
    /// computes only what neither has: the preview of an AI Change Set is the project but for its
    /// entries.
    pub(crate) fn share(&mut self, other: &Self) {
        for (key, bodies) in &other.built {
            if !self.built.contains_key(key) {
                self.built.insert(key.clone(), bodies.clone());
            }
        }
        self.plans.share(&other.plans);
    }

    /// Makes the states the Layer Combinations `drawn` of the views of `painter` need of
    /// `snapshot`, whose derived model is `derived`, as far as they are not known yet. Of the
    /// others only those stay that a view shows of which no scene is asked for now. After a change
    /// of the project the state of a view is derived from the one the same Layers made before it, a
    /// new one from `snapshot`, so only the components that are otherwise there (#631): what is cut
    /// against each other may differ in every view.
    fn layer(
        &mut self,
        painter: &StatePainter<'_>,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
        drawn: &[&LayerStates],
    ) {
        let (mut known, mut before): (Vec<_>, Vec<_>) = std::mem::take(&mut self.layered)
            .into_iter()
            .partition(|layered| Arc::ptr_eq(&layered.base, derived));
        for &layers in drawn {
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
        let of_views = painter.views.layers(None);
        known.retain(|LayeredState { layers, .. }| {
            painter.views.kept.contains(layers) || of_views.contains(&layers)
        });
        self.layered.append(&mut known);
    }

    /// Forgets every component, e.g. when the project is closed.
    pub(crate) fn clear(&mut self) {
        self.built.clear();
        self.closed.clear();
        self.plans.clear();
        self.layered.clear();
        self.missing.clear();
    }
}

/// The scenes and geometry hints of the `states` from the `bodies` in memory of their
/// `components` and the pieces of the floor plans kept in `plans`, for which this is the next
/// state: those no floor plan draws any more leave the memory, except those of a component that
/// none shows at the moment. The floor plans `scene_plans` as the views of `painter` say, with the
/// `looks` of the Override-Regeln and View Overrides; one to come later stands there without its
/// pieces. A component whose body is not built yet is drawn: only the engine can reject it.
fn put_together(
    bodies: &Bodies,
    plans: &mut PlanCache,
    painter: &StatePainter<'_>,
    states: &DrawnStates<'_>,
    components: &[&dyn ComponentSource],
    looks: &PlanLooks<'_>,
    scene_plans: &ScenePlans<'_>,
) -> ProjectScenes {
    let views = &painter.views;
    let own = &states.own;
    let snapshot = own.snapshot;
    let storeys = snapshot.storeys();
    let cut_plane = |storey: &Storey| storey.elevation() + CUT_PLANE_HEIGHT;
    let built = |component: &dyn ComponentSource| bodies.get(component.cache_key());
    let rejected =
        |component: &dyn ComponentSource| built(component).is_some_and(|built| built.is_err());
    plans.begin_state();
    let plans = RefCell::new(plans);
    let plan_geometry = RefCell::new(Vec::new());
    let pending_plans = RefCell::new(Vec::new());
    // From the Layers as they are now, not from the cache (#171, #172); the locks as the
    // project has them, whatever a view shows (#599).
    let locked = objects_on_locked_layers(snapshot);
    let locked_for_ai = objects_locked_for_ai(snapshot);
    let meshes_of = |state: &DrawnState<'_>, components: &[&dyn ComponentSource]| {
        components
            .iter()
            .filter_map(|component| {
                let meshes = built(*component)?.as_ref().ok()?;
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
            .filter_map(|component| built(*component)?.as_ref().ok())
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
    // The parts of a scene that shows `components`, each with its `bodies` there.
    let parts_of = |components: &[&dyn ComponentSource], bodies: &[&dyn ComponentSource]| {
        components
            .iter()
            .zip(bodies)
            .filter(|(component, body)| {
                // A window or door is there by its hole in the wall too.
                !rejected(**body) || component.scene_opening().is_some()
            })
            .map(|(component, _)| {
                let entity_id = component.entity_id();
                ScenePart {
                    entity_id: entity_id.to_string(),
                    locked: locked.contains(entity_id),
                    ai_access: AiAccess::locked_if(locked_for_ai.contains(entity_id)),
                }
            })
            .collect::<Vec<ScenePart>>()
    };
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
    // The scene of a Storey for `place`, its floor plan drawn with `display`.
    let scene_of = |place: ScenePlace, storey: &Storey, display: &PlanDisplay| {
        let state = states.of(display);
        let snapshot = state.snapshot;
        let of_storey: Vec<&dyn ComponentSource> = state
            .components()
            .filter(|component| component.base_storey() == storey.id())
            .filter(|component| state.in_plan(display, component.entity_id()))
            .collect();
        let body_of = |component| state.body_in_plan(display, component);
        let bodies: Vec<&dyn ComponentSource> = of_storey.iter().copied().map(body_of).collect();
        let parts = parts_of(&of_storey, &bodies);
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
            .filter(|component| !rejected(body_of(*component)))
            .collect();
        let pen_set = display.pen_set(snapshot);
        let appearances = component_appearances(
            snapshot,
            pen_set.values,
            &display.renovation,
            looks.by(&display.overrides),
            &drawn,
        );
        let attributes = PlanAttributes::of(snapshot, pen_set.values)
            .with_options(display.options.clone())
            .with_style(display.style)
            .with_closed_openings(state.closed_in_plan(display));
        let cut_z = cut_plane(storey);
        let mut plans = plans.borrow_mut();
        let now = scene_plans.now.as_ref();
        if now.is_some_and(|now| !now.contains(&place))
            && !attributes.has_plan_in(&mut plans, &drawn, cut_z, &appearances)
        {
            pending_plans.borrow_mut().push(place);
            return StoreyScene {
                pen_set_id: pen_set.id.map(str::to_string),
                parts,
                walls,
                slabs: Some(slabs),
                openings: Some(openings),
                stairs: Some(stairs),
                plan_keys: Some(Vec::new()),
                ..StoreyScene::empty(storey.id())
            };
        }
        let plan = attributes.plan(
            &drawn,
            cut_z,
            &appearances,
            &mut plans,
            painter.mesh_store,
            painter.profiler,
        );
        plan_geometry.borrow_mut().extend(plan.geometry);
        StoreyScene {
            pen_set_id: pen_set.id.map(str::to_string),
            parts,
            cut_polygons: plan.cut_polygons,
            outlines: plan.outlines,
            hatch_patterns: plan.hatch_patterns,
            pens: plan.pens,
            lines: plan.lines,
            line_types: plan.line_types,
            storey_id: storey.id().to_string(),
            surfaces: surfaces_of(&kept_of(&bodies), &surfaces),
            walls,
            slabs: Some(slabs),
            openings: Some(openings),
            stairs: Some(stairs),
            appearances: scene_appearances(&appearances),
            plan_keys: Some(plan.plan_keys),
            meshes: meshes_of(state, &bodies),
        }
    };
    let scene_below = |place: ScenePlace, below: &ShownBelow<'_>| {
        below
            .as_ref()
            .map(|(storey, display)| scene_of(place, storey, display))
    };
    let view_scene = |(view, storey, below): &(&OpenView, &Storey, ShownBelow<'_>)| ViewScene {
        view_id: view.id.clone(),
        scene: scene_of(ScenePlace::View(view.id.clone()), storey, &view.display),
        scene_below: scene_below(ScenePlace::BelowView(view.id.clone()), below),
    };
    let hint_of = |component: &dyn ComponentSource| built(component)?.as_ref().err().cloned();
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
    // In the order of `ProjectState`, which is that of the pending ones too.
    let per_storey = scene_plans
        .storeys
        .iter()
        .map(|(storey, _)| {
            let place = ScenePlace::Storey(storey.id().to_string());
            scene_of(place, storey, views.of_storey(storey.id()))
        })
        .collect();
    let per_view = scene_plans.open.iter().map(view_scene).collect();
    let below = scene_plans
        .storeys
        .iter()
        .filter_map(|(storey, below)| {
            let storey_id = storey.id().to_string();
            Some(SceneBelow {
                scene: scene_below(ScenePlace::BelowStorey(storey_id.clone()), below)?,
                storey_id,
            })
        })
        .collect();
    let bodies_missing = components
        .iter()
        .filter(|component| built(**component).is_none());
    let on_storeys = states.all().flat_map(DrawnState::all_components);
    plans
        .borrow_mut()
        .end_state(on_storeys.filter_map(|component| {
            let storey = storeys
                .iter()
                .find(|storey| storey.id() == component.base_storey())?;
            Some((component.cache_key(), cut_plane(storey)))
        }));
    let geometry = if scene_plans.is_part {
        // With what was drawn of the state before, so that its other Storeys stay with it.
        let kept: Vec<&KeptMesh> = bodies.values().flatten().flatten().collect();
        SceneGeometry::of(&kept, plans.borrow().geometry().collect())
    } else {
        SceneGeometry::of(&kept_of(components), plan_geometry.take())
    };
    ProjectScenes {
        revision: states.revision,
        per_storey,
        per_view,
        below,
        all_storeys: AllStoreysScene {
            parts: parts_of(&in_model, &model_bodies),
            surfaces: surfaces_of(&kept_of(&model_bodies), &surfaces),
            plan_hidden_slabs: only_in_model().filter_map(slab_of).collect(),
            plan_hidden_openings: only_in_model().filter_map(opening_of).collect(),
            meshes: all_meshes,
        },
        geometry_hints,
        pending: PendingScenes::of(pending_plans.take(), bodies_missing.count()),
        geometry: Arc::new(geometry),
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
