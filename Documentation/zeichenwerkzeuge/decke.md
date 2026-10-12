# Decke / Boden (`slab`)

**Rolle:** Block · **Priorität:** 1 · **Stand:** Prototyp (vereinfacht)

- **Beschlossen:** 2D-Umriss (Polygon) plus Dicke.
- **Aussparungen (neu, 12.10.2026):** Löcher und Aussparungen sind im MVP möglich. Man wählt eine Decke aus und zeichnet mit dem Decken-Werkzeug darüber, wie bei ArchiCAD. ADR [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md) (nur ein Außenumriss ohne Löcher) wird angepasst. Eine Aussparung wird als **innerer Umriss in der Datei der Decke** gespeichert. Sie gehört zur Decke und wird mit ihr gelöscht. Soll eine Aussparung später erweitert werden, z. B. mit einer Treppe verknüpft, bekommt sie über die *Promotion bei Bedarf* eine eigene ID (siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)).
- **Dicke** wie bei der [Wand](wand.md): `thickness` (+ `materialRef`) **oder** `assemblyRef`.
- **Bezugsseite** `referenceSide`: legt fest, welche Kante auf der Höhe liegt.
  - `top` / `bottom` / `center`: Oberkante, Unterkante oder Mitte.
  - **Schicht** (neu, 12.10.2026): Die Höhe liegt am **Übergang zwischen zwei Materialien** des Aufbaus, z. B. zwischen Rohdecke und Estrich.
  - **Frei** (neu, 12.10.2026): Die Höhe liegt an einer **frei eingegebenen Stelle innerhalb der Gesamtdicke**, als Zahlenwert.
  - ADR [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) kennt nur die drei Werte oben und wird angepasst. Die Feldnamen sind noch offen.
- **Nodes:** Die Parameter oben bilden den Haupt-Node (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#decke--boden)).
- **Prototyp:** Er rechnet vereinfacht nur mit einem Rechteck aus `size` [Breite, Tiefe].

Quellen: ADR [0073](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0073-mvp-slabs-store-profile-and-thickness-not-explicit-solids.md), [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md), [0079](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0079-mvp-slabs-support-direct-thickness-and-assembly-reference.md), [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) · Beispiel: [`fixtures/valid-thickness-rules`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-thickness-rules/objects/)
