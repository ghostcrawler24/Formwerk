# Ordnerstruktur

```text
projekt/                                = Git-Repository
├── project.json                        Manifest: ID, Schema-Version, Typ, Name,     Gebaut
│                                       Projekt-Einstellungen (settings)
├── storeys.json                        Geschosse mit Höhenlage und Geschosshöhe     Gebaut
├── id-counters.json                    höchste je vergebene Nummer pro ID-Präfix    Gebaut
├── branch-codes.json                   Branch Code je Model Branch (außer main)     Gebaut
├── objects/
│   ├── wall-001/                       Ordnername = stabile ID (Main-ID)
│   │   ├── object.json                 Wand (Block)                                 Gebaut
│   │   ├── window-001.json             Fenster (Subblock, liegt beim Host)          Gebaut
│   │   ├── door-001.json               Tür (Subblock)                               Gebaut
│   │   ├── part-001.json               gefördertes Detail, z. B. Rahmen (M7)        Gebaut
│   │   └── freeform-002.json           tieferer Subblock, flach (hostRef: part)     Gebaut
│   ├── wall~DV-7f3k9q/                 nur in einem Branch: Branch-ID (ADR 0019)    Gebaut
│   ├── freeform-001/
│   │   └── object.json                 Freiform: Quader, ab M11 Haupt-Node + Nodes  Gebaut
│   ├── generic-001/object.json         Objekt: verweist auf ein Asset               Gebaut
│   ├── stair-001/object.json           Treppe: Lauflinie und Parameter (#603)       Gebaut
│   ├── zone-001/object.json            Zone: Innenpunkt oder Umriss (21.10.2026)    Beschlossen
│   └── slab-001/
│       ├── object.json                 Decke (Block)                                Gebaut
│       └── penetration-001.json        Durchbruch, Subblock beim Host (M20)         Beschlossen
├── groups/<group-id>.json              Gruppe: Liste der Mitglieder (21.10.2026)    Beschlossen
├── modules/<module-id>/                Modul: Original mit eigenen Bauteilen        Beschlossen
│   ├── module.json                     Name, Bezugspunkt (21.10.2026)
│   └── <id>.json                       Bauteile des Originals
├── assets/
│   └── asset-chair-001/
│       ├── asset.json                  Metadaten: Originalname, Format, Hash        Prototyp
│       └── source.glb                  Original-Importdatei                         Beschlossen
├── views/                              Views als Project Records (M24)              Gebaut
│   └── view-001/
│       ├── view.json                   View: `viewType`, `name`, `storeyRef` (#577) Gebaut
│       ├── annotations/*.json          Bemaßungen, Texte, 2D-Freiformen …           Beschlossen
│       └── overrides/*.json            View Overrides, nur Darstellung (#591)       Gebaut
├── saved-views/saved-view-001.json     Ausschnitt, Maßstab, Darstellung (#578)      Gebaut
├── layouts/
│   └── layout-001/
│       ├── layout.json                 Format, Plankopf, platzierte Saved Views     Beschlossen
│       └── annotations/*.json          2D-Elemente direkt auf dem Blatt             Beschlossen
├── plansets/<id>.json                  Reihenfolge und Nummerierung der Layouts     Beschlossen
├── cad/
│   ├── layers.json                     Layer                                        Gebaut
│   ├── pen-sets.json                   Stiftsets                                    Gebaut
│   ├── hatch-patterns.json             Schraffur-Muster                             Gebaut
│   ├── surfaces.json                   Oberflächen                                  Gebaut
│   ├── building-materials.json         Baustoffe                                    Gebaut
│   ├── assemblies.json                 Aufbauten                                    Gebaut
│   ├── layer-combinations.json         Layer-Kombinationen                          Gebaut
│   ├── window-types.json               Fenstertypen                                 Gebaut
│   ├── door-types.json                 Türtypen                                     Gebaut
│   ├── *.json                          Plankopf-Vorlagen …                          Beschlossen
│   ├── line-types.json                 Linientypen (21.10.2026)                     Gebaut
│   ├── profiles.json                   Profile aus dem Node Profil (21.10.2026)     Beschlossen
│   ├── zone-categories.json            Zonenkategorien mit Flächenart SIA 416       Beschlossen
│   ├── criteria.json                   Kriterien-Sets für Suchen, Regeln, Listen    Gebaut
│   ├── renovation-filters.json         Umbau-Filter                                 Gebaut
│   ├── model-view-options.json         Modellansichtsoptionen (21.10.2026)          Gebaut
│   ├── override-rules.json             Override-Regeln                              Gebaut
│   ├── properties.json                 Definitionen eigener Eigenschaften           Beschlossen
│   ├── classifications.json            Klassifizierungssysteme (eBKP-H, eigene)     Beschlossen
│   ├── node-templates/                 eigene Node-Vorlagen (Standardvorlagen liefert die App)  Beschlossen
│   └── textures/                       eigene Texturen (Standardtexturen liefert die App)  Beschlossen
├── routines/<id>/routine.json          Routinen (Liste von Schritten)               Später
├── comments/comment-001.json           Comment Thread: Bauteile, Einträge (M8)      Gebaut
├── notes/note-001.json                 Notiz: Titel, Text, Autor (M8)               Gebaut
├── provenance/                         Herkunftsprotokoll: ai/, merge/              Gebaut
│                                       merge/: Zuordnung Branch-ID → Main-ID (`mainIds`)  Gebaut
└── .cache/                             Berechnetes – nicht in Git                   Beschlossen
```

## Neues Projekt

Ein neues Projekt entsteht in einem **leeren Ordner**. Liegt darin schon irgendetwas, auch nur ein versteckter Ordner wie `.git/`, legt der Project Kernel nichts an und meldet einen Fehler, damit sich ein Projekt nie mit fremden Dateien vermischt. Sonst schreibt er `project.json` und `storeys.json` wie unten, seit M3 ([#63](https://github.com/ghostcrawler24/Formwerk/issues/63)) dazu den [Standardsatz der CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md#standardsatz) unter `cad/` (heute elf Dateien), seit M24 die Grundriss-View des Erdgeschosses `views/view-001/view.json` ([#577](https://github.com/ghostcrawler24/Formwerk/issues/577)) und `id-counters.json` mit den Zählern ihrer IDs:

- **`project.json`:** `id` = `project-` + Ordnername in Kleinbuchstaben, Umlaute vorher umschrieben (ä → ae, ö → oe, ü → ue, ß → ss), alles außer a–z und 0–9 zu einem `-` zusammengefasst, ohne `-` am Anfang und Ende, seit [#545](https://github.com/ghostcrawler24/Formwerk/issues/545) (M23) dazu `-` und sechs zufällige Hex-Ziffern, damit zwei Projekte mit gleichem Ordnernamen verschiedene IDs haben (ohne brauchbare Zeichen im Ordnernamen nur `project-` und die Ziffern). Die ID ändert sich danach nie: Eine Kopie oder ein Klon behält sie, und ein Projekt von vorher ohne Endung bleibt, wie es ist; `recordSchemaVersion` 1; `type` `formwerkProject`; `name` = Ordnername. Die [Projekt-Einstellungen](../ui/ui-README.md#einstellungen) stehen seit M3 ([#73](https://github.com/ghostcrawler24/Formwerk/issues/73)) optional unter `settings`: `units` (`length`: `m`, `cm` oder `mm`, `area`: `m2`, `volume`: `m3`, `angle`: `deg`, dazu `lengthDecimals`, `areaDecimals`, `volumeDecimals`, `angleDecimals` als ganze Zahl 0–6), `projectInfo` (`address`, `client`), `referenceElevation` (Bezugshöhe ±0.00 in m über Meer) und seit M5 ([#314](https://github.com/ghostcrawler24/Formwerk/issues/314)) `minimumSlope` (Mindestgefälle eines Flachdachs in %, Zahl ab 0; darunter warnt die Prüfung) und seit M5 ([#347](https://github.com/ghostcrawler24/Formwerk/issues/347)) `minimumDoorClearWidth` (kleinstes lichtes Maß einer Tür in m, Zahl ab 0; darunter gibt die Prüfung den Hinweis *schmale Tür*) und seit M5.1 ([#443](https://github.com/ghostcrawler24/Formwerk/issues/443)) `pocketClearance` (Spiel der Wandtasche einer Schiebetür je Seite in m, Zahl ab 0). Ein neues Projekt schreibt kein `settings`; fehlende Felder nehmen die Standards an (m, m², m³ mit 2 Stellen, Grad mit 1, Bezugshöhe 0, Mindestgefälle 1,5 %, Mindestbreite Tür 0,80 m, Spiel Wandtasche 0,01 m), unbekannte Werte sind ein Validation Error.
- **`storeys.json`:** `recordSchemaVersion` 1, `type` `storeyCollection` und ein Storey `storey-ground` „Erdgeschoss“ auf Höhenlage 0.0 mit der Geschosshöhe 3.0.

Aus dem Ordner `Haus Müller` wird so:

```json
{
  "id": "project-haus-mueller-7f3a9c",
  "recordSchemaVersion": 1,
  "type": "formwerkProject",
  "name": "Haus Müller"
}
```

```json
{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Erdgeschoss",
      "elevation": 0.0,
      "height": 3.0
    }
  ]
}
```

Geschrieben wird JSON mit 2 Leerzeichen Einzug, LF und Zeilenumbruch am Ende, die Felder in der Reihenfolge oben; gleiche Eingabe ergibt byte-gleiche Dateien. Ein neues Projekt hat noch kein Bauteil und ist trotzdem gültig. Zu `id-counters.json` siehe [Wie IDs vergeben werden](bauteil-datei.md#wie-ids-vergeben-werden). Seit [#455](https://github.com/ghostcrawler24/Formwerk/issues/455) schreibt der Kernel dazu `branch-codes.json` mit leerem `codes` (siehe [Branch Codes](#branch-codes)). Ein Projekt aus M1 oder M2 ohne `cad/` ergänzt der Application Orchestrator beim Öffnen (siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md#standardsatz)). Das Git-Repository legt nicht der Kernel an, sondern danach der Application Orchestrator über die Git Integration, mit Standard-Branch `main` und einer `.gitignore`, die `.cache/` ausschließt; beim Anlegen entsteht kein Commit.

Wo die einzelnen Teile beschrieben sind:

| Ordner / Datei | Details |
| --- | --- |
| `id-counters.json` | [Wie IDs vergeben werden](bauteil-datei.md#wie-ids-vergeben-werden) |
| `branch-codes.json` | [Branch Codes](#branch-codes) |
| `objects/` | [Zeichenwerkzeuge](../zeichenwerkzeuge/zeichenwerkzeuge-README.md), [Aufbau einer Bauteil-Datei](bauteil-datei.md), [Freier Node-Workflow](../node-flow/node-flow-README.md#freier-node-workflow) |
| `assets/` | [Objekt (`genericObject`)](../zeichenwerkzeuge/objekt.md) |
| `views/` | [2D-Annotationen und Views](../zeichenwerkzeuge/2d-annotationen.md) |
| `saved-views/` | [Saved Views](../plaene/plaene-README.md#saved-views), Abschnitt [saved-views/](#saved-views) |
| `layouts/`, `plansets/` | [Views, Layouts und Plansets](../plaene/plaene-README.md) |
| `cad/` | [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md) |
| `routines/` | [Routinen](../routinen/routinen-README.md) |
| `groups/`, `modules/` | [Gruppen und Module](text-basiertes-speichern-README.md#gruppen-und-module) |
| neue Dateien in `cad/` (21.10.2026) | [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md), [BIM-Daten](../bim-daten/bim-daten-README.md), [Pläne](../plaene/plaene-README.md#darstellung-nach-archicad) |
| `comments/` | [Vergleich und Kommentare](../git-struktur/git-struktur-README.md#vergleich-und-kommentare), Abschnitt [comments/](#comments) |
| `notes/` | [Vergleich und Kommentare](../git-struktur/git-struktur-README.md#vergleich-und-kommentare), Abschnitt [notes/](#notes) |
| `provenance/` | [Git-Struktur](../git-struktur/git-struktur-README.md), [Merge und Konflikte](../git-struktur/git-struktur-README.md#merge-und-konflikte) |
| `AGENTS.md`, `schema/` (nicht mehr im Projekt) | Abschnitt [AGENTS.md und schema/](#agentsmd-und-schema) |

**Nicht im Projekt** (beschlossen am 21.10.2026, siehe [Leitplanken](../archicad-funktionen.md#text-basiertes-speichern)): Auswahl, Benutzerursprung, temporäre Hilfslinien, Trace & Reference, Tracker-Felder, Fangradius, Winkel-Liste, Konstruktionsraster, aktive Ebene und Kataloge der App. Seit 23.11.2026 auch der Branch, auf dem eine offene View steht: Er ist nutzerlokal (`view-branches.json`, [#585](https://github.com/ghostcrawler24/Formwerk/issues/585)); im Projekt hält nur eine Saved View auf einem Layout ihren Branch (siehe [Saved Views](../plaene/plaene-README.md#saved-views)). Sie liegen in der Arbeitsumgebung des Nutzers oder in der App und erzeugen keine Working Changes.

**IDs** (beschlossen am 23.11.2026, [ADR 0019](../../docs/adr/0019-id-system-branch-id-und-main-id.md)): Jede Project Entity, ob Bauteil, CAD-Attribut, Geschoss, Kommentar, Notiz, View oder Annotation, hat eine Main-ID (`wall-001`, `view-001`, `layout-001`) oder, solange es sie nur in einem Branch außer `main` gibt, eine Branch-ID (`wall~DV-7f3k9q`). Beim ersten Ankommen in `main` wechselt die Branch-ID einmal auf die Main-ID, mit dem Ordner und allen Verweisen (siehe [Wie IDs vergeben werden](bauteil-datei.md#wie-ids-vergeben-werden)).

**Views und Darstellung** (beschlossen am 23.11.2026, [ADR 0023](../../docs/adr/0023-darstellung-in-der-saved-view.md)): Views sind seit M24 Project Records mit Main- oder Branch-ID (`view-001`, Abschnitt [views/](#views)), Layouts werden es mit M14 (`layout-001`). Die Darstellung (Ausschnitt, Maßstab, Layer-Kombination, Stiftset, Umbau-Filter, Modellansichtsoptionen, Override-Regeln, Stil) steht nicht in `view.json`, sondern in der Saved View; die View behält Typ, Geschoss bzw. Schnittlinie und ihre Annotationen. View Overrides und Override-Regeln ändern nur die Darstellung, nie das Bauteil. Saved Views sind seit #578 Project Records (Abschnitt [saved-views/](#saved-views)); M14 setzt sie auf Layouts.

> **Unterschied zur Ursprungsidee:** Ursprünglich war das Modell geschossweise geordnet (`model/eg/blocks/<uuid>/block.json`, dazu 2D unter `model/eg/draft/`) und arbeitete mit UUIDs. Heute liegen alle Bauteile flach unter `objects/<id>/`, 2D gehört zu den Views, und IDs sind lesbar (`wall-001`).

## AGENTS.md und schema/

Der **Agent Guide** besteht aus einer **`AGENTS.md`** und JSON-Schemas unter **`schema/`** ([#288](https://github.com/ghostcrawler24/Formwerk/issues/288), M3.8). Sie entstehen aus derselben Quelle wie das KI-Werkzeug `describe_type` (Parameterdefinitionen und Regeln der Bauteilarten, CAD-Attribute, Projekt-Einstellungen, Glossar, Beispiele je Befehl), nicht von Hand. **Seit [#403](https://github.com/ghostcrawler24/Formwerk/issues/403) liegen sie nicht mehr im Projektordner** ([ADR 0017](../../docs/adr/0017-agent-doku-nicht-im-projektordner.md)): Sie sind Teil der Software, nicht des Projekts. Die KI in Formwerk liest sie mit `read_project_file` aus dem Programm, unter denselben Pfaden (`AGENTS.md`, `schema/<Name>`).

- **`AGENTS.md`:** Einleitung (was Formwerk ist, dass die KI Dateien mit `read_project_file` liest und nur über ihre Werkzeuge ändert, Aufbau des Ordners, die Regel „Änderungen müssen gültig bleiben“; berichtigt mit [#554](https://github.com/ghostcrawler24/Formwerk/issues/554)), je Bauteilart, Attributart und für `project.json`/`storeys.json` die Felder und Regeln, die Beispiele je Befehl (Eingabe und Dateien nachher) und die Begriffe. Der Kopf sagt „Erzeugt von Formwerk, nicht von Hand ändern“ und nennt die **Version der Agent-Doku** (`<!-- Version der Agent-Doku: 1 -->`).
- **`schema/`:** JSON-Schemas (Draft-07) je Dateiart: `object.<bauteilart>.schema.json` (z. B. `object.wall.schema.json`) und `project.schema.json`.
- **Version:** eine ganze Zahl, die Konstante `AGENT_GUIDE_VERSION` im Orchestrator. Wer ändert, was die Dateien sagen, erhöht sie und schreibt das Golden File `fixtures/agent-guide/AGENTS.md` neu (`FORMWERK_UPDATE_AGENT_GUIDE=1`); ein Test fällt sonst auf.
- **Nicht mehr geschrieben:** Bis #403 schrieb Formwerk beide beim Anlegen eines Projekts und beim Öffnen, wenn `AGENTS.md` fehlte oder eine kleinere Version nannte. Heute schreibt es sie weder beim Anlegen noch beim Öffnen.
- **Bestehende Dateien werden entfernt:** Beim Öffnen und beim Neuladen nach einem Branch-Wechsel entfernt Formwerk, was eine frühere Version geschrieben hat, und nur das: `AGENTS.md`, wenn sie mit dem Kopf „Erzeugt von Formwerk“ beginnt; jede Datei direkt unter `schema/`, deren Name auf `.schema.json` endet und deren JSON einen `title` hat, der mit „Formwerk: “ beginnt (so hat Formwerk jede Schema-Datei in jeder Version geschrieben, auch unter Namen, die es heute nicht mehr erzeugt); `schema/`, wenn der Ordner danach leer ist. Eine eigene `AGENTS.md` des Nutzers und andere Dateien unter `schema/` bleiben.
- **Kein Undo Step.** Die Löschung erscheint als Working Change und geht mit dem nächsten Model Commit ins Git; allein sperrt sie weder Wechsel noch Merge ([#402](https://github.com/ghostcrawler24/Formwerk/issues/402)). Ältere Commits enthalten die Dateien weiter, die Historie wird nicht umgeschrieben. Entfernen ist Best Effort: Scheitert es, öffnet das Projekt trotzdem, und eine Validation Warning zu `AGENTS.md` nennt den Grund.
- **Der Project Kernel ignoriert beides beim Laden und im Merge:** `AGENTS.md` ist keine JSON-Datei, und `schema/` im Wurzelordner zählt nicht zu den Project Records. Es gibt dazu keine Diagnose.

## comments/

Ein **Comment Thread** (M8, [#383](https://github.com/ghostcrawler24/Formwerk/issues/383)) ist ein Project Record ohne Host: eine Datei pro Thread, `comments/<id>.json`, mit Präfix und Zähler `comment` in `id-counters.json` (`comment-001`, eine gelöschte Nummer kommt nie wieder). Der Kernel lädt, prüft und schreibt ihn wie jeden Record; er erscheint in den Working Changes („Kommentar comment-001“) und kommt mit dem Model Commit. Feldnamen am 18.11.2026 bestätigt:

```json
{
  "id": "comment-001",
  "recordSchemaVersion": 1,
  "type": "commentThread",
  "references": {
    "objectRefs": [
      "wall-001"
    ]
  },
  "resolved": false,
  "entries": {
    "20261119T101200Z-k3f9": {
      "author": "Pascal Waas",
      "time": "2026-11-19T10:12:00Z",
      "text": "Brüstung prüfen, #window-003 auch?"
    }
  }
}
```

- `references.objectRefs`: die Bauteile, an denen der Thread hängt. Endet auf `Refs`, damit der Wechsel einer Branch-ID auf die Main-ID ([ADR 0019](../../docs/adr/0019-id-system-branch-id-und-main-id.md); bis M9.3 das Umnummerieren beim Merge) sie umschreiben kann. Ein Verweis auf ein gelöschtes Bauteil ist **keine Warnung**; der Thread bleibt.
- `resolved`: erledigt oder offen.
- `issue` (optional, M9, [#414](https://github.com/ghostcrawler24/Formwerk/issues/414)): das verknüpfte GitHub-Issue, **ein Text** mit seiner Adresse, z. B. `"issue": "https://github.com/anna/haus/issues/12"` (steht hinter `resolved`, fehlt ohne Verknüpfung). Die Nummer ist das Ende der Adresse, den Titel holt Formwerk von GitHub. Ein einzelner Text, damit zwei Branches, die verschiedene Issues verknüpfen, in diesem einen Feld widersprechen und niemand die Hälften zweier Verknüpfungen mischt. Der Name endet nicht auf `Ref`/`Refs`, sonst hielte der Kernel ihn für einen Verweis auf ein Bauteil und schriebe ihn beim Wechsel einer ID um. *Mit Issue verknüpfen* und *Verknüpfung lösen* sind Änderungen mit Undo Step, erscheinen als Working Change des Threads und mergen pro Feld. Die Inhalte werden nicht abgeglichen.
- `entries`: ein **Objekt**, kein Array. Der Schlüssel ist die Zeit (ohne `-` und `:`) plus eine Kurz-ID, damit Antworten aus zwei Branches pro Schlüssel ohne Widerspruch mergen ([ADR 0016](../../docs/adr/0016-merge-pro-bauteil-in-zwei-schritten.md): Objekte pro Schlüssel, Listen als ein Wert). Angezeigt wird nach `time` (RFC 3339 in UTC). `author` ist `user.name` aus der Git-Konfiguration, die der Application Orchestrator mitgibt.

Die Prüfung verlangt `recordSchemaVersion` 1, `type` `commentThread`, eine `id` mit dem Präfix `comment-`, die gleich dem Dateinamen ist und nicht schon vergeben, `references.objectRefs` als Liste von IDs, `resolved` als `true` oder `false`, `issue` (falls da) als Text und je Eintrag `author`, `time` und `text`.

## notes/

Eine **Notiz** (M8, [#384](https://github.com/ghostcrawler24/Formwerk/issues/384)) ist ein Project Record ohne Host: eine Datei pro Notiz, `notes/<id>.json`, mit Präfix und Zähler `note` in `id-counters.json` (`note-001`, eine gelöschte Nummer kommt nie wieder). Sie hängt an keinem Bauteil. Der Kernel lädt, prüft und schreibt sie wie jeden Record; sie erscheint in den Working Changes („Notiz note-001“) und kommt mit dem Model Commit. Feldnamen am 18.11.2026 bestätigt:

```json
{
  "id": "note-001",
  "recordSchemaVersion": 1,
  "type": "note",
  "title": "Besprechung",
  "text": "Brüstung mit Bauherr klären",
  "author": "Pascal Waas",
  "created": "2026-11-19T10:12:00Z"
}
```

- `title`: die Überschrift in der Liste des Notizblocks, nie leer.
- `text`: der freie Text, auch leer.
- `author`: `user.name` aus der Git-Konfiguration, die der Application Orchestrator beim Anlegen mitgibt; *Notiz ändern* lässt ihn stehen.
- `created`: Zeit des Anlegens (RFC 3339 in UTC); *Notiz ändern* lässt sie stehen.

Die Prüfung verlangt `recordSchemaVersion` 1, `type` `note`, eine `id` mit dem Präfix `note-`, die gleich dem Dateinamen ist und nicht schon vergeben, und `title`, `text`, `author` und `created` als Text. Der Merge nimmt eine Notiz pro Feld wie einen Comment Thread.

## views/

Jedes Geschoss hat genau eine **Grundriss-View** (M24, [#577](https://github.com/ghostcrawler24/Formwerk/issues/577)): `views/<id>/view.json` mit Präfix und Zähler `view`. Sie entsteht mit dem Geschoss und geht mit ihm, samt `overrides/` und `annotations/`.

```json
{
  "id": "view-001",
  "recordSchemaVersion": 1,
  "type": "view",
  "viewType": "floorPlan",
  "name": "Erdgeschoss",
  "storeyRef": "storey-ground"
}
```

- `viewType`: `floorPlan`; Schnitt und Ansicht kommen mit M25. `plan` ist das Format von vor M24; das Öffnen stellt es um (siehe [Grundriss-Views beim Öffnen](bauteil-datei.md#wie-ids-vergeben-werden)). Ein anderer Wert ist ein Validation Error.
- `name`: folgt dem Namen des Geschosses, solange beide gleich sind.
- `storeyRef`: das Geschoss. Ein Geschoss von `main` hat in jedem Branch die View mit derselben ID.
- **Wie sie aussieht**, steht nicht in ihr, sondern in ihren [Saved Views](#saved-views).

Ein **View Override** ([#591](https://github.com/ghostcrawler24/Formwerk/issues/591)) liegt daneben in `views/<view-id>/overrides/<id>.json`, mit Präfix und Zähler `override`; seine Felder stehen unter [View Overrides](../zeichenwerkzeuge/2d-annotationen.md#view-overrides).

## saved-views/

Eine **Saved View** (M24, [#578](https://github.com/ghostcrawler24/Formwerk/issues/578)) ist ein Project Record ohne Host: eine Datei pro Saved View, `saved-views/<id>.json`, mit Präfix und Zähler `saved-view` in `id-counters.json` (`saved-view-001`, eine gelöschte Nummer kommt nie wieder). Eine View hat beliebig viele. „Saved View anlegen“ ([#580](https://github.com/ghostcrawler24/Formwerk/issues/580)) schreibt `name`, `viewRef`, `scale`, den gezeigten Ausschnitt (`region`, [#584](https://github.com/ghostcrawler24/Formwerk/issues/584)) und von Kombinationen, Regeln, eigenen Werten und Stil, was vom Standard abweicht, in eine neue Datei und die Nummer in `id-counters.json`. *Umbenennen* ändert nur `name`; *Duplizieren* schreibt alle Felder außer `id`, `branchId` und `name` in eine neue Datei; *Löschen* entfernt die Datei ([#582](https://github.com/ghostcrawler24/Formwerk/issues/582)). Der Kernel lädt, prüft und schreibt sie wie jeden Record; sie erscheint in den Working Changes und im Merge mit ihrem Namen („Saved View Umbau 1:50“). Wird das Geschoss gelöscht, gehen die Saved Views seiner View in derselben Änderung mit.

```json
{
  "id": "saved-view-001",
  "recordSchemaVersion": 1,
  "type": "savedView",
  "name": "Umbau 1:50",
  "viewRef": "view-001",
  "scale": 50,
  "region": {
    "center": [4.0, 3.0],
    "width": 12.0
  },
  "penSetRef": "pen-set-004",
  "layerCombinationRef": "layer-combination-001",
  "renovationFilterRef": "renovation-filter-002",
  "modelViewOptionsRef": "model-view-options-001",
  "overrideRuleRefs": ["override-rule-001", "override-rule-002"],
  "display": {
    "style": "hiddenLine"
  }
}
```

- `name`, `viewRef`, `scale`: Pflicht. `viewRef` ist die View, die sie zeigt, `scale` der Nenner des Maßstabs (50 für 1:50), größer als 0.
- `region` (optional): der Ausschnitt, Mittelpunkt `[x, y]` und Breite in Metern, größer als 0 (sonst ein Validation Error); fehlt er, die ganze View. Die Höhe steht nicht in der Datei, sie folgt aus dem Fenster.
- `penSetRef`, `layerCombinationRef`, `renovationFilterRef`, `modelViewOptionsRef` (optional; die letzten beiden seit [#593](https://github.com/ghostcrawler24/Formwerk/issues/593)): die Kombinationen unter `cad/`; fehlen sie, gilt der Standard. Ein Verweis auf eine Kombination, die es nicht (mehr) gibt, ist nur eine **Warnung**: Es gilt der Standard, die Datei bleibt, wie sie ist.
- `overrideRuleRefs` (optional, [#593](https://github.com/ghostcrawler24/Formwerk/issues/593)): die Override-Regeln in ihrer Reihenfolge, die spätere gewinnt; fehlt das Feld, keine. Eine Regel, die es nicht (mehr) gibt, ist nur eine Warnung: Es wird ohne sie gezeichnet.
- `penSet`, `layerCombination`, `renovationFilter`, `modelViewOptions`, `overrideRules` (optional, [#594](https://github.com/ghostcrawler24/Formwerk/issues/594)): **eigene Werte** nur für diese Saved View statt des Verweises. Die ersten vier sind je ein Objekt mit den Feldern eines solchen Eintrags unter `cad/`, ohne `id` und `name`, z. B. `"renovationFilter": { "demolish": { "visible": false } }`; `overrideRules` ist eine Liste von Regeln, je ohne `id`, auch leer (keine Regel). Es gelten dieselben Prüfungen wie für den Eintrag. Verweis und eigene Werte für dasselbe zugleich sind ein **Validation Error**.
- `display.style` (optional): `hiddenLine` (Standard, mit Flächen und Schraffuren) oder `wireframe` (nur Linien). Die Generated View Geometry entsteht je Saved View mit diesem Stil; eine View ohne Saved View gilt als `hiddenLine`. Ein `display` in einer View im alten Format wird noch gelesen, solange die Saved View keinen eigenen Stil hat; das Öffnen stellt es in eine Saved View um ([#579](https://github.com/ghostcrawler24/Formwerk/issues/579)), siehe [Grundriss-Views beim Öffnen](bauteil-datei.md#wie-ids-vergeben-werden).

Die Prüfung verlangt `recordSchemaVersion` 1, `type` `savedView`, eine `id` mit dem Präfix `saved-view-`, die gleich dem Dateinamen ist und nicht schon vergeben, eine View, die es gibt, und lesbare Werte in den Feldern oben. Der Merge nimmt eine Saved View pro Feld wie eine Notiz; `region.center` und `region.width` sind zwei Felder; hebt ein Branch den Ausschnitt auf und ändert ihn der andere, ist `region` als Ganzes ein Widerspruch. Ein Verweis und die eigenen Werte für dasselbe zählen als ein Wert: Hat jede Seite etwas anderes davon, ist es ein Widerspruch am Feld des Verweises, und das Ergebnis hat nie beides. Eine Umstellung in der Oberfläche steht erst nach *Saved View speichern* in der Datei ([#581](https://github.com/ghostcrawler24/Formwerk/issues/581)), und nur die umgestellten Felder ändern sich.

## Nicht im Projektordner: Gespräche der KI

Die Gespräche mit der KI ([Gesprächsarchiv](../software-architektur/ki-aenderungsablauf.md), #281) liegen im **Benutzerordner**, nie im Projekt und damit nie in Git: `ai/chats/<Projekt-ID aus project.json>/<Gesprächs-ID>.json` (Quelle) und daneben `<Gesprächs-ID>.md` (lesbare Fassung). Beides nennt auch, was aus den Vorschlägen der KI wurde ([#565](https://github.com/ghostcrawler24/Formwerk/issues/565)). Kopien und Klone eines Projekts haben dieselbe Projekt-ID und damit dieselben Gespräche, ein neues Projekt im gleichnamigen Ordner nicht ([#545](https://github.com/ghostcrawler24/Formwerk/issues/545)). Daneben liegt dort unter `ai/memory/` das [Gedächtnis](../software-architektur/ki-aenderungsablauf.md#gedächtnis) der KI ([#517](https://github.com/ghostcrawler24/Formwerk/issues/517)). Im Projektordner bleibt von der KI nur das Herkunftsprotokoll unter `provenance/ai/`.

## Regeln für `storeys.json`

`storeys.json` listet alle Storeys des Projekts von unten nach oben. Der Project Kernel prüft die Datei bei jedem Laden und vor jeder Änderung; jeder Verstoß ist ein eigener Validation Error mit dem Pfad `storeys.json` und, wo bekannt, der ID des Storeys:

- `recordSchemaVersion` ist 1, `type` ist `storeyCollection`, und `storeys` ist ein Array mit **mindestens einem Storey**.
- Jeder Storey hat eine stabile `id`.
- Jeder Storey hat einen `name`, der ohne Leerzeichen am Rand nicht leer ist.
- Jeder Storey hat als `elevation` (Höhenlage in m) eine endliche Zahl.
- Die Höhenlagen **steigen in der Reihenfolge der Datei streng an**: Jeder Storey liegt höher als der vor ihm, zwei Storeys auf derselben Höhe sind also ein Fehler. Verglichen wird mit dem nächsten Storey davor, der eine gültige Höhenlage hat.
- `height` (Geschosshöhe in m, seit dem Nachtrag zu M2, [#48](https://github.com/ghostcrawler24/Formwerk/issues/48)) ist wie in ArchiCAD der **Abstand zum nächsten Storey darüber**; nur beim obersten ist sie frei. Hat ein Storey eine `height`, ist sie eine endliche Zahl größer 0 (`Storey storey-ground height must be a finite number greater than 0`) und, außer beim obersten, gleich dem Abstand zum nächsten Storey dahinter in der Datei, der eine gültige, höhere Höhenlage hat, mit einer Toleranz von 1e-9 m (`Storey storey-ground height 3 must equal the distance 3.2 to the next Storey storey-001`).
- **Fehlt `height`**, etwa in Projekten von vor dem Nachtrag und in den Fixtures, ist das kein Fehler: Der Kernel leitet sie ab, als Abstand zum nächsten Storey in der Datei (auf 1e-9 m gerundet), beim obersten 3.0, und schreibt sie bei der nächsten Änderung der Storeys.

Die Meldungen stehen wie alle des Kernels auf Englisch, z. B. `Storey storey-001 elevation 0 must be greater than elevation 0 of the preceding Storey storey-ground`. Ein Projekt mit einem solchen Fehler nimmt wie jedes ungültige Projekt keine Änderung an.

### Geschosse ändern

**Stand:** Gebaut in M2 ([#44](https://github.com/ghostcrawler24/Formwerk/issues/44)), in der UI über das Popup *Geschosse* (siehe [Storey-Verwaltung](../ui/ui-README.md#storey-verwaltung))

Storeys ändern sich nur über die Änderung „Geschosse ändern“ des Project Kernels. Sie bekommt die vollständige neue Liste der Storeys, jeden mit ID (fehlt bei neuen), Name, Höhenlage und Geschosshöhe:

- **Neue Storeys** bekommen IDs `storey-001`, `storey-002` … in der Reihenfolge der Liste, über `id-counters.json` (siehe [Wie IDs vergeben werden](bauteil-datei.md#wie-ids-vergeben-werden)); eine gelöschte ID kommt nie wieder, `storey-ground` zählt nicht mit. Geschrieben werden sie mit `id`, `name`, `elevation` und `height`.
- **Vorhandene Storeys:** Es ändern sich nur `name`, `elevation` und `height`. `height` schreibt der Kernel auch bei einem Storey, der bisher keine hatte, hinter seine vorhandenen Felder; weitere Felder eines Storeys und der Sammlung bleiben samt ihrer Reihenfolge.
- **Gelöscht** wird jeder Storey, der in der Liste fehlt. Steht noch ein Bauteil auf ihm (Base oder Top Storey), blockiert die Prüfung die Änderung (`baseStorey references missing Storey …`); mitgelöscht wird nichts. Liegt der Zähler `storey` in `id-counters.json` unter der Nummer eines gelöschten Storeys (etwa ein von Hand angelegter `storey-001` ohne die Datei), hebt der Kernel ihn in derselben Änderung darauf, damit die ID nie wiederkommt.
- **Reihenfolge:** Der Kernel schreibt `storeys.json` aufsteigend nach Höhenlage.
- **Bauteile folgen ihrem Storey:** Ändert sich die Höhenlage eines bleibenden Storeys um Δ, verschiebt der Kernel in derselben Änderung das z aller Achspunkte jedes Bauteils mit diesem Base Storey und einer `placement.axis` um Δ, auf 1e-9 m gerundet (siehe [Wand](../zeichenwerkzeuge/wand.md)).
- Eine **ID, die keinen Storey nennt**, ist eine ungültige Änderung; geschrieben wird nichts. Alles andere, auch die Regeln oben, entscheidet die Prüfung, etwa eine Geschosshöhe, die nicht zum Abstand passt. Welche Storeys rücken, wenn sich eine Geschosshöhe ändert, rechnet das Popup aus; der Kernel bekommt die fertigen Höhenlagen. Eine Liste ohne Unterschied ändert keine Datei; in einem Projekt ohne `height` schreibt dieselbe Liste die Geschosshöhen und ändert damit `storeys.json`.

Quellen: [`dokumentation/cadagent/git/ordnerstruktur.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/ordnerstruktur.md), [`verbindungen.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/verbindungen.md) · Alle Beispiele: [`fixtures/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/) · Konventionen: [`README.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/README.md)

## Branch Codes

Gebaut mit [#455](https://github.com/ghostcrawler24/Formwerk/issues/455) ([ADR 0019](../../docs/adr/0019-id-system-branch-id-und-main-id.md)). `branch-codes.json` ist ein Project Record im Projektordner und hält den **Branch Code** jedes Model Branch außer `main`, das Kürzel, das seine Branch IDs tragen (`wall~DV-7f3k9q`). Die Datei ist optional (ältere Projekte haben sie nicht); ein neues Projekt bekommt sie mit leerem `codes`:

```json
{
  "recordSchemaVersion": 1,
  "type": "branchCodes",
  "codes": {
    "dachvariante": "DV",
    "keller": "KE"
  }
}
```

- Schlüssel ist der Name des Branch, alphabetisch sortiert; der Wert ein Code aus 1 bis 4 Zeichen `A–Z` und `0–9`, der mit einem Buchstaben beginnt. Eine falsche Form ist ein Validation Error (`branch-codes.json code "dv" of branch dachvariante must be 1 to 4 characters of A-Z and 0-9, starting with a letter`), derselbe Code für zwei Branches nur eine Warnung (`branch-codes.json: Branch Code DV is used by the branches dach-variante, dachvariante`, [ADR 0014](../../docs/adr/0014-warnung-statt-sperre.md)).
- *Neuer Branch* (auch *Branch hier anlegen*) macht auf dem neuen Branch sofort einen Commit „Branch <Name> angelegt (Kürzel <Code>)“, der nur diesen Eintrag ergänzt; Working Changes bleiben Working Changes. *Kürzel ändern…* macht einen Commit „Kürzel von <Name> geändert (<alt> → <neu>)“.
- Im Merge wird die Datei ohne Eintrag vereinigt: pro Branch-Name gewinnt die Seite, die den Eintrag geändert hat, bei beiden das Ziel. So sammelt `main` alle je benutzten Kürzel; das Kürzel eines gelöschten Branch bleibt reserviert.
- Eindeutig prüft der Dialog gegen die Datei im aktuellen Stand, die Spitzen aller lokalen Branches (auch `main`) und, mit Remote, aller Remote-Branches nach einem Fetch, den der Dialog beim Öffnen anstößt.

## provenance/merge/

Jeder Merge schreibt eine eigene Datei `provenance/merge/<Zeit>-<Kurz-ID>.json` (Zeit ohne `:`, Kurz-ID = die ersten sieben Zeichen des Commits der Quelle), zwei Branches schreiben nie dieselbe; Felder und Antworten siehe [Git-Struktur](../git-struktur/git-struktur-README.md#merge-und-konflikte). Seit [#458](https://github.com/ghostcrawler24/Formwerk/issues/458) ([ADR 0019](../../docs/adr/0019-id-system-branch-id-und-main-id.md)) hat sie das Feld **`mainIds`**: welche Branch ID beim ersten Ankommen in `main` welche Main ID bekam, in der Reihenfolge der Vergabe; leer bei einem Merge in einen anderen Branch. Ohne Merge schreibt sie *Auswahl in main übernehmen* mit `"kind": "takeOver"` und das Ankommen beim Öffnen mit `"kind": "arrival"` ([#544](https://github.com/ghostcrawler24/Formwerk/issues/544)); beim Ankommen sind `source` und die drei Commit-Felder leer. Die Umstellung alter Freiformen beim Öffnen schreibt sie mit `"kind": "freeform"` ([#553](https://github.com/ghostcrawler24/Formwerk/issues/553)): `mainIds` nennt dort je alter Freiform die alte ID (Feld `branchId`, auch eine Main ID wie `generic-001`) und die neue (`mainId`, in einem Branch auch eine Branch ID wie `freeform~DV-7f3k9q`); `target`, `source` und die Commit-Felder sind leer, und jeder Branch einer Umstellung bekommt dieselbe Datei. Mergt oder übernimmt jemand aus einem Branch, der noch nicht umgestellt ist, stehen die neuen IDs in der Datei dieses Merge.

```json
"mainIds": [
  { "branchId": "wall~DV-7f3k9q", "mainId": "wall-015" },
  { "branchId": "window~DV-2m8x4p", "mainId": "window-001" }
]
```

Alle Dateien zusammen sind die **Zuordnungstabelle** Branch ID → Main ID und alte → neue ID einer Freiform; eine eigene Datei dafür gibt es nicht. Dateien aus M8 haben statt `mainIds` das Feld `renumbered` (`{"from": "wall-003", "to": "wall-004", "branch": "variante"}`) und bleiben lesbar. Seit [#463](https://github.com/ghostcrawler24/Formwerk/issues/463) nennt `moved` (`[{"from": "wall-016", "to": "wall-017"}]`) die eigenen Objekte des lokalen `main`, die beim Pull auf die nächste freie Nummer nachgerückt sind; ohne Nachrücken fehlt das Feld. Jedes dieser Felder darf fehlen.
