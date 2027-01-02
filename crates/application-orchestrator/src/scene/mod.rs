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
//! with them), `mesh_store.rs` (the geometry of the scenes that went out, by Mesh Key),
//! `mesh_bytes.rs` (the binary format in which that geometry goes to the UI),
//! `plan.rs` (the floor plan of a Storey from the pieces of its components), `plan_cache.rs`
//! (those pieces in memory, and the Plan Key of each component), `plan_geometry.rs` (their
//! polygons as triangles, #662), `display_change.rs` (what another Darstellung of a view changes
//! in the scenes, #666), `pending.rs` (what of them is computed now and what comes later, #667).
//!
//! Only changed components are built again (ADR 0004): the meshes stay in memory under the
//! cache key of the component, for a wall the kernel's, and only a component with a key the
//! orchestrator does not know yet goes to the engine. `.cache/` on disk comes later.

mod appearance;
mod display_change;
mod mesh_bytes;
mod mesh_cache;
mod mesh_store;
mod opening;
mod pending;
mod plan;
mod plan_cache;
mod plan_geometry;
mod slab;
mod source;
mod stair;
mod stair_plan;
mod types;
mod visibility;
mod wall;

pub(crate) use display_change::KnownComponents;
pub use display_change::{
    ComponentPieces, ComponentRecord, ModelDisplay, SceneDisplay, ScenePlace,
};
pub use mesh_bytes::MeshBytesError;
pub(crate) use mesh_cache::{MeshCache, ProjectScenes};
pub(crate) use mesh_store::SceneGeometry;
pub use mesh_store::{ComponentMesh, FoundMeshes, MeshGeometry, MeshStore};
pub(crate) use pending::Asked;
pub use pending::PendingScenes;
pub use plan::PlanAttributes;
pub use plan_geometry::{PlanGeometry, PlanPolygon};
pub(crate) use source::ComponentSources;
pub use source::{ComponentSource, PlanPieces};
pub use types::{
    AllStoreysScene, GeometryHint, HatchKind, HatchScale, LineKind, LineTypeKind, LineTypeScale,
    OpeningKind, OutlineKind, Protrusion, SceneAppearance, SceneBelow, SceneCorner,
    SceneCutPolygon, SceneDash, SceneEmission, SceneFaceGroup, SceneHatchLine,
    SceneHatchOrientation, SceneHatchPattern, SceneLine, SceneLineType, SceneMesh, SceneOpening,
    SceneOutline, ScenePart, ScenePen, ScenePlanKey, SceneReveal, SceneSlab, SceneSlope,
    SceneSlopeDivider, SceneStair, SceneSurface, SceneWall, StoreyScene, ViewScene,
    WallConnections, WallEnd, WallEndRef,
};
pub use types::{SceneStairRise, SceneStairShape, SceneStairSpiral};

pub(crate) use appearance::{NO_LOOKS, OverrideDisplay, RenovationDisplay};
pub(crate) use visibility::ShownComponents;
