//! Copies of 3D Objects with new IDs, as „Auf Geschoss kopieren“ (`storey_move.rs`), the
//! copies of „Transformieren“ (`transform.rs`) and „Öffnung multiplizieren“
//! (`opening_multiply.rs`) make them: each component goes with the
//! Subblocks in it, at any depth, and each gets a new ID through `id-counters.json`. A
//! copied Subblock lies in the folder of the copy of its Block and is hosted by the copy of
//! its host. The connections (Verknüpfung, see `connection.rs`) of a copied wall go over to
//! the copies of the same round; every other one is left out, so no copy is connected to an
//! original.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

use crate::Object3d;
use crate::ProjectSnapshot;
use crate::component::slab::outline::write_old_outline;
use crate::connection::rename_connections;
use crate::host_chain::{HostChain, with_hosted};
use crate::id_counters::{IdAssignment, id_prefix};
use crate::representation::{block_folder_path, block_record_path};

/// The copy of one 3D Object in a round of copies.
pub(crate) struct ComponentCopy<'a> {
    /// The 3D Object it is a copy of.
    pub(crate) original: &'a Object3d,
    /// Its new ID.
    pub(crate) id: String,
    /// The path of its record, relative to the project folder.
    pub(crate) path: PathBuf,
    /// Its record, for the caller to finish, e.g. to put it on another Storey.
    pub(crate) json: Value,
}

/// One round of copies of `components`, each once and none in another: each with the
/// Subblocks in it, in the order of `components`, each Block before its Subblocks and these
/// level by level in the order of the snapshot, every one with the next ID of its prefix
/// from `ids`. The record of a copy is the one `record_of` gives for its original (e.g. the
/// original as a transformation leaves it) with the new `id`, `references.hostRef` on the
/// copy of its host (a component that is a Subblock itself, e.g. a window, stays in its host
/// and in the folder of its Block) and its connections on the copies of this round, the others left out.
/// An original whose record `record_of` cannot give has no copy, but its ID is given out.
pub(crate) fn copy_round<'a>(
    snapshot: &'a ProjectSnapshot,
    components: &[&'a Object3d],
    ids: &mut IdAssignment<'_>,
    record_of: impl Fn(&Object3d) -> Option<Value>,
) -> Vec<ComponentCopy<'a>> {
    // Each component and the Subblocks in it, at any depth, by its original ID.
    let mut copies = Vec::<(&Object3d, String)>::new();
    for component in components {
        for object in with_hosted(snapshot, component) {
            let prefix = id_prefix(object.id()).unwrap_or(object.object_type());
            copies.push((object, ids.next_id(prefix)));
        }
    }
    let renamed = copies
        .iter()
        .map(|(object, id)| (object.id(), id.as_str()))
        .collect::<BTreeMap<_, _>>();
    let mut round = Vec::new();
    for (object, id) in &copies {
        let Some(mut json) = record_of(object) else {
            continue;
        };
        if let Some(fields) = json.as_object_mut() {
            fields.insert("id".into(), Value::from(id.as_str()));
        }
        // A copy of a slab in the old format is written as an outline (US 78).
        write_old_outline(&mut json);
        let path = match object.host_reference() {
            Some(host) => {
                if let Some(host_ref) = json.pointer_mut("/references/hostRef") {
                    *host_ref = Value::from(renamed.get(host).copied().unwrap_or(host));
                }
                let block = HostChain::of(snapshot, object).top().unwrap_or(object).id();
                let block = renamed.get(block).copied().unwrap_or(block);
                block_folder_path(block, &format!("{id}.json"))
            }
            None => block_record_path(id),
        };
        rename_connections(&mut json, |wall_id| {
            renamed.get(wall_id).map(|id| id.to_string())
        });
        round.push(ComponentCopy {
            original: object,
            id: id.clone(),
            path,
            json,
        });
    }
    round
}
