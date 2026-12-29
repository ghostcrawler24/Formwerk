# Dach

**Rolle:** Block · **Priorität:** 2 · **Stand:** Beschlossen am 13. und 14.10.2026 für das MVP, nicht gebaut

Das Dach gehört ins MVP. Bisher war es zurückgestellt und sollte durch eine Decke oder ein importiertes Objekt ersetzt werden (ADR [0101](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0101-mvp-defers-dedicated-roof-object-type.md)). Der ADR wird angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).

<!-- read_help geplant: Dach, Dachfläche, Satteldach, Walmdach -->

## Einzeldachfläche (Grundbaustein)

Wie in ArchiCAD ist die **Einzeldachfläche** der Grundbaustein: eine geneigte Platte.

- **Umriss:** wie bei der [Decke](decke.md) (beschlossen am 23.11.2026): Polygon mit Bögen (Bulge) in der Draufsicht, gespeichert im selben Format wie der Umriss der Decke ([ADR 0013](../../docs/adr/0013-decke-als-umriss-mit-bulges.md)), mit denselben Befehlen der Pet Palette.
- **Bezugslinie (Traufe):** Start- und Endpunkt. Um diese Linie ist die Fläche geneigt.
- **Höhe der Bezugslinie:** Bezugsgeschoss + Versatz.
- **Neigung** in **Grad**.
- **Dicke oder Aufbau** wie bei der [Decke](decke.md), mit [Baustoff](cad-attribute.md#baustoff) bei direkter Dicke. Bezugsseite wie bei der Decke: oben, unten, Mitte, Schicht, frei.
- **Kanten:** ein Kantenwinkel je Kante des Umrisses (`edgeAngle`) wie bei der Decke. Standard: Der **Ortgang** ist senkrecht, der Winkel der **Traufe** ist in Grad einstellbar.
- **Sattel- und Walmdach** bestehen aus mehreren Einzelflächen. Wo sie aufeinandertreffen, werden First, Grat und Kehle berechnet.

## Verknüpfte Dachflächen

**Stand:** Beschlossen am 14.10.2026

Dachflächen lassen sich verschneiden und **verknüpfen** (siehe [Verknüpfung](zeichenwerkzeuge-README.md#verknüpfung)). Verknüpfte Flächen hängen voneinander ab und passen sich gegenseitig an.

- **Standard: Die Traufen bleiben fest.** Ändert man bei einem Satteldach die Neigung einer Seite, ändert sich die Firsthöhe, und die Neigung der anderen Seite passt sich so an, dass sie den neuen First trifft.
- **Pro Verknüpfung umstellbar**, was fest bleibt: Traufen, First oder eine Neigung.

## Mehrflächendach (experimentell)

**Stand:** Beschlossen am 13.10.2026, **experimentell im MVP**

- Man zeichnet den Umriss und stellt **jede Seite einzeln** ein. Formwerk berechnet First, Grate und Kehlen.
- Ändert sich der Grundriss, z. B. weil eine Hausseite länger wird, passt sich das Dach an. **Wie** es sich anpasst, legt man fest: über die Winkel der Dachseiten, über Firstpunkte usw.
- So lassen sich später Häuser und Gebäude **automatisch parametrisch erzeugen**.

## Weitere Regeln

- **Flachdach:** eine [Decke](decke.md) mit der Funktion Flachdach, kein eigenes Dach.
- **Ausschnitte** in Dachflächen funktionieren wie die [Aussparungen der Decke](decke.md#aussparungen-deckenausschnitt).
- **Wände an das Dach anpassen:** mit dem Verschneidungswerkzeug wie in ArchiCAD (siehe [Wand](wand.md)); seit 21.10.2026 der Schnellbefehl der allgemeinen [Verschneidung](verschneidung.md). Er kommt **nur mit M20**; M12 baut nur das Dach.
- **Durchbrüche** beliebiger Form schneidet das Werkzeug [Durchbruch](oeffnung.md) (seit 21.10.2026, bis 23.11.2026 „Öffnung“; M20). Dachfenster bleiben später.
- **Nicht im MVP:** Entwässerung (Rinne, Fallrohr), Dachfenster (siehe [Zurückgestellte Werkzeuge](zurueckgestellt.md)), Details am Dachüberstand.
- **Nodes:** alle Parameter unter [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#dach).

## Assistent

**Stand:** Beschlossen am 15.10.2026

Ein Assistent **„Satteldach / Walmdach / Pultdach aus Umriss“** erzeugt die Einzelflächen und verknüpft sie. Sie bleiben danach einzeln bearbeitbar.

## Offen

- **Beim Bauen festzulegen:** `type` und Feldnamen.
