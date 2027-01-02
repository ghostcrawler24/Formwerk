//! Die Decke unter der Öffnung (#348): what the height reference `slabTop` measures from. Of
//! the slabs on the Base Storey of the wall whose outline holds the centre of the opening in
//! plan (not in a cut-out) and whose top there, with its slope, lies below the top of the
//! wall, the one whose top lies nearest the foot of the wall; the first of them in the order
//! of the snapshot's 3D Objects where two lie as near. A slab over the room, its top at or
//! above the top of the wall, is no slab below the opening (#448). It is never stored: the
//! kernel finds it again for every derivation, and it stands in the cache key of the opening
//! and of its wall, no other slab.

use serde_json::Value;

use super::OpeningPlacement;
use super::height::HeightReference;
use crate::ProjectSnapshot;
use crate::component::cache_inputs::{CacheInput, met_inputs};
use crate::component::slab::typed::slab_top_at;
use crate::numerical_interpretation::{resolved_wall_height, wall_axis, wall_axis_arc};
use crate::representation::{object_host_reference, string_field};

/// The slab below an opening and the height of its top at the centre of the opening.
pub(super) struct SlabBelow {
    pub(super) id: String,
    /// In project coordinates (metres).
    pub(super) top: f64,
}

/// The slab below the opening `json` in its wall `host_json` (see the module); `None` without
/// one or where the centre of the opening cannot be read.
pub(super) fn slab_below(
    snapshot: &ProjectSnapshot,
    host_json: &Value,
    json: &Value,
) -> Option<SlabBelow> {
    let centre = centre_in_plan(host_json, OpeningPlacement::of(json)?.center_distance)?;
    let floor = wall_axis(host_json)?[0][2];
    let wall_top = resolved_wall_height(snapshot, host_json).map(|height| floor + height);
    let base_storey = host_json
        .get("references")
        .and_then(|references| string_field(references, "baseStorey"))?;
    snapshot
        .slabs_near(base_storey, centre)
        .filter_map(|object| {
            let slab = snapshot.record(object.record_path())?.json()?;
            let top = slab_top_at(snapshot, slab, centre)?;
            wall_top
                .is_none_or(|wall_top| top < wall_top)
                .then_some(())?;
            Some(SlabBelow {
                id: object.id().to_string(),
                top,
            })
        })
        .min_by(|a, b| (a.top - floor).abs().total_cmp(&(b.top - floor).abs()))
}

/// The slab the opening `json` measures its height from with the reference `slabTop`, as
/// [`met_inputs`] gives it, else nothing, so that the cache key of an opening with another
/// reference stays as it was.
pub(super) fn slab_below_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    if HeightReference::of(json) != Some(HeightReference::SlabTop) {
        return Vec::new();
    }
    let Some(slab) = slab_below_in_host(snapshot, json) else {
        return Vec::new();
    };
    let below = CacheInput::new(&slab.id, "\n# below ".to_string());
    std::iter::once(below)
        .chain(met_inputs(snapshot, std::slice::from_ref(&slab.id)))
        .collect()
}

/// The slab below the opening `json` in the wall it names as its host.
fn slab_below_in_host(snapshot: &ProjectSnapshot, json: &Value) -> Option<SlabBelow> {
    let host = snapshot.first_object(object_host_reference(json)?)?;
    slab_below(snapshot, snapshot.record(host.record_path())?.json()?, json)
}

/// The ID of the slab the opening `json`, its values resolved with its type, measures its
/// height from, none where no slab is below; `None` with another reference than `slabTop`,
/// which searches for none. The second leg of a corner window searches for none of its own: its
/// height is that of the first (`corner.rs`).
pub(super) fn searched_slab(snapshot: &ProjectSnapshot, json: &Value) -> Option<Vec<String>> {
    (HeightReference::of(json) == Some(HeightReference::SlabTop)).then(|| {
        slab_below_in_host(snapshot, json)
            .map(|slab| slab.id)
            .into_iter()
            .collect()
    })
}

/// The point `center_distance` along the axis of the wall `host_json` in plan, on the arc of
/// an arc wall.
fn centre_in_plan(host_json: &Value, center_distance: f64) -> Option<[f64; 2]> {
    if let Some(arc) = wall_axis_arc(host_json)? {
        return Some(arc.point(center_distance, 0.0));
    }
    let [start, end] = wall_axis(host_json)?;
    let [dx, dy] = [end[0] - start[0], end[1] - start[1]];
    let length = dx.hypot(dy);
    if length == 0.0 {
        return None;
    }
    Some([
        start[0] + dx / length * center_distance,
        start[1] + dy / length * center_distance,
    ])
}
