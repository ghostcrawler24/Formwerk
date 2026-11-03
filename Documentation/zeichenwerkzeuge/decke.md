# Decke / Boden (`slab`)

**Rolle:** Block · **Priorität:** 1 · **Stand:** Prototyp (vereinfacht); für M5 ergänzt am 02.11.2026 (siehe [Beschlossen für M5](#beschlossen-für-m5)); Umriss als Polygon, Werkzeug und Darstellung gebaut mit [#303](https://github.com/ghostcrawler24/Formwerk/issues/303), Bögen und Kreis mit [#304](https://github.com/ghostcrawler24/Formwerk/issues/304) (siehe [Gebaut in M5](#gebaut-in-m5))

- **Umriss:** 2D-Polygon, **auch mit Bögen** (beschlossen am 13.10.2026), gespeichert wie bei der Polylinie als *Bulge* pro Abschnitt (siehe [2D-Annotationen](2d-annotationen.md#werkzeuge)).
- **Eingabe** (beschlossen am 13.10.2026), wie in ArchiCAD: Polygon (Punkt für Punkt, mit Bögen), Rechteck, gedrehtes Rechteck, Kreis. Dieselben Methoden gelten für Aussparungen. Den **Kreis** hat Archicad bei der Decke nicht; er bleibt (bestätigt am 02.11.2026), z. B. für den Durchbruch einer Rundstütze, und wird als Polygon aus zwei Bögen gespeichert.
- **Dicke** wie bei der [Wand](wand.md): `thickness` (+ [Baustoff](cad-attribute.md#baustoff) über `materialRef`) **oder** `assemblyRef`.
- **Bezugsseite** `referenceSide`: legt fest, welche Kante auf der Höhe liegt.
  - `top` / `bottom` / `center`: Oberkante, Unterkante oder Mitte.
  - **Schicht** (neu, 12.10.2026): Die Höhe liegt am **Übergang zwischen zwei Schichten** des Aufbaus, z. B. zwischen Rohdecke und Estrich.
  - **Frei** (neu, 12.10.2026): Die Höhe liegt an einer **frei eingegebenen Stelle innerhalb der Gesamtdicke**, als Zahlenwert.
  - ADR [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) kennt nur die drei Werte oben und wird angepasst.
- **Höhe** (beschlossen am 13.10.2026): Die Decke liegt auf **Höhe des Bezugsgeschosses + Versatz**. Die Bezugsseite bestimmt, welche Kante dort liegt. Beispiel: Bezugsseite oben, Versatz 0 → die Oberkante liegt genau auf Geschosshöhe. Ändert sich die Geschosshöhe, wandert die Decke mit.
- **Funktion** (beschlossen am 13.10.2026): Boden, Decke, Bodenplatte oder **Flachdach**. Ein Flachdach ist also eine Decke, kein [Dach](dach.md). Die Funktion dient nur zum Filtern und für den IFC-Export.
- **Gefälle** (beschlossen am 13.10.2026, im MVP): für die ganze Decke **oder für einzelne Schichten**. Beispiel Flachdach: Die Dämmung liegt im Gefälle, die Kiesschicht darüber gleicht es wieder aus. Wie man es eingibt: siehe [Gefälle](#gefälle) (seit 02.11.2026).
- **Verknüpfung** mit anderen Elementen wie bei allen Werkzeugen (siehe [Verknüpfung](zeichenwerkzeuge-README.md#verknüpfung)).
- **Nodes:** Die Parameter oben bilden den Haupt-Node (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#decke--boden)).
- **Prototyp:** Er rechnete vereinfacht nur mit einem Rechteck aus `size` [Breite, Tiefe]; das gilt beim Lesen weiter (siehe [Gebaut in M5](#gebaut-in-m5)).

## Gebaut in M5

**Stand:** Gebaut am 03.11.2026 mit [#303](https://github.com/ghostcrawler24/Formwerk/issues/303) (Tracer Bullet) und [#304](https://github.com/ghostcrawler24/Formwerk/issues/304) (Bögen und Kreis), Aussparungen mit [#307](https://github.com/ghostcrawler24/Formwerk/issues/307), siehe [ADR 0013](../../docs/adr/0013-decke-als-umriss-mit-bulges.md)

- **Umriss** `placement.outline: [{ "point": [x, y], "bulge": 0 }, …]`: ein geschlossener Ring im Bezugssystem des Projekts, der letzte Punkt schließt an den ersten an. Der `bulge` gilt für den Abschnitt zum nächsten Punkt: 0 gerade, sonst ein Kreisbogen, der Tangens eines Viertels seines Zentriwinkels, positiv gegen den Uhrzeigersinn wie in DXF (1 = Halbkreis). Ein **Kreis** ist ein Ring aus zwei Punkten mit Bulge 1 (#304). Der Kantenwinkel `edgeAngle` kommt mit #313; Aussparungen stehen in `placement.cutouts` (#307, unten).
- **Prüfung** (Validation Error): weniger als drei Punkte (zwei mit einem Bogen genügen, z. B. der Kreis), keine Fläche, Umriss schneidet oder berührt sich selbst, auch Gerade–Bogen und Bogen–Bogen (#304), `size` und `outline` zusammen. Fläche, Volumen und Hüllquader rechnen die Bögen genau. Das alte Rechteck aus `parameters.size` gilt beim Lesen weiter als Umriss ab dem Ursprung.
- **Höhe:** Die Oberkante liegt auf der Höhe des Base Storey plus `parameters.baseOffset` (fehlt: 0); die Schichten liegen darunter, von oben nach unten. Bezugsseite, Funktion und Versatz: siehe Einstellungen (#305).
- **„Decke anlegen“** (ein Arm der Befehls-Beschreibung, ADR 0011): neue ID `slab-NNN` über `id-counters.json`, eine Datei, ein Undo-Schritt „Decke anlegen“; Fehlertext „Die Decke wurde nicht angelegt“.
- **Werkzeug-Voreinstellung *Decke*** (`tool-presets.json`, Werkzeug `slab`): Dicke oder Aufbau (Standard 0,25 m mit dem Baustoff „Allgemein“), Layer (Standard „Wand“). Ein Layer, Aufbau oder Baustoff, den das Projekt nicht hat, fällt mit Hinweis zurück.
- **Werkzeug *Decke*** in der Werkzeugleiste (Symbol `slab`, Taste F) mit den Methoden **Polygon** (Symbol `polygon`), **Rechteck**, **gedrehtes Rechteck** und **Kreis** (Symbol `circle`, Mittelpunkt und Radius, #304) als Symbol-Knöpfe der Infobox. Polygon: Punkt für Punkt; ab dem ersten Punkt wählt die Palette *Segment* am Zeiger wie bei der Polywand das nächste Stück, gerade oder Bogen (tangential, drei Punkte, Mitte und Radius; #304), z. B. für einen runden Erker. Klick auf den ersten Punkt, Doppelklick oder Enter schließt, Backspace nimmt den letzten Punkt zurück, Escape bricht ab. Fang, Tracker und Vorschau wie bei der Wand.
- **Einstellungen** (gebaut mit [#305](https://github.com/ghostcrawler24/Formwerk/issues/305), Feldtabelle `component/slab/fields.rs` wie bei der Wand): `parameters.referenceSide` (`top` Standard, `bottom`, `center`, `layer` mit `parameters.referenceLayerBoundary` ab 1, von oben gezählt, `free` mit `parameters.referenceOffset` ab Oberkante), `parameters.baseOffset` (Versatz der Bezugslinie zum Base Storey, Standard 0; die Decke folgt einer neuen Geschosshöhe, weil nie eine Höhe gespeichert wird), `parameters.function` (`floor` Standard, `ceiling`, `baseSlab`, `flatRoof`; nur zum Filtern, Kriterium `function`), dazu Dicke oder Aufbau (nur Aufbauten mit `useWith` `slab`), Layer und der Umbau-Status. Eine neue Bezugsseite lässt den Körper liegen und ändert `baseOffset` (setzt dieselbe Änderung `baseOffset`, gilt dieser). Prüfung wie bei der Wand (`layer` braucht einen Aufbau und eine Grenze zwischen zwei Schichten, `free` einen Abstand von 0 bis zur Gesamtdicke). Einstellungsdialog (Strg+T, Doppelklick sobald #306 die Decke trifft), Infobox der gewählten Decke (Aufbau, Dicke, Bezugsseite, Funktion, Oberkante über Projektnull nur lesen), Werkzeug-Voreinstellungen im Werkzeug *Decke* (Strg+T, Doppelklick auf das Werkzeug, Infobox), Spritze (`sprayToolPresets` erkennt die Decke) und Pipette (`useEyedropper`, sobald ein Klick eine Decke trifft).
- **Darstellung:** im Grundriss die Kontur in Stift 1 (unter der Schnittebene als Ansichtslinie, Bögen in Sehnen von höchstens 1 mm Abstand), in 3D ein Körper je Schicht mit den Flächen `top`, `bottom`, `edge-<n>` (bei einem Bogen die gekrümmte Fläche) und `boundary-<n>` zwischen den Schichten.
- **Auswählen und bearbeiten wie andere Bauteile** (gebaut am 03.11.2026 mit [#306](https://github.com/ghostcrawler24/Formwerk/issues/306)): Die Decke lässt sich im Grundriss über ihre Fläche und in 3D über ihren Körper anklicken, mit Tab zwischen Wand und Decke durchschalten und ist wie eine Wand hervorgehoben. Auf einem ausgeblendeten Layer erscheint sie nicht, auf einem gesperrten ist sie sichtbar, aber nicht wählbar und nicht änderbar („Die Decke slab-001 liegt auf dem gesperrten Layer …“). Die Pet Palette am Körper bietet **Verschieben, Drehen, Spiegeln, Erhöhen, Multiplizieren**; dazu kommen **Auf Geschoss verschieben/kopieren** und **Löschen**, jeder Befehl ein Undo-Schritt, der nur die Datei der Decke schreibt (Kopien bekommen eine neue ID `slab-NNN`). *Versetzen* ist für die Decke ausgegraut („Nur eine Wand lässt sich versetzen“). Verschieben und Transformieren behandeln den Umriss wie die Achse einer Wand (und ebenso einmal `placement.cutouts`); **Spiegeln** behält die Reihenfolge der Punkte, damit jede Kante ihre Nummer behält, und dreht die Bulges um. **Erhöhen** ändert `parameters.baseOffset`; die Höhe der Decke wird nie gespeichert und folgt der Geschosshöhe von selbst.
- **Aussparungen** (gebaut am 03.11.2026 mit [#307](https://github.com/ghostcrawler24/Formwerk/issues/307)) `placement.cutouts: [[{ "point": [x, y], "bulge": 0 }, …], …]`, Ringe im Format des Umrisses: Ist genau eine Decke ausgewählt, zeichnet das Werkzeug *Decke* mit derselben Methode eine **Aussparung** in sie („Aussparung anlegen“, ein Undo-Schritt, nur die Datei der Decke; die Decke bleibt ausgewählt), sonst eine neue Decke. Die Aussparung geht durch alle Schichten (3D-Flächen `cutout-<k>-edge-<n>`, *k* und *n* ab 1), der Grundriss zeigt ihre Kontur als weitere Linie der Decke; Fläche und Volumen der Decke sind ohne sie. Der Kernel normalisiert: Überlappt oder berührt sie eine bestehende Aussparung, verschmelzen beide an der Stelle der ersten; berührt sie den Außenrand, wird sie zur Einbuchtung im Umriss. Ganz außerhalb, über den Rand hinaus, die ganze Decke oder die Decke in Teile schneidend ist sie eine ungültige Änderung mit Meldung. Eine Datei mit Aussparungen, die außerhalb liegen, den Umriss berühren oder sich überlappen, ist ein Validation Error. Noch **nur gerade Kanten**: Bögen in Aussparungen (auch Methode *Kreis*) und Aussparungen in Decken mit Bögen kommen mit der Polygonrechnung mit Bögen (#308). Siehe [ADR 0013](../../docs/adr/0013-decke-als-umriss-mit-bulges.md), Teil Aussparungen.
- **Anschluss an Wände** (gebaut mit [#316](https://github.com/ghostcrawler24/Formwerk/issues/316)): Eine Wand, deren Fuß oder Kopf in der Decke liegt (von Unter- bis Oberkante) und deren Hüllquader den der Decke mit Volumen überlappt, verschneidet sich mit ihr, wenn beide Layer sichtbar sind und dieselbe Verschneidungsgruppe über 0 haben; Gruppe 0 verschneidet nie. Je Paar aus einer Schicht der Wand und einer der Decke, die sich in der Höhe überlappen, entscheidet erst die Schichtart (Kern vor Endbearbeitung), dann die Priorität der Baustoffe: Die schwächere Schicht wird um den Körper der stärkeren gekürzt; bei Gleichstand läuft die Decke durch. Die Schnittflächen heißen `notch` (wie am T-Anschluss der Wand). Nichts wird gespeichert; Decke und Wand stehen gegenseitig im Cache-Key. Eine Wand, die auf der Decke steht oder ganz durch sie hindurchgeht, wird nicht verschnitten. Einzelheiten unter [Wand › Ecken und Anschlüsse](wand.md).

## Aussparungen (Deckenausschnitt)

**Stand:** Beschlossen am 12.10.2026, präzisiert am 13.10.2026; gebaut am 03.11.2026 mit [#307](https://github.com/ghostcrawler24/Formwerk/issues/307) (gerade Kanten, siehe *Gebaut in M5*)

- **Kein eigenes Werkzeug:** Man wählt die Decke aus und zeichnet mit dem **Decken-Werkzeug** darüber, wie in ArchiCAD. ADR [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md) (nur ein Außenumriss ohne Löcher) wird angepasst.
- **Gespeichert** als **innerer Umriss in der Datei der Decke**. Die Aussparung gehört zur Decke, geht durch alle Schichten und wird mit ihr gelöscht.
- **Nur innerhalb der ausgewählten Decke**, höchstens bis an ihren Rand. Eine Aussparung kann deshalb nicht außerhalb liegen und gehört immer zu genau einer Decke.
- **Berührt die Kante einer Aussparung den Außenrand der Decke** (beschlossen am 15.10.2026), z. B. weil die Decke verkleinert wird, wird die Aussparung **Teil der Deckenform**: Sie ist dann eine Einbuchtung im Umriss und keine eigene Aussparung mehr.
- **Auch in Dachflächen** funktioniert es genauso (siehe [Dach](dach.md)).
- **Promotion bei Bedarf:** Soll eine Aussparung erweitert werden, z. B. mit einer Treppe verknüpft (siehe [Treppe](treppe.md)), bekommt sie eine eigene ID (siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)).

## Beschlossen für M5

**Stand:** Beschlossen am 02.11.2026 (Fragerunde vor dem Spec von M5), nicht gebaut

### Umriss bearbeiten

- **Pet Palette wie in Archicad**, für den Außenumriss und jede Aussparung: Punkt einfügen, Punkt verschieben, Punkt löschen, **Polygon addieren** und **Polygon abziehen**, dazu die schon beschlossenen *Kante versetzen*, *alle Kanten versetzen* und *Kante krümmen* (siehe [UI: Bearbeiten nach Archicad](../ui/ui-README.md#bearbeiten-nach-archicad)). Jeder Befehl ist ein Undo-Schritt und ändert nur die Datei der Decke.
- **Ungültiger Umriss ist ein Validation Error:** Ein Umriss, der sich selbst schneidet, wird abgelehnt. Zeichnet man eine Aussparung über eine bestehende, verschmelzen beide beim Zeichnen zu einer.

### Kanten

- **Kantenwinkel pro Kante:** Jede Kante *n* des Außenumrisses und der Aussparungen ist **senkrecht** (Standard) oder hat einen **eigenen Winkel**, wie in Archicad. Gespeichert pro Kante; die Seite heißt weiter „Kante *n*“ (siehe [Archicad-Kernfunktionen](../archicad-funktionen.md#text-basiertes-speichern), ADR [0007](../../docs/adr/0007-flaechen-tragen-namen.md)), sodass die Oberfläche pro Kante den Winkel übersteht.

### Gefälle

- **Gefällepfeil:** zwei Klicks im Grundriss, Startpunkt und Richtung, dazu der Wert (Anzeige in % oder °). Gespeichert: Punkt, Richtung und Gefälle, für die ganze Decke oder eine Schicht.
- **Höhe am Startpunkt:** „Bezugsgeschoss + Versatz“ mit der Bezugsseite gilt am Startpunkt des Pfeils; von dort fällt oder steigt die Decke bzw. Schicht.
- **Mehrere Gefälleflächen** (z. B. Flachdach mit Kehlen und zwei Abläufen): Man zeichnet **Teilungslinien** (Grat, Kehle) in die Decke; jede entstandene Teilfläche bekommt einen eigenen Gefällepfeil. Benachbarte Teilflächen müssen sich an ihrer Teilungslinie auf gleicher Höhe treffen; sonst ist das ein **Validation Error**.
- **Hinweis bei kleinem Gefälle:** Liegt das Gefälle unter einem Grenzwert (z. B. 1,5 % bei Flachdächern), gibt es einen abschaltbaren Hinweis, keinen Error. Der Grenzwert ist Daten, kein Code.
- Archicad kennt bei der Decke kein Gefälle; das ist eine Erweiterung von Formwerk.

### Anschluss an Wände

- **Wand trifft Decke** verschneidet nach der **Priorität der Baustoffe**, wie Wand und Wand: Die Schicht mit höherer Priorität läuft durch, die andere wird abgeschnitten. Nichts davon wird gespeichert; es wird berechnet (siehe [Baustoff](cad-attribute.md#baustoff)). Gebaut mit [#316](https://github.com/ghostcrawler24/Formwerk/issues/316), siehe [Gebaut in M5](#gebaut-in-m5).
- **Zauberstab für die Decke**, aus M13 vorgezogen: Taste + Klick in einen von Wänden umschlossenen Bereich erzeugt die Decke mit dem Umriss der Innenkanten (wahlweise Außenkanten oder Achsen). Der übrige Zauberstab bleibt in M13 (siehe [UI: Eingabehilfen](../ui/ui-README.md#eingabehilfen-nach-archicad)).

### Mengen

Berechnet, nie gespeichert: **Fläche brutto** (Außenumriss) und **netto** (ohne Aussparungen), **Umfang** und **Kantenfläche**, **Volumen netto** (ohne Aussparungen, mit Gefälle) und **pro Schicht** Fläche und Volumen (bei einer Schicht im Gefälle mit ihrer mittleren Dicke).

### Später

- **Randabschluss** und **Unterzug** kommen als Ergänzungs-Nodes mit M11 (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#decke--boden)).
- Ein Gefälle mit selbst berechneten Graten und Kehlen aus Tiefpunkten (wie ein Dachgenerator) ist nicht vorgesehen.

## Offen

- **Feldnamen**, bestätigt am 03.11.2026 (Spec [#301](https://github.com/ghostcrawler24/Formwerk/issues/301)): `placement.outline` (gebaut, #303), `placement.cutouts` (gebaut, #307), `parameters.slopes`, `parameters.slopeDividers`, `parameters.referenceSide` (gebaut, #305), `parameters.referenceLayerBoundary` (#305), `parameters.referenceOffset` (#305), `parameters.baseOffset` (#305), `parameters.function` (#305), `parameters.coverHatchRef`, `coverForegroundPen`, `coverBackgroundPen`, `coverHatchOrientation`, `renovationStatus` am Rahmen.

Quellen: ADR [0073](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0073-mvp-slabs-store-profile-and-thickness-not-explicit-solids.md), [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md), [0079](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0079-mvp-slabs-support-direct-thickness-and-assembly-reference.md), [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) · Beispiel: [`fixtures/valid-thickness-rules`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-thickness-rules/objects/)
