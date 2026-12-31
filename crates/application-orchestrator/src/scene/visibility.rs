//! Which components the scenes of a state show (#590): in 3D those on a shown Layer that the
//! Umbau-Filter of the session keeps, in a floor plan those its own Umbau-Filter keeps (#593),
//! and besides what its Override-Regeln and the View Overrides (#591) say. A rule comes after the
//! filter, so it also brings back what the filter hides, and a View Override after the rules, but
//! they only change the drawing of the plan: 3D goes by the Layers and the filter alone, and a
//! hidden Layer stays hidden. A window or door the filter hides is not built, or gone, in the
//! state the view shows, so its wall is whole there, in the plan (#587) and in 3D (#655); one that
//! anything else hides leaves its hole.

use std::collections::BTreeSet;

use project_kernel::{
    ProjectSnapshot, component_module, objects_on_hidden_layers, objects_on_layers_hidden_in,
    objects_with_renovation_status, renovation_plan_status,
};

use super::appearance::Looks;

/// What the Layers, the Umbau-Filter, the Override-Regeln and the View Overrides show of
/// `snapshot`.
pub(crate) struct ShownComponents<'s> {
    snapshot: &'s ProjectSnapshot,
    /// On a hidden Layer.
    on_hidden_layers: BTreeSet<String>,
    /// Hidden by the Umbau-Filter, with what sits in them.
    filtered: BTreeSet<String>,
    /// The Renovation Statuses the Umbau-Filter hides.
    hidden_statuses: &'s [&'static str],
    /// What the Override-Regeln and the View Overrides say.
    looks: &'s Looks,
}

/// What the overrides and the Umbau-Filter make of a component in a floor plan.
#[derive(Clone, Copy, PartialEq)]
enum InPlan {
    Shown,
    HiddenByOverride,
    HiddenByFilter,
}

impl<'s> ShownComponents<'s> {
    /// Those of `snapshot`, by the Layers of `view` if it is another state (#386), else by its
    /// own.
    pub(crate) fn of(
        snapshot: &'s ProjectSnapshot,
        view: Option<&ProjectSnapshot>,
        hidden_statuses: &'s [&'static str],
        looks: &'s Looks,
    ) -> Self {
        Self {
            snapshot,
            on_hidden_layers: match view {
                Some(view) => objects_on_layers_hidden_in(snapshot, view),
                None => objects_on_hidden_layers(snapshot),
            },
            filtered: if hidden_statuses.is_empty() {
                BTreeSet::new()
            } else {
                objects_with_renovation_status(snapshot, hidden_statuses)
            },
            hidden_statuses,
            looks,
        }
    }

    /// Whether the 3D view shows the component `id`.
    pub(crate) fn in_model(&self, id: &str) -> bool {
        !self.on_hidden_layers.contains(id) && !self.filtered.contains(id)
    }

    /// The windows and doors whose hole the 3D view does not show, by their IDs: those the
    /// Umbau-Filter hides, whatever their Layer, and with them other components, which have none.
    pub(crate) fn closed_in_model(&self) -> &BTreeSet<String> {
        &self.filtered
    }

    /// Whether the floor plan shows the component `id`: as its View Override says, else that of
    /// its host, also against a rule; else as the last rule says that names its visibility; else
    /// as the filter says for its own status; else like its host, so that a window goes with its
    /// wall. A promoted detail has no status of its own, so it goes with its opening (ADR 0022).
    pub(crate) fn in_plan(&self, id: &str) -> bool {
        !self.on_hidden_layers.contains(id) && self.without_layers(id) == InPlan::Shown
    }

    /// The windows and doors whose hole the floor plan does not show, by their IDs: those the
    /// Umbau-Filter hides, whatever their Layer, and with them other components, which have none.
    pub(crate) fn closed_in_plan(&self) -> BTreeSet<String> {
        self.filtered
            .iter()
            .filter(|id| self.without_layers(id) == InPlan::HiddenByFilter)
            .cloned()
            .collect()
    }

    /// Whether the floor plan shows the component `id` as far as its Layer goes.
    fn without_layers(&self, id: &str) -> InPlan {
        let by_override = |visible: bool| {
            if visible {
                InPlan::Shown
            } else {
                InPlan::HiddenByOverride
            }
        };
        if let Some(visible) = self
            .with_hosts(id)
            .find_map(|id| self.looks.shown_by_view(id))
        {
            return by_override(visible);
        }
        for current in self.with_hosts(id) {
            if let Some(visible) = self.looks.of(current).and_then(|look| look.visible) {
                return by_override(visible);
            }
            if self.filtered.contains(current)
                && self.has_own_status(current)
                && self
                    .hidden_statuses
                    .contains(&renovation_plan_status(self.snapshot, current))
            {
                return InPlan::HiddenByFilter;
            }
        }
        InPlan::Shown
    }

    /// Whether the component `id` says its Renovation Status itself; a promoted detail has that
    /// of its opening.
    fn has_own_status(&self, id: &str) -> bool {
        self.snapshot
            .first_object(id)
            .and_then(|object| component_module(object.kind()))
            .is_none_or(|module| !module.inherits_from_host())
    }

    /// The component `id`, its host, the host of that and so on.
    fn with_hosts<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        // A project with an error may have hosts in a circle.
        let mut seen = BTreeSet::from([id]);
        std::iter::successors(Some(id), move |id| {
            let host = self.snapshot.first_object(id)?.host_reference()?;
            seen.insert(host).then_some(host)
        })
    }
}
