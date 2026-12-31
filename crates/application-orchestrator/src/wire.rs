//! The wire types of the commands and their twins in the Project Kernel: for each pair
//! exactly one conversion, which the commands of the [`crate::Orchestrator`] and the AI's
//! proposals ([`crate::ai`]) share. The kernel does not know the wire types (nor specta),
//! so the conversions live here. What does not fit into a plain `From` – a new wall or
//! window, whose parameters fall back on the project – is a method of its own.

use project_kernel::{ComponentKind, ProjectSnapshot};

use crate::WalkingLineEdit;
use crate::tool_presets::new_parameters;
use crate::{
    CadAttributeEdit, CornerMove, MoveIntoBlock, MultiplyOpening, NewDoor, NewSlab, NewSlabCutout,
    NewStair, NewWall, NewWindow, ObjectTransform, OpeningFlip, OpeningFlipKind, OpeningMove,
    OpeningRehost, OpeningTypeSave, PartPromotion, SlabFromWalls, SlabOutlineEdit, SlabSlopeEdit,
    StoreyEntry, WallAdjust, WallCurve, WallSplit, WallTrim,
};

impl NewWall {
    /// This wall for the kernel and the notice of its parameters that fell back: a
    /// reference the `snapshot` lacks is replaced as for „Wand anlegen“.
    pub(crate) fn for_kernel(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> (project_kernel::NewWall, Option<String>) {
        let (parameters, notice) = new_parameters(snapshot, &ComponentKind::Wall, &self.parameters);
        let wall = project_kernel::NewWall {
            base_storey: self.base_storey.clone(),
            start: self.start,
            end: self.end,
            parameters: parameters.into_iter().map(Into::into).collect(),
            connections: (&self.connections).into(),
        };
        (wall, notice)
    }
}

impl NewWindow {
    /// This window for the kernel and the notice of its parameters that fell back: a Layer
    /// or type the `snapshot` lacks is replaced as for „Fenster anlegen“.
    pub(crate) fn for_kernel(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> (project_kernel::NewWindow, Option<String>) {
        let (parameters, notice) =
            new_parameters(snapshot, &ComponentKind::Window, &self.parameters);
        let window = project_kernel::NewWindow {
            host_ref: self.host_ref.clone(),
            distance: self.distance,
            anchor: self.anchor.into(),
            exterior_side: self.exterior_side.into(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        };
        (window, notice)
    }
}

impl NewSlab {
    /// This slab for the kernel and the notice of its parameters that fell back: a reference
    /// the `snapshot` lacks is replaced as for „Decke anlegen“.
    pub(crate) fn for_kernel(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> (project_kernel::NewSlab, Option<String>) {
        let (parameters, notice) = new_parameters(snapshot, &ComponentKind::Slab, &self.parameters);
        let slab = project_kernel::NewSlab {
            base_storey: self.base_storey.clone(),
            outline: self.outline.iter().map(Into::into).collect(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        };
        (slab, notice)
    }
}

impl SlabFromWalls {
    /// This „Decke aus Wänden“ for the kernel and the notice of its parameters that fell
    /// back, as for „Decke anlegen“; a cut-out (`slabId`) takes no parameters.
    pub(crate) fn for_kernel(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> (project_kernel::SlabFromWalls, Option<String>) {
        let (parameters, notice) = match self.slab_id {
            None => new_parameters(snapshot, &ComponentKind::Slab, &self.parameters),
            Some(_) => (Vec::new(), None),
        };
        let slab_from_walls = project_kernel::SlabFromWalls {
            base_storey: self.base_storey.clone(),
            point: self.point,
            edge: self.edge.into(),
            slab_id: self.slab_id.clone(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        };
        (slab_from_walls, notice)
    }
}

impl NewSlabCutout {
    /// This cut-out for the kernel.
    pub(crate) fn for_kernel(&self) -> project_kernel::NewSlabCutout {
        project_kernel::NewSlabCutout {
            slab_id: self.slab_id.clone(),
            ring: self.ring.iter().map(Into::into).collect(),
        }
    }
}

impl SlabOutlineEdit {
    /// This edit of an outline for the kernel.
    pub(crate) fn for_kernel(&self) -> project_kernel::SlabOutlineEdit {
        project_kernel::SlabOutlineEdit {
            slab_id: self.slab_id.clone(),
            ring: self.ring.into(),
            operation: self.operation.clone().into(),
        }
    }
}

impl SlabSlopeEdit {
    /// This edit of the slopes for the kernel.
    pub(crate) fn for_kernel(&self) -> project_kernel::SlabSlopeEdit {
        project_kernel::SlabSlopeEdit {
            slab_id: self.slab_id.clone(),
            operation: self.operation.into(),
        }
    }
}

impl NewDoor {
    /// This door for the kernel and the notice of its parameters that fell back: a Layer or
    /// type the `snapshot` lacks is replaced as for „Tür anlegen“.
    pub(crate) fn for_kernel(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> (project_kernel::NewDoor, Option<String>) {
        let (parameters, notice) = new_parameters(snapshot, &ComponentKind::Door, &self.parameters);
        let door = project_kernel::NewDoor {
            host_ref: self.host_ref.clone(),
            distance: self.distance,
            anchor: self.anchor.into(),
            hinge_side: self.hinge_side.into(),
            swing_side: self.swing_side.into(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        };
        (door, notice)
    }
}

impl NewStair {
    /// This stair for the kernel and the notice of its parameters that fell back: a Layer or the
    /// Building Material of a part the `snapshot` lacks is replaced as for „Treppe anlegen“.
    pub(crate) fn for_kernel(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> (project_kernel::NewStair, Option<String>) {
        let (parameters, notice) =
            new_parameters(snapshot, &ComponentKind::Stair, &self.parameters);
        let stair = project_kernel::NewStair {
            base_storey: self.base_storey.clone(),
            top_storey: self.top_storey.clone(),
            walking_line: self.walking_line.clone(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        };
        (stair, notice)
    }
}

impl WalkingLineEdit {
    /// This edit of a Walking Line for the kernel.
    pub(crate) fn for_kernel(&self) -> project_kernel::WalkingLineEdit {
        project_kernel::WalkingLineEdit {
            stair_id: self.stair_id.clone(),
            operation: self.operation.into(),
        }
    }
}

impl From<&CornerMove> for project_kernel::CornerMove {
    fn from(corner_move: &CornerMove) -> Self {
        Self {
            corner: (&corner_move.corner).into(),
            target: corner_move.target,
            connections: corner_move.connections.iter().map(Into::into).collect(),
            bodies: corner_move.bodies.clone(),
            staying: corner_move.staying.clone(),
        }
    }
}

impl From<&WallSplit> for project_kernel::WallSplit {
    fn from(split: &WallSplit) -> Self {
        Self {
            wall_id: split.wall_id.clone(),
            distance: split.distance,
            target: split.target,
            connections: split.connections.iter().map(Into::into).collect(),
        }
    }
}

impl From<&WallTrim> for project_kernel::WallTrim {
    fn from(trim: &WallTrim) -> Self {
        Self {
            wall_id: trim.wall_id.clone(),
            point: trim.point,
        }
    }
}

impl From<&WallCurve> for project_kernel::WallCurve {
    fn from(curve: &WallCurve) -> Self {
        Self {
            wall_id: curve.wall_id.clone(),
            through: curve.through,
        }
    }
}

impl From<&WallAdjust> for project_kernel::WallAdjust {
    fn from(adjust: &WallAdjust) -> Self {
        Self {
            wall_ids: adjust.wall_ids.clone(),
            target_wall: adjust.target_wall.clone(),
        }
    }
}

impl From<&StoreyEntry> for project_kernel::StoreyEntry {
    fn from(storey: &StoreyEntry) -> Self {
        Self {
            id: storey.id.clone(),
            name: storey.name.clone(),
            elevation: storey.elevation,
            height: storey.height,
        }
    }
}

impl From<&ObjectTransform> for project_kernel::ObjectTransform {
    fn from(transform: &ObjectTransform) -> Self {
        Self {
            entity_ids: transform.entity_ids.clone(),
            transformation: transform.transformation.into(),
            copies: transform.copies,
        }
    }
}

impl From<&CadAttributeEdit> for project_kernel::CadAttributeEdit {
    fn from(edit: &CadAttributeEdit) -> Self {
        let settings = |settings: &[crate::ParameterSetting]| {
            settings.iter().cloned().map(Into::into).collect()
        };
        match edit {
            CadAttributeEdit::Create { kind, settings: s } => Self::Create {
                kind: (*kind).into(),
                settings: settings(s),
            },
            CadAttributeEdit::Change { id, settings: s } => Self::Change {
                id: id.clone(),
                settings: settings(s),
            },
            CadAttributeEdit::Delete { id } => Self::Delete { id: id.clone() },
        }
    }
}

impl From<&OpeningMove> for project_kernel::OpeningMove {
    fn from(opening: &OpeningMove) -> Self {
        Self {
            entity_id: opening.entity_id.clone(),
            center_distance: opening.center_distance,
        }
    }
}

impl From<&MultiplyOpening> for project_kernel::MultiplyOpening {
    fn from(multiply: &MultiplyOpening) -> Self {
        Self {
            entity_id: multiply.entity_id.clone(),
            count: multiply.count,
            distance: multiply.distance,
        }
    }
}

impl From<&OpeningRehost> for project_kernel::OpeningRehost {
    fn from(rehost: &OpeningRehost) -> Self {
        Self {
            entity_id: rehost.entity_id.clone(),
            host_ref: rehost.host_ref.clone(),
            center_distance: rehost.center_distance,
        }
    }
}

impl From<&OpeningFlip> for project_kernel::OpeningFlip {
    fn from(flip: &OpeningFlip) -> Self {
        Self {
            entity_ids: flip.entity_ids.clone(),
            flip: match flip.flip {
                OpeningFlipKind::Hinge => project_kernel::OpeningFlipKind::Hinge,
                OpeningFlipKind::Swing => project_kernel::OpeningFlipKind::Swing,
            },
        }
    }
}

impl From<&MoveIntoBlock> for project_kernel::MoveIntoBlock {
    fn from(change: &MoveIntoBlock) -> Self {
        Self {
            entity_ids: change.entity_ids.clone(),
            host_ref: change.host_ref.clone(),
        }
    }
}

impl From<&PartPromotion> for project_kernel::PartPromotion {
    fn from(promotion: &PartPromotion) -> Self {
        Self {
            entity_id: promotion.entity_id.clone(),
            part: promotion.part.clone(),
        }
    }
}

impl From<&OpeningTypeSave> for project_kernel::OpeningTypeSave {
    fn from(save: &OpeningTypeSave) -> Self {
        Self {
            entity_id: save.entity_id.clone(),
            name: save.name.clone(),
        }
    }
}
