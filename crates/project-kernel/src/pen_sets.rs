//! The pens of the Pen Sets (#184): every Pen Set has exactly the pens 1–255, each with
//! colour, width and a description. Formwerk supplies three Pen Sets, „Standard“,
//! „Graustufen“ and „Entwurf“, as data in `data/supplied-pen-sets.json` (see
//! `Documentation/zeichenwerkzeuge/cad-attribute.md#stiftsets`): a new project gets all
//! three, a new Pen Set starts from one of them.

use serde_json::{Map, Value};

use crate::cad_attributes::cad_record_text;
use crate::id_counters::IdAssignment;
use crate::{CadAttributeKind, ChangedRecord, ProjectSnapshot};

/// The supplied Pen Sets, each `{ name, pens }` with the pens 1–255 in their order.
const SUPPLIED_PEN_SETS: &str = include_str!("../data/supplied-pen-sets.json");

/// The supplied Pen Sets „Standard“, „Graustufen“ and „Entwurf“, in this order, each an
/// object `{ name, pens }`.
pub(crate) fn supplied_pen_sets() -> Vec<Value> {
    serde_json::from_str(SUPPLIED_PEN_SETS).expect("the supplied Pen Sets are a JSON array")
}

/// The entries of the supplied Pen Sets for `cad/pen-sets.json`, each with the next ID from
/// `ids` before its other fields.
pub(crate) fn supplied_pen_set_entries(ids: &mut IdAssignment<'_>) -> Vec<Value> {
    supplied_pen_sets()
        .into_iter()
        .map(|pen_set| {
            let mut entry = Map::new();
            entry.insert("id".to_string(), Value::from(ids.next_id("pen-set")));
            entry.extend(pen_set.as_object().cloned().unwrap_or_default());
            Value::Object(entry)
        })
        .collect()
}

/// „CAD-Attribute ergänzen“ for the pens: every Pen Set of `snapshot` that lacks some of the
/// pens 1–255 gets them from the supplied Pen Set „Standard“, each before the first pen
/// with a higher number, else at the end. Its own pens and its other fields stay as they
/// are, in their order. `None` if no Pen Set lacks a pen or there is no readable
/// `cad/pen-sets.json`.
pub(crate) fn complete_pens(snapshot: &ProjectSnapshot) -> Option<ChangedRecord> {
    let path = CadAttributeKind::PenSet.record_path();
    let mut json = snapshot.record(path)?.json()?.clone();
    let standard = supplied_pen_sets().into_iter().next()?;
    let standard = standard.get("pens")?.as_array()?;
    let mut filled = false;
    for pen_set in json.get_mut("entries")?.as_array_mut()? {
        let Some(pens) = pen_set.get_mut("pens").and_then(Value::as_array_mut) else {
            continue;
        };
        for pen in standard {
            let number = number_of(pen);
            if pens.iter().any(|own| number_of(own) == number) {
                continue;
            }
            let index = pens
                .iter()
                .position(|own| number_of(own) > number)
                .unwrap_or(pens.len());
            pens.insert(index, pen.clone());
            filled = true;
        }
    }
    filled.then(|| {
        ChangedRecord::new(
            snapshot,
            path,
            Some(cad_record_text(CadAttributeKind::PenSet, &json)),
        )
    })
}

/// The number of `pen`, `None` for a pen without a whole number.
fn number_of(pen: &Value) -> Option<u64> {
    pen.get("number")?.as_u64()
}
