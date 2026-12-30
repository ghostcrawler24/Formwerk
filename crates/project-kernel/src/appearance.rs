//! What an entry says about how a component is drawn (#587): the fields `pen`, `color` and
//! `lineTypeRef` of an object, as the Umbau-Filter has them per Renovation Status. It changes
//! only the drawing, never the component or its geometry.

use serde_json::Value;

use crate::renovation_filters::LINE_TYPE;

/// The fields of the pen and of the colour.
pub(crate) const PEN: &str = "pen";
pub(crate) const COLOR: &str = "color";

/// A look of a component; a field `None` leaves what is below.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Appearance {
    /// Pen number.
    pub pen: Option<u32>,
    /// Colour as `#rrggbb`.
    pub color: Option<String>,
    /// ID of a Line Type.
    pub line_type: Option<String>,
}

impl Appearance {
    /// What the object `json` says.
    pub fn of(json: &Value) -> Self {
        let text = |field: &str| json.get(field).and_then(Value::as_str).map(str::to_string);
        Self {
            pen: json
                .get(PEN)
                .and_then(Value::as_u64)
                .and_then(|pen| u32::try_from(pen).ok()),
            color: text(COLOR),
            line_type: text(LINE_TYPE),
        }
    }
}
