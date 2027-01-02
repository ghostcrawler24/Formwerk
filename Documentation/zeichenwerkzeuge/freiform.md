# Freiform (`freeform`)

**Rolle:** Block oder, mit *In Block aufnehmen*, Subblock in einem Bauteil (3D) bzw. Annotation einer View (2D) · **Priorität:** 2 · **Stand:** Beschlossen am 12.10.2026 für das MVP, präzisiert am 23.11.2026 ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)), als Bauteilart ohne Werkzeug gebaut mit M5.3 ([#552](https://github.com/ghostcrawler24/Formwerk/issues/552)); Haupt-Node, Nodes und Werkzeug kommen mit M11 (3D und 2D; die 2D-Freiform liegt in ihrer View, die es seit M24 gibt)

Eine **Freiform** (*Freeform*) ist ein Element, das zu **keinem Zeichenwerkzeug** gehört. Es entsteht auf diesen Wegen:

| Weg | Beispiel |
| --- | --- |
| **Gezeichnet** | Ein Grundkörper wie eine Box oder ein Zylinder |
| **Aus der Bibliothek** | Eine Freiform-Vorlage, z. B. ein parametrischer Pflanzentrog oder eines der mitgelieferten Möbel, als Kopie platziert (siehe [Objekt](objekt.md#bibliothek)) |
| **Importiert und parametrisiert** | Geometrie aus einer Datei, die sich über Nodes beschreiben lässt, aber keinem Werkzeug zuordnen (siehe [Import](../text-basiertes-speichern/text-basiertes-speichern-README.md#import)); ein reines Mesh wird ein [Objekt](objekt.md) |
| **Mit dem Node-Flow von Grund auf parametrisiert** | Eine freie Form aus einem [Haupt-Node](../node-flow/node-flow-README.md#node-arten) und einfachen Nodes |

- **Typ und ID** (beschlossen am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)): `type` `freeform`, IDs `freeform-001`, Anzeigename „Freiform“, gebaut mit [#552](https://github.com/ghostcrawler24/Formwerk/issues/552). Das [Objekt](objekt.md) behält `genericObject` mit dem Präfix `generic-`. Eine Freiform aus der Zeit davor (ein Objekt mit `parameters.kind` `primitive`) stellt Formwerk beim Öffnen des Projekts um, gebaut mit [#553](https://github.com/ghostcrawler24/Formwerk/issues/553): siehe [Alte Freiform beim Öffnen](../text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden).
- **Ersetzt den Grundkörper des Objekts:** Bisher deckte [Objekt](objekt.md) (`genericObject`) mit `kind: primitive` die Grundkörper ab. Das übernimmt jetzt die Freiform. Objekt bleibt für importierte Meshes. ADR [0061](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0061-generic-object-supports-primitives-and-asset-references-in-mvp.md) wird entsprechend angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).
- **Datei bis M11** (Spec [#486](https://github.com/ghostcrawler24/Formwerk/issues/486)): `objects/<freeform-id>/object.json` mit dem Rahmen jedes Bauteils (`name`, `description`, `layerRef`, Umbau-Status, `references.baseStorey`, `placement`) und einem Quader als `parameters.size`: Breite, Tiefe und Höhe in Metern, jede größer als 0. Fehlt `parameters` oder eine lesbare `size`, ist das ein Validation Error. Hüllquader und Volumen kommen aus `size`. M11 ersetzt `parameters` durch Haupt-Node und Nodes. Beispiel: [`fixtures/valid-freeform`](../../fixtures/valid-freeform/objects/freeform-001/object.json).
- **Ohne Werkzeug:** Die Freiform hat keine eigene Parameterliste, keine Werkzeug-Voreinstellung und keine Einstellungen; Grundriss und 3D-Ansicht zeichnen sie noch nicht. Auswählen lässt sie sich über *Suchen & Auswählen*, die Bauteil-Liste und Verweise wie `#freeform-001`; dann gehen *Löschen* und *Auf Geschoss* ([#554](https://github.com/ghostcrawler24/Formwerk/issues/554)).
- **Node-Tree:** Wie jedes Element beginnt eine Freiform mit einem **Haupt-Node**. Weil kein Werkzeug dahintersteht, enthält er nur Position, Geschoss und Drehung (3D) bzw. die View (2D). Eine 3D-Freiform hat dazu einen Standard-[Baustoff](cad-attribute.md#baustoff) für alle ihre Körper; einzelne Körper bekommen über den Node *Material* einen anderen. Alles Weitere sind einfache Nodes. Haupt-Node und Nodes liegen in der Datei der Freiform, das Ergebnis wird berechnet, nie gespeichert (siehe [Freier Node-Workflow](../node-flow/node-flow-README.md#speichern)).
- **3D und 2D** (beschlossen am 12.10.2026): Eine 3D-Freiform ist ein Block in `objects/<freeform-id>/object.json`. Eine 2D-Freiform gehört wie jedes 2D-Element zu **genau einer View** und liegt als Annotation Object mit eigenem `annotationType` in `views/<view-id>/annotations/` (siehe [2D-Annotationen](2d-annotationen.md#annotationen)).
- **Freiform oder Objekt beim Import** (beschlossen am 12.10.2026): Formwerk schlägt es automatisch vor, der Nutzer kann den Vorschlag im Import-Dialog ändern. Geometrie, die sich über Nodes beschreiben lässt, wird eine Freiform; reine Meshes wie Möbel oder Deko werden ein [Objekt](objekt.md).
- **Vorlage in der Bibliothek** (beschlossen am 23.11.2026): Eine ganze Freiform ohne Position lässt sich als **Freiform-Vorlage** in der [Bibliothek](objekt.md#bibliothek) ablegen (mitgeliefert, im Projekt oder persönlich) und von dort als Kopie platzieren. Sie ist keine Node-Vorlage; Node-Vorlagen sind nur Ergänzungen (siehe [Node-Vorlagen](../node-flow/node-flow-README.md#node-vorlagen)). Wann sich Geometrie beschreiben lässt, steht unter [Import](../text-basiertes-speichern/text-basiertes-speichern-README.md#import).
- **Statt Morph und Schale** (beschlossen am 21.10.2026, B8): Archicad hat dafür zwei eigene Werkzeuge; in Formwerk deckt die Freiform beides ab. Dazu kommt **Push/Pull** im 3D wie beim Morph: Man zieht eine Fläche, und Formwerk **ändert den Graphen**, nie ein Mesh. Gibt es einen passenden Parameter (Länge eines *Extrude*, Abstand eines *Offset*), ändert sich dieser; sonst hängt Push/Pull an der getroffenen Fläche einen Node *Extrude* an (siehe [Leitplanken](../archicad-funktionen.md#node-flow)). An Werkzeug-Bauteilen ändert Push/Pull nur Parameter des Haupt-Nodes (Höhe, Kante des Umrisses). Braucht [Arbeiten im 3D](../ui/ui-README.md#auswahl-nach-archicad).
- **Name:** beschlossen am 12.10.2026, vorher Arbeitstitel *Base*. Gewählt, weil *Base* mit *Base Storey Reference* kollidiert hätte.

## KI

Gebaut mit [#554](https://github.com/ghostcrawler24/Formwerk/issues/554); wie die Freiform selbst ohne Werkzeug, also nur zum Finden und Verstehen.

- **Anlegen und Bearbeiten:** kein eigener Befehl; beides kommt mit dem Werkzeug (M11). `deleteObjects` und `moveToStoreys` gelten wie für jede Art, `changeObjectParameters` nur für Beschreibung und Umbau-Status.
- **Erkennen:** Die Übersicht nennt die Freiform als `freeform`, mit Name, Beschreibung, Geschoss und dem Kennwert `size` (Breite, Tiefe und Höhe in Metern). `read_component` liest Beschreibung und Umbau-Status, `select_by_criteria` findet sie mit `type` `freeform`. Die alte ID einer umgestellten Freiform (`generic-001`) führt zur neuen.
- **Verständnis:** `describe_type freeform` und der Agent Guide nennen Felder und Regeln, getrennt vom [Objekt](objekt.md) (`genericObject`).
- **Im Panel:** *Suchen & Auswählen* bietet beim Kriterium *Typ* auch „Freiform“ an.

<!-- read_help geplant: Freiform -->

## Offen

- **Felder** der Datei ab M11 (Haupt-Node und Nodes) sind nicht festgelegt.
