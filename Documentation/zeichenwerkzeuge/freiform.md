# Freiform (`freeform`)

**Rolle:** Block (3D) bzw. Annotation einer View (2D) · **Priorität:** 2 · **Stand:** Beschlossen am 12.10.2026 für das MVP, nicht gebaut

Eine **Freiform** (*Freeform*) ist ein Element, das zu **keinem Zeichenwerkzeug** gehört. Es entsteht auf drei Wegen:

| Weg | Beispiel |
| --- | --- |
| **Importiert** | Eine 3D-Datei, die sich keinem Werkzeug zuordnen lässt (siehe [Import](../text-basiertes-speichern/text-basiertes-speichern-README.md#import)) |
| **Gezeichnet** | Ein Grundkörper wie eine Box oder ein Zylinder |
| **Mit dem Node-Flow von Grund auf parametrisiert** | Eine freie Form aus einem [Haupt-Node](../node-flow/node-flow-README.md#node-arten) und einfachen Nodes |

- **Ersetzt den Grundkörper des Objekts:** Bisher deckte [Objekt](objekt.md) (`genericObject`) mit `kind: primitive` die Grundkörper ab. Das übernimmt jetzt die Freiform. Objekt bleibt für Bibliotheksobjekte wie Möbel und Beschläge. ADR [0061](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0061-generic-object-supports-primitives-and-asset-references-in-mvp.md) wird entsprechend angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).
- **Node-Tree:** Wie jedes Element beginnt eine Freiform mit einem **Haupt-Node**. Weil kein Werkzeug dahintersteht, enthält er nur Position, Geschoss und Drehung (3D) bzw. die View (2D). Eine 3D-Freiform hat dazu einen Standard-[Baustoff](cad-attribute.md#baustoff) für alle ihre Körper; einzelne Körper bekommen über den Node *Material* einen anderen. Alles Weitere sind einfache Nodes. Haupt-Node und Nodes liegen in der Datei der Freiform, das Ergebnis wird nur berechnet (siehe [Freier Node-Workflow](../node-flow/node-flow-README.md#speichern)).
- **3D und 2D** (beschlossen am 12.10.2026): Eine 3D-Freiform ist ein Block in `objects/<freeform-id>/object.json`. Eine 2D-Freiform gehört wie jedes 2D-Element zu **genau einer View** und liegt als Annotation Object mit eigenem `annotationType` in `views/<view-id>/annotations/` (siehe [2D-Annotationen](2d-annotationen.md#annotationen)).
- **Freiform oder Objekt beim Import** (beschlossen am 12.10.2026): Formwerk schlägt es automatisch vor, der Nutzer kann den Vorschlag im Import-Dialog ändern. Geometrie, die sich über Nodes beschreiben lässt, wird eine Freiform; reine Meshes wie Möbel oder Deko werden ein [Objekt](objekt.md). Wann sich Geometrie beschreiben lässt, steht unter [Import](../text-basiertes-speichern/text-basiertes-speichern-README.md#import).
- **Statt Morph und Schale** (beschlossen am 21.10.2026, B8): Archicad hat dafür zwei eigene Werkzeuge; in Formwerk deckt die Freiform beides ab. Dazu kommt **Push/Pull** im 3D wie beim Morph: Man zieht eine Fläche, und Formwerk **ändert den Graphen**, nie ein Mesh. Gibt es einen passenden Parameter (Länge eines *Extrude*, Abstand eines *Offset*), ändert sich dieser; sonst hängt Push/Pull an der getroffenen Fläche einen Node *Extrude* an (siehe [Leitplanken](../archicad-funktionen.md#node-flow)). An Werkzeug-Bauteilen ändert Push/Pull nur Parameter des Haupt-Nodes (Höhe, Kante des Umrisses). Braucht [Arbeiten im 3D](../ui/ui-README.md#auswahl-nach-archicad).
- **Name:** beschlossen am 12.10.2026, vorher Arbeitstitel *Base*. Gewählt, weil *Base* mit *Base Storey Reference* kollidiert hätte.

## Offen

- **Felder** der Datei sind nicht festgelegt.
