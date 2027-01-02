//! What the cache key of an opening holds beside its own Project Record (#549, see
//! `cache_inputs.rs`), and what the openings of a wall give to the key of the wall, whose body
//! has their holes.

use serde_json::Value;

use super::corner::{corner_inputs, corner_partner, legs_in};
use super::slab_below::slab_below_inputs;
use crate::ProjectSnapshot;
use crate::ai_access::text_without_ai_access;
use crate::component::cache_inputs::{
    CacheInput, cad_inputs, material_inputs, storey_inputs, wall_inputs,
};
use crate::component::door::pocket;
use crate::component::types::type_input;
use crate::component::{ComponentModule, component_module};
use crate::component_kind::ComponentRole;
use crate::representation::{Object3d, object_host_reference};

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
/// Materials `materials` of its parts, then the rest of [`shape_inputs`]. The other joints of
/// its wall shape the wall, not what stands in it (#633).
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
    inputs
}

/// The inputs of the bounding box and the quantities of the opening `json`: its type, whose
/// parts give the glass and the reveal; its wall, and of a corner window (#440) the wall of its
/// second leg, each with its CAD Attributes and its Storeys, which give thickness and height;
/// and the slab below one measured from its top (#348).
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
    inputs
}

fn position_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let mut inputs = slab_below_inputs(snapshot, json);
    inputs.extend(pocket::clearance_input(snapshot, json));
    inputs
}

/// The components the wall `wall_id` hosts, in the order of the snapshot's 3D Objects: the text
/// of each Project Record of a Subblock whose `references.hostRef` names the wall, readable or
/// not, with its [`ComponentModule::shape_inputs`](crate::component::ComponentModule::shape_inputs);
/// then each corner window whose second leg the wall cuts out of itself, being its partner
/// wall (#440), with the same: the leg lies as high as the window, also over a slab below it.
/// Nothing for a wall without openings, so that its cache key stays as it was.
pub(in crate::component) fn hosted_inputs(
    snapshot: &ProjectSnapshot,
    wall_id: &str,
) -> Vec<CacheInput> {
    let mut inputs = Vec::new();
    for (object, module) in hosted_by(snapshot, wall_id) {
        let Some((record, json)) = snapshot
            .record(object.record_path())
            .and_then(|record| Some((record, record.json()?)))
        else {
            continue;
        };
        inputs.push(CacheInput::new(
            object.id(),
            format!(
                "\n# hosts {}\n{}",
                object.id(),
                text_without_ai_access(record)
            ),
        ));
        inputs.extend(module.shape_inputs(snapshot, json));
    }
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
    }
    inputs
}

/// The Subblocks of a known kind the wall `wall_id` hosts, each with the module of its kind.
fn hosted_by<'s>(
    snapshot: &'s ProjectSnapshot,
    wall_id: &str,
) -> impl Iterator<Item = (&'s Object3d, &'static dyn ComponentModule)> {
    snapshot.objects_hosted_by([wall_id]).filter_map(|object| {
        let module = component_module(object.kind())?;
        (module.role() == ComponentRole::Subblock).then_some((object, module))
    })
}

/// The IDs of the components [`hosted_inputs`] finds, in their order: those the wall `wall_id`
/// hosts, an empty one between the two searches
/// ([`ComponentModule::searched_components`](crate::component::ComponentModule::searched_components)),
/// and the corner windows whose second leg lies in it.
pub(in crate::component) fn hosted_ids(snapshot: &ProjectSnapshot, wall_id: &str) -> Vec<String> {
    let hosted = hosted_by(snapshot, wall_id).map(|(object, _)| object.id().to_string());
    let legs = legs_in(snapshot, wall_id);
    let legs = legs.iter().map(|(object, _)| object.id().to_string());
    hosted.chain([String::new()]).chain(legs).collect()
}
