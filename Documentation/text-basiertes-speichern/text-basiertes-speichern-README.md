# Text-basiertes Speichern

## Grundidee

Ein Projekt ist ein **Ordner aus kleinen JSON-Dateien** (Herkunftsprotokoll als JSON Lines) – eine einzige Quelle der Wahrheit. Daraus folgt:

- **Git** kann jedes Bauteil einzeln versionieren und vergleichen (siehe [Git-Struktur](../git-struktur/README.md)).
- Die **KI** kann das Projekt lesen und gezielt ändern.
- **Diffs** zeigen „Wand geändert“ statt „Binärdatei geändert“.

| Thema | Details |
| --- | --- |
| Welche Datei liegt wo? | [ordnerstruktur.md](ordnerstruktur.md) |
| Welche Felder hat jede Bauteil-Datei? | [bauteil-datei.md](bauteil-datei.md) |

## Drei Formen

Das ursprüngliche Speichermodell kennt **drei Formen**:

| Form | Zweck | Stand |
| --- | --- | --- |
| **Entpackt** – Git-Ordner | Arbeiten, Versionierung, Team | Beschlossen |
| **Gepackt** – `.cadagent`-Datei | Mailen, Archivieren | Nur Idee, in keinem ADR aufgegriffen |
| **Export** – IFC / DWG / STEP | Austausch, verlustbehaftet, nie ein zweites Speichern | Später ([0129](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0129-mvp-defers-first-class-ifc-exchange.md)) |

## Regeln

- **Ein Bauteil = eine Datei.** Das hält Git-Diffs und das Zusammenführen sauber.
- **Ordner = Ordnung, nicht Wahrheit.** Dass ein Fenster in der Wand sitzt, steht im JSON (`hostRef`). Der Ordner macht es nur sichtbar.
- **Geschosse sind Verweise, keine Ordner.** Ein Bauteil gehört keinem Geschoss, es bezieht sich darauf.
- **Was nie gespeichert wird:** 3D-Körper, Wandschichten, Öffnungslöcher, Meshes, Planlinien, Mengen und Weltkoordinaten. Alles das wird aus den Parametern berechnet und im `.cache/` gepuffert. Der Cache-Schlüssel ist die ID plus ein Hash der Eingaben.

Quellen: [`dokumentation/cadagent/git/spechermodell.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/spechermodell.md) · ADR [0007](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0007-project-entity-identity-is-decoupled-from-project-record-shape.md)–[0011](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0011-mvp-stores-cad-attributes-in-grouped-project-records.md), [0063](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0063-geometry-cache-keys-include-object-id-and-input-hash.md), [0087](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0087-mvp-imported-assets-are-committed-project-data.md)–[0092](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0092-mvp-imported-asset-conversions-are-derived-caches.md), [0127](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0127-mvp-quantities-are-derived-not-stored-on-objects.md)
