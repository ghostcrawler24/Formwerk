//! Die Mengen von Fenster und Tür (#349), Derived Outputs, nie gespeichert. Flache Schlüssel in
//! Metern und Quadratmetern, auf 1e-6 gerundet, aus den typisierten Öffnungsparametern:
//!
//! - `roughWidth`, `roughHeight`, `roughArea`: das Rohbaumaß, das Loch in der Wand.
//! - `frameWidth`, `frameHeight`: das Rahmenmaß, das Rohbaumaß abzüglich der Einbaufuge ringsum.
//! - `glassArea`: bei einem Fenster die Summe seiner Felder (Glas ohne Flügelrahmen), bei einer
//!   Tür die der Glasausschnitte aller Blätter bzw. der Blätter bei Ganzglas; leeres Fenster und
//!   glattes Blatt 0.
//! - `frameShare`: der Rest der Rohbaufläche ohne Glas, `1 - glassArea / roughArea`; 0 für ein
//!   leeres Fenster.
//! - `clearWidth`, `clearHeight`: das lichte Maß, nur der Tür.
//! - `revealAreaInterior`, `revealAreaExterior`: die Laibungsflächen von der Mitte des Rahmens
//!   zur Innen- bzw. Außenfläche der Wand, Seiten, Sturz und (bei einer Öffnung über dem Boden)
//!   Brüstung; bei schräger Laibung die Mantelflächen. Anschlag und Umschlag zählen nicht mit.
//!   Sturz und Brüstung neigen sich nur auf der Innenseite.
//!
//! Dazu bleiben `width`, `height`, `openingArea` und `hostCount`.

use std::collections::BTreeMap;

use serde_json::Value;

use super::typed::{DoorParts, LeafKind, OpeningParameters, opening_parameters_of};
use crate::ProjectSnapshot;
use crate::component::shape::round_quantity;
use crate::numerical_interpretation::resolved_wall_height;
use crate::representation::{object_host_reference, string_field};

/// Adds the quantities of the opening `json` that need its typed parameters to `quantities`;
/// none if they are not readable.
pub(super) fn add_typed(
    snapshot: &ProjectSnapshot,
    json: &Value,
    quantities: &mut BTreeMap<String, f64>,
) {
    let Some(id) = string_field(json, "id") else {
        return;
    };
    // Only this opening, not every one of the snapshot for each (#302).
    let Some(opening) = snapshot
        .first_object(id)
        .and_then(|object| opening_parameters_of(snapshot, object))
    else {
        return;
    };
    let host_height = object_host_reference(json)
        .and_then(|host| snapshot.first_object(host))
        .and_then(|host| snapshot.record(host.record_path())?.json())
        .and_then(|host_json| resolved_wall_height(snapshot, host_json));
    let rough_area = opening.width() * opening.height();
    let glass = glass_area(&opening);
    let [frame_width, frame_height] = opening.frame_size();
    let has_frame = opening
        .window()
        .is_none_or(|window| window.frame().is_some());
    let [interior, exterior] = reveal_areas(&opening, host_height);
    let mut put = |key: &str, value: f64| quantities.insert(key.to_string(), round_quantity(value));
    put("roughWidth", opening.width());
    put("roughHeight", opening.height());
    put("roughArea", rough_area);
    put("frameWidth", frame_width);
    put("frameHeight", frame_height);
    put("glassArea", glass);
    put(
        "frameShare",
        if has_frame {
            1.0 - glass / rough_area
        } else {
            0.0
        },
    );
    if let Some(door) = opening.door() {
        let [clear_width, clear_height] = door.clear_size();
        put("clearWidth", clear_width);
        put("clearHeight", clear_height);
    }
    put("revealAreaInterior", interior);
    put("revealAreaExterior", exterior);
}

/// The glass of the opening: the fields of a window, the cutouts or the leaves of a door.
fn glass_area(opening: &OpeningParameters) -> f64 {
    if let Some(window) = opening.window() {
        return window.division().map_or(0.0, |division| {
            division
                .fields()
                .iter()
                .flatten()
                .map(|field| {
                    let [[left, right], [bottom, top]] = field.glass();
                    (right - left) * (top - bottom)
                })
                .sum()
        });
    }
    opening.door().map_or(0.0, door_glass)
}

fn door_glass(door: &DoorParts) -> f64 {
    let leaves = door.leaf_widths();
    match door.leaf().kind() {
        LeafKind::Plain | LeafKind::Panelled => 0.0,
        LeafKind::GlazedCutout => door.leaf().cutout().map_or(0.0, |cutout| {
            leaves.len() as f64 * cutout.width() * cutout.height()
        }),
        LeafKind::AllGlass => leaves.iter().sum::<f64>() * (door.clear_size()[1] - door.undercut()),
    }
}

/// The areas of the reveal `[interior, exterior]`, from the middle of the frame to the face of
/// the wall on that side. A side splays by its angle: the face runs `depth / cos(angle)` long
/// and its far edge lies `depth · tan(angle)` away; the head rises and the sill falls towards
/// the interior face only. `host_height` is the height of the wall, unknown if unreadable.
fn reveal_areas(opening: &OpeningParameters, host_height: Option<f64>) -> [f64; 2] {
    let reveal = opening.reveal();
    let [exterior_face, interior_face] = opening.wall_faces();
    let [frame_exterior, frame_interior] = opening.inset_faces();
    let bend = (frame_exterior + frame_interior) / 2.0;
    let has_sill = opening.bottom() > 0.0;
    let has_head = host_height.is_none_or(|height| opening.top() < height);
    let side = |depth: f64, angle: f64, head: f64, sill: f64| {
        let (width, height) = (opening.width(), opening.height());
        let tan = |degrees: f64| degrees.to_radians().tan();
        let slant = |degrees: f64| depth / degrees.to_radians().cos();
        let rise_head = if has_head { depth * tan(head) } else { 0.0 };
        let rise_sill = if has_sill { depth * tan(sill) } else { 0.0 };
        let wide = width + 2.0 * depth * tan(angle);
        // The sides: trapezoids from the height at the frame to the one at the face.
        let mut area = slant(angle) * (2.0 * height + rise_head + rise_sill);
        if has_head {
            area += slant(head) * (width + wide) / 2.0;
        }
        if has_sill {
            area += slant(sill) * (width + wide) / 2.0;
        }
        area
    };
    [
        side(
            (bend - interior_face).abs(),
            reveal.interior_angle(),
            reveal.head_angle(),
            reveal.sill_angle(),
        ),
        side(
            (exterior_face - bend).abs(),
            reveal.exterior_angle(),
            0.0,
            0.0,
        ),
    ]
}
