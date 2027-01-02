//! The interface through which each Component Kind gives the scene its components
//! (Bauteil-Quelle, #266): their ID, Base Storey and cache key, their bodies for the 3D view
//! and their pieces of the floor plan at the cut plane. The wall is one (`wall.rs`); a
//! further kind, like the slab, is an adapter of its own beside it.

use std::collections::BTreeSet;
use std::sync::Arc;

use geometry::GeometryEngine;
use project_kernel::{DerivedModel, ProjectSnapshot};

use super::mesh_store::ComponentMesh;
use super::opening::opening_sources;
use super::plan::PlanAttributes;
use super::slab::slab_sources;
use super::stair::stair_sources;
use super::types::{
    GeometryHint, SceneCutPolygon, SceneLine, SceneOpening, SceneOutline, SceneSlab, SceneStair,
    SceneWall,
};
use super::wall::wall_sources;

/// A component as the scene builds it: a 3D Object of a Component Kind with its bodies and
/// its pieces of the floor plan.
///
/// The scene shows a component only if its Base Storey is a Storey of the project and its
/// Layer is shown; it marks its meshes wireframe, locked and locked for the AI from the
/// Layers and the record as they are now, by its ID.
pub trait ComponentSource: Send {
    /// ID of the component's 3D Object.
    fn entity_id(&self) -> &str;

    /// ID of the component's Base Storey: the scene of that Storey holds it.
    fn base_storey(&self) -> &str;

    /// The key under which the scene keeps the component's bodies in memory: it changes
    /// whenever the bodies or the pieces of the floor plan do, and only a component with a key
    /// the scene does not know yet is built (ADR 0004). What the pieces take from the CAD
    /// Attributes they are drawn with need not be in it.
    fn cache_key(&self) -> &str;

    /// The display meshes of the component, one per layer in their order, built by `engine`,
    /// with the Surfaces of their faces; or the geometry hint if the component cannot be built.
    /// A component with a hint has no pieces in the floor plan.
    fn bodies(&self, engine: &dyn GeometryEngine) -> Result<Vec<ComponentMesh>, GeometryHint>;

    /// The component as a view shows it whose Umbau-Filter hides the windows and doors `closed`
    /// (#655): with bodies that are whole where those are, under a cache key of their own, which
    /// is the same for the same component and the same of its openings. None for a component
    /// without a hole of any of them: its bodies are those of [`Self::bodies`]. The pieces of the
    /// floor plan are always asked of the component itself, which learns from the
    /// [`PlanAttributes`] what is closed.
    fn with_closed_openings(&self, _closed: &BTreeSet<String>) -> Option<Box<dyn ComponentSource>> {
        None
    }

    /// The pieces of the floor plan of the component with the cut plane at the height
    /// `cut_z`, drawn with the CAD Attributes `attributes`. The scene keeps them (#624): the
    /// same cache key, height and answers of `attributes` give the same pieces.
    fn plan_pieces(&self, cut_z: f64, attributes: &PlanAttributes) -> PlanPieces;

    /// The data the tools and the hotspots of the viewport work with, for a wall
    /// (`StoreyScene::walls`); none for a component of any other kind.
    fn scene_wall(&self) -> Option<SceneWall> {
        None
    }

    /// The data of a slab (`StoreyScene::slabs`, #303); none for a component of any other
    /// kind.
    fn scene_slab(&self) -> Option<SceneSlab> {
        None
    }

    /// The data of a window or door (`StoreyScene::openings`, #331); none for a component of
    /// any other kind.
    fn scene_opening(&self) -> Option<SceneOpening> {
        None
    }

    /// The data of a stair (`StoreyScene::stairs`, #609); none for a component of any other
    /// kind.
    fn scene_stair(&self) -> Option<SceneStair> {
        None
    }
}

/// The pieces of the floor plan of one component: its cut areas with a fill, its outlines
/// and its lines, each in the order it draws them. The scene adds the tables of the Hatch
/// Patterns, pens and Line Types they name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanPieces {
    /// The cut areas whose Building Material has a cut fill, as `StoreyScene::cut_polygons`.
    pub cut_polygons: Vec<SceneCutPolygon>,
    /// The outlines of the cut areas and the view lines, as `StoreyScene::outlines`.
    pub outlines: Vec<SceneOutline>,
    /// The lines by kind, as `StoreyScene::lines`.
    pub lines: Vec<SceneLine>,
    /// Lines after those that keep their Line Type, whatever an Umbau-Filter, an Override-Regel
    /// or a View Override draws the component with: it is part of what they say, e.g. that a
    /// piece of a stair lies above the cut plane, and dashes would break up a number.
    pub symbols: Vec<SceneLine>,
    /// What the outlines cover without the cut-outs in them, one polygon per outline in their
    /// order, where there are cut-outs; empty: the outlines themselves. The scene does not name
    /// them, only their triangles do (`PlanGeometry::areas`).
    pub areas: Vec<Vec<[f64; 2]>>,
}

/// The sources of the components of one kind in a snapshot with its derived model.
type SourcesOf =
    Box<dyn Fn(&ProjectSnapshot, &Arc<DerivedModel>) -> Vec<Box<dyn ComponentSource>> + Send>;

/// The Component Kinds of the scene: the wall, the slab, the window and door and the stair,
/// which it always knows, then those the orchestrator was given (`Orchestrator::add_component_sources`).
pub(crate) struct ComponentSources {
    kinds: Vec<SourcesOf>,
}

impl Default for ComponentSources {
    /// The wall, the slab (#303), the window and door (#331) and the stair (#605).
    fn default() -> Self {
        Self {
            kinds: vec![
                Box::new(wall_sources),
                Box::new(|_, derived| slab_sources(derived)),
                Box::new(|_, derived| opening_sources(derived)),
                Box::new(|_, derived| stair_sources(derived)),
            ],
        }
    }
}

impl ComponentSources {
    /// Adds a kind whose components `sources` gives for each snapshot.
    pub(crate) fn add(
        &mut self,
        sources: impl Fn(&ProjectSnapshot) -> Vec<Box<dyn ComponentSource>> + Send + 'static,
    ) {
        self.kinds
            .push(Box::new(move |snapshot, _| sources(snapshot)));
    }

    /// The components of `snapshot` of every kind, in the order the kinds were added. All of
    /// them share `derived`, the derived model of `snapshot`, so nothing is derived twice
    /// (#496).
    pub(super) fn of(
        &self,
        snapshot: &ProjectSnapshot,
        derived: &Arc<DerivedModel>,
    ) -> Vec<Box<dyn ComponentSource>> {
        self.kinds
            .iter()
            .flat_map(|kind| kind(snapshot, derived))
            .collect()
    }
}
