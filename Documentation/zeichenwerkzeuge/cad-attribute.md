# Einstellungen (CAD-Attribute)

**Stand:** Beschlossen, nicht gebaut

- **Was:** Layer, Materialien, Aufbauten (mehrschichtige Bauteile), Stifte, Schraffuren, Profile, Einheiten.
- **Gespeichert** gruppiert pro Art: `cad/layers.json`, `cad/materials.json`, `cad/assemblies.json` usw. Jeder Eintrag hat eine eigene ID, und die Bauteile verweisen darauf (`layerRef`, `materialRef`, `assemblyRef`).
- **Prototyp:** Den `cad/`-Ordner gibt es noch nicht, und Verweise werden nicht aufgelöst.

## Layer, Stifte, Schraffuren und Materialien nach ArchiCAD-Art

**Stand:** Beschlossen am 08.10.2026

| | Bauteil mit Fläche (Wand, Decke, Objekt …) | Reines Linien-Element (Linie, Polylinie, Bemaßung …) |
| --- | --- | --- |
| **Layer** (`layerRef`) | Pflicht | Pflicht |
| **Material / Aufbau** (`materialRef` / `assemblyRef`) | ja | – |
| **Stift + Schraffur** für die 2D-Darstellung | ja | Stift ja |

- **Layer:** Jedes Element hat genau einen Layer.
- **Stift:** eine Nummer mit Farbe und Dicke in mm auf dem Papier. Ein Element speichert **nur die Stiftnummer**, nicht die Dicke.
- **Stiftset:** eine benannte Zuordnung von Stiftnummern zu Farbe und Dicke, z. B. „Entwurf“ oder „Ausführung“. Das Stiftset wählt die [Saved View](../plaene/plaene-README.md#saved-views) (seit 13.10.2026; vorher die View). Ein anderes Stiftset ändert die ganze Darstellung, ohne dass ein Bauteil angefasst wird.
- **Layer-Kombination** (beschlossen am 13.10.2026): eine benannte Einstellung, welche Layer sichtbar sind, z. B. „Baueingabe“ oder „Möblierung“. Wie Stiftsets und Override-Kombinationen wird sie von Saved Views verwendet; ändert man sie, ändern sich alle Saved Views, die sie nutzen.
- **Material:** nur bei Elementen mit Fläche. Es bestimmt Oberfläche, Textur und Farbe in 3D.

### Wie ein 3D-Bauteil in 2D und 3D erscheint

Ein Bauteil mit Fläche trägt **beide** Darstellungen als Eigenschaften:

- **2D-Eigenschaften** (Schnittfläche mit Schraffur und Stift, Umriss- und Ansichtslinien mit Stift) gehören zum Bauteil, werden aber **nur in 2D-Views** dargestellt: Grundriss, Schnitt, Ansicht.
- **3D-Eigenschaften** (Volumen, Material, Textur) werden in **3D-Views** dargestellt: Perspektive, Isometrie, Kamera.

Die Linien und Flächen selbst werden in jeder 2D-View aus dem 3D-Bauteil berechnet und nie gespeichert. Gespeichert sind nur die Einstellungen, mit welchem Stift und welcher Schraffur sie gezeichnet werden.

## Einheiten

**Stand:** Beschlossen am 12.10.2026

- **Frei einstellbar wie in ArchiCAD**, damit man dynamisch arbeiten kann: Der Nutzer wählt die Arbeitseinheiten getrennt für Länge (m, cm, mm …), Fläche, Volumen und Winkel sowie die Zahl der Nachkommastellen. Umstellen ist jederzeit möglich.
- **Gespeichert wird immer in einer festen Einheit** (Meter, wie in den Testprojekten). Umgerechnet wird nur bei Anzeige und Eingabe. So ändert ein Wechsel der Einheit keine Datei und erzeugt keinen Git-Diff.
- **Pro Projekt** (beschlossen am 12.10.2026): Die Einheiten sind wie bei ArchiCAD eine Projekteinstellung und für alle im Team gleich. Pläne und Bemaßungen sehen damit überall gleich aus.
- **Bemaßung pro View** (beschlossen am 12.10.2026): Bemaßungen nutzen standardmäßig die Projekteinheiten. Eine View kann sie überschreiben, z. B. Ausführungspläne 1:50 in mm. Die Einstellung steht in der `view.json` der View.

Für den Export: Layer werden zu DWG-Layern, Stifte zu Linienstärke und Farbe, Materialien zu IFC- bzw. glTF-Materialien (siehe [Rendering und Export](../software-architektur/rendering-export.md#regeln)).

Quellen: ADR [0011](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0011-mvp-stores-cad-attributes-in-grouped-project-records.md) · Leere Stubs: [`dokumentation/cadagent/settings/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/settings/)
