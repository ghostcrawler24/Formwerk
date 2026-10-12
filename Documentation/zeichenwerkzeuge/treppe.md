# Treppe

**Rolle:** Block · **Priorität:** 1 · **Stand:** Beschlossen am 12.10.2026 für das MVP, Parameter offen

Die Treppe gehört ab jetzt ins MVP. Bisher war sie zurückgestellt und sollte durch ein importiertes Objekt oder einen Grundkörper ersetzt werden (ADR [0102](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0102-mvp-defers-dedicated-stair-object-type.md)). Der ADR wird angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)). Einen `type`, Felder und Prüfregeln gibt es noch nicht; sie sind offen und müssen für das MVP festgelegt werden.

## Vorschlag für den Haupt-Node

Noch nicht beschlossen, nur Grundlage für die Diskussion (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#treppe)):

- **Geschoss unten/oben:** Die Treppe überbrückt die Höhe zwischen zwei Geschossen und wächst mit, wenn sich die Geschosshöhe ändert, wie die Wand mit `topStorey`.
- **Lauflinie:** gerade, L-, U- oder Wendelform
- **Laufbreite**
- **Steigung und Auftritt:** die Stufenmaße
- **Treppentyp:** gerade, L, U, Wendel

## Was ADR 0102 als Gründe für „später“ nannte

Diese Punkte müssen jetzt für das MVP geklärt werden:

- Podeste
- Geländer (siehe [Zurückgestellte Werkzeuge](zurueckgestellt.md#jetzt-im-mvp))
- Kopfhöhe
- Kopplung an die Geschosse
- Normprüfung, z. B. der Schrittmaßregel
