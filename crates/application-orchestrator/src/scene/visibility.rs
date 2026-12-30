//! Which components the scenes of a state show (#590): in 3D those on a shown Layer that the
//! Umbau-Filter keeps, and in the floor plans besides what the Override-Regeln say. A rule
//! comes after the filter, so it also brings back what the filter hides, but it only changes the
//! drawing of the plan: 3D goes by the Layers and the filter alone, and a hidden Layer stays
//! hidden.

use std::collections::{BTreeMap, BTreeSet};

use project_kernel::{
    Appearance, ProjectSnapshot, objects_on_hidden_layers, objects_on_layers_hidden_in,
    objects_with_renovation_status, renovation_plan_status,
};

/// What the Layers, the Umbau-Filter and the Override-Regeln show of `snapshot`.
pub(crate) struct ShownComponents<'s> {
    snapshot: &'s ProjectSnapshot,
    /// On a hidden Layer.
    on_hidden_layers: BTreeSet<String>,
    /// Hidden by the Umbau-Filter, with what sits in them.
    filtered: BTreeSet<String>,
    /// The Renovation Statuses the Umbau-Filter hides.
    hidden_statuses: &'s [&'static str],
    /// What the Override-Regeln say, by component.
    looks: &'s BTreeMap<String, Appearance>,
}

impl<'s> ShownComponents<'s> {
    /// Those of `snapshot`, by the Layers of `view` if it is another state (#386), else by its
    /// own.
    pub(crate) fn of(
        snapshot: &'s ProjectSnapshot,
        view: Option<&ProjectSnapshot>,
        hidden_statuses: &'s [&'static str],
        looks: &'s BTreeMap<String, Appearance>,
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

    /// Whether the floor plan shows the component `id`: as the last rule says that names its
    /// visibility; else as the filter says for its own status; else like its host, so that a
    /// window goes with its wall.
    pub(crate) fn in_plan(&self, id: &str) -> bool {
        if self.on_hidden_layers.contains(id) {
            return false;
        }
        let mut seen = BTreeSet::new();
        let mut current = id;
        loop {
            if let Some(visible) = self.looks.get(current).and_then(|look| look.visible) {
                return visible;
            }
            if self.filtered.contains(current)
                && self
                    .hidden_statuses
                    .contains(&renovation_plan_status(self.snapshot, current))
            {
                return false;
            }
            let host = self
                .snapshot
                .first_object(current)
                .and_then(|object| object.host_reference());
            match host {
                // A project with an error may have hosts in a circle.
                Some(host) if seen.insert(current) => current = host,
                _ => return true,
            }
        }
    }
}
