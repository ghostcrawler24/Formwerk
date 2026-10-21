# Öffnung (`opening`)

**Rolle:** Subblock · **Stand:** Beschlossen am 21.10.2026 (B6, [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut

Wie das Öffnungs-Werkzeug in Archicad schneidet eine Öffnung einen **Durchbruch beliebiger Form** in Wand, Decke oder Dach, z. B. für Leitungen, einen Schacht über mehrere Geschosse oder eine Nische.

- **Form:** Umriss als Polygon mit Bögen (Eingabehilfen Rechteck, gedrehtes Rechteck, Kreis), extrudiert senkrecht zur Fläche des Hosts oder senkrecht nach oben/unten; **Tiefe** durch das ganze Bauteil (Standard) oder fest.
- **Host:** Die Öffnung ist ein **Subblock** ihres Hosts (`hostRef`), liegt in dessen Ordner, bewegt sich mit ihm und wird mit ihm gelöscht (siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)).
- **Über mehrere Bauteile:** Weitere Bauteile, die die Öffnung schneidet (z. B. alle Decken eines Schachts), stehen als Verweise in ihren `references`. Die Öffnung bleibt dabei ein Subblock ihres einen Hosts, damit Hosting und Löschen eindeutig bleiben. Wird eines der weiteren Bauteile gelöscht, entfernt der Kernel den Verweis in derselben Änderung.
- **Lage** im Koordinatensystem des Hosts (`coordinateFrame: host`), wie beim Fenster.
- **Darstellung:** Im Grundriss mit Umriss und optional Kreuz (Durchbruch) bzw. gestrichelt über der Schnittebene; eigener Layer.
- **Aussparung der Decke bleibt:** Das Darüberzeichnen mit dem Decken-Werkzeug erzeugt weiter eine [Aussparung](decke.md#aussparungen-deckenausschnitt) als inneren Umriss der Decke. Sie ist die Abkürzung für den häufigsten Fall; eine Öffnung braucht man, wenn sie eine eigene ID haben, mehrere Bauteile schneiden oder eine Tiefe haben soll.
- **Passt nicht mehr** (z. B. Host verkleinert): Warnung wie beim Fenster, keine Sperre.

## Im Node-Flow

Haupt-Node: Umriss, Richtung, Tiefe, Host. Ihr Körper geht wie der eines Fensters als Node **Boolean** (abziehen) in den Graphen des Hosts und der weiteren geschnittenen Bauteile (siehe [Verschneidung](verschneidung.md#im-node-flow)).

## Offen

- Feldnamen; ob Öffnungen Schichten des Hosts mit einer Laibung abschließen (Vorschlag: später, wie die Laibung der Wand).
