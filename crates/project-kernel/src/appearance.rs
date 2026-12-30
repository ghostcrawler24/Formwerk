//! What an entry says about how a component is drawn (#587): the fields `pen`, `color` and
//! `lineTypeRef` of an object, as the Umbau-Filter has them per Renovation Status, and besides
//! `fill` and `visibility`, which an Override-Regel has too (#590). It changes only the drawing,
//! never the component or its geometry.

use serde_json::Value;

use crate::renovation_filters::LINE_TYPE;

/// The fields of the pen and of the colour.
pub(crate) const PEN: &str = "pen";
pub(crate) const COLOR: &str = "color";

/// The field of the colour that fills the cut areas (#590).
pub(crate) const FILL: &str = "fill";
/// The field that shows or hides the component (#590); missing, it leaves what is below.
pub(crate) const VISIBILITY: &str = "visibility";
/// The values of [`VISIBILITY`] with their labels.
pub(crate) const VISIBILITIES: [(&str, &str); 2] = [(SHOWN, "Sichtbar"), (HIDDEN, "Ausgeblendet")];
const SHOWN: &str = "visible";
const HIDDEN: &str = "hidden";

/// A look of a component; a field `None` leaves what is below.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Appearance {
    /// Pen number.
    pub pen: Option<u32>,
    /// Colour as `#rrggbb`.
    pub color: Option<String>,
    /// ID of a Line Type.
    pub line_type: Option<String>,
    /// Colour as `#rrggbb` that fills the cut areas in the place of their hatch (#590).
    pub fill: Option<String>,
    /// Whether the floor plan shows the component (#590).
    pub visible: Option<bool>,
}

impl Appearance {
    /// The pen, the colour and the Line Type of the object `json`, e.g. of a Renovation Status.
    pub fn of(json: &Value) -> Self {
        Self {
            pen: json
                .get(PEN)
                .and_then(Value::as_u64)
                .and_then(|pen| u32::try_from(pen).ok()),
            color: text(json, COLOR),
            line_type: text(json, LINE_TYPE),
            ..Self::default()
        }
    }

    /// Everything the object `json` of an override says (#590): also the fill and the
    /// visibility.
    pub fn of_override(json: &Value) -> Self {
        Self {
            fill: text(json, FILL),
            visible: match json.get(VISIBILITY).and_then(Value::as_str) {
                Some(SHOWN) => Some(true),
                Some(HIDDEN) => Some(false),
                _ => None,
            },
            ..Self::of(json)
        }
    }
}

fn text(json: &Value, field: &str) -> Option<String> {
    json.get(field).and_then(Value::as_str).map(str::to_string)
}
