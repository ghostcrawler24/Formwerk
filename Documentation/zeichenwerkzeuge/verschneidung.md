# Verschneidung (Solid Element Operations)

**Rolle:** Beziehung zwischen 3D Objects, kein eigenes Bauteil · **Stand:** Beschlossen am 21.10.2026 (B5, [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut. Ersetzt das bisher geplante „Verschneidungswerkzeug“ nur für Wand und Dach (M12).

Wie die *Solid Element Operations* in Archicad verändert eine Verschneidung den Körper eines **Ziel**-Elements mit dem Körper eines **Operator**-Elements. Sie bleibt **verknüpft**: Ändert man Ziel oder Operator, wird neu gerechnet.

| Operation | Ergebnis am Ziel |
| --- | --- |
| **Subtraktion** | Ziel minus Operator |
| **Subtraktion mit Extrusion nach oben** | Ziel minus alles **über** dem Operator, z. B. Giebelwand unter einer Dachfläche |
| **Subtraktion mit Extrusion nach unten** | Ziel minus alles **unter** dem Operator |
| **Schnittmenge** | nur der Teil des Ziels im Operator |
| **Vereinigung** | Ziel plus Operator (der Operator bleibt ein eigenes Element) |

- **Für alle 3D-Bauteile** als Ziel und Operator: Wand, Decke, Dach, Treppe, Freiform, Objekt, Zone. Ein Element kann mehrere Operatoren haben; die Reihenfolge ist die der Liste.
- **Wand an Dach anpassen** ist ein Schnellbefehl: Er legt für die gewählten Wände eine *Subtraktion mit Extrusion nach oben* mit der gewählten Dachfläche als Operator an.
- **Ablauf in der UI** wie in Archicad: Ziele wählen, Operatoren wählen, Operation wählen, *Ausführen*. Ein Undo-Schritt; jedes Ziel ist ein eigener Change Entry.
- **Operator ausblenden:** Ein Operator, der nur zum Schneiden dient (z. B. eine Freiform als Schnittkörper), liegt auf einem eigenen Layer und wird über den Layer ausgeblendet. Ausgeblendete Operatoren schneiden weiter.
- **Unabhängig von der Verschneidungsgruppe der Layer:** Die Gruppe steuert nur die automatische Verschneidung an Anschlüssen (siehe [Layer](cad-attribute.md#layer)); eine ausdrücklich angelegte Verschneidung gilt immer.

## Speichern

- Gespeichert wird die Verschneidung **beim Ziel**, als Liste in `references` (Operator-ID und Operation). Der Operator bleibt unverändert. So ändert eine neue Verschneidung nur die Datei des Ziels, und ein Merge bleibt pro Bauteil (siehe [Leitplanken](../archicad-funktionen.md#git)).
- Der **Körper** des Ergebnisses wird nie gespeichert, nur berechnet (Cache-Key: eigene Eingaben plus die der Operatoren).
- **Löschen des Operators** entfernt seinen Eintrag bei allen Zielen in derselben Änderung; das Ziel bekommt seinen vollen Körper zurück. Löschen des Ziels lässt den Operator stehen.
- **Prüfungen:** Der Operator muss ein 3D Object sein; **Zyklen** (A schneidet B, B schneidet A, auch über mehrere Schritte) sind ein Validation Error. Liefert die Operation keinen Körper mehr (Ziel ganz weggeschnitten), ist das eine Warnung am Ziel.

## Im Node-Flow

Eine Verschneidung ist im Graphen des Ziels ein Node **Boolean** nach dem Haupt-Node. Sein zweiter Eingang ist ein Verweis-Node auf das Ergebnis des Operators (dessen ganzer Graph, inklusive seiner eigenen Verschneidungen). Die Extrusion nach oben oder unten ist ein Node *Extrude* vor dem Boolean. Man kann die Verschneidung deshalb in der [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils) sehen und ändern, und sie rechnet live neu wie jeder Node. Für die Geometry Engine sind das die allgemeinen Operationen `Extrude` und `Difference`/`Union` ([ADR 0006](../../docs/adr/0006-geometry-engine-mit-allgemeinen-operationen.md)); die Schnittmenge kommt als weitere allgemeine Operation dazu.

## Offen

- Feldnamen; ob die Schnittflächen den Baustoff des Ziels oder des Operators zeigen (Vorschlag: des Ziels, wie Archicad).
