//! Copies of 3D Objects with new IDs, as „Auf Geschoss kopieren“ (`storey_move.rs`) and the
//! copies of „Transformieren“ (`transform.rs`) make them: each component goes with the
//! Subblocks in it, at any depth, and each gets a new ID through `id-counters.json`. A
//! copied Subblock lies in the folder of the copy of its Block and is hosted by the copy of
//! its host. The connections (Verknüpfung, see `connection.rs`) of a copied wall go over to
//! the copies of the same round; every other one is left out, so no copy is connected to an
//! original.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;

use crate::Object3d;
use crate::ProjectSnapshot;
use crate::component::slab::outline::write_old_outline;
use crate::connection::rename_connections;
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

/// One round of copies of `components`, 3D Objects without host, each once: each with the
/// Subblocks in it, in the order of `components`, each Block before its Subblocks and these
/// level by level in the order of the snapshot, every one with the next ID of its prefix
/// from `ids`. The record of a copy is the one `record_of` gives for its original (e.g. the
/// original as a transformation leaves it) with the new `id`, `references.hostRef` on the
/// copy of its host and its connections on the copies of this round, the others left out.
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
                let block = block_of(snapshot, object);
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

/// `block` and every 3D Object that sits in it through `references.hostRef`, at any depth,
/// level by level in the order of the snapshot.
pub(crate) fn with_hosted<'a>(
    snapshot: &'a ProjectSnapshot,
    block: &'a Object3d,
) -> Vec<&'a Object3d> {
    let mut all = vec![block];
    let mut level = vec![block.id()];
    while !level.is_empty() {
        let hosted = snapshot
            .objects()
            .iter()
            .filter(|object| {
                object
                    .host_reference()
                    .is_some_and(|host| level.contains(&host))
            })
            .filter(|object| !all.iter().any(|known| known.id() == object.id()))
            .collect::<Vec<_>>();
        level = hosted.iter().map(|object| object.id()).collect();
        all.extend(hosted);
    }
    all
}

/// ID of the Block whose folder holds the Subblock `object`: its host, or that host's
/// Block, up to a 3D Object without host.
fn block_of<'a>(snapshot: &'a ProjectSnapshot, object: &'a Object3d) -> &'a str {
    let mut current = object;
    let mut seen = BTreeSet::new();
    while let Some(host) = current.host_reference() {
        if !seen.insert(current.id()) {
            break;
        }
        match snapshot.first_object(host) {
            Some(next) => current = next,
            None => return host,
        }
    }
    current.id()
}
