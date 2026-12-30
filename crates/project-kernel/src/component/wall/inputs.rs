//! What the shape of a wall depends on beside its own Project Record (#549, see
//! `cache_inputs.rs`): only a wall is connected to others.

use std::collections::BTreeSet;

use serde_json::Value;

use super::super::cache_inputs::{CacheInput, record_inputs};
use crate::ProjectSnapshot;
use crate::ai_access::text_without_ai_access;
use crate::connection::wall_connections;

/// The walls the wall `json` is connected to (L and T), each once in the order of its ID: its
/// Project Record's text and what that refers to ([`record_inputs`]), since the shape of a
/// corner depends on both walls, and since #173 on the Layers of both, which decide whether
/// the corner is cut. A partner that does not exist adds nothing, and so do connections that
/// cannot be read.
pub(super) fn connected_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let connections = wall_connections(json).unwrap_or_default();
    let partners: BTreeSet<&str> = connections.partner_ids().collect();
    partners
        .into_iter()
        .filter_map(|id| {
            let object = snapshot.first_object(id)?;
            let record = snapshot.record(object.record_path())?;
            let partner = CacheInput::new(
                id,
                format!("\n# partner {id}\n{}", text_without_ai_access(record)),
            );
            Some(std::iter::once(partner).chain(record_inputs(snapshot, record.json()?)))
        })
        .flatten()
        .collect()
}
