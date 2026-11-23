//! Which IDs the open state shows under another ID than the one written (#461, ADR 0019): an
//! object that arrived in `main` has its Main ID and keeps the Branch ID as `branchId`; a branch
//! that is not updated yet still has the Branch ID in its records while `main` has given the
//! object its Main ID (the Zuordnungstabelle `mainIds` of the Provenance files of `main`).
//! Texts with the old ID are never rewritten, so Anzeige, Suche, Kriterien and KI resolve them
//! through these aliases.

use serde_json::Value;

use crate::merge::{MergeLog, current_id};
use crate::{IdForm, ProjectSnapshot};

/// An ID the open state also knows under another ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdAlias {
    earlier: String,
    current: String,
    pending: bool,
}

impl IdAlias {
    /// The Branch ID.
    pub fn earlier(&self) -> &str {
        &self.earlier
    }

    /// The Main ID, the one shown.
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
/// not updated yet).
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
            matches!(IdForm::of(branch_id), Some(IdForm::Branch { .. })).then(|| IdAlias {
                earlier: branch_id.to_string(),
                current: id.to_string(),
                pending: false,
            })
        })
        .collect();
    for entry in snapshot.index().entities() {
        if !matches!(IdForm::of(entry.id()), Some(IdForm::Branch { .. })) {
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
    aliases.sort_by(|left, right| left.earlier.cmp(&right.earlier));
    aliases.dedup_by(|later, earlier| later.earlier == earlier.earlier);
    aliases
}
