# Zone / Raum (`zone`)

**Rolle:** Block · **Stand:** Beschlossen am 21.10.2026 (B3, [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut. Bisher zurückgestellt (ADR [0100](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0100-mvp-spaces-are-not-first-class-3d-objects.md), wird angepasst).

Wie das Zonen-Werkzeug in Archicad beschreibt eine Zone einen **Raum**: Name, Nummer, Kategorie, Flächen und ein Raumstempel im Grundriss. Sie ist die Grundlage für Raumlisten und Flächenberechnungen (siehe [BIM-Daten](../bim-daten/bim-daten-README.md)).

<!-- read_help geplant: Zone -->

## Erzeugen

| Methode | Was gespeichert wird | Umriss |
| --- | --- | --- |
| **Automatisch** (Standard): Klick in einen Raum aus Wänden | ein **Innenpunkt** und das Geschoss | wird **aus den Wänden berechnet**, bei jeder Änderung neu (Innenkante der Wände, wie Archicad *Referenzlinie/Innenkante* wählbar) |
| **Manuell:** Polygon, Rechteck, gedrehtes Rechteck | das Polygon | wie gezeichnet |

- Weil bei der automatischen Zone nur der Innenpunkt gespeichert ist, ändert ein Verschieben der Wände **keine Zonen-Datei**: kein Diff, kein Merge-Konflikt. Liegt der Punkt nach einer Änderung in keinem geschlossenen Raum mehr, ist das eine **Warnung**.
- Der Zauberstab (siehe [UI](../ui/ui-README.md#eingabehilfen-nach-archicad)) erzeugt eine manuelle Zone aus einer vorhandenen Kontur. Der Zauberstab für 2D-Konturen kommt mit M13.1, die Zone mit M19.

## Parameter

- **Name, Nummer** (Nummerierung nach Muster, siehe [BIM-Daten](../bim-daten/bim-daten-README.md#nummerierung)), **Kategorie** (CAD-Attribut mit Farbe und Flächenart nach **SIA 416**, z. B. Hauptnutzfläche, Nebennutzfläche, Verkehrsfläche, Funktionsfläche).
- **Höhe** wie bei der Wand über Base / Top Storey Reference mit Versatz.
- **Raumstempel:** Vorlage (welche Werte), Lage relativ zur Zone. Der Stempel ist Teil der 2D-Darstellung der Zone, keine eigene Annotation; seine Werte sind immer aktuell.
- **Darstellung:** Füllung in der Farbe der Kategorie (über Layer und Modellansichtsoptionen ein/aus), in 3D als Volumen (Standard ausgeblendet).

## Berechnet, nie gespeichert

Umriss (bei automatisch), **Flächen nach SIA 416** (Nettogeschossfläche, Anteile nach Flächenart), Abzüge für Stützen, Schächte und Durchbrüche, Umfang, Volumen. Sie stehen im Raumstempel, in den Eigenschaften und in [Listen](../bim-daten/bim-daten-README.md#listen).

## Im Node-Flow

Haupt-Node: Innenpunkt oder Polygon, Geschoss, Höhe, Kategorie. Zonen-Erkennung und Flächen rechnet neutraler Code in 2D, ohne Geometry Engine (siehe [Leitplanken](../archicad-funktionen.md#modularität)).

## Offen

- Feldnamen; welche Werte der Standard-Raumstempel zeigt (Vorschlag: Name, Nummer, Fläche, Bodenbelag).
