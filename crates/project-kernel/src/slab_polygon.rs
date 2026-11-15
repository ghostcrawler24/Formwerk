//! „Polygon addieren“ und „Polygon abziehen“ (#310, ADR 0013): the two operations of
//! „Umriss bearbeiten“ (`slab_edit.rs`) that unite a drawn polygon with a ring or take it away,
//! arcs included (`polygon::union`, `polygon::difference`, #308).
//!
//! On the outline the polygon is added to or taken from the slab, which is the outline without
//! its cut-outs: added, it widens the outline and closes the cut-outs it covers, in part or
//! wholly; taken, it narrows the outline, and where it lies wholly inside it makes a cut-out
//! (merging with those it overlaps). On a cut-out the polygon is added to or taken from the
//! hole: it makes it bigger or smaller. A result that would cut the slab in pieces, leave an
//! island of it inside a cut-out or take it away is an invalid change.

use crate::ProjectKernelError;
use crate::component::slab::outline::{OutlinePoint, vertices};
use crate::polygon::{
    Vertex, crosses_itself, difference, encloses_area, relation, reversed, signed_area, union,
};
use crate::slab_cutout::{Beyond, like, place_cutout};
use crate::slab_edit::{OutlineRing, fit_cutouts};

/// The polygon `points` drawn by the user as a ring: an error unless every coordinate is
/// finite, it has three points (two joined by an arc are enough) and it encloses an area
/// without crossing itself.
pub(crate) fn drawn_polygon(points: &[OutlinePoint]) -> Result<Vec<Vertex>, ProjectKernelError> {
    let invalid = |reason: &str| ProjectKernelError::invalid_change(reason.to_string());
    if points.iter().any(|vertex| {
        !(vertex.point.iter().all(|value| value.is_finite()) && vertex.bulge.is_finite())
    }) {
        return Err(invalid("the points of the polygon must be finite"));
    }
    let drawn = vertices(points);
    let arc = drawn.iter().any(|vertex| vertex.bulge != 0.0);
    if drawn.len() < 3 && !(drawn.len() == 2 && arc) {
        return Err(invalid("the polygon must have at least 3 points"));
    }
    if !encloses_area(&drawn) {
        return Err(invalid("the polygon must enclose an area"));
    }
    if crosses_itself(&drawn) {
        return Err(invalid("the polygon crosses itself"));
    }
    Ok(drawn)
}

/// What the polygon does to the ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Combine {
    Add,
    Subtract,
}

/// The rings `outline` and `cutouts` of the slab `slab_id` with the polygon `drawn` added to or
/// taken from `ring` (see the module). `cutouts` become the new cut-outs; the outline the
/// result if it changes, else `None`.
pub(crate) fn combine_polygon(
    slab_id: &str,
    ring: OutlineRing,
    outline: &[Vertex],
    cutouts: &mut Vec<Vec<Vertex>>,
    drawn: Vec<Vertex>,
    how: Combine,
) -> Result<Option<Vec<Vertex>>, ProjectKernelError> {
    match ring {
        OutlineRing::Outline => match how {
            Combine::Add => add_to_outline(slab_id, outline, cutouts, &drawn),
            Combine::Subtract => subtract_from_outline(slab_id, outline, cutouts, drawn),
        },
        OutlineRing::Cutout(index) => {
            if index >= cutouts.len() {
                return Err(invalid(format!("{slab_id} has no cut-out {}", index + 1)));
            }
            let cutout = cutouts.remove(index);
            on_cutout(slab_id, outline, cutouts, index, cutout, &drawn, how)
        }
    }
}

fn invalid(reason: String) -> ProjectKernelError {
    ProjectKernelError::invalid_change(reason)
}

/// The rings of `rings` that run counter-clockwise round an area, and the others (holes in
/// it) turned to run counter-clockwise too.
fn outers_and_holes(rings: Vec<Vec<Vertex>>) -> (Vec<Vec<Vertex>>, Vec<Vec<Vertex>>) {
    let (outers, holes): (Vec<_>, Vec<_>) =
        rings.into_iter().partition(|ring| signed_area(ring) > 0.0);
    (outers, holes.iter().map(|hole| reversed(hole)).collect())
}

/// Whether `a` and `b` have no area in common: apart, or touching along a line or in a point.
fn apart(a: &[Vertex], b: &[Vertex]) -> bool {
    let (ab, ba) = (relation(a, b), relation(b, a));
    !ab.inside && !ba.inside && (ab.outside || ba.outside)
}

/// „Polygon addieren“ on the outline: the outline united with `drawn`, the cut-outs it covers
/// closed in part or wholly.
fn add_to_outline(
    slab_id: &str,
    outline: &[Vertex],
    cutouts: &mut Vec<Vec<Vertex>>,
    drawn: &[Vertex],
) -> Result<Option<Vec<Vertex>>, ProjectKernelError> {
    let (mut outers, holes) = outers_and_holes(union(outline, drawn));
    if outers.len() != 1 {
        return Err(invalid(format!(
            "the polygon would not join the outline of {slab_id}: it lies apart from it or \
             touches it in a point"
        )));
    }
    let widened = outers.remove(0);
    if crosses_itself(&widened) {
        return Err(invalid(format!(
            "the polygon would make the outline of {slab_id} touch itself in a point"
        )));
    }
    // Only an outline the polygon reaches beyond changes.
    let mut new_outline = relation(drawn, outline)
        .outside
        .then(|| like(widened, outline));

    // The cut-outs without the part the polygon covers; what is left of one takes its place.
    let mut here = new_outline.clone().unwrap_or_else(|| outline.to_vec());
    let mut placed: Vec<Vec<Vertex>> = Vec::new();
    for (index, cutout) in cutouts.iter().enumerate() {
        if apart(cutout, drawn) {
            placed.push(cutout.clone());
            continue;
        }
        let (rest, islands) = outers_and_holes(difference(cutout, drawn));
        if !islands.is_empty() {
            return Err(invalid(format!(
                "the polygon would leave an island of {slab_id} inside cut-out {}",
                index + 1
            )));
        }
        for piece in rest {
            let at = placed.len();
            let piece = like(piece, cutout);
            if let Some(indented) =
                place_cutout(slab_id, &here, &mut placed, piece, at, Beyond::Indents)?
            {
                here = indented;
                new_outline = Some(here.clone());
            }
        }
    }
    // What the union enclosed outside the slab is a cut-out.
    for hole in holes {
        let at = placed.len();
        if let Some(indented) =
            place_cutout(slab_id, &here, &mut placed, hole, at, Beyond::Indents)?
        {
            here = indented;
            new_outline = Some(here.clone());
        }
    }
    *cutouts = placed;
    Ok(new_outline)
}

/// „Polygon abziehen“ on the outline: the outline without `drawn`; wholly inside, `drawn` is a
/// new cut-out.
fn subtract_from_outline(
    slab_id: &str,
    outline: &[Vertex],
    cutouts: &mut Vec<Vec<Vertex>>,
    drawn: Vec<Vertex>,
) -> Result<Option<Vec<Vertex>>, ProjectKernelError> {
    if apart(outline, &drawn) {
        return Err(invalid(format!("the polygon lies outside {slab_id}")));
    }
    let lying = relation(&drawn, outline);
    if !lying.outside && !lying.touches && lying.inside {
        // Wholly inside: a cut-out like one drawn there, merging with those it meets.
        let at = cutouts.len();
        return place_cutout(slab_id, outline, cutouts, drawn, at, Beyond::Indents);
    }
    let (mut outers, holes) = outers_and_holes(difference(outline, &drawn));
    let narrowed = match outers.len() {
        0 => {
            return Err(invalid(format!(
                "the polygon would take away all of {slab_id}"
            )));
        }
        1 => outers.remove(0),
        _ => {
            return Err(invalid(format!(
                "the polygon would cut {slab_id} in pieces"
            )));
        }
    };
    if crosses_itself(&narrowed) {
        return Err(invalid(format!(
            "the polygon would make the outline of {slab_id} touch itself in a point"
        )));
    }
    let narrowed = like(narrowed, outline);
    // A cut-out the polygon covers wholly goes with the part of the slab it took away.
    cutouts.retain(|cutout| {
        let lying = relation(cutout, &narrowed);
        !(lying.outside && !lying.inside)
    });
    let mut here = fit_cutouts(slab_id, narrowed, cutouts)?;
    for hole in holes {
        let at = cutouts.len();
        if let Some(indented) = place_cutout(slab_id, &here, cutouts, hole, at, Beyond::Indents)? {
            here = indented;
        }
    }
    Ok(Some(here))
}

/// „Polygon addieren“ and „Polygon abziehen“ on the cut-out `cutout`, which was at `index` and
/// is not among `cutouts`: the hole united with `drawn` or without it; what is left of it goes
/// back to its place.
fn on_cutout(
    slab_id: &str,
    outline: &[Vertex],
    cutouts: &mut Vec<Vec<Vertex>>,
    index: usize,
    cutout: Vec<Vertex>,
    drawn: &[Vertex],
    how: Combine,
) -> Result<Option<Vec<Vertex>>, ProjectKernelError> {
    let number = index + 1;
    let rings = match how {
        Combine::Add => union(&cutout, drawn),
        Combine::Subtract => {
            if apart(&cutout, drawn) {
                return Err(invalid(format!(
                    "the polygon lies outside cut-out {number} of {slab_id}"
                )));
            }
            difference(&cutout, drawn)
        }
    };
    let (outers, islands) = outers_and_holes(rings);
    if !islands.is_empty() {
        return Err(invalid(format!(
            "the polygon would leave an island of {slab_id} inside cut-out {number}"
        )));
    }
    if outers.is_empty() {
        return Err(invalid(format!(
            "the polygon would take away all of cut-out {number} of {slab_id}"
        )));
    }
    if how == Combine::Add && outers.len() > 1 {
        return Err(invalid(format!(
            "the polygon would not join cut-out {number} of {slab_id}: it lies apart from it \
             or touches it in a point"
        )));
    }
    let mut new_outline = None;
    let mut here = outline.to_vec();
    for (offset, piece) in outers.into_iter().enumerate() {
        let piece = like(piece, &cutout);
        if let Some(indented) = place_cutout(
            slab_id,
            &here,
            cutouts,
            piece,
            index + offset,
            Beyond::Indents,
        )? {
            here = indented;
            new_outline = Some(here.clone());
        }
    }
    Ok(new_outline)
}
