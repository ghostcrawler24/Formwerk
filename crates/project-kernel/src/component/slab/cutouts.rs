//! Die Aussparungen der Decke (#307, ADR 0013): `placement.cutouts`, a list of rings in the
//! format of the outline, each a hole through all layers. They lie inside the outline apart
//! from it and apart from each other; the kernel keeps them so when it writes them
//! („Aussparung anlegen“, `slab_cutout.rs`), and a file in which they do not is a
//! Validation Error. Cut-out `k` is counted from 1, like its faces `cutout-<k>-edge-<n>`.

use serde_json::Value;

use super::outline::{OutlinePoint, read_outline, slab_outline, validate_ring, vertices};
use crate::ProjectRecord;
use crate::polygon::{Vertex, crosses_itself, encloses_area, relation};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;

/// The cut-outs of the slab `json`, `placement.cutouts`: none without the field; `None` if it
/// is there but no list of rings of points with `point` [x, y] and `bulge`.
pub(crate) fn slab_cutouts(json: &Value) -> Option<Vec<Vec<OutlinePoint>>> {
    match json.pointer("/placement/cutouts") {
        Some(cutouts) => cutouts.as_array()?.iter().map(read_outline).collect(),
        None => Some(Vec::new()),
    }
}

/// The Validation Errors of the cut-outs of `record`, the slab `json`: a field that is no list
/// of rings; then for each cut-out the errors of its ring as for the outline, and one that
/// does not lie inside the outline, touches it, or overlaps or touches a cut-out before it.
/// How rings with arcs lie to each other is checked once #308 cuts arcs.
pub(super) fn validate_cutouts(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    if json.pointer("/placement/cutouts").is_none() {
        return;
    }
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let Some(cutouts) = slab_cutouts(json) else {
        diagnostics.push(error(format!(
            "slab {id} placement.cutouts must be a list of rings, each a list of points with point [x, y] and bulge"
        )));
        return;
    };
    // Only an outline that passes its own checks tells where a cut-out lies.
    let outline = slab_outline(json)
        .map(|outline| vertices(&outline))
        .filter(|outline| encloses_area(outline) && !crosses_itself(outline));
    let mut sound: Vec<(usize, Vec<Vertex>)> = Vec::new();
    for (index, cutout) in cutouts.iter().enumerate() {
        let number = index + 1;
        let before = diagnostics.len();
        validate_ring(
            record,
            json,
            &format!("cut-out {number}"),
            cutout,
            diagnostics,
        );
        if diagnostics.len() > before {
            continue;
        }
        let ring = vertices(cutout);
        if let Some(outline) = &outline
            && let Ok(lying) = relation(&ring, outline)
        {
            if lying.outside {
                diagnostics.push(error(format!(
                    "slab {id} cut-out {number} must lie inside placement.outline"
                )));
            } else if lying.touches {
                diagnostics.push(error(format!(
                    "slab {id} cut-out {number} touches placement.outline"
                )));
            }
        }
        for (other, earlier) in &sound {
            if let (Ok(lying), Ok(around)) = (relation(&ring, earlier), relation(earlier, &ring))
                && (lying.touches || lying.inside || around.inside)
            {
                diagnostics.push(error(format!(
                    "slab {id} cut-out {number} overlaps or touches cut-out {other}"
                )));
            }
        }
        sound.push((number, ring));
    }
}
