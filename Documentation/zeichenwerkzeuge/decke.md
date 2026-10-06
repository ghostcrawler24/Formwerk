# Decke / Boden (`slab`)

**Rolle:** Block · **Stand:** Prototyp (vereinfacht)

- **Beschlossen:** 2D-Umriss (Polygon) plus Dicke. Im MVP nur ein Außenumriss, ohne Löcher oder Aussparungen.
- **Dicke** wie bei der [Wand](wand.md): `thickness` (+ `materialRef`) **oder** `assemblyRef`.
- **Bezugsseite** `referenceSide` (`top` / `bottom` / `center`), damit klar ist, ob die Oberkante oder die Unterkante auf der Höhe liegt.
- **Prototyp:** Er rechnet vereinfacht nur mit einem Rechteck aus `size` [Breite, Tiefe].
- Dient im MVP auch als **Ersatz für einfache Dächer** (siehe [Zurückgestellte Werkzeuge](zurueckgestellt.md)).

Quellen: ADR [0073](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0073-mvp-slabs-store-profile-and-thickness-not-explicit-solids.md), [0074](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0074-mvp-slabs-use-one-outer-profile-without-holes.md), [0079](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0079-mvp-slabs-support-direct-thickness-and-assembly-reference.md), [0080](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0080-mvp-slabs-use-explicit-vertical-reference-side.md) · Beispiel: [`fixtures/valid-thickness-rules`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-thickness-rules/objects/)
