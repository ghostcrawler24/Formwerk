//! „Detail fördern“ and „Detail zurücknehmen“ (Promotion, #647, ADR 0022) on the open project, on
//! the common path of every change ([`Orchestrator::apply`] in `changes.rs`), and which details a
//! window or door has for them.

use project_kernel::{
    OpeningDetail, ProjectChange, ProjectSnapshot, details_of_opening, promoted_details,
};
use serde::Serialize;

use crate::projects::kernel_error;
use crate::{ChangeResult, Orchestrator, OrchestratorError, PartPromotion};

/// A detail a window or door has, e.g. its frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OpeningDetailEntry {
    /// Its name for [`PartPromotion::part`], e.g. `sill-interior`.
    pub name: String,
    /// What the UI calls it, e.g. „Fensterbank innen“.
    pub label: String,
    /// The names of its groups in the mesh of the opening, e.g. `frame` and `sash`.
    pub mesh_groups: Vec<String>,
    /// The ID of its `part` if it is promoted, else `null`.
    pub part_id: Option<String>,
}

impl Orchestrator {
    /// The details the window or door `entity_id` of the open project has, in the order of the
    /// kernel: no sill that is off and nothing of an empty window. Those without a `partId`
    /// „Detail fördern“ can promote. An error without an open project and for an ID that is no
    /// window or door, with the kernel's text.
    pub fn opening_details(
        &self,
        entity_id: &str,
    ) -> Result<Vec<OpeningDetailEntry>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let details = details_of_opening(snapshot, entity_id)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        Ok(details
            .into_iter()
            .map(|(detail, part)| OpeningDetailEntry {
                name: detail.name().to_string(),
                label: detail.label().to_string(),
                mesh_groups: detail
                    .mesh_groups()
                    .iter()
                    .map(|group| group.to_string())
                    .collect(),
                part_id: part.map(str::to_string),
            })
            .collect())
    }

    /// „Detail fördern“: the detail `promotion.part` of the window or door `promotion.entityId`
    /// becomes a `part`, a Subblock with the next ID and a file of its own, which has the values
    /// of the detail from then on; the opening looks the same. One change and one Undo Step.
    ///
    /// An opening on a locked Layer is a result with [`crate::ChangeStatus::Blocked`]. An error
    /// means there is no open project, the ID is no window or door, it has no such detail or that
    /// one is promoted already, or the kernel could not read or write the project folder.
    pub fn promote_part(
        &mut self,
        promotion: &PartPromotion,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::PromotePart(promotion.into()))
    }

    /// „Detail zurücknehmen“ of the `part` `entity_id`: its values go back into its window or
    /// door, its file goes, and its ID never comes back. One change and one Undo Step.
    ///
    /// An opening on a locked Layer is a result with [`crate::ChangeStatus::Blocked`]. An error
    /// means there is no open project, the ID is no `part`, other components sit in it, or the
    /// kernel could not read or write the project folder.
    pub fn demote_part(&mut self, entity_id: &str) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::DemotePart(entity_id.to_string()))
    }
}

/// The notice of „Löschen“ of `entity_ids` in `snapshot`, the state before, that a promoted detail
/// among them went back into its window or door, which has its values again; `None` without one
/// whose opening stays.
pub(crate) fn taken_back_notice(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
) -> Option<String> {
    let promoted = promoted_details(snapshot);
    let deleted = |id: &str| entity_ids.iter().any(|deleted| deleted == id);
    let parts: Vec<(&str, &OpeningDetail, &str)> = promoted
        .iter()
        .filter(|(host, _)| !deleted(host) && !goes_with_its_host(snapshot, host, entity_ids))
        .flat_map(|(host, parts)| parts.iter().map(|(detail, part)| (*part, *detail, *host)))
        .filter(|(part, _, _)| deleted(part))
        .collect();
    // In the order chosen, each once.
    let mut named = Vec::<String>::new();
    for id in entity_ids {
        if let Some((_, detail, host)) = parts.iter().find(|(part, _, _)| part == id) {
            let name = format!("{} von {host}", detail.label());
            if !named.contains(&name) {
                named.push(name);
            }
        }
    }
    match named.as_slice() {
        [] => None,
        [one] => Some(format!(
            "Detail zurückgenommen statt gelöscht: {one}. Seine Werte stehen wieder dort."
        )),
        several => Some(format!(
            "Details zurückgenommen statt gelöscht: {}. Ihre Werte stehen wieder dort.",
            several.join(", ")
        )),
    }
}

/// Whether the opening `id` sits, at any depth, in one of `entity_ids`.
fn goes_with_its_host(snapshot: &ProjectSnapshot, id: &str, entity_ids: &[String]) -> bool {
    let mut seen = vec![id];
    let mut host = host_of(snapshot, id);
    while let Some(above) = host.filter(|above| !seen.contains(above)) {
        if entity_ids.iter().any(|deleted| deleted == above) {
            return true;
        }
        seen.push(above);
        host = host_of(snapshot, above);
    }
    false
}

fn host_of<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> Option<&'s str> {
    snapshot.first_object(id)?.host_reference()
}
