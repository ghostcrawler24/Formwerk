# Verschneidung (Solid Element Operations)

**Rolle:** Beziehung zwischen 3D Objects, kein eigenes Bauteil · **Stand:** Beschlossen am 21.10.2026 (B5, [Archicad-Kernfunktionen](../archicad-funktionen.md)), Speichern nur als Nodes beschlossen am 23.11.2026 ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)), nicht gebaut. Element-Verweis und Schnittmenge kommen mit M11, das Werkzeug mit allen Operationen und *Wand an Dach anpassen* mit M20. Ersetzt das bisher geplante „Verschneidungswerkzeug“ nur für Wand und Dach; M12 baut nur das Dach.

Wie die *Solid Element Operations* in Archicad verändert eine Verschneidung den Körper eines **Ziel**-Elements mit dem Körper eines **Operator**-Elements. Sie bleibt **verknüpft**: Ändert man Ziel oder Operator, wird neu gerechnet.

| Operation | Ergebnis am Ziel |
| --- | --- |
| **Subtraktion** | Ziel minus Operator |
| **Subtraktion mit Extrusion nach oben** | Ziel minus alles **über** dem Operator, z. B. Giebelwand unter einer Dachfläche |
| **Subtraktion mit Extrusion nach unten** | Ziel minus alles **unter** dem Operator |
| **Schnittmenge** | nur der Teil des Ziels im Operator |
| **Vereinigung** | Ziel plus Operator (der Operator bleibt ein eigenes Element) |

- **Für alle 3D-Bauteile** als Ziel und Operator: Wand, Decke, Dach, Treppe, Freiform, Objekt, Zone. Ein Element kann mehrere Operatoren haben; die Reihenfolge ist die der Nodes im Graphen des Ziels.
- **Wand an Dach anpassen** (nur M20) ist ein Schnellbefehl: Er legt für die gewählten Wände eine *Subtraktion mit Extrusion nach oben* mit der gewählten Dachfläche als Operator an.
- **Ablauf in der UI** wie in Archicad: Ziele wählen, Operatoren wählen, Operation wählen, *Ausführen*. Ein Undo-Schritt; jedes Ziel ist ein eigener Change Entry.
- **Operator ausblenden:** Ein Operator, der nur zum Schneiden dient (z. B. eine Freiform als Schnittkörper), liegt auf einem eigenen Layer und wird über den Layer ausgeblendet. Ausgeblendete Operatoren schneiden weiter.
- **Unabhängig von der Verschneidungsgruppe der Layer:** Die Gruppe steuert nur die automatische Verschneidung an Anschlüssen (siehe [Layer](cad-attribute.md#layer)); eine ausdrücklich angelegte Verschneidung gilt immer.

## Bedienung

### Wände und Decken verschneiden
<!-- Stichwörter: Anschluss, Ecke, Verschneidung, Priorität -->
Wände und Decken verschneiden sich von selbst, wenn sie sich berühren und ihre Layer dieselbe *Verschneidungsgruppe* über 0 haben (Panel *Ebenen* oder Menü *Attribute*). Welche Schicht durchläuft, entscheidet die Priorität ihres Baustoffs. Gruppe 0 verschneidet nie. Ein eigenes Werkzeug zum Verschneiden beliebiger Körper gibt es noch nicht.

<!-- read_help geplant: Solid Element Operation, Schnittmenge -->

## Speichern

- Gespeichert wird die Verschneidung **beim Ziel, nur als Nodes** in seinem Graphen (beschlossen am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)): ein Node *Boolean* mit der Operation und ein Node *Element-Verweis* auf den Operator (siehe [Im Node-Flow](#im-node-flow)). Eine Liste in `references` gibt es nicht. Der Operator bleibt unverändert. So ändert eine neue Verschneidung nur die Datei des Ziels, und ein Merge bleibt pro Bauteil und, weil `nodes` ein Objekt je Node-ID ist, pro Node (siehe [Leitplanken](../archicad-funktionen.md#git)).
- Der **Körper** des Ergebnisses wird berechnet, nie gespeichert (Cache-Key: eigene Eingaben plus die der Operatoren). Das Feld des Element-Verweises endet auf `Ref`, damit es beim Wechsel einer ID mit umgeschrieben wird.
- **Löschen des Operators** entfernt seine Nodes bei allen Zielen in derselben Änderung; das Ziel bekommt seinen vollen Körper zurück. Löschen des Ziels lässt den Operator stehen.
- **Prüfungen:** Der Operator muss ein 3D Object sein; **Zyklen** (A schneidet B, B schneidet A, auch über mehrere Schritte) sind ein Validation Error. Liefert die Operation keinen Körper mehr (Ziel ganz weggeschnitten), ist das eine Warnung am Ziel.

## Im Node-Flow

Eine Verschneidung ist im Graphen des Ziels ein Node **Boolean** nach dem Haupt-Node; das ist ihre einzige Speicherform. Sein zweiter Eingang ist ein Node *Element-Verweis* auf das Ergebnis des Operators (dessen ganzer Graph, inklusive seiner eigenen Verschneidungen). Die Extrusion nach oben oder unten ist ein Node *Extrude* vor dem Boolean. Man kann die Verschneidung deshalb in der [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils) sehen und ändern, und sie rechnet live neu wie jeder Node. Für die Geometry Engine sind das die allgemeinen Operationen `Extrude` und `Difference`/`Union` ([ADR 0006](../../docs/adr/0006-geometry-engine-mit-allgemeinen-operationen.md)); die Schnittmenge kommt mit M11 als weitere allgemeine Operation dazu.

## Offen

- Feldnamen; ob die Schnittflächen den Baustoff des Ziels oder des Operators zeigen (Vorschlag: des Ziels, wie Archicad).
