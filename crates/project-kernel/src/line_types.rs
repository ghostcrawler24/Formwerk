//! Line Types (Linientypen, #178): the CAD Attribute in `cad/line-types.json` that says how
//! a line is drawn, `solid` or `dashed` with a sequence of dashes and gaps, its lengths
//! bound to paper (millimetres on the plan) or to the model (metres). A component only
//! references one; a missing reference is solid.
//!
//! The four line types of the standard set are data, not code: `data/line-types.json`.

use serde_json::{Map, Value};

use crate::ChangedRecord;
use crate::cad_attributes::{CadAttributeKind, cad_file_text};
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::number_field;
use crate::representation::{ProjectSnapshot, string_field};

/// The line types of the standard set without IDs: Durchgezogen, Gestrichelt, Fein
/// gestrichelt and Strichpunkt.
const STANDARD_LINE_TYPES: &str = include_str!("../data/line-types.json");

/// The entries of the line types of the standard set, each with the next ID from `ids` in
/// front of its fields.
pub(crate) fn standard_line_types(ids: &mut IdAssignment<'_>) -> Vec<Value> {
    let entries: Vec<Map<String, Value>> = serde_json::from_str(STANDARD_LINE_TYPES)
        .expect("the supplied line types are a list of objects");
    entries
        .into_iter()
        .map(|fields| {
            let mut entry = Map::new();
            entry.insert(
                "id".to_string(),
                Value::from(ids.next_id(CadAttributeKind::LineType.id_prefix())),
            );
            entry.extend(fields);
            Value::Object(entry)
        })
        .collect()
}

/// „CAD-Attribute ergänzen“ for a project from M3: `cad/line-types.json` with the line
/// types of the standard set if the project has none after `records`, the records the
/// completion writes before; `None` if it has one.
pub(crate) fn complete_line_types(
    snapshot: &ProjectSnapshot,
    ids: &mut IdAssignment<'_>,
    records: &[ChangedRecord],
) -> Option<ChangedRecord> {
    let path = CadAttributeKind::LineType.record_path();
    if snapshot.after_changes(records).record(path).is_some() {
        return None;
    }
    let text = cad_file_text(CadAttributeKind::LineType, &standard_line_types(ids));
    Some(ChangedRecord::new(snapshot, path, Some(text)))
}

/// Whether a Line Type draws a solid line or one of dashes (`kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineTypeKind {
    /// `solid`: an unbroken line.
    Solid,
    /// `dashed`: dashes and gaps in the order of `dashes`, repeated along the line.
    Dashed,
}

/// What the lengths of a Line Type are measured in (`scale`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineTypeScale {
    /// `paper`: millimetres on the plan; the dashes look the same at every scale.
    Paper,
    /// `model`: metres in the model; the dashes have their true length.
    Model,
}

/// A dash of a Line Type and the gap after it, in the Line Type's scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dash {
    pub dash: f64,
    pub gap: f64,
}

/// A Line Type (CAD Attribute in `cad/line-types.json`) as the floor plan draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct LineType {
    id: String,
    kind: LineTypeKind,
    dashes: Vec<Dash>,
    scale: LineTypeScale,
}

impl LineType {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn kind(&self) -> LineTypeKind {
        self.kind
    }

    /// The dashes with the gap after each, in their order; none for a solid line.
    pub fn dashes(&self) -> &[Dash] {
        &self.dashes
    }

    pub fn scale(&self) -> LineTypeScale {
        self.scale
    }
}

/// Every Line Type whose values are readable, in the order of the file: `kind` `solid`, or
/// `dashed` with a non-empty list of `dashes` whose `dash` and `gap` are numbers above zero,
/// and `scale` `paper` (also without one) or `model`. Like [`crate::derive_hatch_patterns`]
/// a forgiving projection: an unreadable entry is left out, and validation reports it.
pub fn derive_line_types(snapshot: &ProjectSnapshot) -> Vec<LineType> {
    snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == CadAttributeKind::LineType)
        .filter_map(|entry| {
            let json = entry.json();
            let kind = match string_field(json, "kind")? {
                "solid" => LineTypeKind::Solid,
                "dashed" => LineTypeKind::Dashed,
                _ => return None,
            };
            let dashes = match kind {
                LineTypeKind::Solid => Vec::new(),
                LineTypeKind::Dashed => readable_dashes(json)?,
            };
            let scale = match string_field(json, "scale") {
                None if json.get("scale").is_none() => LineTypeScale::Paper,
                Some("paper") => LineTypeScale::Paper,
                Some("model") => LineTypeScale::Model,
                _ => return None,
            };
            Some(LineType {
                id: entry.id().to_string(),
                kind,
                dashes,
                scale,
            })
        })
        .collect()
}

/// The `dashes` of a dashed Line Type: at least one, each `dash` and `gap` above zero.
fn readable_dashes(json: &Value) -> Option<Vec<Dash>> {
    let dashes = json
        .get("dashes")?
        .as_array()?
        .iter()
        .map(|dash| {
            let length = |field| {
                number_field(dash, field).filter(|length| length.is_finite() && *length > 0.0)
            };
            Some(Dash {
                dash: length("dash")?,
                gap: length("gap")?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    (!dashes.is_empty()).then_some(dashes)
}
