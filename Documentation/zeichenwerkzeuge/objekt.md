# Objekt (`genericObject`)

**Rolle:** Block · **Stand:** Prototyp

- **Zwei Arten** (`parameters.kind`):
  - `primitive`: Grundkörper, z. B. eine Box mit `size`.
  - `assetReference`: ein importiertes 3D-Modell, z. B. ein Stuhl als `.glb`.
- **Importierte Dateien** liegen unter `assets/<asset-id>/` mit einer `asset.json` (Originalname, Format, Inhalts-Hash). Gleiche Dateien werden über den Hash erkannt und nur einmal gespeichert. Meshes stehen **nie** direkt im JSON (siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)).
- **Skalierung** pro Achse, **Drehung** in vollem 3D (als Quaternion gespeichert), ein Material-Override für das ganze Objekt.
- Kann **keine** Fenster o. ä. aufnehmen.
- **Platzhalter** für alles, was es noch nicht als eigenen Typ gibt: Treppe, Möbel, Haustechnik, IFC-Geometrie (siehe [Zurückgestellte Werkzeuge](zurueckgestellt.md)).

Quellen: ADR [0061](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0061-generic-object-supports-primitives-and-asset-references-in-mvp.md), [0085](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0085-mvp-generic-objects-cannot-host-subblocks.md)–[0097](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0097-mvp-generic-object-rotation-is-stored-as-quaternion.md) · Beispiel: [`fixtures/valid-generic-object-asset-reference`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-generic-object-asset-reference/)
