# Durchbruch (`penetration`)

**Rolle:** Subblock · **Stand:** Beschlossen am 21.10.2026 (B6, [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut; kommt mit M20

> **Name** (beschlossen am 23.11.2026): Das Werkzeug heißt **Durchbruch** (`type` `penetration`), nicht mehr „Öffnung“ (`opening`). **Öffnung** bleibt der Oberbegriff für Fenster und Tür, wie im Code (`component/opening/`). Die Datei heißt weiter `oeffnung.md`, damit bestehende Links gelten.

Wie das Öffnungs-Werkzeug in Archicad schneidet ein Durchbruch eine **Aussparung beliebiger Form** in Wand, Decke oder Dach, z. B. für Leitungen, einen Schacht über mehrere Geschosse oder eine Nische.

- **Form:** Umriss als Polygon mit Bögen (Eingabehilfen Rechteck, gedrehtes Rechteck, Kreis), extrudiert senkrecht zur Fläche des Hosts oder senkrecht nach oben/unten; **Tiefe** durch das ganze Bauteil (Standard) oder fest.
- **Host:** Der Durchbruch ist ein **Subblock** seines Hosts (`hostRef`), liegt in dessen Ordner, bewegt sich mit ihm und wird mit ihm gelöscht (siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)).
- **Über mehrere Bauteile:** Weitere Bauteile, die der Durchbruch schneidet (z. B. alle Decken eines Schachts), stehen als Verweise in seinen `references`. Der Durchbruch bleibt dabei ein Subblock seines einen Hosts, damit Hosting und Löschen eindeutig bleiben. Wird eines der weiteren Bauteile gelöscht, entfernt der Kernel den Verweis in derselben Änderung.
- **Lage** im Koordinatensystem des Hosts (`coordinateFrame: host`), wie beim Fenster.
- **Darstellung:** Im Grundriss mit Umriss und optional Kreuz (Durchbruch) bzw. gestrichelt über der Schnittebene; eigener Layer.
- **Aussparung der Decke bleibt:** Das Darüberzeichnen mit dem Decken-Werkzeug erzeugt weiter eine [Aussparung](decke.md#aussparungen-deckenausschnitt) als inneren Umriss der Decke. Sie ist die Abkürzung für den häufigsten Fall; einen Durchbruch braucht man, wenn er eine eigene ID haben, mehrere Bauteile schneiden oder eine Tiefe haben soll.
- **Deckenausschnitt einer Treppe** (beschlossen am 23.11.2026): Mit M20 schneidet ein Durchbruch bei der Decke mit einem *Element-Verweis* auf die [Treppe](treppe.md) den Ausschnitt über ihr; die Treppe selbst schreibt nie in die Decke. Bis dahin zeichnet man den Ausschnitt von Hand als Aussparung.
- **Ragt heraus** (z. B. Host verkleinert): Wie bei Fenster und Tür nach [ADR 0018](../../docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md) weder Fehler noch Warnung; ein Fehler ist nur ein Durchbruch, der seinen Host nicht mehr berührt (`subblockDetached`).

<!-- read_help geplant: Durchbruch, Nische -->

## Im Node-Flow

Haupt-Node: Umriss, Richtung, Tiefe, Host. Sein Körper geht wie der eines Fensters als Node **Boolean** (abziehen) in den Graphen des Hosts und der weiteren geschnittenen Bauteile (siehe [Verschneidung](verschneidung.md#im-node-flow)).

## Offen

- Feldnamen; ob Durchbrüche Schichten des Hosts mit einer Laibung abschließen (Vorschlag: später, wie die Laibung der Wand).
