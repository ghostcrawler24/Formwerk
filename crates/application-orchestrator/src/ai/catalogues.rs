//! The catalogues of the context (#515): the entries of the CAD Attributes of the project with
//! ID and name, so that the AI proposes only values the project has. They belong to the stable
//! part of the context (`context.rs`): the text depends on the files under `cad/` alone, never
//! on the components, and names the entries in the order of their file.

use project_kernel::{
    CadAttribute, CadAttributeKind, ProjectSnapshot, model_view_options, renovation_filters,
};
use serde_json::{Value, json};

use crate::working_changes::cad_attribute_label;

/// The most entries of one catalogue in the text. The 30 Surfaces of the surface catalogue
/// beside the standard set and the 45 ranges of the supplied pens fit; 60 entries are about
/// 1500 tokens, which every round of an order sends. Whatever is above it the AI reads.
const MAX_ENTRIES: usize = 60;

/// How a kind of CAD Attribute stands in the catalogues.
enum Listing {
    /// With its entries, each with what [`Details`] says about it.
    Entries(Details),
    /// Not at all: no field of a component, of another entry or of a Saved View names an entry of
    /// the kind.
    Left,
}

/// What the AI needs of an entry beside ID and name to choose it.
type Details = fn(&CadAttribute) -> Vec<String>;

/// How `kind` stands in the catalogues. A new kind has to be decided here.
fn listing(kind: CadAttributeKind) -> Listing {
    match kind {
        CadAttributeKind::Layer => Listing::Entries(layer_details),
        CadAttributeKind::Assembly => Listing::Entries(assembly_details),
        CadAttributeKind::HatchPattern => Listing::Entries(use_details),
        CadAttributeKind::WindowType | CadAttributeKind::DoorType => Listing::Entries(type_details),
        CadAttributeKind::PenSet
        | CadAttributeKind::Surface
        | CadAttributeKind::BuildingMaterial
        | CadAttributeKind::LineType
        | CadAttributeKind::LayerCombination
        | CadAttributeKind::RenovationFilter
        | CadAttributeKind::ModelViewOptions
        | CadAttributeKind::OverrideRule => Listing::Entries(|_| Vec::new()),
        CadAttributeKind::CriteriaSet => Listing::Left,
    }
}

/// The entries of `kind` of `snapshot` in the order of their file; of the Umbau-Filters and the
/// Modellansichtsoptionen the supplied ones in a project without their file, as a Saved View can
/// name them too.
pub(super) fn entries_of(snapshot: &ProjectSnapshot, kind: CadAttributeKind) -> Vec<CadAttribute> {
    match kind {
        CadAttributeKind::RenovationFilter => renovation_filters(snapshot),
        CadAttributeKind::ModelViewOptions => model_view_options(snapshot),
        _ => snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == kind)
            .cloned()
            .collect(),
    }
}

/// The catalogues of `snapshot`: how an entry is named, then a line per kind with its entries
/// as JSON, the pens by their numbers, and a line with the kinds that have none. A catalogue
/// with more than [`MAX_ENTRIES`] says how many there are and, if the order offers the tool
/// `reader` that reads files, that the file has them all.
pub(super) fn catalogues(snapshot: &ProjectSnapshot, reader: Option<&str>) -> String {
    let mut text = "Kataloge der CAD-Attribute dieses Projekts, je Eintrag [ID, Name, Angaben]. \
                    Befehle, Kriterien und Dateien nennen einen Eintrag mit seiner ID, einen \
                    Stift mit seiner Nummer (1 bis 255).\n"
        .to_string();
    let mut empty = Vec::new();
    for kind in CadAttributeKind::ALL {
        let Listing::Entries(details) = listing(kind) else {
            continue;
        };
        let entries = entries_of(snapshot, kind);
        let label = cad_attribute_label(kind);
        if entries.is_empty() {
            empty.push(label);
            continue;
        }
        let listed = entries
            .iter()
            .map(|entry| listed(json!(entry.id()), entry.name(), &details(entry)))
            .collect();
        text.push_str(&line(label, listed, kind, reader));
        if kind == CadAttributeKind::PenSet {
            let pens = pens(&entries[0]);
            if !pens.is_empty() {
                text.push_str(&line("Stift", pens, kind, reader));
            }
        }
    }
    if !empty.is_empty() {
        text.push_str(&format!("Ohne Einträge: {}\n", empty.join(", ")));
    }
    text
}

/// The line of the catalogue `label` with `entries`, which stand in the file of `kind`.
fn line(
    label: &str,
    mut entries: Vec<Value>,
    kind: CadAttributeKind,
    reader: Option<&str>,
) -> String {
    let count = entries.len();
    let mut head = label.to_string();
    if count > MAX_ENTRIES {
        entries.truncate(MAX_ENTRIES);
        head.push_str(&format!(" (die ersten {MAX_ENTRIES} von {count}"));
        if let Some(reader) = reader {
            head.push_str(&format!(
                "; alle liest du mit {reader} in {}",
                kind.record_path()
            ));
        }
        head.push(')');
    }
    format!("{head}: {}\n", Value::Array(entries))
}

/// An entry of a catalogue: `[id, name]`, with `details` as a third text if there are any.
fn listed(id: Value, name: &str, details: &[String]) -> Value {
    if details.is_empty() {
        json!([id, name])
    } else {
        json!([id, name, details.join(", ")])
    }
}

/// The folder of a Layer, and whether it is locked (nothing on it can be changed) or hidden.
fn layer_details(layer: &CadAttribute) -> Vec<String> {
    let field = |key: &str| layer.json().get(key);
    let folder = field("folder")
        .and_then(Value::as_str)
        .filter(|folder| !folder.is_empty());
    let locked = field("locked").and_then(Value::as_bool) == Some(true);
    let hidden = field("visible").and_then(Value::as_bool) == Some(false);
    folder
        .map(|folder| format!("Ordner {folder}"))
        .into_iter()
        .chain(locked.then(|| "gesperrt".to_string()))
        .chain(hidden.then(|| "ausgeblendet".to_string()))
        .collect()
}

/// The total thickness of an Assembly and what it is for.
fn assembly_details(assembly: &CadAttribute) -> Vec<String> {
    let thickness: Option<f64> = assembly
        .json()
        .get("layers")
        .and_then(Value::as_array)
        .and_then(|layers| {
            layers
                .iter()
                .map(|layer| layer.get("thickness")?.as_f64())
                .sum()
        });
    thickness
        .map(|thickness| format!("Dicke {} m", (thickness * 1000.0).round() / 1000.0))
        .into_iter()
        .chain(use_details(assembly))
        .collect()
}

/// What an entry is for („Verwenden mit“), in the values of its field `useWith`; nothing for
/// one that is for every use.
fn use_details(entry: &CadAttribute) -> Vec<String> {
    let all = entry.kind().uses();
    let uses: Vec<&str> = all
        .iter()
        .copied()
        .filter(|use_with| entry.is_used_with(use_with))
        .collect();
    if uses.len() == all.len() {
        Vec::new()
    } else if uses.is_empty() {
        vec!["für keine Verwendung".to_string()]
    } else {
        vec![format!("nur für {}", uses.join(", "))]
    }
}

/// The code (Kürzel) of a Window or Door Type.
fn type_details(entry: &CadAttribute) -> Vec<String> {
    entry
        .json()
        .get("code")
        .and_then(Value::as_str)
        .map(|code| format!("Kürzel {code}"))
        .into_iter()
        .collect()
}

/// A run of pens with the same name, whose widths do not fall with the number.
struct PenRange<'s> {
    name: &'s str,
    numbers: [u64; 2],
    widths: [f64; 2],
}

/// The pens of `pen_set` as `[number, description, width]`; pens that follow each other with
/// the same description are one entry with the range of their numbers and widths, so that
/// the 255 pens stay short. A pen without a description has its colour instead. A number
/// names a pen in every Pen Set, so the first one, which a floor plan shows, stands for all.
fn pens(pen_set: &CadAttribute) -> Vec<Value> {
    let mut ranges: Vec<PenRange<'_>> = Vec::new();
    let pens = pen_set.json().get("pens").and_then(Value::as_array);
    for pen in pens.into_iter().flatten() {
        let text = |key: &str| {
            pen.get(key)
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
        };
        let (Some(number), Some(width)) = (
            pen.get("number").and_then(Value::as_u64),
            pen.get("width").and_then(Value::as_f64),
        ) else {
            continue;
        };
        let name = text("description")
            .or_else(|| text("color"))
            .unwrap_or_default();
        match ranges.last_mut() {
            Some(last)
                if last.name == name
                    && last.numbers[1] + 1 == number
                    && last.widths[1] <= width =>
            {
                last.numbers[1] = number;
                last.widths[1] = width;
            }
            _ => ranges.push(PenRange {
                name,
                numbers: [number; 2],
                widths: [width; 2],
            }),
        }
    }
    ranges
        .iter()
        .map(|range| {
            let [first, last] = range.numbers;
            let [thin, thick] = range.widths;
            let number = if first == last {
                json!(first)
            } else {
                json!(format!("{first}-{last}"))
            };
            let width = if thin == thick {
                format!("{thin} mm")
            } else {
                format!("{thin}-{thick} mm")
            };
            listed(number, range.name, &[width])
        })
        .collect()
}
