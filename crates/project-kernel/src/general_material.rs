//! Der Baustoff „Allgemein“ (#214): die einfache, weiße Wand. Er ist der Standard-Baustoff
//! einer neuen Wand und erkannt am **Namen** [`GENERAL_MATERIAL_NAME`]; ein Eintrag
//! „Allgemein“ im Projekt gilt, gleich welche ID er trägt. Fehlt er, gilt für Wände der
//! erste Baustoff des Projekts (#210).
//!
//! Der Standardsatz bringt ihn mit einer weißen Vollfläche (Stift 9) und der Oberfläche
//! „Weiß“ ohne Textur; seine IDs folgen den bestehenden, damit sich keine ID verschiebt.

use serde_json::{Value, json};

use crate::ChangedRecord;
use crate::cad_attributes::CadAttributeKind;
use crate::id_counters::IdAssignment;
use crate::representation::ProjectSnapshot;
use crate::writing::format_project_record;

/// Name of the Building Material that is the standard of a new wall.
pub(crate) const GENERAL_MATERIAL_NAME: &str = "Allgemein";

/// Priority of the general material: it yields to concrete and masonry and wins against
/// plaster and insulation.
const GENERAL_PRIORITY: u32 = 500;

/// The entries of the general material: its Hatch Pattern (a solid in the white pen 9),
/// its Surface (white, without texture) and the Building Material itself, with the next
/// IDs from `ids`.
pub(crate) fn general_entries(ids: &mut IdAssignment<'_>) -> (Value, Value, Value) {
    let hatch = ids.next_id(CadAttributeKind::HatchPattern.id_prefix());
    let surface = ids.next_id(CadAttributeKind::Surface.id_prefix());
    let material = ids.next_id(CadAttributeKind::BuildingMaterial.id_prefix());
    (
        json!({
            "id": hatch, "name": "Vollfläche weiß", "kind": "solid", "scale": "paper",
            "foregroundPen": 9, "backgroundPen": null, "opacity": 100
        }),
        json!({
            "id": surface, "name": "Weiß", "color": "#ffffff", "texture": null,
            "textureSize": [1.0, 1.0], "roughness": 0.9, "metalness": 0.0, "transparency": 0.0
        }),
        json!({
            "id": material, "name": GENERAL_MATERIAL_NAME, "cutHatchRef": hatch,
            "cutForegroundPen": 9, "cutBackgroundPen": null, "surfaceRef": surface,
            "priority": GENERAL_PRIORITY,
            "physical": { "conductivity": 0.5, "density": 1000.0, "heatCapacity": 1000.0 }
        }),
    )
}

/// The ID of the Building Material named „Allgemein“ that may be used with walls.
pub(crate) fn general_material(snapshot: &ProjectSnapshot) -> Option<String> {
    snapshot
        .cad_attributes()
        .iter()
        .find(|entry| {
            entry.kind() == CadAttributeKind::BuildingMaterial
                && entry.name() == GENERAL_MATERIAL_NAME
                && entry.is_used_with("wall")
        })
        .map(|entry| entry.id().to_string())
}

/// „CAD-Attribute ergänzen“ for a project from M3.4 or older: the general material with its
/// Hatch Pattern and Surface appended to their files, if the project, after `records` (the
/// records the completion writes before), has no Building Material of that name. Nothing if
/// one of the three files is missing or cannot take the entries; then the wall starts with
/// the first Building Material (#210).
pub(crate) fn complete_general_material(
    snapshot: &ProjectSnapshot,
    ids: &mut IdAssignment<'_>,
    records: &[ChangedRecord],
) -> Vec<ChangedRecord> {
    let current = snapshot.after_changes(records);
    let named = current.cad_attributes().iter().any(|entry| {
        entry.kind() == CadAttributeKind::BuildingMaterial && entry.name() == GENERAL_MATERIAL_NAME
    });
    if named {
        return Vec::new();
    }
    let kinds = [
        CadAttributeKind::HatchPattern,
        CadAttributeKind::Surface,
        CadAttributeKind::BuildingMaterial,
    ];
    let files: Option<Vec<Value>> = kinds
        .into_iter()
        .map(|kind| {
            let json = current.record(kind.record_path())?.json()?.clone();
            json.get("entries")?.is_array().then_some(json)
        })
        .collect();
    let Some(mut files) = files else {
        return Vec::new();
    };
    let (hatch, surface, material) = general_entries(ids);
    kinds
        .into_iter()
        .zip(&mut files)
        .zip([hatch, surface, material])
        .map(|((kind, file), entry)| {
            file["entries"]
                .as_array_mut()
                .expect("checked to be an array")
                .push(entry);
            ChangedRecord::new(
                snapshot,
                kind.record_path(),
                Some(format_project_record(file)),
            )
        })
        .collect()
}
