# Objekt (`genericObject`)

**Rolle:** Block · **Priorität:** 2 · **Stand:** Prototyp; als Werkzeug beschlossen am 13.10.2026 für das MVP

- **Eigenes Zeichenwerkzeug** (beschlossen am 13.10.2026): Mit dem Objekt-Werkzeug **platziert und skaliert** man Objekte aus der Bibliothek oder aus einem Import.
- **Zwei Arten** (`parameters.kind`):
  - `assetReference`: ein importiertes 3D-Modell oder Bibliotheksobjekt, z. B. ein Stuhl als `.glb` oder ein Türbeschlag. Welches Asset, steht in `parameters.assetRef`.
  - `primitive`: Grundkörper, z. B. eine Box mit `size`. **Wird durch die [Freiform](freiform.md) ersetzt** (beschlossen am 12.10.2026, ADR 0061 wird angepasst). Der Prototyp kennt `primitive` noch.
- **Importierte Dateien** liegen unter `assets/<asset-id>/` mit einer `asset.json` (Originalname, Format, Inhalts-Hash). Gleiche Dateien werden über den Hash erkannt und nur einmal gespeichert. Meshes stehen **nie** direkt im JSON (siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)).
- **Skalierung** pro Achse, **Drehung** in vollem 3D (als Quaternion gespeichert), ein **Baustoff-Override** für das ganze Objekt (siehe [Baustoff](cad-attribute.md#baustoff)).
- Kann **keine** Fenster o. ä. aufnehmen.
- **Als Node:** Der einfache Node *Objekt* setzt ein Bibliotheksobjekt in einen anderen Node-Tree ein, z. B. einen Beschlag in eine Tür (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#einfache-nodes)).
- **Platzhalter** für alles, was es noch nicht als eigenen Typ gibt: Möbel, Haustechnik, IFC-Geometrie (siehe [Zurückgestellte Werkzeuge](zurueckgestellt.md)).
- **Mitgelieferte Bibliothek** (beschlossen am 21.10.2026, B10): rund **30 Standardobjekte** (Möbel, Sanitär, Küche, Bäume, Personen), anders als in Archicad keine GDL-Objekte, sondern **Freiformen mit Nodes**, also parametrisch über ihre Nodes. Die Bibliothek liefert die App; platziert man ein Objekt daraus, wird es eine Freiform im Projekt (die Nodes kopiert, wie eine [Node-Vorlage](cad-attribute.md#node-vorlagen)). Eigene Objekte kommen per Import (OBJ, glTF) als Objekt mit Asset.
- **Gravitation** beim Platzieren: siehe [Geometriemethoden und Gravitation](zeichenwerkzeuge-README.md#geometriemethoden-und-gravitation).

Quellen: ADR [0061](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0061-generic-object-supports-primitives-and-asset-references-in-mvp.md), [0085](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0085-mvp-generic-objects-cannot-host-subblocks.md)–[0097](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0097-mvp-generic-object-rotation-is-stored-as-quaternion.md) · Beispiel: [`fixtures/valid-generic-object-asset-reference`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-generic-object-asset-reference/)
