//! Scene of each Storey: the display meshes of its walls, one per layer, built by the
//! [`GeometryEngine`](geometry::GeometryEngine) from the Project Kernel's typed wall
//! parameters, the table of the Surfaces they use, a geometry hint for every wall the engine
//! rejects, and the data of each wall the tools and the hotspots of the viewport work with
//! (axis, thickness, reference side, connections). For the floor plan it holds the walls'
//! cut at the cut plane and its lines by kind, with the tables of the Hatch Patterns and
//! pens it is drawn with. For the 3D view, the scene of all Storeys holds the meshes of every
//! Storey together. Each open Saved View has a scene of
//! its Storey of its own (#583). Components on a hidden Layer are left out of every scene. The meshes of
//! components on a Layer shown as wireframe say so; the 3D view draws only their edges.
//! Those on a locked Layer stay, their walls and meshes marked `locked` (#171). Walls and
//! meshes carry the AI Access of their 3D Object (#225).
//!
//! Each Component Kind gives the scene its components through one interface, the
//! Bauteil-Quelle [`ComponentSource`] (#266): ID, Base Storey, cache key, bodies and the
//! pieces of the floor plan at the cut plane. The wall is one (`wall.rs`); a further kind is
//! an adapter of its own beside it. The parts: `types.rs` (the data types the UI gets),
//! `source.rs` (the interface), `mesh_cache.rs` (the bodies in memory and the scenes built
//! with them), `plan.rs` (the floor plan of a Storey from the pieces of its components).
//!
//! Only changed components are built again (ADR 0004): the meshes stay in memory under the
//! cache key of the component, for a wall the kernel's, and only a component with a key the
//! orchestrator does not know yet goes to the engine. `.cache/` on disk comes later.

mod appearance;
mod mesh_cache;
mod opening;
mod plan;
mod slab;
mod source;
mod stair;
mod stair_plan;
mod types;
mod visibility;
mod wall;

pub(crate) use mesh_cache::{MeshCache, ProjectScenes};
pub use plan::PlanAttributes;
pub(crate) use source::ComponentSources;
pub use source::{ComponentSource, PlanPieces};
pub use types::{
    AllStoreysScene, GeometryHint, HatchKind, HatchScale, LineKind, LineTypeKind, LineTypeScale,
    OpeningKind, OutlineKind, Protrusion, SceneAppearance, SceneBelow, SceneCorner,
    SceneCutPolygon, SceneDash, SceneEmission, SceneFaceGroup, SceneHatchLine,
    SceneHatchOrientation, SceneHatchPattern, SceneLine, SceneLineType, SceneMesh, SceneOpening,
    SceneOutline, ScenePen, SceneReveal, SceneSlab, SceneSlope, SceneSlopeDivider, SceneStair,
    SceneSurface, SceneWall, StoreyScene, ViewScene, WallConnections, WallEnd, WallEndRef,
};
pub use types::{SceneStairRise, SceneStairShape, SceneStairSpiral};

pub(crate) use appearance::{NO_LOOKS, OverrideDisplay, RenovationDisplay};
pub(crate) use visibility::ShownComponents;
