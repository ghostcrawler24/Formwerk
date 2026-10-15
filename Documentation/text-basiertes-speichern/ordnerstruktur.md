# Ordnerstruktur

```text
projekt/                                = Git-Repository
├── project.json                        Manifest: ID, Name, Schema-Version           Prototyp
├── storeys.json                        Geschosse mit Höhenlage                      Prototyp
├── objects/
│   ├── wall-001/                       Ordnername = stabile ID
│   │   ├── object.json                 Wand (Block)                                 Prototyp
│   │   ├── window-001.json             Fenster (Subblock, liegt beim Host)          Prototyp
│   │   ├── door-001.json               Tür (Subblock)                               Prototyp
│   │   └── sash-001.json               tieferer Subblock, flach (hostRef: window)   Beschlossen
│   └── freeform-001/
│       └── object.json                 Freiform: Haupt-Node + Nodes des Graphen     Beschlossen
├── assets/
│   └── asset-chair-001/
│       ├── asset.json                  Metadaten: Originalname, Format, Hash        Prototyp
│       └── source.glb                  Original-Importdatei                         Beschlossen
├── views/
│   └── view-ground-plan/
│       ├── view.json                   Ansicht: Typ, Geschosse, Darstellung         Prototyp
│       ├── annotations/*.json          Bemaßungen, Texte, 2D-Freiformen …           Prototyp
│       └── overrides/*.json            Darstellungs-Überschreibungen                Prototyp
├── saved-views/<id>.json               Ausschnitt, Maßstab, Darstellungs-Kombinationen  Beschlossen
├── layouts/
│   └── layout-01/
│       ├── layout.json                 Format, Plankopf, platzierte Saved Views     Beschlossen
│       └── annotations/*.json          2D-Elemente direkt auf dem Blatt             Beschlossen
├── plansets/<id>.json                  Reihenfolge und Nummerierung der Layouts     Beschlossen
├── cad/
│   ├── *.json                          Layer, Baustoffe, Oberflächen, Schraffur-Muster, Aufbauten, Stifte, Layer-Kombinationen, Plankopf-Vorlagen …  Beschlossen
│   ├── node-templates/                 eigene Node-Vorlagen (Standardvorlagen liefert die App)  Beschlossen
│   └── textures/                       eigene Texturen (Standardtexturen liefert die App)  Beschlossen
├── routines/<id>/routine.json          Routinen (Liste von Schritten)               Später
├── provenance.jsonl                    Herkunftsprotokoll, eine Zeile pro Aktion    Prototyp
└── .cache/                             Berechnetes – nicht in Git                   Beschlossen
```

Wo die einzelnen Teile beschrieben sind:

| Ordner / Datei | Details |
| --- | --- |
| `objects/` | [Zeichenwerkzeuge](../zeichenwerkzeuge/zeichenwerkzeuge-README.md), [Aufbau einer Bauteil-Datei](bauteil-datei.md), [Freier Node-Workflow](../node-flow/node-flow-README.md#freier-node-workflow) |
| `assets/` | [Objekt (`genericObject`)](../zeichenwerkzeuge/objekt.md) |
| `views/` | [2D-Annotationen und Views](../zeichenwerkzeuge/2d-annotationen.md) |
| `saved-views/`, `layouts/`, `plansets/` | [Views, Layouts und Plansets](../plaene/plaene-README.md) |
| `cad/` | [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md) |
| `routines/` | [Routinen](../routinen/routinen-README.md) |
| `provenance.jsonl` | [Git-Struktur](../git-struktur/git-struktur-README.md) |

> **Unterschied zur Ursprungsidee:** Ursprünglich war das Modell geschossweise geordnet (`model/eg/blocks/<uuid>/block.json`, dazu 2D unter `model/eg/draft/`) und arbeitete mit UUIDs. Heute liegen alle Bauteile flach unter `objects/<id>/`, 2D gehört zu den Views, und IDs sind lesbar (`wall-001`).

Quellen: [`dokumentation/cadagent/git/ordnerstruktur.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/ordnerstruktur.md), [`verbindungen.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/verbindungen.md) · Alle Beispiele: [`fixtures/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/) · Konventionen: [`README.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/README.md)
