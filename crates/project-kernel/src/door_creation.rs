//! „Tür anlegen“ (#335): a new door in a wall, a Subblock in its folder
//! (`objects/<wall-id>/<door-id>.json`) in the coordinate frame of its host, made like every
//! opening (`opening_creation.rs`). The UI sends the anchor point it placed and the quadrant of
//! the second click as hinge side and swing side; only the centre and the two sides are
//! stored.

use crate::component::door::fields::{
    self, HINGE_SIDE, SLIDE_TO, SLIDING, SWING_SIDE, door_fields,
};
use crate::component::opening::typed::WallSide;
use crate::component_kind::ComponentKind;
use crate::object_parameters::{ParameterSetting, ParameterValue};
use crate::opening_creation::{NewOpening, OpeningAnchor, create_opening, side_setting};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Tür anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDoor {
    /// ID of the wall that hosts the door.
    pub host_ref: String,
    /// Distance of the anchor point along the axis of the wall from its start, on an arc
    /// along the arc.
    pub distance: f64,
    /// Which point of the door `distance` gives.
    pub anchor: OpeningAnchor,
    /// The hinge side (`parameters.hingeSide`): `left` for the hinge at the edge nearer the
    /// start of the axis, `right` for the one nearer its end; with `swing_side` the quadrant
    /// of the second click of the tool, it wins over a `hingeSide` of the parameters.
    pub hinge_side: WallSide,
    /// The side of the wall the leaf opens to (`parameters.swingSide`); it wins over a
    /// `swingSide` of the parameters.
    pub swing_side: WallSide,
    /// The parameters of the door's Main Node, by the keys of its parameter list (see
    /// [`crate::parameter_list`]), written over the standard values of a new door, e.g.
    /// `width`, `height` and `leaf.thickness`. Without `layerRef` the door goes on the Layer
    /// „Wand“, else on the first. An unknown key, a computed value or a value of the wrong kind
    /// is an invalid change.
    pub parameters: Vec<ParameterSetting>,
}

/// „Tür anlegen“: the ID of the new door, its record in the folder of its wall and
/// `id-counters.json` with the counter of the ID (see [`create_opening`]); its hinge side and
/// its swing side from the tool. A sliding door (`doorKind` `sliding` among the parameters, #442)
/// has no hinge: the side of the tool's hinge is the direction it runs to (`slideTo`).
pub(crate) fn create_door(
    snapshot: &ProjectSnapshot,
    door: &NewDoor,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let sliding = door
        .parameters
        .iter()
        .rfind(|setting| setting.key == fields::DOOR_KIND)
        .is_some_and(|setting| setting.value == Some(ParameterValue::Text(SLIDING.to_string())));
    let mut sides = vec![
        side_setting(HINGE_SIDE, door.hinge_side.value()),
        side_setting(SWING_SIDE, door.swing_side.value()),
    ];
    if sliding {
        sides.push(side_setting(SLIDE_TO, door.hinge_side.value()));
    }
    create_opening(
        snapshot,
        NewOpening {
            kind: ComponentKind::Door,
            schema: door_fields(),
            write: fields::write,
            host_ref: &door.host_ref,
            distance: door.distance,
            anchor: door.anchor,
            parameters: &door.parameters,
            sides,
        },
    )
}
