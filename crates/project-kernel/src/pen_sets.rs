//! The pens of the Pen Sets (#184): every Pen Set has exactly the pens 1–255, each with
//! colour, width and a description. Formwerk supplies four Pen Sets, „Standard“,
//! „Graustufen“, „Entwurf“ and „Umbau“, as data in `data/supplied-pen-sets.json` (see
//! `Documentation/zeichenwerkzeuge/cad-attribute.md#stiftsets`): a new project gets all
//! four, a new Pen Set starts from one of them.
//!
//! „Umbau“ (#327) carries the marker `colorBy` = `renovationStatus` (a field of the entry
//! the editor does not list, like any other the kernel does not know): the floor plan drawn
//! with it colours each component by its Renovation Status instead of by its pens, see
//! [`colors_by_renovation_status`].

use serde_json::{Map, Value};

use crate::cad_attributes::cad_record_text;
use crate::id_counters::IdAssignment;
use crate::{CadAttributeKind, ChangedRecord, ProjectSnapshot};

/// The supplied Pen Sets, each `{ name, pens }` with the pens 1–255 in their order.
const SUPPLIED_PEN_SETS: &str = include_str!("../data/supplied-pen-sets.json");

/// The key of the marker of a Pen Set that colours by the Renovation Status, and its value.
const COLOR_BY: &str = "colorBy";
const COLOR_BY_RENOVATION_STATUS: &str = "renovationStatus";

/// The supplied Pen Sets „Standard“, „Graustufen“, „Entwurf“ and „Umbau“, in this order,
/// each an object `{ name, pens }` („Umbau“ with `colorBy` before the pens).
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

/// Whether the Pen Set `pen_set_id` of `snapshot` (the first without an ID) draws a floor
/// plan by the Renovation Status of the components instead of by its pens (#327): it has
/// `colorBy` `renovationStatus`.
pub fn colors_by_renovation_status(snapshot: &ProjectSnapshot, pen_set_id: Option<&str>) -> bool {
    snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == CadAttributeKind::PenSet)
        .find(|entry| pen_set_id.is_none_or(|chosen| entry.id() == chosen))
        .is_some_and(|entry| is_by_renovation_status(entry.json()))
}

fn is_by_renovation_status(pen_set: &Value) -> bool {
    pen_set.get(COLOR_BY).and_then(Value::as_str) == Some(COLOR_BY_RENOVATION_STATUS)
}

/// „CAD-Attribute ergänzen“ for the Pen Sets: every Pen Set of `snapshot` that lacks some of
/// the pens 1–255 gets them from the supplied Pen Set „Standard“ (see [`fill_pens`]), and the
/// supplied „Umbau“ is added at the end with the next ID from `ids` if no Pen Set has the
/// marker `colorBy` `renovationStatus` (#327; found by it, so a renamed one stays). `None`
/// if nothing is missing or there is no readable `cad/pen-sets.json`.
pub(crate) fn complete_pen_sets(
    snapshot: &ProjectSnapshot,
    ids: &mut IdAssignment<'_>,
) -> Option<ChangedRecord> {
    let path = CadAttributeKind::PenSet.record_path();
    let mut json = snapshot.record(path)?.json()?.clone();
    let mut completed = fill_pens(&mut json).is_some();
    let entries = json.get_mut("entries")?.as_array_mut()?;
    if !entries.iter().any(is_by_renovation_status) {
        let supplied = supplied_pen_sets()
            .into_iter()
            .find(is_by_renovation_status)?;
        let mut entry = Map::new();
        entry.insert("id".to_string(), Value::from(ids.next_id("pen-set")));
        entry.extend(supplied.as_object().cloned().unwrap_or_default());
        entries.push(Value::Object(entry));
        completed = true;
    }
    completed.then(|| {
        ChangedRecord::new(
            snapshot,
            path,
            Some(cad_record_text(CadAttributeKind::PenSet, &json)),
        )
    })
}

/// Every Pen Set of `json`, the content of `cad/pen-sets.json`, that lacks some of the pens
/// 1–255 gets them from the supplied Pen Set „Standard“, each before the first pen with a
/// higher number, else at the end. Its own pens and its other fields stay as they are, in
/// their order. `None` if no Pen Set lacks a pen.
fn fill_pens(json: &mut Value) -> Option<()> {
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
    filled.then_some(())
}

/// The number of `pen`, `None` for a pen without a whole number.
fn number_of(pen: &Value) -> Option<u64> {
    pen.get("number")?.as_u64()
}
