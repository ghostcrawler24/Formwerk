# Fenster (`window`) und Tür (`door`)

**Rolle:** Subblock (in einer [Wand](wand.md)) · **Priorität:** 1 · **Stand:** Prototyp (Öffnung); Teile beschlossen am 13.10.2026, nicht gebaut

- **Gehören immer zu einer Wand.** Die Datei liegt im Ordner der Wand, und `hostRef` nennt die Wand.
- **Gemeinsamer Teil `opening`:** `centerDistanceAlongHost` (Abstand der Öffnungsmitte vom Wandanfang), `width` und `height`. Mittig zu messen macht Verschieben und symmetrisches Vergrößern einfach.
- **Einbauposition in der Wandtiefe** (beschlossen am 13.10.2026): Bezug außen, innen, Mitte oder Kernschicht, plus Abstand. Gilt für Fenster und Tür.
- **Teile mit Baustoff:** Rahmen, Glas, Türblatt und Zarge haben jeweils einen [Baustoff](cad-attribute.md#baustoff), der Schnittschraffur und Oberfläche mitbringt.

## Fenster

**Stand:** Beschlossen am 13.10.2026

- **Brüstungshöhe** `sillHeight`, gemessen **ab Wandunterkante**.
- **Rahmen** (Pflicht): Ansichtsbreite, Rahmentiefe, Baustoff. Die Breiten der vier Seiten sind wie in ArchiCAD **gekoppelt oder entkoppelt** einstellbar.
- **Verglasung** (Pflicht): Glasdicke und Baustoff. Ob 2- oder 3-fach verglast, ist vorerst **nur eine Info**; genauer wird es, wenn Zeit bleibt.
- **Flügel** (im MVP): Anzahl, Öffnungsart pro Flügel (fest, Dreh, Drehkipp, Kipp) und Anschlag (links/rechts).
- **Fensterbank:** innen und außen, **jede für sich optional**, mit eigener Ausladung, Dicke und eigenem Baustoff.

## Tür

**Stand:** Beschlossen am 13. und 14.10.2026

- **Schwellenhöhe** `thresholdHeight`.
- **Im MVP:** nur **einflügelige Drehflügeltüren**. Zweiflügelige, Schiebe- und Falttüren kommen später.
- **Aufschlagrichtung** aus zwei Angaben, zusammen 4 Varianten:
  - **Bandseite:** links oder rechts.
  - **Aufschlagseite:** zu welcher Wandseite die Tür aufgeht. In einer Außenwand heißt das **innen/außen**, in einer Innenwand **Seite A/B**, im Plan mit einem Pfeil angezeigt. Gespeichert wird beides gleich, als Wandseite.
  - Im Plan gibt es dafür zwei Knöpfe wie in ArchiCAD: „links/rechts spiegeln“ und „Aufschlag wechseln“.
- **Öffnungswinkel** des Aufschlag-Symbols: frei wählbar, **Standard 90°**.
- **Türblatt:** Dicke (Standard 40 mm) und Baustoff.
- **Zarge:** zwei Arten, jeweils mit Baustoff:
  - **Blockzarge:** Ansichtsbreite und Tiefe frei.
  - **Umfassungszarge:** umgreift die Wand, ihre Tiefe ist automatisch die Wanddicke.

## Prüfung und Wandänderungen

- **Nodes:** Die Parameter bilden den Haupt-Node. Dazu gehören die Pflicht-Teile als werkzeugspezifische Nodes: Rahmen, Verglasung und Flügel beim Fenster, Türblatt, Zarge und Aufschlag-Symbol bei der Tür. Optionale Teile wie Laibung oder Oberlicht hängen als Ergänzungs-Nodes außen (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#fenster)).
- **Der Kernel prüft:**
  - Der Host ist eine Wand.
  - Breite und Höhe sind größer als 0.
  - Die Öffnung liegt innerhalb der Wandlänge und Wandhöhe.
- **Hinweis statt Sperre (neu, 12.10.2026):** Eine Wandänderung, nach der ein Fenster oder eine Tür nicht mehr in die Wand passt, ist **erlaubt, gibt aber eine Warnung mit Hinweis** (siehe [Fehler und Warnungen](../software-architektur/software-architektur-README.md#fehler-und-warnungen)). Der Nutzer kann ihn einmal bestätigen oder Hinweise in den Einstellungen ganz ausschalten. ADR [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md) (solche Änderungen blockieren) wird angepasst; der Prototyp meldet ein Fenster, das nicht in die Wand passt, noch als Validation Error statt als Warnung (angepasst in M5).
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

## Offen

- **Beim Bauen festzulegen:** Feldnamen für Einbauposition, Rahmen, Verglasung, Flügel, Fensterbank, Aufschlag, Öffnungswinkel, Türblatt und Zarge.

Quellen: ADR [0004](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0004-block-and-subblock-are-rule-defined-roles.md), [0020](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0020-subblock-placement-is-relative-to-host-block.md), [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md), [0069](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0069-wall-hosted-openings-use-axis-distance-and-vertical-offset.md), [0070](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0070-wall-hosted-openings-use-center-distance.md), [0071](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0071-windows-and-doors-share-opening-core-parameters.md) · Beispiel: [`fixtures/valid-wall-hosted-opening`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-wall-hosted-opening/objects/wall-001/)
