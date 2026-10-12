# Fenster (`window`) und Tür (`door`)

**Rolle:** Subblock (in einer [Wand](wand.md)) · **Priorität:** 1 · **Stand:** Prototyp

- **Gehören immer zu einer Wand.** Die Datei liegt im Ordner der Wand, und `hostRef` nennt die Wand.
- **Gemeinsamer Teil `opening`:** `centerDistanceAlongHost` (Abstand der Öffnungsmitte vom Wandanfang), `width` und `height`. Mittig zu messen macht Verschieben und symmetrisches Vergrößern einfach.
- **Fenster:** `sillHeight` (Brüstungshöhe). **Verglasung und Rahmen sind im MVP Pflicht** (beschlossen am 12.10.2026, bisher „später“). Felder dafür sind noch nicht festgelegt.
- **Tür:** `thresholdHeight` (Schwellenhöhe). **Aufschlagrichtung und Flügelanzahl sind im MVP Pflicht** (beschlossen am 12.10.2026, bisher „später“). Felder dafür sind noch nicht festgelegt.
- **Nodes:** Die Parameter bilden den Haupt-Node. Dazu gehören auch die Pflicht-Teile als werkzeugspezifische Nodes: Rahmen und Verglasung beim Fenster, Türblatt, Zarge und Aufschlag-Symbol bei der Tür. Optionale Teile wie Fensterbank oder Oberlicht hängen als Ergänzungs-Nodes außen (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#fenster)).
- **Der Kernel prüft:**
  - Der Host ist eine Wand.
  - Breite und Höhe sind größer als 0.
  - Die Öffnung liegt innerhalb der Wandlänge und Wandhöhe.
- **Hinweis statt Sperre (neu, 12.10.2026):** Eine Wandänderung, nach der ein Fenster oder eine Tür nicht mehr in die Wand passt, ist **erlaubt, gibt aber eine Warnung mit Hinweis** (siehe [Fehler und Warnungen](../software-architektur/software-architektur-README.md#fehler-und-warnungen)). Der Nutzer kann ihn einmal bestätigen oder Hinweise in den Einstellungen ganz ausschalten. ADR [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md) (solche Änderungen blockieren) wird angepasst; der Prototyp blockiert noch.
- **Danach** (beschlossen am 12.10.2026):
  - Das Fenster **bleibt genau so, wie es ist**, und wird **mit einer Warnung markiert**, wie eine veraltete Bemaßung. Formwerk verschiebt oder verkleinert es nicht von selbst.
  - Es erscheint in der **Liste der Warnungen**. Der Nutzer behebt es später selbst.
  - Ein **Model Commit ist trotzdem möglich**. Die Warnungen werden in der Zusammenfassung des Commits festgehalten (siehe [Git-Struktur](../git-struktur/git-struktur-README.md#formwerk-begriffe-und-git)).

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

Quellen: ADR [0004](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0004-block-and-subblock-are-rule-defined-roles.md), [0020](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0020-subblock-placement-is-relative-to-host-block.md), [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md), [0069](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0069-wall-hosted-openings-use-axis-distance-and-vertical-offset.md), [0070](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0070-wall-hosted-openings-use-center-distance.md), [0071](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0071-windows-and-doors-share-opening-core-parameters.md) · Beispiel: [`fixtures/valid-wall-hosted-opening`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-wall-hosted-opening/objects/wall-001/)
