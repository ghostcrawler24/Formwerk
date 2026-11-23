//! Die Kassetten eines Türblatts (#444): whether the panels of a panelled leaf
//! (`parameters.leaf.panels`) fit in it. Between stiles (Friese) of `stileWidth` round them and
//! between them, each panel must be wider and higher than zero, and the panels, sunk `depth`
//! into either face, must leave some of the leaf between them.

use serde_json::Value;

use super::fields::{LEAF_KIND, PANELLED, leaf_height, leaf_widths, length_of, value_of};
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::ParameterValue;

/// The code of the Validation Error that the panels do not fit in their leaf.
pub(super) const PANELS_DO_NOT_FIT: &str = "panelsDoNotFit";

/// The size of each panel of a leaf `leaf` (width and height, metres) with `rows` rows and
/// `columns` columns between stiles of `stile_width`, rounded to 1e-9 m; zero or less where
/// the stiles fill the leaf.
fn panel_size(leaf: [f64; 2], [rows, columns]: [f64; 2], stile_width: f64) -> [f64; 2] {
    let [width, height] = leaf;
    [(width, columns), (height, rows)]
        .map(|(length, count)| round_coordinate((length - (count + 1.0) * stile_width) / count))
}

/// That the panels of the panelled leaf of the door `json` do not fit in it, as the end of a
/// message after the door: the stiles fill the leaf, of a double door the narrower one, so
/// that no panel is wider or higher than zero, or twice their depth is not less than the
/// thickness of the leaf. `None` for another kind of leaf, for panels that fit and for fewer
/// than one row or column, which is an error of their bounds; also without a rough opening.
pub(super) fn panels_error(json: &Value) -> Option<String> {
    if value_of(LEAF_KIND, json) != Some(ParameterValue::Text(PANELLED.to_string())) {
        return None;
    }
    let grid = ["rows", "columns"].map(|key| length_of(&format!("leaf.panels.{key}"), json));
    if grid.iter().any(|&count| count < 1.0) {
        return None;
    }
    let leaf_width = leaf_widths(json)?.into_iter().fold(f64::INFINITY, f64::min);
    let leaf_height = leaf_height(json)?;
    let thickness = length_of("leaf.thickness", json);
    let [width, height] = panel_size(
        [leaf_width, leaf_height],
        grid,
        length_of("leaf.panels.stileWidth", json),
    );
    let depth = length_of("leaf.panels.depth", json);
    (width <= 0.0 || height <= 0.0 || 2.0 * depth >= thickness).then(|| {
        format!("leaf.panels do not fit in the leaf {leaf_width} × {leaf_height} × {thickness}")
    })
}
