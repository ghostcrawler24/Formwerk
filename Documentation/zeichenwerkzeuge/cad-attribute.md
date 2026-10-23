# Einstellungen (CAD-Attribute)

**Stand:** Dateien, Prüfungen und Standardsatz gebaut in M3 ([#63](https://github.com/ghostcrawler24/Formwerk/issues/63)), Editoren in M3 ([#74](https://github.com/ghostcrawler24/Formwerk/issues/74), [#75](https://github.com/ghostcrawler24/Formwerk/issues/75)), Linientypen in M3.4 ([#178](https://github.com/ghostcrawler24/Formwerk/issues/178))

- **Was:** Layer, Layer-Kombinationen, Linientypen, Baustoffe, Oberflächen, Schraffur-Muster, Aufbauten (mehrschichtige Bauteile), Profile, Node-Vorlagen, Stiftsets, Einheiten; seit 21.10.2026 dazu Kriterien-Sets, Modellansichtsoptionen, Override-Regeln, Eigenschaften und Klassifizierungen (siehe [Archicad-Kernfunktionen](../archicad-funktionen.md)).
- **Gespeichert** gruppiert pro Art in `cad/`, je Datei `{ "recordSchemaVersion": 1, "entries": [ … ] }`. Jeder Eintrag ist eine Project Entity mit eigener ID und steht mit ID, Art und Pfad im Project Index; die Bauteile verweisen darauf (`layerRef`, `materialRef`, `assemblyRef`). Neue IDs vergibt der Kernel über `id-counters.json` (siehe [Wie IDs vergeben werden](../text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden)).

### Dateien und Felder

Alle Längen in m, Winkel in Grad, Stiftdicken in mm auf dem Papier.

| Datei | ID-Präfix | Felder eines Eintrags |
| --- | --- | --- |
| `cad/layers.json` | `layer-` | `id`, `name`, `visible` (`true`/`false`); `wireframe` (`true`/`false`, fehlt = `false`, seit [#172](https://github.com/ghostcrawler24/Formwerk/issues/172)); `intersectionGroup` (Verschneidungsgruppe, ganze Zahl ≥ 0, fehlt = 1, seit [#173](https://github.com/ghostcrawler24/Formwerk/issues/173)); `locked` (`true`/`false`, fehlt = `false`, seit [#171](https://github.com/ghostcrawler24/Formwerk/issues/171)); `folder` (Ordner als Pfad mit „/“, z. B. `"Tragwerk/Wände"`, keine leeren Teile; fehlt oder `""` = oberste Ebene, seit [#174](https://github.com/ghostcrawler24/Formwerk/issues/174)) |
| `cad/pen-sets.json` | `pen-set-` | `id`, `name`, `pens: [{ number, color, width, description }]`: Nummer 1–255, im Stiftset eindeutig; Farbe `#rrggbb`; Dicke > 0; `description` Text, darf fehlen (= leer). Seit [#184](https://github.com/ghostcrawler24/Formwerk/issues/184) hat jedes Stiftset **genau** die Stifte 1–255, die Datei mindestens ein Stiftset, und jeder Stift steht auf einer eigenen Zeile der Datei (siehe [Stiftsets](#stiftsets)). Welches Set der Grundriss zeigt, wählt bis zu den Saved Views (M14) die Sitzung. |
| `cad/hatch-patterns.json` | `hatch-` | `id`, `name`, `kind` (`solid` oder `lines`), `lines: [{ angle, spacing, offset }]` (nur bei `lines`, mindestens eine Linienschar, `spacing` > 0), `scale` (`paper`: Abstände in mm auf dem Papier; `model`: in m), `foregroundPen`, `backgroundPen` (Nummer oder `null` = transparent), `opacity` (0–100, Mischschraffur); seit [#181](https://github.com/ghostcrawler24/Formwerk/issues/181) optional `useWith` (Liste aus `drafting` Zeichnungsschraffur, `cut` Schnittschraffur, `cover` Deckschraffur, mindestens eins, in dieser Reihenfolge; fehlt = alle drei) |
| `cad/surfaces.json` | `surface-` | `id`, `name`, `color` (`#rrggbb`), `texture` (`null` oder `builtin:<name>`), `textureSize: [w, h]` (> 0), `roughness`, `metalness`, `transparency` (je 0–1). Seit [#188](https://github.com/ghostcrawler24/Formwerk/issues/188) optional `textureAlpha` (`true`/`false`, fehlt = `false`: Transparenz aus dem Alphakanal der Textur) und `emission: { color, strength }` (`#rrggbb`, Stärke ≥ 0; fehlt es oder ist die Stärke 0, leuchtet nichts) |
| `cad/building-materials.json` | `material-` | `id`, `name`, `cutHatchRef`, `cutForegroundPen`, `cutBackgroundPen` (Nummer oder `null`), `surfaceRef`, `priority` (ganze Zahl 0–999), optional `physical: { conductivity, density, heatCapacity }` (Zahlen ≥ 0); seit [#183](https://github.com/ghostcrawler24/Formwerk/issues/183) optional `environmental: { embodiedEnergy, embodiedCarbon }` (graue Energie in MJ/kg, CO₂-Äquivalent in kg CO₂-eq/kg, Zahlen ≥ 0) |
| `cad/assemblies.json` | `assembly-` | `id`, `name`, `layers: [{ materialRef, thickness, kind }]` von der linken zur rechten Fläche (gesehen vom Anfang zum Ende der Achse); mindestens eine Schicht, jede dicker als null, `kind` die [Schichtart](#aufbau) `core` (Kern), `other` (andere Schicht) oder `finish` (Endbearbeitung), seit [#179](https://github.com/ghostcrawler24/Formwerk/issues/179) statt `core` `true`/`false`. Eine Schicht mit `core` statt `kind` ist ein Validation Error (`Assembly assembly-002 layer 2 has core instead of kind (core, other or finish)`), den *CAD-Attribute ergänzen* beim Öffnen behebt. Die Gesamtdicke wird berechnet. Seit [#181](https://github.com/ghostcrawler24/Formwerk/issues/181) optional `useWith` (Liste aus `wall`, `slab`, `roof`, mindestens eins, in dieser Reihenfolge; fehlt = alle drei) |
| `cad/line-types.json` | `line-type-` | `id`, `name`, `kind` (`solid` oder `dashed`; `symbol` folgt mit M11), `dashes: [{ dash, gap }]` (nur bei `dashed`, mindestens eine Zeile, beide > 0; bei `solid` ohne Wirkung), `scale` (`paper`: mm auf dem Plan, Standard, auch wenn das Feld fehlt; `model`: m). Seit [#178](https://github.com/ghostcrawler24/Formwerk/issues/178), im Standardsatz. Ein fehlender Verweis auf einen Linientyp heißt durchgezogen. |
| `cad/criteria.json` | `criteria-` | `id`, `name`, `criteria: [{ field, operator, value }]`, die alle zusammen gelten (leere Liste = alle Bauteile), im Format von „nach Kriterien auswählen“ (siehe [Auswahl nach Archicad](../ui/ui-README.md#auswahl-nach-archicad)); `value` `null` = „keiner“. Seit [#161](https://github.com/ghostcrawler24/Formwerk/issues/161), nicht im Standardsatz: ohne Datei hat das Projekt keine Kriterien-Sets. |

### Prüfungen

Der Project Kernel prüft die Dateien bei jedem Laden und vor jeder Änderung; jeder Verstoß ist ein eigener Validation Error mit dem Pfad der Datei und der ID des Eintrags, z. B. `Layer layer-001 visible must be true or false`:

- **Format:** `recordSchemaVersion` 1, ein Array `entries`, jeder Eintrag mit `id`, `name` und den Feldern seiner Art wie oben.
- **Doppelte IDs** über alle Dateien und alle anderen Project Entities (`Project Entity ID … is already used by …`).
- **Verweise** müssen auf einen Eintrag der richtigen Art zeigen: `cutHatchRef` (Schraffur-Muster), `surfaceRef` (Oberfläche), `materialRef` jeder Aufbau-Schicht (Baustoff), am Bauteil `layerRef` (Layer), `parameters.materialRef` (Baustoff) und `parameters.assemblyRef` (Aufbau), z. B. `wall wall-001 parameters.assemblyRef references missing Assembly assembly-009`. Ein Eintrag, der noch verwendet wird, lässt sich deshalb nicht löschen.
- **Oberfläche pro Seite** ([#187](https://github.com/ghostcrawler24/Formwerk/issues/187)): `parameters.sideSurfaces` ist ein Objekt (`wall wall-001 parameters.sideSurfaces must be an object with a Surface per side`), jeder Schlüssel eine Seite (`… parameters.sideSurfaces.front is no side of a wall: left, right, start, end, top or bottom`), jeder Wert die ID einer Oberfläche (`… parameters.sideSurfaces.top must be the ID of a Surface`, `… parameters.sideSurfaces.right references missing Surface material-concrete`). Die Oberflächen der Seiten zählen als Verwendung, einmal je Bauteil: Eine Oberfläche, die nur ein Override nutzt, lässt sich nicht löschen.
- **Verschneidungsgruppe** eines Layers ([#173](https://github.com/ghostcrawler24/Formwerk/issues/173)): `intersectionGroup` darf fehlen (dann 1), sonst ist sie eine ganze Zahl ≥ 0 (`Layer layer-002 intersectionGroup must be a whole number of at least 0`).
- **Umweltwerte** eines Baustoffs ([#183](https://github.com/ghostcrawler24/Formwerk/issues/183)): Fehlt `environmental`, ist der Baustoff gültig (alte Projekte tragen nichts nach). Sonst ist `environmental` ein Objekt, und jeder Wert darin ist eine Zahl ≥ 0, wie bei `physical`: `Building Material material-001 environmental.embodiedCarbon must be a number of at least 0`.
- **Mitgelieferte Texturen:** `texture` einer Oberfläche nennt einen Namen, den der Kernel kennt: `beton`, `ziegel`, `putz`, `holz`, `daemmung` oder `metall` (`Surface surface-003 texture builtin:marmor is no supplied texture (beton, ziegel, putz, holz, daemmung, metall)`, seit [#78](https://github.com/ghostcrawler24/Formwerk/issues/78)). Seit [#188](https://github.com/ghostcrawler24/Formwerk/issues/188) kommen `lochblech` und `gitterrost` dazu, deren Bilder einen Alphakanal haben; die Meldung nennt alle acht Namen.
- **Emission und Textur mit Alpha** (seit [#188](https://github.com/ghostcrawler24/Formwerk/issues/188)): `textureAlpha` fehlt oder ist `true`/`false` (`Surface surface-004 textureAlpha must be true or false`); `emission` fehlt oder ist ein Objekt (`Surface surface-005 emission must be an object with color and strength`) mit `color` `#rrggbb` (`… emission.color must be #rrggbb`) und `strength` ≥ 0 (`… emission.strength must be a number of at least 0`).
- **Stiftnummern** (`foregroundPen`, `backgroundPen`, `cutForegroundPen`, `cutBackgroundPen`, am Bauteil `parameters.cutContourPen`) sind ganze Zahlen von 1 bis 255 (`… cutForegroundPen must be a pen number`). Seit [#184](https://github.com/ghostcrawler24/Formwerk/issues/184) hat jedes Stiftset jede dieser Nummern, darum nennt eine Stiftnummer in jedem Set einen Stift; vorher musste sie im ersten Stiftset der Datei stehen.
- **Stiftsets** ([#184](https://github.com/ghostcrawler24/Formwerk/issues/184)): Jedes Set hat jede Nummer von 1 bis 255 genau einmal. Fehlende Nummern sind ein Validation Error mit allen fehlenden Nummern (`Pen Set pen-set-001 lacks pen numbers 42, 100-102 (every Pen Set has the pens 1 to 255)`), ebenso eine doppelte (`… pen number 7 is used twice`) oder eine außerhalb 1–255 (`… pen number must be an integer from 1 to 255`) und eine Beschreibung, die kein Text ist (`… pen 3 description must be a string`). Eine Datei `cad/pen-sets.json` ohne Stiftset ist ein Validation Error (`cad/pen-sets.json must contain at least one Pen Set`); darum lässt sich das letzte Stiftset nicht löschen.
- **Linientypen** ([#178](https://github.com/ghostcrawler24/Formwerk/issues/178)): `Line Type line-type-005 kind must be solid or dashed`, `… dashes must be a non-empty list of dashes with dash and gap greater than zero` (nur bei `dashed`), `… scale must be paper or model` (fehlt `scale`, gilt `paper`). Am Bauteil muss `parameters.cutContourLineTypeRef` auf einen Linientyp zeigen (`wall wall-001 parameters.cutContourLineTypeRef references missing Line Type line-type-009`, bei einem Wert, der kein Text ist, `… must be the ID of a Line Type`). Ein Projekt ohne `cad/line-types.json` bleibt gültig.
- **Kriterien** eines Kriterien-Sets ([#161](https://github.com/ghostcrawler24/Formwerk/issues/161)): `criteria` ist eine Liste (`Criteria Set criteria-002 criteria must be a list of criteria`), jedes Kriterium ein Objekt mit `field`, `operator` und `value` (`… criterion 4 must be an object with field, operator and value`). Ein unbekanntes Feld, ein unbekannter Vergleich, ein Vergleich, der nicht zum Feld passt, oder ein Wert falscher Art ist ein Validation Error mit dem Grund von „nach Kriterien auswählen“, z. B. `Criteria Set criteria-001 criterion 3: the value of "thickness" needs to be a number in metres, not "dick"`. Ein Verweis auf einen fehlenden Layer, Aufbau, Baustoff oder ein fehlendes Geschoss ist nur eine **Validation Warning** (`Criteria Set criteria-001 criterion 2 references missing Assembly assembly-009`); das Set bleibt gültig und trifft dafür nichts. Kriterien-Sets zählen nicht als Verwendung: einen Eintrag, den nur ein Set nennt, kann man löschen.
- **Gesperrt** ([#171](https://github.com/ghostcrawler24/Formwerk/issues/171)): `locked` eines Layers ist optional; fehlt es, ist der Layer offen, ein Projekt aus M3 bleibt so ohne Umschreiben gültig. Steht es da, muss es `true` oder `false` sein (`Layer layer-002 locked must be true or false`).
- **Verwenden mit** ([#181](https://github.com/ghostcrawler24/Formwerk/issues/181)): `useWith` eines Schraffur-Musters oder Aufbaus ist optional; fehlt es, gilt der Eintrag für alles, alte Projekte bleiben so gültig. Steht es da, ist es eine Liste mit mindestens einem Wert seiner Art (`Hatch Pattern hatch-001 useWith must name at least one of drafting, cut, cover`), ein anderer Wert ist ein Fehler (`Assembly assembly-002 useWith floor is none of wall, slab, roof`). `cutHatchRef` eines Baustoffs zeigt auf ein Muster mit `cut` (`Building Material material-001 cutHatchRef hatch-004 is no Hatch Pattern used with cut`), `parameters.assemblyRef` einer Wand auf einen Aufbau mit `wall` (`wall wall-001 parameters.assemblyRef assembly-002 is no Assembly used with wall`; allgemein mit dem `type` des Bauteils, für Decke und Dach später `slab` und `roof`). Ein Muster, das noch Schnittschraffur eines Baustoffs ist, verliert `cut` deshalb nicht, ein Aufbau einer Wand nicht `wall`.
- **Ordner** ([#174](https://github.com/ghostcrawler24/Formwerk/issues/174)): `folder` eines Layers ist optional (dann oberste Ebene); steht es da, ist es `""` oder ein Pfad aus Ordnernamen, getrennt durch „/“, ohne leeren Teil (auch keinen nur aus Leerzeichen), sonst `Layer layer-002 folder must be a path like "Tragwerk/Wände"`.
- **Ausrichtung der Schnittschraffur** ([#182](https://github.com/ghostcrawler24/Formwerk/issues/182)): `parameters.hatchOrientation` einer Wand fehlt oder ist `global` oder `element` (`wall wall-001 parameters.hatchOrientation must be global or element`); bei einem anderen Wert behält die Wand ihre Parameter, und ihre Schraffur liegt global.

### Standardsatz

Ein neues Projekt bekommt den Standardsatz, die IDs in dieser Reihenfolge über `id-counters.json`:

- Layer „Wand“ (`layer-001`)
- Stiftset „Standard“ mit den Stiften 1–10 (1–6 schwarz von 0,13 bis 0,70 mm, 7 und 8 grau, 9 weiß, 10 hellgrau); seit [#184](https://github.com/ghostcrawler24/Formwerk/issues/184) die drei mitgelieferten Stiftsets **Standard** (`pen-set-001`, Stifte 1–10 wie bisher), **Graustufen** (`pen-set-002`) und **Entwurf** (`pen-set-003`), je mit den Stiften 1–255 (siehe [Stiftsets](#stiftsets))
- Schraffur-Muster: Vollfläche schwarz, Vollfläche hell, Schraffur 45°, Kreuzschraffur 45°, Schraffur 135° eng, Linien 0°
- Oberflächen Beton, Mauerwerk, Dämmung, Putz, Holz, je mit der passenden mitgelieferten Textur (`beton`, `ziegel`, `daemmung`, `putz`, `holz`), damit *voll gerendert* sofort Texturen zeigt
- Baustoffe Beton (Priorität 900), Mauerwerk (800), Dämmung (400), Putz (200) und Holz (600), mit physikalischen Werten
- Aufbauten „Außenwand verputzt“ (Putz 1,5 cm, Mauerwerk 17,5 cm als Kern, Dämmung 16 cm, Putz 1 cm) und „Innenwand“ (Putz 1 cm, Mauerwerk 11,5 cm als Kern, Putz 1 cm); Putz ist Endbearbeitung, Mauerwerk Kern, Dämmung andere Schicht ([#179](https://github.com/ghostcrawler24/Formwerk/issues/179))
- Linientypen ([#178](https://github.com/ghostcrawler24/Formwerk/issues/178)), nach allen anderen IDs (`line-type-001` bis `-004`), alle an Papier gebunden: „Durchgezogen“, „Gestrichelt“ (Strich 3 mm, Lücke 1,5 mm), „Fein gestrichelt“ (Strich 1 mm, Lücke 1 mm) und „Strichpunkt“ (Strich 6 mm, Lücke 1,5 mm, Punkt 0,5 mm, Lücke 1,5 mm). Sie liegen als Daten im Kernel (`crates/project-kernel/data/line-types.json`), nicht als Code.

„Wand anlegen“ setzt `layerRef` auf den Layer „Wand“, gibt es keinen solchen, auf den ersten Layer.

**Projekte aus M1 und M2** haben kein `cad/` und kein `layerRef`. Beim Öffnen ergänzt der Application Orchestrator sie über die Kernel-Änderung „CAD-Attribute ergänzen“ (`CompleteCadAttributes`): Fehlen alle sechs Dateien, schreibt sie den Standardsatz, und jedes 3D Object ohne `layerRef` bekommt den Layer „Wand“ (sonst den ersten Layer), neben `references`; alle anderen Felder bleiben samt Reihenfolge. Das ist kein Undo-Schritt und erscheint als Working Changes bis zum nächsten Model Commit. Ein Projekt, das beides schon hat, bleibt unverändert. Andere Validation Errors des Projekts halten das Ergänzen nicht auf, denn es behebt Fehler und erzeugt keine; nur ein Fehler, den es neu hinzufügen würde, blockiert es. Seit [#178](https://github.com/ghostcrawler24/Formwerk/issues/178) legt das Ergänzen außerdem `cad/line-types.json` mit den Linientypen des Standardsatzes an, wenn die Datei fehlt, auch wenn die übrigen Dateien da sind (ein Projekt aus M3); es schreibt nur diese Datei und `id-counters.json`, alles andere bleibt unverändert. Bei einem Projekt ohne `cad/` kommt die Datei einmal, mit dem Standardsatz.

**Projekte aus M3** ([#179](https://github.com/ghostcrawler24/Formwerk/issues/179)): Unabhängig davon, ob die sechs Dateien da sind, schreibt *CAD-Attribute ergänzen* in jeder Aufbau-Schicht mit `core` und ohne `kind` an derselben Stelle `kind` statt `core`: `core: true` wird `kind: "core"`, `core: false` wird `kind: "other"`. Alle anderen Felder bleiben samt Reihenfolge; auch das ist kein Undo-Schritt und erscheint als Working Changes.

**Stiftsets aus M3** ([#184](https://github.com/ghostcrawler24/Formwerk/issues/184)): Ebenso unabhängig davon, ob die Dateien schon da sind, ergänzt *CAD-Attribute ergänzen* jedes Stiftset um die Stifte 1–255, die ihm fehlen, aus dem mitgelieferten Set „Standard“. Jeder fehlende Stift kommt vor den ersten Stift mit höherer Nummer, sonst ans Ende; ein Set mit den Stiften 1–10 behält diese unverändert und bekommt 11–255 dahinter. Die vorhandenen Stifte und alle anderen Felder bleiben samt Reihenfolge; die Datei wird im Format mit einem Stift je Zeile geschrieben. Hat kein Set eine Lücke, bleibt die Datei unverändert.

### Attribut-Editoren

Das Menü *Attribute* hat je einen Editor für Layer, Stifte, Schraffur-Muster, Baustoffe, Oberflächen und Aufbauten ([#74](https://github.com/ghostcrawler24/Formwerk/issues/74), [#75](https://github.com/ghostcrawler24/Formwerk/issues/75)), seit [#178](https://github.com/ghostcrawler24/Formwerk/issues/178) auch für Linientypen (*Attribute › Linientypen*). Links stehen die Einträge mit Suche, Neu, Duplizieren und Löschen (ausgegraut mit Zähler, solange ein Bauteil oder Attribut den Eintrag nutzt), rechts die Parameterliste des Eintrags, unten OK und Abbrechen. OK schickt alle Änderungen als eine Änderung „Attribute ändern“ (`ChangeCadAttributes`), einen Undo-Schritt.

Die Parameterliste jeder Art beschreibt der Kernel (`cad_attribute_parameter_list`). Ihre Schlüssel sind die Felder oben; ein Feld in einem Objekt oder Array hat den Pfad mit Punkten (`physical.density`, `textureSize.0`). Listen von Zeilen sind Tabellen mit einer Spalte je Feld, im Editor mit Zeile hinzufügen, entfernen und nach oben oder unten verschieben:

| Art | Felder im Editor |
| --- | --- |
| Layer | Name, Sichtbar; seit [#172](https://github.com/ghostcrawler24/Formwerk/issues/172) *3D als Drahtmodell* (`wireframe`, Schalter), seit [#173](https://github.com/ghostcrawler24/Formwerk/issues/173) *Verschneidungsgruppe* (`intersectionGroup`, ganze Zahl ≥ 0), seit [#171](https://github.com/ghostcrawler24/Formwerk/issues/171) *Gesperrt* (`locked`, Schalter), seit [#174](https://github.com/ghostcrawler24/Formwerk/issues/174) *Ordner* (`folder`, Text, leer = oberste Ebene) |
| Stifte | Name, Tabelle *Stifte* (Nummer, Farbe, Dicke in mm, Beschreibung seit [#184](https://github.com/ghostcrawler24/Formwerk/issues/184)) |
| Schraffur-Muster | Name, Art (Vollfläche, Linienscharen), Tabelle *Linienscharen* (Winkel, Abstand, Versatz; nur bei Linienscharen), Gebunden an (Papier, Modell), Vorder- und Hintergrundstift (leer = transparent), Deckkraft in %; seit [#181](https://github.com/ghostcrawler24/Formwerk/issues/181) am Ende je ein Schalter *Verwenden mit Zeichnungsschraffur*, *… Schnittschraffur*, *… Deckschraffur* (`useWith.drafting`, `useWith.cut`, `useWith.cover`) |
| Oberflächen | Name, Farbe, Textur (leer oder eine mitgelieferte), Texturbreite und -höhe, Rauheit, Metall, Transparenz; seit [#188](https://github.com/ghostcrawler24/Formwerk/issues/188) *Transparenz aus der Textur* (`textureAlpha`, Schalter, nur sichtbar mit Textur, nach der Texturhöhe), *Leuchtfarbe* (`emission.color`) und *Leuchtstärke* (`emission.strength`) am Ende |
| Baustoffe | Name, Schnittschraffur, Vorder- und Hintergrundstift, Oberfläche, Verschneidungspriorität, optional Wärmeleitfähigkeit, Rohdichte, Wärmekapazität; seit [#183](https://github.com/ghostcrawler24/Formwerk/issues/183) optional Graue Energie (MJ/kg, `environmental.embodiedEnergy`) und CO₂-Äquivalent (kg CO₂-eq/kg, `environmental.embodiedCarbon`); dazu die Ansicht *Nach Priorität* (unten) |
| Aufbauten | Name, Tabelle *Schichten* (Baustoff, Dicke, Schichtart: Kern, andere Schicht oder Endbearbeitung, seit [#179](https://github.com/ghostcrawler24/Formwerk/issues/179); eine neue Zeile ist Kern) von links nach rechts; darunter die berechnete Gesamtdicke; seit [#181](https://github.com/ghostcrawler24/Formwerk/issues/181) nach der Tabelle je ein Schalter *Verwenden mit Wand*, *… Decke*, *… Dach* (`useWith.wall`, `useWith.slab`, `useWith.roof`) |
| Linientypen ([#178](https://github.com/ghostcrawler24/Formwerk/issues/178)) | Name, Art (Durchgezogen, Gestrichelt), Tabelle *Striche* (Strich, Lücke; nur bei Gestrichelt), Gebunden an (Papier in mm, Modell in m). Ein neuer Linientyp beginnt als „Neuer Linientyp“, durchgezogen, an Papier gebunden; ein Linientyp, der durchgezogen wird, verliert seine Striche. Gezählt wird jedes Bauteil, das ihn als Linientyp der Kontur nutzt. |

Kriterien-Sets (`criteriaSet`, [#161](https://github.com/ghostcrawler24/Formwerk/issues/161)) haben keinen Editor im Menü *Attribute*; man speichert, benennt und löscht sie im Panel *Suchen & Auswählen*. Ihre Parameterliste ist *Name* und die Tabelle *Kriterien* (`criteria`) mit den Spalten *Feld* (`field`, Auswahl), *Vergleich* (`operator`, Auswahl) und *Wert* (`value`, Art `criterionValue`: Zahl oder Text, leer = `null`). Ein neues Set beginnt als „Neues Kriterien-Set“ ohne Kriterien.

- Leere Felder: Ein Hintergrundstift oder eine Textur ohne Wert wird als `null` geschrieben, ein leerer physikalischer Wert fällt weg. Ein Muster, das Vollfläche wird, verliert seine Linienscharen. Leere Leuchtfarbe und Leuchtstärke entfernen `emission` ([#188](https://github.com/ghostcrawler24/Formwerk/issues/188)); einen fehlenden Schalter wie `textureAlpha` zeigt der Editor als aus. Ein leerer Umweltwert fällt ebenso weg, mit dem letzten auch `environmental` ([#183](https://github.com/ghostcrawler24/Formwerk/issues/183)).
- Ein neuer Eintrag beginnt gültig, z. B. ein Baustoff mit dem ersten Muster und der ersten Oberfläche des Projekts, ein Aufbau mit einer Schicht aus dem ersten Baustoff.
- Werte außerhalb der Grenzen graut der Editor aus (OK ist gesperrt). Was die Prüfungen oben verbieten (Priorität außerhalb 0–999, Aufbau ohne Schicht, doppelte Stiftnummer, verwendeter Eintrag gelöscht), blockiert der Kernel; der Editor bleibt offen und zeigt dessen Meldung, z. B. `Die Attribute wurden nicht geändert: Pen Set pen-set-001 pen number 1 is used twice`.
- **Ansicht nach Priorität** ([#183](https://github.com/ghostcrawler24/Formwerk/issues/183)): Der Baustoff-Editor schaltet rechts über *Ansicht* zwischen *Liste* (die Parameterliste) und *Nach Priorität* um. Diese Ansicht zeigt alle Baustoffe als Stufen nach ihrer Verschneidungspriorität, die höchste oben; Baustoffe gleicher Priorität stehen auf einer Stufe nebeneinander, einer ohne gültige Priorität ganz unten. Ein Klick wählt den Baustoff auch in der Liste links. Zieht man einen Baustoff auf eine Stufe, bekommt er deren Priorität (Gleichstand). Zieht man ihn in die Lücke zwischen zwei Stufen, bekommt er die Mitte zwischen seinen neuen Nachbarn, abgerundet; über der obersten Stufe zählt 1000 als Nachbar, unter der untersten −1 (ganz oben über 900 also 950, ganz unten unter 200 also 99). Ist zwischen den Nachbarn keine Zahl frei, rücken die Nachbarn in Zugrichtung um je 1, bis Platz ist (nach oben gezogen die oberen um +1, nach unten gezogen die unteren um −1; stößt das an 0 oder 999, rücken die anderen), und der Baustoff nimmt die frei gewordene Zahl. Neben der eigenen Stufe abgelegt bleibt alles, wie es ist. So ändern sich möglichst wenige Einträge. Alles bleibt im Editor bis OK; OK schickt nur die Baustoffe mit geänderter Priorität als eine Änderung „Attribute ändern“, und die Wände, die sie nutzen, werden neu verschnitten (ihr Cache-Key enthält die Baustoffe).
- Grundriss und 3D folgen sofort: Ändert sich ein Baustoff, Aufbau oder eine Oberfläche, gehen nur die Wände, die sie nutzen, wieder an die Geometry Engine (ihr Cache-Key enthält diese Einträge). Stifte und Schraffur-Muster ändern nur den Grundriss, ohne Engine; ebenso Linientypen ([#178](https://github.com/ghostcrawler24/Formwerk/issues/178)).
- Felder ohne Spalte ([#168](https://github.com/ghostcrawler24/Formwerk/issues/168)): Eine Tabellenzeile (Stift, Linienschar, Aufbau-Schicht, Kriterium) behält beim Ändern alle Felder, die keine Spalte sind, an ihrer Stelle, z. B. ein Feld einer neueren Formwerk-Version, auch ein Objekt oder Array. Dazu gibt der Kernel jeder Zeile beim Lesen nach ihren Spalten die Zelle `row` mit ihrer Position im Array (ab 0) mit. Der Editor schickt sie mit der Zeile unverändert zurück, auch wenn er die Zeile verschoben hat. Eine Zeile mit `row` schreibt der Kernel über die Zeile dieser Position: ihre Spalten bekommen die neuen Werte, alle anderen Felder bleiben samt Reihenfolge, eine Zelle ohne Wert entfernt ihr Feld. Eine neue Zeile hat kein `row` und bekommt nur die Felder ihrer Spalten; eine entfernte Zeile nimmt ihre Felder mit. `row` ist keine Spalte und wird nicht geschrieben; ein Wert, der keine ganze Zahl ab 0 ist, ist eine ungültige Änderung. Ein neuer Eintrag, auch ein duplizierter, bekommt nur die Spalten. Das Panel *Suchen & Auswählen* schreibt die Kriterien eines Sets weiter nur aus Feld, Vergleich und Wert.
- Verwenden mit ([#181](https://github.com/ghostcrawler24/Formwerk/issues/181)): Die Schalter `useWith.<Wert>` liest der Kernel aus der Liste `useWith` (fehlt sie, sind alle an) und schreibt sie zurück als Liste der eingeschalteten Werte in fester Reihenfolge; ein Eintrag ohne geänderten Schalter behält seine Liste oder ihr Fehlen. Ein neues Muster und ein neuer Aufbau gelten für alles, ein neuer Baustoff bekommt das erste Muster mit `cut`. Ein Verweis in einer Parameterliste kann einen **Filter** tragen (`ParameterDefinition::use_with`): Der Application Orchestrator bietet dann nur Einträge mit diesem Wert in `useWith` an. So zeigt die Schnittschraffur eines Baustoffs nur Muster mit `cut` und das Feld *Aufbau* der Wand im Einstellungsdialog, in der Infobox und in den Voreinstellungen nur Aufbauten mit `wall`.
- Stifte ([#184](https://github.com/ghostcrawler24/Formwerk/issues/184)): *Neu* öffnet im Stift-Editor das Menü *Neu aus mitgeliefertem Set* mit Standard, Graustufen und Entwurf; das neue Set heißt wie das gewählte und hat dessen 255 Stifte samt Beschreibung. So bekommt auch ein altes Projekt Graustufen und Entwurf. Dafür nennt der Orchestrator je Art die mitgelieferten Einträge (`CadAttributeList.supplied`, je `name` und `values`, aus `supplied_cad_attribute_values` des Kernels); nur Stiftsets haben welche, die übrigen Arten legen *Neu* wie bisher an. Ohne Wahl (`newValues`) beginnt ein Stiftset als „Neues Stiftset“ mit den Stiften von „Standard“. *Löschen* ist beim letzten Stiftset ausgegraut („Ein Projekt braucht mindestens ein Stiftset“). Die Beschreibung ist eine Spalte (`description`, Text, optional); leer gelassen, fällt das Feld weg.

## Layer, Stifte, Schraffuren und Baustoffe nach ArchiCAD-Art

**Stand:** Beschlossen am 08.10.2026, Baustoffe seit 13.10.2026

| | Bauteil mit Fläche (Wand, Decke, Objekt …) | Reines Linien-Element (Linie, Polylinie, Bemaßung …) |
| --- | --- | --- |
| **Layer** (`layerRef`) | Pflicht | Pflicht |
| **Baustoff / Aufbau** (`materialRef` / `assemblyRef`) | ja | – |
| **Stifte** für die 2D-Darstellung | ja, die Schnittschraffur kommt aus dem Baustoff | Stift ja |

- **Layer:** Jedes Element hat genau einen Layer.
- **Stift:** eine Nummer mit Farbe und Dicke in mm auf dem Papier. Ein Element speichert **nur die Stiftnummer**, nicht die Dicke.
- **Stiftset:** eine benannte Zuordnung von Stiftnummern zu Farbe und Dicke, z. B. „Entwurf“ oder „Ausführung“. Das Stiftset wählt die [Saved View](../plaene/plaene-README.md#saved-views) (seit 13.10.2026; vorher die View). Ein anderes Stiftset ändert die ganze Darstellung, ohne dass ein Bauteil angefasst wird.
- **Layer-Kombination** (beschlossen am 13.10.2026): eine benannte Einstellung, welche Layer sichtbar sind, z. B. „Baueingabe“ oder „Möblierung“. Wie Stiftsets und Override-Kombinationen wird sie von Saved Views verwendet; ändert man sie, ändern sich alle Saved Views, die sie nutzen. Seit 21.10.2026 hält sie alle Werte des Layers, nicht nur die Sichtbarkeit (siehe [Layer](#layer)).

## Layer

**Stand:** Beschlossen am 21.10.2026 (EB1–EB7, [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut. Gebaut sind nur Name und `visible`. Seit [#172](https://github.com/ghostcrawler24/Formwerk/issues/172) auch *3D als Drahtmodell* (`wireframe`), seit [#173](https://github.com/ghostcrawler24/Formwerk/issues/173) *Verschneidungsgruppe* (`intersectionGroup`), seit [#171](https://github.com/ghostcrawler24/Formwerk/issues/171) *Gesperrt* (`locked`).

Wie in Archicad hat jeder Layer:

| Wert | Bedeutung |
| --- | --- |
| **Sichtbar** | ein- oder ausgeblendet |
| **Gesperrt** | Elemente lassen sich sehen, aber in der UI und durch die KI nicht auswählen oder ändern (wie AI Access `locked`). Merge, Import und Undo ändern sie trotzdem, damit ein Projektstand immer zusammengeführt werden kann. |
| **3D als Drahtmodell** | in 3D-Views nur als Kanten |
| **Verschneidungsgruppe** | ganze Zahl ≥ 0. Bauteile verschneiden sich (Wandecken, Schichten nach Baustoff-Priorität, [Verschneidung](verschneidung.md)) nur, wenn ihre Layer **dieselbe Gruppe** haben; **0 = verschneidet nie**. So verschneidet z. B. die Möblierung nicht mit den Wänden. |
| **Ordner** | Layer liegen in Ordnern (auch verschachtelt). Ein Ordner lässt sich als Ganzes ein-/ausblenden und sperren; gespeichert wird der Ordner als Pfad am Layer, nicht als eigene Datei, damit ein Umsortieren nur den Layer ändert. |

- **Verschneidungsgruppe gebaut** ([#173](https://github.com/ghostcrawler24/Formwerk/issues/173)): Feld `intersectionGroup` (Standard 1), im Layer-Editor *Verschneidungsgruppe*; ein neuer Layer beginnt mit 1, ein Layer ohne das Feld zeigt 1, eine negative Zahl, ein Bruch oder ein leeres Feld sperrt OK. Zwei verknüpfte Wände verschneiden ihre L-Ecke bzw. ihren T-Anschluss nur, wenn beide Layer **sichtbar** sind und **dieselbe Gruppe größer 0** haben; sonst bleibt die Verknüpfung gespeichert, die Enden bleiben rechtwinklig, und die Körper überlappen (siehe [Wand, Ecken und Anschlüsse](wand.md)). Ändert man Gruppe oder Sichtbarkeit eines Layers, rechnen nur seine Wände und deren Partner neu.
- **Layer-Kombination** speichert pro Layer alle vier Werte (sichtbar, gesperrt, Drahtmodell, Verschneidungsgruppe).
- **Ebenen-Panel:** Im linken Navigator, dazu am Element per Rechtsklick „Layer ausblenden“, „Layer sperren“, „alle anderen ausblenden“ (siehe [UI](../ui/ui-README.md#linkes-panel-navigator-und-git)). Die Rechtsklick-Einträge sind gebaut mit [#175](https://github.com/ghostcrawler24/Formwerk/issues/175) (am gesperrten Bauteil dazu „Layer entsperren“, je ein Undo-Schritt mit dem Namen des Eintrags; siehe [UI, Rechtsklick-Menü am Bauteil](../ui/ui-README.md#m4l-bedienung-des-grundrisses)).
- **Layer neuer Elemente:** kommt aus der Werkzeug-Voreinstellung (pro Nutzer). Als Option landen alle neuen Elemente auf einer **aktiven Ebene**; welche das ist, gilt nur lokal für den Nutzer. Damit entfällt die feste Regel „Wand anlegen setzt den Layer *Wand*“, sobald es Werkzeug-Voreinstellungen mit Layer gibt.
- **Layouts** haben eigene Layer-Einstellungen, unabhängig vom Modell (mit M14).
- **3D als Drahtmodell, wie gebaut** ([#172](https://github.com/ghostcrawler24/Formwerk/issues/172)): Feld `wireframe` in `cad/layers.json`, `true` oder `false`; fehlt es, gilt `false`, ein Projekt aus M3 bleibt ohne Umschreiben gültig (sonst `Layer layer-001 wireframe must be true or false`). Im Layer-Editor heißt es *3D als Drahtmodell*, ein neuer Layer beginnt mit `false`. Wände auf einem solchen Layer zeigt die *3D*-View in beiden Darstellungsarten nur als Kanten; der Grundriss bleibt gleich. Die Szene trägt den Wert an jedem Mesh der Wand (`wireframe`), aus dem Layer zur Zeit der Szene. Er steht nicht im Cache-Key der Wand, Umschalten schickt also keine Wand an die Geometry Engine.

**Gesperrt, gebaut mit [#171](https://github.com/ghostcrawler24/Formwerk/issues/171):** Feld `locked` (`true`/`false`) am Eintrag in `cad/layers.json`, ohne Feld offen (Standard `false`). Der Layer-Editor zeigt es als Schalter **„Gesperrt“** nach *Sichtbar*, *3D als Drahtmodell* und *Verschneidungsgruppe*; ein Layer ohne Feld zeigt ihn aus, ein neuer Layer schreibt `"locked": false`. Bauteile auf einem gesperrten Layer bleiben in Grundriss und *3D* sichtbar, lassen sich aber weder auswählen noch ändern:

- **Im Project Kernel** blockiert „Änderung anwenden“ jede Änderung, deren Change Entries ein 3D Object nennen, dessen Layer **vorher oder nachher** gesperrt ist: Verschieben, Löschen, Einstellungen ändern, auch indirekt (*Versetzen* führt einen gesperrten Nachbarn nach), ebenso eine neue Wand auf einem gesperrten Layer und der Wechsel einer Wand auf ihn. Die Meldung nennt das erste betroffene Bauteil und den Layer mit Namen: `Die Wand wall-002 liegt auf dem gesperrten Layer „Tragwerk“` (im Orchestrator hinter dem Präfix der Aktion, z. B. „Die Bauteile wurden nicht verschoben: …“). Erlaubt bleibt eine Änderung, die am gesperrten Bauteil nur `references.connections` ändert: Eine Wand, die mit einer gesperrten verknüpft ist, lässt sich löschen oder wegziehen, die Verknüpfung der gesperrten löst sich dabei. Ausgenommen sind *Wiederherstellen* (Rückgängig/Wiederholen), *CAD-Attribute ergänzen* und *Attribute ändern* (Entsperren, ein Baustoff, den eine gesperrte Wand nutzt). Merge (M8) und Import (M16) müssen beim Bauen ebenso ausgenommen werden.
- **Nach Kriterien auswählen** (Suchen & Auswählen, Alle gleichen, KI-Auswahl) trifft keine Bauteile auf ausgeblendeten oder gesperrten Layern; die Auswertung im Kernel bleibt vollständig. Die Auswahl in der UI siehe [Auswahl nach Archicad](../ui/ui-README.md#auswahl-nach-archicad).
- Feldnamen: `locked` am Layer, in der Szene `SceneWall.locked` und `SceneMesh.locked` (in TypeScript optional, `true` = gesperrt); im Kernel `objects_on_locked_layers(snapshot)` neben `objects_on_hidden_layers` und `objects_on_wireframe_layers`, die Sperre in `crates/project-kernel/src/layer_lock.rs`.

**Ordner und Ebenen-Panel, gebaut mit [#174](https://github.com/ghostcrawler24/Formwerk/issues/174):** Feld `folder` am Eintrag in `cad/layers.json`, ein Pfad mit „/“ wie `"Tragwerk/Wände"` (verschachtelte Ordner); fehlt es oder ist es `""`, liegt der Layer auf der obersten Ebene. Einen Ordner gibt es nur, solange ein Layer darin oder darunter liegt; es gibt keine Ordner-Datei. Der Layer-Editor zeigt das Feld als Text **„Ordner“** am Ende; ein neuer Layer beginnt ohne Ordner, ein leeres Feld entfernt `folder`. Das **Panel „Ebenen“** im linken Panel zeigt die Layer als Baum und ändert sie sofort, jeweils als eine Änderung *Attribute ändern* mit eigenem Undo-Schritt (siehe [Linkes Panel](../ui/ui-README.md#linkes-panel-navigator-und-git)): ein Schalter oder die Verschneidungsgruppe als „Layer ändern“, ein Ordner mit einer Änderung je Layer darin und darunter (ein Change Entry je Layer), *Alle Layer einblenden* als „Alle Layer einblenden“. Den Namen des Undo-Schritts gibt der Aufrufer mit (`change_cad_attributes_named` im Orchestrator, `stepName` im `BackendClient`); ohne Namen heißt der Schritt weiter „Attribute ändern“.

## Linientypen

**Stand:** Beschlossen am 21.10.2026 (LT1–LT3); durchgezogen und gestrichelt gebaut in M3.4 ([#178](https://github.com/ghostcrawler24/Formwerk/issues/178)), die Symbollinie folgt mit M11

Ein Linientyp ist ein CAD-Attribut wie der Stift. **Überall, wo ein Element einen Stift hat, hat es auch einen Linientyp:** Linien, Konturen, Ansichtslinien, Schichtlinien, Teile über der Schnittebene. Ein Element speichert nur den Verweis.

- **Arten:** **durchgezogen**, **gestrichelt** (Folge aus Strich- und Lückenlängen) und **Symbollinie**. Die Symbollinie ist anders als in Archicad **aus 2D-Nodes** aufgebaut, wie die Kachel eines [Schraffur-Musters](#schraffur-muster), und wird entlang der Linie wiederholt.
- **Maßstab:** pro Linientyp an **Papier** (mm auf dem Plan, Standard) oder **Modell** (m) gebunden.
- **Export:** DWG/DXF bekommen gestrichelte Linientypen als Linientyp; Symbollinien werden wie Muster aus Nodes umgewandelt oder als einzelne Linien ausgegeben.

**Gebaut** ([#178](https://github.com/ghostcrawler24/Formwerk/issues/178)): Datei, Prüfungen, Standardsatz und Editor wie oben. Die Wand hat in der Gruppe *Darstellung* **Konturstift** (`cutContourPen`) und **Linientyp der Kontur** (`cutContourLineTypeRef`); beide gelten für die Kontur der Schnittflächen und für die Ansichtslinien (siehe [Wand](wand.md#einstellungen-ändern)). Die Szene des Geschosses nennt an jeder Linie ihren Linientyp (`SceneLine.lineType`, `null` = durchgezogen, auch bei einem fehlenden oder unlesbaren Linientyp) und liefert die verwendeten Linientypen (`StoreyScene.lineTypes`). Der Grundriss zeichnet eine gestrichelte Linie mit ihren echten Strichen: Strich und Lücke wechseln ab dem ersten Punkt und laufen über Ecken weiter, der letzte Strich darf kürzer sein. Papier-Längen gelten wie Stiftdicken im Maßstab des Grundrisses (heute 1:100, 3 mm sind 0,3 m im Modell; mit [#193](https://github.com/ghostcrawler24/Formwerk/issues/193) der gewählte), Modell-Längen in m; beim Zoomen behalten die Striche ihre Länge im Modell. *Dünne Linien* ändert nur die Breite. Ein geänderter Linientyp schickt keine Wand an die Geometry Engine. Linientypen für Schichtlinien und Endlinien folgen mit [#180](https://github.com/ghostcrawler24/Formwerk/issues/180).

## Baustoff

**Stand:** Beschlossen am 13.10.2026; Datei und Prüfungen gebaut in M3 ([#63](https://github.com/ghostcrawler24/Formwerk/issues/63)); Ansicht nach Priorität und Umweltwerte gebaut in M3.4 ([#183](https://github.com/ghostcrawler24/Formwerk/issues/183))

Wie in ArchiCAD verbindet der **Baustoff** die 2D- und die 3D-Darstellung. **Schnittschraffur und Oberfläche sind keine eigenen Nodes**, sondern gehören zum Baustoff. Der Baustoff ist ein **Parameter im Node**: im Haupt-Node, in jeder Schicht und in jedem Teil (Rahmen, Glas, Türblatt …). Selbst gebauter Geometrie, z. B. einer Holzlattung, weist der einfache Node *Material* einen Baustoff zu (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#einfache-nodes)).

Ein Baustoff hat:

- Name
- **Schnittschraffur:** Verweis auf ein [Schraffur-Muster](#schraffur-muster)
- Vorder- und Hintergrundstift der Schnittfläche
- **Oberfläche:** Verweis auf eine [Oberfläche](#oberfläche) für 3D
- **Verschneidungspriorität:** 0 bis 999. Der höhere Baustoff schneidet den tieferen, z. B. an Wandecken.
- **Physikalische Werte**, optional: Wärmeleitfähigkeit λ (W/mK), Dichte (kg/m³), Wärmekapazität. Im MVP werden sie nur gespeichert und angezeigt. Berechnungen wie U-Wert, Gewicht oder Mengen kommen später mit den [Routinen](../routinen/routinen-README.md).
- **Umweltwerte** (beschlossen am 21.10.2026, BS3), optional: z. B. graue Energie und CO₂-Äquivalent pro Einheit. Wie die physikalischen Werte nur gespeichert und angezeigt; gerechnet wird später mit den Routinen. Gebaut ([#183](https://github.com/ghostcrawler24/Formwerk/issues/183)) als `environmental: { embodiedEnergy, embodiedCarbon }`: graue Energie in MJ/kg und CO₂-Äquivalent in kg CO₂-eq/kg, je eine Zahl ≥ 0 (siehe [Dateien und Felder](#dateien-und-felder)).
- **Eigenschaften und Klassifizierung** (BS2): ID, Hersteller, Beschreibung, Klassifizierungen und eigene Eigenschaften wie bei jedem Bauteil (siehe [BIM-Daten](../bim-daten/bim-daten-README.md)).

**Im Editor** (beschlossen am 21.10.2026, BS1, BS4): Neben der Liste gibt es eine zweite Ansicht **nach Priorität**, in der man Baustoffe per Ziehen umsortiert; die Prioritäten werden dabei neu gesetzt (eine Änderung „Attribute ändern“). Die Ansicht und die Regel für neue Prioritäten sind gebaut ([#183](https://github.com/ghostcrawler24/Formwerk/issues/183), siehe [Attribut-Editoren](#attribut-editoren)). Jede Auswahlliste für Baustoff, Schraffur, Oberfläche, Aufbau, Linientyp und Stift zeigt eine **kleine Vorschau** (Schraffur mit Stiften, Oberfläche als Kugel, Aufbau als Schnitt).

**Bei mehrschichtigen Bauteilen:**

- Jede Schicht hat ihren eigenen Baustoff und bekommt so Schraffur und Oberfläche automatisch. Man muss nichts verbinden.
- Benachbarte Schichten mit gleichem Baustoff werden zu einer Schraffurfläche ohne Trennlinie.
- An Ecken und Anschlüssen verschneiden sich die Schichten nach der Priorität.
- Schraffur oder Oberfläche lassen sich **pro Schicht bzw. Teil** im Node überschreiben.
- Für das ganze Element gelten die **Schnittdarstellung**: Konturstift, Trennlinien zwischen den Schichten und Ausrichtung der Schraffur (am Element oder global).
- Ändert man einen Baustoff in der Bibliothek, ändern sich alle Bauteile, die ihn nutzen.
- Fenster und Tür funktionieren genauso, mit Teilen (Rahmen, Glas, Türblatt, Zarge) statt Schichten.

## Schraffur-Muster

**Stand:** Beschlossen am 13.10.2026, nicht gebaut

Schraffur-Muster liegen in der Bibliothek und **bestehen selbst aus Nodes**. Sie werden von Baustoffen (Schnittschraffur) und vom 2D-Werkzeug [Schraffur](2d-annotationen.md#werkzeuge) verwendet.

- **Arten:** Vollfläche, Muster und **Mischschraffur** (Deckkraft in %).
- **Muster-Kachel:** Breite und Höhe, Inhalt aus 2D-Nodes (Punkt, Linie/Kurve, Polygon, Raster/Array, Transformieren …). Die Kachel wird über die ganze Fläche wiederholt.
- **Vordergrundstift:** Farbe und Dicke der Musterlinien. **Hintergrundstift:** Füllfarbe hinter dem Muster, oder transparent. Beispiel Beton: grauer Hintergrund mit schwarzen Punkten.
- **Maßstab**, pro Muster wählbar, Standard Papier:
  - **an Papier gebunden:** Abstand in mm auf dem Papier, das Muster sieht in jedem Maßstab gleich dicht aus (z. B. Beton-Punkte).
  - **an Modell gebunden:** echte Größe in m, z. B. Fliesen 30 × 30 cm oder ein Backsteinverband.
- **Standardsatz** nach **SIA 400**. Eigene Muster baut man im Node-Editor und speichert sie.
- **Export:** DWG und DXF kennen nur Schraffuren aus Linienfamilien. Muster aus Nodes werden beim Export umgewandelt oder als einzelne Linien ausgegeben.

**Seit 21.10.2026** (SR1–SR5, [Archicad-Kernfunktionen](../archicad-funktionen.md)):

- **Kategorien „verwenden mit“:** Zeichnungsschraffur (2D-Werkzeug Schraffur), Schnittschraffur (Baustoff) und Deckschraffur. Ein Muster kann mehreren angehören; jede Auswahlliste zeigt nur die passenden. Gebaut in [#181](https://github.com/ghostcrawler24/Formwerk/issues/181) als Feld `useWith` (`drafting`, `cut`, `cover`, siehe [Dateien und Felder](#dateien-und-felder)); bisher filtert die Schnittschraffur des Baustoffs, die Zeichnungs- und Deckschraffur kommen mit ihren Werkzeugen.
- **Deckschraffur:** Decke und Dach (später auch Gelände) zeigen im Grundriss eine Schraffur auf ihrer Oberseite, z. B. ein Plattenraster. Sie ist ein Parameter des Bauteils: ein eigenes Muster oder **aus der Oberfläche** der Oberseite (siehe [Oberfläche](#oberfläche), Vektorschraffur).
- **Ausrichtung:** global, am Element oder **verzerrt** (Ursprung, Richtung und Verzerrung per Klick, z. B. für geneigte Dachflächen im Grundriss). Gespeichert werden Ursprung und Richtung am Element, berechnet wird die Darstellung.
- **Immer echte Darstellung:** keine vereinfachte Bildschirmdarstellung.
- **Bildschraffur:** später.
- **Gebaut mit [#182](https://github.com/ghostcrawler24/Formwerk/issues/182)** (Ausrichtung global und am Element für die Schnittschraffur der Wand): Die Wand hat in der Gruppe *Darstellung* den Parameter **Ausrichtung der Schnittschraffur**, `parameters.hatchOrientation` mit `global` (am Projektursprung, Standard; fehlt das Feld, gilt `global`, und *Einstellungen ändern* mit `global` entfernt es) oder `element` (Ursprung am Anfang der Achse, x entlang der Achse, bei einem Bogen entlang der Sehne, y links davon). Weil der Ursprung an der Achse hängt, geht eine Schraffur am Element beim Verschieben, Drehen und Spiegeln mit; beim Spiegeln tauschen Anfang und Ende der Achse (siehe [Wand spiegeln](wand.md#wand-spiegeln)), die Schraffur liegt dann am neuen Anfang entlang der gespiegelten Achse, eine schräge Linienschar behält dabei ihren Winkel zur Achsrichtung. Die typisierten Wandparameter tragen die Ausrichtung (`WallParameters::hatch_orientation`, `HatchOrientation::Global`/`Element`), die Schnittflächen der Szene Ursprung und Achsen (`hatchOrientation` mit `origin`, `xAxis`, `yAxis`). Der Viewport zeichnet jede Schraffur über diese allgemeine Ausrichtung, sodass *verzerrt* später nur Daten und die Klicks braucht, und immer echt: auch Linienscharen enger als ein Pixel bleiben stehen (siehe [Grundriss-Schnitt](../software-architektur/rendering-export.md#viewport-als-abgeschlossene-komponente)).

## Oberfläche

**Stand:** Beschlossen am 13.10.2026, nicht gebaut

Die Oberfläche bestimmt das Aussehen in 3D:

- Name
- Farbe
- **Textur:** Bild (JPG, PNG)
- **Texturgröße** in m (Breite × Höhe). Die Textur wird automatisch projiziert (Box Mapping); manuelles Ausrichten kommt später.
- Rauheit (0 bis 1), Metall (0 bis 1), Transparenz (0 bis 1)

- Seit 21.10.2026 (OF5, anders als Archicad): **Emission** (Leuchten, Farbe und Stärke) und **Textur mit Alpha** (Transparenz aus dem Bild). Die zwei Engines von Archicad werden nicht nachgebaut; das physikalisch basierte Modell bleibt.
  - **Gebaut mit [#188](https://github.com/ghostcrawler24/Formwerk/issues/188):** `emission: { color, strength }` und `textureAlpha` in `cad/surfaces.json` (siehe [Dateien und Felder](#dateien-und-felder)). Weil eigene Texturen unter `cad/textures/` noch fehlen, liefert die App zwei Texturen mit Alphakanal mit, **Lochblech** (`lochblech`, runde Löcher im Raster 4 × 4) und **Gitterrost** (`gitterrost`, vier Tragstäbe, acht Querstäbe), wie die übrigen im Code gemalt. Die *3D*-View setzt beides *voll gerendert* im Material um, wie die übrigen Werte der Oberfläche: Die Emission leuchtet in ihrer Farbe mit ihrer Stärke (Stärke 0 leuchtet nicht); mit `textureAlpha` werden Pixel der Textur mit weniger als 50 % Alpha ausgeschnitten, auch im Schatten. Ohne `textureAlpha` bleibt jedes Pixel der Textur deckend. *Einfach schattiert* zeigt wie bisher nur die Farbe.
- Seit 21.10.2026 (OF6): optional eine **Vektorschraffur** (Verweis auf ein Schraffur-Muster der Kategorie Deckschraffur), die in Ansichten, verdeckten Linien und als Deckschraffur im Grundriss erscheint, z. B. ein Ziegelverband (mit M14).

**Regeln:**

- **Oberfläche pro Seite** (beschlossen am 21.10.2026, OF1; ersetzt „eine Oberfläche für alle Seiten im MVP“): Standard ist die Oberfläche aus dem Baustoff. Pro **Seite** lässt sie sich überschreiben: Wand `left`/`right` (innen/außen nach der Bezugsseite), Kanten `start`/`end`/`top`/`bottom`; Decke und Dach `top`, `bottom` und jede Kante des Umrisses. Seiten werden **über ihren Namen** angesprochen, nie über ein Mesh (siehe [Leitplanken](../archicad-funktionen.md#text-basiertes-speichern)); die Overrides sind Parameter im Haupt-Node. Die Engine liefert die Seiten einer Wand als benannte Gruppen des Anzeige-Meshes (`left`, `right`, `start`, `end`, `top`, `bottom`, innen `boundary-<n>` zwischen den Schichten und `notch` an einer Aussparung; [ADR 0007](../../docs/adr/0007-flaechen-tragen-namen.md), [#169](https://github.com/ghostcrawler24/Formwerk/issues/169)).
  - **Gebaut für die Wand** ([#187](https://github.com/ghostcrawler24/Formwerk/issues/187)): `parameters.sideSurfaces` mit den Schlüsseln `left` (linke Fläche der ersten Schicht), `right` (rechte Fläche der letzten Schicht), `start`, `end`, `top`, `bottom` (an jeder Schicht) und je einer Oberflächen-ID, in dieser Reihenfolge und eine Zeile je Seite (siehe [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md)); ein fehlender Schlüssel heißt „aus dem Baustoff“, ohne Override fehlt das Objekt. Die Innenflächen `boundary-<n>` und `notch` behalten die Oberfläche des Baustoffs. Der Einstellungsdialog hat dafür die Gruppe *Oberflächen* (Parameter `sideSurfaces.left` … `sideSurfaces.bottom`, leer = aus dem Baustoff); *Außen* ist die Seite der Bezugslinie (bei Bezugsseite rechts `right`, sonst `left`, auch bei Mitte, Schicht und frei), *innen* die andere, bei verschiedenen Bezugsseiten heißen die Felder *Links* und *Rechts*. Die typisierten Wandparameter tragen die Oberfläche je Seite (`WallParameters::side_surface`), die Szene gibt jede Flächengruppe mit ihrer Oberfläche weiter (`SceneMesh.groups[].surfaceId`), und die *3D*-View zeigt jede Gruppe mit ihrem Material, auch über die Stücke, die ein T-Anschluss aus einer Schicht macht. Die Oberflächen der Seiten stehen im Cache-Key der Wand. Eine Werkzeug-Voreinstellung mit einer Oberfläche, die das Projekt nicht hat, legt die Seite mit Hinweis ohne Override an.
- **Oberflächen-Maler** (OF2): Im 3D wählt man eine Oberfläche und klickt auf Flächen; jeder Klick setzt den Override der getroffenen Seite (ein Undo-Schritt pro Klick). Eine Pipette nimmt die Oberfläche einer Fläche auf, „Overrides entfernen“ setzt die Seiten auf den Baustoff zurück. Braucht [Arbeiten im 3D](../ui/ui-README.md#auswahl-nach-archicad). Bei einer Freiform trifft der Maler den Ausgang eines Nodes und setzt dessen *Material*.
- **Katalog** (OF3): Die App liefert rund 30 Oberflächen mit Suche. Übernimmt man eine, wird sie ein normaler Eintrag in `cad/surfaces.json`; der Katalog selbst liegt nicht im Projekt.
- **Textur ausrichten** (OF4, vorher „später“): Im 3D setzt man auf einer Seite Ursprung und Richtung der Textur per Klick und setzt sie wieder zurück. Gespeichert werden Ursprung und Richtung pro Seite bzw. im Node *Material*; ohne Angabe bleibt die automatische Projektion (Box Mapping).
- **Texturen:** Die Standardtexturen werden mit der App geliefert und landen nicht im Projekt. **Eigene Texturen** liegen im Projekt unter `cad/textures/` und werden mitversioniert. Git LFS erst, wenn es nötig wird.

## Aufbau

**Stand:** Beschlossen

Ein **Aufbau** (`assemblyRef`) beschreibt ein mehrschichtiges Bauteil:

- Name
- Schichten von außen nach innen, pro Schicht **Baustoff** und **Dicke**
- Kernschicht (welche Schichten)
- Gesamtdicke: wird berechnet

Eine Wand oder Decke mit direkter Dicke (`thickness` + `materialRef`) verhält sich wie ein Aufbau mit einer Schicht.

**Seit 21.10.2026** (MB1–MB4, [Archicad-Kernfunktionen](../archicad-funktionen.md)):

- **Verwenden mit:** pro Aufbau Wand, Decke und/oder Dach; die Auswahlliste eines Werkzeugs zeigt nur passende Aufbauten. Gebaut in [#181](https://github.com/ghostcrawler24/Formwerk/issues/181) als Feld `useWith` (`wall`, `slab`, `roof`, siehe [Dateien und Felder](#dateien-und-felder)); die Wand bietet nur Aufbauten mit `wall` an, und der Kernel lehnt eine Wand mit einem anderen ab.
- **Schichtart:** statt Kern ja/nein drei Arten wie in Archicad: **Kern**, **andere Schicht**, **Endbearbeitung**. Sie steuert, wie Schichten an Anschlüssen verschneiden (Endbearbeitung läuft nicht durch den Kern), und die Darstellung „nur Kern“ der [Modellansichtsoptionen](../plaene/plaene-README.md#darstellung-nach-archicad). **Gebaut** seit [#179](https://github.com/ghostcrawler24/Formwerk/issues/179): Feld `kind` (`core`, `other`, `finish`) je Schicht, Spalte *Schichtart* im Aufbau-Editor, in den typisierten Wandparametern (`WallLayer::kind`; eine Wand mit direkter Dicke ist eine Kern-Schicht) und an L-Ecke und T-Anschluss (siehe [Wand](wand.md), Ecken und Anschlüsse). Die Darstellung „nur Kern“ kommt mit M14.
- **Schichtlinien und Endlinien:** pro Grenze zwischen zwei Schichten ein Stift und ein [Linientyp](#linientypen), pro Schicht ein Stift für die Endlinie am Bauteilende. Im Aufbau eingestellt, am Element überschreibbar.
- **Editor:** bis M4 eine Tabelle; mit dem visuellen Popup von M4 eine Grafik des Schnitts, in der man Schichten zieht und Dicken ändert.

## Profile

**Stand:** Beschlossen am 21.10.2026 (MB5), nicht gebaut

Anders als der Profil-Manager von Archicad entsteht ein Profil aus dem einfachen Node **Profil** (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#einfache-nodes)): Man baut den Querschnitt mit Nodes und speichert ihn als CAD-Attribut. Ein Profil gibt **Wand und Decke** einen eigenen Querschnitt statt Dicke oder Aufbau, z. B. ein Gesims; mit Stütze und Balken (später) gilt es auch für diese. Bauteile **verweisen** auf das Profil (eine Änderung wirkt überall), anders als eine [Node-Vorlage](#node-vorlagen), die kopiert wird. Pro Teilfläche des Profils gibt es einen Baustoff.

## Stiftsets

**Stand:** Beschlossen am 21.10.2026 (ST1–ST5). Gebaut in M3.4 ([#184](https://github.com/ghostcrawler24/Formwerk/issues/184)): 255 Stifte mit Beschreibung, die drei mitgelieferten Sets, *Neu* aus einem davon, eine Zeile je Stift. Raster und Wahl des Sets am Grundriss folgen mit [#185](https://github.com/ghostcrawler24/Formwerk/issues/185), der Austausch als JSON mit M15.

- **255 Stifte pro Set**, wie in Archicad. Stiftnummern sind damit zwischen Sets und Projekten austauschbar. Jeder Stift hat Farbe, Dicke und eine **Beschreibung** („Schnitt dick“).
- **Mitgeliefert:** die Sets **Standard**, **Graustufen** und **Entwurf** (farbig). Die Saved View wählt das Set (M14).
- **Bearbeiten** (anders als Archicad): Man bearbeitet **direkt das Set**. Alle Saved Views, die es nutzen, ändern sich sofort, wie beim Baustoff.
- **Ansicht:** Raster aller 255 Stifte als Farbfelder, mit Beschreibung; daneben die Werte des gewählten Stifts.
- **Austausch:** Export und Import eines Sets als JSON zwischen Formwerk-Projekten (über `trait Exporter`); STB-Dateien von Archicad später.
- **Speichern:** 255 Einträge pro Set, je eine Zeile, damit Git-Diffs nur den geänderten Stift zeigen.

**Gebaut mit [#184](https://github.com/ghostcrawler24/Formwerk/issues/184):**

- **Datei:** `cad/pen-sets.json` schreibt der Kernel wie jeden Project Record, nur jeder Stift steht als Objekt auf einer Zeile, die Felder in ihrer Reihenfolge:
  `{ "number": 5, "color": "#000000", "width": 0.5, "description": "Schnitt dick" },`
  Ein Objekt oder Array in einem Stift (Feld einer neueren Version) steht mit auf dieser Zeile.
- **Mitgelieferte Sets als Daten:** Die Tabelle liegt im Kernel als `crates/project-kernel/data/supplied-pen-sets.json` (Leitplanke „Daten statt Code“). Ein neues Projekt bekommt alle drei Sets, *Neu* im Stift-Editor legt ein Set aus einem davon an, und *CAD-Attribute ergänzen* füllt alte Sets aus „Standard“ auf (siehe [Standardsatz](#standardsatz)).
- **Die Tabelle:** Die Beschreibung eines Stifts ist in allen drei Sets dieselbe; eine Nummer hat also in jedem Set denselben Zweck, nur die Farbe wechselt. Die Dicken sind in allen drei Sets gleich.

  | Stifte | Standard | Graustufen | Entwurf | Beschreibung |
  | --- | --- | --- | --- | --- |
  | 1–6 | schwarz, 0,13 / 0,18 / 0,25 / 0,35 / 0,50 / 0,70 mm | wie Standard | blau `#1d4ed8`, grün `#15803d`, rot `#b91c1c`, orange `#c2410c`, violett `#6d28d9`, ocker `#a16207` | Kontur und Schraffur, Linie fein, Linie mittel, Linie kräftig, Schnitt dick, Schnitt sehr dick |
  | 7, 8 | grau `#808080`, 0,13 / 0,25 mm | wie Standard | hellblau `#60a5fa`, hellgrün `#4ade80` | Hilfslinie fein, Hilfslinie mittel |
  | 9 | weiß, 0,10 mm | weiß | weiß | Hintergrund |
  | 10 | hellgrau `#d9d9d9`, 0,10 mm | wie Standard | hellblau `#dbeafe` | Vollfläche hell |
  | 11–255 | 35 Farbgruppen zu je 7 Stiften mit den Dicken 0,13 / 0,18 / 0,25 / 0,35 / 0,50 / 0,70 / 1,00 mm | dieselben Dicken, jede Farbe in ihrem Grau (Helligkeit 0,299 R + 0,587 G + 0,114 B) | wie Standard | Name der Farbgruppe, z. B. „Rot dunkel“ |

  Die Farbgruppen nach Archicad-Vorbild: sieben Farben in je fünf Stufen von sehr dunkel bis sehr hell, in dieser Reihenfolge Grau (Stifte 11–45), Rot (46–80), Orange (81–115), Gelb (116–150), Grün (151–185), Blau (186–220) und Violett (221–255). Innerhalb einer Farbe folgen die Stufen *sehr dunkel*, *dunkel*, *mittel*, *hell*, *sehr hell* mit je 7 Stiften, z. B. Stifte 46–52 „Rot sehr dunkel“ (`#7f1d1d`), 53–59 „Rot dunkel“ (`#b91c1c`). Die genauen Farben stehen in der Datendatei.

## Node-Vorlagen

**Stand:** Beschlossen am 15.10.2026, nicht gebaut

Gespeicherte Ausschnitte eines Node-Graphen (Ergänzungs- oder Freiform-Vorlage). Standardvorlagen liefert die App, eigene liegen im Projekt unter `cad/node-templates/`, dazu gibt es eine persönliche Bibliothek über alle Projekte. Details: [Node-Vorlagen](../node-flow/node-flow-README.md#node-vorlagen).

## Wie ein 3D-Bauteil in 2D und 3D erscheint

Ein Bauteil mit Fläche trägt **beide** Darstellungen über seine Baustoffe:

- **2D-Eigenschaften** (Schnittfläche mit Schraffur und Stift, Umriss- und Ansichtslinien mit Stift) gehören zum Bauteil, werden aber **nur in 2D-Views** dargestellt: Grundriss, Schnitt, Ansicht.
- **3D-Eigenschaften** (Volumen, Oberfläche, Textur) werden in **3D-Views** dargestellt: Perspektive, Isometrie, Kamera.

Die Linien und Flächen selbst werden in jeder 2D-View aus dem 3D-Bauteil berechnet und nie gespeichert. Gespeichert sind nur die Einstellungen, mit welchem Stift und welcher Schraffur sie gezeichnet werden.

## Einheiten

**Stand:** Beschlossen am 12.10.2026

- **Frei einstellbar wie in ArchiCAD**, damit man dynamisch arbeiten kann: Der Nutzer wählt die Arbeitseinheiten getrennt für Länge (m, cm, mm …), Fläche, Volumen und Winkel sowie die Zahl der Nachkommastellen. Umstellen ist jederzeit möglich. Dachneigungen werden in Grad angegeben (beschlossen am 13.10.2026).
- **Gespeichert wird immer in einer festen Einheit** (Meter, wie in den Testprojekten). Umgerechnet wird nur bei Anzeige und Eingabe. So ändert ein Wechsel der Einheit keine Datei und erzeugt keinen Git-Diff.
- **Pro Projekt** (beschlossen am 12.10.2026): Die Einheiten sind wie bei ArchiCAD eine Projekteinstellung und für alle im Team gleich. Pläne und Bemaßungen sehen damit überall gleich aus.
- **Bemaßung pro View** (beschlossen am 12.10.2026): Bemaßungen nutzen standardmäßig die Projekteinheiten. Eine View kann sie überschreiben, z. B. Ausführungspläne 1:50 in mm. Die Einstellung steht in der `view.json` der View.

Für den Export: Layer werden zu DWG-Layern, Stifte zu Linienstärke und Farbe, Baustoffe zu IFC-Materialien und Oberflächen zu glTF-Materialien (siehe [Rendering und Export](../software-architektur/rendering-export.md#regeln)).

Quellen: ADR [0011](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0011-mvp-stores-cad-attributes-in-grouped-project-records.md) · Leere Stubs: [`dokumentation/cadagent/settings/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/settings/)
