# Grundsätze des Node-Graphen

Der Node-Graph eines Elements beschreibt **nur Geometrie und Parametrik**, liegt in der Datei des Elements in einer Form, die der Merge pro Bauteil ([ADR 0016](0016-merge-pro-bauteil-in-zwei-schritten.md)) Node für Node vergleichen kann, und sein Ergebnis wird **berechnet, nie gespeichert**. Beschlossen vom Nutzer am 23.11.2026 bei der Prüfung von Doku und Plan (Punkte 1 bis 5 und 7); gebaut in M5.3 (Typen-Mechanik, Benennung im Code, Freiform als `freeform`) und M11 (Node-Ansicht, Graph-Format, Element-Verweis, Verschneidung als Nodes).

## Regeln

- **Der Haupt-Node hat nur Geometrie und Parametrik:** die Lage (`placement`), die `parameters`, die geometrischen Verweise (Host, Anschlüsse) und den aufgelösten Typ bzw. Aufbau. **Layer** (`layerRef`), **Umbau-Status** (`renovationStatus`) und **Beschreibung** (`description`) sind Felder des Elements am Rahmen der [Bauteil-Datei](../../Documentation/text-basiertes-speichern/bauteil-datei.md), keine Parameter des Haupt-Node; die Parameterliste zeigt sie zusätzlich. Das gilt für alle Werkzeuge.
- **Graph-Format:** `nodes` ist ein **Objekt je Node-ID**, keine Liste. Eine Kante steht **am Eingang des Ziel-Nodes** (welcher Ausgang welches Nodes in diesen Eingang fließt), nicht in einer eigenen Kantenliste. Die **Positionen** der Nodes auf der Leinwand stehen unter einem eigenen Schlüssel, getrennt von den Nodes. **Node-IDs gelten nur in ihrer Datei**; sie sind keine Project Entities, haben keinen Zähler in `id-counters.json` und fallen nicht unter [ADR 0019](0019-id-system-branch-id-und-main-id.md). Feldnamen legt der Spec von M11 fest.
- **Verschneidung nur als Nodes:** Eine Verschneidung ist im Graphen des Ziels ein Node *Boolean* mit einem Node *Element-Verweis* auf den Operator. Eine zweite Speicherform (eine Liste der Operatoren in `references`) gibt es nicht. Der Operator bleibt unverändert.
- **Element-Verweis:** Das Feld, das die ID des anderen Elements nennt, endet auf `Ref`, damit es als Verweis erkannt und beim Wechsel der ID mit umgeschrieben wird (Regel der Verweise in ADR 0016, Regel 3 in ADR 0019). Der Cache-Key des Elements enthält die Eingaben des verwiesenen Elements.
- **Ergebnis berechnet, nie gespeichert:** Gespeichert wird die Zusammensetzung des Graphen, nie das, was er erzeugt (Körper, Lamellen, Schnittmengen). Es sind keine eigenen Bauteile und haben keine ID.
- **Typen allgemein:** Die Mechanik der Typen mit Überschreibung ([ADR 0015](0015-typen-mit-ueberschreibung.md)) gilt für jede Bauteilart (`component/types.rs` statt `component/opening/types.rs`). Ob eine Bauteilart Typen hat und welche Felder dazugehören, entscheidet ihr Spec.
- **Freiform und Objekt getrennt:** Die Freiform heißt im Feld `type` `freeform`, ihre IDs `freeform-001`; das Objekt behält `genericObject`. Heute ist `genericObject` im Code die Freiform (`ComponentKind::GenericObject`, Präfix `generic-`); ein älteres Projekt wird beim Laden migriert. Parametrische und mitgelieferte Elemente sind Freiformen, importierte Meshes sind Objekte. **Nachtrag M5.3 (29.12.2026):** Die Freiform heißt jetzt auch im Code und in den Dateien `freeform` (`ComponentKind::Freeform`, [#552](https://github.com/ghostcrawler24/Formwerk/issues/552)); beim Öffnen stellt Formwerk ältere Projekte um ([#553](https://github.com/ghostcrawler24/Formwerk/issues/553)).
- **Bibliothek:** Freiform-Vorlagen und Objekte liegen in **einer Bibliothek** mit drei Ablagen: mitgeliefert, im Projekt und persönlich. Eine Freiform-Vorlage ist damit ein Eintrag der Bibliothek, keine Node-Vorlage; Ergänzungs-Vorlagen bleiben Node-Vorlagen.

## Considered Options

- **Haupt-Node mit allen Feldern des Elements** (bisherige Doku: „Haupt-Node = `parameters`“, dazu Layer, Umbau-Status und Beschreibung im Code als Parameter des Haupt-Node): Ein Node beschreibt Geometrie und Parametrik; Layer, Umbau-Status und Beschreibung ändern die Form nicht und gehören zu jedem Element gleich.
- **`nodes` als Liste mit einer eigenen Kantenliste:** ADR 0016 vergleicht Listen als einen Wert. Zwei Branches, die je einen Node anhängen, stünden in Widerspruch; als Objekt je Node-ID mergen sie pro Node. Eine Kante am Eingang des Ziels ändert nur diesen Node.
- **Positionen in den Nodes:** Wer einen Node auf der Leinwand verschiebt, änderte denselben Eintrag wie wer seine Parameter ändert. Getrennt bleibt das Verschieben ein eigener Wert.
- **Node-IDs im ganzen Projekt:** Nodes werden nur innerhalb ihrer Datei angesprochen; Zähler und ID-Wechsel nach ADR 0019 brächten nichts.
- **Verschneidung als Liste in `references` des Ziels** (bisher in der Doku der Verschneidung): Eine zweite Speicherform neben dem Graphen müsste mit ihm übereinstimmen, und als Liste mergte sie als ein Wert.
- **Typen nur für Fenster und Tür:** Decke, Dach, Treppe und spätere Arten bräuchten eine eigene Mechanik.
- **`genericObject` für Freiform und Objekt:** Ein Typ für zwei verschiedene Dinge; das Glossar meidet `genericObject` für die Freiform schon heute.

## Consequences

- M5.3 verallgemeinert die Typen-Mechanik, gleicht die Benennung im Code an, wo Layer, Umbau-Status und Beschreibung „Parameter des Haupt-Node“ heißen, und legt die Freiform als `freeform` an, mit der Migration älterer Projekte beim Laden.
- M11 baut das Graph-Format, den Element-Verweis und die Boolean-Schnittmenge; *Wand an Dach anpassen* als Verschneidung kommt mit M20.
- Die Doku der [Verschneidung](../../Documentation/zeichenwerkzeuge/verschneidung.md), des [Node-Flow](../../Documentation/node-flow/node-flow-README.md) und das Glossar folgen diesen Regeln; [ADR 0015](0015-typen-mit-ueberschreibung.md) hat einen Nachtrag.
- Offen für den Spec von M11: die Feldnamen und wie zwei Branches, die in derselben Datei denselben neuen Node-Schlüssel anlegen, auseinandergehalten werden.
