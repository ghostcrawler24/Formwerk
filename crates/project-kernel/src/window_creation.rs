//! „Fenster anlegen“ (#331): a new window in a wall, a Subblock in its folder
//! (`objects/<wall-id>/<window-id>.json`) in the coordinate frame of its host, made like every
//! opening (`opening_creation.rs`). The UI sends the anchor point it placed (linke Kante,
//! Mitte, rechte Kante) and the exterior side from its second click.

use crate::component::opening::typed::WallSide;
use crate::component::window::fields::{self, EXTERIOR_SIDE, window_fields};
use crate::component_kind::ComponentKind;
use crate::object_parameters::ParameterSetting;
use crate::opening_creation::{NewOpening, OpeningAnchor, create_opening, side_setting};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Fenster anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewWindow {
    /// ID of the wall that hosts the window.
    pub host_ref: String,
    /// Distance of the anchor point along the axis of the wall from its start, on an arc
    /// along the arc.
    pub distance: f64,
    /// Which point of the window `distance` gives.
    pub anchor: OpeningAnchor,
    /// The side of the wall that faces outside (`parameters.exteriorSide`), from the second
    /// click of the tool; it wins over an `exteriorSide` of the parameters.
    pub exterior_side: WallSide,
    /// The parameters of the window's Main Node, by the keys of its parameter list (see
    /// [`crate::parameter_list`]), written over the standard values of a new window, e.g.
    /// `width`, `height` and `sillHeight`. Without `layerRef` the window goes on the Layer
    /// „Wand“, else on the first. An unknown key or a value of the wrong kind is an invalid
    /// change.
    pub parameters: Vec<ParameterSetting>,
}

/// „Fenster anlegen“: the ID of the new window, its record in the folder of its wall and
/// `id-counters.json` with the counter of the ID (see [`create_opening`]); its exterior side
/// from the tool.
pub(crate) fn create_window(
    snapshot: &ProjectSnapshot,
    window: &NewWindow,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    create_opening(
        snapshot,
        NewOpening {
            kind: ComponentKind::Window,
            schema: window_fields(),
            write: fields::write,
            host_ref: &window.host_ref,
            distance: window.distance,
            anchor: window.anchor,
            parameters: &window.parameters,
            sides: vec![side_setting(EXTERIOR_SIDE, window.exterior_side.value())],
        },
    )
}
