# Decke / Boden (`slab`)

**Rolle:** Block · **Priorität:** 1 · **Stand:** Prototyp (vereinfacht)

- **Umriss:** 2D-Polygon, **auch mit Bögen** (beschlossen am 13.10.2026), gespeichert wie bei der Polylinie als *Bulge* pro Abschnitt (siehe [2D-Annotationen](2d-annotationen.md#werkzeuge)).
- **Eingabe** (beschlossen am 13.10.2026), wie in ArchiCAD: Polygon (Punkt für Punkt, mit Bögen), Rechteck, gedrehtes Rechteck, Kreis. Dieselben Methoden gelten für Aussparungen.
- **Dicke** wie bei der [Wand](wand.md): `thickness` (+ [Baustoff](cad-attribute.md#baustoff) über `materialRef`) **oder** `assemblyRef`.
- **Bezugsseite** `referenceSide`: legt fest, welche Kante auf der Höhe liegt.
  - `top` / `bottom` / `center`: Oberkante, Unterkante oder Mitte.
  - **Schicht** (neu, 12.10.2026): Die Höhe liegt am **Übergang zwischen zwei Schichten** des Aufbaus, z. B. zwischen Rohdecke und Estrich.
  - **Frei** (neu, 12.10.2026): Die Höhe liegt an einer **frei eingegebenen Stelle innerhalb der Gesamtdicke**, als Zahlenwert.
  - ADR [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) kennt nur die drei Werte oben und wird angepasst.
- **Höhe** (beschlossen am 13.10.2026): Die Decke liegt auf **Höhe des Bezugsgeschosses + Versatz**. Die Bezugsseite bestimmt, welche Kante dort liegt. Beispiel: Bezugsseite oben, Versatz 0 → die Oberkante liegt genau auf Geschosshöhe. Ändert sich die Geschosshöhe, wandert die Decke mit.
- **Funktion** (beschlossen am 13.10.2026): Boden, Decke, Bodenplatte oder **Flachdach**. Ein Flachdach ist also eine Decke, kein [Dach](dach.md). Die Funktion dient nur zum Filtern und für den IFC-Export.
- **Gefälle** (beschlossen am 13.10.2026, im MVP): für die ganze Decke **oder für einzelne Schichten**. Beispiel Flachdach: Die Dämmung liegt im Gefälle, die Kiesschicht darüber gleicht es wieder aus.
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

## Offen

- **Beim Bauen festzulegen:** Feldnamen für Bezugsseite (Schicht, frei), Versatz, Funktion, Gefälle und Aussparungen.

Quellen: ADR [0073](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0073-mvp-slabs-store-profile-and-thickness-not-explicit-solids.md), [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md), [0079](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0079-mvp-slabs-support-direct-thickness-and-assembly-reference.md), [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) · Beispiel: [`fixtures/valid-thickness-rules`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-thickness-rules/objects/)
