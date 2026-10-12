# Routinen (Routine)

**Stand:** Später – Routinen kommen erst nach dem MVP (beschlossen am 12.10.2026). Das Konzept ist hier festgehalten, damit das MVP später dazu passt.

## Grundidee

Eine **Routine** ist eine wiederholbare Abfolge von **Schritten** für alles, was nicht Geometrie erzeugt: **Organisation, Dokumentation und Berechnungen**. Routinen haben bewusst **keine Nodes**; Nodes sind der [Geometrie und Parametrik](../node-flow/node-flow-README.md) vorbehalten.

> **Bisheriger Name:** *Technical Workflow* (`kind: technical`). Die Quellen und [`CONTEXT.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/CONTEXT.md) benutzen noch diesen Begriff.

| Bereich | Beispiele |
| --- | --- |
| **Organisation** | Viele Bauteile auf einmal ändern, filtern, umbenennen, Layer zuweisen |
| **Dokumentation** | Automatisch bemaßen und beschriften, Plandarstellung, PDF-Import und -Export |
| **Berechnungen** | Flächen, Mengen, Massen aus dem Modell ermitteln |

## Schritte

- **Zwei Schritt-Typen:**
  - **Mechanisch:** deterministisch. Gleicher Input ergibt gleichen Output; für Maße, Filter, Berechnungen und das Auslösen von Exporten.
  - **KI:** interpretiert eine Anweisung. Prompt, Seed und Ergebnis werden eingefroren, damit der Lauf reproduzierbar ist.
- **Jeder Schritt hat** einen Eingang (Auswahl von Bauteilen), Parameter, eine Anweisung und einen Ausgang.
- **Erfolgs-Gate:** Jeder Schritt endet mit OK oder Fehler. Bei Fehler stoppt die Routine oder verzweigt in einen Fehlerpfad.

## Ergebnisse und erneut ausführen

- **Ergebnisse sind normale Objekte:** Bemaßungen und Beschriftungen sind gewöhnliche [Annotation Objects](../zeichenwerkzeuge/2d-annotationen.md) im selben Format wie von Hand gezeichnete.
- **Neu ausführen** aktualisiert nur klar generierte Dinge. **Von Hand bearbeitete Annotationen sind geschützt** und werden nicht überschrieben.
- **Speichern** (beschlossen am 12.10.2026): Routinen haben ein **eigenes Format**, eine einfache Liste von Schritten in `routines/<routine-id>/routine.json` (siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)). Ein Lauf wird im Provenance Log festgehalten.

## Stand und Widersprüche

- **Nichts davon ist implementiert.**
- **Nach dem MVP** (beschlossen am 12.10.2026): Im MVP gibt es keine Routinen und keinen Routinen-Editor. Bemaßungen und Beschriftungen zeichnet man im MVP von Hand.
- **Export ist keine Routine** (beschlossen am 12.10.2026): Der Export in DWG, DXF, IFC und OBJ ist eine eigene Funktion des Bausteins Import/Export und gehört ins MVP (siehe [Rendering und Export](../software-architektur/rendering-export.md#drei-ebenen-für-den-export)). Eine Routine kann später einen Export als Schritt auslösen, z. B. „alle Grundrisse als DWG exportieren“.
- **Name neu** (Verbesserungen vom Oktober 2026). In [`CONTEXT.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/CONTEXT.md) und den ADRs heißt es *Technical Workflow*.
- **Berechnungen** sind als Bereich neu; die Quellen nennen nur Produktionsaufgaben wie Bemaßen, Beschriften und Export.
- **Geänderter ADR:** ADR [0032](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0032-node-workflow-definitions-use-one-graph-schema-with-kind.md) legte *ein* Graph-Schema für Node Workflows und Technical Workflows fest. Er wird angepasst: Routinen bekommen ein eigenes Format, weil sie keine Nodes haben (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).

Quellen: [`dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md) · ADR [0032](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0032-node-workflow-definitions-use-one-graph-schema-with-kind.md), [0041](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0041-technical-workflow-annotation-outputs-are-editable-annotation-objects.md), [0120](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0120-generated-and-manual-annotations-share-one-schema.md), [0121](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0121-technical-workflow-reruns-protect-manually-edited-annotations.md)
