# Zurückgestellte Werkzeuge

**Stand:** Später – bewusst aus dem MVP gestrichen. Ausnahme sind die Werkzeuge unter [Jetzt im MVP](#jetzt-im-mvp).

| Werkzeug | Warum später | Ersatz im MVP | ADR |
| --- | --- | --- | --- |
| Dachfenster | Braucht den Dach-Typ | – | folgt aus 0101 |
| Vorhangfassade | Raster, Paneele, Pfosten und Riegel | Wand mit Fenstern, oder eine Wand mit Raster-Nodes in der [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils) | [0104](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0104-mvp-defers-curtain-wall-systems.md) |
| Haustechnik (MEP) | Systeme, Anschlüsse, Fließrichtung, Kollisionen | Objekt als Platzhalter | [0105](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0105-mvp-defers-typed-mep-objects.md) |
| Räume / Zonen | Raumerkennung, Flächenregeln | – | [0100](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0100-mvp-spaces-are-not-first-class-3d-objects.md) |
| Arrays / Instanzen (eigene Bauteile, z. B. 20 gleiche Stützen) | Gemeinsame Bearbeitung, Overrides | Kopien als einzelne Objekte. Nicht gemeint ist der Raster-Node, siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#gespeichert-wird-die-zusammensetzung) | [0099](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0099-mvp-repeated-objects-are-separate-records.md) |

## Jetzt im MVP

Am 12.10.2026 wurden diese Werkzeuge ins MVP geholt. Ihre ADRs werden angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)); die dort genannten Gründe sind die Punkte, die jetzt geklärt werden müssen.

| Werkzeug | Priorität | Zu klären (laut ADR) | Details | ADR |
| --- | --- | --- | --- | --- |
| Treppe | 1 | Podeste, Geländer, Kopfhöhe, Geschosskopplung, Normprüfung | [treppe.md](treppe.md) | [0102](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0102-mvp-defers-dedicated-stair-object-type.md) |
| Dach | 2 | Neigungen, Traufen, Entwässerung, Aufbauten, Öffnungen | noch nicht beschrieben | [0101](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0101-mvp-defers-dedicated-roof-object-type.md) |
| Geländer | 2 | Pfadverlauf, Pfosten, Füllungen, Anbindung an Treppe oder Kante | noch nicht beschrieben | [0103](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0103-mvp-defers-dedicated-railing-and-guard-object-types.md) |
