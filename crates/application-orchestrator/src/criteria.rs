//! „Nach Kriterien auswählen“: the IDs of the components of the open project that a list of
//! criteria hits, as the Project Kernel evaluates them. *Suchen & Auswählen*, *Alle gleichen
//! auswählen* and the AI selection of M10 use this one operation. It reads the open project
//! only: no change, no Undo Step, no Provenance Log entry, so it is allowed in Ask Mode.

use project_kernel::{IdAlias, ProjectSnapshot};
use serde::{Deserialize, Serialize};

use crate::projects::kernel_error;
use crate::scene::ShownComponents;
use crate::{Orchestrator, OrchestratorError};

/// One condition on the components, in the format of the entries of `cad/criteria.json`:
/// `field` `operator` `value`, e.g. `assembly is assembly-exterior-wall`.
///
/// - `field`: `type` (the object type, e.g. `wall`), `layer` (Layer ID), `assembly`
///   (Assembly ID), `buildingMaterial` (Building Material ID, directly or in a layer of the
///   Assembly), `storey` (the Base Storey's ID), `height` and `thickness` (the total
///   thickness), both in metres, `name`, and `id` (the ID of the component: its Main ID or the
///   Branch ID it had before, #461).
/// - `operator`: `is` and `isNot`; for `height` and `thickness` also `lessThan` and
///   `greaterThan`; for `name` and `id` also `contains` (regardless of case).
/// - `value`: a text for `type`, `storey` and `name`; an ID for `layer`, `assembly` and
///   `buildingMaterial`, or `null` for none (`assembly is null`: direct thickness); a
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
    /// only those whose Base Storey it is. A component the floor plan does not show (on a hidden
    /// Layer, hidden by the Umbau-Filter or an Override-Regel) or on a locked Layer is not among
    /// them (#171, #326, #590), though the kernel evaluates the criteria for it. It changes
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
        snapshot: &ProjectSnapshot,
        criteria: &[Criterion],
        storey: Option<&str>,
    ) -> Result<Vec<String>, OrchestratorError> {
        let project = self.current_project()?;
        let criteria: Vec<project_kernel::Criterion> = criteria
            .iter()
            .map(|criterion| with_record_id(criterion.into(), &project.id_aliases, snapshot))
            .collect();
        let hits = project_kernel::select_by_criteria(snapshot, &criteria, storey)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        // Only what a selection may take: shown in the floor plan, so not on a hidden Layer nor
        // hidden by the Umbau-Filter (#326) or an Override-Regel (#590), and on no locked Layer.
        let hidden_statuses = self.hidden_renovation_statuses();
        let looks = self.rule_display().looks(snapshot);
        let shown = ShownComponents::of(snapshot, None, &hidden_statuses, &looks);
        let locked = project_kernel::objects_on_locked_layers(snapshot);
        Ok(hits
            .into_iter()
            .filter(|id| shown.in_plan(id) && !locked.contains(id))
            .collect())
    }
}

/// `criterion` with the ID that the records of `snapshot` have: `id`, `host` and `connectedTo`
/// name an object by its ID, and either form of `aliases` finds it (#461), also in a branch
/// whose records still have the Branch ID.
pub(crate) fn with_record_id(
    mut criterion: project_kernel::Criterion,
    aliases: &[IdAlias],
    snapshot: &ProjectSnapshot,
) -> project_kernel::Criterion {
    if matches!(criterion.field.as_str(), "id" | "host" | "connectedTo")
        && criterion.operator != "contains"
        && let Some(id) = criterion.value.as_str()
        && let Some(alias) = IdAlias::find(aliases, id)
    {
        let id = [alias.current(), alias.earlier()]
            .into_iter()
            .find(|id| snapshot.first_object(id).is_some())
            .unwrap_or(alias.record_id());
        criterion.value = id.into();
    }
    criterion
}
