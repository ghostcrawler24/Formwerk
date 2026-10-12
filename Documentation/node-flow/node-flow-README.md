# Node-Flow (Nodes)

## Grundidee

Der Begriff **Node** gilt in Formwerk **nur für Geometrie und Parametrik**. Jedes Zeichenwerkzeug, ob 2D oder 3D, beschreibt sein Bauteil über Parameter und lässt sich deshalb als **Graph aus Nodes** darstellen. Nodes sind die Möglichkeit, ein Element tiefer zu bearbeiten und zu parametrisieren, als es die Werkzeug-Einstellungen erlauben.

Es gibt zwei Zugänge, die dieselbe Leinwand und dasselbe Textformat nutzen:

| Zugang | Ausgangspunkt | Wofür |
| --- | --- | --- |
| **Node-Ansicht eines Bauteils** (*Node View*) | ein vorhandenes Bauteil, z. B. eine Wand | Den Graphen hinter einem Werkzeug sehen und gezielt ergänzen |
| **Freier Node Workflow** | leere Leinwand oder eine Auswahl | Freie Formfindung wie in Grasshopper: Kurve → Loft → Contour → Extrude, Fassadenraster, Lamellen |

Welche Nodes zu welchem Werkzeug gehören und was die einfachen Nodes tun: [Nodes der Werkzeuge](werkzeug-nodes.md).

> **Keine Nodes:** Organisation, Dokumentation und Berechnungen (Bemaßen, Beschriften, Plandarstellung, Mengen, Export) sind [Routinen](../routinen/routinen-README.md), keine Nodes.
>
> Nicht zu verwechseln mit dem **Flow Mode** der [UI](../ui/ui-README.md#flow-mode): Das ist ein vereinfachtes Chat-Dashboard, kein Node-Editor.

## Aufbau eines Node-Trees

**Stand:** Beschlossen am 12.10.2026 für das MVP, nicht gebaut

### Zwei Wege, wie ein Node-Tree entsteht

1. **Neu aufbauen:** Man startet entweder mit einem **Werkzeug als Grundbaustein** (Wand, Decke …) und bekommt dessen **Haupt-Node**, oder mit einer **freien Form**, die man über Parameter zusammenstellt. Eine freie Form hat nur einen **Grund-Node**: in 3D mit Position und Geschoss, in 2D mit der View.
2. **Bestehendes Bauteil erweitern:** Ein gezeichnetes Bauteil wird in der Node-Ansicht geöffnet und mit eigenen Nodes ergänzt, z. B. die Fassadenschicht einer mehrschichtigen Wand als organische Holzlattung.

### Node-Arten

| Node-Art | Aufgabe |
| --- | --- |
| **Haupt-Node** | Enthält die Grundeigenschaften eines Werkzeugs, also genau das, was die Werkzeug-Einstellungen zeigen. Jeder Flow, der mit einem Werkzeug entsteht, hat genau einen Haupt-Node, der durch weitere Nodes immer weiter definiert wird. |
| **Grund-Node** | Ausgangspunkt einer freien Form: Position und Geschoss (3D) oder View (2D). Sonst nichts. |
| **Einfache Node** | Werkzeugunabhängig. Definiert Formen, Zeichnungen und Strukturen parametrisch und wird von Werkzeugen und freien Formen gleich genutzt (Extrude, Raster, Boolean …). |
| **Werkzeugspezifische Node** | Gibt es nur für ein Werkzeug, z. B. *Schichten* bei der Wand oder *Verglasung* beim Fenster. |

### Regeln

- **Haupt-Node zuerst:** Alle weiteren Nodes spezifizieren den Haupt-Node oder ergänzen ihn mit eigenen Lösungen.
- **Verbindungen zwischen Bauteilen** laufen über die Haupt-Nodes. Bilden zwei Wände eine saubere Ecke, werden ihre Haupt-Nodes verbunden.
- **Gespeichert wird die Zusammensetzung**, nicht das Ergebnis: Die Teile, die ein Raster-Node erzeugt, werden berechnet und nicht gespeichert (siehe [Nodes der Werkzeuge](werkzeug-nodes.md#gespeichert-wird-die-zusammensetzung)).
- **2D und 3D sind getrennte Flows**, weil sie ganz andere Dinge darstellen. 3D-Flows haben immer Standard-Nodes wie Geschoss und Position. 2D-Flows hängen an genau einer View (siehe [2D-Annotationen](../zeichenwerkzeuge/2d-annotationen.md)).

```mermaid
flowchart LR
    subgraph w1["Wand wall-001"]
        h1["Haupt-Node Wand<br/>Achse, Höhe, Aufbau,<br/>Bezugsseite, Geschoss"]
        h1 --> s1["Schichten*"]
        s1 --> r1["Raster/Array<br/>Lattung"]
        r1 --> m1["Material<br/>Holz"]
    end
    subgraph w2["Wand wall-002"]
        h2["Haupt-Node Wand"]
    end
    h1 <-->|"Anschluss/Ecke*"| h2
    subgraph frei["Freie Form"]
        g["Grund-Node<br/>Position, Geschoss"] --> k["Linie/Kurve"] --> l["Loft"]
    end
```

\* werkzeugspezifische Node

### Neuberechnung

**Stand:** Beschlossen am 12.10.2026

| Graph | Neuberechnung | Warum |
| --- | --- | --- |
| **Nodes eines Bauteils** (Node-Ansicht) | **Live:** sofort bei jeder Parameteränderung, wie die Wand selbst | Gespeichert ist nur die Zusammensetzung, das Ergebnis liegt im `.cache/` (siehe [Gespeichert wird die Zusammensetzung](werkzeug-nodes.md#gespeichert-wird-die-zusammensetzung)). Ändert man die Wand, passen sich z. B. die Fassaden-Paneele sofort an. |
| **Freie Node Workflows** | **Manuell:** nur auf Knopfdruck | Sie erzeugen echte, gebackene Bauteile mit eigener ID. Ein automatisches Neuberechnen würde von Hand geänderte Ergebnisse überschreiben (siehe [Speichern und erneut ausführen](#speichern-und-erneut-ausführen)). |

ADR 0035 („nicht automatisch“) gilt damit weiter für freie Node Workflows, aber nicht für die Nodes eines Bauteils.

### Umfang im MVP

- **Werkzeug-Einstellungen haben Vorrang.** Zuerst wird jedes Werkzeug so umgesetzt, wie es bei ArchiCAD parametrisch einstellbar ist. Das ist der Haupt-Node.
- **Die Node-Ansicht (UI) wird parallel entwickelt.** Weitere Nodes und Möglichkeiten, den Graphen zu verändern, kommen nach und nach dazu.
- **Importe** werden, wo möglich, ebenfalls über Nodes parametrisiert (siehe [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md#import)).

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

### Speichern der Nodes eines Bauteils

**Stand:** Beschlossen am 12.10.2026, nicht gebaut

- **Haupt-Node = `parameters`:** Der Haupt-Node ist nur eine Ansicht auf die vorhandenen `parameters` der [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md). Nichts wird doppelt gespeichert, und der Prototyp bleibt gültig.
- **Ergänzte Nodes** liegen **in der Datei des Elements, an dem sie hängen**: an der Wand im `object.json`, an einer Schicht in der Datei dieser Schicht. Eine Schicht bekommt dafür über die *Promotion bei Bedarf* eine eigene ID (siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)). So bleibt es bei „ein Element = eine Datei“.
- **Werkzeug-Änderung danach:** Fällt durch eine Änderung im Werkzeug die Stelle weg, an der Nodes hängen, z. B. weil der Aufbau getauscht wird und die Fassadenschicht verschwindet, **bleiben die Nodes erhalten und werden als „verwaist“ markiert**, wie Bemaßungen. Es gibt eine Warnung; der Nutzer hängt sie an eine andere Schicht oder löscht sie.
- **Vorlagen:** Eine Ergänzung, z. B. eine Holzlattung für die Fassade, lässt sich **als Vorlage speichern** und auf andere Bauteile anwenden. Jedes Bauteil bekommt eine **eigene Kopie**, die sich unabhängig ändern lässt. Verknüpfte Vorlagen, die alle Verwender mitändern, wären Instanzen und kommen später (siehe [Zurückgestellte Werkzeuge](../zeichenwerkzeuge/zurueckgestellt.md)).
  - **Vorschlag:** Vorlagen liegen wie Aufbauten in `cad/` (siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)).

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
- **Kein automatisches Neuberechnen:** Wer den Graphen ändert, muss ihn bewusst neu ausführen. Das gilt nur für freie Node Workflows, die neue Bauteile erzeugen, nicht für die Nodes eines Bauteils (siehe [Neuberechnung](#neuberechnung)).
- **Neu ausführen:** Frühere Ergebnisse werden aktualisiert, wenn die Verknüpfung noch eindeutig ist; sonst entstehen neue Bauteile.
- **Von Hand geändert:**
  - Wer die *Geometrie* eines Ergebnisses ändert (auch durch Skalieren), macht es zu einem **Diverged Workflow Output**. Es wird nie automatisch überschrieben; der Nutzer entscheidet.
  - **Verschieben und Drehen** brechen die Verknüpfung nicht.

## Stand und Widersprüche

- **Nichts davon ist implementiert.**
- **Haupt-Node, Grund-Node, einfache Nodes und Node-Ansicht** sind neu (Oktober 2026) und stehen in keiner Quelle. Wie sie gespeichert werden, steht unter [Speichern der Nodes eines Bauteils](#speichern-der-nodes-eines-bauteils).
- **Eine Engine für zwei Arten:** ADR 0032 legte *ein* Graph-Schema für Node Workflows und Technical Workflows fest. Seit 12.10.2026 haben [Routinen](../routinen/routinen-README.md) ein eigenes Format; der ADR wird angepasst.
- **Erweiterung** (beschlossen am 12.10.2026): **Custom Nodes sind eine Art Plugin**, kein Gegenmodell. Ein Plugin kann neue Nodes, Werkzeuge oder Routinen mitbringen. Beides kommt nach dem MVP (siehe [Software-Architektur](../software-architektur/software-architektur-README.md#umfang-im-mvp)).

Quellen: [`dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md) (ausführlichste Beschreibung) · ADR [0012](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0012-mvp-workflow-results-are-normal-entities-with-provenance.md), [0032](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0032-node-workflow-definitions-use-one-graph-schema-with-kind.md)–[0041](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0041-technical-workflow-annotation-outputs-are-editable-annotation-objects.md)
