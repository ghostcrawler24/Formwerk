//! Which IDs the open state shows under another ID than the one written (#461, ADR 0019): an
//! object that arrived in `main` has its Main ID and keeps the Branch ID as `branchId`; a branch
//! that is not updated yet still has the Branch ID in its records while `main` has given the
//! object its Main ID (the Zuordnungstabelle `mainIds` of the Provenance files of `main`).
//! A Freeform from before it was a kind of its own (#553) has another ID since its migration,
//! which the Zuordnungstabelle of the open state itself lists. Texts with the old ID are never
//! rewritten, so Anzeige, Suche, Kriterien and KI resolve them through these aliases.

use serde_json::Value;

use crate::freeform_migration::became_freeform;
use crate::merge::{MergeLog, current_id, later_ids, read_merge_logs};
use crate::{ProjectSnapshot, is_branch_id};

/// An ID the open state also knows under another ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdAlias {
    earlier: String,
    current: String,
    pending: bool,
}

impl IdAlias {
    /// The Branch ID, or the ID of the old Freeform.
    pub fn earlier(&self) -> &str {
        &self.earlier
    }

    /// The Main ID, or the ID of the Freeform, the one shown.
    pub fn current(&self) -> &str {
        &self.current
    }

    /// Whether the records of the open state still have the Branch ID (a branch not updated
    /// since the object arrived in `main`) and not the Main ID.
    pub fn pending(&self) -> bool {
        self.pending
    }

    /// The ID the records of the open state have.
    pub fn record_id(&self) -> &str {
        if self.pending {
            &self.earlier
        } else {
            &self.current
        }
    }

    /// The alias in which `id` is the Branch ID or the Main ID.
    pub fn find<'a>(aliases: &'a [IdAlias], id: &str) -> Option<&'a IdAlias> {
        aliases
            .iter()
            .find(|alias| alias.earlier == id || alias.current == id)
    }
}

/// The aliases of `snapshot`, by Branch ID: every entity with a `branchId` in its record (it
/// arrived in the branch the state is of, or in the one it was updated from), and every entity
/// with a Branch ID that `main_logs`, the merge logs of `main`, give a Main ID (the branch is
/// not updated yet), and every Freeform that had an ID of the Object it was before (#553).
pub fn id_aliases(snapshot: &ProjectSnapshot, main_logs: &[MergeLog]) -> Vec<IdAlias> {
    let mut aliases: Vec<IdAlias> = snapshot
        .records()
        .iter()
        // Cheaper than reading every record as JSON.
        .filter(|record| record.text().contains("\"branchId\""))
        .filter_map(|record| {
            let json: Value = serde_json::from_str(record.text()).ok()?;
            let id = json.get("id")?.as_str()?;
            let branch_id = json.get("branchId")?.as_str()?;
            is_branch_id(branch_id).then(|| IdAlias {
                earlier: branch_id.to_string(),
                current: id.to_string(),
                pending: false,
            })
        })
        .collect();
    for entry in snapshot.index().entities() {
        if !is_branch_id(entry.id()) {
            continue;
        }
        let main_id = current_id(main_logs, entry.id());
        if main_id != entry.id() {
            aliases.push(IdAlias {
                earlier: entry.id().to_string(),
                current: main_id,
                pending: true,
            });
        }
    }
    aliases.extend(freeform_aliases(snapshot));
    aliases.sort_by(|left, right| left.earlier.cmp(&right.earlier));
    aliases.dedup_by(|later, earlier| later.earlier == earlier.earlier);
    aliases
}

/// The old IDs of the Freeforms of `snapshot` ([`crate::migrate_freeforms`]), each with the last
/// of the IDs it got since that `snapshot` has. An old ID that is an entity still, such as one
/// that waits for the migration, stands for itself.
fn freeform_aliases(snapshot: &ProjectSnapshot) -> Vec<IdAlias> {
    let logs = read_merge_logs(snapshot);
    let exists = |id: &str| snapshot.index().entity(id).is_some();
    logs.iter()
        .flat_map(MergeLog::main_ids)
        .filter(|main_id| became_freeform(main_id) && !exists(main_id.earlier_id()))
        .filter_map(|main_id| {
            let earlier = main_id.earlier_id();
            let current = std::iter::once(main_id.main_id().to_string())
                .chain(later_ids(&logs, main_id.main_id()))
                .rfind(|id| exists(id))?;
            Some(IdAlias {
                earlier: earlier.to_string(),
                current,
                pending: false,
            })
        })
        .collect()
}
