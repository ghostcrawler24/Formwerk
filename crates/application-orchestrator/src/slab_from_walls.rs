//! „Decke aus Wänden“ (#317, Zauberstab) on the open project, on the common path of every
//! change ([`Orchestrator::apply`] in `changes.rs`): the point the slab tool clicked into an
//! area that walls enclose, with the Werkzeug-Voreinstellungen of the tool *Decke*, one change
//! and one Undo Step.

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::tool_presets::new_slab_parameters;
use crate::{ChangeResult, Orchestrator, OrchestratorError, ParameterSetting};

/// Which edges of the walls the outline of „Decke aus Wänden“ follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum WallEdge {
    /// The faces of the walls towards the area (Innenkanten).
    Inside,
    /// The faces of the walls away from it, round all walls that enclose it (Außenkanten).
    Outside,
    /// The axes of the walls (Achsen).
    Axis,
}

impl From<WallEdge> for project_kernel::WallEdge {
    fn from(edge: WallEdge) -> Self {
        match edge {
            WallEdge::Inside => Self::Inside,
            WallEdge::Outside => Self::Outside,
            WallEdge::Axis => Self::Axis,
        }
    }
}

/// Input of „Decke aus Wänden“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SlabFromWalls {
    /// ID of the Storey whose walls count, e.g. `storey-ground`; the new slab stands on it.
    pub base_storey: String,
    /// The point clicked in plan, `[x, y]`, inside the area.
    pub point: [f64; 2],
    /// Which edges of the walls the outline follows.
    pub edge: WallEdge,
    /// The slab the area becomes a cut-out of; `null` for a new slab.
    pub slab_id: Option<String>,
    /// The parameters of a new slab, e.g. the Werkzeug-Voreinstellungen: thickness or
    /// Assembly, Layer.
    pub parameters: Vec<ParameterSetting>,
}

impl Orchestrator {
    /// Creates the slab of the area round `wand.point` that the walls of `wand.baseStorey`
    /// enclose, or with `wand.slabId` cuts it out of that slab, through „Änderung anwenden“ of
    /// the Project Kernel, then reloads the project through the kernel: one Undo Step „Decke
    /// aus Wänden“ or „Aussparung aus Wänden“. References of the parameters the project lacks
    /// fall back as with [`Orchestrator::create_slab`]; a cut-out takes none.
    ///
    /// An error means there is no open project, the point lies in a wall or in no area the
    /// walls enclose (the kernel's reason in the message), a parameter is unknown or of the
    /// wrong kind, or the kernel could not read or write the project folder.
    pub fn create_slab_from_walls(
        &mut self,
        wand: &SlabFromWalls,
    ) -> Result<ChangeResult, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        // A cut-out takes no parameters.
        let (parameters, notice) = match wand.slab_id {
            None => new_slab_parameters(snapshot, &wand.parameters),
            Some(_) => (Vec::new(), None),
        };
        let change = ProjectChange::CreateSlabFromWalls(project_kernel::SlabFromWalls {
            base_storey: wand.base_storey.clone(),
            point: wand.point,
            edge: wand.edge.into(),
            slab_id: wand.slab_id.clone(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        });
        let mut result = self.apply(&change)?;
        result.add_notice(notice);
        Ok(result)
    }
}
