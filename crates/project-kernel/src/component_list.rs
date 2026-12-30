//! The components a change of a list of 3D Objects works on: „Verschieben“ (`moving.rs`),
//! „Transformieren“ (`transform.rs`) and „Auf Geschoss“ (`storey_move.rs`). They share one
//! rule for Subblocks: a Subblock is a 3D Object with a host (`references.hostRef`), and it
//! goes along with its host, so a Subblock listed together with one of the hosts above it, at
//! any distance (ADR 0022), drops out, and one listed without is an invalid change. In a valid project such a Subblock, a window or a
//! door, lies in the coordinate frame of its host as well (`placement.coordinateFrame` is
//! `host`); a component without an axis in the project's frame is up to each change.

use crate::host_chain::HostChain;
use crate::{Object3d, ProjectKernelError, ProjectSnapshot};

/// The 3D Objects `entity_ids`, each once and in their order, without the Subblocks with a
/// listed host above them. An ID that is no 3D Object („wall-009 is no 3D Object of the
/// project“) and, after every ID is found, a Subblock without a host („window-001 is a
/// Subblock of wall-001 and `goes` only with its host“, e.g. with `goes` „moves“) are a
/// [`ProjectKernelError::InvalidChange`].
pub(crate) fn listed_components<'a>(
    snapshot: &'a ProjectSnapshot,
    entity_ids: &[String],
    goes: &str,
) -> Result<Vec<&'a Object3d>, ProjectKernelError> {
    let objects = entity_ids
        .iter()
        .map(|id| {
            snapshot.first_object(id).ok_or_else(|| {
                ProjectKernelError::invalid_change(format!("{id} is no 3D Object of the project"))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut components = Vec::<&Object3d>::new();
    for object in objects {
        if components.iter().any(|known| known.id() == object.id()) {
            continue;
        }
        if let Some(host) = object.host_reference() {
            let listed = |host: &&Object3d| entity_ids.iter().any(|id| id == host.id());
            if HostChain::of(snapshot, object).hosts().iter().any(listed) {
                continue;
            }
            return Err(ProjectKernelError::invalid_change(format!(
                "{} is a Subblock of {host} and {goes} only with its host",
                object.id()
            )));
        }
        components.push(object);
    }
    Ok(components)
}
