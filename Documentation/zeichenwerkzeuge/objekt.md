# Objekt (`genericObject`)

**Rolle:** Block oder, mit *In Block aufnehmen*, Subblock in einem Bauteil · **Priorität:** 2 · **Stand:** Prototyp; als Werkzeug beschlossen am 13.10.2026 für das MVP, Abgrenzung zur Freiform und Bibliothek beschlossen am 23.11.2026 ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)). Der Node *Objekt* kommt mit M11, die Bibliothek und das Werkzeug mit M12.

- **Was ein Objekt ist** (beschlossen am 23.11.2026): ein **importiertes Mesh** (OBJ, glTF …) mit Lage, Drehung und Skalierung, ohne Nodes für seine Form. Was parametrisch ist oder mit der App kommt, ist eine [Freiform](freiform.md). Seit [#552](https://github.com/ghostcrawler24/Formwerk/issues/552) ist sie auch im Code eine eigene Art (`freeform`), und `genericObject` ist nur noch das Objekt.
- **Eigenes Zeichenwerkzeug** (beschlossen am 13.10.2026): Mit dem Objekt-Werkzeug **platziert und skaliert** man Objekte aus der Bibliothek oder aus einem Import.
- **Eine Form** (`parameters.kind`):
  - `assetReference`: ein importiertes 3D-Modell oder Bibliotheksobjekt, z. B. ein Stuhl als `.glb` oder ein Türbeschlag. Welches Asset, steht in `parameters.assetRef`.
  - `primitive`, der Grundkörper des Prototyps, ist seit [#552](https://github.com/ghostcrawler24/Formwerk/issues/552) ein Validation Error: Ein Quader ist eine [Freiform](freiform.md) (beschlossen am 12.10.2026, ADR 0061 wird angepasst). Ein älteres Projekt mit `primitive` stellt Formwerk beim Öffnen auf Freiformen um ([#553](https://github.com/ghostcrawler24/Formwerk/issues/553), siehe [Alte Freiform beim Öffnen](../text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden)).
- **Importierte Dateien** liegen unter `assets/<asset-id>/` mit einer `asset.json` (Originalname, Format, Inhalts-Hash). Gleiche Dateien werden über den Hash erkannt und nur einmal gespeichert. Meshes stehen **nie** direkt im JSON (siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)).
- **Skalierung** pro Achse, **Drehung** in vollem 3D (als Quaternion gespeichert), ein **Baustoff-Override** für das ganze Objekt (siehe [Baustoff](cad-attribute.md#baustoff)).
- Kann **keine** Fenster o. ä. aufnehmen.
- **KI:** Übersicht, `read_component`, `select_by_criteria` und `describe_type` nennen es `genericObject`, getrennt von der [Freiform](freiform.md#ki) ([#554](https://github.com/ghostcrawler24/Formwerk/issues/554)). Befehle zum Anlegen kommen mit dem Werkzeug (M12).
- **Als Node** (M11): Der einfache Node *Objekt* platziert eine vorhandene Freiform oder Datei (aus dem Projekt oder der Bibliothek) in einem anderen Node-Tree, z. B. einen Beschlag in einer Tür (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#einfache-nodes)).
- **Platzhalter** für alles, was es noch nicht als eigenen Typ gibt: Möbel, Haustechnik, IFC-Geometrie (siehe [Zurückgestellte Werkzeuge](zurueckgestellt.md)).
- **Mitgelieferte Bibliothek** (beschlossen am 21.10.2026, B10): rund **30 Standardobjekte** (Möbel, Sanitär, Küche, Bäume, Personen), anders als in Archicad keine GDL-Objekte, sondern **Freiformen mit Nodes**, also parametrisch über ihre Nodes. Die Bibliothek liefert die App; platziert man ein Objekt daraus, wird es eine Freiform im Projekt (die Nodes kopiert). Eigene Objekte kommen per Import (OBJ, glTF) als Objekt mit Asset.

<!-- read_help geplant: Objekt-Werkzeug, Möbel, Bibliothek -->

## Bibliothek

**Stand:** Beschlossen am 23.11.2026 ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)), gebaut mit M12

- **Eine Bibliothek für Freiform-Vorlagen und Objekte:** Die Bibliothek ist ein **Katalog** mit Kategorien, Schlagworten, Vorschaubild und Suche. Sie enthält **Freiform-Vorlagen** (parametrisch, auch die mitgelieferten Standardobjekte) und **Objekte** (importierte Meshes).
- **Drei Ablagen:** mitgeliefert mit der App, im Projekt (versioniert, für das ganze Team) und persönlich über alle Projekte. Platziert wird immer eine **Kopie** im Projekt.
- **Keine Node-Vorlagen:** Ergänzungs-Vorlagen, die man an ein Element hängt, bleiben [Node-Vorlagen](../node-flow/node-flow-README.md#node-vorlagen) unter den CAD-Attributen.
- **Gravitation** beim Platzieren: siehe [Geometriemethoden und Gravitation](zeichenwerkzeuge-README.md#geometriemethoden-und-gravitation).

Quellen: ADR [0061](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0061-generic-object-supports-primitives-and-asset-references-in-mvp.md), [0085](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0085-mvp-generic-objects-cannot-host-subblocks.md)–[0097](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0097-mvp-generic-object-rotation-is-stored-as-quaternion.md) · Beispiel: [`fixtures/valid-generic-object-asset-reference`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-generic-object-asset-reference/)
