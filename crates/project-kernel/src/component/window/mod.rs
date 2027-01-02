//! Fenster (`window`): an opening in a wall (see `opening/`), its height above the floor of
//! the wall in `parameters.sillHeight` (Brüstungshöhe), its fields as a table (`fields.rs`,
//! #331; frame, glazing, sills and installation since #333, the division by mullions and
//! transoms since #341, with their bounds checked here, the corner of a corner window since
//! #440, checked in `opening/corner.rs`)
//! and „Fenster anlegen“ (`window_creation.rs`).

pub(crate) mod fields;

use std::sync::LazyLock;

use serde_json::{Value, json};

use super::opening::details::listed_details;
use super::opening::module::Opening;
use super::opening::{self, corner, typed};
use super::shape::round_length;
use super::types::{self, ComponentTypes, FieldTable};
use crate::cad_attributes::CadAttributeKind;
use crate::component_kind::ComponentKind;
use crate::object_parameters::ParameterValue;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// The Window Types (#344).
pub(crate) static TYPES: ComponentTypes = ComponentTypes {
    component: ComponentKind::Window,
    kind: CadAttributeKind::WindowType,
    code_pattern: "F{nn}",
    fields: FieldTable {
        schema: fields::window_fields,
        record_path: fields::record_path,
        read: fields::value_of,
        write: fields::write,
        bound_errors: fields::bound_errors,
    },
    own_groups: &opening::OWN_GROUPS,
    own_keys: &[fields::EXTERIOR_SIDE],
    standard: opening::standard_types::window_types,
};

pub(super) struct Window;

impl Opening for Window {
    fn types() -> &'static ComponentTypes {
        &TYPES
    }

    fn opening_rules() -> &'static [&'static str] {
        static RULES: LazyLock<Vec<&str>> = LazyLock::new(|| {
            vec![
                "Das Fenster ist ein Subblock einer bestehenden Wand (references.hostRef) und liegt in deren Koordinaten (placement.coordinateFrame host).",
                "Die Öffnung darf über Länge und Höhe ihrer Wand hinausragen; das ist weder Fehler noch Warnung, nur der abgeleitete Wert protrudes (Richtungen top, bottom, start, end) und nichts, das zu reparieren ist. Ein Validation Error (Code subblockDetached), der jede Änderung blockiert, nach der er auftritt, ist nur eine Öffnung, deren Rohbaumaß (Länge entlang der Achse, Höhe über der Wandunterkante) keinen Punkt mit der Wand gemeinsam hat; Berühren an einer Kante oder Ecke genügt.",
                "Zwei Öffnungen derselben Wand dürfen sich nicht überschneiden (Fehler, Code openingsOverlap); Öffnungen, die sich nur berühren oder übereinander liegen, sind gültig.",
                "Die Brüstungshöhe (sillHeight) misst von der Unterkante der Wand, der Höhe ihrer Achse (Base Storey plus baseOffset), bis zur Unterkante der Öffnung; deren Oberkante liegt um ihre Höhe (opening.height) darüber. Mit heightReference (wallBase, storey oder projectZero) misst der Wert stattdessen von der Wandunterkante, der Höhe (elevation) des Base Storey oder von Projektnull, und mit heightAnchor top fixiert headHeight die Oberkante; die Höhe ändern verschiebt dann die Unterkante.",
                "Die Außenseite des Fensters (exteriorSide) ist die Seite der Wand, left oder right, gesehen vom Anfang ihrer Achse zum Ende; ohne sie left. Sie zeigt vom umschlossenen Bereich weg: in einem geschlossenen Wandzug gegen den Uhrzeigersinn ist sie right, im Uhrzeigersinn left. Die Übersicht nennt sie als exteriorDirection, einen Einheitsvektor im Grundriss von der Wand nach außen, bei der Bogenwand an der Mitte des Fensters.",
                "Rahmen und Glas sitzen um die Einbaufuge (installationGap, ab 0) kleiner im Rohbaumaß; das Rahmenmaß (frameWidth, frameHeight) ist berechnet. Die Einbauposition (insetReference exterior, interior, center oder core mit insetOffset) legt den Rahmen in die Tiefe der Wand.",
                "Jede Ansichtsbreite des Rahmens (frame.width oder frame.widths.top/bottom/left/right, links und rechts von außen gesehen) ist größer als 0 und kleiner als das halbe Rahmenmaß quer dazu; ein leeres Fenster (windowKind empty) hat weder Rahmen noch Glas.",
                "Die Teilung (division, nur beim Fenster standard) teilt den Rahmen mit Pfosten (division.mullions, Lage der Mitte von links von außen gesehen) und Kämpfern (division.transoms, Lage der Mitte von unten), je mit Breite größer als 0, im Rahmenmaß gemessen und ganz in der lichten Rahmenöffnung; jedes Feld dazwischen ist breiter als 0. Die Felder (division.fields) sind ein Raster: die Reihen zwischen den Kämpfern von unten, in jeder ein Feld je Platz zwischen den Pfosten von links, je mit Öffnungsart (operation fixed, turn, tiltTurn, tilt) und Anschlag (hinge left oder right); ohne Raster ist jedes Feld fest.",
                "Die Form (shape) ist rectangle (Standard, ohne Angabe ein Rechteck), segmentalArch (Stichbogen, Stichhöhe archRise größer als 0 und höchstens die halbe Breite), roundArch (Rundbogen, Stich die halbe Breite) oder round (Kreis, so breit wie hoch). Die Höhe misst bis zum Scheitel; Herausragen, Berühren und Überschneidung prüfen das umschreibende Rechteck. Der Bogen ist höchstens so hoch wie das Fenster und steigt beim Fenster mit Rahmen höher als Einbaufuge und Ansichtsbreite oben; sonst Fehler (Code shapeInvalid), ebenso ein Kämpfer über dem Bogenansatz (Pfosten enden am Bogen). Ein Rundfenster hat keine Teilung (Fehler, Code shapeWithoutDivision). Bogen und Kreis nur mit gerader Laibung oder Anschlag (Fehler, Code revealNotForShape). shape und archRise sind Werte des Fenstertyps.",
                "Die Fensterbänke innen und außen (sillInterior, sillExterior) sind je für sich da oder nicht, mit Ausladung über die Wandfläche, Dicke und seitlichem Überstand.",
                "Die Laibung (parameters.reveal) ist ohne Angaben gerade. Die Winkel innen, außen, am Sturz und an der Brüstung (interiorAngle, exteriorAngle, headAngle, sillAngle) liegen von 0 bis 60 Grad und gelten ab der Mitte des Rahmens (Einbauposition); der Anschlag (rebateDepth) ist kleiner als die äußere Schicht der Wand (die auf der Außenseite); die umgeschlagene Schicht (wrapLayer) zählt von 1 an der linken Wandfläche und ist eine Schicht der Wand; sie reicht bis an den Rahmen.",
                "Ein Eckfenster (parameters.corner, Gruppe Eckfenster, eigene Werte des Fensters und nicht des Typs) läuft über die L-Ecke am Ende corner.end (start oder end) seiner Wandachse in die Partnerwand, die nicht gespeichert, sondern aus der Verknüpfung berechnet wird. Beide Schenkel messen entlang ihrer Achse ab dem Schnittpunkt der Achsen: der eigene (opening.width) endet dort, der zweite (corner.legWidth) beginnt dort. Höhe, Brüstung, Rahmen, Verglasung, Fensterbänke, Laibung, Außenseite und Typ gelten für beide; corner.post ist ein Eckpfosten mit width oder null für die Ganzglasecke, corner.division die Teilung des zweiten Schenkels. Fehler: cornerWithoutConnection (keine L-Verknüpfung mit genau einer geraden Wand an diesem Ende, oder ein T), cornerWindowNotAtCorner (der eigene Schenkel endet nicht am Schnittpunkt), openingsOverlap auch mit den Öffnungen der Partnerwand; nur ein Fenster standard in Rechteckform. Ein Schenkel darf herausragen, das Fenster als Ganzes muss berühren.",
                "Die Übersicht nennt beim Fenster shape, wenn es kein Rechteck ist (wie sie mit dem Typ gilt), und beim Eckfenster cornerPartner, die ID der Partnerwand (fehlt ohne L-Ecke), und cornerLegWidth, die Breite des zweiten Schenkels.",
                "Das Fenster liegt auf einem Layer des Projekts (layerRef), und seine Verweise auf Baustoffe (Rahmen, Glas, Fensterbänke) nennen bestehende Einträge der CAD-Attribute, ebenso die seines Typs.",
                format!("Mit „Detail fördern“ (promotePart) bekommt ein Detail des Fensters eine eigene ID als part: {}. Seine Werte stehen dann dort und ändern sich weiter auch über das Fenster.", listed_details(&ComponentKind::Window))
                    .leak(),
            ]
        });
        &RULES
    }

    fn opening_criteria() -> &'static [&'static str] {
        &["windowType", "typeRef", "host"]
    }

    fn part_materials(resolved: &Value) -> Vec<String> {
        fields::materials(resolved)
    }

    /// The Kennwerte of an opening and `exteriorDirection`, the direction of its exterior
    /// side (#433); of a corner window `cornerPartner`, the ID of its partner wall if it has
    /// its L corner, and `cornerLegWidth`, the width of its second leg (#445).
    fn opening_key_values(snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        let mut values = opening::key_values(snapshot, json);
        let side = typed::exterior_side(json);
        if let Some(direction) = opening::exterior_direction(snapshot, json, side) {
            values.push(("exteriorDirection", direction));
        }
        if let Some(ParameterValue::Switch(true)) = fields::value_of(fields::CORNER, json) {
            if let Some(partner) = corner::corner_partner(snapshot, json) {
                values.push(("cornerPartner", json!(partner)));
            }
            if let Some(ParameterValue::Number(width)) = fields::value_of("corner.legWidth", json) {
                values.push(("cornerLegWidth", json!(round_length(width))));
            }
        }
        values
    }

    fn check(
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        // The values as they resolve with the type (#344): e.g. the frame, the division and the
        // reveal of the type in the rough opening of the window.
        let resolved = types::resolved(snapshot, json);
        let mut diagnostics =
            opening::validate(snapshot, record, &resolved, &TYPES.component, "sillHeight");
        let id = string_field(json, "id").unwrap_or("<unknown>");
        let error = |message: String| {
            ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
        };
        let messages = fields::bound_errors(&resolved)
            .into_iter()
            .chain(fields::division_errors(&opening::corner::own_parts_json(
                &resolved,
            )));
        diagnostics.extend(messages.map(|message| error(format!("window opening {id} {message}"))));
        diagnostics.extend(opening::shape::shape_errors(record, &resolved));
        diagnostics.extend(
            types::reference_errors(snapshot, json)
                .into_iter()
                .map(|message| error(format!("window {id} {message}"))),
        );
        diagnostics.extend(opening::corner::corner_errors(snapshot, record, &resolved));
        diagnostics
    }
}
