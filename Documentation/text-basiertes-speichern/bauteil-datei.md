# Aufbau einer Bauteil-Datei

Jede Bauteil-Datei unter `objects/` hat denselben äußeren Rahmen. Nur der Inhalt von `parameters` hängt vom Werkzeug ab.

| Feld | Bedeutung |
| --- | --- |
| `id` | Stabile, typ-präfixierte ID (`wall-001`). Ändert sich nie, auch nicht beim Umbenennen. Einzige Ausnahme: Legen zwei Branches dieselbe ID an, wird beim Merge umnummeriert (siehe [Merge und Konflikte](../git-struktur/git-struktur-README.md#merge-und-konflikte)). |
| `recordSchemaVersion` | Formatversion, damit spätere Formatänderungen migriert werden können |
| `type` | Werkzeug/Objekttyp (`wall`, `window` …) |
| `role` | `block` oder `subblock` – getrennt vom Typ, wird geprüft |
| `name` | Anzeigename, frei änderbar |
| `references` | Benannte Beziehungen: `baseStorey`, `topStorey`, `hostRef` … Der Verweis eines [Objekts](../zeichenwerkzeuge/objekt.md) auf sein Asset steht nicht hier, sondern als `parameters.assetRef`. |
| `layerRef` | Layer des Bauteils, **Pflicht** für jedes Element (beschlossen am 08.10.2026, siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)). Im Prototyp noch nicht vorhanden. |
| AI Access | `free` (Standard) oder `locked`: ob die KI das Element ändern darf, in der Node-Ansicht auch für einzelne Nodes und Parameter (beschlossen am 12. und 13.10.2026, siehe [Sperre für die KI](../software-architektur/ki-aenderungsablauf.md#sperre-für-die-ki)). Feldname wird beim Bauen festgelegt; im Prototyp noch nicht vorhanden. |
| `placement` | Lage mit Angabe des Koordinatensystems (`project` oder `host`) |
| `parameters` | Typ-spezifische Parameter (Höhe, Dicke, Öffnung …) |

Beispiele: [Wand](../zeichenwerkzeuge/wand.md) (Block, `coordinateFrame: project`) und [Fenster](../zeichenwerkzeuge/fenster-tuer.md) (Subblock, `coordinateFrame: host`).

Quellen: ADR [0043](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0043-3d-object-records-use-a-common-envelope.md)–[0059](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0059-object-type-schemas-live-in-application-code-for-mvp.md)
