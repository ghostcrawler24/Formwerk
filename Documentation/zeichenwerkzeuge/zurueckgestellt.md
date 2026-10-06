# Zurückgestellte Werkzeuge

**Stand:** Später – bewusst aus dem MVP gestrichen.

| Werkzeug | Warum später | Ersatz im MVP | ADR |
| --- | --- | --- | --- |
| Dach | Neigungen, Traufen, Entwässerung, Aufbauten, Öffnungen | [Decke](decke.md) oder importiertes [Objekt](objekt.md) | [0101](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0101-mvp-defers-dedicated-roof-object-type.md) |
| Dachfenster | Braucht den Dach-Typ | – | folgt aus 0101 |
| Treppe | Podeste, Geländer, Kopfhöhe, Geschosskopplung, Normprüfung | Importiertes Objekt oder Grundkörper | [0102](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0102-mvp-defers-dedicated-stair-object-type.md) |
| Geländer | Pfadverlauf, Pfosten, Füllungen, Anbindung an Treppe oder Kante | Balken, Stützen, Objekt | [0103](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0103-mvp-defers-dedicated-railing-and-guard-object-types.md) |
| Vorhangfassade | Raster, Paneele, Pfosten und Riegel | Wand mit Fenstern | [0104](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0104-mvp-defers-curtain-wall-systems.md) |
| Haustechnik (MEP) | Systeme, Anschlüsse, Fließrichtung, Kollisionen | Objekt als Platzhalter | [0105](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0105-mvp-defers-typed-mep-objects.md) |
| Räume / Zonen | Raumerkennung, Flächenregeln | – | [0100](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0100-mvp-spaces-are-not-first-class-3d-objects.md) |
| Arrays / Instanzen | Gemeinsame Bearbeitung, Overrides | Kopien als einzelne Objekte | [0099](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0099-mvp-repeated-objects-are-separate-records.md) |
