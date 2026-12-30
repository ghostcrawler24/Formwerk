# Treppe

**Rolle:** Block · **Priorität:** 1 · **Stand:** Beschlossen am 12.10.2026 für das MVP, Parameter beschlossen am 15.10.2026, nicht gebaut

Die Treppe gehört ins MVP. Bisher war sie zurückgestellt und sollte durch ein importiertes Objekt oder einen Grundkörper ersetzt werden (ADR [0102](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0102-mvp-defers-dedicated-stair-object-type.md)). Der ADR wird angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).

- **Formen:** gerade, L und U mit Podest. **Gewendelte Stufen und Spindeltreppe** sind **experimentell** im MVP.
- **Zeichnen** wie in ArchiCAD über die **Lauflinie** als Polylinie. Die Treppenform ergibt sich aus ihr. Die Lauflinie liegt in der Mitte, links oder rechts des Laufs.
- **Laufbreite.**
- **Geschosskopplung:** Die Treppe reicht vom Bezugsgeschoss bis zum oberen Geschoss, jeweils mit Versatz. Ändert sich die Geschosshöhe, werden die Steigungen neu berechnet, wie die Wand mit `topStorey`.
- **Steigung und Auftritt:** wahlweise über eine **Zielsteigung** oder über die **Schrittmaßregel** (2 Steigungen + 1 Auftritt). Die Anzahl Steigungen wird berechnet; alles lässt sich überschreiben.
- **Konstruktionsart:** massiv (Laufplatte) oder Wangentreppe. Holmtreppen kommen später.
- **Stufen:** Trittstufendicke, Unterschneidung, Setzstufe offen oder geschlossen (mit Dicke), Baustoff.
- **Podeste:** automatisch an jedem Knick der Lauflinie. Standardlänge = Laufbreite, einstellbar.
- **Handlauf:** einfacher Handlauf als optionaler Node (Seite, Höhe, Profil, Abstand zur Wand, Baustoff). Das **Geländer** kommt später (siehe [Zurückgestellte Werkzeuge](zurueckgestellt.md)).
- **Deckenausschnitt** (beschlossen am 23.11.2026, ersetzt den Knopf „Deckenausschnitt erzeugen“): Die Treppe schreibt nie in die Datei der Decke, und kein Node der Treppe ändert sie. In M6 zeichnet man den Ausschnitt **von Hand** als [Aussparung](decke.md#aussparungen-deckenausschnitt) der Decke, ohne Verknüpfung mit der Treppe. Mit M20 kommt er als [Durchbruch](oeffnung.md) **bei der Decke** mit einem *Element-Verweis* auf die Treppe und passt sich ihr dann an.
- **Darstellung im Grundriss:** Bruchlinie auf Schnitthöhe der View, Lauflinie mit Pfeil und Punkt am Antritt, Teil oberhalb der Schnitthöhe gestrichelt, Stufennummern wählbar.
- **Verknüpfung** mit anderen Elementen wie bei allen Werkzeugen (siehe [Verknüpfung](zeichenwerkzeuge-README.md#verknüpfung)); mit der Decke darüber nicht in M6 (siehe *Deckenausschnitt*).
- **Nodes:** alle Parameter unter [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#treppe).

<!-- read_help geplant: Treppe, Stiege, Wendeltreppe -->

## Normprüfung

- **Beim Zeichnen gibt es keine Warnungen** zu Normen.
- **Später** (nach dem MVP) kommt eine eigene Funktion **Normprüfer**. Sie markiert Elemente visuell: **rot** = verstößt gegen die Norm, **gelb** = nahe an der Grenze. Geprüft würden z. B. Steigung, Auftritt, Schrittmaß, Laufbreite und Kopfhöhe, mit Grenzwerten in den Einstellungen und Standardwerten für die Schweiz.

## Offen

- **Beim Bauen festzulegen:** `type` und Feldnamen.
