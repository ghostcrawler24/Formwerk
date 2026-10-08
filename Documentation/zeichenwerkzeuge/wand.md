# Wand (`wall`)

**Rolle:** Block · **Stand:** Prototyp

- **Achse:** gerade Strecke aus zwei Punkten. Eine Polylinien-Wand besteht aus mehreren Wänden; gebogene Wände kommen später.
- **Höhe** und **Dicke**. Die Dicke kommt entweder direkt aus `thickness` (einfache Wand, optional mit `materialRef`) oder aus `assemblyRef` (mehrschichtiger Aufbau) – genau eins von beiden, das prüft der Kernel.
- **Bezugsseite** `referenceSide` (`left` / `right` / `centered`): Sie legt fest, wohin die Dicke von der Achse aus wächst. Beschlossen, vom Kernel aber noch nicht geprüft.
- **Geschoss:** `baseStorey` ist Pflicht, `topStorey` optional. Mit `topStorey` wächst die Wand mit, wenn sich die Geschosshöhe ändert.
- **Node-Ansicht:** Soll eine einzelne Schicht, z. B. die Fassade, geometrisch oder optisch ganz anders aussehen, ergänzt man sie in der [Node-Ansicht](../node-flow/README.md#node-ansicht-eines-bauteils) dieser Wand statt in den Werkzeug-Einstellungen. Neu, noch nicht beschlossen.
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
