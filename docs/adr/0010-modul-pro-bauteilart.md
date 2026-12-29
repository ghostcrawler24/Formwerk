# Modul pro Bauteilart: eine Schnittstelle, eine Registry

Alles, was der Project Kernel über die 3D Objects einer **Bauteilart** ([GLOSSARY.md](../../GLOSSARY.md), *Component Kind*) weiß, steht in **ihrem Modul** unter `crates/project-kernel/src/component/`, hinter der gemeinsamen Schnittstelle `ComponentModule`: Parameterliste und ihre Standardwerte, Wert lesen, Werte schreiben („Einstellungen ändern“), Prüfung, Hüllquader und Mengen. **Die Registry** `component_module(&ComponentKind)` ist ein erschöpfendes `match` über die Arten und liefert das Modul einer Art (keins für eine unbekannte). Prüfung (`validation.rs`), Derived Outputs (`derived_outputs.rs`) und Parameterliste (`object_parameters.rs`) fragen nur noch die Registry; sie kennen keine Art mehr. Jede Methode der Schnittstelle hat einen leeren Standard, eine Art ohne Parameterliste, Prüfung oder Mengen lässt sie einfach weg.

Gewählt, weil die Arten bisher als `match` oder `if` an je eigener Stelle in Prüfung, Ableitung und Parameterliste standen. Eine neue Art (Decke in M5, Dach in M12) hieß, alle diese Stellen zu finden; jetzt ist sie **ein Modul und eine Zeile in der Registry** (dazu ihre Variante und ihr Text in `component_kind.rs`, deren `match` der Compiler bis in die Registry durchsetzt).

## Schnitt

- **Ein Ordner oder eine Datei je Art:** `wall/` (`fields.rs`: die Felder der Wand als Tabelle, seit [#263](https://github.com/ghostcrawler24/Formwerk/issues/263); `parameters.rs`: „Einstellungen ändern“ und „Wand anlegen“; `validation.rs`: Achse und Höhe, Bezugsseite, Neigung, Verknüpfungen; `outputs.rs`: Hüllquader und Mengen), `window.rs`, `door.rs`, `slab.rs`, `generic_object.rs`.
- **Felder der Wand als Tabelle** ([#263](https://github.com/ghostcrawler24/Formwerk/issues/263)): ein Eintrag je Feld der Parameterliste in `wall/fields.rs`, gebaut auf dem Parameter-Schema (`SchemaField`: Definition mit Grenzen, Pfad im Record, Standardwert bei fehlendem Feld, Wert einer neuen Wand), dazu wie es gelesen und geschrieben wird, wo das mehr ist als am Pfad (z. B. die Höhe aus dem oberen Geschoss, „Dicke oder Aufbau“, das Weglassen des Standardwerts bei Neigung, Bogenwinkel und Schraffur-Ausrichtung). Parameterliste, Lesen, Schreiben, Prüfen einer Einstellung und die Standardwerte einer neuen Wand gehen über die Tabelle; die Prüfung des Records und `numerical_interpretation.rs` nehmen die Grenzen aus den Definitionen (`allows`, `bounds_text`). Ein neues Wandfeld ist ein Eintrag und sein Getter in den typisierten Wandparametern.
- **Gemeinsames ohne eigene Art:** `opening.rs` für Fenster und Tür (die Prüfung „Öffnung passt in die Wand“, Hüllquader in der Wand, Mengen); die beiden Module unterscheiden sich nur im Feld der Höhe über dem Boden (`sillHeight`, `thresholdHeight`). `thickness.rs` für „Dicke oder Aufbau“ von Wand und Decke, `shape.rs` für die Rechnung mit Quadern.
- **Placement typisiert:** Die Koordinatenbasis (`CoordinateFrame`, `placement.rs`) und die Lage einer Öffnung in ihrer Wand (`OpeningPlacement`) werden je einmal gelesen; Verschieben, Transformieren, Stutzen und die Achse im Grundriss (`RecordEdits::plan_axis`) lesen die Basis darüber statt über eigene Zeiger-Pfade. Achse und Bogenwinkel der Wand lesen weiter die Funktionen in `numerical_interpretation.rs`.
- **Die Reihenfolge der Prüfungen bleibt Verhalten** (`validation.rs`): je Record erst die allgemeinen Prüfungen (Schema, ID, CAD-Verweise, Art, Rolle, Storeys, Host), dann die des Moduls, dann der KI-Zugriff. Die Reihenfolge innerhalb einer Art legt ihr Modul fest.
- **Die typisierten Wandparameter** ([ADR 0004](0004-typisierte-wandparameter-vom-kernel.md)) bleiben in `derivation.rs` und sind weiter die Schnittstelle zur Geometrie; der Cache-Key der Derived Outputs (welche Records in den Hash gehen) bleibt in `derived_outputs.rs`.
- **Verschneidung mit anderen Arten** ([#497](https://github.com/ghostcrawler24/Formwerk/issues/497)): Das Modul gibt mit `join_plan` die Fläche eines Bauteils im Grundriss, ohne sie wird die Art nicht verschnitten. Welche zwei Arten sich treffen und wann, steht als Paar in `intersection_group.rs`.
- **In der Szene** des Orchestrators ist eine Art ein Adapter hinter `ComponentSource` (Bauteil-Quelle, [#266](https://github.com/ghostcrawler24/Formwerk/issues/266), `crates/application-orchestrator/src/scene/`): Kennung, Basis-Storey, Cache-Schlüssel, Körper und Grundriss-Stücke an der Schnitthöhe. Die Wand setzt sie um (`scene/wall.rs`) und ist die eingebaute erste Art in `ComponentSources` (`wall_sources`), weitere kommen über `Orchestrator::add_component_sources` dazu. Mesh-Cache und Grundriss kennen nur die Schnittstelle: Sie filtern jede Art gleich (Basis-Storey im Projekt, nicht auf einem ausgeblendeten Layer), und auch die Daten der Wand für die Werkzeuge (`StoreyScene.walls`) kommen darüber (`ComponentSource::scene_wall`, für andere Arten keine).

## Tests

`crates/project-kernel/tests/component_modules.rs` prüft Wand, Fenster und Tür an der Schnittstelle (Parameterliste, Lesen, Schreiben, Prüfung, Hüllquader, Mengen) und dass die Registry jede bekannte Art findet; `wall_fields.rs` die Tabelle der Wandfelder (jedes Feld der Parameterliste hat einen Eintrag, Standardwerte und Grenzen kommen aus ihm). Die Tests an Seam A (Prüfung, Derived Outputs, Parameter) laufen unverändert über die Registry.

## Considered Options

- **Arten als `match` an jeder Stelle (vorher):** kein Umweg, aber eine neue Art berührt Prüfung, Ableitung und Parameterliste je an eigener Stelle.
- **Nur Wand, Fenster und Tür als Module, der Rest als `match`:** kleiner, aber dann rufen Prüfung und Ableitung nicht nur die Registry; die übrigen Arten (Decke, Stütze, Unterzug, Freeform) haben nur Hüllquader, Mengen und eine kurze Prüfung und sind als dünne Module billig.
- **Eine Tabelle von Funktionszeigern statt eines Traits:** dieselbe Wirkung, aber ohne Standard je Methode und ohne `self` für gemeinsame Hilfen.
- **Schreiben je Record und Wert statt je Änderung:** „Einstellungen ändern“ der Wand verschiebt mit der Bezugsseite auch verknüpfte Wände; das Schreiben braucht deshalb alle Bauteile einer Änderung auf einmal und liefert die geänderten Records.

Beschlossen in der Spec von M3.6 ([#237](https://github.com/ghostcrawler24/Formwerk/issues/237)), gebaut im Ticket [#261](https://github.com/ghostcrawler24/Formwerk/issues/261).

## Nachtrag M5.3 (29.12.2026): heutiger Stand der Schnittstelle

Mit M5.3 ([#486](https://github.com/ghostcrawler24/Formwerk/issues/486)) stimmt „eine neue Art ist ein Modul und eine Zeile in der Registry“ auch für die Stellen, die seit M5 per `match` nach der Art fragten. Schritt für Schritt führt das [Rezept](../agents/neues-werkzeug.md) durch eine neue Art. Diese Stellen oben sind überholt:

- **Pflichtmethoden:** `kind`, `id_prefix` und `rules` (die Regeln als Sätze für die KI) hat jedes Modul. Alle übrigen haben eine Vorgabe; „jede Methode hat einen leeren Standard“ gilt nur für sie.
- **Neue Methoden:**

| Bereich | Methoden | Vorher in |
| --- | --- | --- |
| Rolle, Kriterien, Verbindungen, Assets, Spiegeln, Bauteil-Liste ([#548](https://github.com/ghostcrawler24/Formwerk/issues/548)) | `role`, `criteria_values`, `has_connections`, `asset_references`, `mirror`, `mirror_hosted`, `lists_quantities` | `representation.rs`, `criteria.rs`, `connection.rs` u. a. |
| Verschneidung ([#549](https://github.com/ghostcrawler24/Formwerk/issues/549)) | `cut_against` neben `join_plan` | `intersection_group.rs` |
| Cache-Key ([#549](https://github.com/ghostcrawler24/Formwerk/issues/549), [ADR 0004](0004-typisierte-wandparameter-vom-kernel.md#nachtrag-m53-29122026-typisierte-parameter-und-cache-key-je-art)) | `shape_inputs`, `cache_inputs`, `output_inputs` | `derivation.rs`, `derived_outputs.rs` |
| Typen ([#550](https://github.com/ghostcrawler24/Formwerk/issues/550), [ADR 0015](0015-typen-mit-ueberschreibung.md)) | `types` | `component/opening/types.rs` |
| Rückfall der Voreinstellung ([#551](https://github.com/ghostcrawler24/Formwerk/issues/551)) | `drops_missing_preset_material`, `keeps_preset_thickness` | `tool_presets.rs` im Orchestrator |

- **Verschneidung:** Das Paar der Arten steht nicht mehr in `intersection_group.rs`. Die Art, deren Fuß oder Kopf geschnitten wird, nennt die andere in `cut_against` (heute die Wand die Decke), beide geben ihre Fläche mit `join_plan`. Wann sich zwei Bauteile treffen, entscheidet dort weiter eine gemeinsame Regel (`meets`).
- **Heutige Dateien:** Ordner je Art `wall/`, `slab/`, `window/`, `door/`; Gemeinsames von Fenster und Tür in `opening/`, darin `module.rs` mit dem Trait `Opening`, über den beide Module dieselbe Umsetzung haben. Neben `thickness.rs` und `shape.rs` stehen `contour.rs`, `description.rs`, `renovation.rs`, `placement.rs`, `types.rs` und `cache_inputs.rs`.
- **Freiform und Objekt sind zwei Arten** ([#552](https://github.com/ghostcrawler24/Formwerk/issues/552)): `freeform.rs` (Freiform, ein Quader bis M11) und `generic_object.rs` (Objekt, ein importiertes Mesh). **Stütze und Unterzug** gibt es nicht mehr; ein Record mit ihrer Art hat eine unbekannte.
- **Szene:** `ComponentSources` kennt von Anfang an Wand, Decke und Öffnungen (Fenster und Tür), in `scene/wall.rs`, `scene/slab.rs` und `scene/opening.rs`. Die Daten für die Werkzeuge liefern `scene_wall`, `scene_slab` und `scene_opening`, jede mit leerer Vorgabe. Freiform und Objekt haben noch keine Quelle.
- **Was die Art weiter beim Namen nennt**, ist ein Befehl oder eine Rechnung nur für sie: die typisierten Parameter der Wand (`derivation.rs`), Verbindungen von Wänden (`connection.rs`), die Befehle an Öffnungen (`opening_*.rs`) und das Kriterium für den Typ (`type_field` in `criteria.rs`).
- **Tests:** `component_modules.rs` prüft jetzt jede Art, `tool_pattern.rs` ([#560](https://github.com/ghostcrawler24/Formwerk/issues/560)) die Teile, die eine Art mit Werkzeug haben muss.
