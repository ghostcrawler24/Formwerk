# Node-Flow (Node Workflow)

## Grundidee

Die **Grasshopper-Ebene** von Formwerk: Statt von Hand zu zeichnen, baut man eine **Kette aus Operations-Nodes**. Der Ausgang eines Nodes ist der Eingang des nächsten. Der Graph ist **immer sichtbar und editierbar** und auch ohne KI baubar.

- **KI-gestützt:** „Schneide diese Fläche in 12 Lamellen mit 3 cm Stärke“ – die KI baut den Graphen als Beispiel, der Nutzer passt ihn an.
- **Manuell:** Den Graphen selbst bauen, genau wie in Grasshopper.

> Nicht zu verwechseln mit dem **Flow Mode** der [UI](../ui/README.md#flow-mode): Das ist ein vereinfachtes Chat-Dashboard, kein Node-Editor.

## Zwei Arten – eine Engine

| Art | `kind` | Wofür |
| --- | --- | --- |
| **3D Geometry Workflow** | `3d_geometry` | Freie Formfindung: Kurve → Loft → Contour → Extrude, Fassadenraster, Lamellen |
| **Technical Workflow** | `technical` | Wiederholbare Produktionsaufgaben: viele Bauteile ändern, automatisch bemaßen und beschriften, Plandarstellung, PDF-Import und -Export |

Beide Arten nutzen dieselbe Leinwand und dasselbe Textformat und unterscheiden sich nur in den verfügbaren Nodes. Bemaßen ist einfach ein anderer Node-Typ als Loft.

## Nodes

- **Zwei Node-Typen:**
  - **Mechanisch:** deterministisch. Gleicher Input ergibt gleichen Output; für Maße, Geometrie, Filter und Export.
  - **KI:** interpretiert eine Anweisung. Prompt, Seed und Ergebnis werden eingefroren, damit der Lauf reproduzierbar ist.
- **Jeder Node hat** einen Eingang (Auswahl von Bauteilen), Parameter, eine Anweisung und einen Ausgang.
- **Erfolgs-Gate:** Jeder Node endet mit OK oder Fehler. Bei Fehler stoppt die Kette oder verzweigt in einen Fehlerpfad.
- **Optionale Parameter:** Fehlt ein Wert, wird er übersprungen (Default) oder der Node bricht ab.
- **Ausgabe wird „gebacken“:** Das Ergebnis sind echte BIM-Bauteile mit stabiler ID, keine flüchtige Vorschau.

```mermaid
flowchart LR
    sel["Auswahl<br/>z. B. eine Fläche"] --> n1["Node: Kurve"]
    n1 -->|OK| n2["Node: Loft"]
    n2 -->|OK| n3["Node: Contour<br/>12 Lamellen"]
    n3 -->|OK| n4["Node: Extrude<br/>3 cm"]
    n4 -->|OK| bake["Backen:<br/>echte Bauteile<br/>mit stabiler ID"]
    n2 -->|Fehler| err["Abbruch oder<br/>Fehlerpfad"]
    bake --> prov["Eintrag im<br/>Provenance Log"]
```

## Speichern und erneut ausführen

- **Speichern:** Ein Graph liegt in `workflows/<workflow-id>/workflow.json` (siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)). Ein **Lauf** wird nur im Provenance Log festgehalten.
- **Ergebnisse** sind normale, editierbare Bauteile mit einem Herkunftsverweis auf den Workflow (*Workflow Output Link*).
- **Kein automatisches Neuberechnen:** Wer den Graphen ändert, muss ihn bewusst neu ausführen.
- **Neu ausführen:** Frühere Ergebnisse werden aktualisiert, wenn die Verknüpfung noch eindeutig ist; sonst entstehen neue Bauteile.
- **Von Hand geändert:**
  - Wer die *Geometrie* eines Ergebnisses ändert (auch durch Skalieren), macht es zu einem **Diverged Workflow Output**. Es wird nie automatisch überschrieben; der Nutzer entscheidet.
  - **Verschieben und Drehen** brechen die Verknüpfung nicht.
- **Technical Workflows** aktualisieren nur klar generierte Dinge (Bemaßungen, Beschriftungen). Von Hand bearbeitete Annotationen sind geschützt.

## Stand und Widersprüche

- **Nichts davon ist implementiert.**
- ⚠ **Neuberechnung:** In der Ursprungsidee rechnet sich die Kette bei Parameteränderung automatisch neu; ADR 0035 sagt für das MVP: nicht automatisch.
- ⚠ **Erweiterung:** In der Ursprungsidee sind Custom Nodes der Erweiterungsmechanismus *statt* Plugins; die [Zielarchitektur](../software-architektur/README.md) hat einen eigenen Plugin Manager.

Quellen: [`dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md) (ausführlichste Beschreibung) · ADR [0012](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0012-mvp-workflow-results-are-normal-entities-with-provenance.md), [0032](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0032-node-workflow-definitions-use-one-graph-schema-with-kind.md)–[0041](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0041-technical-workflow-annotation-outputs-are-editable-annotation-objects.md), [0120](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0120-generated-and-manual-annotations-share-one-schema.md), [0121](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0121-technical-workflow-reruns-protect-manually-edited-annotations.md)
