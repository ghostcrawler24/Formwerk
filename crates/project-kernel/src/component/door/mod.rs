//! Tür (`door`): an opening in a wall (see `opening/`), its height above the floor of the
//! wall in `parameters.thresholdHeight` (Schwellenhöhe), its fields as a table (`fields.rs`,
//! #335: hinge side and swing side, leaf, block frame, with the clear size and the direction
//! of rotation after DIN computed from them, their bounds checked here; #336: one or two
//! leaves, the kind of the leaf with its glazed cutout, undercut, handle, block or wraparound
//! frame, swing symbol), the panels of a panelled leaf (`panels.rs`, #444), the sliding door
//! in front of the wall with its warning `slideBeyondWall` (`sliding.rs`, #442), the sliding
//! door into the wall with its pocket and the errors `pocketOverlap` and `wallTooThinForPocket`
//! (`pocket.rs`, #443) and „Tür anlegen“ (`door_creation.rs`).

pub(crate) mod fields;
mod panels;
pub(crate) mod pocket;
pub(in crate::component) mod sliding;

use std::sync::LazyLock;

use serde_json::{Value, json};

use super::opening::details::listed_details;
use super::opening::module::Opening;
use super::opening::{self, typed};
use super::shape::round_length;
use super::types::{self, ComponentTypes, FieldTable};
use crate::cad_attributes::CadAttributeKind;
use crate::component_kind::ComponentKind;
use crate::object_parameters::ParameterValue;
use crate::project_settings::project_settings;
use crate::representation::string_field;
use crate::validation::{ValidationDiagnostic, ValidationSeverity};
use crate::{ProjectRecord, ProjectSnapshot};

/// The code of the hint „schmale Tür“ (#347): the clear width of the door is below
/// `minimumDoorClearWidth` of the Project Settings. A warning of its own kind, which the UI
/// tells apart from an error by this code.
const NARROW_DOOR: &str = "narrowDoor";

/// A tolerance for the comparison of the clear width with the minimum, in metres: a door of
/// exactly the minimum is wide enough, also after rounding.
const NARROW_TOLERANCE: f64 = 1e-9;

/// The Door Types (#344).
pub(crate) static TYPES: ComponentTypes = ComponentTypes {
    component: ComponentKind::Door,
    kind: CadAttributeKind::DoorType,
    code_pattern: "T{nn}",
    fields: FieldTable {
        schema: fields::door_fields,
        record_path: fields::record_path,
        read: fields::value_of,
        write: fields::write,
        bound_errors: fields::bound_errors,
    },
    own_groups: &opening::OWN_GROUPS,
    own_keys: &[fields::HINGE_SIDE, fields::SWING_SIDE, fields::SLIDE_TO],
    standard: opening::standard_types::door_types,
};

pub(super) struct Door;

impl Opening for Door {
    fn types() -> &'static ComponentTypes {
        &TYPES
    }

    fn opening_rules() -> &'static [&'static str] {
        static RULES: LazyLock<Vec<&str>> = LazyLock::new(|| {
            vec![
                "Die Tür ist ein Subblock einer bestehenden Wand (references.hostRef) und liegt in deren Koordinaten (placement.coordinateFrame host).",
                "Die Öffnung darf über Länge und Höhe ihrer Wand hinausragen; das ist weder Fehler noch Warnung, nur der abgeleitete Wert protrudes (Richtungen top, bottom, start, end) und nichts, das zu reparieren ist. Ein Validation Error (Code subblockDetached), der jede Änderung blockiert, nach der er auftritt, ist nur eine Öffnung, deren Rohbaumaß (Länge entlang der Achse, Höhe über der Wandunterkante) keinen Punkt mit der Wand gemeinsam hat; Berühren an einer Kante oder Ecke genügt.",
                "Zwei Öffnungen derselben Wand dürfen sich nicht überschneiden (Fehler, Code openingsOverlap); Öffnungen, die sich nur berühren oder übereinander liegen, sind gültig.",
                "Die Schwellenhöhe (thresholdHeight) misst bis zur Unterkante der Öffnung; deren Oberkante liegt um ihre Höhe (opening.height) darüber. Eine neue Tür misst ab der Oberkante der Decke unter ihr (heightReference slabTop): der Decke auf dem Base Storey der Wand, deren Umriss die Mitte der Tür im Grundriss enthält und deren Oberkante dort unter der Oberkante der Wand liegt, bei mehreren der, deren Oberkante der Wandunterkante am nächsten liegt. Eine Decke über dem Raum (Oberkante auf oder über der Oberkante der Wand) zählt nicht; ohne Decke darunter misst die Schwelle ab der Unterkante der Wand, der Höhe ihrer Achse (Base Storey plus baseOffset). Mit heightReference wallBase, storey oder projectZero misst sie stattdessen von der Wandunterkante, der Höhe (elevation) des Base Storey oder von Projektnull.",
                "Die Tür ist eine Drehflügeltür, einflügelig (doorKind single) oder zweiflügelig (double, Anteil des Gangflügels activeLeafShare größer als 0 und kleiner als 1, nur bei double), oder eine Schiebetür (doorKind sliding, siehe unten); bei der Drehflügeltür ist die Bandseite (hingeSide) die Kante der Öffnung zum Anfang der Wandachse (left) oder zu ihrem Ende (right), bei zweiflügeligen die des Gangflügels, die Aufschlagseite (swingSide) die Wandseite, left oder right gesehen vom Anfang der Achse zum Ende, zu der die Türblätter aufgehen; ohne sie je left.",
                "Die Schiebetür (doorKind sliding) hat ein Blatt, das vor der Wand läuft (slidingKind surface, siehe unten für pocket): auf der Wandseite swingSide, ohne die Wand zu berühren, in die Richtung slideTo (left zum Anfang der Wandachse, right zu ihrem Ende) und mit der Überdeckung overlap (ab 0, Standard 0,05 m) des Blatts über beide Ränder der Öffnung; Blattarten, Zarge, Bodenluft und Griff wie bei der Drehflügeltür. Bandseite (hingeSide), Drehrichtung nach DIN (handing), Aufschlag-Symbol (swingSymbol) und Öffnungswinkel gelten nicht, slidingKind, slideTo und overlap nur bei der Schiebetür.",
                "Läuft das Blatt einer Schiebetür aus seiner geschlossenen Lage in die Richtung slideTo über das Ende der Wand hinaus, ist das nur eine Warnung (Code slideBeyondWall), keine Sperre; das lichte Maß rechnet wie bei der Drehflügeltür, der Hinweis narrowDoor gilt.",
                "Die Schiebetür, die in die Wand läuft (slidingKind pocket), hat eine Wandtasche: einen Hohlraum in der Mitte der Wand neben der Öffnung auf der Seite slideTo, so hoch wie die Öffnung, so lang wie das Blatt (Öffnungsbreite plus overlap; das geschlossene Blatt schließt an der anderen Kante der Öffnung und steckt um overlap in der Tasche) und so dick wie das Blatt plus pocketClearance der Projekt-Einstellungen (Standard 0,01 m) auf jeder Seite. Sie geht zu keiner Wandseite auf: die Aufschlagseite (swingSide) gilt für sie nicht. Die Tasche gehört zur Tür und wandert mit ihr; reicht sie über das Wandende, ragt die Tür heraus (protrudes, keine Warnung slideBeyondWall), und In Wand einpassen holt auch die Tasche ganz in die Wand.",
                "Überschneidet die Wandtasche eine andere Öffnung derselben Wand oder deren Tasche (Fehler, Code pocketOverlap) oder ist die Wand nicht dicker als die Tasche (Fehler, Code wallTooThinForPocket), ist die Änderung blockiert.",
                "Die Drehrichtung nach DIN (handing, dinLeft oder dinRight, gesehen von der Aufschlagseite) und das lichte Maß (clearWidth, clearHeight: Rohbaumaß minus Einbaufuge und Ansichtsbreite der Zarge links, rechts und oben, bei zweiflügeligen die Breite des Gangflügels) sind berechnet, nie gespeichert.",
                "Liegt das lichte Maß (clearWidth) unter minimumDoorClearWidth der Projekt-Einstellungen (Standard 0,80 m), gibt es nur einen Hinweis (Warnung mit Code narrowDoor); die Tür bleibt, wie sie ist.",
                "Das Türblatt (leaf.kind) ist glatt (plain), hat einen Glasausschnitt (glazedCutout, leaf.cutout mit x ab Bandkante, y ab Blattunterkante, width, height, glazing; ganz innerhalb jedes Blatts), ist ganz aus Glas (allGlass) oder hat Kassetten (panelled); Bodenluft (undercut) ab 0, Griff (handle) ein oder aus.",
                "Ein Türblatt mit Kassetten (leaf.kind panelled) hat leaf.panels: rows Zeilen und columns Spalten (ganze Zahlen ab 1) zwischen Friesen der Breite stileWidth am Rand und zwischen den Kassetten, je depth tief auf beiden Seiten des Blatts. Füllen die Friese das Blatt aus (keine Kassette breiter oder höher als 0, bei zweiflügeligen im schmaleren Blatt) oder ist 2 × depth nicht kleiner als leaf.thickness, ist das ein Validation Error (Code panelsDoNotFit).",
                "Türblatt (leaf.thickness) und Zarge (doorFrame.width, bei der Blockzarge doorFrame.kind block auch doorFrame.depth) sind größer als 0; die Einbauposition (insetReference, insetOffset) legt die Blockzarge in die Tiefe der Wand, die Umfassungszarge (wraparound) reicht von Wandfläche zu Wandfläche.",
                "Das Aufschlag-Symbol im Grundriss (swingSymbol) zeigt jedes Blatt um angle (größer als 0, höchstens 180 Grad) geöffnet, den Bogen voll (solid), gestrichelt (dashed) oder nicht (none), im Stift pen, ohne ihn im Konturstift der Wand.",
                "Die Tür liegt auf einem Layer des Projekts (layerRef), und ihre Verweise auf Baustoffe (Türblatt, Verglasung des Ausschnitts, Zarge) nennen bestehende Einträge der CAD-Attribute, ebenso die ihres Typs.",
                format!("Mit „Detail fördern“ (promotePart) bekommt ein Detail der Tür eine eigene ID als part: {}. Seine Werte stehen dann dort und ändern sich weiter auch über die Tür.", listed_details(&ComponentKind::Door))
                    .leak(),
                "Die Übersicht nennt bei der Tür thresholdHeight, doorKind, swingSide, bei der Drehflügeltür hingeSide und die Drehrichtung nach DIN (handing), bei der Schiebetür statt dessen slidingKind (surface oder pocket) und slideTo, die Blattart leafKind (plain, glazedCutout, allGlass oder panelled) exteriorDirection und bei der Drehflügeltür swingDirection, beide Einheitsvektoren im Grundriss von der Wand weg, bei der Bogenwand an der Mitte der Tür. exteriorDirection ist wie beim Fenster die Außenseite der Wand: die Seite, die vom Bereich weg zeigt, den die Achsen der Wände des Geschosses umschließen; sie fehlt, wo beide Seiten oder keine in einem solchen Bereich liegen (Innenwand zwischen zwei Räumen, freistehende Wand). swingDirection zeigt zur Aufschlagseite (swingSide), in die das Blatt aufgeht; bei der Schiebetür fehlt sie, bei der Schiebetür in die Wand (pocket) auch swingSide. swingSide ist left oder right gesehen vom Anfang der Wandachse zum Ende, nicht von der Tür aus: Geht die Tür nach außen auf, ist swingDirection gleich exteriorDirection, geht sie nach innen auf, entgegengesetzt; in einem geschlossenen Wandzug gegen den Uhrzeigersinn geht sie mit swingSide right nach außen und mit left nach innen auf.",
            ]
        });
        &RULES
    }

    fn opening_criteria() -> &'static [&'static str] {
        &["doorType", "typeRef", "host"]
    }

    fn part_materials(resolved: &Value) -> Vec<String> {
        fields::materials(resolved)
    }

    /// The Kennwerte of an opening and those of the door (#434): `thresholdHeight`,
    /// `doorKind`, `swingSide` and `hingeSide` as they resolve with its type, `handing` of a
    /// door with hinges (single or double) and `swingDirection`, the direction of its swing
    /// side (#449). A sliding door has `slidingKind` and `slideTo` instead of the hinge and no
    /// `swingDirection`, and every door `leafKind`, the kind of its leaf (#445); a door into
    /// the wall (`pocket`) opens to neither side of it: no `swingSide`. `exteriorDirection` is
    /// the exterior side of its wall, as with a window, but found from the walls round it
    /// (#449): a door has no exterior side of its own.
    fn opening_key_values(snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        let mut values = opening::key_values(snapshot, json);
        let resolved = types::resolved(snapshot, json);
        if let Some(ParameterValue::Number(height)) = fields::value_of("thresholdHeight", &resolved)
        {
            values.push(("thresholdHeight", json!(round_length(height))));
        }
        let text = |key: &str| match fields::value_of(key, &resolved) {
            Some(ParameterValue::Text(text)) => Some(text),
            _ => None,
        };
        if let Some(kind) = text(fields::DOOR_KIND) {
            values.push(("doorKind", json!(kind)));
        }
        let sliding_kind = fields::sliding_kind(&resolved);
        let into_wall = sliding_kind == Some(typed::SlidingKind::Pocket);
        let swing_side = fields::side_of(fields::SWING_SIDE, &resolved);
        if !into_wall {
            values.push(("swingSide", json!(swing_side)));
        }
        if sliding_kind.is_some() {
            if let Some(sliding_kind) = text(fields::SLIDING_KIND) {
                values.push(("slidingKind", json!(sliding_kind)));
            }
            values.push((
                "slideTo",
                json!(fields::side_of(fields::SLIDE_TO, &resolved)),
            ));
        } else {
            values.push((
                "hingeSide",
                json!(fields::side_of(fields::HINGE_SIDE, &resolved)),
            ));
            values.push(("handing", json!(fields::handing(&resolved))));
        }
        if let Some(ParameterValue::Text(leaf_kind)) =
            fields::value_of(fields::LEAF_KIND, &resolved)
        {
            values.push(("leafKind", json!(leaf_kind)));
        }
        if let Some(direction) = opening::wall_exterior_side(snapshot, json)
            .and_then(|side| opening::exterior_direction(snapshot, json, side))
        {
            values.push(("exteriorDirection", direction));
        }
        if sliding_kind.is_none()
            && let Some(side) = typed::WallSide::from_value(swing_side)
            && let Some(direction) = opening::exterior_direction(snapshot, json, side)
        {
            values.push(("swingDirection", direction));
        }
        values
    }

    fn check(
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        // The values as they resolve with the type (#344), e.g. its leaf and its reveal.
        let resolved = types::resolved(snapshot, json);
        let mut diagnostics = opening::validate(
            snapshot,
            record,
            &resolved,
            &TYPES.component,
            "thresholdHeight",
        );
        let id = string_field(json, "id").unwrap_or("<unknown>");
        let error = |message: String| {
            ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
        };
        diagnostics.extend(
            fields::bound_errors(&resolved)
                .into_iter()
                .map(|message| error(format!("door opening {id} {message}"))),
        );
        diagnostics.extend(panels::panels_error(&resolved).map(|message| {
            error(format!("door opening {id} {message}")).with_code(panels::PANELS_DO_NOT_FIT)
        }));
        diagnostics.extend(
            types::reference_errors(snapshot, json)
                .into_iter()
                .map(|message| error(format!("door {id} {message}"))),
        );
        diagnostics.extend(pocket::errors(snapshot, record, &resolved));
        // A door that is no valid Subblock of a wall gets the hint only once that is mended.
        if !diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        {
            diagnostics.extend(narrow_door(snapshot, record, &resolved));
            diagnostics.extend(sliding::beyond_wall(snapshot, record, &resolved));
        }
        diagnostics
    }
}

/// The hint „schmale Tür“ for the door `json` if its clear width is below the minimum of the
/// Project Settings; none for a door without a readable size.
fn narrow_door(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
) -> Option<ValidationDiagnostic> {
    let clear_width = fields::clear_size(json)?[0];
    let minimum = project_settings(snapshot).minimum_door_clear_width;
    (clear_width < minimum - NARROW_TOLERANCE).then(|| {
        let id = string_field(json, "id").unwrap_or("<unknown>");
        ValidationDiagnostic::warning(
            Some(record.relative_path().to_path_buf()),
            format!(
                "door {id} has a clear width of {clear_width} m, below the minimum of {minimum} m"
            ),
        )
        .with_code(NARROW_DOOR)
    })
}
