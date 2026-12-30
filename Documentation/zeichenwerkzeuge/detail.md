# Gefördertes Detail (`part`)

**Rolle:** Subblock (in Fenster oder Tür) · **Priorität:** 1 · **Stand:** Beschlossen am 29.12.2026 ([ADR 0022](../../docs/adr/0022-verschachtelung-und-promotion.md)), im Kernel gebaut mit M7 ([#643](https://github.com/ghostcrawler24/Formwerk/issues/643)); Infobox, Befehle und KI folgen mit den weiteren Tickets von M7

Ein **gefördertes Detail** ist ein Detail von [Fenster oder Tür](fenster-tuer.md) mit eigener ID und Datei: *Detail fördern* macht z. B. den Rahmen von `window-001` zu `part-001`. Danach kann es selbst Host sein. Es ist kein Zeichenwerkzeug; angelegt wird es nur durch das Fördern.

| Detail (`parameters.part`) | Host | Feld | Anzeigename |
| --- | --- | --- | --- |
| `frame` | Fenster | `frame` | Rahmen |
| `glazing` | Fenster | `glazing` | Verglasung |
| `sill-interior` | Fenster | `sillInterior` | Fensterbank innen |
| `sill-exterior` | Fenster | `sillExterior` | Fensterbank außen |
| `door-frame` | Tür | `doorFrame` | Zarge |
| `leaf` | Tür | `leaf` | Türblatt |

- **Datei:** `objects/<oberster Block>/part-001.json` mit `role` `subblock`, `references.hostRef` und den Werten unter demselben Pfad wie vorher im Fenster. Beispiel: [`fixtures/valid-part`](../../fixtures/valid-part/objects/wall-001/part-001.json).
- **Werte:** Nur die eigenen Werte des Fensters ziehen um. Es gilt der Wert im `part` vor dem im Typ des Fensters vor dem Standardwert; das Fenster sieht vor und nach dem Fördern gleich aus. Einstellungen am Fenster und am Detail ändern dieselben Werte.
- **Vom Host:** Layer, Geschoss, Umbau-Status, Sichtbarkeit und AI-Lock. Eigene Mengen hat das Detail nicht, die zählt das Fenster; sein Hüllquader ist der des Fensters.
- **Fördern** geht nur mit einem Detail, das das Fenster hat (Fensterbank an, kein leeres Fenster), und nur einmal.
- **Nicht ausschalten:** Fensterbank aus, leeres Fenster, ein Typ ohne die Fensterbank und das Löschen des `part` allein sind gesperrt; die Meldung verweist auf *Detail zurücknehmen*.
- **Zurücknehmen** geht nur ohne eigene Subblocks. Wurde nichts geändert, ist die Datei des Fensters danach Zeichen für Zeichen wie vorher; die ID bleibt stillgelegt.
- **Validation Errors:** zwei `part` desselben Details (`duplicatePart`), das Feld noch im Fenster (`detailInHost`), ein unbekanntes Detail, ein Host der falschen Art, ein Host ohne das Detail und Felder, die der Host bestimmt.

## KI

- **Anlegen und Bearbeiten:** `changeObjectParameters` ändert die Werte des Details; eigene Befehle für Fördern und Zurücknehmen kommen mit M7.
- **Erkennen:** Die Übersicht nennt das Detail als `part` mit seinem Host und den Kennwerten `part` und wenigen Maßen; `select_by_criteria` findet es mit `type` `part` oder `host`.
- **Verständnis:** `describe_type part` und der Agent Guide nennen Felder und Regeln.
- **Im Panel:** *Suchen & Auswählen* bietet beim Kriterium *Typ* auch „Detail“ an.

<!-- read_help geplant: Detail fördern, Detail zurücknehmen -->
