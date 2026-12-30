# Zurückgestellte Werkzeuge

**Stand:** Später – bewusst aus dem MVP gestrichen. Ausnahme sind die Werkzeuge unter [Jetzt im MVP](#jetzt-im-mvp).

| Werkzeug | Warum später | Ersatz im MVP | ADR |
| --- | --- | --- | --- |
| [Stütze, Balken](stuetze-balken.md) | Beschlossen am 13.10.2026, bisher Priorität 2 im MVP | Freiform oder Objekt | – |
| Geländer | Beschlossen am 13.10.2026. Pfadverlauf, Pfosten, Füllungen, Anbindung an Treppe oder Kante | Handlauf der [Treppe](treppe.md) | [0103](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0103-mvp-defers-dedicated-railing-and-guard-object-types.md) |
| Dachfenster | Beschlossen am 13.10.2026 | – | folgt aus 0101 |
| Vorhangfassade | Raster, Paneele, Pfosten und Riegel | Wand mit Fenstern, oder eine Wand mit Raster-Nodes in der [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils) | [0104](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0104-mvp-defers-curtain-wall-systems.md) |
| Haustechnik (MEP) | Systeme, Anschlüsse, Fließrichtung, Kollisionen | Objekt als Platzhalter | [0105](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0105-mvp-defers-typed-mep-objects.md) |
| Gelände (Netz) | Beschlossen am 21.10.2026 (B7) | Import oder Freiform | – |
| Overrides an einzelnen Instanzen eines Moduls | Beschlossen am 21.10.2026 (J2): Module kommen ins MVP, Instanzen sind aber reine Kopien des Originals | Modul auflösen und als einzelne Bauteile weiterbearbeiten | [0099](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0099-mvp-repeated-objects-are-separate-records.md) |

<!-- read_help geplant: Geländer, Dachfenster, Vorhangfassade, Haustechnik, Gelände, Module -->

## Jetzt im MVP

Diese Werkzeuge waren laut ADR zurückgestellt und gehören jetzt ins MVP. Ihre ADRs werden angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).

| Werkzeug | Priorität | Details | ADR |
| --- | --- | --- | --- |
| Treppe | 1 | [treppe.md](treppe.md) | [0102](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0102-mvp-defers-dedicated-stair-object-type.md) |
| Dach | 2 | [dach.md](dach.md) | [0101](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0101-mvp-defers-dedicated-roof-object-type.md) |
| Zone / Raum (seit 21.10.2026) | 3 | [zone.md](zone.md) | [0100](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0100-mvp-spaces-are-not-first-class-3d-objects.md) |
| Module, verknüpfte Instanzen im Projekt (seit 21.10.2026) | – | [Gruppen und Module](../text-basiertes-speichern/text-basiertes-speichern-README.md#gruppen-und-module) | [0099](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0099-mvp-repeated-objects-are-separate-records.md) |

Das Geländer war am 12.10.2026 ebenfalls ins MVP geholt worden und ist seit dem 13.10.2026 wieder zurückgestellt.
