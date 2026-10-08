# Node-Flow (Nodes)

## Grundidee

Der Begriff **Node** gilt in Formwerk **nur für Geometrie und Parametrik**. Jedes Zeichenwerkzeug, ob 2D oder 3D, beschreibt sein Bauteil über Parameter und lässt sich deshalb als **Graph aus Nodes** darstellen. Nodes sind die Möglichkeit, ein Element tiefer zu bearbeiten und zu parametrisieren, als es die Werkzeug-Einstellungen erlauben.

Es gibt zwei Zugänge, die dieselbe Leinwand und dasselbe Textformat nutzen:

| Zugang | Ausgangspunkt | Wofür |
| --- | --- | --- |
| **Node-Ansicht eines Bauteils** (*Node View*) | ein vorhandenes Bauteil, z. B. eine Wand | Den Graphen hinter einem Werkzeug sehen und gezielt ergänzen |
| **Freier Node Workflow** | leere Leinwand oder eine Auswahl | Freie Formfindung wie in Grasshopper: Kurve → Loft → Contour → Extrude, Fassadenraster, Lamellen |

> **Keine Nodes:** Organisation, Dokumentation und Berechnungen (Bemaßen, Beschriften, Plandarstellung, Mengen, Export) sind [Routinen](../routinen/README.md), keine Nodes.
>
> Nicht zu verwechseln mit dem **Flow Mode** der [UI](../ui/README.md#flow-mode): Das ist ein vereinfachtes Chat-Dashboard, kein Node-Editor.

## Node-Ansicht eines Bauteils

- **Werkzeug für den Normalgebrauch:** Die Werkzeug-Einstellungen bleiben übersichtlich und decken die üblichen Fälle ab.
- **Node-Ansicht für die Tiefe:** Wer mehr will, wechselt bei einem bestimmten Bauteil in die Node-Ansicht. Dort sieht man, welche Nodes wie zusammenhängen, und kann sie ergänzen und bearbeiten.
- **Beispiel Wand:** Eine mehrschichtige Wand stellt man ganz normal im Wand-Werkzeug über einen Aufbau ein. Soll eine einzelne Schicht, etwa die Fassade, geometrisch und optisch ganz anders aussehen, wäre das in den Werkzeug-Einstellungen sehr aufwendig. In der Node-Ansicht dieser Wand hängt man stattdessen an die Fassadenschicht eigene Nodes an.

```mermaid
flowchart LR
    subgraph tool["Aus dem Wand-Werkzeug"]
        axis["Achse"] --> body["Node: Wandkörper"]
        height["Höhe"] --> body
        asm["Aufbau"] --> layers["Node: Schichten"]
        layers --> l1["Schicht: Tragwerk"]
        layers --> l2["Schicht: Dämmung"]
        layers --> l3["Schicht: Fassade"]
    end
    subgraph custom["In der Node-Ansicht ergänzt"]
        l3 --> c1["Node: Lamellen<br/>12 Stück"]
        c1 --> c2["Node: Material<br/>Holz"]
    end
    l1 --> body
    l2 --> body
    c2 --> body
    body --> wall["Wand wall-001"]
```

## Freier Node Workflow

Statt von Hand zu zeichnen, baut man eine **Kette aus Operations-Nodes**. Der Ausgang eines Nodes ist der Eingang des nächsten. Der Graph ist **immer sichtbar und editierbar** und auch ohne KI baubar.

- **KI-gestützt:** „Schneide diese Fläche in 12 Lamellen mit 3 cm Stärke“ – die KI baut den Graphen als Beispiel, der Nutzer passt ihn an.
- **Manuell:** Den Graphen selbst bauen, genau wie in Grasshopper.

### Nodes

- **Zwei Node-Typen:**
  - **Mechanisch:** deterministisch. Gleicher Input ergibt gleichen Output; für Maße, Geometrie und Filter.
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

### Speichern und erneut ausführen

- **Speichern:** Ein Graph liegt in `workflows/<workflow-id>/workflow.json` (siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)). Ein **Lauf** wird nur im Provenance Log festgehalten.
- **Ergebnisse** sind normale, editierbare Bauteile mit einem Herkunftsverweis auf den Workflow (*Workflow Output Link*).
- **Kein automatisches Neuberechnen:** Wer den Graphen ändert, muss ihn bewusst neu ausführen.
- **Neu ausführen:** Frühere Ergebnisse werden aktualisiert, wenn die Verknüpfung noch eindeutig ist; sonst entstehen neue Bauteile.
- **Von Hand geändert:**
  - Wer die *Geometrie* eines Ergebnisses ändert (auch durch Skalieren), macht es zu einem **Diverged Workflow Output**. Es wird nie automatisch überschrieben; der Nutzer entscheidet.
  - **Verschieben und Drehen** brechen die Verknüpfung nicht.

## Stand und Widersprüche

- **Nichts davon ist implementiert.**
- **Node-Ansicht ist neu** (Verbesserungen vom Oktober 2026) und steht in keiner Quelle. Offen ist:
  - **Speicherort** der ergänzten Nodes: im `object.json` des Bauteils oder als eigene Datei im Bauteil-Ordner.
  - **Schichten ohne ID:** Eine Wandschicht ist eine *Object Component* ohne eigene ID. Nodes an eine Schicht zu hängen, braucht eine stabile Adresse für die Schicht; das berührt die *Promotion*, die erst nach dem MVP kommt (siehe [Domänensprache](../domaenensprache.md#projekt-und-speicherung)).
  - **Werkzeug-Änderung danach:** Was mit ergänzten Nodes passiert, wenn man im Werkzeug z. B. den Aufbau tauscht und die Fassadenschicht wegfällt.
  - **Wiederverwendung:** Ob eine Ergänzung nur für dieses eine Bauteil gilt oder als Vorlage auf andere Wände übertragbar ist.
- ⚠ **Neuberechnung:** In der Ursprungsidee rechnet sich die Kette bei Parameteränderung automatisch neu; ADR 0035 sagt für das MVP: nicht automatisch. Die Node-Ansicht eines Bauteils muss sich aber mit den Werkzeug-Parametern mitbewegen, sonst passt die Wand nicht mehr zu ihren Einstellungen.
- ⚠ **Eine Engine für zwei Arten:** ADR 0032 legt *ein* Graph-Schema mit `kind` fest (`3d_geometry` und `technical`). Seit der Technical Workflow eine [Routine](../routinen/README.md) ist und keine Nodes mehr hat, ist offen, ob beide das Schema teilen.
- ⚠ **Erweiterung:** In der Ursprungsidee sind Custom Nodes der Erweiterungsmechanismus *statt* Plugins; die [Zielarchitektur](../software-architektur/README.md) hat einen eigenen Plugin Manager.

Quellen: [`dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md) (ausführlichste Beschreibung) · ADR [0012](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0012-mvp-workflow-results-are-normal-entities-with-provenance.md), [0032](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0032-node-workflow-definitions-use-one-graph-schema-with-kind.md)–[0041](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0041-technical-workflow-annotation-outputs-are-editable-annotation-objects.md)
