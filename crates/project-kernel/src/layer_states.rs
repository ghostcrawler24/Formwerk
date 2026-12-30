//! The Layers as a view shows them (#599): a Saved View names a Layer Combination, and its floor
//! plan is the model as if that were applied, with the visibility, the wireframe and the
//! intersection group it has per Layer. Nothing is written for it, and the lock is not part of
//! it: a Layer is locked as the project has it, since the kernel enforces the lock on every
//! change of the user and the AI (`layer_lock.rs`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::cad_attributes::{CadAttributeKind, cad_record_text};
use crate::intersection_group::DEFAULT_INTERSECTION_GROUP;
use crate::representation::string_field;
use crate::{ChangedRecord, ProjectSnapshot};

/// What a Layer Combination says of the Layers for a view, by the ID of the Layer; one it does
/// not name stays as the project has it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerStates(BTreeMap<String, LayerState>);

/// What it says of one Layer; `None` leaves the value of the project, e.g. where the
/// combination has one of the wrong kind (a Validation Error).
#[derive(Debug, Clone, PartialEq, Eq)]
struct LayerState {
    visible: Option<bool>,
    wireframe: Option<bool>,
    intersection_group: Option<u64>,
}

impl LayerState {
    /// Of a row of `layers` of a Layer Combination.
    fn of(row: &Value) -> Self {
        let flag = |key| row.get(key).and_then(Value::as_bool);
        Self {
            visible: flag("visible"),
            wireframe: flag("wireframe"),
            intersection_group: row.get("intersectionGroup").and_then(Value::as_u64),
        }
    }

    /// Writes into the Layer `layer` what counts differently there; whether anything did. A
    /// Layer without a field has its standard.
    fn write(&self, layer: &mut Map<String, Value>) -> bool {
        let flag =
            |key: &str, standard| layer.get(key).and_then(Value::as_bool).unwrap_or(standard);
        let visible = self
            .visible
            .filter(|visible| *visible != flag("visible", true));
        let wireframe = self
            .wireframe
            .filter(|wireframe| *wireframe != flag("wireframe", false));
        let group = layer
            .get("intersectionGroup")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_INTERSECTION_GROUP);
        let intersection_group = self.intersection_group.filter(|named| *named != group);
        let changed = [
            ("visible", visible.map(Value::from)),
            ("wireframe", wireframe.map(Value::from)),
            ("intersectionGroup", intersection_group.map(Value::from)),
        ];
        let mut any = false;
        for (key, value) in changed {
            if let Some(value) = value {
                layer.insert(key.to_string(), value);
                any = true;
            }
        }
        any
    }
}

/// What the Layer Combination `id` of `snapshot` says of the Layers; `None` if the project has
/// no such combination, so that its Layers count.
pub fn layer_states(snapshot: &ProjectSnapshot, id: &str) -> Option<LayerStates> {
    snapshot
        .cad_attribute_of(CadAttributeKind::LayerCombination, id)
        .map(|combination| LayerStates::of(combination.json()))
}

impl LayerStates {
    /// What `combination`, the fields of a Layer Combination, says of the Layers.
    pub fn of(combination: &Value) -> Self {
        let rows = combination.get("layers").and_then(Value::as_array);
        let states = rows
            .into_iter()
            .flatten()
            .filter_map(|row| {
                let layer = string_field(row, "layerRef")?;
                Some((layer.to_string(), LayerState::of(row)))
            })
            .collect();
        Self(states)
    }
}

impl ProjectSnapshot {
    /// This state with the Layers as `states` say, in memory only: nothing is written, and the
    /// locks stay. What is derived from it, e.g. the joins of the walls and their cache keys, is
    /// as if the Layer Combination were applied. `None` if every Layer already is as they say,
    /// so that this state counts as it is.
    pub fn with_layer_states(&self, states: &LayerStates) -> Option<ProjectSnapshot> {
        let path = PathBuf::from(CadAttributeKind::Layer.record_path());
        let mut json = self.record(&path)?.json()?.clone();
        let mut changed = false;
        for entry in json.get_mut("entries")?.as_array_mut()? {
            let state = string_field(entry, "id").and_then(|id| states.0.get(id));
            if let (Some(state), Some(layer)) = (state, entry.as_object_mut()) {
                changed |= state.write(layer);
            }
        }
        changed.then(|| {
            let text = cad_record_text(CadAttributeKind::Layer, &json);
            self.with_changes(&[ChangedRecord::new(self, path, Some(text))])
        })
    }
}
