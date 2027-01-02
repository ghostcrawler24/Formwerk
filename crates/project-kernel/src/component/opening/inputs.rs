//! What the cache key of an opening holds beside its own Project Record (#549, see
//! `cache_inputs.rs`), and what the second legs of corner windows give to the key of the wall they
//! are in.

use serde_json::Value;

use super::corner::{corner_inputs, corner_partner, legs_in};
use super::slab_below::slab_below_inputs;
use crate::ProjectSnapshot;
use crate::ai_access::text_without_ai_access;
use crate::component::cache_inputs::{
    CacheInput, cad_inputs, hosted_ids, hosted_inputs, material_inputs, storey_inputs, wall_inputs,
};
use crate::component::door::pocket;
use crate::component::types::type_input;
use crate::representation::object_host_reference;

/// What the hole of the opening `json` depends on beside its record and its wall: its type
/// (#344), the slab below one measured from its top (#348) and the clearance of the pocket of
/// a pocket door (#443).
pub(in crate::component) fn shape_inputs(
    snapshot: &ProjectSnapshot,
    json: &Value,
) -> Vec<CacheInput> {
    let mut inputs: Vec<CacheInput> = type_input(snapshot, json).into_iter().collect();
    inputs.extend(position_inputs(snapshot, json));
    inputs
}

/// The inputs of the typed parameters of the opening `json`: its type, the values of its host
/// wall ([`wall_inputs`]) and of a corner window its corner ([`corner_inputs`]), the Building
/// Materials `materials` of its parts, then the rest of [`shape_inputs`] and what in it changes
/// its shape ([`hosted_inputs`]). The other joints of its wall shape the wall, not what stands
/// in it (#633).
pub(in crate::component) fn cache_inputs(
    snapshot: &ProjectSnapshot,
    json: &Value,
    materials: Vec<String>,
) -> Vec<CacheInput> {
    let mut inputs: Vec<CacheInput> = type_input(snapshot, json).into_iter().collect();
    if let Some(host) = object_host_reference(json) {
        inputs.extend(wall_inputs(snapshot, "host", host));
    }
    inputs.extend(corner_inputs(snapshot, json));
    inputs.extend(material_inputs(snapshot, materials));
    inputs.extend(position_inputs(snapshot, json));
    inputs.extend(hosted_inputs(snapshot, json));
    inputs
}

/// The inputs of the bounding box and the quantities of the opening `json`: its type, whose
/// parts give the glass and the reveal; its wall, and of a corner window (#440) the wall of its
/// second leg, each with its CAD Attributes and its Storeys, which give thickness and height;
/// the slab below one measured from its top (#348); and what in it changes its shape.
pub(in crate::component) fn output_inputs(
    snapshot: &ProjectSnapshot,
    json: &Value,
) -> Vec<CacheInput> {
    let mut inputs: Vec<CacheInput> = type_input(snapshot, json).into_iter().collect();
    let walls = [
        ("host", object_host_reference(json).map(str::to_string)),
        ("second leg in", corner_partner(snapshot, json)),
    ];
    for (role, id) in walls {
        let Some((wall, record)) = id
            .and_then(|id| snapshot.first_object(&id))
            .and_then(|wall| Some((wall, snapshot.record(wall.record_path())?)))
        else {
            continue;
        };
        inputs.push(CacheInput::new(
            wall.id(),
            format!("\n# {role}\n{}", record.text()),
        ));
        if let Some(wall_json) = record.json() {
            inputs.extend(cad_inputs(snapshot, wall_json));
            inputs.extend(storey_inputs(snapshot, wall_json));
        }
    }
    inputs.extend(slab_below_inputs(snapshot, json));
    inputs.extend(hosted_inputs(snapshot, json));
    inputs
}

fn position_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let mut inputs = slab_below_inputs(snapshot, json);
    inputs.extend(pocket::clearance_input(snapshot, json));
    inputs
}

/// The corner windows whose second leg the wall `wall_id` cuts out of itself, being their partner
/// wall (#440): the text of each Project Record with its [`shape_inputs`], since the leg lies as
/// high as the window, also over a slab below it, and what in the window changes its shape.
/// Those it hosts are in its key like every Subblock that changes its shape
/// ([`hosted_inputs`]).
pub(in crate::component) fn leg_inputs(
    snapshot: &ProjectSnapshot,
    wall_id: &str,
) -> Vec<CacheInput> {
    let mut inputs = Vec::new();
    for (object, _) in legs_in(snapshot, wall_id) {
        let Some((record, json)) = snapshot
            .record(object.record_path())
            .and_then(|record| Some((record, record.json()?)))
        else {
            continue;
        };
        inputs.push(CacheInput::new(
            object.id(),
            format!(
                "\n# leg of {}\n{}",
                object.id(),
                text_without_ai_access(record)
            ),
        ));
        inputs.extend(shape_inputs(snapshot, json));
        inputs.extend(hosted_inputs(snapshot, json));
    }
    inputs
}

/// The IDs of the components [`leg_inputs`] finds, in their order: each corner window with what
/// sits in it.
pub(in crate::component) fn leg_ids(snapshot: &ProjectSnapshot, wall_id: &str) -> Vec<String> {
    legs_in(snapshot, wall_id)
        .iter()
        .flat_map(|(object, _)| {
            std::iter::once(object.id().to_string()).chain(hosted_ids(snapshot, object.id()))
        })
        .collect()
}
