# Decke / Boden (`slab`)

**Rolle:** Block · **Priorität:** 1 · **Stand:** Prototyp (vereinfacht); für M5 ergänzt am 02.11.2026 (siehe [Beschlossen für M5](#beschlossen-für-m5)), nicht gebaut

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
- **Prototyp:** Er rechnet vereinfacht nur mit einem Rechteck aus `size` [Breite, Tiefe].

## Aussparungen (Deckenausschnitt)

**Stand:** Beschlossen am 12.10.2026, präzisiert am 13.10.2026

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

- **Wand trifft Decke** verschneidet nach der **Priorität der Baustoffe**, wie Wand und Wand: Die Schicht mit höherer Priorität läuft durch, die andere wird abgeschnitten. Nichts davon wird gespeichert; es wird berechnet (siehe [Baustoff](cad-attribute.md#baustoff)).
- **Zauberstab für die Decke**, aus M13 vorgezogen: Taste + Klick in einen von Wänden umschlossenen Bereich erzeugt die Decke mit dem Umriss der Innenkanten (wahlweise Außenkanten oder Achsen). Der übrige Zauberstab bleibt in M13 (siehe [UI: Eingabehilfen](../ui/ui-README.md#eingabehilfen-nach-archicad)).

### Mengen

Berechnet, nie gespeichert: **Fläche brutto** (Außenumriss) und **netto** (ohne Aussparungen), **Umfang** und **Kantenfläche**, **Volumen netto** (ohne Aussparungen, mit Gefälle) und **pro Schicht** Fläche und Volumen (bei einer Schicht im Gefälle mit ihrer mittleren Dicke).

### Später

- **Randabschluss** und **Unterzug** kommen als Ergänzungs-Nodes mit M11 (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#decke--boden)).
- Ein Gefälle mit selbst berechneten Graten und Kehlen aus Tiefpunkten (wie ein Dachgenerator) ist nicht vorgesehen.

## Offen

- **Beim Bauen festzulegen:** Feldnamen für Bezugsseite (Schicht, frei), Versatz, Funktion, Gefälle, Teilungslinien, Kantenwinkel und Aussparungen.

Quellen: ADR [0073](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0073-mvp-slabs-store-profile-and-thickness-not-explicit-solids.md), [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md), [0079](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0079-mvp-slabs-support-direct-thickness-and-assembly-reference.md), [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) · Beispiel: [`fixtures/valid-thickness-rules`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-thickness-rules/objects/)
