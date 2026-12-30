//! „Nach Kriterien auswählen“: the IDs of the components of the open project that a list of
//! criteria hits, as the Project Kernel evaluates them. *Suchen & Auswählen*, *Alle gleichen
//! auswählen* and the AI selection of M10 use this one operation. It reads the open project
//! only: no change, no Undo Step, no Provenance Log entry, so it is allowed in Ask Mode.

use serde::{Deserialize, Serialize};

use crate::projects::kernel_error;
use crate::renovation_filter::RenovationFilter;
use crate::{Orchestrator, OrchestratorError};

/// One condition on the components, in the format of the entries of `cad/criteria.json`:
/// `field` `operator` `value`, e.g. `assembly is assembly-exterior-wall`.
///
/// - `field`: `type` (the object type, e.g. `wall`), `layer` (Layer ID), `assembly`
///   (Assembly ID), `buildingMaterial` (Building Material ID, directly or in a layer of the
///   Assembly), `storey` (the Base Storey's ID, for a Subblock that of its topmost Block),
///   `height` and `thickness` (the total thickness), both in metres, `name`, `host` (the ID of
///   the component it sits in directly), `block` (the ID of its topmost Block, for a Block its
///   own, #640), and `id` (the ID of the component: its Main ID or the Branch ID it had before,
///   #461); the others of [`project_kernel::Criterion`] too.
/// - `operator`: `is` and `isNot`; for `height` and `thickness` also `lessThan` and
///   `greaterThan`; for `name` and `id` also `contains` (regardless of case).
/// - `value`: a text for `type`, `storey` and `name`; an ID for `layer`, `assembly` and
///   `buildingMaterial`, `host` and `block`, or `null` for none (`assembly is null`: direct thickness); a
///   number for `height` and `thickness`. Any JSON value comes through to the Project
///   Kernel, which names one of the wrong kind as the reason („invalid criteria: criterion
///   2: the value of "thickness" needs to be a number in metres, not true“), so that the AI
///   of M10 learns why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Criterion {
    pub field: String,
    pub operator: String,
    pub value: serde_json::Value,
}

impl From<&Criterion> for project_kernel::Criterion {
    fn from(criterion: &Criterion) -> Self {
        Self {
            field: criterion.field.clone(),
            operator: criterion.operator.clone(),
            value: criterion.value.clone(),
        }
    }
}

impl Orchestrator {
    /// „Nach Kriterien auswählen“: the IDs of the components of the open project that all of
    /// `criteria` hit, in the order of the project (none: every component); with `storey`,
    /// only those whose Base Storey it is. A component on a hidden or locked Layer is not
    /// among them (#171), though the kernel evaluates the criteria for it. It changes
    /// nothing and is no Undo Step.
    ///
    /// An error without an open project, or for invalid criteria (an unknown field or
    /// operator, an operator the field does not have, a value of the wrong kind) with the
    /// kernel's reason („invalid criteria: criterion 2: …“). A Layer, Assembly, Building
    /// Material or Storey that does not exist is no error; it hits nothing.
    ///
    /// The AI also selects by `connectedTo`, `insideArea` and `touchesArea` (#520, see
    /// [`project_kernel::Criterion`]); *Suchen & Auswählen* does not offer them. A wall for
    /// `connectedTo` that does not exist is an error.
    pub fn select_by_criteria(
        &self,
        criteria: &[Criterion],
        storey: Option<&str>,
    ) -> Result<Vec<String>, OrchestratorError> {
        self.select_by_criteria_in(&self.current_project()?.snapshot, criteria, storey)
    }

    /// [`Self::select_by_criteria`] in the state `snapshot` of the open project, e.g. with the
    /// proposals of an order of the AI (#564).
    pub(crate) fn select_by_criteria_in(
        &self,
        snapshot: &project_kernel::ProjectSnapshot,
        criteria: &[Criterion],
        storey: Option<&str>,
    ) -> Result<Vec<String>, OrchestratorError> {
        let project = self.current_project()?;
        let criteria: Vec<project_kernel::Criterion> = criteria
            .iter()
            .map(|criterion| {
                let mut criterion = project_kernel::Criterion::from(criterion);
                // `id`, `host`, `block` and `connectedTo` name an object by its ID: either form
                // finds it (#461), also in a branch whose records still have the Branch ID.
                if matches!(
                    criterion.field.as_str(),
                    "id" | "host" | "block" | "connectedTo"
                ) && criterion.operator != "contains"
                    && let Some(id) = criterion.value.as_str()
                    && let Some(alias) = project_kernel::IdAlias::find(&project.id_aliases, id)
                {
                    criterion.value = alias.record_id().into();
                }
                criterion
            })
            .collect();
        let hits = project_kernel::select_by_criteria(snapshot, &criteria, storey)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        Ok(selectable(snapshot, self.renovation_filter, hits))
    }
}

/// Those of `hits` that a selection may take: not on a hidden or a locked Layer and not hidden by the Umbau-Filter (#326).
fn selectable(
    snapshot: &project_kernel::ProjectSnapshot,
    renovation_filter: RenovationFilter,
    hits: Vec<String>,
) -> Vec<String> {
    let mut hidden = project_kernel::objects_on_hidden_layers(snapshot);
    hidden.extend(renovation_filter.hidden(snapshot));
    let locked = project_kernel::objects_on_locked_layers(snapshot);
    hits.into_iter()
        .filter(|id| !hidden.contains(id) && !locked.contains(id))
        .collect()
}
