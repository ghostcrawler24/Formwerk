# Einstellungen (CAD-Attribute)

**Stand:** Beschlossen, nicht gebaut

- **Was:** Layer, Baustoffe, Oberflächen, Schraffur-Muster, Aufbauten (mehrschichtige Bauteile), Node-Vorlagen, Stifte, Profile, Einheiten.
- **Gespeichert** gruppiert pro Art in `cad/`, z. B. `cad/layers.json`, `cad/building-materials.json`, `cad/surfaces.json`, `cad/hatch-patterns.json`, `cad/assemblies.json`. Jeder Eintrag hat eine eigene ID, und die Bauteile verweisen darauf (`layerRef`, `materialRef`, `assemblyRef`). Die genauen Dateinamen werden beim Bauen festgelegt.
- **Prototyp:** Den `cad/`-Ordner gibt es noch nicht, und Verweise werden nicht aufgelöst.

## Layer, Stifte, Schraffuren und Baustoffe nach ArchiCAD-Art

**Stand:** Beschlossen am 08.10.2026, Baustoffe seit 13.10.2026

| | Bauteil mit Fläche (Wand, Decke, Objekt …) | Reines Linien-Element (Linie, Polylinie, Bemaßung …) |
| --- | --- | --- |
| **Layer** (`layerRef`) | Pflicht | Pflicht |
| **Baustoff / Aufbau** (`materialRef` / `assemblyRef`) | ja | – |
| **Stifte** für die 2D-Darstellung | ja, die Schnittschraffur kommt aus dem Baustoff | Stift ja |

- **Layer:** Jedes Element hat genau einen Layer.
- **Stift:** eine Nummer mit Farbe und Dicke in mm auf dem Papier. Ein Element speichert **nur die Stiftnummer**, nicht die Dicke.
- **Stiftset:** eine benannte Zuordnung von Stiftnummern zu Farbe und Dicke, z. B. „Entwurf“ oder „Ausführung“. Das Stiftset wählt die [Saved View](../plaene/plaene-README.md#saved-views) (seit 13.10.2026; vorher die View). Ein anderes Stiftset ändert die ganze Darstellung, ohne dass ein Bauteil angefasst wird.
- **Layer-Kombination** (beschlossen am 13.10.2026): eine benannte Einstellung, welche Layer sichtbar sind, z. B. „Baueingabe“ oder „Möblierung“. Wie Stiftsets und Override-Kombinationen wird sie von Saved Views verwendet; ändert man sie, ändern sich alle Saved Views, die sie nutzen.

## Baustoff

**Stand:** Beschlossen am 13.10.2026, nicht gebaut

Wie in ArchiCAD verbindet der **Baustoff** die 2D- und die 3D-Darstellung. **Schnittschraffur und Oberfläche sind keine eigenen Nodes**, sondern gehören zum Baustoff. Der Baustoff ist ein **Parameter im Node**: im Haupt-Node, in jeder Schicht und in jedem Teil (Rahmen, Glas, Türblatt …). Selbst gebauter Geometrie, z. B. einer Holzlattung, weist der einfache Node *Material* einen Baustoff zu (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#einfache-nodes)).

Ein Baustoff hat:

- Name
- **Schnittschraffur:** Verweis auf ein [Schraffur-Muster](#schraffur-muster)
- Vorder- und Hintergrundstift der Schnittfläche
- **Oberfläche:** Verweis auf eine [Oberfläche](#oberfläche) für 3D
- **Verschneidungspriorität:** 0 bis 999. Der höhere Baustoff schneidet den tieferen, z. B. an Wandecken.
- **Physikalische Werte**, optional: Wärmeleitfähigkeit λ (W/mK), Dichte (kg/m³), Wärmekapazität. Im MVP werden sie nur gespeichert und angezeigt. Berechnungen wie U-Wert, Gewicht oder Mengen kommen später mit den [Routinen](../routinen/routinen-README.md).

**Bei mehrschichtigen Bauteilen:**

- Jede Schicht hat ihren eigenen Baustoff und bekommt so Schraffur und Oberfläche automatisch. Man muss nichts verbinden.
- Benachbarte Schichten mit gleichem Baustoff werden zu einer Schraffurfläche ohne Trennlinie.
- An Ecken und Anschlüssen verschneiden sich die Schichten nach der Priorität.
- Schraffur oder Oberfläche lassen sich **pro Schicht bzw. Teil** im Node überschreiben.
- Für das ganze Element gelten die **Schnittdarstellung**: Konturstift, Trennlinien zwischen den Schichten und Ausrichtung der Schraffur (am Element oder global).
- Ändert man einen Baustoff in der Bibliothek, ändern sich alle Bauteile, die ihn nutzen.
- Fenster und Tür funktionieren genauso, mit Teilen (Rahmen, Glas, Türblatt, Zarge) statt Schichten.

## Schraffur-Muster

**Stand:** Beschlossen am 13.10.2026, nicht gebaut

Schraffur-Muster liegen in der Bibliothek und **bestehen selbst aus Nodes**. Sie werden von Baustoffen (Schnittschraffur) und vom 2D-Werkzeug [Schraffur](2d-annotationen.md#werkzeuge) verwendet.

- **Arten:** Vollfläche, Muster und **Mischschraffur** (Deckkraft in %).
- **Muster-Kachel:** Breite und Höhe, Inhalt aus 2D-Nodes (Punkt, Linie/Kurve, Polygon, Raster/Array, Transformieren …). Die Kachel wird über die ganze Fläche wiederholt.
- **Vordergrundstift:** Farbe und Dicke der Musterlinien. **Hintergrundstift:** Füllfarbe hinter dem Muster, oder transparent. Beispiel Beton: grauer Hintergrund mit schwarzen Punkten.
- **Maßstab**, pro Muster wählbar, Standard Papier:
  - **an Papier gebunden:** Abstand in mm auf dem Papier, das Muster sieht in jedem Maßstab gleich dicht aus (z. B. Beton-Punkte).
  - **an Modell gebunden:** echte Größe in m, z. B. Fliesen 30 × 30 cm oder ein Backsteinverband.
- **Standardsatz** nach **SIA 400**. Eigene Muster baut man im Node-Editor und speichert sie.
- **Export:** DWG und DXF kennen nur Schraffuren aus Linienfamilien. Muster aus Nodes werden beim Export umgewandelt oder als einzelne Linien ausgegeben.

## Oberfläche

**Stand:** Beschlossen am 13.10.2026, nicht gebaut

Die Oberfläche bestimmt das Aussehen in 3D:

- Name
- Farbe
- **Textur:** Bild (JPG, PNG)
- **Texturgröße** in m (Breite × Höhe). Die Textur wird automatisch projiziert (Box Mapping); manuelles Ausrichten kommt später.
- Rauheit (0 bis 1), Metall (0 bis 1), Transparenz (0 bis 1)

**Regeln:**

- **Im MVP eine Oberfläche für alle Seiten** eines Bauteils bzw. einer Schicht. Verschiedene Oberflächen pro Seite (z. B. Wand innen/außen) kommen später.
- **Texturen:** Die Standardtexturen werden mit der App geliefert und landen nicht im Projekt. **Eigene Texturen** liegen im Projekt unter `cad/textures/` und werden mitversioniert. Git LFS erst, wenn es nötig wird.

## Aufbau

**Stand:** Beschlossen

Ein **Aufbau** (`assemblyRef`) beschreibt ein mehrschichtiges Bauteil:

- Name
- Schichten von außen nach innen, pro Schicht **Baustoff** und **Dicke**
- Kernschicht (welche Schichten)
- Gesamtdicke: wird berechnet

Eine Wand oder Decke mit direkter Dicke (`thickness` + `materialRef`) verhält sich wie ein Aufbau mit einer Schicht.

## Node-Vorlagen

**Stand:** Beschlossen am 15.10.2026, nicht gebaut

Gespeicherte Ausschnitte eines Node-Graphen (Ergänzungs- oder Freiform-Vorlage). Standardvorlagen liefert die App, eigene liegen im Projekt unter `cad/node-templates/`, dazu gibt es eine persönliche Bibliothek über alle Projekte. Details: [Node-Vorlagen](../node-flow/node-flow-README.md#node-vorlagen).

## Wie ein 3D-Bauteil in 2D und 3D erscheint

Ein Bauteil mit Fläche trägt **beide** Darstellungen über seine Baustoffe:

- **2D-Eigenschaften** (Schnittfläche mit Schraffur und Stift, Umriss- und Ansichtslinien mit Stift) gehören zum Bauteil, werden aber **nur in 2D-Views** dargestellt: Grundriss, Schnitt, Ansicht.
- **3D-Eigenschaften** (Volumen, Oberfläche, Textur) werden in **3D-Views** dargestellt: Perspektive, Isometrie, Kamera.

Die Linien und Flächen selbst werden in jeder 2D-View aus dem 3D-Bauteil berechnet und nie gespeichert. Gespeichert sind nur die Einstellungen, mit welchem Stift und welcher Schraffur sie gezeichnet werden.

## Einheiten

**Stand:** Beschlossen am 12.10.2026

- **Frei einstellbar wie in ArchiCAD**, damit man dynamisch arbeiten kann: Der Nutzer wählt die Arbeitseinheiten getrennt für Länge (m, cm, mm …), Fläche, Volumen und Winkel sowie die Zahl der Nachkommastellen. Umstellen ist jederzeit möglich. Dachneigungen werden in Grad angegeben (beschlossen am 13.10.2026).
- **Gespeichert wird immer in einer festen Einheit** (Meter, wie in den Testprojekten). Umgerechnet wird nur bei Anzeige und Eingabe. So ändert ein Wechsel der Einheit keine Datei und erzeugt keinen Git-Diff.
- **Pro Projekt** (beschlossen am 12.10.2026): Die Einheiten sind wie bei ArchiCAD eine Projekteinstellung und für alle im Team gleich. Pläne und Bemaßungen sehen damit überall gleich aus.
- **Bemaßung pro View** (beschlossen am 12.10.2026): Bemaßungen nutzen standardmäßig die Projekteinheiten. Eine View kann sie überschreiben, z. B. Ausführungspläne 1:50 in mm. Die Einstellung steht in der `view.json` der View.

Für den Export: Layer werden zu DWG-Layern, Stifte zu Linienstärke und Farbe, Baustoffe zu IFC-Materialien und Oberflächen zu glTF-Materialien (siehe [Rendering und Export](../software-architektur/rendering-export.md#regeln)).

Quellen: ADR [0011](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0011-mvp-stores-cad-attributes-in-grouped-project-records.md) · Leere Stubs: [`dokumentation/cadagent/settings/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/settings/)
