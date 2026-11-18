//! „Decke anlegen“ (#303) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): the outline the slab tool drew (Polygon,
//! Rechteck, gedrehtes Rechteck) with the Werkzeug-Voreinstellungen of the tool *Decke*, one
//! change and one Undo Step.

use project_kernel::ProjectChange;
use serde::{Deserialize, Serialize};

use crate::tool_presets::new_slab_parameters;
use crate::{ChangeResult, Orchestrator, OrchestratorError, ParameterSetting};

/// One point of the outline of a slab (ADR 0013): where it lies in plan and the bulge of the
/// piece from it to the next point, the tangent of a quarter of the arc's central angle (0
/// straight), and the edge angle of that piece (#313).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OutlinePoint {
    /// `[x, y]` in metres, in the project's frame.
    pub point: [f64; 2],
    /// The bulge of the piece to the next point, 0 for a straight one.
    pub bulge: f64,
    /// The edge angle of the piece to the next point in degrees (#313), positive where the
    /// top of its face reaches farther out of the slab than its bottom; none upright.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub edge_angle: Option<f64>,
}

impl From<&OutlinePoint> for project_kernel::OutlinePoint {
    fn from(point: &OutlinePoint) -> Self {
        Self {
            point: point.point,
            bulge: point.bulge,
            edge_angle: point.edge_angle,
        }
    }
}

impl From<&project_kernel::OutlinePoint> for OutlinePoint {
    fn from(point: &project_kernel::OutlinePoint) -> Self {
        Self {
            point: point.point,
            bulge: point.bulge,
            edge_angle: point.edge_angle,
        }
    }
}

/// Input of „Decke anlegen“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewSlab {
    /// ID of the Base Storey, e.g. `storey-ground`: the top of the slab lies on its elevation.
    pub base_storey: String,
    /// The outline in plan, a closed ring of points, the last one joined back to the first.
    pub outline: Vec<OutlinePoint>,
    /// The parameters of the slab's Main Node, by the keys of its parameter list, e.g. the
    /// Werkzeug-Voreinstellungen: thickness or Assembly, Layer.
    pub parameters: Vec<ParameterSetting>,
}

impl Orchestrator {
    /// Creates the slab `slab` in the open project through „Änderung anwenden“ of the
    /// Project Kernel, then reloads the project through the kernel. An accepted slab is the
    /// Undo Step „Decke anlegen“.
    ///
    /// A reference the project lacks falls back instead of blocking the slab: a Layer to the
    /// first Layer, an Assembly (or one that is not for slabs) to the standard thickness
    /// without Building Material, a Building Material to none; [`ChangeResult::notice`] says
    /// which.
    ///
    /// A slab the kernel blocks, e.g. one whose outline crosses itself, is a result with
    /// [`crate::ChangeStatus::Blocked`] and the message „Die Decke wurde nicht angelegt: …“.
    /// An error means there is no open project, a parameter is unknown or of the wrong kind,
    /// or the kernel could not read or write the project folder.
    pub fn create_slab(&mut self, slab: &NewSlab) -> Result<ChangeResult, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let (parameters, notice) = new_slab_parameters(snapshot, &slab.parameters);
        let change = ProjectChange::CreateSlab(project_kernel::NewSlab {
            base_storey: slab.base_storey.clone(),
            outline: slab.outline.iter().map(Into::into).collect(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        });
        let mut result = self.apply(&change)?;
        result.add_notice(notice);
        Ok(result)
    }
}
