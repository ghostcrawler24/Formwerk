# CAD Agent – Projektüberblick

> **Historisch:** Diese Referenz hält den Stand vom 3. Oktober 2026 fest und wird nicht nachgeführt, z. B. heißt das Herkunftsprotokoll heute `provenance/<quelle>/…` statt `provenance.jsonl`. Aktuell ist die [Dokumentation](../Documentation-README.md).

> **Stand:** 3. Oktober 2026 · **Quelle:** altes Repo `ghostcrawler24/CAD-Agent`, Commit `4471135`
> Alle Links zeigen in das [alte Repo](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135) auf GitHub.
> Die Diagramme sind **Mermaid**-Flowcharts. GitHub zeigt sie direkt an; in VS Code braucht die Markdown-Vorschau die Erweiterung *Markdown Preview Mermaid Support*.

**CAD Agent** ist eine lokale CAD/BIM-Desktop-App für Architektur. Sie verbindet ArchiCAD-Präzision, SketchUp-Einfachheit und Grasshopper-Workflows mit einer KI, die mitzeichnet. Ein Projekt ist ein **Git-Ordner aus kleinen Textdateien** statt einer Binärdatei.

**Gebaut ist bisher nur der Project Kernel:** eine Rust-Bibliothek mit CLI, die ein Projekt liest, prüft und zwei Stände vergleicht. Alles andere ist beschlossen, aber nicht umgesetzt.

**Inhalt**

1. Zeichenwerkzeuge
2. Text-basiertes Speichern
3. Git-Verbindung
4. Node Workflow
5. Domänensprache
6. Zielarchitektur
7. Der Code als Flowchart
8. Für das neue Repo

---

## 1. Zeichenwerkzeuge

In CAD Agent ist jedes Werkzeug ein **Objekttyp** im Projektformat. Ein Werkzeug erzeugt eine Datei, die das Bauteil über **Parameter** beschreibt, nicht als fertigen 3D-Körper. Körper, Schichten, Öffnungslöcher und Planlinien werden daraus berechnet.

**Stand-Begriffe:**

- **Prototyp:** Der Kernel kann es lesen und prüfen.
- **Beschlossen:** Für das MVP festgelegt, aber noch nicht gebaut.
- **Später:** Bewusst aus dem MVP gestrichen.
- **Offen:** Nirgends entschieden.

### 1.1 Übersicht 3D-Werkzeuge

| Werkzeug | `type` | Rolle | Stand |
| --- | --- | --- | --- |
| Wand | `wall` | Block | Prototyp |
| Fenster | `window` | Subblock (in Wand) | Prototyp |
| Tür | `door` | Subblock (in Wand) | Prototyp |
| Decke / Boden | `slab` | Block | Prototyp (vereinfacht) |
| Stütze | `column` | Block | Prototyp (vereinfacht) |
| Balken | `beam` | Block | Prototyp (vereinfacht) |
| Objekt (Grundkörper oder Import) | `genericObject` | Block | Prototyp |
| Dach, Dachfenster, Treppe, Geländer, Vorhangfassade, Haustechnik, Räume | – | – | Später |

**Block** = steht für sich allein (Wand). **Subblock** = existiert nur in einem Block (Fenster in Wand). Für jedes Werkzeug gibt es unter [`dokumentation/cadagent/tools/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/tools) eine Datei, **alle sind leer**: Dort steht nur die Werkzeugliste. Die eigentliche Beschreibung steckt in den ADRs.

### 1.2 Wand (`wall`)

- **Achse:** gerade Strecke aus zwei Punkten. Eine Polylinien-Wand besteht aus mehreren Wänden; gebogene Wände kommen später.
- **Höhe** und **Dicke**. Die Dicke kommt entweder direkt aus `thickness` (einfache Wand, optional mit `materialRef`) oder aus `assemblyRef` (mehrschichtiger Aufbau) – genau eins von beiden, das prüft der Kernel.
- **Bezugsseite** `referenceSide` (`left` / `right` / `centered`): Sie legt fest, wohin die Dicke von der Achse aus wächst. Beschlossen, vom Kernel aber noch nicht geprüft.
- **Geschoss:** `baseStorey` ist Pflicht, `topStorey` optional. Mit `topStorey` wächst die Wand mit, wenn sich die Geschosshöhe ändert.
- **Nicht gespeichert, sondern berechnet:** Wandecken und -anschlüsse sowie die Löcher für Fenster und Türen.

```json
{
  "id": "wall-001", "recordSchemaVersion": 1,
  "type": "wall", "role": "block", "name": "Reference Wall",
  "references": { "baseStorey": "storey-ground" },
  "placement": { "coordinateFrame": "project", "axis": [[0, 0, 0], [4, 0, 0]] },
  "parameters": { "height": 2.8, "thickness": 0.24 }
}
```

Quellen: ADR [0062](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0062-mvp-walls-store-authoring-parameters-not-explicit-solids.md), [0064](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0064-mvp-walls-use-straight-segment-axes.md), [0065](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0065-mvp-wall-joins-are-derived-from-geometry.md), [0066](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0066-mvp-walls-support-direct-thickness-and-assembly-reference.md), [0067](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0067-direct-thickness-walls-can-reference-a-material.md), [0068](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0068-mvp-walls-require-reference-side.md), [0072](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0072-wall-opening-voids-are-derived-from-hosted-subblocks.md) · Beispiel: [`fixtures/minimal-valid-project`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/fixtures/minimal-valid-project/objects/wall-001/object.json)

### 1.3 Fenster (`window`) und Tür (`door`)

- **Gehören immer zu einer Wand.** Die Datei liegt im Ordner der Wand, und `hostRef` nennt die Wand.
- **Gemeinsamer Teil `opening`:** `centerDistanceAlongHost` (Abstand der Öffnungsmitte vom Wandanfang), `width` und `height`. Mittig zu messen macht Verschieben und symmetrisches Vergrößern einfach.
- **Fenster:** `sillHeight` (Brüstungshöhe); später kommen Verglasung und Rahmen dazu.
- **Tür:** `thresholdHeight` (Schwellenhöhe); später kommen Aufschlagrichtung und Flügelanzahl dazu.
- **Der Kernel prüft:**
  - Der Host ist eine Wand.
  - Breite und Höhe sind größer als 0.
  - Die Öffnung liegt innerhalb der Wandlänge und Wandhöhe.
- **Schutzregel:** Eine Wandänderung, die ein Fenster ungültig machen würde, wird blockiert.

```json
{
  "id": "window-001", "recordSchemaVersion": 1,
  "type": "window", "role": "subblock", "name": "Hosted Window",
  "references": { "hostRef": "wall-001" },
  "placement": { "coordinateFrame": "host" },
  "parameters": {
    "opening": { "centerDistanceAlongHost": 2.0, "width": 1.0, "height": 1.2 },
    "sillHeight": 0.9
  }
}
```

Quellen: ADR [0004](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0004-block-and-subblock-are-rule-defined-roles.md), [0020](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0020-subblock-placement-is-relative-to-host-block.md), [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md), [0069](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0069-wall-hosted-openings-use-axis-distance-and-vertical-offset.md), [0070](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0070-wall-hosted-openings-use-center-distance.md), [0071](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0071-windows-and-doors-share-opening-core-parameters.md) · Beispiel: [`fixtures/valid-wall-hosted-opening`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-wall-hosted-opening/objects/wall-001)

### 1.4 Decke / Boden (`slab`)

- **Beschlossen:** 2D-Umriss (Polygon) plus Dicke. Im MVP nur ein Außenumriss, ohne Löcher oder Aussparungen.
- **Dicke** wie bei der Wand: `thickness` (+ `materialRef`) **oder** `assemblyRef`.
- **Bezugsseite** `referenceSide` (`top` / `bottom` / `center`), damit klar ist, ob die Oberkante oder die Unterkante auf der Höhe liegt.
- **Prototyp:** Er rechnet vereinfacht nur mit einem Rechteck aus `size` [Breite, Tiefe].
- Dient im MVP auch als **Ersatz für einfache Dächer**.

Quellen: ADR [0073](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0073-mvp-slabs-store-profile-and-thickness-not-explicit-solids.md), [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md), [0079](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0079-mvp-slabs-support-direct-thickness-and-assembly-reference.md), [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) · Beispiel: [`fixtures/valid-thickness-rules`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-thickness-rules/objects)

### 1.5 Stütze (`column`) und Balken (`beam`)

- Beide sind **eigene Typen** und keine beschrifteten Grundkörper. Nur so sind Prüfung, Fangen, Mengen und KI-Befehle möglich.
- **Profile:** Stütze rechteckig oder rund, Balken rechteckig. Eigene Profile kommen später.
- Beide haben eine **Profildrehung** `profileRotation` und optional `materialRef`.
- **Stütze:** Ihre Höhe ist entweder fest oder über `topStorey` an das obere Geschoss gekoppelt.
- **Balken:** Seine Achse ist eine **3D-Strecke**, kann also auch geneigt sein (Dachbalken, Rampen). Er hat nur einen `baseStorey`; seine Höhe ergibt sich aus dem Profil.
- **Prototyp:** Er berechnet nur Hüllquader (Bounding Boxes) aus `size`, `height` und `axis`.

Quellen: ADR [0075](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0075-mvp-columns-and-beams-are-dedicated-parametric-types.md), [0076](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0076-mvp-columns-and-beams-use-simple-built-in-profiles.md), [0077](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0077-mvp-beams-use-base-storey-reference-with-fixed-profile-depth.md), [0078](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0078-mvp-columns-support-optional-top-storey-reference.md), [0081](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0081-mvp-columns-and-beams-support-direct-material-reference.md)–[0084](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0084-mvp-columns-support-profile-rotation.md)

### 1.6 Objekt (`genericObject`)

- **Zwei Arten** (`parameters.kind`):
  - `primitive`: Grundkörper, z. B. eine Box mit `size`.
  - `assetReference`: ein importiertes 3D-Modell, z. B. ein Stuhl als `.glb`.
- **Importierte Dateien** liegen unter `assets/<asset-id>/` mit einer `asset.json` (Originalname, Format, Inhalts-Hash). Gleiche Dateien werden über den Hash erkannt und nur einmal gespeichert. Meshes stehen **nie** direkt im JSON.
- **Skalierung** pro Achse, **Drehung** in vollem 3D (als Quaternion gespeichert), ein Material-Override für das ganze Objekt.
- Kann **keine** Fenster o. ä. aufnehmen.
- **Platzhalter** für alles, was es noch nicht als eigenen Typ gibt: Treppe, Möbel, Haustechnik, IFC-Geometrie.

Quellen: ADR [0061](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0061-generic-object-supports-primitives-and-asset-references-in-mvp.md), [0085](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0085-mvp-generic-objects-cannot-host-subblocks.md)–[0097](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0097-mvp-generic-object-rotation-is-stored-as-quaternion.md) · Beispiel: [`fixtures/valid-generic-object-asset-reference`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-generic-object-asset-reference)

### 1.7 Zurückgestellte Werkzeuge

| Werkzeug | Warum später | Ersatz im MVP | ADR |
| --- | --- | --- | --- |
| Dach | Neigungen, Traufen, Entwässerung, Aufbauten, Öffnungen | Decke oder importiertes Objekt | [0101](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0101-mvp-defers-dedicated-roof-object-type.md) |
| Dachfenster | Braucht den Dach-Typ | – | folgt aus 0101 |
| Treppe | Podeste, Geländer, Kopfhöhe, Geschosskopplung, Normprüfung | Importiertes Objekt oder Grundkörper | [0102](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0102-mvp-defers-dedicated-stair-object-type.md) |
| Geländer | Pfadverlauf, Pfosten, Füllungen, Anbindung an Treppe oder Kante | Balken, Stützen, Objekt | [0103](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0103-mvp-defers-dedicated-railing-and-guard-object-types.md) |
| Vorhangfassade | Raster, Paneele, Pfosten und Riegel | Wand mit Fenstern | [0104](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0104-mvp-defers-curtain-wall-systems.md) |
| Haustechnik (MEP) | Systeme, Anschlüsse, Fließrichtung, Kollisionen | Objekt als Platzhalter | [0105](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0105-mvp-defers-typed-mep-objects.md) |
| Räume / Zonen | Raumerkennung, Flächenregeln | – | [0100](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0100-mvp-spaces-are-not-first-class-3d-objects.md) |
| Arrays / Instanzen | Gemeinsame Bearbeitung, Overrides | Kopien als einzelne Objekte | [0099](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0099-mvp-repeated-objects-are-separate-records.md) |

### 1.8 2D-Werkzeuge (Annotationen)

- 2D gehört **nicht zum 3D-Modell**, sondern immer zu **genau einer Ansicht (View)**. Die Dateien liegen in `views/<view-id>/annotations/`.
- Beschlossen ist ein **schmales Set**, kein vollständiges 2D-CAD.
- Von Hand gezeichnete und per Workflow erzeugte Annotationen haben **dasselbe Format**.
- Ändert sich ein Bauteil, wird die zugehörige Annotation als **„stale“** (veraltet) oder **„orphaned“** (verwaist) markiert, nicht gelöscht. Das ergibt eine Warnung, blockiert aber keinen Commit.

| Werkzeug | Stand |
| --- | --- |
| Bemaßung, Text, Linie, Polylinie, Schraffur/Füllung | Beschlossen. Der Kernel liest Annotationen nur allgemein (`annotationType` ist frei) und prüft die Bezüge, nicht den Inhalt. |
| Kreis | Offen (nicht in ADR 0107 genannt) |
| Raumstempel | Später (braucht Räume) |

**Ansichten (Views)** – Grundriss, Schnitt, Ansicht, 3D – sind selbst Dateien: `views/<view-id>/view.json` mit Typ, Geschossen, sichtbaren Objekten und Darstellungsstil. Die **Planlinien werden immer aus dem 3D-Modell berechnet** und nicht gespeichert.

**View Overrides** ändern die Darstellung in einer View: Stift, Farbe, Füllung, Linienart, Sichtbarkeit. ⚠ Widerspruch in den ADRs: [0006](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0006-generated-view-geometry-is-not-directly-editable.md) schließt *geometrische* Overrides aus dem MVP aus, [0114](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0114-mvp-view-overrides-support-graphical-and-limited-geometric-overrides.md) erlaubt eingeschränkte.

Pläne/Layouts, Bauteillisten und PDF-Export kommen **später**.

Quellen: ADR [0106](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0106-annotations-and-dimensions-are-separate-from-3d-objects.md)–[0126](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0126-mvp-defers-schedule-and-quantity-table-records.md) · Beispiel: [`fixtures/valid-view-documentation`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-view-documentation/views/view-ground-plan)

### 1.9 Einstellungen (CAD-Attribute)

- **Was:** Layer, Materialien, Aufbauten (mehrschichtige Bauteile), Stifte, Schraffuren, Profile, Einheiten.
- **Gespeichert** gruppiert pro Art: `cad/layers.json`, `cad/materials.json`, `cad/assemblies.json` usw. Jeder Eintrag hat eine eigene ID, und die Bauteile verweisen darauf (`materialRef`, `assemblyRef`).
- **Stand:** Beschlossen, nicht gebaut. Den `cad/`-Ordner gibt es im Prototyp noch nicht, und Verweise werden nicht aufgelöst.

Quellen: ADR [0011](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0011-mvp-stores-cad-attributes-in-grouped-project-records.md) · Leere Stubs: [`dokumentation/cadagent/settings/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/settings)

---

## 2. Text-basiertes Speichern

### Grundidee

Ein Projekt ist ein **Ordner aus kleinen JSON-Dateien** (Herkunftsprotokoll als JSON Lines) – eine einzige Quelle der Wahrheit. Daraus folgt:

- **Git** kann jedes Bauteil einzeln versionieren und vergleichen.
- Die **KI** kann das Projekt lesen und gezielt ändern.
- **Diffs** zeigen „Wand geändert“ statt „Binärdatei geändert“.

Das ursprüngliche Speichermodell kennt **drei Formen**:

| Form | Zweck | Stand |
| --- | --- | --- |
| **Entpackt** – Git-Ordner | Arbeiten, Versionierung, Team | Beschlossen |
| **Gepackt** – `.cadagent`-Datei | Mailen, Archivieren | Nur Idee, in keinem ADR aufgegriffen |
| **Export** – IFC / DWG / STEP | Austausch, verlustbehaftet, nie ein zweites Speichern | Später ([0129](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0129-mvp-defers-first-class-ifc-exchange.md)) |

### Ordnerstruktur

```text
projekt/                                = Git-Repository
├── project.json                        Manifest: ID, Name, Schema-Version           Prototyp
├── storeys.json                        Geschosse mit Höhenlage                      Prototyp
├── objects/
│   └── wall-001/                       Ordnername = stabile ID
│       ├── object.json                 Wand (Block)                                 Prototyp
│       ├── window-001.json             Fenster (Subblock, liegt beim Host)          Prototyp
│       └── door-001.json               Tür (Subblock)                               Prototyp
├── assets/
│   └── asset-chair-001/
│       ├── asset.json                  Metadaten: Originalname, Format, Hash        Prototyp
│       └── source.glb                  Original-Importdatei                         Beschlossen
├── views/
│   └── view-ground-plan/
│       ├── view.json                   Ansicht: Typ, Geschosse, Darstellung         Prototyp
│       ├── annotations/*.json          Bemaßungen, Texte …                          Prototyp
│       └── overrides/*.json            Darstellungs-Überschreibungen                Prototyp
├── cad/*.json                          Layer, Materialien, Aufbauten, Stifte …      Beschlossen
├── workflows/<id>/workflow.json        Node-Workflow-Graphen                        Beschlossen
├── provenance.jsonl                    Herkunftsprotokoll, eine Zeile pro Aktion    Prototyp
└── .cache/                             Berechnetes – nicht in Git                   Beschlossen
```

### Aufbau jeder Bauteil-Datei

| Feld | Bedeutung |
| --- | --- |
| `id` | Stabile, typ-präfixierte ID (`wall-001`). Ändert sich nie, auch nicht beim Umbenennen. |
| `recordSchemaVersion` | Formatversion, damit spätere Formatänderungen migriert werden können |
| `type` | Werkzeug/Objekttyp (`wall`, `window` …) |
| `role` | `block` oder `subblock` – getrennt vom Typ, wird geprüft |
| `name` | Anzeigename, frei änderbar |
| `references` | Benannte Beziehungen: `baseStorey`, `topStorey`, `hostRef`, `assetRef` … |
| `placement` | Lage mit Angabe des Koordinatensystems (`project` oder `host`) |
| `parameters` | Typ-spezifische Parameter (Höhe, Dicke, Öffnung …) |

### Regeln

- **Ein Bauteil = eine Datei.** Das hält Git-Diffs und das Zusammenführen sauber.
- **Ordner = Ordnung, nicht Wahrheit.** Dass ein Fenster in der Wand sitzt, steht im JSON (`hostRef`). Der Ordner macht es nur sichtbar.
- **Geschosse sind Verweise, keine Ordner.** Ein Bauteil gehört keinem Geschoss, es bezieht sich darauf.
- **Was nie gespeichert wird:** 3D-Körper, Wandschichten, Öffnungslöcher, Meshes, Planlinien, Mengen und Weltkoordinaten. Alles das wird aus den Parametern berechnet und im `.cache/` gepuffert. Der Cache-Schlüssel ist die ID plus ein Hash der Eingaben.

> **Unterschied zur Ursprungsidee:** Ursprünglich war das Modell geschossweise geordnet (`model/eg/blocks/<uuid>/block.json`, dazu 2D unter `model/eg/draft/`) und arbeitete mit UUIDs. Heute liegen alle Bauteile flach unter `objects/<id>/`, 2D gehört zu den Views, und IDs sind lesbar (`wall-001`).

Quellen: [`dokumentation/cadagent/git/ordnerstruktur.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/ordnerstruktur.md), [`spechermodell.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/spechermodell.md), [`verbindungen.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/verbindungen.md) · ADR [0007](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0007-project-entity-identity-is-decoupled-from-project-record-shape.md)–[0011](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0011-mvp-stores-cad-attributes-in-grouped-project-records.md), [0043](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0043-3d-object-records-use-a-common-envelope.md)–[0059](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0059-object-type-schemas-live-in-application-code-for-mvp.md), [0063](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0063-geometry-cache-keys-include-object-id-and-input-hash.md), [0087](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0087-mvp-imported-assets-are-committed-project-data.md)–[0092](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0092-mvp-imported-asset-conversions-are-derived-caches.md), [0127](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0127-mvp-quantities-are-derived-not-stored-on-objects.md) · Alle Beispiele: [`fixtures/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures) · Konventionen: [`README.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/README.md)

---

## 3. Git-Verbindung

### Grundidee

Jedes Projekt **ist** ein Git-Repository. Dieselben stabilen IDs, mit denen die KI Bauteile anspricht, nutzt Git, um sie über die Historie zu verfolgen. In der App sieht der Nutzer keine Dateien, sondern **Bauteile**: „Fenster window-001 erstellt“ statt „Datei hinzugefügt“.

### CAD-Agent-Begriffe und Git

| CAD Agent | Git | Erklärung |
| --- | --- | --- |
| **Save** | – (nur Dateien schreiben) | Manuell oder im Intervall. **Kein** Commit. |
| **Working Changes** | ungespeicherte Änderungen (`git status`) | Angezeigt als Liste von Bauteilen, nicht von Dateien |
| **Change Entry** | eine Zeile im Diff | „Wand wall-001 geändert“; der Dateipfad ist nur ein technisches Detail |
| **Model Commit** | `git commit` | Speichert zusätzlich eine Zusammenfassung der Warnungen (z. B. veraltete Bemaßungen) |
| **Model Branch** | `git branch` (1:1) | Varianten parallel entwickeln |
| **Provenance Log** | Datei `provenance.jsonl` im Repo | Wer oder was (Nutzer, KI, Workflow, Import) hat welches Bauteil erzeugt oder geändert. Wird mit committet. |

### Ablauf

```mermaid
flowchart LR
    edit["Modell bearbeiten<br/>Nutzer, KI oder Workflow"] --> check["Project Kernel<br/>prüft die Änderung"]
    check -->|gültig| save["Save<br/>Dateien auf Platte"]
    check -->|ungültig| block["blockiert"]
    save --> wc["Working Changes<br/>Liste der Change Entries"]
    wc --> commit["Model Commit<br/>= Git-Commit"]
    commit --> branch["Model Branch<br/>= Git-Branch"]
    branch -.->|"vergleichen, einzelne<br/>Änderungen übernehmen"| other["anderer Model Branch"]
```

### Umfang im MVP

- **Drin:** lokale Branches anlegen, wechseln und visuell vergleichen; einzelne Änderungen aus einem anderen Branch übernehmen.
- **Nicht drin:** Push/Pull, gemeinsame Remotes, Rechte, echtes Mergen mit Konfliktlösung.
- **Bei Vorschlägen:** Ein Fenster kann erst angenommen werden, wenn über seine Wand entschieden ist (Abhängigkeitsreihenfolge).
- **Provenance:** Bei KI-Aktionen werden der Auftrag und das strukturierte Ergebnis protokolliert. Ask-Mode-Fragen landen nicht im Projekt, der Chatverlauf bleibt lokal.

### Stand

Git selbst ist **noch nicht angebunden**. Gebaut ist der Baustein für die spätere Working-Changes-Ansicht: `cad-agent-kernel summarize` vergleicht zwei Projektordner und listet die Änderungen pro Bauteil auf. Der folgende Ausgabetext ist in einem Test festgehalten:

```text
Change Summary
- Updated 3D Object wall-001
  status: valid
  records: objects/wall-001/object.json -> objects/wall-001/object.json
- Created 3D Object door-001 hosted by wall-001
  status: valid
  records: <none> -> objects/wall-001/door-001.json
- Created 3D Object window-001 hosted by wall-001
  status: valid
  records: <none> -> objects/wall-001/window-001.json
```

Quellen: ADR [0001](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0001-model-branches-map-to-git-branches.md)–[0003](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0003-change-proposals-enforce-host-dependency-order.md), [0013](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0013-ai-commands-record-provenance.md)–[0018](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0018-ask-mode-is-not-written-to-project-provenance.md), [0028](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0028-chat-history-is-user-local-by-default.md), [0030](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0030-mvp-is-local-first-without-remote-collaboration.md), [0031](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0031-mvp-compares-local-branches-without-full-merge-resolution.md), [0115](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0115-related-view-documentation-is-marked-stale-not-auto-deleted.md)–[0118](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0118-validation-warning-summaries-live-only-in-model-commit-metadata.md) · Code: [`change_summary.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/change_summary.rs) · Leere Stubs: [`dokumentation/cadagent/git/git.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/git.md), [`löschverhalten.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/löschverhalten.md)

---

## 4. Node Workflow

### Grundidee

Die **Grasshopper-Ebene** von CAD Agent: Statt von Hand zu zeichnen, baut man eine **Kette aus Operations-Nodes**. Der Ausgang eines Nodes ist der Eingang des nächsten. Der Graph ist **immer sichtbar und editierbar** und auch ohne KI baubar.

- **KI-gestützt:** „Schneide diese Fläche in 12 Lamellen mit 3 cm Stärke“ – die KI baut den Graphen als Beispiel, der Nutzer passt ihn an.
- **Manuell:** Den Graphen selbst bauen, genau wie in Grasshopper.

### Zwei Arten – eine Engine

| Art | `kind` | Wofür |
| --- | --- | --- |
| **3D Geometry Workflow** | `3d_geometry` | Freie Formfindung: Kurve → Loft → Contour → Extrude, Fassadenraster, Lamellen |
| **Technical Workflow** | `technical` | Wiederholbare Produktionsaufgaben: viele Bauteile ändern, automatisch bemaßen und beschriften, Plandarstellung, PDF-Import und -Export |

Beide Arten nutzen dieselbe Leinwand und dasselbe Textformat und unterscheiden sich nur in den verfügbaren Nodes. Bemaßen ist einfach ein anderer Node-Typ als Loft.

### Nodes

- **Zwei Node-Typen:**
  - **Mechanisch:** deterministisch. Gleicher Input ergibt gleichen Output; für Maße, Geometrie, Filter und Export.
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

- **Speichern:** Ein Graph liegt in `workflows/<workflow-id>/workflow.json`. Ein **Lauf** wird nur im Provenance Log festgehalten.
- **Ergebnisse** sind normale, editierbare Bauteile mit einem Herkunftsverweis auf den Workflow (*Workflow Output Link*).
- **Kein automatisches Neuberechnen:** Wer den Graphen ändert, muss ihn bewusst neu ausführen.
- **Neu ausführen:** Frühere Ergebnisse werden aktualisiert, wenn die Verknüpfung noch eindeutig ist; sonst entstehen neue Bauteile.
- **Von Hand geändert:**
  - Wer die *Geometrie* eines Ergebnisses ändert (auch durch Skalieren), macht es zu einem **Diverged Workflow Output**. Es wird nie automatisch überschrieben; der Nutzer entscheidet.
  - **Verschieben und Drehen** brechen die Verknüpfung nicht.
- **Technical Workflows** aktualisieren nur klar generierte Dinge (Bemaßungen, Beschriftungen). Von Hand bearbeitete Annotationen sind geschützt.

### Stand und Widersprüche

- **Nichts davon ist implementiert.**
- ⚠ **Neuberechnung:** In der Ursprungsidee rechnet sich die Kette bei Parameteränderung automatisch neu; ADR 0035 sagt für das MVP: nicht automatisch.
- ⚠ **Erweiterung:** In der Ursprungsidee sind Custom Nodes der Erweiterungsmechanismus *statt* Plugins; die Zielarchitektur hat einen eigenen Plugin Manager.

Quellen: [`dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/node-flow/CADAgent_Node-Workflow-System.md) (ausführlichste Beschreibung) · ADR [0012](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0012-mvp-workflow-results-are-normal-entities-with-provenance.md), [0032](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0032-node-workflow-definitions-use-one-graph-schema-with-kind.md)–[0041](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0041-technical-workflow-annotation-outputs-are-editable-annotation-objects.md), [0120](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0120-generated-and-manual-annotations-share-one-schema.md), [0121](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0121-technical-workflow-reruns-protect-manually-edited-annotations.md)

---

## 5. Domänensprache

Die Fachbegriffe sind **englisch und fest definiert**. Sie sollten so bleiben, auch in deutschen Texten, damit Menschen, KI und Code dieselben Wörter benutzen. [`CONTEXT.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/CONTEXT.md) ist die maßgebliche Quelle und nennt zu jedem Begriff auch die Synonyme, die man **vermeiden** soll (z. B. *Storey* statt „Floor“ oder „Level“).

**Projekt und Speicherung**

| Begriff | Bedeutung |
| --- | --- |
| Project Entity | Alles mit stabiler Identität: Geschoss, Bauteil, View, Material, Workflow |
| Project Record | Die gespeicherte Textform einer Entity (Datei, Ordner oder Eintrag) |
| Addressable / Non-Addressable | Hat eine eigene stabile ID – oder ist nur ein berechnetes Detail eines Besitzers |
| Promotion | Ein Detail (z. B. eine Wandschicht) zu einer eigenen Entity machen – nach dem MVP |

**3D-Modell**

| Begriff | Bedeutung |
| --- | --- |
| 3D Object | Bauteil mit 3D-Darstellung |
| Block / Subblock | Steht allein (Wand) / existiert nur im Host (Fenster) |
| Object Component | Inneres Detail ohne eigene ID: Wandschicht, Rahmen, Glas, Loch |
| Architectural Rule | Fachregel, welche Rollen und Beziehungen gültig sind |
| Storey | Geschoss |
| Base / Top Storey Reference | Bezug der Unter- bzw. Oberkante auf ein Geschoss (mit Versatz) |
| Hosting Relationship | Block gibt einem Subblock Platz und Kontext |
| Dependency / Organizing Relationship | „hängt fachlich ab von“ / „ist nur einsortiert unter“ |
| CAD Attribute | Wiederverwendbare Einstellung: Layer, Material, Aufbau, Stift, Schraffur, Profil, Einheit |

**Ansichten und 2D**

| Begriff | Bedeutung |
| --- | --- |
| View | Grundriss, Schnitt, Ansicht oder 3D-Ansicht |
| Generated View Geometry | Aus 3D berechnete Planlinien und Füllungen – nicht direkt editierbar |
| Annotation Object | Bemaßung, Text, Schraffur, Linie – gehört zu einer View |
| View Override (Graphical / Geometric) | Ändert nur die Darstellung in einer View, nie das Bauteil |

**Git und Änderungen**

| Begriff | Bedeutung |
| --- | --- |
| Save | Auf Platte schreiben – kein Commit |
| Working Changes | Noch nicht committete Änderungen |
| Change Entry | Eine Änderung, benannt nach dem Bauteil, nicht nach der Datei |
| Change Proposal | Vorgeschlagene Änderungen, bevor sie Working Changes werden |
| Model Commit / Model Branch | Git-Commit / Git-Branch aus Modellsicht |

**KI**

| Begriff | Bedeutung |
| --- | --- |
| AI Interaction Mode | Berechtigungsstufe: **Ask** (nur antworten), **Approval** (vorschlagen, Nutzer gibt frei), **Full Access** (direkt ändern) |
| AI Change Set | Ein KI-Vorschlag, als Ganzes oder pro Eintrag annehmbar oder ablehnbar |
| AI Repair Attempt | Genau ein automatischer Reparaturversuch nach fehlgeschlagener Prüfung |

**Workflows und Herkunft**

| Begriff | Bedeutung |
| --- | --- |
| Node Workflow | Sichtbarer, editierbarer Operations-Graph (3D Geometry oder Technical) |
| Provenance Reference / Log | Verweis auf den Ursprung / das Protokoll aller ändernden Aktionen |
| Workflow Output Link | Verknüpfung Ergebnis ↔ Workflow für das erneute Ausführen |
| Diverged Workflow Output | Ergebnis, das von Hand geändert wurde und nicht mehr überschrieben wird |

---

## 6. Zielarchitektur

Beschlossen, aber bis auf den Project Kernel **nicht gebaut**. Grün markiert: das, was es schon gibt.

```mermaid
flowchart TB
    user(["CAD/BIM-Nutzer"])
    dev(["Plugin-Entwickler"])

    subgraph desktop["Desktop Application – Tauri"]
        ui["UI Shell<br/>React + TypeScript"]
        orch["Application Orchestrator<br/>Rust"]
        kernel["Project Kernel<br/>Rust – einzige Stelle, die<br/>Records liest und prüft"]
        ai["AI Orchestrator<br/>Rust"]
        gitint["Git Integration<br/>Rust"]
        plug["Plugin Manager<br/>Rust"]
        geo["Geometry and Rendering<br/>Rust + React/TS"]
    end

    ws[("Project Workspace<br/>Ordner mit JSON/JSONL<br/>= Git-Repo")]
    gitext{{"Git – extern"}}
    llm{{"KI-Anbieter – extern"}}

    user --> ui
    dev -.-> plug
    ui <-->|Tauri IPC| orch
    orch --> kernel
    orch --> ai
    orch --> gitint
    orch --> plug
    orch --> geo
    ai -->|Änderungen prüfen lassen| kernel
    gitint -->|Änderungen prüfen lassen| kernel
    plug -->|Änderungen prüfen lassen| kernel
    geo -->|holt geprüfte Daten| kernel
    geo -->|Anzeige-Geometrie| ui
    kernel <-->|lesen / schreiben| ws
    gitint --> ws
    gitint --> gitext
    ai <--> llm

    classDef built fill:#c8e6c9,stroke:#2e7d32,color:#000
    class kernel,ws built
```

| Baustein | Aufgabe |
| --- | --- |
| **UI Shell** | Zeigt die CAD-Oberfläche und schickt grobe Absichten („Wand verschieben“) an den Rust-Kern |
| **Application Orchestrator** | Koordiniert alle Bausteine; interpretiert selbst keine Projektdaten |
| **Project Kernel** | **Wichtigster Baustein.** Einzige Stelle, die Projektdateien liest, prüft und ändert |
| **AI Orchestrator** | Baut KI-Anfragen, wertet strukturierte Antworten aus, leitet Änderungen durch den Kernel |
| **Git Integration** | Branches, Working Changes, Historie, Commits |
| **Plugin Manager** | Findet und koordiniert Plugins. Das Plugin-Modell ist noch offen. |
| **Geometry and Rendering** | Berechnet Anzeige-Geometrie aus geprüften Daten. Später mit exaktem CAD-Kern (OpenCascade) und three.js/WebGPU – beides offen. |

**Grundregel:** UI, KI, Git, Plugins und Importe ändern das Modell **nur über den Project Kernel**. So gibt es nur eine Definition davon, was ein gültiges Projekt ist.

### KI-Änderungsablauf

Auch im Full Access Mode darf die KI die Prüfung nicht umgehen; nur die Freigabe durch den Nutzer entfällt.

```mermaid
flowchart TD
    cmd["Nutzer gibt KI-Auftrag"] --> mode{"AI Interaction Mode"}
    mode -->|Ask| answer["Nur Antwort,<br/>keine Änderung"]
    mode -->|"Approval / Full Access"| entries["KI liefert Change Entries"]
    entries --> v1["Project Kernel prüft"]
    v1 -->|ungültig| repair["1 AI Repair Attempt"]
    repair --> v2["Project Kernel prüft erneut"]
    v2 -->|ungültig| blocked["Eintrag bleibt blockiert"]
    v1 -->|gültig| which{"Modus"}
    v2 -->|gültig| which
    which -->|Approval| review["AI Change Set anzeigen"]
    review -->|angenommen| wc["Working Changes"]
    review -->|abgelehnt| drop["verworfen"]
    which -->|Full Access| wc
    wc --> log["Provenance Log"]
```

Quellen: [`docs/2026-09-10-cad-agent-introduction.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/2026-09-10-cad-agent-introduction.md) (beste Gesamtübersicht) · [`target-application-architecture-proposal.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/target-application-architecture-proposal.md) · C4-Modell: [`workspace.dsl`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/c4-architecture/workspace.dsl) · ADR [0019](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0019-full-access-mode-applies-directly-with-reviewable-summary.md), [0023](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0023-all-model-change-paths-use-the-same-validation-rules.md)–[0027](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0027-ai-provenance-stores-structured-results-not-raw-responses.md), [0131](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0131-project-kernel-prototype-starts-in-rust-without-native-cad-kernel-dependencies.md) · Ursprungsidee: [`CADAgent_Projektanweisung.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/ideas/CADAgent_Projektanweisung.md)

---

## 7. Der Code als Flowchart

Der einzige lauffähige Code ist ein Rust-Workspace aus zwei Teilen:

- [`crates/project-kernel`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/crates/project-kernel/src): die Bibliothek, ca. 3.400 Zeilen. Einzige Abhängigkeit ist `serde_json`.
- [`crates/cad-agent-kernel`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/cad-agent-kernel/src/main.rs): ein kleines Kommandozeilen-Programm (CLI) mit 183 Zeilen.

Dazu kommen 99 Tests und 14 Testprojekte.

### Überblick: Wer ruft was auf

```mermaid
flowchart TD
    subgraph cli["CLI – cad-agent-kernel/src/main.rs"]
        cmdV["Befehl: validate PROJEKTORDNER"]
        cmdS["Befehl: summarize VORHER NACHHER"]
    end

    subgraph lib["Bibliothek – project-kernel/src"]
        load["load_project<br/>representation.rs"]
        snap[("ProjectSnapshot<br/>alle Dateien + ProjectIndex")]
        val["validate_project<br/>validation.rs"]
        sum["summarize_project_change<br/>change_summary.rs"]
        der["derive_project_outputs<br/>derivation.rs"]
    end

    report["ValidationReport<br/>Fehler + Warnungen"]
    changes["ChangeSummary<br/>Liste der Change Entries"]
    outs["DerivedProjectOutputs<br/>Hüllquader, Mengen, View-Infos"]
    outV["Konsole: Validation succeeded / failed<br/>Exit-Code 0 = ok, 1 = ungültig, 2 = Fehler"]
    outS["Konsole: Change Summary"]

    cmdV --> load
    cmdS -->|"zweimal: vorher + nachher"| load
    load --> snap
    snap --> val
    val --> report
    report --> outV
    snap --> sum
    sum -->|"prüft beide Stände"| val
    sum --> changes
    changes --> outS
    snap -.->|"nur von Tests genutzt"| der
    der --> outs
```

### Innenleben: Laden und Prüfen

```mermaid
flowchart LR
    subgraph L["load_project – Laden"]
        direction TB
        l1["Ist es ein Ordner?"] --> l2["alle Dateien einsammeln<br/>und nach Pfad sortieren"]
        l2 --> l3["nach Art einlesen:<br/>project, storeys, assets, objects,<br/>views, annotations, overrides, provenance"]
        l3 --> l4["ProjectIndex bauen:<br/>IDs, Pfade, Verweise,<br/>Hosting, Geschosse, View-Bezüge"]
    end

    subgraph V["validate_project – Prüfen"]
        direction TB
        v1["Pflichtdateien da?<br/>project.json, storeys.json,<br/>mind. 1 Bauteil"] --> v2["JSON lesbar?<br/>Schema-Version gültig?"]
        v2 --> v3["Projekt, Geschosse, Assets"]
        v3 --> v4["Bauteile: Typ, Rolle, Geschossbezug,<br/>Host, Öffnung passt in Wand,<br/>Dicke ODER Aufbau"]
        v4 --> v5["Views, Annotationen, Overrides"]
        v5 --> v6["Warnungen: veraltete<br/>oder verwaiste Doku"]
        v6 --> v7["doppelte IDs?"]
    end

    l4 --> snap[("ProjectSnapshot")]
    snap --> v1
```

### Die Dateien

| Datei | Zeilen | Aufgabe |
| --- | --- | --- |
| [`lib.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/lib.rs) | 45 | Öffentliche Schnittstelle: legt fest, was von außen nutzbar ist |
| [`representation.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/representation.rs) | 1.162 | Projektordner laden → `ProjectSnapshot` + `ProjectIndex` |
| [`validation.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/validation.rs) | 1.060 | Alle Prüfregeln → `ValidationReport` mit Fehlern und Warnungen |
| [`derivation.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/derivation.rs) | 776 | Hüllquader, Mengen, View-Infos, Cache-Schlüssel |
| [`change_summary.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/change_summary.rs) | 331 | Zwei Stände vergleichen → Change Entries |
| [`numerical_interpretation.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/numerical_interpretation.rs) | 36 | Gemeinsame Zahlenauswertung |
| [`main.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/cad-agent-kernel/src/main.rs) | 183 | CLI: Argumente lesen, Kernel aufrufen, Ergebnis ausgeben |
| [`tests/support/project_fixture.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/tests/support/project_fixture.rs) | 66 | Test-Hilfe: baut temporäre Projektordner |

### Was der Code noch nicht kann

- **Nicht speichern und nicht ändern:** Der Kernel ist nur lesend.
- **Ein leeres Projekt gilt als ungültig**, weil mindestens ein Bauteil Pflicht ist.
- **Keine echte Geometrie:** nur Hüllquader, keine Körper und keine Planlinien.
- **Nicht ausgewertet** werden CAD-Attribute (`cad/`), Workflows und der Inhalt des Provenance Log.
- **Vergleich nur über den Text:** Eine reine Formatierungsänderung zählt schon als „Updated“.

Ausführen (Rust muss installiert sein):

```sh
cargo test --workspace
cargo run -p cad-agent-kernel -- validate fixtures/minimal-valid-project
cargo run -p cad-agent-kernel -- summarize fixtures/minimal-valid-project fixtures/valid-wall-hosted-opening
```

Quellen: [`README.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/README.md) · [`project-kernel-prototype.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/project-kernel-prototype.md) · Schwächen: [`next-phase-repository-assessment.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/next-phase-repository-assessment.md) · Lernmaterial zum Kernel: [`docs/teaching/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/docs/teaching)

---

## 8. Für das neue Repo

| Was | Aktion |
| --- | --- |
| `CONTEXT.md`, `crates/`, `tests/support/`, `fixtures/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | **1:1 übernehmen** |
| Diese `Projekt.md` | Als Ausgangspunkt für die neue Doku übernehmen |
| ADRs, deutsche Ursprungsdokumente, Architektur-Doku | **Nicht kopieren.** Bei Bedarf über die Links oben nachlesen und verdichtet neu schreiben. |
| `.agents/skills/`, `skills-lock.json`, `docs/c4-architecture/`, `.github/workflows/`, `docs/agents/` | **Im alten Repo lassen** (Prozess-Tooling) |
