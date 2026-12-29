//! Fenster (`window`): an opening in a wall (see `opening/`), its height above the floor of
//! the wall in `parameters.sillHeight` (Brüstungshöhe), its fields as a table (`fields.rs`,
//! #331; frame, glazing, sills and installation since #333, the division by mullions and
//! transoms since #341, with their bounds checked here, the corner of a corner window since
//! #440, checked in `opening/corner.rs`)
//! and „Fenster anlegen“ (`window_creation.rs`).

pub(crate) mod fields;

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::ComponentModule;
use super::cache_inputs::CacheInput;
use super::opening::{self, corner, typed, types};
use super::shape::round_length;
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::derived_outputs::BoundingBox;
use crate::object_parameters::{
    ParameterDefinition, ParameterSetting, ParameterValue, check_condition, component, values_of,
};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, DerivedModel, ProjectKernelError, ProjectRecord, ProjectSnapshot};

pub(super) struct Window;

impl ComponentModule for Window {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Window
    }

    fn id_prefix(&self) -> &'static str {
        "window"
    }

    fn role(&self) -> &'static str {
        "subblock"
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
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
            "Das Fenster liegt auf einem Layer des Projekts (layerRef).",
        ]
    }

    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        Some(fields::window_fields().parameter_list())
    }

    fn record_path(&self, key: &str) -> Option<String> {
        fields::record_path(key)
    }

    fn standard_values(&self, snapshot: &ProjectSnapshot) -> Option<Vec<ParameterSetting>> {
        Some(fields::standard_values(snapshot))
    }

    /// The value of the window, else of its type, else the standard value (#344).
    fn read(&self, snapshot: &ProjectSnapshot, json: &Value, key: &str) -> Option<ParameterValue> {
        fields::value_of(key, &types::resolved(snapshot, json))
    }

    /// The settings written into the records of the windows at the paths of their fields,
    /// the type as „Typ zuweisen“ (see [`types::assign`]); a setting whose condition does not
    /// hold afterwards is an invalid change.
    fn write(
        &self,
        snapshot: &ProjectSnapshot,
        entity_ids: &[String],
        settings: &[ParameterSetting],
    ) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
        let mut edits = RecordEdits::new(snapshot);
        for id in entity_ids {
            let (_, list, _) = component(snapshot, id)?;
            let json = edits
                .object_mut(id)
                .expect("a component with a readable record can be edited");
            opening::height::keep_fixed_edge(json, settings);
            for setting in fields::in_field_order(settings) {
                if setting.key == types::TYPE_REF {
                    types::assign(snapshot, &self.kind(), json, setting.value.as_ref());
                } else {
                    // What the window holds by the values with its type (#345), e.g. the sill
                    // of the type whose thickness the window overrides.
                    let reads = types::resolved(snapshot, json).into_owned();
                    fields::write_reading(json, setting, &reads);
                }
            }
            let values = values_of(self, snapshot, &list, json);
            for setting in settings.iter().filter(|setting| setting.value.is_some()) {
                check_condition(&list, &values, id, &setting.key)?;
            }
        }
        let mut records = edits.into_changed_records();
        records.retain(|record| record.before() != record.after());
        Ok(records)
    }

    /// The Kennwerte of an opening and `exteriorDirection`, the direction of its exterior
    /// side (#433); of a corner window `cornerPartner`, the ID of its partner wall if it has
    /// its L corner, and `cornerLegWidth`, the width of its second leg (#445).
    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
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

    fn validate(
        &self,
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        // The values as they resolve with the type (#344): e.g. the frame, the division and the
        // reveal of the type in the rough opening of the window.
        let resolved = types::resolved(snapshot, json);
        let mut diagnostics =
            opening::validate(snapshot, record, &resolved, &self.kind(), "sillHeight");
        let id = string_field(json, "id").unwrap_or("<unknown>");
        let error = |message: String| {
            ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
        };
        let messages = fields::bound_errors(&resolved)
            .into_iter()
            .chain(fields::division_errors(&resolved));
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

    fn shape_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        opening::inputs::shape_inputs(snapshot, json)
    }

    fn cache_inputs(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        _partners: &[String],
    ) -> Vec<CacheInput> {
        let materials = fields::materials(&types::resolved(snapshot, json));
        opening::inputs::cache_inputs(snapshot, json, materials)
    }

    fn mirror_hosted(&self, json: &Value, host: &Value) -> Option<Value> {
        opening::mirrored_in_host(json, host)
    }

    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        opening::bounding_box(snapshot, json)
    }

    fn quantities(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        derived: &DerivedModel,
    ) -> BTreeMap<String, f64> {
        opening::quantities(snapshot, json, derived)
    }

    fn lists_quantities(&self) -> bool {
        true
    }
}
