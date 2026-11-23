# Aufbau einer Bauteil-Datei

Jede Bauteil-Datei unter `objects/` hat denselben äußeren Rahmen. Nur der Inhalt von `parameters` hängt vom Werkzeug ab.

| Feld | Bedeutung |
| --- | --- |
| `id` | Stabile, typ-präfixierte ID: eine **Main-ID** (`wall-001`) oder, solange es das Bauteil nur in einem Branch außer `main` gibt, eine **Branch-ID** (`wall~DV-7f3k`), beschlossen am 23.11.2026 ([ADR 0019](../../docs/adr/0019-id-system-branch-id-und-main-id.md), gebaut in M9.3). Wird nie wiederverwendet (siehe [Wie IDs vergeben werden](#wie-ids-vergeben-werden)) und ändert sich nicht beim Umbenennen. Einzige Änderung: Beim ersten Ankommen in `main` wechselt eine Branch-ID genau einmal auf die Main-ID, mit dem Ordner unter `objects/` und allen Verweisen darauf. Bis M9.3 gilt noch das Umnummerieren beim Merge (gebaut mit M8, [#367](https://github.com/ghostcrawler24/Formwerk/issues/367)): Legen zwei Branches dieselbe ID mit verschiedenem Inhalt an, bekommt das hereinkommende Bauteil eine neue ID, und die alte steht samt Branch in `provenance/merge/` (siehe [Merge und Konflikte](../git-struktur/git-struktur-README.md#merge-und-konflikte)). |
| `branchId` | Nur bei einem Bauteil, das in einem Branch angelegt wurde und in `main` angekommen ist: seine frühere Branch-ID, zur Transparenz und Dokumentation; sie wird nicht mehr verwendet (ADR 0019, M9.3). Andere Branches erkennen das Bauteil daran wieder. |
| `recordSchemaVersion` | Formatversion, damit spätere Formatänderungen migriert werden können |
| `type` | Werkzeug/Objekttyp (`wall`, `window` …) |
| `role` | `block` oder `subblock` – getrennt vom Typ, wird geprüft |
| `name` | Anzeigename, frei änderbar |
| `description` | Beschreibung: freier Text, den Nutzer oder KI schreiben, z. B. „Aussenwand Nord, tragend“ (gebaut in M3.8 mit [#283](https://github.com/ghostcrawler24/Formwerk/issues/283)). Optional, bei jedem 3D Object; der Kernel schreibt sie direkt nach `name` (ohne `name` ans Ende), ein leerer Text wird weggelassen. Ein Wert, der kein Text ist oder mehr als 500 Zeichen hat, ist ein Validation Error (`wall wall-001 description must be a text`, `… must be a text of at most 500 characters`). In der Parameterliste jeder Bauteilart ist sie der Parameter *Beschreibung* (Schlüssel `description`, Gruppe „Allgemein“), einmal für alle Arten; so setzen sie *Einstellungen ändern* und `propose_change` (`changeObjectParameters`) ohne eigenen Befehl. Sie gehört zu einem Bauteil, nicht zum Werkzeug: Werkzeug-Voreinstellungen, Pipette und Spritze nehmen sie nicht mit. |
| `renovationStatus` | Umbau-Status: `existing` (Bestand), `demolish` (Abbruch) oder `new` (Neu); gebaut in M5 mit [#319](https://github.com/ghostcrawler24/Formwerk/issues/319). Optional, bei jedem 3D Object; **fehlt das Feld, gilt Neu**, ein Projekt von vorher bleibt unverändert, und Neu ist der Standard und wird nie geschrieben (Setzen auf Neu entfernt das Feld). Der Kernel schreibt es direkt nach `description`, ohne sie direkt nach `name`. Ein Wert, der keiner der drei ist, ist ein Validation Error (`wall wall-001 renovationStatus must be existing, demolish or new`). Unabhängig vom Layer. In der Parameterliste jeder Bauteilart ist er der Parameter *Umbau-Status* (Schlüssel `renovationStatus`, Gruppe „Allgemein“, vor *Beschreibung*), einmal für alle Arten; so setzen ihn *Einstellungen ändern* und `propose_change` (`changeObjectParameters`) ohne eigenen Befehl. Anders als die Beschreibung ist er auch ein Parameter der Werkzeug-Voreinstellungen (Standard Neu) und ein Kriterium der Abfrage (`renovationStatus`, *Suchen & Auswählen*, Kriterien-Sets). Die Darstellung nach dem Status folgt mit M14. |
| `references` | Benannte Beziehungen: `baseStorey`, `topStorey`, `hostRef` … Der Verweis eines [Objekts](../zeichenwerkzeuge/objekt.md) auf sein Asset steht nicht hier, sondern als `parameters.assetRef`. |
| `layerRef` | ID des Layers aus `cad/layers.json`, **Pflicht** für jedes 3D Object (beschlossen am 08.10.2026, gebaut in M3 mit [#63](https://github.com/ghostcrawler24/Formwerk/issues/63), siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)). Steht oben im Record, neben `references`. Fehlt er oder zeigt er auf keinen Layer, ist das ein Validation Error (`3D Object wall-001 must declare layerRef`, `… layerRef references missing Layer …`). |
| `aiAccess` | AI Access: `"free"` (Standard) oder `"locked"`: ob die KI das Element ändern darf, in der Node-Ansicht auch für einzelne Nodes und Parameter (beschlossen am 12. und 13.10.2026, siehe [Sperre für die KI](../software-architektur/ki-aenderungsablauf.md#sperre-für-die-ki)). Gebaut für ganze Bauteile in M10 mit [#225](https://github.com/ghostcrawler24/Formwerk/issues/225): Fehlt das Feld, gilt `free`; geschrieben wird nur `"aiAccess": "locked"`, direkt nach `layerRef` (Freigeben entfernt das Feld). Ein anderer Wert ist ein Validation Error (`3D Object wall-001 aiAccess must be free or locked`). Das Feld für einzelne Nodes und Parameter kommt mit der Node-Ansicht (M11). |
| `placement` | Lage mit Angabe des Koordinatensystems (`project` oder `host`) |
| `parameters` | Typ-spezifische Parameter (Höhe, Dicke, Bezugsseite, Öffnung …). Verweise auf CAD-Attribute: `parameters.materialRef` (Baustoff bei direkter Dicke), `parameters.assemblyRef` (Aufbau statt Dicke) und die Stiftnummer `parameters.cutContourPen` (Umriss der Schnittfläche, fehlt = Stift 1); jeder muss aufgelöst werden. |

Beispiele: [Wand](../zeichenwerkzeuge/wand.md) (Block, `coordinateFrame: project`) und [Fenster](../zeichenwerkzeuge/fenster-tuer.md) (Subblock, `coordinateFrame: host`).

**Neue Felder seit 21.10.2026** (beschlossen, nicht gebaut; Feldnamen legt der Spec fest, siehe [Archicad-Kernfunktionen](../archicad-funktionen.md)):

| Inhalt | Bedeutung |
| --- | --- |
| Darstellen auf Geschossen | nur Heimatgeschoss (fehlt = Standard), eins darüber, eins darunter, alle relevanten, alle |
| Eigenschaften | Werte eigener Eigenschaften, je Verweis auf die Definition in `cad/`; Werte aus Formeln werden nicht gespeichert (siehe [BIM-Daten](../bim-daten/bim-daten-README.md)) |
| Klassifizierung | pro Klassifizierungssystem ein Eintrag; die IFC-Klasse folgt aus dem Werkzeug und wird nur gespeichert, wenn man sie ändert |
| Nummer | sichtbare Nummer (z. B. `EG.01`, `F-001`), getrennt von der `id`; Muster und Zähler stehen in den Projekt-Einstellungen |
| Oberflächen pro Seite | in `parameters`, je Seitenname (`left`, `right`, `top` …) ein Verweis auf eine Oberfläche und optional Ursprung und Richtung der Textur. Seiten heißen nach ihrer Bedeutung, nie nach einem Mesh. |
| Verschneidungen | im Graphen des Ziels als Nodes: *Boolean* mit einem *Element-Verweis* auf den Operator, keine Liste in `references` (beschlossen am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md), siehe [Verschneidung](../zeichenwerkzeuge/verschneidung.md)) |
| Linientypen | neben jeder Stiftnummer ein Verweis auf einen [Linientyp](../zeichenwerkzeuge/cad-attribute.md#linientypen); fehlt = durchgezogen |

Fehlt ein neues Feld, gilt sein Standard; alte Dateien bleiben so gültig, ohne dass beim Öffnen alle Bauteile neu geschrieben werden.

**Oberfläche für alle Seiten** ist gebaut seit [#196](https://github.com/ghostcrawler24/Formwerk/issues/196): `parameters.surface` mit einer Oberflächen-ID gilt für alle sechs Seiten, eine Zeile (`"surface": "surface-003"`); eine Seite in `sideSurfaces` geht vor, ohne beides gilt der Baustoff. Den Schalter *Seiten einzeln* speichert die Datei nicht: Er ist an, solange `sideSurfaces` eine Seite hat.

**Oberflächen pro Seite der Wand** sind gebaut seit [#187](https://github.com/ghostcrawler24/Formwerk/issues/187): `parameters.sideSurfaces` mit den Schlüsseln `left`, `right`, `start`, `end`, `top`, `bottom` und je einer Oberflächen-ID (siehe [Oberfläche](../zeichenwerkzeuge/cad-attribute.md#oberfläche)). Fehlt ein Schlüssel, zeigt die Seite die Oberfläche ihres Baustoffs; ohne Override fehlt das Objekt. Der Kernel schreibt die Seiten in dieser Reihenfolge, eine Zeile je Seite, sodass ein geänderter Override im Git-Diff genau eine Zeile ändert („Wand wall-001, Oberfläche außen: Holz“):

```json
  "parameters": {
    "height": 2.8,
    "assemblyRef": "assembly-001",
    "sideSurfaces": {
      "left": "surface-005"
    }
  }
```

Der erste Override bringt das Objekt mit (und ein Komma an der Zeile davor), das Entfernen des letzten nimmt es wieder mit. Ursprung und Richtung der Textur (OF4) kommen mit M18.

## Wie IDs vergeben werden

**Stand:** Gebaut seit M2 ([#37](https://github.com/ghostcrawler24/Formwerk/issues/37))

**Branch-ID und Main-ID** (beschlossen am 23.11.2026, [ADR 0019](../../docs/adr/0019-id-system-branch-id-und-main-id.md), gebaut in M9.3): Was auf `main` angelegt wird, bekommt sofort seine **Main-ID** nach den Regeln unten. Was in einem anderen Branch angelegt wird, bekommt eine **Branch-ID** `<präfix>~<Branch-Kürzel>-<Zufall>` (`wall~DV-7f3k`): Das Branch-Kürzel entsteht beim Anlegen des Branch aus seinem Namen (änderbar, im Projekt eindeutig), der Zufall macht die ID ohne Abstimmung eindeutig, auch auf zwei Rechnern im selben Branch. Die Main-ID vergibt erst das **erste Ankommen in `main`** (Merge in `main`, *Auswahl in main übernehmen*), in der Reihenfolge der Erstellungszeit, Hosts vor Subblöcken; dabei wechseln Ordner, `id` und alle Verweise einmal, und die Branch-ID bleibt als `branchId` und in einer Zuordnungstabelle unter `provenance/` stehen. Was nie in `main` ankommt, verbraucht keine Main-Nummer. Kopieren, Duplizieren, Multiplizieren und Import vergeben eine neue ID nach den Regeln des aktuellen Branch; Rückgängig, Revert und Checkout verwenden keine ID wieder. Das gilt für alle Project Entities: Bauteile, CAD-Attribute, Geschosse, Kommentare, Notizen, Views und Annotationen. Ein Projekt von vorher wird beim Öffnen umgestellt (je Branch ein Commit „ID-System umgestellt“).

Eine neue Main-ID ist ein Präfix, ein `-` und eine mindestens dreistellige Nummer (`wall-001`). Die Nummer ist eins mehr als das Maximum aus dem Zähler des Präfixes in `id-counters.json` und der höchsten Nummer einer vorhandenen ID der Form `<präfix>-<ziffern>`. Lücken füllt der Kernel nicht, und eine ID kommt nie wieder, auch nicht, wenn das Bauteil mit der höchsten Nummer gelöscht wurde; alte Commits und Issues zeigen so nie auf ein anderes Bauteil.

**ID-Schema und Zufall** ([#454](https://github.com/ghostcrawler24/Formwerk/issues/454)): Die eine ID-Vergabe des Kernels richtet sich nach dem ID-Schema des aktuellen Stands, *Main* oder *Branch mit Code*; ohne Repository und auf `main` gilt *Main*. Im Branch ist eine neue ID `<präfix>~<Code>-<Zufall>`: der Code 1 bis 4 Zeichen `A–Z` und `0–9`, ein Buchstabe zuerst; der Zufall 6 Zeichen aus `0123456789abcdefghjkmnpqrstvwxyz` (z. B. `wall~DV-m23ynw`). Ist die ID schon die ID oder der `branchId` einer Project Entity im Stand oder in derselben Änderung vergeben, würfelt der Kernel neu; `id-counters.json` bleibt dabei unberührt. Den Zufall bekommt der Kernel von außen: in der App echte Zufallszahlen, in Tests (Seam A, B und Mock) die feste Folge von mulberry32 mit einem Startwert, je Branch ID eine 32-Bit-Zahl, deren obere 30 Bit die 6 Zeichen ergeben (Startwert 1: `m23ynw`, `02smkj`, `gw3c9t`, …). Eine ID mit `~` ist nie eine Main-ID, auch wenn ihr Zufall nur aus Ziffern besteht.

`id-counters.json` liegt im Projektordner und hält pro ID-Präfix die höchste Nummer, die je vergeben wurde; die Schlüssel stehen alphabetisch:

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "wall": 4
  }
}
```

- **Optional:** Der Kernel schreibt die Datei in derselben Änderung, in der er eine ID vergibt (in M2 „Wand anlegen“ und „Geschosse ändern“ mit einem neuen Storey; seit M3 auch beim Anlegen eines Projekts für die IDs des Standardsatzes unter `cad/` und beim Ergänzen eines alten Projekts). Ein Projekt ohne die Datei, etwa aus M1, zählt ab seiner höchsten vorhandenen ID. Beim Löschen eines Bauteils ([#41](https://github.com/ghostcrawler24/Formwerk/issues/41)) oder eines Storeys über „Geschosse ändern“ schreibt er sie in derselben Änderung nur, wenn der Zähler eines Präfixes unter der Nummer einer gelöschten ID liegt (etwa ohne die Datei oder bei einem von Hand angelegten Bauteil oder Storey), und hebt ihn auf diese Nummer; sonst käme die ID wieder, sobald es keine höhere mehr gibt. Das geht über den Wortlaut der Spec von M2 hinaus ([#36](https://github.com/ghostcrawler24/Formwerk/issues/36): „Wann geschrieben: in derselben Änderung, in der der Kernel eine ID vergibt“) und hält deren Story 66 („eine ID nie wieder vergeben …, auch nicht nach Löschen“).
- **Umschreiben:** Der Kernel ändert nur die Zähler und schreibt die Datei im Format aus [Neues Projekt](ordnerstruktur.md#neues-projekt). Felder, die er nicht kennt, und ihre Reihenfolge bleiben erhalten.
- **Prüfung:** Ist die Datei da, sind `recordSchemaVersion` 1, `type` `idCounters` und `counters` als Objekt mit ganzen Zahlen ab 0 Pflicht; jede dieser Regeln meldet einen eigenen Validation Error. Ein Zähler unter einer vorhandenen Nummer ist kein Fehler, es gilt das Maximum. Einen Zähler, den er nicht lesen kann, überschreibt der Kernel nicht; die Änderung ist dann blockiert.
- **Präfix und Typ (M8, [#356](https://github.com/ghostcrawler24/Formwerk/issues/356)):** Die ID eines 3D Object beginnt mit dem Präfix seines Typs und einem Bindestrich: `wall-`, `slab-`, `column-`, `beam-`, `window-`, `door-`, `generic-` (heute die Freeform; nach [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md) bekommt die Freiform den Typ `freeform` und das Präfix `freeform-`, das Objekt behält `genericObject`, und ältere Projekte werden beim Laden migriert). Das Präfix ist der Schlüssel in `id-counters.json`; die Tabelle Typ → Präfix kommt aus dem Modul der Bauteilart (`ComponentModule::id_prefix`, ADR 0010), nicht aus einer eigenen Liste. Eine ID, die nicht dazu passt (ein Fenster namens `wall-009`), ist ein Validation Error mit dem Code `idPrefixMismatch` (bestätigt am 18.11.2026), mit der ID in der Meldung; er steht im Panel *Prüfung* und sperrt den Model Commit wie jeder Fehler. Das Projekt lässt sich weiter öffnen. Das Umnummerieren beim Merge verlässt sich auf diese Regel; mit ADR 0019 gilt sie auch für die Branch-ID (Präfix vor der Tilde).
- **Merge:** Legen zwei Branches Bauteile an, ändern beide die Datei; beim Merge gilt pro Schlüssel das Maximum, danach die Nummern umnummerierter Bauteile (siehe [Merge und Konflikte](../git-struktur/git-struktur-README.md#merge-und-konflikte)). Eine umnummerierte ID ist die höchste Nummer ihres Präfixes aus den Zählern und den vorhandenen IDs beider Branches plus 1 ([#367](https://github.com/ghostcrawler24/Formwerk/issues/367)). **Mit ADR 0019 (M9.3) entfällt das Umnummerieren:** Zwei Branches legen nie dieselbe ID an, weil sie Branch-IDs vergeben; `id-counters.json` zählt nur Main-IDs, und die vergibt erst das Ankommen in `main`.

Quellen: ADR [0043](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0043-3d-object-records-use-a-common-envelope.md)–[0059](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0059-object-type-schemas-live-in-application-code-for-mvp.md)
