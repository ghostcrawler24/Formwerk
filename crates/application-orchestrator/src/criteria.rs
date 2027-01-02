//! „Nach Kriterien auswählen“: the IDs of the components of the open project that a list of
//! criteria hits, as the Project Kernel evaluates them. *Suchen & Auswählen*, *Alle gleichen
//! auswählen* and the AI selection of M10 use this one operation. It reads the open project
//! only: no change, no Undo Step, no Provenance Log entry, so it is allowed in Ask Mode.

use std::collections::HashSet;

use project_kernel::{IdAlias, ProjectSnapshot};
use serde::{Deserialize, Serialize};

use crate::plan_views::PlanDisplay;
use crate::projects::kernel_error;
use crate::scene::{NO_LOOKS, ShownComponents};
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
    /// only those whose Base Storey it is. A component the view does not show (on a hidden
    /// Layer, hidden by the Umbau-Filter or an Override-Regel) or on a locked Layer is not among
    /// them (#171, #326, #590), though the kernel evaluates the criteria for it. The view is
    /// (#593) the Saved View `saved_view`, else the floor plan of `storey`, without both 3D, each
    /// with its own Umbau-Filter; a Layer is locked as the project has it all the same. It
    /// changes nothing and is no Undo Step.
    ///
    /// An error without an open project, for an ID that is no Saved View, or for invalid
    /// criteria (an unknown field or operator, an operator the field does not have, a value of
    /// the wrong kind) with the kernel's reason („invalid criteria: criterion 2: …“). A Layer,
    /// Assembly, Building Material or Storey that does not exist is no error; it hits nothing.
    ///
    /// The AI also selects by `connectedTo`, `insideArea` and `touchesArea` (#520, see
    /// [`project_kernel::Criterion`]); *Suchen & Auswählen* does not offer them. A wall for
    /// `connectedTo` that does not exist is an error.
    pub fn select_by_criteria(
        &self,
        criteria: &[Criterion],
        storey: Option<&str>,
        saved_view: Option<&str>,
    ) -> Result<Vec<String>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let seen_in = match (saved_view, storey) {
            (Some(id), _) => SeenIn::View(Box::new(self.saved_view_display(id)?)),
            (None, Some(_)) => SeenIn::FloorPlans,
            (None, None) => SeenIn::Model,
        };
        self.select_by_criteria_in(snapshot, criteria, storey, &seen_in)
    }

    /// [`Self::select_by_criteria`] in the state `snapshot` of the open project, e.g. with the
    /// proposals of an order of the AI (#564), of what the views `seen_in` show.
    pub(crate) fn select_by_criteria_in(
        &self,
        snapshot: &ProjectSnapshot,
        criteria: &[Criterion],
        storey: Option<&str>,
        seen_in: &SeenIn,
    ) -> Result<Vec<String>, OrchestratorError> {
        let project = self.current_project()?;
        let criteria: Vec<project_kernel::Criterion> = criteria
            .iter()
            .map(|criterion| with_record_id(criterion.into(), &project.id_aliases, snapshot))
            .collect();
        let hits = project_kernel::select_by_criteria(snapshot, &criteria, storey)
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        // Only what a selection may take: shown there, so not on a hidden Layer nor hidden by the
        // Umbau-Filter (#326) or an override (#590, #591), and on no locked Layer.
        let shown: HashSet<String> = match seen_in {
            SeenIn::View(display) => self.shown_in_plan(snapshot, display, &hits),
            SeenIn::FloorPlans => {
                let views = self.storey_views(None)?;
                match storey {
                    // Every hit is on this Storey.
                    Some(storey) => self.shown_in_plan(snapshot, views.of_storey(storey), &hits),
                    None => {
                        let mut shown = HashSet::new();
                        let mut left = hits.clone();
                        for of in snapshot.storeys() {
                            let on_storey: HashSet<String> =
                                project_kernel::select_by_criteria(snapshot, &[], Some(of.id()))
                                    .map_err(|error| kernel_error(snapshot.root(), error))?
                                    .into_iter()
                                    .collect();
                            let (here, elsewhere): (Vec<String>, Vec<String>) =
                                left.into_iter().partition(|id| on_storey.contains(id));
                            let display = views.of_storey(of.id());
                            shown.extend(self.shown_in_plan(snapshot, display, &here));
                            left = elsewhere;
                        }
                        // On no Storey of the project, so in no floor plan.
                        shown.extend(self.shown_in_plan(snapshot, &views.standard, &left));
                        shown
                    }
                }
            }
            SeenIn::Model => {
                let hidden = self.renovation_display().hidden;
                let shown = ShownComponents::of(snapshot, None, &hidden, &NO_LOOKS);
                let ids = hits.iter().filter(|id| shown.in_model(id));
                ids.cloned().collect()
            }
        };
        let locked = project_kernel::objects_on_locked_layers(snapshot);
        Ok(hits
            .into_iter()
            .filter(|id| shown.contains(id) && !locked.contains(id))
            .collect())
    }

    /// Those of `ids` that a floor plan of `snapshot` with `display` shows.
    fn shown_in_plan(
        &self,
        snapshot: &ProjectSnapshot,
        display: &PlanDisplay,
        ids: &[String],
    ) -> HashSet<String> {
        if ids.is_empty() {
            return HashSet::new();
        }
        let looks = display.overrides.looks(snapshot);
        let layers = display.layers.as_ref();
        let as_in_view =
            layers.and_then(|layers| self.profiler.with_layer_states(snapshot, layers));
        let hidden = &display.renovation.hidden;
        let shown = ShownComponents::of(snapshot, as_in_view.as_ref(), hidden, &looks);
        ids.iter().filter(|id| shown.in_plan(id)).cloned().collect()
    }
}

/// The views whose components „nach Kriterien auswählen“ may take: each shows others (#593).
pub(crate) enum SeenIn {
    /// A Saved View, by what it is drawn with.
    View(Box<PlanDisplay>),
    /// The floor plans of the Storeys, each component in that of its own; one on no Storey of
    /// the project goes by the standards.
    FloorPlans,
    /// The 3D view.
    Model,
}

/// `criterion` with the ID that the records of `snapshot` have: `id`, `host`, `block` and
/// `connectedTo` name an object by its ID, and either form of `aliases` finds it (#461), also in
/// a branch whose records still have the Branch ID.
pub(crate) fn with_record_id(
    mut criterion: project_kernel::Criterion,
    aliases: &[IdAlias],
    snapshot: &ProjectSnapshot,
) -> project_kernel::Criterion {
    if matches!(
        criterion.field.as_str(),
        "id" | "host" | "block" | "connectedTo"
    ) && criterion.operator != "contains"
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
