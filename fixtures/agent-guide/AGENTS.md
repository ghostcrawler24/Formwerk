<!-- Erzeugt von Formwerk, nicht von Hand ändern. -->
<!-- Version der Agent-Doku: 21 -->

# Formwerk-Projekt für Agents

Ein Projekt von Formwerk, einer CAD- und BIM-Software für Gebäude, ist ein Ordner mit Textdateien
(JSON) und zugleich ein Git-Repository. Diese Beschreibung liegt nicht darin: Formwerk erzeugt sie
und die Schemas selbst, und du liest beides mit `read_project_file`, `AGENTS.md` und
`schema/object.<Bauteilart>.schema.json` bzw. `schema/project.schema.json`. Eine Datei dieser Namen
im Projektordner ist nicht von Formwerk oder stammt aus einer früheren Version.

Mit `read_project_file` liest du auch `project.json`, `storeys.json` und die Dateien unter
`objects/`, `cad/`, `views/` und `saved-views/`. Du änderst keine Datei selbst, sondern schlägst
Änderungen mit den Werkzeugen vor, die dein Modus dir gibt, z. B. `propose_change`; die Dateien
schreibt Formwerk.

## Aufbau des Ordners

- `project.json`: ID, Name und Projekt-Einstellungen.
- `storeys.json`: die Geschosse (Storeys) mit Höhenlage und Geschosshöhe.
- `id-counters.json`: die höchste je vergebene Nummer einer Main ID je ID-Präfix. Eine neue Main ID
  zählt von dort weiter, auch wenn das Bauteil mit der höheren Nummer gelöscht wurde.
- `branch-codes.json`: der Branch Code je Branch, aus dem die Branch IDs entstehen (siehe *IDs*).
- `objects/<ID>/object.json`: ein Bauteil (Block), auch eine Treppe (`stair`), eine Freiform
  (`freeform`) oder ein Objekt (`genericObject`); Subblöcke (Fenster, Türen und was in einem
  Bauteil sitzt) liegen als `<ID>.json` im Ordner ihres obersten Blocks.
- `views/<ID>/view.json`: die Grundriss-View eines Geschosses mit `viewType` `floorPlan`, `name`
  und `storeyRef`. Jedes Geschoss hat genau eine: Formwerk legt sie mit dem Geschoss an und löscht
  sie mit ihm. Ältere Projekte bekommen sie beim Öffnen; fehlt sie einem Geschoss doch, legt
  `createFloorPlanView` sie an.
- `views/<ID>/overrides/<ID>.json`: ein View Override mit `type` `viewOverride`, `overrideType`
  `graphical` und `references` mit `viewRef` und `targetObjectRef` (das Bauteil). Er ändert nur,
  wie die View das Bauteil zeichnet, nie seine Geometrie: Unter `parameters` stehen `visibility`
  (`visible` oder `hidden`), `pen`, `color`, `fill` (`#rrggbb`) und `lineTypeRef`, je nur wenn
  gesetzt; jedes andere Feld ist ein Validation Error. Er geht mit seinem Bauteil. Die Übersicht
  nennt sie je View (`overrides`); `setViewOverride` setzt sie, `resetViewOverrides` entfernt sie.
- `saved-views/<ID>.json`: eine Saved View mit `type` `savedView`, `name`, `viewRef` (die View, die
  sie zeigt) und `scale` (50 für 1:50, größer als 0). Dürfen fehlen: `region` (`center` `[x, y]` und
  `width` in Metern), `penSetRef`, `layerCombinationRef`, `renovationFilterRef`,
  `modelViewOptionsRef`, `overrideRuleRefs` (Liste von IDs, die spätere Regel gewinnt) und
  `display.style` (`hiddenLine` oder `wireframe`, nur Linien). Statt eines Verweises kann sie eigene
  Werte nur für sich haben: `penSet`, `layerCombination`, `renovationFilter` und `modelViewOptions`
  mit den Feldern eines solchen Eintrags ohne `id` und `name`, `overrideRules` als Liste von Regeln
  ohne `id`; Verweis und eigene Werte für dasselbe zugleich sind ein Validation Error. Wird das
  Geschoss gelöscht, löscht Formwerk auch die Saved Views seiner View. Die Übersicht nennt Views
  (`views`) und Saved Views (`savedViews`) mit ihren Einstellungen, die eigenen Werte stehen nur in
  der Datei; `createSavedView` legt eine an, `changeSavedView` ändert ihre Einstellungen.
- `assets/<ID>/`: eine importierte Datei mit ihrer `asset.json`, auf die ein Objekt verweist.
- `cad/*.json`: die CAD-Attribute (Layer, Stiftsets, Schraffuren, Oberflächen, Baustoffe,
  Aufbauten …).
- `provenance/ai/`: das Herkunftsprotokoll der KI in Formwerk, eine Datei je Auftrag, der etwas
  vorgeschlagen hat.
- `provenance/merge/`: eine Datei je Merge und je Übernahme aus einem Branch, auch mit den
  Zuordnungen alter zu neuen IDs (siehe *IDs*).

## Regel: Änderungen müssen gültig bleiben

Formwerk prüft das Projekt beim Öffnen und jede Änderung, bevor es sie anwendet. Eine Änderung muss
das Projekt gültig lassen: Jede Referenz (`layerRef`, `baseStorey`, `wallRef` …) muss auf etwas
zeigen, das es gibt, und IDs bleiben stabil und eindeutig. Eine Änderung, nach der das Projekt einen
Validation Error hat, blockiert Formwerk. Ein Projekt, das schon einen hat, öffnet es trotzdem und
zeigt den Fehler an.

## IDs

Jede Project Entity hat eine stabile ID in einer von zwei Formen:

- **Main ID** `<Präfix>-NNN`, z. B. `wall-015`: auf `main`, fortlaufend je Präfix über
  `id-counters.json`, nie wiederverwendet.
- **Branch ID** `<Präfix>~<Branch Code>-<Zufall>`, z. B. `wall~DV-7f3k9q`: was in einem Branch
  außer `main` neu entsteht. Der **Branch Code** (z. B. `DV`) steht je Branch in
  `branch-codes.json`; der Zufall sind sechs Zeichen aus `0–9` und `a–z` ohne `i`, `l`, `o`, `u`.
  `id-counters.json` bleibt dabei unberührt.

Kommt ein Objekt mit Branch ID zum ersten Mal nach `main` (Merge, *Auswahl in main übernehmen*),
bekommt es die nächste Main ID: Ordner, `id` und alle Verweise wechseln einmal, die Branch ID
bleibt im Feld `branchId` direkt nach `id` stehen, und die Zuordnung Branch ID → Main ID steht in
den Dateien unter `provenance/merge/` (`mainIds`). Danach ändert sich die ID nur noch in zwei
Fällen: Wurde auf `main` gleichzeitig gearbeitet, rücken die eigenen, noch nicht gepushten Objekte
nach. Und eine Freiform aus einem älteren Projekt, damals ein Objekt (`genericObject`) mit
`parameters.kind` `primitive`, stellt Formwerk beim Öffnen auf die Art `freeform` um: Aus
`generic-001` wird z. B. `freeform-001`, auch das steht in `mainIds`. Texte (Kommentare, Notizen,
Commit-Texte) behalten die alte ID, wie sie geschrieben wurde.

Die KI in Formwerk nimmt in Befehlen, `read_component` und `select_by_criteria` die Main ID oder
eine frühere ID (die Branch ID, bei einer umgestellten Freiform die alte `generic-001`) und
antwortet mit der aktuellen ID. Neue IDs vergibt Formwerk nach den
Regeln des aktuellen Branch: Die KI gibt keine ID vor. Erfinde keine ID und schreibe keine um,
weder `id` noch `branchId` noch einen Verweis.

## Bauteilarten

## Bauteilart `wall` (Wand)

### Felder

- `height` (Höhe), im Record `parameters.height`: Länge in m; Grenzen: > 0; nur ohne topStorey
- `referenceSide` (Bezugsseite), im Record `parameters.referenceSide`: eins von `left` (Links), `center` (Mitte), `right` (Rechts), `layer` (Schicht), `free` (Frei)
- `referenceLayerBoundary` (Schichtgrenze), im Record `parameters.referenceLayerBoundary`: ganze Zahl; Grenzen: ≥ 1; nur mit referenceSide = layer
- `referenceOffset` (Abstand ab links), im Record `parameters.referenceOffset`: Länge in m; Grenzen: ≥ 0; nur mit referenceSide = free
- `arcAngle` (Bogenwinkel), im Record `placement.arcAngle`: Winkel in Grad; Grenzen: > -360, < 360
- `inclination` (Neigung), im Record `parameters.inclination`: Winkel in Grad; Grenzen: > -90, < 90
- `baseStorey` (Bezugsgeschoss), im Record `references.baseStorey`: ID eines Storey
- `baseOffset` (Versatz), im Record `parameters.baseOffset`: Länge in m
- `topStorey` (Oberes Geschoss), im Record `references.topStorey`: ID eines Storey; darf leer sein
- `topOffset` (Versatz oben), im Record `parameters.topOffset`: Länge in m; darf leer sein; nur mit topStorey
- `structure` (Dicke oder Aufbau), kein Feld des Records (folgt aus anderen Feldern): eins von `thickness` (Dicke), `assembly` (Aufbau)
- `thickness` (Dicke), im Record `parameters.thickness`: Länge in m; Grenzen: > 0; nur mit structure = thickness
- `materialRef` (Baustoff), im Record `parameters.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit structure = thickness
- `assemblyRef` (Aufbau), im Record `parameters.assemblyRef`: ID eines Eintrags Assembly für wall; nur mit structure = assembly
- `layerRef` (Layer), im Record `layerRef`: ID eines Eintrags Layer
- `hatchOrientation` (Ausrichtung der Schnittschraffur), im Record `parameters.hatchOrientation`: eins von `global` (Global), `element` (Am Element); nur mit structure = thickness
- `cutContourPen` (Konturstift), im Record `parameters.cutContourPen`: Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `cutContourLineTypeRef` (Linientyp der Kontur), im Record `parameters.cutContourLineTypeRef`: ID eines Eintrags Line Type; darf leer sein
- `boundaryPen` (Stift der Schichtlinien), im Record `parameters.boundaryPen`: Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `boundaryLineTypeRef` (Linientyp der Schichtlinien), im Record `parameters.boundaryLineTypeRef`: ID eines Eintrags Line Type; darf leer sein
- `surface` (Alle Seiten), im Record `parameters.surface`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides ≠ true
- `separateSides` (Seiten einzeln), kein Feld des Records (folgt aus anderen Feldern): true oder false
- `sideSurfaces.left` (Links), im Record `parameters.sideSurfaces.left`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `sideSurfaces.right` (Rechts), im Record `parameters.sideSurfaces.right`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `sideSurfaces.start` (Anfang), im Record `parameters.sideSurfaces.start`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `sideSurfaces.end` (Ende), im Record `parameters.sideSurfaces.end`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `sideSurfaces.top` (Oben), im Record `parameters.sideSurfaces.top`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `sideSurfaces.bottom` (Unten), im Record `parameters.sideSurfaces.bottom`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `renovationStatus` (Umbau-Status), im Record `renovationStatus`: eins von `existing` (Bestand), `demolish` (Abbruch), `new` (Neu)
- `description` (Beschreibung), im Record `description`: Text; darf leer sein

### Regeln

- Die Wand steht auf einem Base Storey des Projekts (references.baseStorey), und ihre Achse liegt auf dessen Höhe plus baseOffset.
- Mit einem Top Storey (references.topStorey) hat die Wand keine eigene Höhe; ihre Höhe bis zum Top Storey plus topOffset muss grösser als 0 sein.
- Die Wand liegt auf einem Layer des Projekts (layerRef), und ihre Verweise auf Baustoff, Aufbau, Linientypen und Oberflächen nennen bestehende Einträge der CAD-Attribute.
- Die Wand hat entweder eine Dicke (thickness) oder einen Aufbau (assemblyRef) für Wände, nie beides.
- Die Bezugsseite layer braucht einen Aufbau; referenceLayerBoundary ist eine Grenze zwischen zwei seiner Schichten, und referenceOffset liegt zwischen 0 und der Gesamtdicke.
- Links und rechts gelten in Richtung der Achse, vom Anfang (placement.axis[0]) zum Ende gesehen: Mit der Bezugsseite left ist die Achse die linke Längsseite und die Wand liegt rechts davon, mit right umgekehrt; die Schichten des Aufbaus liegen von links nach rechts, und referenceLayerBoundary und referenceOffset zählen von links.
- Innen und außen: Die Außenseite einer Wand ist die Seite, left oder right gesehen vom Anfang ihrer Achse zum Ende, die vom umschlossenen Bereich weg zeigt. In einem geschlossenen Wandzug, der im Grundriss gegen den Uhrzeigersinn läuft, ist das rechts (right), im Uhrzeigersinn links (left). Fenster und Tür nennen die Außenseite ihrer Wand in der Übersicht als exteriorDirection, einen Einheitsvektor im Grundriss von der Wand nach außen (das Fenster aus seiner exteriorSide, die Tür aus den Wänden um sie).
- Eine Verbindung (references.connections) nennt eine andere bestehende Wand, die zurück verbunden ist; verbundene Enden treffen sich im Grundriss, und ein T-Anschluss liegt auf der Bezugslinie zwischen den Enden der anderen Wand.

## Bauteilart `slab` (Decke)

### Felder

- `referenceSide` (Bezugsseite), im Record `parameters.referenceSide`: eins von `top` (Oben), `bottom` (Unten), `center` (Mitte), `layer` (Schicht), `free` (Frei)
- `referenceLayerBoundary` (Schichtgrenze), im Record `parameters.referenceLayerBoundary`: ganze Zahl; Grenzen: ≥ 1; nur mit referenceSide = layer
- `referenceOffset` (Abstand ab Oberkante), im Record `parameters.referenceOffset`: Länge in m; Grenzen: ≥ 0; nur mit referenceSide = free
- `baseStorey` (Bezugsgeschoss), im Record `references.baseStorey`: ID eines Storey
- `baseOffset` (Versatz), im Record `parameters.baseOffset`: Länge in m
- `function` (Funktion), im Record `parameters.function`: eins von `floor` (Boden), `ceiling` (Decke), `baseSlab` (Bodenplatte), `flatRoof` (Flachdach)
- `structure` (Dicke oder Aufbau), kein Feld des Records (folgt aus anderen Feldern): eins von `thickness` (Dicke), `assembly` (Aufbau)
- `thickness` (Dicke), im Record `parameters.thickness`: Länge in m; Grenzen: > 0; nur mit structure = thickness
- `materialRef` (Baustoff), im Record `parameters.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit structure = thickness
- `assemblyRef` (Aufbau), im Record `parameters.assemblyRef`: ID eines Eintrags Assembly für slab; nur mit structure = assembly
- `layerRef` (Layer), im Record `layerRef`: ID eines Eintrags Layer
- `coverHatchRef` (Deckschraffur), im Record `parameters.coverHatchRef`: ID eines Eintrags Hatch Pattern für cover; darf leer sein
- `coverForegroundPen` (Vordergrundstift), im Record `parameters.coverForegroundPen`: Nummer eines Stifts, ganze Zahl; Grenzen: ≥ 1, ≤ 255
- `coverBackgroundPen` (Hintergrundstift), im Record `parameters.coverBackgroundPen`: Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `coverHatchOrientation` (Ausrichtung der Deckschraffur), im Record `parameters.coverHatchOrientation`: eins von `global` (Global), `element` (Am Element), `distorted` (Verzerrt)
- `cutContourPen` (Konturstift), im Record `parameters.cutContourPen`: Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `cutContourLineTypeRef` (Linientyp der Kontur), im Record `parameters.cutContourLineTypeRef`: ID eines Eintrags Line Type; darf leer sein
- `surface` (Alle Seiten), im Record `parameters.surface`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides ≠ true
- `separateSides` (Seiten einzeln), kein Feld des Records (folgt aus anderen Feldern): true oder false
- `sideSurfaces.top` (Oben), im Record `parameters.sideSurfaces.top`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `sideSurfaces.bottom` (Unten), im Record `parameters.sideSurfaces.bottom`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `sideSurfaces.edge` (Kanten), im Record `parameters.sideSurfaces.edge`: ID eines Eintrags Surface; darf leer sein; nur mit separateSides = true
- `renovationStatus` (Umbau-Status), im Record `renovationStatus`: eins von `existing` (Bestand), `demolish` (Abbruch), `new` (Neu)
- `description` (Beschreibung), im Record `description`: Text; darf leer sein

### Regeln

- Die Decke steht auf einem Base Storey des Projekts (references.baseStorey); ihre Bezugslinie liegt auf dessen Höhe plus baseOffset, und die Bezugsseite sagt, welche Fläche der Decke das ist.
- Die Decke über einem Raum liegt auf dem Geschoss darüber (baseStorey das Geschoss darüber, Bezugsseite top: ihre Oberkante auf dessen Höhe) oder auf dem Geschoss des Raums mit baseOffset gleich der Geschosshöhe (height des Storeys). Wo eine Decke liegt, nennt die Übersicht als top und bottom: die Höhen ihrer Oberkante und ihrer Unterkante über der Projektnull, mit Gefälle die am Startpunkt des Pfeils.
- Die Bezugsseite der Decke ist top, bottom, center, layer oder free (fehlt sie: top); layer braucht einen Aufbau, referenceLayerBoundary ist eine Grenze zwischen zwei seiner Schichten (von oben gezählt), und referenceOffset liegt zwischen 0 und der Gesamtdicke, gemessen ab der Oberkante.
- Der Umriss (placement.outline) ist ein geschlossener Ring aus mindestens drei Punkten mit Fläche, je mit point [x, y] und bulge des Abschnitts zum nächsten Punkt (0 gerade, sonst ein Bogen: Tangens eines Viertels des Zentriwinkels, positiv gegen den Uhrzeigersinn; ein Kreis sind zwei Punkte mit bulge 1), der sich nicht selbst schneidet oder berührt; eine Decke hat entweder einen Umriss oder das alte Rechteck parameters.size, nie beides.
- Die Aussparungen (placement.cutouts) sind Ringe im Format des Umrisses und gehen durch alle Schichten; jede liegt innerhalb des Umrisses, ohne ihn zu berühren, und überlappt oder berührt keine andere.
- Die Deckschraffur (coverHatchRef) nennt ein Schraffur-Muster für Deckschraffur (useWith cover); coverForegroundPen und coverBackgroundPen (Nummer oder null) sind ihre Stifte, coverHatchOrientation ist global, element oder distorted, und distorted braucht parameters.coverHatchFrame, drei Punkte [Ursprung, Punkt der x-Achse, Punkt der y-Achse], die nicht auf einer Geraden liegen.
- Die Decke hat entweder eine Dicke (thickness) oder einen Aufbau (assemblyRef) für Decken, nie beides.
- Ein Gefälle (parameters.slopes, höchstens eines ohne Teilungslinien) ist ein Pfeil mit start [x, y], direction [dx, dy] (Länge > 0, die Richtung, in die die Decke fällt), slope als Verhältnis ab 0 (0.02 = 2 %) und optional layer, der Nummer der Schicht von oben, die im Gefälle liegt (ohne: die ganze Decke); am Startpunkt liegt die Decke wie ohne Gefälle. Bei einem Flachdach (function flatRoof) unter minimumSlope der Projekt-Einstellungen gibt es eine Warnung.
- Teilungslinien (parameters.slopeDividers, je from [x, y] und to [x, y]) sind Strecken innerhalb des Umrisses, die auf dem Umriss oder einer anderen Teilungslinie enden; sie teilen den Umriss in Gefälleflächen. Der Startpunkt jedes Pfeils liegt in der Decke, jede Gefällefläche hat höchstens einen Pfeil (ohne Pfeil liegt sie eben, bis sie ihren bekommt), und benachbarte Gefälleflächen mit Pfeil treffen sich an ihrer Teilungslinie auf gleicher Höhe.
- Die Decke liegt auf einem Layer des Projekts (layerRef), und ihre Verweise auf Baustoff, Aufbau, Linientyp und Oberflächen nennen bestehende Einträge der CAD-Attribute.
- Der Konturstift (parameters.cutContourPen, 1 bis 255, ohne: Stift 1) und der Linientyp der Kontur (parameters.cutContourLineTypeRef, ohne: durchgezogen) zeichnen den Umriss und die Aussparungen im Grundriss.
- Eine Oberfläche (parameters.surface) gilt für alle Seiten der Decke; parameters.sideSurfaces gibt der Oberseite (top), der Unterseite (bottom) und allen Kanten zusammen (edge, Umriss und Aussparungen) je eine eigene, die vorgeht. Eine Seite ohne beides und die Flächen im Innern zeigen den Baustoff ihrer Schicht.

## Bauteilart `window` (Fenster)

### Felder

- `width` (Breite), im Record `parameters.opening.width`: Länge in m; Grenzen: > 0
- `height` (Höhe), im Record `parameters.opening.height`: Länge in m; Grenzen: > 0
- `installationGap` (Einbaufuge), im Record `parameters.installationGap`: Länge in m; Grenzen: ≥ 0
- `frameWidth` (Rahmenmaß Breite), kein Feld des Records (folgt aus anderen Feldern): Länge in m
- `frameHeight` (Rahmenmaß Höhe), kein Feld des Records (folgt aus anderen Feldern): Länge in m
- `shape` (Form), im Record `parameters.shape`: eins von `rectangle` (Rechteck), `segmentalArch` (Stichbogen), `roundArch` (Rundbogen), `round` (Rund)
- `archRise` (Stichhöhe), im Record `parameters.archRise`: Länge in m; Grenzen: > 0; nur mit shape = segmentalArch
- `heightReference` (Bezug der Höhe), im Record `parameters.heightReference`: eins von `wallBase` (Wandunterkante), `storey` (Geschoss), `projectZero` (Projektnull), `slabTop` (Oberkante der Decke)
- `heightAnchor` (Anker der Höhe), im Record `parameters.heightAnchor`: eins von `bottom` (Unterkante fest), `top` (Oberkante fest)
- `sillHeight` (Brüstungshöhe), im Record `parameters.sillHeight`: Länge in m; nur mit heightAnchor ≠ top
- `headHeight` (Sturzhöhe), im Record `parameters.headHeight`: Länge in m; nur mit heightAnchor = top
- `exteriorSide` (Außenseite), im Record `parameters.exteriorSide`: eins von `left` (Links), `right` (Rechts)
- `insetReference` (Einbauposition), im Record `parameters.insetReference`: eins von `exterior` (Außen), `interior` (Innen), `center` (Mitte), `core` (Kernschicht)
- `insetOffset` (Abstand zur Einbauposition), im Record `parameters.insetOffset`: Länge in m
- `windowKind` (Art), im Record `parameters.windowKind`: eins von `standard` (Fenster), `empty` (Leeres Fenster)
- `frame.sides` (Ansichtsbreiten), kein Feld des Records (folgt aus anderen Feldern): eins von `coupled` (Gekoppelt), `perSide` (Je Seite); nur mit windowKind = standard
- `frame.width` (Ansichtsbreite), im Record `parameters.frame.width`: Länge in m; Grenzen: > 0; nur mit frame.sides = coupled
- `frame.widths.top` (Ansichtsbreite oben), im Record `parameters.frame.widths.top`: Länge in m; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.bottom` (Ansichtsbreite unten), im Record `parameters.frame.widths.bottom`: Länge in m; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.left` (Ansichtsbreite links), im Record `parameters.frame.widths.left`: Länge in m; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.right` (Ansichtsbreite rechts), im Record `parameters.frame.widths.right`: Länge in m; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.depth` (Rahmentiefe), im Record `parameters.frame.depth`: Länge in m; Grenzen: > 0; nur mit windowKind = standard
- `frame.materialRef` (Baustoff Rahmen), im Record `parameters.frame.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit windowKind = standard
- `division` (Teilung), im Record `parameters.division`: true oder false; nur mit windowKind = standard
- `division.mullions` (Pfosten), im Record `parameters.division.mullions`: Tabelle, eine Zeile je Pfosten mit diesen Spalten; nur mit division = true
  - `position` (Lage von links): Länge in m
  - `width` (Breite): Länge in m; Grenzen: > 0
- `division.transoms` (Kämpfer), im Record `parameters.division.transoms`: Tabelle, eine Zeile je Kämpfer mit diesen Spalten; nur mit division = true
  - `position` (Lage von unten): Länge in m
  - `width` (Breite): Länge in m; Grenzen: > 0
- `division.fields` (Felder), im Record `parameters.division.fields`: Tabelle, eine Zeile je Feld mit diesen Spalten; nur mit division = true
  - `operation` (Öffnungsart): eins von `fixed` (Fest), `turn` (Dreh), `tiltTurn` (Drehkipp), `tilt` (Kipp)
  - `hinge` (Anschlag): eins von `left` (Links), `right` (Rechts); darf leer sein
- `glazing.thickness` (Glasdicke), im Record `parameters.glazing.thickness`: Länge in m; Grenzen: > 0; nur mit windowKind = standard
- `glazing.materialRef` (Baustoff Glas), im Record `parameters.glazing.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit windowKind = standard
- `glazing.panes` (Scheiben), im Record `parameters.glazing.panes`: ganze Zahl; Grenzen: ≥ 1, ≤ 3; nur mit windowKind = standard
- `sillInterior` (Fensterbank innen), im Record `parameters.sillInterior`: true oder false
- `sillInterior.projection` (Ausladung innen), im Record `parameters.sillInterior.projection`: Länge in m; Grenzen: ≥ 0; nur mit sillInterior = true
- `sillInterior.thickness` (Dicke innen), im Record `parameters.sillInterior.thickness`: Länge in m; Grenzen: > 0; nur mit sillInterior = true
- `sillInterior.sideOverhang` (Seitlicher Überstand innen), im Record `parameters.sillInterior.sideOverhang`: Länge in m; Grenzen: ≥ 0; nur mit sillInterior = true
- `sillInterior.materialRef` (Baustoff innen), im Record `parameters.sillInterior.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit sillInterior = true
- `sillExterior` (Fensterbank außen), im Record `parameters.sillExterior`: true oder false
- `sillExterior.projection` (Ausladung außen), im Record `parameters.sillExterior.projection`: Länge in m; Grenzen: ≥ 0; nur mit sillExterior = true
- `sillExterior.thickness` (Dicke außen), im Record `parameters.sillExterior.thickness`: Länge in m; Grenzen: > 0; nur mit sillExterior = true
- `sillExterior.sideOverhang` (Seitlicher Überstand außen), im Record `parameters.sillExterior.sideOverhang`: Länge in m; Grenzen: ≥ 0; nur mit sillExterior = true
- `sillExterior.materialRef` (Baustoff außen), im Record `parameters.sillExterior.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit sillExterior = true
- `interiorAngle` (Winkel innen), im Record `parameters.reveal.interiorAngle`: Winkel in Grad; Grenzen: ≥ 0, ≤ 60
- `exteriorAngle` (Winkel außen), im Record `parameters.reveal.exteriorAngle`: Winkel in Grad; Grenzen: ≥ 0, ≤ 60
- `headAngle` (Winkel Sturz), im Record `parameters.reveal.headAngle`: Winkel in Grad; Grenzen: ≥ 0, ≤ 60
- `sillAngle` (Winkel Brüstung), im Record `parameters.reveal.sillAngle`: Winkel in Grad; Grenzen: ≥ 0, ≤ 60
- `rebateDepth` (Anschlag), im Record `parameters.reveal.rebateDepth`: Länge in m; Grenzen: ≥ 0
- `wrapLayer` (Umgeschlagene Schicht), im Record `parameters.reveal.wrapLayer`: ganze Zahl; darf leer sein; Grenzen: ≥ 1
- `corner` (Eckfenster), im Record `parameters.corner`: true oder false
- `corner.end` (Ecke am Wandende), im Record `parameters.corner.end`: eins von `start` (Anfang), `end` (Ende); nur mit corner = true
- `corner.legWidth` (Breite Schenkel Partnerwand), im Record `parameters.corner.legWidth`: Länge in m; Grenzen: > 0; nur mit corner = true
- `corner.post` (Eckpfosten), im Record `parameters.corner.post`: true oder false; nur mit corner = true
- `corner.post.width` (Breite Eckpfosten), im Record `parameters.corner.post.width`: Länge in m; Grenzen: > 0; nur mit corner.post = true
- `corner.division` (Teilung zweiter Schenkel), im Record `parameters.corner.division`: true oder false; nur mit corner = true
- `corner.division.mullions` (Pfosten zweiter Schenkel), im Record `parameters.corner.division.mullions`: Tabelle, eine Zeile je Pfosten zweiter Schenkel mit diesen Spalten; nur mit corner.division = true
  - `position` (Lage von links): Länge in m
  - `width` (Breite): Länge in m; Grenzen: > 0
- `corner.division.transoms` (Kämpfer zweiter Schenkel), im Record `parameters.corner.division.transoms`: Tabelle, eine Zeile je Kämpfer zweiter Schenkel mit diesen Spalten; nur mit corner.division = true
  - `position` (Lage von unten): Länge in m
  - `width` (Breite): Länge in m; Grenzen: > 0
- `layerRef` (Layer), im Record `layerRef`: ID eines Eintrags Layer
- `typeRef` (Typ), im Record `references.typeRef`: ID eines Eintrags Window Type; darf leer sein
- `renovationStatus` (Umbau-Status), im Record `renovationStatus`: eins von `existing` (Bestand), `demolish` (Abbruch), `new` (Neu)
- `description` (Beschreibung), im Record `description`: Text; darf leer sein

### Regeln

- Das Fenster ist ein Subblock einer bestehenden Wand (references.hostRef) und liegt in deren Koordinaten (placement.coordinateFrame host).
- Die Öffnung darf über Länge und Höhe ihrer Wand hinausragen; das ist weder Fehler noch Warnung, nur der abgeleitete Wert protrudes (Richtungen top, bottom, start, end) und nichts, das zu reparieren ist. Ein Validation Error (Code subblockDetached), der jede Änderung blockiert, nach der er auftritt, ist nur eine Öffnung, deren Rohbaumaß (Länge entlang der Achse, Höhe über der Wandunterkante) keinen Punkt mit der Wand gemeinsam hat; Berühren an einer Kante oder Ecke genügt.
- Zwei Öffnungen derselben Wand dürfen sich nicht überschneiden (Fehler, Code openingsOverlap); Öffnungen, die sich nur berühren oder übereinander liegen, sind gültig.
- Die Brüstungshöhe (sillHeight) misst von der Unterkante der Wand, der Höhe ihrer Achse (Base Storey plus baseOffset), bis zur Unterkante der Öffnung; deren Oberkante liegt um ihre Höhe (opening.height) darüber. Mit heightReference (wallBase, storey oder projectZero) misst der Wert stattdessen von der Wandunterkante, der Höhe (elevation) des Base Storey oder von Projektnull, und mit heightAnchor top fixiert headHeight die Oberkante; die Höhe ändern verschiebt dann die Unterkante.
- Die Außenseite des Fensters (exteriorSide) ist die Seite der Wand, left oder right, gesehen vom Anfang ihrer Achse zum Ende; ohne sie left. Sie zeigt vom umschlossenen Bereich weg: in einem geschlossenen Wandzug gegen den Uhrzeigersinn ist sie right, im Uhrzeigersinn left. Die Übersicht nennt sie als exteriorDirection, einen Einheitsvektor im Grundriss von der Wand nach außen, bei der Bogenwand an der Mitte des Fensters.
- Rahmen und Glas sitzen um die Einbaufuge (installationGap, ab 0) kleiner im Rohbaumaß; das Rahmenmaß (frameWidth, frameHeight) ist berechnet. Die Einbauposition (insetReference exterior, interior, center oder core mit insetOffset) legt den Rahmen in die Tiefe der Wand.
- Jede Ansichtsbreite des Rahmens (frame.width oder frame.widths.top/bottom/left/right, links und rechts von außen gesehen) ist größer als 0 und kleiner als das halbe Rahmenmaß quer dazu; ein leeres Fenster (windowKind empty) hat weder Rahmen noch Glas.
- Die Teilung (division, nur beim Fenster standard) teilt den Rahmen mit Pfosten (division.mullions, Lage der Mitte von links von außen gesehen) und Kämpfern (division.transoms, Lage der Mitte von unten), je mit Breite größer als 0, im Rahmenmaß gemessen und ganz in der lichten Rahmenöffnung; jedes Feld dazwischen ist breiter als 0. Die Felder (division.fields) sind ein Raster: die Reihen zwischen den Kämpfern von unten, in jeder ein Feld je Platz zwischen den Pfosten von links, je mit Öffnungsart (operation fixed, turn, tiltTurn, tilt) und Anschlag (hinge left oder right); ohne Raster ist jedes Feld fest.
- Die Form (shape) ist rectangle (Standard, ohne Angabe ein Rechteck), segmentalArch (Stichbogen, Stichhöhe archRise größer als 0 und höchstens die halbe Breite), roundArch (Rundbogen, Stich die halbe Breite) oder round (Kreis, so breit wie hoch). Die Höhe misst bis zum Scheitel; Herausragen, Berühren und Überschneidung prüfen das umschreibende Rechteck. Der Bogen ist höchstens so hoch wie das Fenster und steigt beim Fenster mit Rahmen höher als Einbaufuge und Ansichtsbreite oben; sonst Fehler (Code shapeInvalid), ebenso ein Kämpfer über dem Bogenansatz (Pfosten enden am Bogen). Ein Rundfenster hat keine Teilung (Fehler, Code shapeWithoutDivision). Bogen und Kreis nur mit gerader Laibung oder Anschlag (Fehler, Code revealNotForShape). shape und archRise sind Werte des Fenstertyps.
- Die Fensterbänke innen und außen (sillInterior, sillExterior) sind je für sich da oder nicht, mit Ausladung über die Wandfläche, Dicke und seitlichem Überstand.
- Die Laibung (parameters.reveal) ist ohne Angaben gerade. Die Winkel innen, außen, am Sturz und an der Brüstung (interiorAngle, exteriorAngle, headAngle, sillAngle) liegen von 0 bis 60 Grad und gelten ab der Mitte des Rahmens (Einbauposition); der Anschlag (rebateDepth) ist kleiner als die äußere Schicht der Wand (die auf der Außenseite); die umgeschlagene Schicht (wrapLayer) zählt von 1 an der linken Wandfläche und ist eine Schicht der Wand; sie reicht bis an den Rahmen.
- Ein Eckfenster (parameters.corner, Gruppe Eckfenster, eigene Werte des Fensters und nicht des Typs) läuft über die L-Ecke am Ende corner.end (start oder end) seiner Wandachse in die Partnerwand, die nicht gespeichert, sondern aus der Verknüpfung berechnet wird. Beide Schenkel messen entlang ihrer Achse ab dem Schnittpunkt der Achsen: der eigene (opening.width) endet dort, der zweite (corner.legWidth) beginnt dort. Höhe, Brüstung, Rahmen, Verglasung, Fensterbänke, Laibung, Außenseite und Typ gelten für beide; corner.post ist ein Eckpfosten mit width oder null für die Ganzglasecke, corner.division die Teilung des zweiten Schenkels. Fehler: cornerWithoutConnection (keine L-Verknüpfung mit genau einer geraden Wand an diesem Ende, oder ein T), cornerWindowNotAtCorner (der eigene Schenkel endet nicht am Schnittpunkt), openingsOverlap auch mit den Öffnungen der Partnerwand; nur ein Fenster standard in Rechteckform. Ein Schenkel darf herausragen, das Fenster als Ganzes muss berühren.
- Die Übersicht nennt beim Fenster shape, wenn es kein Rechteck ist (wie sie mit dem Typ gilt), und beim Eckfenster cornerPartner, die ID der Partnerwand (fehlt ohne L-Ecke), und cornerLegWidth, die Breite des zweiten Schenkels.
- Das Fenster liegt auf einem Layer des Projekts (layerRef), und seine Verweise auf Baustoffe (Rahmen, Glas, Fensterbänke) nennen bestehende Einträge der CAD-Attribute, ebenso die seines Typs.
- Mit „Detail fördern“ (promotePart) bekommt ein Detail des Fensters eine eigene ID als part: frame (Rahmen), glazing (Verglasung), sill-interior (Fensterbank innen) oder sill-exterior (Fensterbank außen). Seine Werte stehen dann dort und ändern sich weiter auch über das Fenster.

## Bauteilart `door` (Tür)

### Felder

- `width` (Breite), im Record `parameters.opening.width`: Länge in m; Grenzen: > 0
- `height` (Höhe), im Record `parameters.opening.height`: Länge in m; Grenzen: > 0
- `installationGap` (Einbaufuge), im Record `parameters.installationGap`: Länge in m; Grenzen: ≥ 0
- `clearWidth` (Lichte Breite), kein Feld des Records (folgt aus anderen Feldern): Länge in m
- `clearHeight` (Lichte Höhe), kein Feld des Records (folgt aus anderen Feldern): Länge in m
- `heightReference` (Bezug der Höhe), im Record `parameters.heightReference`: eins von `wallBase` (Wandunterkante), `storey` (Geschoss), `projectZero` (Projektnull), `slabTop` (Oberkante der Decke)
- `heightAnchor` (Anker der Höhe), im Record `parameters.heightAnchor`: eins von `bottom` (Unterkante fest), `top` (Oberkante fest)
- `thresholdHeight` (Schwellenhöhe), im Record `parameters.thresholdHeight`: Länge in m; nur mit heightAnchor ≠ top
- `headHeight` (Sturzhöhe), im Record `parameters.headHeight`: Länge in m; nur mit heightAnchor = top
- `doorKind` (Art der Tür), im Record `parameters.doorKind`: eins von `single` (Einflügelig), `double` (Zweiflügelig), `sliding` (Schiebetür)
- `slidingKind` (Laufart), im Record `parameters.slidingKind`: eins von `surface` (Vor der Wand), `pocket` (In die Wand); nur mit doorKind = sliding
- `slideTo` (Schieberichtung), im Record `parameters.slideTo`: eins von `left` (Zum Anfang), `right` (Zum Ende); nur mit doorKind = sliding
- `overlap` (Überdeckung), im Record `parameters.overlap`: Länge in m; Grenzen: ≥ 0; nur mit doorKind = sliding
- `hingeSide` (Bandseite), im Record `parameters.hingeSide`: eins von `left` (Links), `right` (Rechts); nur mit doorKind ≠ sliding
- `swingSide` (Aufschlagseite), im Record `parameters.swingSide`: eins von `left` (Links), `right` (Rechts); nur mit slidingKind ≠ pocket
- `handing` (Drehrichtung), kein Feld des Records (folgt aus anderen Feldern): eins von `dinLeft` (DIN links), `dinRight` (DIN rechts); nur mit doorKind ≠ sliding
- `insetReference` (Einbauposition), im Record `parameters.insetReference`: eins von `exterior` (Außen), `interior` (Innen), `center` (Mitte), `core` (Kernschicht)
- `insetOffset` (Abstand zur Einbauposition), im Record `parameters.insetOffset`: Länge in m
- `activeLeafShare` (Anteil Gangflügel), im Record `parameters.activeLeafShare`: Zahl; Grenzen: > 0, < 1; nur mit doorKind = double
- `leaf.kind` (Blattart), im Record `parameters.leaf.kind`: eins von `plain` (Glatt), `glazedCutout` (Mit Glasausschnitt), `allGlass` (Ganzglas), `panelled` (Kassetten)
- `leaf.thickness` (Blattdicke), im Record `parameters.leaf.thickness`: Länge in m; Grenzen: > 0
- `leaf.materialRef` (Baustoff Türblatt), im Record `parameters.leaf.materialRef`: ID eines Eintrags Building Material; darf leer sein
- `leaf.cutout.x` (Ausschnitt ab Bandkante), im Record `parameters.leaf.cutout.x`: Länge in m; nur mit leaf.kind = glazedCutout
- `leaf.cutout.y` (Ausschnitt ab Blattunterkante), im Record `parameters.leaf.cutout.y`: Länge in m; nur mit leaf.kind = glazedCutout
- `leaf.cutout.width` (Breite Ausschnitt), im Record `parameters.leaf.cutout.width`: Länge in m; Grenzen: > 0; nur mit leaf.kind = glazedCutout
- `leaf.cutout.height` (Höhe Ausschnitt), im Record `parameters.leaf.cutout.height`: Länge in m; Grenzen: > 0; nur mit leaf.kind = glazedCutout
- `leaf.cutout.glazing` (Verglasung Ausschnitt), im Record `parameters.leaf.cutout.glazing`: ID eines Eintrags Building Material; darf leer sein; nur mit leaf.kind = glazedCutout
- `leaf.panels.rows` (Kassettenzeilen), im Record `parameters.leaf.panels.rows`: ganze Zahl; Grenzen: ≥ 1; nur mit leaf.kind = panelled
- `leaf.panels.columns` (Kassettenspalten), im Record `parameters.leaf.panels.columns`: ganze Zahl; Grenzen: ≥ 1; nur mit leaf.kind = panelled
- `leaf.panels.stileWidth` (Friesbreite), im Record `parameters.leaf.panels.stileWidth`: Länge in m; Grenzen: > 0; nur mit leaf.kind = panelled
- `leaf.panels.depth` (Kassettentiefe), im Record `parameters.leaf.panels.depth`: Länge in m; Grenzen: > 0; nur mit leaf.kind = panelled
- `undercut` (Bodenluft), im Record `parameters.undercut`: Länge in m; Grenzen: ≥ 0
- `handle` (Griff), im Record `parameters.handle`: true oder false
- `doorFrame.kind` (Zargenart), im Record `parameters.doorFrame.kind`: eins von `block` (Blockzarge), `wraparound` (Umfassungszarge)
- `doorFrame.width` (Ansichtsbreite), im Record `parameters.doorFrame.width`: Länge in m; Grenzen: > 0
- `doorFrame.depth` (Zargentiefe), im Record `parameters.doorFrame.depth`: Länge in m; Grenzen: > 0; nur mit doorFrame.kind = block
- `doorFrame.materialRef` (Baustoff Zarge), im Record `parameters.doorFrame.materialRef`: ID eines Eintrags Building Material; darf leer sein
- `swingSymbol.angle` (Öffnungswinkel), im Record `parameters.swingSymbol.angle`: Winkel in Grad; Grenzen: > 0, ≤ 180; nur mit doorKind ≠ sliding
- `swingSymbol.arc` (Aufschlagbogen), im Record `parameters.swingSymbol.arc`: eins von `solid` (Voll), `dashed` (Gestrichelt), `none` (Aus); nur mit doorKind ≠ sliding
- `swingSymbol.pen` (Stift des Symbols), im Record `parameters.swingSymbol.pen`: Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255; nur mit doorKind ≠ sliding
- `interiorAngle` (Winkel innen), im Record `parameters.reveal.interiorAngle`: Winkel in Grad; Grenzen: ≥ 0, ≤ 60
- `exteriorAngle` (Winkel außen), im Record `parameters.reveal.exteriorAngle`: Winkel in Grad; Grenzen: ≥ 0, ≤ 60
- `headAngle` (Winkel Sturz), im Record `parameters.reveal.headAngle`: Winkel in Grad; Grenzen: ≥ 0, ≤ 60
- `sillAngle` (Winkel Brüstung), im Record `parameters.reveal.sillAngle`: Winkel in Grad; Grenzen: ≥ 0, ≤ 60
- `rebateDepth` (Anschlag), im Record `parameters.reveal.rebateDepth`: Länge in m; Grenzen: ≥ 0
- `wrapLayer` (Umgeschlagene Schicht), im Record `parameters.reveal.wrapLayer`: ganze Zahl; darf leer sein; Grenzen: ≥ 1
- `layerRef` (Layer), im Record `layerRef`: ID eines Eintrags Layer
- `typeRef` (Typ), im Record `references.typeRef`: ID eines Eintrags Door Type; darf leer sein
- `renovationStatus` (Umbau-Status), im Record `renovationStatus`: eins von `existing` (Bestand), `demolish` (Abbruch), `new` (Neu)
- `description` (Beschreibung), im Record `description`: Text; darf leer sein

### Regeln

- Die Tür ist ein Subblock einer bestehenden Wand (references.hostRef) und liegt in deren Koordinaten (placement.coordinateFrame host).
- Die Öffnung darf über Länge und Höhe ihrer Wand hinausragen; das ist weder Fehler noch Warnung, nur der abgeleitete Wert protrudes (Richtungen top, bottom, start, end) und nichts, das zu reparieren ist. Ein Validation Error (Code subblockDetached), der jede Änderung blockiert, nach der er auftritt, ist nur eine Öffnung, deren Rohbaumaß (Länge entlang der Achse, Höhe über der Wandunterkante) keinen Punkt mit der Wand gemeinsam hat; Berühren an einer Kante oder Ecke genügt.
- Zwei Öffnungen derselben Wand dürfen sich nicht überschneiden (Fehler, Code openingsOverlap); Öffnungen, die sich nur berühren oder übereinander liegen, sind gültig.
- Die Schwellenhöhe (thresholdHeight) misst bis zur Unterkante der Öffnung; deren Oberkante liegt um ihre Höhe (opening.height) darüber. Eine neue Tür misst ab der Oberkante der Decke unter ihr (heightReference slabTop): der Decke auf dem Base Storey der Wand, deren Umriss die Mitte der Tür im Grundriss enthält und deren Oberkante dort unter der Oberkante der Wand liegt, bei mehreren der, deren Oberkante der Wandunterkante am nächsten liegt. Eine Decke über dem Raum (Oberkante auf oder über der Oberkante der Wand) zählt nicht; ohne Decke darunter misst die Schwelle ab der Unterkante der Wand, der Höhe ihrer Achse (Base Storey plus baseOffset). Mit heightReference wallBase, storey oder projectZero misst sie stattdessen von der Wandunterkante, der Höhe (elevation) des Base Storey oder von Projektnull.
- Die Tür ist eine Drehflügeltür, einflügelig (doorKind single) oder zweiflügelig (double, Anteil des Gangflügels activeLeafShare größer als 0 und kleiner als 1, nur bei double), oder eine Schiebetür (doorKind sliding, siehe unten); bei der Drehflügeltür ist die Bandseite (hingeSide) die Kante der Öffnung zum Anfang der Wandachse (left) oder zu ihrem Ende (right), bei zweiflügeligen die des Gangflügels, die Aufschlagseite (swingSide) die Wandseite, left oder right gesehen vom Anfang der Achse zum Ende, zu der die Türblätter aufgehen; ohne sie je left.
- Die Schiebetür (doorKind sliding) hat ein Blatt, das vor der Wand läuft (slidingKind surface, siehe unten für pocket): auf der Wandseite swingSide, ohne die Wand zu berühren, in die Richtung slideTo (left zum Anfang der Wandachse, right zu ihrem Ende) und mit der Überdeckung overlap (ab 0, Standard 0,05 m) des Blatts über beide Ränder der Öffnung; Blattarten, Zarge, Bodenluft und Griff wie bei der Drehflügeltür. Bandseite (hingeSide), Drehrichtung nach DIN (handing), Aufschlag-Symbol (swingSymbol) und Öffnungswinkel gelten nicht, slidingKind, slideTo und overlap nur bei der Schiebetür.
- Läuft das Blatt einer Schiebetür aus seiner geschlossenen Lage in die Richtung slideTo über das Ende der Wand hinaus, ist das nur eine Warnung (Code slideBeyondWall), keine Sperre; das lichte Maß rechnet wie bei der Drehflügeltür, der Hinweis narrowDoor gilt.
- Die Schiebetür, die in die Wand läuft (slidingKind pocket), hat eine Wandtasche: einen Hohlraum in der Mitte der Wand neben der Öffnung auf der Seite slideTo, so hoch wie die Öffnung, so lang wie das Blatt (Öffnungsbreite plus overlap; das geschlossene Blatt schließt an der anderen Kante der Öffnung und steckt um overlap in der Tasche) und so dick wie das Blatt plus pocketClearance der Projekt-Einstellungen (Standard 0,01 m) auf jeder Seite. Sie geht zu keiner Wandseite auf: die Aufschlagseite (swingSide) gilt für sie nicht. Die Tasche gehört zur Tür und wandert mit ihr; reicht sie über das Wandende, ragt die Tür heraus (protrudes, keine Warnung slideBeyondWall), und In Wand einpassen holt auch die Tasche ganz in die Wand.
- Überschneidet die Wandtasche eine andere Öffnung derselben Wand oder deren Tasche (Fehler, Code pocketOverlap) oder ist die Wand nicht dicker als die Tasche (Fehler, Code wallTooThinForPocket), ist die Änderung blockiert.
- Die Drehrichtung nach DIN (handing, dinLeft oder dinRight, gesehen von der Aufschlagseite) und das lichte Maß (clearWidth, clearHeight: Rohbaumaß minus Einbaufuge und Ansichtsbreite der Zarge links, rechts und oben, bei zweiflügeligen die Breite des Gangflügels) sind berechnet, nie gespeichert.
- Liegt das lichte Maß (clearWidth) unter minimumDoorClearWidth der Projekt-Einstellungen (Standard 0,80 m), gibt es nur einen Hinweis (Warnung mit Code narrowDoor); die Tür bleibt, wie sie ist.
- Das Türblatt (leaf.kind) ist glatt (plain), hat einen Glasausschnitt (glazedCutout, leaf.cutout mit x ab Bandkante, y ab Blattunterkante, width, height, glazing; ganz innerhalb jedes Blatts), ist ganz aus Glas (allGlass) oder hat Kassetten (panelled); Bodenluft (undercut) ab 0, Griff (handle) ein oder aus.
- Ein Türblatt mit Kassetten (leaf.kind panelled) hat leaf.panels: rows Zeilen und columns Spalten (ganze Zahlen ab 1) zwischen Friesen der Breite stileWidth am Rand und zwischen den Kassetten, je depth tief auf beiden Seiten des Blatts. Füllen die Friese das Blatt aus (keine Kassette breiter oder höher als 0, bei zweiflügeligen im schmaleren Blatt) oder ist 2 × depth nicht kleiner als leaf.thickness, ist das ein Validation Error (Code panelsDoNotFit).
- Türblatt (leaf.thickness) und Zarge (doorFrame.width, bei der Blockzarge doorFrame.kind block auch doorFrame.depth) sind größer als 0; die Einbauposition (insetReference, insetOffset) legt die Blockzarge in die Tiefe der Wand, die Umfassungszarge (wraparound) reicht von Wandfläche zu Wandfläche.
- Das Aufschlag-Symbol im Grundriss (swingSymbol) zeigt jedes Blatt um angle (größer als 0, höchstens 180 Grad) geöffnet, den Bogen voll (solid), gestrichelt (dashed) oder nicht (none), im Stift pen, ohne ihn im Konturstift der Wand.
- Die Tür liegt auf einem Layer des Projekts (layerRef), und ihre Verweise auf Baustoffe (Türblatt, Verglasung des Ausschnitts, Zarge) nennen bestehende Einträge der CAD-Attribute, ebenso die ihres Typs.
- Mit „Detail fördern“ (promotePart) bekommt ein Detail der Tür eine eigene ID als part: door-frame (Zarge) oder leaf (Türblatt). Seine Werte stehen dann dort und ändern sich weiter auch über die Tür.
- Die Übersicht nennt bei der Tür thresholdHeight, doorKind, swingSide, bei der Drehflügeltür hingeSide und die Drehrichtung nach DIN (handing), bei der Schiebetür statt dessen slidingKind (surface oder pocket) und slideTo, die Blattart leafKind (plain, glazedCutout, allGlass oder panelled) exteriorDirection und bei der Drehflügeltür swingDirection, beide Einheitsvektoren im Grundriss von der Wand weg, bei der Bogenwand an der Mitte der Tür. exteriorDirection ist wie beim Fenster die Außenseite der Wand: die Seite, die vom Bereich weg zeigt, den die Achsen der Wände des Geschosses umschließen; sie fehlt, wo beide Seiten oder keine in einem solchen Bereich liegen (Innenwand zwischen zwei Räumen, freistehende Wand). swingDirection zeigt zur Aufschlagseite (swingSide), in die das Blatt aufgeht; bei der Schiebetür fehlt sie, bei der Schiebetür in die Wand (pocket) auch swingSide. swingSide ist left oder right gesehen vom Anfang der Wandachse zum Ende, nicht von der Tür aus: Geht die Tür nach außen auf, ist swingDirection gleich exteriorDirection, geht sie nach innen auf, entgegengesetzt; in einem geschlossenen Wandzug gegen den Uhrzeigersinn geht sie mit swingSide right nach außen und mit left nach innen auf.

## Bauteilart `freeform` (Freiform)

### Felder

- `renovationStatus` (Umbau-Status), im Record `renovationStatus`: eins von `existing` (Bestand), `demolish` (Abbruch), `new` (Neu)
- `description` (Beschreibung), im Record `description`: Text; darf leer sein

Die übrigen Felder (Lage, Maße …) stehen nur im Record; read_component liest nur die Beschreibung und den Umbau-Status, den Record liest read_project_file.

### Regeln

- Die Freiform steht als Block (role block) auf einem Base Storey des Projekts (references.baseStorey) und nennt keinen Host (sonst blockWithHost).
- Die Freiform sitzt als Subblock (role subblock) in einem Bauteil beliebiger Art (references.hostRef), ohne eigenen Base Storey; die Datei liegt im Ordner ihres obersten Blocks (sonst subblockOutsideBlockFolder), und die Hosts bilden keine Schleife (sonst hostCycle).
- Die Freiform liegt auf einem Layer des Projekts (layerRef).
- Die Freiform ist ein Quader: parameters.size nennt Breite, Tiefe und Höhe in Metern, jede größer als 0.
- Kein Befehl legt eine Freiform an, verschiebt sie im Grundriss oder ändert ihre Größe; ihr Werkzeug ist noch nicht gebaut. In ein Bauteil aufnehmen und herauslösen geht mit moveIntoBlock.

## Bauteilart `genericObject`

### Felder

- `renovationStatus` (Umbau-Status), im Record `renovationStatus`: eins von `existing` (Bestand), `demolish` (Abbruch), `new` (Neu)
- `description` (Beschreibung), im Record `description`: Text; darf leer sein

Die übrigen Felder (Lage, Maße …) stehen nur im Record; read_component liest nur die Beschreibung und den Umbau-Status, den Record liest read_project_file.

### Regeln

- Das Objekt steht als Block (role block) auf einem Base Storey des Projekts (references.baseStorey) und nennt keinen Host (sonst blockWithHost).
- Das Objekt sitzt als Subblock (role subblock) in einem Bauteil beliebiger Art (references.hostRef), ohne eigenen Base Storey; die Datei liegt im Ordner seines obersten Blocks (sonst subblockOutsideBlockFolder), und die Hosts bilden keine Schleife (sonst hostCycle).
- Das Objekt liegt auf einem Layer des Projekts (layerRef).
- Das Objekt ist ein importiertes Mesh (parameters.kind assetReference) und nennt ein bestehendes Asset des Projekts (parameters.assetRef); einen Grundkörper (primitive) kennt es nicht, das ist eine Freiform (freeform).
- In ein Bauteil aufnehmen und herauslösen geht mit moveIntoBlock.

## Bauteilart `part` (Detail)

### Felder

- `part` (Detail), im Record `parameters.part`: eins von `frame` (Rahmen), `glazing` (Verglasung), `sill-interior` (Fensterbank innen), `sill-exterior` (Fensterbank außen), `door-frame` (Zarge), `leaf` (Türblatt)
- `frame.sides` (Ansichtsbreiten), kein Feld des Records (folgt aus anderen Feldern): eins von `coupled` (Gekoppelt), `perSide` (Je Seite); nur mit part = frame
- `frame.width` (Ansichtsbreite), im Record `parameters.frame.width`: Länge in m; Grenzen: > 0; nur mit frame.sides = coupled
- `frame.widths.top` (Ansichtsbreite oben), im Record `parameters.frame.widths.top`: Länge in m; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.bottom` (Ansichtsbreite unten), im Record `parameters.frame.widths.bottom`: Länge in m; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.left` (Ansichtsbreite links), im Record `parameters.frame.widths.left`: Länge in m; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.right` (Ansichtsbreite rechts), im Record `parameters.frame.widths.right`: Länge in m; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.depth` (Rahmentiefe), im Record `parameters.frame.depth`: Länge in m; Grenzen: > 0; nur mit part = frame
- `frame.materialRef` (Baustoff Rahmen), im Record `parameters.frame.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit part = frame
- `glazing.thickness` (Glasdicke), im Record `parameters.glazing.thickness`: Länge in m; Grenzen: > 0; nur mit part = glazing
- `glazing.materialRef` (Baustoff Glas), im Record `parameters.glazing.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit part = glazing
- `glazing.panes` (Scheiben), im Record `parameters.glazing.panes`: ganze Zahl; Grenzen: ≥ 1, ≤ 3; nur mit part = glazing
- `sillInterior.projection` (Ausladung innen), im Record `parameters.sillInterior.projection`: Länge in m; Grenzen: ≥ 0; nur mit part = sill-interior
- `sillInterior.thickness` (Dicke innen), im Record `parameters.sillInterior.thickness`: Länge in m; Grenzen: > 0; nur mit part = sill-interior
- `sillInterior.sideOverhang` (Seitlicher Überstand innen), im Record `parameters.sillInterior.sideOverhang`: Länge in m; Grenzen: ≥ 0; nur mit part = sill-interior
- `sillInterior.materialRef` (Baustoff innen), im Record `parameters.sillInterior.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit part = sill-interior
- `sillExterior.projection` (Ausladung außen), im Record `parameters.sillExterior.projection`: Länge in m; Grenzen: ≥ 0; nur mit part = sill-exterior
- `sillExterior.thickness` (Dicke außen), im Record `parameters.sillExterior.thickness`: Länge in m; Grenzen: > 0; nur mit part = sill-exterior
- `sillExterior.sideOverhang` (Seitlicher Überstand außen), im Record `parameters.sillExterior.sideOverhang`: Länge in m; Grenzen: ≥ 0; nur mit part = sill-exterior
- `sillExterior.materialRef` (Baustoff außen), im Record `parameters.sillExterior.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit part = sill-exterior
- `doorFrame.kind` (Zargenart), im Record `parameters.doorFrame.kind`: eins von `block` (Blockzarge), `wraparound` (Umfassungszarge); nur mit part = door-frame
- `doorFrame.width` (Ansichtsbreite), im Record `parameters.doorFrame.width`: Länge in m; Grenzen: > 0; nur mit part = door-frame
- `doorFrame.depth` (Zargentiefe), im Record `parameters.doorFrame.depth`: Länge in m; Grenzen: > 0; nur mit doorFrame.kind = block
- `doorFrame.materialRef` (Baustoff Zarge), im Record `parameters.doorFrame.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit part = door-frame
- `leaf.kind` (Blattart), im Record `parameters.leaf.kind`: eins von `plain` (Glatt), `glazedCutout` (Mit Glasausschnitt), `allGlass` (Ganzglas), `panelled` (Kassetten); nur mit part = leaf
- `leaf.thickness` (Blattdicke), im Record `parameters.leaf.thickness`: Länge in m; Grenzen: > 0; nur mit part = leaf
- `leaf.materialRef` (Baustoff Türblatt), im Record `parameters.leaf.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit part = leaf
- `leaf.cutout.x` (Ausschnitt ab Bandkante), im Record `parameters.leaf.cutout.x`: Länge in m; nur mit leaf.kind = glazedCutout
- `leaf.cutout.y` (Ausschnitt ab Blattunterkante), im Record `parameters.leaf.cutout.y`: Länge in m; nur mit leaf.kind = glazedCutout
- `leaf.cutout.width` (Breite Ausschnitt), im Record `parameters.leaf.cutout.width`: Länge in m; Grenzen: > 0; nur mit leaf.kind = glazedCutout
- `leaf.cutout.height` (Höhe Ausschnitt), im Record `parameters.leaf.cutout.height`: Länge in m; Grenzen: > 0; nur mit leaf.kind = glazedCutout
- `leaf.cutout.glazing` (Verglasung Ausschnitt), im Record `parameters.leaf.cutout.glazing`: ID eines Eintrags Building Material; darf leer sein; nur mit leaf.kind = glazedCutout
- `leaf.panels.rows` (Kassettenzeilen), im Record `parameters.leaf.panels.rows`: ganze Zahl; Grenzen: ≥ 1; nur mit leaf.kind = panelled
- `leaf.panels.columns` (Kassettenspalten), im Record `parameters.leaf.panels.columns`: ganze Zahl; Grenzen: ≥ 1; nur mit leaf.kind = panelled
- `leaf.panels.stileWidth` (Friesbreite), im Record `parameters.leaf.panels.stileWidth`: Länge in m; Grenzen: > 0; nur mit leaf.kind = panelled
- `leaf.panels.depth` (Kassettentiefe), im Record `parameters.leaf.panels.depth`: Länge in m; Grenzen: > 0; nur mit leaf.kind = panelled
- `description` (Beschreibung), im Record `description`: Text; darf leer sein

### Regeln

- Das Detail (part) ist ein gefördertes Teil eines Fensters oder einer Tür mit eigener ID und Datei: parameters.part nennt es, beim Fenster frame (Rahmen), glazing (Verglasung), sill-interior (Fensterbank innen) oder sill-exterior (Fensterbank außen), bei der Tür door-frame (Zarge) oder leaf (Türblatt).
- Es sitzt als Subblock (role subblock) in genau dem Fenster oder der Tür, aus dem es gefördert wurde (references.hostRef); die Datei liegt im Ordner des obersten Blocks. Nur ein Detail, das der Host hat, und jedes nur einmal (sonst duplicatePart).
- Die eigenen Werte des Details stehen nur noch im part, unter demselben Pfad wie vorher im Host (parameters.frame.width), auch ohne Werte als leeres Objekt; der Host hat das Feld nicht mehr (sonst detailInHost). Es gilt der Wert im part vor dem Wert im Typ des Hosts vor dem Standardwert. Einstellungen am Host und am part ändern dieselben Werte.
- Layer, Geschoss, Typ, Umbau-Status und AI Access des Hosts gelten auch für das Detail; layerRef, renovationStatus, baseStorey, topStorey und typeRef stehen nie im part.
- Ein gefördertes Detail lässt sich nicht wegnehmen (Fensterbank aus, leeres Fenster, Typ ohne das Detail). „Detail zurücknehmen“ (demotePart) gibt seine Werte dem Host zurück und geht nur ohne eigene Subblocks; Löschen des part tut dasselbe und löscht seine Subblocks mit.

## Bauteilart `stair` (Treppe)

### Felder

- `form` (Form), im Record `parameters.form`: eins von `landing` (Mit Podest), `winder` (Gewendelt (experimentell)), `spiral` (Spindel (experimentell))
- `walkingLineSide` (Lage der Lauflinie), im Record `parameters.walkingLineSide`: eins von `center` (Mitte), `left` (Links), `right` (Rechts)
- `width` (Laufbreite), im Record `parameters.width`: Länge in m; Grenzen: > 0
- `spiral.turn` (Drehsinn), im Record `parameters.spiral.turn`: eins von `left` (Links herum), `right` (Rechts herum); nur mit form = spiral
- `spiral.angle` (Drehwinkel), im Record `parameters.spiral.angle`: Winkel in Grad; Grenzen: > 0; nur mit form = spiral
- `baseStorey` (Bezugsgeschoss), im Record `references.baseStorey`: ID eines Storey
- `baseOffset` (Versatz), im Record `parameters.baseOffset`: Länge in m
- `topStorey` (Oberes Geschoss), im Record `references.topStorey`: ID eines Storey
- `topOffset` (Versatz oben), im Record `parameters.topOffset`: Länge in m
- `riserMode` (Steigung nach), im Record `parameters.riserMode`: eins von `targetRiser` (Zielsteigung), `stepRule` (Schrittmaßregel)
- `targetRiser` (Zielsteigung), im Record `parameters.targetRiser`: Länge in m; Grenzen: > 0; nur mit riserMode = targetRiser
- `stepRule` (Schrittmaß), im Record `parameters.stepRule`: Länge in m; Grenzen: > 0; nur mit riserMode = stepRule
- `riserCountOverride` (Steigungen überschreiben), im Record `parameters.riserCountOverride`: ganze Zahl; darf leer sein; Grenzen: ≥ 2
- `goingOverride` (Auftritt überschreiben), im Record `parameters.goingOverride`: Länge in m; darf leer sein; Grenzen: > 0
- `totalHeight` (Gesamthöhe), kein Feld des Records (folgt aus anderen Feldern): Länge in m
- `riserCount` (Anzahl Steigungen), kein Feld des Records (folgt aus anderen Feldern): ganze Zahl
- `riserHeight` (Steigungshöhe), kein Feld des Records (folgt aus anderen Feldern): Länge in m
- `going` (Auftritt), kein Feld des Records (folgt aus anderen Feldern): Länge in m
- `runLength` (Lauflänge), kein Feld des Records (folgt aus anderen Feldern): Länge in m
- `construction` (Konstruktionsart), im Record `parameters.construction`: eins von `solid` (Massiv), `stringer` (Wangentreppe)
- `waist.thickness` (Dicke Laufplatte), im Record `parameters.waist.thickness`: Länge in m; Grenzen: > 0; nur mit construction = solid
- `waist.materialRef` (Baustoff Laufplatte), im Record `parameters.waist.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit construction = solid
- `stringer.side` (Seite der Wange), im Record `parameters.stringer.side`: eins von `both` (Beidseitig), `left` (Links), `right` (Rechts); nur mit construction = stringer
- `stringer.height` (Höhe Wange), im Record `parameters.stringer.height`: Länge in m; Grenzen: > 0; nur mit construction = stringer
- `stringer.thickness` (Dicke Wange), im Record `parameters.stringer.thickness`: Länge in m; Grenzen: > 0; nur mit construction = stringer
- `stringer.materialRef` (Baustoff Wange), im Record `parameters.stringer.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit construction = stringer
- `tread.thickness` (Dicke Trittstufe), im Record `parameters.tread.thickness`: Länge in m; Grenzen: > 0
- `tread.nosing` (Unterschneidung), im Record `parameters.tread.nosing`: Länge in m; Grenzen: ≥ 0
- `tread.materialRef` (Baustoff Stufe), im Record `parameters.tread.materialRef`: ID eines Eintrags Building Material; darf leer sein
- `riser.closed` (Setzstufe geschlossen), im Record `parameters.riser.closed`: true oder false
- `riser.thickness` (Dicke Setzstufe), im Record `parameters.riser.thickness`: Länge in m; Grenzen: > 0; nur mit riser.closed = true
- `landing.length` (Podestlänge), im Record `parameters.landing.length`: Länge in m; darf leer sein; Grenzen: > 0; nur mit form = landing
- `landing.thickness` (Dicke Podest), im Record `parameters.landing.thickness`: Länge in m; Grenzen: > 0; nur mit form = landing
- `landing.materialRef` (Baustoff Podest), im Record `parameters.landing.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit form = landing
- `handrail.enabled` (Handlauf), im Record `parameters.handrail.enabled`: true oder false
- `handrail.side` (Seite Handlauf), im Record `parameters.handrail.side`: eins von `both` (Beidseitig), `left` (Links), `right` (Rechts); nur mit handrail.enabled = true
- `handrail.height` (Höhe Handlauf), im Record `parameters.handrail.height`: Länge in m; Grenzen: > 0; nur mit handrail.enabled = true
- `handrail.profileRef` (Profil Handlauf), im Record `parameters.handrail.profileRef`: Text; darf leer sein; nur mit handrail.enabled = true
- `handrail.wallOffset` (Abstand zur Wand), im Record `parameters.handrail.wallOffset`: Länge in m; Grenzen: ≥ 0; nur mit handrail.enabled = true
- `handrail.materialRef` (Baustoff Handlauf), im Record `parameters.handrail.materialRef`: ID eines Eintrags Building Material; darf leer sein; nur mit handrail.enabled = true
- `plan.numbers` (Stufennummern), im Record `parameters.plan.numbers`: true oder false
- `layerRef` (Layer), im Record `layerRef`: ID eines Eintrags Layer
- `cutContourPen` (Konturstift), im Record `parameters.cutContourPen`: Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `cutContourLineTypeRef` (Linientyp der Kontur), im Record `parameters.cutContourLineTypeRef`: ID eines Eintrags Line Type; darf leer sein
- `renovationStatus` (Umbau-Status), im Record `renovationStatus`: eins von `existing` (Bestand), `demolish` (Abbruch), `new` (Neu)
- `description` (Beschreibung), im Record `description`: Text; darf leer sein

### Regeln

- Die Treppe steht auf einem Base Storey des Projekts (references.baseStorey plus baseOffset) und führt zu einem Top Storey (references.topStorey plus topOffset), der höher liegt; ihre Höhe folgt daraus und wird nie gespeichert.
- Die Lauflinie (placement.walkingLine) hat mindestens zwei Punkte [x, y] vom Antritt unten zum Austritt oben, keiner auf dem vorigen; walkingLineSide sagt, wo sie im Lauf liegt, aufwärts gesehen: center in der Mitte, left an seiner linken Kante (die Treppe liegt rechts von ihr), right an seiner rechten.
- Die Laufbreite (width) ist größer als 0.
- Die Anzahl Steigungen folgt aus riserMode: targetRiser nimmt so viele, dass keine höher ist als targetRiser (aufgerundet), stepRule die Anzahl, bei der 2 Steigungen + 1 Auftritt am nächsten bei stepRule liegen (Standard 0.63 m); riserCountOverride (ganze Zahl ab 2) gewinnt.
- Alle Steigungen sind gleich hoch (riserHeight = totalHeight / riserCount); die letzte führt auf das obere Geschoss, eine Treppe hat darum eine Trittstufe weniger als Steigungen, und jedes Podest ersetzt eine weitere.
- Der Auftritt (going) ist die Länge der Läufe ohne Podeste (runLength) durch die Anzahl Trittstufen, für alle Stufen gleich; goingOverride (größer als 0, bei stepRule kleiner als stepRule) gewinnt, und der letzte Lauf endet dann, wo seine Stufen enden, vor oder nach dem gezeichneten Austritt.
- An jedem Knick der Lauflinie liegt ein Podest; es ist an seiner Außenkante landing.length lang (ohne: so lang wie die Laufbreite) und reicht mindestens bis zur Innenecke. Ein Lauf zwischen zwei Podesten hat mindestens drei Steigungen; ist dafür kein Platz, sind beide ein Podest (Halbpodest der U-Treppe).
- Jedes Stück der Lauflinie braucht Platz für die Podeste an seinen Enden, die Lauflinie läuft nicht auf sich selbst zurück, und neben den Podesten bleibt Länge für die Stufen.
- Die Form (form) ist landing (Podest an jedem Knick) oder winder (gewendelt, experimentell): statt des Podests liegen am Knick Keilstufen, die Treppe hat dann kein Podest und landing keine Wirkung. Der Auftritt gilt auf der Lauflinie, über den Knick hinweg gemessen; an der Innenseite bleiben jeder Keilstufe 0.1 m. Dafür verziehen sich so viele Stufen vor und nach dem Knick wie nötig; reicht ein Stück der Lauflinie nicht, ist das ein Fehler, ebenso ein Auftritt bis 0.1 m.
- form spiral ist eine Spindeltreppe (experimentell): walkingLine hat dann genau zwei Punkte, den Antritt und die Mitte der Säule, nicht den Austritt; ihr Abstand ist der Radius der Lauflinie. spiral.turn ist der Drehsinn aufwärts gesehen (left: die Säule liegt links, Standard; right), spiral.angle der Drehwinkel vom Antritt bis zum Austritt in Grad (Standard 360); goingOverride gewinnt gegen ihn. Die Säule füllt, was die Laufbreite innen übrig lässt, mindestens 0.05 m Radius: bei walkingLineSide center ist der Radius also mindestens width / 2 + 0.05. Sie reicht von der unteren bis zur oberen Höhe und hat den Baustoff der Laufplatte, bei stringer den der Wange; eine Wange liegt nur außen. Über eine volle Drehung hinaus muss die Höhe reichen, dass die Treppe sich nicht selbst berührt.
- Die Konstruktionsart (construction) ist solid mit Laufplatte (waist) oder stringer mit Wangen (stringer); die Werte von waist gelten nur bei solid, die von stringer nur bei stringer, riser.thickness nur mit riser.closed und die übrigen von handrail nur mit handrail.enabled.
- Wangen (stringer) liegen innerhalb der Laufbreite, links, rechts oder beidseitig (stringer.side, aufwärts gesehen); Stufen und Podeste liegen zwischen ihnen. stringer.height misst quer zur Neigung, stringer.thickness quer zum Lauf: eine Wange ist dünner als width, zwei zusammen auch.
- Dicken und Höhen von waist, stringer, tread, riser, landing und handrail sind größer als 0, tread.nosing (Unterschneidung) und handrail.wallOffset mindestens 0; tread.thickness ist kleiner als die Steigungshöhe (riserHeight), riser.thickness einer geschlossenen Setzstufe kleiner als der Auftritt (going).
- Der Handlauf (handrail) ist ein Rundrohr von 0.042 m Durchmesser, links, rechts oder beidseitig (handrail.side, aufwärts gesehen), innerhalb der Laufbreite: handrail.wallOffset ist der lichte Abstand zur Kante der Treppe und lässt ihm Platz in width, beidseitig in der halben. handrail.height misst senkrecht von der Vorderkante der Stufen und vom Podest bis zu seiner Oberkante und reicht, dass er Stufen und Wangen nicht berührt.
- Die Treppe liegt auf einem Layer des Projekts (layerRef), und die Baustoffe ihrer Teile (materialRef von tread, landing, waist, stringer und handrail) nennen bestehende Einträge; Profile gibt es im Projekt noch nicht, handrail.profileRef bleibt darum leer (Standardprofil).
- Die Übersicht nennt bei der Treppe baseStorey und topStorey (mit baseOffset und topOffset, wenn nicht 0), walkingLine, walkingLineSide, form, construction, width und berechnet totalHeight, riserCount, riserHeight, going, runLength (Lauflänge ohne Podeste) und landings (Anzahl Podeste); die Länge der gezeichneten Lauflinie ist ohne goingOverride runLength plus die Podeste.
- createStair legt eine Treppe aus Lauflinie, Base Storey und Top Storey an, ihre übrigen Werte sind Parameter. changeObjectParameters ändert ihre Werte, nicht die Lauflinie; editWalkingLine ändert die Lauflinie: insertPoint setzt einen Knick auf das Stück segment, movePoint verschiebt den Punkt index, deletePoint löscht ihn, solange zwei Punkte bleiben (von 0 ab dem Antritt gezählt). Verschieben, Drehen und Spiegeln nehmen die Lauflinie mit, Spiegeln tauscht dabei links und rechts (walkingLineSide, stringer.side, handrail.side).
- Normwerte prüft Formwerk nicht: Steile Steigungen und schmale Läufe sind weder Fehler noch Warnung. Den Ausschnitt in der Decke darüber macht die Treppe nicht, er ist eine Aussparung der Decke.

## Attributarten

## Attributart `layer` (Layer)

Die Einträge stehen in `cad/layers.json`, unter `entries`, mit IDs wie `layer-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `visible` (Sichtbar): true oder false
- `wireframe` (3D als Drahtmodell): true oder false
- `intersectionGroup` (Verschneidungsgruppe): ganze Zahl; Grenzen: ≥ 0
- `locked` (Gesperrt): true oder false
- `folder` (Ordner): Text; darf leer sein

## Attributart `penSet` (Pen Set)

Die Einträge stehen in `cad/pen-sets.json`, unter `entries`, mit IDs wie `pen-set-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `pens` (Stifte): Tabelle, eine Zeile je Zeile mit diesen Spalten
  - `number` (Nummer): ganze Zahl; Grenzen: ≥ 1, ≤ 255
  - `color` (Farbe): Farbe `#rrggbb`
  - `width` (Dicke (mm)): Zahl; Grenzen: > 0
  - `description` (Beschreibung): Text; darf leer sein

### Begriff

**Pen Set (Stiftset)**:
Benannte Zuordnung aller Stiftnummern zu Farbe und Dicke.
_Avoid_: Pen Table

## Attributart `hatchPattern` (Hatch Pattern)

Die Einträge stehen in `cad/hatch-patterns.json`, unter `entries`, mit IDs wie `hatch-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `kind` (Art): eins von `solid` (Vollfläche), `lines` (Linienscharen)
- `lines` (Linienscharen): Tabelle, eine Zeile je Zeile mit diesen Spalten; darf leer sein; nur mit kind = lines
  - `angle` (Winkel): Winkel in Grad
  - `spacing` (Abstand): Zahl; Grenzen: > 0
  - `offset` (Versatz): Zahl
- `scale` (Gebunden an): eins von `paper` (Papier (mm)), `model` (Modell (m))
- `foregroundPen` (Vordergrundstift): Nummer eines Stifts, ganze Zahl; Grenzen: ≥ 1, ≤ 255
- `backgroundPen` (Hintergrundstift): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `opacity` (Deckkraft (%)): ganze Zahl; Grenzen: ≥ 0, ≤ 100
- `useWith.drafting` (Verwenden mit Zeichnungsschraffur): true oder false
- `useWith.cut` (Verwenden mit Schnittschraffur): true oder false
- `useWith.cover` (Verwenden mit Deckschraffur): true oder false

### Begriff

**Hatch Pattern (Schraffur-Muster)**:
Gespeichertes Muster für Schnittflächen und 2D-Schraffuren, selbst aus Nodes aufgebaut.

## Attributart `surface` (Surface)

Die Einträge stehen in `cad/surfaces.json`, unter `entries`, mit IDs wie `surface-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `color` (Farbe): Farbe `#rrggbb`
- `texture` (Textur): eins von `builtin:beton` (Beton), `builtin:ziegel` (Ziegel), `builtin:putz` (Putz), `builtin:holz` (Holz), `builtin:daemmung` (Dämmung), `builtin:metall` (Metall), `builtin:lochblech` (Lochblech), `builtin:gitterrost` (Gitterrost); darf leer sein
- `textureSize.0` (Texturbreite): Länge in m; Grenzen: > 0
- `textureSize.1` (Texturhöhe): Länge in m; Grenzen: > 0
- `textureAlpha` (Transparenz aus der Textur): true oder false; darf leer sein; nur mit texture
- `roughness` (Rauheit): Zahl; Grenzen: ≥ 0, ≤ 1
- `metalness` (Metall): Zahl; Grenzen: ≥ 0, ≤ 1
- `transparency` (Transparenz): Zahl; Grenzen: ≥ 0, ≤ 1
- `emission.color` (Leuchtfarbe): Farbe `#rrggbb`; darf leer sein
- `emission.strength` (Leuchtstärke): Zahl; darf leer sein; Grenzen: ≥ 0

### Begriff

**Surface (Oberfläche)**:
Aussehen in 3D: Farbe, Textur, Rauheit, Metall, Transparenz, Emission (Leuchten); Transparenz auch aus dem Alphakanal der Textur.

## Attributart `buildingMaterial` (Building Material)

Die Einträge stehen in `cad/building-materials.json`, unter `entries`, mit IDs wie `material-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `cutHatchRef` (Schnittschraffur): ID eines Eintrags Hatch Pattern für cut
- `cutForegroundPen` (Vordergrundstift): Nummer eines Stifts, ganze Zahl; Grenzen: ≥ 1, ≤ 255
- `cutBackgroundPen` (Hintergrundstift): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `surfaceRef` (Oberfläche): ID eines Eintrags Surface
- `priority` (Verschneidungspriorität): ganze Zahl; Grenzen: ≥ 0, ≤ 999
- `physical.conductivity` (Wärmeleitfähigkeit (W/mK)): Zahl; darf leer sein; Grenzen: ≥ 0
- `physical.density` (Rohdichte (kg/m³)): Zahl; darf leer sein; Grenzen: ≥ 0
- `physical.heatCapacity` (Wärmekapazität (J/kgK)): Zahl; darf leer sein; Grenzen: ≥ 0
- `environmental.embodiedEnergy` (Graue Energie (MJ/kg)): Zahl; darf leer sein; Grenzen: ≥ 0
- `environmental.embodiedCarbon` (CO₂-Äquivalent (kg CO₂-eq/kg)): Zahl; darf leer sein; Grenzen: ≥ 0

### Begriff

**Building Material (Baustoff)**:
CAD Attribute, das 2D und 3D verbindet: Schnittschraffur, Stifte der Schnittfläche, Surface, Verschneidungspriorität. Ist ein Parameter im Node, kein eigener Node.
_Avoid_: Material

## Attributart `assembly` (Assembly)

Die Einträge stehen in `cad/assemblies.json`, unter `entries`, mit IDs wie `assembly-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `layers` (Schichten): Tabelle, eine Zeile je Schicht mit diesen Spalten
  - `materialRef` (Baustoff): ID eines Eintrags Building Material
  - `thickness` (Dicke): Länge in m; Grenzen: > 0
  - `kind` (Schichtart): eins von `core` (Kern), `other` (andere Schicht), `finish` (Endbearbeitung)
  - `boundaryPen` (Stift der Schichtlinie): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
  - `boundaryLineTypeRef` (Linientyp der Schichtlinie): ID eines Eintrags Line Type; darf leer sein
  - `endPen` (Stift der Endlinie): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
  - `endLineTypeRef` (Linientyp der Endlinie): ID eines Eintrags Line Type; darf leer sein
  - `hatchOrientation` (Ausrichtung der Schnittschraffur): eins von `global` (Global), `element` (Am Element); darf leer sein
- `useWith.wall` (Verwenden mit Wand): true oder false
- `useWith.slab` (Verwenden mit Decke): true oder false
- `useWith.roof` (Verwenden mit Dach): true oder false

### Begriff

**Assembly (Aufbau)**:
CAD Attribute mit geordneten Schichten, je Building Material, Dicke und Layer Kind (Schichtart), auf das eine Wand, eine Decke und später ein Dach statt einer Dicke verweisen können (`assemblyRef`; für welche, sagt `useWith`). In der Wand liegen die Schichten in ihrer Reihenfolge von der linken zur rechten Längsseite, in Richtung der Achse vom Anfang zum Ende gesehen; in der Decke von oben nach unten.
_Avoid_: Composite, Mehrschichtaufbau

## Attributart `lineType` (Line Type)

Die Einträge stehen in `cad/line-types.json`, unter `entries`, mit IDs wie `line-type-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `kind` (Art): eins von `solid` (Durchgezogen), `dashed` (Gestrichelt)
- `dashes` (Striche): Tabelle, eine Zeile je Zeile mit diesen Spalten; darf leer sein; nur mit kind = dashed
  - `dash` (Strich): Zahl; Grenzen: > 0
  - `gap` (Lücke): Zahl; Grenzen: > 0
- `scale` (Gebunden an): eins von `paper` (Papier (mm)), `model` (Modell (m))

### Begriff

**Line Type (Linientyp)**:
CAD Attribute, das festlegt, wie eine Linie gezeichnet wird: durchgezogen, gestrichelt oder als Symbollinie.
_Avoid_: Linienart, Line Style

## Attributart `criteriaSet` (Criteria Set)

Die Einträge stehen in `cad/criteria.json`, unter `entries`, mit IDs wie `criteria-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `criteria` (Kriterien): Tabelle, eine Zeile je Zeile mit diesen Spalten
  - `field` (Feld): eins von `type` (Typ), `layer` (Layer), `assembly` (Aufbau), `buildingMaterial` (Baustoff), `storey` (Geschoss), `height` (Höhe), `thickness` (Dicke), `name` (Name), `renovationStatus` (Umbau-Status), `function` (Funktion), `windowType` (Fenstertyp), `doorType` (Türtyp), `typeRef` (Fenster-/Türtyp), `host` (Host), `block` (Block), `id` (ID), `part` (Detail)
  - `operator` (Vergleich): eins von `is` (ist), `isNot` (ist nicht), `lessThan` (kleiner als), `greaterThan` (größer als), `contains` (enthält)
  - `value` (Wert): Wert eines Kriteriums, Zahl oder Text je nach Feld; darf leer sein

### Begriff

**Criteria Set (Kriterien-Set)**:
Gespeicherte Bedingungen, welche Bauteile gemeint sind, z. B. „alle tragenden Wände im EG“.
_Avoid_: Filter, Query

## Attributart `layerCombination` (Layer Combination)

Die Einträge stehen in `cad/layer-combinations.json`, unter `entries`, mit IDs wie `layer-combination-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `layers` (Layer): Tabelle, eine Zeile je Zeile mit diesen Spalten
  - `layerRef` (Layer): ID eines Eintrags Layer
  - `visible` (Sichtbar): true oder false
  - `locked` (Gesperrt): true oder false
  - `wireframe` (Drahtmodell): true oder false
  - `intersectionGroup` (Verschneidungsgruppe): ganze Zahl; Grenzen: ≥ 0

### Begriff

**Layer Combination (Layer-Kombination)**:
Benannter Zustand aller Layer (sichtbar, gesperrt, Drahtmodell, Verschneidungsgruppe), den eine Saved View wählt (`layerCombinationRef`) und zeigt, ohne ihn auf die Layer anzuwenden; die Sperre bleibt die des Projekts.

## Attributart `windowType` (Window Type)

Die Einträge stehen in `cad/window-types.json`, unter `entries`, mit IDs wie `window-type-001`.

### Felder eines Eintrags

- `code` (Kürzel): Text
- `name` (Name): Text
- `shape` (Form): eins von `rectangle` (Rechteck), `segmentalArch` (Stichbogen), `roundArch` (Rundbogen), `round` (Rund); darf leer sein
- `archRise` (Stichhöhe): Länge in m; darf leer sein; Grenzen: > 0; nur mit shape = segmentalArch
- `windowKind` (Art): eins von `standard` (Fenster), `empty` (Leeres Fenster); darf leer sein
- `frame.sides` (Ansichtsbreiten): eins von `coupled` (Gekoppelt), `perSide` (Je Seite); darf leer sein; nur mit windowKind = standard
- `frame.width` (Ansichtsbreite): Länge in m; darf leer sein; Grenzen: > 0; nur mit frame.sides = coupled
- `frame.widths.top` (Ansichtsbreite oben): Länge in m; darf leer sein; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.bottom` (Ansichtsbreite unten): Länge in m; darf leer sein; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.left` (Ansichtsbreite links): Länge in m; darf leer sein; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.widths.right` (Ansichtsbreite rechts): Länge in m; darf leer sein; Grenzen: > 0; nur mit frame.sides = perSide
- `frame.depth` (Rahmentiefe): Länge in m; darf leer sein; Grenzen: > 0; nur mit windowKind = standard
- `frame.materialRef` (Baustoff Rahmen): ID eines Eintrags Building Material; darf leer sein; nur mit windowKind = standard
- `division` (Teilung): true oder false; darf leer sein; nur mit windowKind = standard
- `division.mullions` (Pfosten): Tabelle, eine Zeile je Pfosten mit diesen Spalten; darf leer sein; nur mit division = true
  - `position` (Lage von links): Länge in m
  - `width` (Breite): Länge in m; Grenzen: > 0
- `division.transoms` (Kämpfer): Tabelle, eine Zeile je Kämpfer mit diesen Spalten; darf leer sein; nur mit division = true
  - `position` (Lage von unten): Länge in m
  - `width` (Breite): Länge in m; Grenzen: > 0
- `division.fields` (Felder): Tabelle, eine Zeile je Feld mit diesen Spalten; darf leer sein; nur mit division = true
  - `operation` (Öffnungsart): eins von `fixed` (Fest), `turn` (Dreh), `tiltTurn` (Drehkipp), `tilt` (Kipp)
  - `hinge` (Anschlag): eins von `left` (Links), `right` (Rechts); darf leer sein
- `glazing.thickness` (Glasdicke): Länge in m; darf leer sein; Grenzen: > 0; nur mit windowKind = standard
- `glazing.materialRef` (Baustoff Glas): ID eines Eintrags Building Material; darf leer sein; nur mit windowKind = standard
- `glazing.panes` (Scheiben): ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 3; nur mit windowKind = standard
- `sillInterior` (Fensterbank innen): true oder false; darf leer sein
- `sillInterior.projection` (Ausladung innen): Länge in m; darf leer sein; Grenzen: ≥ 0; nur mit sillInterior = true
- `sillInterior.thickness` (Dicke innen): Länge in m; darf leer sein; Grenzen: > 0; nur mit sillInterior = true
- `sillInterior.sideOverhang` (Seitlicher Überstand innen): Länge in m; darf leer sein; Grenzen: ≥ 0; nur mit sillInterior = true
- `sillInterior.materialRef` (Baustoff innen): ID eines Eintrags Building Material; darf leer sein; nur mit sillInterior = true
- `sillExterior` (Fensterbank außen): true oder false; darf leer sein
- `sillExterior.projection` (Ausladung außen): Länge in m; darf leer sein; Grenzen: ≥ 0; nur mit sillExterior = true
- `sillExterior.thickness` (Dicke außen): Länge in m; darf leer sein; Grenzen: > 0; nur mit sillExterior = true
- `sillExterior.sideOverhang` (Seitlicher Überstand außen): Länge in m; darf leer sein; Grenzen: ≥ 0; nur mit sillExterior = true
- `sillExterior.materialRef` (Baustoff außen): ID eines Eintrags Building Material; darf leer sein; nur mit sillExterior = true
- `interiorAngle` (Winkel innen): Winkel in Grad; darf leer sein; Grenzen: ≥ 0, ≤ 60
- `exteriorAngle` (Winkel außen): Winkel in Grad; darf leer sein; Grenzen: ≥ 0, ≤ 60
- `headAngle` (Winkel Sturz): Winkel in Grad; darf leer sein; Grenzen: ≥ 0, ≤ 60
- `sillAngle` (Winkel Brüstung): Winkel in Grad; darf leer sein; Grenzen: ≥ 0, ≤ 60
- `rebateDepth` (Anschlag): Länge in m; darf leer sein; Grenzen: ≥ 0
- `wrapLayer` (Umgeschlagene Schicht): ganze Zahl; darf leer sein; Grenzen: ≥ 1

### Begriff

**Window Type / Door Type (Fenstertyp, Türtyp)**:
CAD Attribute, auf das Fenster bzw. Türen verweisen (`typeRef`): Rahmen, Teilung, Verglasung, Türblatt, Zarge, nie Lage und Maße. Ein Fenster überschreibt einzelne Werte seines Typs; eine Änderung am Typ ändert alle Fenster, die den Wert nicht überschreiben. *Auf Typ zurücksetzen* nimmt einen überschriebenen Wert wieder aus dem Typ, *In Typ übernehmen* macht ihn zum Wert des Typs, *Als Typ speichern* macht aus den Werten eines Fensters einen neuen Typ.
_Avoid_: Favorit, Vorlage

## Attributart `doorType` (Door Type)

Die Einträge stehen in `cad/door-types.json`, unter `entries`, mit IDs wie `door-type-001`.

### Felder eines Eintrags

- `code` (Kürzel): Text
- `name` (Name): Text
- `doorKind` (Art der Tür): eins von `single` (Einflügelig), `double` (Zweiflügelig), `sliding` (Schiebetür); darf leer sein
- `slidingKind` (Laufart): eins von `surface` (Vor der Wand), `pocket` (In die Wand); darf leer sein; nur mit doorKind = sliding
- `overlap` (Überdeckung): Länge in m; darf leer sein; Grenzen: ≥ 0; nur mit doorKind = sliding
- `activeLeafShare` (Anteil Gangflügel): Zahl; darf leer sein; Grenzen: > 0, < 1; nur mit doorKind = double
- `leaf.kind` (Blattart): eins von `plain` (Glatt), `glazedCutout` (Mit Glasausschnitt), `allGlass` (Ganzglas), `panelled` (Kassetten); darf leer sein
- `leaf.thickness` (Blattdicke): Länge in m; darf leer sein; Grenzen: > 0
- `leaf.materialRef` (Baustoff Türblatt): ID eines Eintrags Building Material; darf leer sein
- `leaf.cutout.x` (Ausschnitt ab Bandkante): Länge in m; darf leer sein; nur mit leaf.kind = glazedCutout
- `leaf.cutout.y` (Ausschnitt ab Blattunterkante): Länge in m; darf leer sein; nur mit leaf.kind = glazedCutout
- `leaf.cutout.width` (Breite Ausschnitt): Länge in m; darf leer sein; Grenzen: > 0; nur mit leaf.kind = glazedCutout
- `leaf.cutout.height` (Höhe Ausschnitt): Länge in m; darf leer sein; Grenzen: > 0; nur mit leaf.kind = glazedCutout
- `leaf.cutout.glazing` (Verglasung Ausschnitt): ID eines Eintrags Building Material; darf leer sein; nur mit leaf.kind = glazedCutout
- `leaf.panels.rows` (Kassettenzeilen): ganze Zahl; darf leer sein; Grenzen: ≥ 1; nur mit leaf.kind = panelled
- `leaf.panels.columns` (Kassettenspalten): ganze Zahl; darf leer sein; Grenzen: ≥ 1; nur mit leaf.kind = panelled
- `leaf.panels.stileWidth` (Friesbreite): Länge in m; darf leer sein; Grenzen: > 0; nur mit leaf.kind = panelled
- `leaf.panels.depth` (Kassettentiefe): Länge in m; darf leer sein; Grenzen: > 0; nur mit leaf.kind = panelled
- `undercut` (Bodenluft): Länge in m; darf leer sein; Grenzen: ≥ 0
- `handle` (Griff): true oder false; darf leer sein
- `doorFrame.kind` (Zargenart): eins von `block` (Blockzarge), `wraparound` (Umfassungszarge); darf leer sein
- `doorFrame.width` (Ansichtsbreite): Länge in m; darf leer sein; Grenzen: > 0
- `doorFrame.depth` (Zargentiefe): Länge in m; darf leer sein; Grenzen: > 0; nur mit doorFrame.kind = block
- `doorFrame.materialRef` (Baustoff Zarge): ID eines Eintrags Building Material; darf leer sein
- `swingSymbol.angle` (Öffnungswinkel): Winkel in Grad; darf leer sein; Grenzen: > 0, ≤ 180; nur mit doorKind ≠ sliding
- `swingSymbol.arc` (Aufschlagbogen): eins von `solid` (Voll), `dashed` (Gestrichelt), `none` (Aus); darf leer sein; nur mit doorKind ≠ sliding
- `swingSymbol.pen` (Stift des Symbols): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255; nur mit doorKind ≠ sliding
- `interiorAngle` (Winkel innen): Winkel in Grad; darf leer sein; Grenzen: ≥ 0, ≤ 60
- `exteriorAngle` (Winkel außen): Winkel in Grad; darf leer sein; Grenzen: ≥ 0, ≤ 60
- `headAngle` (Winkel Sturz): Winkel in Grad; darf leer sein; Grenzen: ≥ 0, ≤ 60
- `sillAngle` (Winkel Brüstung): Winkel in Grad; darf leer sein; Grenzen: ≥ 0, ≤ 60
- `rebateDepth` (Anschlag): Länge in m; darf leer sein; Grenzen: ≥ 0
- `wrapLayer` (Umgeschlagene Schicht): ganze Zahl; darf leer sein; Grenzen: ≥ 1

### Begriff

**Window Type / Door Type (Fenstertyp, Türtyp)**:
CAD Attribute, auf das Fenster bzw. Türen verweisen (`typeRef`): Rahmen, Teilung, Verglasung, Türblatt, Zarge, nie Lage und Maße. Ein Fenster überschreibt einzelne Werte seines Typs; eine Änderung am Typ ändert alle Fenster, die den Wert nicht überschreiben. *Auf Typ zurücksetzen* nimmt einen überschriebenen Wert wieder aus dem Typ, *In Typ übernehmen* macht ihn zum Wert des Typs, *Als Typ speichern* macht aus den Werten eines Fensters einen neuen Typ.
_Avoid_: Favorit, Vorlage

## Attributart `renovationFilter` (Renovation Filter)

Die Einträge stehen in `cad/renovation-filters.json`, unter `entries`, mit IDs wie `renovation-filter-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `existing.visible` (Bestand sichtbar): true oder false
- `existing.pen` (Bestand Stift): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `existing.color` (Bestand Farbe): Farbe `#rrggbb`; darf leer sein
- `existing.lineTypeRef` (Bestand Linientyp): ID eines Eintrags Line Type; darf leer sein
- `demolish.visible` (Abbruch sichtbar): true oder false
- `demolish.pen` (Abbruch Stift): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `demolish.color` (Abbruch Farbe): Farbe `#rrggbb`; darf leer sein
- `demolish.lineTypeRef` (Abbruch Linientyp): ID eines Eintrags Line Type; darf leer sein
- `new.visible` (Neu sichtbar): true oder false
- `new.pen` (Neu Stift): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `new.color` (Neu Farbe): Farbe `#rrggbb`; darf leer sein
- `new.lineTypeRef` (Neu Linientyp): ID eines Eintrags Line Type; darf leer sein

### Begriff

**Renovation Filter (Umbau-Filter)**:
Benannter Eintrag in `cad/renovation-filters.json`, der je Renovation Status sagt, ob seine Bauteile gezeigt werden (`visible`; fehlt das Feld, gezeigt) und wie: Stift (`pen`), Farbe (`color`) und Linientyp (`lineTypeRef`), zusätzlich zum Stiftset; ein leeres Feld ändert nichts. Mitgeliefert: „Alle“, das ohne Wahl gilt und nur sagt, dass alles gezeigt wird, „Neu und Bestand“, „Abbruch und Bestand“ und „Alle · SIA-Farben“ in SIA-Farben, alle drei auch „· Graustufen“ und „· Entwurf“; ein älteres Projekt bekommt sie beim Öffnen (#579). Eine der Kombinationen einer Saved View (`renovationFilterRef`), gewählt je View: Die Saved View speichert die Wahl, am Grundriss eines Geschosses und in 3D gilt sie für die Sitzung. Was er ausblendet, fehlt dort und wird dort nicht ausgewählt; im Grundriss und in 3D ist die Wand ganz, wo er ein Fenster oder eine Tür ausblendet.
_Avoid_: Filter, Phasenfilter

## Attributart `modelViewOptions` (Model View Options)

Die Einträge stehen in `cad/model-view-options.json`, unter `entries`, mit IDs wie `model-view-options-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `hatches` (Schraffuren): true oder false
- `assemblies` (Aufbauten): eins von `full` (Voll), `core` (Nur Kern)
- `window.display` (Fenster): eins von `detailed` (Detailliert), `simplified` (Vereinfacht)
- `door.display` (Türen): eins von `detailed` (Detailliert), `simplified` (Vereinfacht)
- `stair.display` (Treppen): eins von `detailed` (Detailliert), `simplified` (Vereinfacht)

### Begriff

**Model View Options (Modellansichtsoptionen)**:
Benannter Eintrag in `cad/model-view-options.json`, der nur die Darstellung im Grundriss ändert: `hatches` (Schraffuren an oder aus) und `assemblies` (`full`: alle Schichten eines Aufbaus, `core`: nur die der Schichtart `core`; ein Aufbau ohne Kern bleibt voll), dazu je Bauteilart, deren Component Module Stufen nennt, `display` (`window.display`, `door.display`, `stair.display`: `detailed` detailliert, `simplified` vereinfacht). Mitgeliefert: „Detailliert“ und „Übersicht“; ein älteres Projekt bekommt sie beim Öffnen (#579). Eine der Kombinationen einer Saved View (`modelViewOptionsRef`), gewählt je View; am Grundriss eines Geschosses gilt die Wahl für die Sitzung. 3D und Mengen ändern sie nie.
_Avoid_: Detail Level, LOD, Detailgrad, Model View Settings

## Attributart `overrideRule` (Override Rule)

Die Einträge stehen in `cad/override-rules.json`, unter `entries`, mit IDs wie `override-rule-001`.

### Felder eines Eintrags

- `name` (Name): Text
- `criteriaSetRef` (Kriterien-Set): ID eines Eintrags Criteria Set; darf leer sein
- `visibility` (Sichtbarkeit): eins von `visible` (Sichtbar), `hidden` (Ausgeblendet); darf leer sein
- `pen` (Stift): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `color` (Farbe): Farbe `#rrggbb`; darf leer sein
- `fill` (Füllung): Farbe `#rrggbb`; darf leer sein
- `lineTypeRef` (Linientyp): ID eines Eintrags Line Type; darf leer sein

### Begriff

**Override Rule (Override-Regel)**:
Eintrag in `cad/override-rules.json`, der ein Criteria Set (`criteriaSetRef`) mit einer Darstellung verbindet: Stift (`pen`), Farbe (`color`), Füllung (`fill`), Linientyp (`lineTypeRef`), Sichtbarkeit (`visibility`), je nur wenn genannt. Ändert nur die Darstellung im Grundriss, nie das Bauteil, seine Geometrie oder 3D. Mehrere gelten in fester Reihenfolge, die spätere gewinnt Feld für Feld; sie kommen nach Stiftset und Umbau-Filter und vor dem View Override. Eine Saved View speichert ihre Regeln mit der Reihenfolge (`overrideRuleRefs`); am Grundriss eines Geschosses gilt die Wahl für die Sitzung.
_Avoid_: Graphic Override Rule, Override-Kombination

## Projekt-Dateien

## `project`: Projekt-Einstellungen

Die Felder stehen in `project.json`, unter `settings`, ausser `name` oben.

### Felder

- `name` (Projektname): Text
- `projectInfo.address` (Adresse): Text; darf leer sein
- `projectInfo.client` (Bauherr): Text; darf leer sein
- `units.length` (Länge): eins von `m` (m), `cm` (cm), `mm` (mm)
- `units.lengthDecimals` (Nachkommastellen): ganze Zahl; Grenzen: ≥ 0, ≤ 6
- `units.area` (Fläche): eins von `m2` (m²)
- `units.areaDecimals` (Nachkommastellen): ganze Zahl; Grenzen: ≥ 0, ≤ 6
- `units.volume` (Volumen): eins von `m3` (m³)
- `units.volumeDecimals` (Nachkommastellen): ganze Zahl; Grenzen: ≥ 0, ≤ 6
- `units.angle` (Winkel): eins von `deg` (Grad)
- `units.angleDecimals` (Nachkommastellen): ganze Zahl; Grenzen: ≥ 0, ≤ 6
- `referenceElevation` (Bezugshöhe ±0.00 über Meer): Länge in m
- `minimumSlope` (Mindestgefälle Flachdach (%)): Zahl; Grenzen: ≥ 0
- `minimumDoorClearWidth` (Mindestbreite Tür, lichtes Maß): Länge in m; Grenzen: ≥ 0
- `pocketClearance` (Spiel Wandtasche je Seite): Länge in m; Grenzen: ≥ 0

## `storeys`: Storeys

Die Storeys stehen in `storeys.json`, unter `storeys`; geändert werden sie mit dem Befehl `changeStoreys`, der die ganze neue Liste nimmt.

### Felder eines Storey

- `id` (optional): Text oder null – ID of an existing Storey; `null` for a new one, which gets its ID from the kernel, e.g. `storey-001`.
- `name` (Pflicht): Text – Name of the Storey.
- `elevation` (Pflicht): Zahl – Elevation of the Storey (metres).
- `height` (Pflicht): Zahl – Storey height (metres): the distance to the next Storey above, free for the top one. The kernel writes it for every Storey, also one that had none.

## `view`: Views

Jedes Geschoss hat genau eine View, seinen Grundriss, in `views/<ID>/view.json`. Formwerk legt sie
mit dem Geschoss an und löscht sie mit ihm; fehlt sie einem Geschoss doch, legt sie der Befehl
`createFloorPlanView` an. Wie eine View gezeichnet wird, steht nicht in ihr, sondern in ihren Saved
Views (`savedView`).

### Felder

- `id`: ID wie `view-001`
- `viewType`: `floorPlan`
- `name`: Text, der Name des Geschosses, solange er nicht geändert wird
- `storeyRef`: ID des Storey, das sie zeigt

### Begriff

**View**:
Das Original, in dem gezeichnet wird. 2D: Grundriss, Schnitt, Ansicht · 3D: Perspektive, Isometrie, Kamera. Jeder Storey hat genau eine Grundriss-View (`views/<view-id>/view.json`, `viewType` `floorPlan`, `storeyRef`), die mit ihm kommt und geht (gebaut mit #577; ältere Projekte bekommen sie beim Öffnen, #579); wie sie aussieht, steht nicht in ihr.
_Avoid_: Generated Drawing, Viewport

## `savedView`: Saved Views

Eine Saved View zeigt eine View mit eigenen Einstellungen, z. B. „Umbau 1:50“, in
`saved-views/<ID>.json`. Der Befehl `createSavedView` legt eine an, `changeSavedView` ändert ihre
Einstellungen. Sie ändert kein Bauteil; ein Eintrag, den sie nennt, muss im Projekt stehen.

### Felder

- `id`: ID wie `saved-view-001`
- `name`: Text
- `viewRef`: ID der View, die sie zeigt
- `scale`: Maßstab als Nenner, 50 für 1:50, Grenzen: > 0; Einstellung `scale`
- `region`: Ausschnitt mit `center` (`[x, y]`) und `width` in m; ohne ihn die ganze View;
  Einstellung `region`
- `penSetRef`: ID eines Stiftsets (`penSet`); ohne sie gilt das erste; Einstellung `combination`
- `layerCombinationRef`: ID einer Layer-Kombination (`layerCombination`): welche Layer sichtbar
  sind; ohne sie gilt die Sichtbarkeit der Layer im Projekt; Einstellung `combination`
- `renovationFilterRef`: ID eines Umbau-Filters (`renovationFilter`): welche Bauteile nach ihrem
  Umbau-Status (Bestand, Abbruch, Neu) erscheinen und wie; ohne sie gilt der erste, mitgeliefert
  „Alle“ ohne eigene Farben; Einstellung `combination`
- `modelViewOptionsRef`: ID von Modellansichtsoptionen (`modelViewOptions`): wie genau der Plan die
  Bauteile zeichnet; ohne sie gelten die ersten; Einstellung `combination`
- `overrideRuleRefs`: Liste von IDs der Override-Regeln (`overrideRule`), die Bauteile nach
  Kriterien anders zeichnen; bei Widerspruch gewinnt die spätere; Einstellung `overrideRules`
- `display.style`: eins von `hiddenLine` (Standard, mit Flächen und Schraffuren), `wireframe` (nur
  Linien); Einstellung `style`
- `penSet`, `layerCombination`, `renovationFilter`, `modelViewOptions`, `overrideRules`: eigene
  Werte nur für diese Saved View statt des Verweises, mit den Feldern eines solchen Eintrags;
  Einstellung `own` mit `kind` und nur den Werten, die sich ändern (bei `overrideRule` alle Werte
  jeder Regel)

### Begriff

**Saved View (Ausschnitt)**:
View mit festgehaltenem Ausschnitt, Maßstab und Darstellung: Stiftset, Layer-Kombination, Umbau-Filter, Modellansichtsoptionen, Override-Regeln und Stil. Die View Overrides gehören zur View und gelten in allen ihren Saved Views. Eine Umstellung bleibt erst, wenn man sie speichert; statt auf eine benannte Kombination zu verweisen, kann sie eigene Werte nur für sich haben („Eigene Einstellungen“). Eine View hat beliebig viele, je eine Datei unter `saved-views/`; auch die KI legt sie an und stellt sie ein. M14 setzt sie auf Layouts. Nur eine Saved View auf einem Layout hält einen Model Branch im Projekt; die Branch-Wahl einer offenen View ist nutzerlokal.

## `viewOverride`: View Overrides

Ein View Override zeichnet ein Bauteil in einer View anders als in den übrigen, in
`views/<View-ID>/overrides/<ID>.json`. Er gilt in allen Saved Views dieser View und geht vor
Stiftset, Umbau-Filter und Override-Regeln. Der Befehl `setViewOverride` legt ihn an oder ändert
ihn, `resetViewOverrides` entfernt ihn. Je View hat ein Bauteil einen, und nur in der View seines
Geschosses.

Er ändert nur die Darstellung, nie die Geometrie: Lage, Maße und Form gelten in jeder View und
werden am Bauteil selbst geändert. Jedes andere Feld lehnt Formwerk ab. Ein Bauteil, das für die KI
gesperrt ist (AI Access) oder auf einem gesperrten Layer liegt, behält auch seine Darstellung.

### Felder

- `id`: ID wie `override-001`
- `overrideType`: `graphical`
- `references.viewRef`: ID der View
- `references.targetObjectRef`: ID des Bauteils

Unter `parameters`, je nur wenn der View Override sie hat; ohne Wert (`null` in `setViewOverride`)
gilt wieder, was darunter liegt:

- `visibility` (Sichtbarkeit): eins von `visible` (Sichtbar), `hidden` (Ausgeblendet); darf leer sein
- `pen` (Stift): Nummer eines Stifts, ganze Zahl; darf leer sein; Grenzen: ≥ 1, ≤ 255
- `color` (Farbe): Farbe `#rrggbb`; darf leer sein
- `fill` (Füllung): Farbe `#rrggbb`; darf leer sein
- `lineTypeRef` (Linientyp): ID eines Eintrags Line Type; darf leer sein

### Begriff

**View Override**:
Änderung der Darstellung in einer View (Stift, Farbe, Füllung, Linientyp, Sichtbarkeit), nie des Bauteils selbst. Im MVP ändert er nie die Geometrie der View. Ein Project Record je Bauteil und View, `views/<view-id>/overrides/<id>.json`, mit `overrideType` `graphical`; er gilt in allen Saved Views der View vor Stiftset, Umbau-Filter und Override Rules und geht mit seinem Bauteil. Auch die KI setzt und entfernt ihn, außer bei Bauteilen, die für sie gesperrt sind.
_Avoid_: Graphical View Override, Geometric View Override, Edited View Geometry, 2D Patch, Style Edit, Graphic Patch, Model Edit, 2D Geometry Edit

## Beispiele

Zu jedem Befehl, mit dem die KI in Formwerk das Projekt ändert, mindestens ein geprüftes Beispiel:
die Eingabe, die Dateien, die er ändert oder löscht, wie sie vorher waren, und die Dateien, die
danach neu oder geändert sind. Du schickst nur die Eingabe; die Dateien schreibt Formwerk.

### `adjustWalls`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "adjustWalls",
    "wallIds": ["wall-003"],
    "targetWall": "wall-002"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-002/object.json`

```json
{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Längswand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [3.0, -2.0, 0.0],
      [3.0, 2.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

`objects/wall-003/object.json`

```json
{
  "id": "wall-003",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Kurze Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 1.0, 0.0],
      [2.0, 1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-002/object.json`

```json
{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Längswand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "body": [
        {
          "wallRef": "wall-003",
          "end": "end"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        3.0,
        -2.0,
        0.0
      ],
      [
        3.0,
        2.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

`objects/wall-003/object.json`

```json
{
  "id": "wall-003",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Kurze Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "end": [
        {
          "wallRef": "wall-002",
          "end": "body"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        1.0,
        0.0
      ],
      [
        3.0,
        1.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

### `changeObjectParameters`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "changeObjectParameters",
    "entityIds": ["wall-002"],
    "settings": [{ "key": "thickness", "value": 0.3 }]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-002/object.json`

```json
{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Aussenwand Ost",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "start": [{ "wallRef": "wall-001", "end": "end" }],
      "end": [{ "wallRef": "wall-003", "end": "start" }]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [8.0, 0.0, 0.0],
      [8.0, 6.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-002/object.json`

```json
{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Aussenwand Ost",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "start": [
        {
          "wallRef": "wall-001",
          "end": "end"
        }
      ],
      "end": [
        {
          "wallRef": "wall-003",
          "end": "start"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        8.0,
        0.0,
        0.0
      ],
      [
        8.0,
        6.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.3
  }
}
```

### `changeStoreys`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "changeStoreys",
    "storeys": [
      { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
      { "id": null, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

`storeys.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Erdgeschoss",
      "elevation": 0.0
    }
  ]
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "storey": 1,
    "view": 2
  }
}
```

`storeys.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Erdgeschoss",
      "elevation": 0.0,
      "height": 3.0
    },
    {
      "id": "storey-001",
      "name": "Obergeschoss",
      "elevation": 3.0,
      "height": 3.0
    }
  ]
}
```

`views/view-002/view.json`

```json
{
  "id": "view-002",
  "recordSchemaVersion": 1,
  "type": "view",
  "viewType": "floorPlan",
  "name": "Obergeschoss",
  "storeyRef": "storey-001"
}
```

### `createWall`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createWall",
    "baseStorey": "storey-ground",
    "start": [12.0, 0.0],
    "end": [12.0, 4.0],
    "parameters": [
      { "key": "height", "value": 2.8 },
      { "key": "thickness", "value": 0.24 }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "wall": 7
  }
}
```

`objects/wall-007/object.json`

```json
{
  "id": "wall-007",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        12.0,
        0.0,
        0.0
      ],
      [
        12.0,
        4.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "materialRef": "material-allgemein",
    "cutContourPen": 1,
    "cutContourLineTypeRef": "line-type-001",
    "referenceSide": "center"
  }
}
```

### `createWalls`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createWalls",
    "chain": "open",
    "walls": [
      {
        "baseStorey": "storey-ground",
        "start": [12.0, 0.0],
        "end": [16.0, 0.0],
        "parameters": [
          { "key": "height", "value": 2.8 },
          { "key": "thickness", "value": 0.24 }
        ]
      },
      {
        "baseStorey": "storey-ground",
        "start": [16.0, 0.0],
        "end": [16.0, 4.0],
        "parameters": [
          { "key": "height", "value": 2.8 },
          { "key": "thickness", "value": 0.24 }
        ]
      }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "wall": 8
  }
}
```

`objects/wall-007/object.json`

```json
{
  "id": "wall-007",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "end": [
        {
          "wallRef": "wall-008",
          "end": "start"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        12.0,
        0.0,
        0.0
      ],
      [
        16.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "materialRef": "material-allgemein",
    "cutContourPen": 1,
    "cutContourLineTypeRef": "line-type-001",
    "referenceSide": "center"
  }
}
```

`objects/wall-008/object.json`

```json
{
  "id": "wall-008",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "start": [
        {
          "wallRef": "wall-007",
          "end": "end"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        16.0,
        0.0,
        0.0
      ],
      [
        16.0,
        4.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "materialRef": "material-allgemein",
    "cutContourPen": 1,
    "cutContourLineTypeRef": "line-type-001",
    "referenceSide": "center"
  }
}
```

### `curveWall`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "curveWall",
    "wallId": "wall-006",
    "through": [10.5, -1.5]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [11.0, -3.0, 0.0],
      [9.0, -1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        11.0,
        -3.0,
        0.0
      ],
      [
        9.0,
        -1.0,
        0.0
      ]
    ],
    "arcAngle": -106.260204708
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

### `deleteObjects`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "deleteObjects",
    "entityIds": ["wall-006"]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [11.0, -3.0, 0.0],
      [9.0, -1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "wall": 6
  }
}
```

Gelöschte Dateien:

- `objects/wall-006/object.json`

### `joinCorners`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "joinCorners",
    "wallIds": ["wall-003", "wall-004"]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-003/object.json`

```json
{
  "id": "wall-003",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Kurze Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 1.0, 0.0],
      [2.0, 1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

`objects/wall-004/object.json`

```json
{
  "id": "wall-004",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Stehende Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [5.0, 2.0, 0.0],
      [5.0, 4.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-003/object.json`

```json
{
  "id": "wall-003",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Kurze Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "end": [
        {
          "wallRef": "wall-004",
          "end": "start"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        1.0,
        0.0
      ],
      [
        5.0,
        1.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

`objects/wall-004/object.json`

```json
{
  "id": "wall-004",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Stehende Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "start": [
        {
          "wallRef": "wall-003",
          "end": "end"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        5.0,
        1.0,
        0.0
      ],
      [
        5.0,
        4.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

### `moveCorner`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "moveCorner",
    "corner": { "wallId": "wall-006", "end": "end" },
    "target": [9.0, 0.0]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [11.0, -3.0, 0.0],
      [9.0, -1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        11.0,
        -3.0,
        0.0
      ],
      [
        9.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

### `moveObjects`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "moveObjects",
    "entityIds": ["wall-006"],
    "offset": [1.0, 0.5]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [11.0, -3.0, 0.0],
      [9.0, -1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        12.0,
        -2.5,
        0.0
      ],
      [
        10.0,
        -0.5,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

### `moveToStoreys`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "moveToStoreys",
    "entityIds": ["wall-003"],
    "storeys": ["storey-upper"],
    "copy": false
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-003/object.json`

```json
{
  "id": "wall-003",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Ground Wall East",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [4.0, 0.0, 0.0],
      [4.0, 3.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-003/object.json`

```json
{
  "id": "wall-003",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Ground Wall East",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-upper"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        4.0,
        0.0,
        3.0
      ],
      [
        4.0,
        3.0,
        3.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

### `offsetWall`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "offsetWall",
    "wallId": "wall-006",
    "distance": 0.5
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [11.0, -3.0, 0.0],
      [9.0, -1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        10.646446609,
        -3.353553391,
        0.0
      ],
      [
        8.646446609,
        -1.353553391,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

### `splitObjects`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "splitObjects",
    "entityIds": ["wall-001"],
    "line": [[4.0, -1.0], [4.0, 1.0]]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

`objects/wall-001/object.json`

```json
{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Querwand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 0.0, 0.0],
      [6.0, 0.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "wall": 5
  }
}
```

`objects/wall-001/object.json`

```json
{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Querwand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "end": [
        {
          "wallRef": "wall-005",
          "end": "start"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        4.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

`objects/wall-005/object.json`

```json
{
  "id": "wall-005",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Querwand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "start": [
        {
          "wallRef": "wall-001",
          "end": "end"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        4.0,
        0.0,
        0.0
      ],
      [
        6.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

### `splitWall`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "splitWall",
    "wallId": "wall-006",
    "distance": 1.0,
    "target": [10.5, -3.0]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [11.0, -3.0, 0.0],
      [9.0, -1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "wall": 7
  }
}
```

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "end": [
        {
          "wallRef": "wall-007",
          "end": "start"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        11.0,
        -3.0,
        0.0
      ],
      [
        10.5,
        -3.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

`objects/wall-007/object.json`

```json
{
  "id": "wall-007",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "start": [
        {
          "wallRef": "wall-006",
          "end": "end"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        10.5,
        -3.0,
        0.0
      ],
      [
        9.0,
        -1.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

### `switchReferenceSides`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "switchReferenceSides",
    "wallIds": ["wall-006"]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [11.0, -3.0, 0.0],
      [9.0, -1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        11.061871843,
        -2.938128157,
        0.0
      ],
      [
        9.061871843,
        -0.938128157,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175,
    "referenceSide": "right"
  }
}
```

### `transformObjects`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "transformObjects",
    "entityIds": ["wall-006"],
    "transformation": { "kind": "rotate", "centre": [10.0, -2.0], "angle": 90.0 },
    "copies": 0
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [11.0, -3.0, 0.0],
      [9.0, -1.0, 0.0]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-006/object.json`

```json
{
  "id": "wall-006",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Gartenmauer",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        11.0,
        -1.0,
        0.0
      ],
      [
        9.0,
        -3.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 1.2,
    "thickness": 0.175
  }
}
```

### `trimWall`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "trimWall",
    "wallId": "wall-001",
    "point": [1.5, 0.0]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-001/object.json`

```json
{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Querwand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 0.0, 0.0],
      [6.0, 0.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

`objects/wall-002/object.json`

```json
{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Längswand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [3.0, -2.0, 0.0],
      [3.0, 2.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-001/object.json`

```json
{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Querwand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "start": [
        {
          "wallRef": "wall-002",
          "end": "body"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        3.0,
        0.0,
        0.0
      ],
      [
        6.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

`objects/wall-002/object.json`

```json
{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Längswand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "body": [
        {
          "wallRef": "wall-001",
          "end": "start"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        3.0,
        -2.0,
        0.0
      ],
      [
        3.0,
        2.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
```

### `createWindow`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createWindow",
    "hostRef": "wall-001",
    "distance": 4.0,
    "anchor": "center",
    "exteriorSide": "right",
    "parameters": [
      { "key": "width", "value": 1.25 },
      { "key": "height", "value": 1.25 },
      { "key": "sillHeight", "value": 0.9 }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "window": 1
  }
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 4.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0,
    "windowKind": "standard",
    "frame": {
      "width": 0.07,
      "depth": 0.07
    },
    "glazing": {
      "thickness": 0.024,
      "panes": 2
    }
  }
}
```

### `createSlab`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createSlab",
    "baseStorey": "storey-ground",
    "outline": [
      { "point": [-0.12, -0.12], "bulge": 0 },
      { "point": [8.12, -0.12], "bulge": 0 },
      { "point": [8.12, 6.12], "bulge": 0 },
      { "point": [-0.12, 6.12], "bulge": 0 }
    ],
    "parameters": [
      { "key": "thickness", "value": 0.2 },
      { "key": "baseOffset", "value": 3.0 }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "slab": 1,
    "view": 1
  }
}
```

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      {
        "point": [
          -0.12,
          -0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          8.12,
          -0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          8.12,
          6.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          -0.12,
          6.12
        ],
        "bulge": 0.0
      }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0,
    "cutContourPen": 1,
    "cutContourLineTypeRef": "line-type-001"
  }
}
```

### `createSlabFromWalls`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createSlabFromWalls",
    "baseStorey": "storey-ground",
    "point": [4.0, 3.0],
    "edge": "inside",
    "slabId": null,
    "parameters": [{ "key": "thickness", "value": 0.2 }]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "slab": 1,
    "view": 1
  }
}
```

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      {
        "point": [
          0.12,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          7.88,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          7.88,
          5.88
        ],
        "bulge": 0.0
      },
      {
        "point": [
          0.12,
          5.88
        ],
        "bulge": 0.0
      }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "cutContourPen": 1,
    "cutContourLineTypeRef": "line-type-001"
  }
}
```

### `createSlabCutout`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createSlabCutout",
    "slabId": "slab-001",
    "ring": [
      { "point": [2.0, 1.5], "bulge": 0 },
      { "point": [4.0, 1.5], "bulge": 0 },
      { "point": [4.0, 3.0], "bulge": 0 },
      { "point": [2.0, 3.0], "bulge": 0 }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      { "point": [0.12, 0.12], "bulge": 0.0 },
      { "point": [7.88, 0.12], "bulge": 0.0 },
      { "point": [7.88, 5.88], "bulge": 0.0 },
      { "point": [0.12, 5.88], "bulge": 0.0 }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      {
        "point": [
          0.12,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          7.88,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          7.88,
          5.88
        ],
        "bulge": 0.0
      },
      {
        "point": [
          0.12,
          5.88
        ],
        "bulge": 0.0
      }
    ],
    "cutouts": [
      [
        {
          "point": [
            2.0,
            1.5
          ],
          "bulge": 0.0
        },
        {
          "point": [
            4.0,
            1.5
          ],
          "bulge": 0.0
        },
        {
          "point": [
            4.0,
            3.0
          ],
          "bulge": 0.0
        },
        {
          "point": [
            2.0,
            3.0
          ],
          "bulge": 0.0
        }
      ]
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0
  }
}
```

### `editSlabOutline`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "editSlabOutline",
    "slabId": "slab-001",
    "ring": { "kind": "outline" },
    "operation": { "kind": "offsetEdge", "edge": 1, "distance": 0.5 }
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      { "point": [0.12, 0.12], "bulge": 0.0 },
      { "point": [7.88, 0.12], "bulge": 0.0 },
      { "point": [7.88, 5.88], "bulge": 0.0 },
      { "point": [0.12, 5.88], "bulge": 0.0 }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      {
        "point": [
          0.12,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          8.38,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          8.38,
          5.88
        ],
        "bulge": 0.0
      },
      {
        "point": [
          0.12,
          5.88
        ],
        "bulge": 0.0
      }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0
  }
}
```

### `editSlabSlope`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "editSlabSlope",
    "slabId": "slab-001",
    "operation": {
      "kind": "set",
      "index": null,
      "slope": { "start": [0.12, 0.12], "direction": [0, 1], "slope": 0.02, "layer": null }
    }
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      { "point": [0.12, 0.12], "bulge": 0.0 },
      { "point": [7.88, 0.12], "bulge": 0.0 },
      { "point": [7.88, 5.88], "bulge": 0.0 },
      { "point": [0.12, 5.88], "bulge": 0.0 }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      {
        "point": [
          0.12,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          7.88,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          7.88,
          5.88
        ],
        "bulge": 0.0
      },
      {
        "point": [
          0.12,
          5.88
        ],
        "bulge": 0.0
      }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0,
    "slopes": [
      {
        "start": [
          0.12,
          0.12
        ],
        "direction": [
          0.0,
          1.0
        ],
        "slope": 0.02
      }
    ]
  }
}
```

### `createDoor`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createDoor",
    "hostRef": "wall-004",
    "distance": 3.0,
    "anchor": "center",
    "hingeSide": "left",
    "swingSide": "left",
    "parameters": [
      { "key": "width", "value": 1.01 },
      { "key": "height", "value": 2.135 }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "door": 1,
    "door-type": 1,
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "window": 2,
    "window-type": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "door": 2,
    "door-type": 1,
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "window": 2,
    "window-type": 1
  }
}
```

`objects/wall-004/door-002.json`

```json
{
  "id": "door-002",
  "recordSchemaVersion": 1,
  "type": "door",
  "role": "subblock",
  "name": "Tür",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-004"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 3.0,
      "width": 1.01,
      "height": 2.135
    },
    "installationGap": 0.01,
    "heightReference": "slabTop",
    "thresholdHeight": 0.0,
    "doorKind": "single",
    "hingeSide": "left",
    "swingSide": "left",
    "insetReference": "center",
    "insetOffset": 0.0,
    "leaf": {
      "kind": "plain",
      "thickness": 0.04
    },
    "undercut": 0.01,
    "handle": true,
    "doorFrame": {
      "kind": "block",
      "width": 0.05,
      "depth": 0.1
    },
    "swingSymbol": {
      "angle": 90.0,
      "arc": "solid"
    }
  }
}
```

### `moveOpenings`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "moveOpenings",
    "moves": [{ "entityId": "door-001", "centerDistance": 4.5 }]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-002/door-001.json`

```json
{
  "id": "door-001",
  "recordSchemaVersion": 1,
  "type": "door",
  "role": "subblock",
  "name": "Tür",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-002",
    "typeRef": "door-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 3.0,
      "width": 1.0,
      "height": 2.1
    },
    "installationGap": 0.01,
    "heightReference": "slabTop",
    "thresholdHeight": 0.0,
    "hingeSide": "left",
    "swingSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-002/door-001.json`

```json
{
  "id": "door-001",
  "recordSchemaVersion": 1,
  "type": "door",
  "role": "subblock",
  "name": "Tür",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-002",
    "typeRef": "door-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 4.5,
      "width": 1.0,
      "height": 2.1
    },
    "installationGap": 0.01,
    "heightReference": "slabTop",
    "thresholdHeight": 0.0,
    "hingeSide": "left",
    "swingSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

### `multiplyOpening`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "multiplyOpening",
    "entityId": "window-001",
    "count": 1,
    "distance": 2.0
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "door": 1,
    "door-type": 1,
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "window": 2,
    "window-type": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "door": 1,
    "door-type": 1,
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "window": 3,
    "window-type": 1
  }
}
```

`objects/wall-001/window-003.json`

```json
{
  "id": "window-003",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 4.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0,
    "frame": {
      "depth": 0.07
    }
  }
}
```

### `rehostOpening`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "rehostOpening",
    "entityId": "window-002",
    "hostRef": "wall-004",
    "centerDistance": 3.0
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-001/window-002.json`

```json
{
  "id": "window-002",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 6.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-004/window-002.json`

```json
{
  "id": "window-002",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-004",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 3.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

Gelöschte Dateien:

- `objects/wall-001/window-002.json`

### `fitOpenings`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "fitOpenings",
    "entityIds": ["window-002"]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-001/window-002.json`

```json
{
  "id": "window-002",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 7.6,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-001/window-002.json`

```json
{
  "id": "window-002",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 7.375,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

### `flipOpenings`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "flipOpenings",
    "entityIds": ["door-001"],
    "flip": "swing"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-002/door-001.json`

```json
{
  "id": "door-001",
  "recordSchemaVersion": 1,
  "type": "door",
  "role": "subblock",
  "name": "Tür",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-002",
    "typeRef": "door-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 3.0,
      "width": 1.0,
      "height": 2.1
    },
    "installationGap": 0.01,
    "heightReference": "slabTop",
    "thresholdHeight": 0.0,
    "hingeSide": "left",
    "swingSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-002/door-001.json`

```json
{
  "id": "door-001",
  "recordSchemaVersion": 1,
  "type": "door",
  "role": "subblock",
  "name": "Tür",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-002",
    "typeRef": "door-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 3.0,
      "width": 1.0,
      "height": 2.1
    },
    "installationGap": 0.01,
    "heightReference": "slabTop",
    "thresholdHeight": 0.0,
    "hingeSide": "left",
    "swingSide": "left",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

### `resetToType`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "resetToType",
    "entityId": "window-001",
    "key": "frame.depth"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0,
    "frame": {
      "depth": 0.07
    }
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

### `takeIntoType`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "takeIntoType",
    "entityId": "window-001",
    "key": "frame.depth"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`cad/window-types.json`

```json
{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001",
      "code": "F01",
      "name": "Standard",
      "values": {
        "frame": {
          "depth": 0.08
        }
      }
    }
  ]
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0,
    "frame": {
      "depth": 0.07
    }
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`cad/window-types.json`

```json
{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001",
      "code": "F01",
      "name": "Standard",
      "values": {
        "frame": {
          "depth": 0.07
        }
      }
    }
  ]
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

### `saveAsType`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "saveAsType",
    "entityId": "window-001",
    "name": "Holz-Alu"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`cad/window-types.json`

```json
{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001",
      "code": "F01",
      "name": "Standard",
      "values": {
        "frame": {
          "depth": 0.08
        }
      }
    }
  ]
}
```

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "door": 1,
    "door-type": 1,
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "window": 2,
    "window-type": 1
  }
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0,
    "frame": {
      "depth": 0.07
    }
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`cad/window-types.json`

```json
{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001",
      "code": "F01",
      "name": "Standard",
      "values": {
        "frame": {
          "depth": 0.08
        }
      }
    },
    {
      "id": "window-type-002",
      "code": "F02",
      "name": "Holz-Alu",
      "values": {
        "frame": {
          "depth": 0.07
        }
      }
    }
  ]
}
```

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "door": 1,
    "door-type": 1,
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "window": 2,
    "window-type": 2
  }
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-002"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

### `changeOpeningTypes`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "changeOpeningTypes",
    "edits": [
      {
        "action": "change",
        "id": "window-type-001",
        "settings": [{ "key": "frame.width", "value": 0.1 }]
      }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`cad/window-types.json`

```json
{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001",
      "code": "F01",
      "name": "Standard",
      "values": {
        "frame": {
          "depth": 0.08
        }
      }
    }
  ]
}
```

Dateien nachher (neue und geänderte, vollständig):

`cad/window-types.json`

```json
{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "window-type-001",
      "code": "F01",
      "name": "Standard",
      "values": {
        "frame": {
          "depth": 0.08,
          "width": 0.1
        }
      }
    }
  ]
}
```

### `promotePart`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "promotePart",
    "entityId": "window-001",
    "part": "frame"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "door": 1,
    "door-type": 1,
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1,
    "window": 2,
    "window-type": 1
  }
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0,
    "frame": {
      "depth": 0.07
    }
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "door": 1,
    "door-type": 1,
    "line-type": 4,
    "model-view-options": 2,
    "part": 1,
    "renovation-filter": 10,
    "view": 1,
    "window": 2,
    "window-type": 1
  }
}
```

`objects/wall-001/part-001.json`

```json
{
  "id": "part-001",
  "recordSchemaVersion": 1,
  "type": "part",
  "role": "subblock",
  "name": "Rahmen",
  "references": {
    "hostRef": "window-001"
  },
  "parameters": {
    "part": "frame",
    "hostPosition": 6,
    "frame": {
      "depth": 0.07
    }
  }
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001",
    "typeRef": "window-type-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.25,
      "height": 1.25
    },
    "installationGap": 0.01,
    "sillHeight": 0.9,
    "exteriorSide": "right",
    "insetReference": "center",
    "insetOffset": 0.0
  }
}
```

### `moveIntoBlock`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "moveIntoBlock",
    "entityIds": ["freeform-001"],
    "hostRef": "window-001"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/freeform-001/freeform-002.json`

```json
{
  "id": "freeform-002",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "subblock",
  "name": "Hook On The Flower Box",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "freeform-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "size": [0.05, 0.05, 0.1]
  }
}
```

`objects/freeform-001/object.json`

```json
{
  "id": "freeform-001",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "block",
  "name": "Flower Box",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project"
  },
  "parameters": {
    "size": [0.8, 0.2, 0.2]
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/wall-001/freeform-001.json`

```json
{
  "id": "freeform-001",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "subblock",
  "name": "Flower Box",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "window-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "size": [
      0.8,
      0.2,
      0.2
    ]
  }
}
```

`objects/wall-001/freeform-002.json`

```json
{
  "id": "freeform-002",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "subblock",
  "name": "Hook On The Flower Box",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "freeform-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "size": [
      0.05,
      0.05,
      0.1
    ]
  }
}
```

Gelöschte Dateien:

- `objects/freeform-001/freeform-002.json`
- `objects/freeform-001/object.json`

### `createStair`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createStair",
    "baseStorey": "storey-ground",
    "topStorey": "storey-upper",
    "walkingLine": [[0.5, 0.5], [3.24, 0.5], [3.24, 3.24]],
    "parameters": [
      { "key": "width", "value": 1.0 },
      { "key": "handrail.enabled", "value": true }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 2
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "stair": 1,
    "view": 2
  }
}
```

`objects/stair-001/object.json`

```json
{
  "id": "stair-001",
  "recordSchemaVersion": 1,
  "type": "stair",
  "role": "block",
  "name": "Treppe",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "topStorey": "storey-upper"
  },
  "placement": {
    "coordinateFrame": "project",
    "walkingLine": [
      [
        0.5,
        0.5
      ],
      [
        3.24,
        0.5
      ],
      [
        3.24,
        3.24
      ]
    ]
  },
  "parameters": {
    "form": "landing",
    "walkingLineSide": "center",
    "width": 1.0,
    "spiral": {
      "turn": "left",
      "angle": 360.0
    },
    "baseOffset": 0.0,
    "topOffset": 0.0,
    "riserMode": "targetRiser",
    "targetRiser": 0.175,
    "stepRule": 0.63,
    "construction": "solid",
    "waist": {
      "thickness": 0.18
    },
    "stringer": {
      "side": "both",
      "height": 0.3,
      "thickness": 0.05
    },
    "tread": {
      "thickness": 0.04,
      "nosing": 0.03
    },
    "riser": {
      "closed": true,
      "thickness": 0.02
    },
    "landing": {
      "thickness": 0.2
    },
    "handrail": {
      "enabled": true,
      "side": "both",
      "height": 0.9,
      "wallOffset": 0.05
    },
    "plan": {
      "numbers": false
    },
    "cutContourPen": 1,
    "cutContourLineTypeRef": "line-type-001"
  }
}
```

### `editWalkingLine`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "editWalkingLine",
    "stairId": "stair-001",
    "operation": { "kind": "movePoint", "index": 1, "to": [5.6, 2.0] }
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/stair-001/object.json`

```json
{
  "id": "stair-001",
  "recordSchemaVersion": 1,
  "type": "stair",
  "role": "block",
  "name": "Haupttreppe",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "topStorey": "storey-upper"
  },
  "placement": {
    "coordinateFrame": "project",
    "walkingLine": [[1.0, 2.0], [5.2, 2.0]]
  },
  "parameters": {
    "form": "landing",
    "walkingLineSide": "center",
    "width": 1.0,
    "riserMode": "targetRiser",
    "targetRiser": 0.175,
    "construction": "solid"
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/stair-001/object.json`

```json
{
  "id": "stair-001",
  "recordSchemaVersion": 1,
  "type": "stair",
  "role": "block",
  "name": "Haupttreppe",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "topStorey": "storey-upper"
  },
  "placement": {
    "coordinateFrame": "project",
    "walkingLine": [
      [
        1.0,
        2.0
      ],
      [
        5.6,
        2.0
      ]
    ]
  },
  "parameters": {
    "form": "landing",
    "walkingLineSide": "center",
    "width": 1.0,
    "riserMode": "targetRiser",
    "targetRiser": 0.175,
    "construction": "solid"
  }
}
```

### `demotePart`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "demotePart",
    "entityId": "part-001"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Hosted Window",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.0,
      "height": 1.2
    },
    "sillHeight": 0.9
  }
}
```

`objects/wall-001/part-001.json`

```json
{
  "id": "part-001",
  "recordSchemaVersion": 1,
  "type": "part",
  "role": "subblock",
  "name": "Rahmen",
  "references": {
    "hostRef": "window-001"
  },
  "parameters": {
    "part": "frame",
    "hostPosition": 2,
    "frame": {
      "width": 0.09,
      "depth": 0.1
    }
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "part": 1,
    "renovation-filter": 10,
    "view": 1
  }
}
```

`objects/wall-001/window-001.json`

```json
{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Hosted Window",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "wall-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "opening": {
      "centerDistanceAlongHost": 2.0,
      "width": 1.0,
      "height": 1.2
    },
    "sillHeight": 0.9,
    "frame": {
      "width": 0.09,
      "depth": 0.1
    }
  }
}
```

Gelöschte Dateien:

- `objects/wall-001/part-001.json`

### `createSavedView`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createSavedView",
    "viewId": "view-001",
    "name": "Umbau 1:50",
    "scale": 50,
    "settings": [
      { "setting": "combination", "kind": "penSet", "id": "pen-set-002" },
      { "setting": "combination", "kind": "renovationFilter", "id": "renovation-filter-002" }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "override": 1,
    "pen-set": 2,
    "renovation-filter": 10,
    "saved-view": 1,
    "view": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "override": 1,
    "pen-set": 2,
    "renovation-filter": 10,
    "saved-view": 2,
    "view": 1
  }
}
```

`saved-views/saved-view-002.json`

```json
{
  "id": "saved-view-002",
  "recordSchemaVersion": 1,
  "type": "savedView",
  "name": "Umbau 1:50",
  "viewRef": "view-001",
  "scale": 50,
  "penSetRef": "pen-set-002",
  "renovationFilterRef": "renovation-filter-002"
}
```

### `changeSavedView`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "changeSavedView",
    "savedViewId": "saved-view-001",
    "settings": [
      { "setting": "scale", "value": 50 },
      { "setting": "combination", "kind": "penSet", "id": "pen-set-002" },
      { "setting": "combination", "kind": "modelViewOptions", "id": "model-view-options-002" }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`saved-views/saved-view-001.json`

```json
{
  "id": "saved-view-001",
  "recordSchemaVersion": 1,
  "type": "savedView",
  "name": "Eingabeplan",
  "viewRef": "view-001",
  "scale": 100,
  "penSetRef": "pen-set-001"
}
```

Dateien nachher (neue und geänderte, vollständig):

`saved-views/saved-view-001.json`

```json
{
  "id": "saved-view-001",
  "recordSchemaVersion": 1,
  "type": "savedView",
  "name": "Eingabeplan",
  "viewRef": "view-001",
  "scale": 50,
  "penSetRef": "pen-set-002",
  "modelViewOptionsRef": "model-view-options-002"
}
```

### `createFloorPlanView`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "createFloorPlanView",
    "storeyId": "storey-ground"
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "renovation-filter": 10,
    "view": 2
  }
}
```

`views/view-002/view.json`

```json
{
  "id": "view-002",
  "recordSchemaVersion": 1,
  "type": "view",
  "viewType": "floorPlan",
  "name": "Erdgeschoss",
  "storeyRef": "storey-ground"
}
```

### `setViewOverride`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "setViewOverride",
    "viewId": "view-001",
    "entityIds": ["wall-001"],
    "settings": [
      { "key": "color", "value": "#cc0000" },
      { "key": "pen", "value": 7 }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "override": 1,
    "pen-set": 2,
    "renovation-filter": 10,
    "saved-view": 1,
    "view": 1
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`id-counters.json`

```json
{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "line-type": 4,
    "model-view-options": 2,
    "override": 2,
    "pen-set": 2,
    "renovation-filter": 10,
    "saved-view": 1,
    "view": 1
  }
}
```

`views/view-001/overrides/override-002.json`

```json
{
  "id": "override-002",
  "recordSchemaVersion": 1,
  "type": "viewOverride",
  "overrideType": "graphical",
  "references": {
    "viewRef": "view-001",
    "targetObjectRef": "wall-001"
  },
  "parameters": {
    "pen": 7,
    "color": "#cc0000"
  }
}
```

### `resetViewOverrides`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "resetViewOverrides",
    "viewId": "view-001",
    "entityIds": ["wall-003"]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`views/view-001/overrides/override-001.json`

```json
{
  "id": "override-001",
  "recordSchemaVersion": 1,
  "type": "viewOverride",
  "overrideType": "graphical",
  "references": {
    "viewRef": "view-001",
    "targetObjectRef": "wall-003"
  },
  "parameters": {
    "color": "#808080"
  }
}
```

Gelöschte Dateien:

- `views/view-001/overrides/override-001.json`

### `changeObjectParameters`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "changeObjectParameters",
    "entityIds": ["slab-001"],
    "settings": [
      { "key": "sideSurfaces.top", "value": "surface-wood" },
      { "key": "sideSurfaces.bottom", "value": "surface-plaster" },
      { "key": "cutContourPen", "value": 3 }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      { "point": [0.12, 0.12], "bulge": 0.0 },
      { "point": [7.88, 0.12], "bulge": 0.0 },
      { "point": [7.88, 5.88], "bulge": 0.0 },
      { "point": [0.12, 5.88], "bulge": 0.0 }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/slab-001/object.json`

```json
{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "name": "Decke",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "outline": [
      {
        "point": [
          0.12,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          7.88,
          0.12
        ],
        "bulge": 0.0
      },
      {
        "point": [
          7.88,
          5.88
        ],
        "bulge": 0.0
      },
      {
        "point": [
          0.12,
          5.88
        ],
        "bulge": 0.0
      }
    ]
  },
  "parameters": {
    "thickness": 0.2,
    "baseOffset": 3.0,
    "sideSurfaces": {
      "top": "surface-wood",
      "bottom": "surface-plaster"
    },
    "cutContourPen": 3
  }
}
```

### `moveIntoBlock`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "moveIntoBlock",
    "entityIds": ["freeform-001"],
    "hostRef": null
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`objects/wall-001/freeform-001.json`

```json
{
  "id": "freeform-001",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "subblock",
  "name": "Flower Box In The Window",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "window-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "size": [0.8, 0.2, 0.2]
  }
}
```

`objects/wall-001/freeform-002.json`

```json
{
  "id": "freeform-002",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "subblock",
  "name": "Hook On The Flower Box",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "freeform-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "size": [0.05, 0.05, 0.1]
  }
}
```

Dateien nachher (neue und geänderte, vollständig):

`objects/freeform-001/freeform-002.json`

```json
{
  "id": "freeform-002",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "subblock",
  "name": "Hook On The Flower Box",
  "layerRef": "layer-001",
  "references": {
    "hostRef": "freeform-001"
  },
  "placement": {
    "coordinateFrame": "host"
  },
  "parameters": {
    "size": [
      0.05,
      0.05,
      0.1
    ]
  }
}
```

`objects/freeform-001/object.json`

```json
{
  "id": "freeform-001",
  "recordSchemaVersion": 1,
  "type": "freeform",
  "role": "block",
  "name": "Flower Box In The Window",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project"
  },
  "parameters": {
    "size": [
      0.8,
      0.2,
      0.2
    ]
  }
}
```

Gelöschte Dateien:

- `objects/wall-001/freeform-001.json`
- `objects/wall-001/freeform-002.json`

### `changeSavedView`

#### Beispiel

Eingabe von `propose_change`, so schickt sie die KI:

```json
{
  "change": {
    "type": "changeSavedView",
    "savedViewId": "saved-view-001",
    "settings": [
      {
        "setting": "own",
        "kind": "modelViewOptions",
        "entries": [[{ "key": "hatches", "value": false }]]
      }
    ]
  }
}
```

Dateien vorher (geänderte und gelöschte, vollständig):

`saved-views/saved-view-001.json`

```json
{
  "id": "saved-view-001",
  "recordSchemaVersion": 1,
  "type": "savedView",
  "name": "Eingabeplan",
  "viewRef": "view-001",
  "scale": 100,
  "penSetRef": "pen-set-001"
}
```

Dateien nachher (neue und geänderte, vollständig):

`saved-views/saved-view-001.json`

```json
{
  "id": "saved-view-001",
  "recordSchemaVersion": 1,
  "type": "savedView",
  "name": "Eingabeplan",
  "viewRef": "view-001",
  "scale": 100,
  "penSetRef": "pen-set-001",
  "modelViewOptions": {
    "hatches": false,
    "assemblies": "full",
    "window": {
      "display": "detailed"
    },
    "door": {
      "display": "detailed"
    },
    "stair": {
      "display": "detailed"
    }
  }
}
```

## Begriffe

**Project Entity**:
Alles mit stabiler Identität: Storey, Bauteil, View, Baustoff, Routine.
_Avoid_: Item

**Project Record**:
Die gespeicherte Textform einer Project Entity (Datei, Ordner oder Eintrag).
_Avoid_: Entity, Object File

**Project Record Structure (Ordnerstruktur)**:
Anordnung der Ordner und Dateien, in denen die Project Records eines Projekts liegen.
_Avoid_: Project Layout, File Layout

**Project Index**:
Verzeichnis, das der Project Kernel beim Laden aus den Project Records baut: zu jeder ID einer Project Entity ihre Art, der Pfad ihres Project Record und ihre Verweise (Storey, Host, Asset, View, Abhängigkeiten). Wird nur berechnet, nie gespeichert.

**Addressable / Non-Addressable**:
Hat eine eigene stabile ID – oder ist nur ein berechnetes Detail eines Besitzers.
_Avoid_: File-Backed, Selectable, Uneditable, Invisible

**Main ID (Main-ID)**:
Endgültige ID einer Project Entity, `<präfix>-NNN`, z. B. `wall-015`: fortlaufend je Präfix über `id-counters.json`, nie wiederverwendet. Vergeben beim Anlegen auf `main` oder beim ersten Ankommen in `main` (Merge, *Auswahl in main übernehmen*); danach ändert sie sich nie, außer beim Nachrücken eigener, nie gepushter Objekte auf `main` (Hinweis in der App, `moved` in der Provenance). Die Nummern vergibt der Kernel in der Reihenfolge der Erstellungszeit, Hosts vor Subblöcken ([ADR 0019](docs/adr/0019-id-system-branch-id-und-main-id.md), gebaut mit [#458](https://github.com/ghostcrawler24/Formwerk/issues/458), [#460](https://github.com/ghostcrawler24/Formwerk/issues/460) und [#463](https://github.com/ghostcrawler24/Formwerk/issues/463)).
_Avoid_: Nummer (das ist die Element Number), UID

**Branch ID (Branch-ID)**:
ID einer Project Entity, die es nur in einem Branch außer `main` gibt, `<präfix>~<Branch-Kürzel>-<Zufall>`, z. B. `wall~DV-7f3k9q` (Zufall: 6 Zeichen); eindeutig ohne Abstimmung, nie wiederverwendet. Beim ersten Ankommen in `main` wechseln Ordner, `id` und alle Verweise einmal auf die Main ID; die Branch ID bleibt als Feld `branchId` und in der Zuordnungstabelle (`mainIds` in `provenance/merge/`) stehen. Texte mit einer alten Branch ID werden nie umgeschrieben, nur in der Anzeige aufgelöst ([ADR 0019](docs/adr/0019-id-system-branch-id-und-main-id.md), gebaut mit [#454](https://github.com/ghostcrawler24/Formwerk/issues/454), [#456](https://github.com/ghostcrawler24/Formwerk/issues/456), [#458](https://github.com/ghostcrawler24/Formwerk/issues/458) und [#461](https://github.com/ghostcrawler24/Formwerk/issues/461)).
_Avoid_: temporäre ID, Entwurfs-ID

**Branch Code (Branch-Kürzel)**:
Kurzes Zeichen eines Model Branch in seinen Branch IDs, z. B. `DV`: beim Anlegen des Branch aus seinem Namen gebildet, änderbar, im Projekt eindeutig, 1 bis 4 Zeichen `A–Z0–9`, ein Buchstabe zuerst. Er steht in `branch-codes.json`, die ein eigener Commit beim Anlegen des Branch ergänzt ([ADR 0019](docs/adr/0019-id-system-branch-id-und-main-id.md), gebaut mit [#455](https://github.com/ghostcrawler24/Formwerk/issues/455)).
_Avoid_: Branch-Präfix

**ID Scheme (ID-Schema)**:
Art, wie der Project Kernel im aktuellen Stand neue IDs vergibt: *Main* (Main ID) oder *Branch mit Code* (Branch ID). Der Application Orchestrator setzt es aus dem Git-Branch und seinem Branch Code (`IdScheme`).

**Zuordnungstabelle**:
Zuordnung Branch ID → Main ID aller Bauteile, die in `main` angekommen sind. Sie ist keine eigene Datei, sondern steht zusammen in den Dateien unter `provenance/merge/`; alte Branch IDs in Texten werden darüber aufgelöst. Sie nennt auch die neue ID jeder Freiform, die beim Öffnen vom Object zur eigenen Art umgestellt wurde (`generic-001` → `freeform-001`).

**Promotion**:
Ein Non-Addressable Detail (z. B. eine Wandschicht) zu einer eigenen Project Entity machen. Gebaut für die Details von Fenster und Tür (Promoted Detail): *Detail fördern* (KI: `promotePart`), zurück mit *Detail zurücknehmen* (`demotePart`).
_Avoid_: Extraction, Conversion

**Group (Gruppe)**:
Bauteile, die gemeinsam ausgewählt und bearbeitet werden, ohne fachlich voneinander abzuhängen. Nicht die Node Group (zusammengefasste Nodes).
_Avoid_: Module, Block, Node Group

**Module (Modul)**:
Original aus Bauteilen, das mehrfach platziert wird, wie das Modul in Archicad; jede Platzierung zeigt das Original, eine Änderung am Original gilt für alle. Nicht das Component Module im Code.
_Avoid_: Hotlink, Group, Array, Component Module

**Module Instance (Modul-Instanz)**:
Eine Platzierung eines Module mit eigener Lage und Drehung, ohne eigene Bauteile.
_Avoid_: Copy, Hotlink

**3D Object**:
Bauteil mit 3D-Darstellung.
_Avoid_: Body

**Component Kind (Bauteilart)**:
Art eines 3D Object, aus dem Feld `type` seines Project Record beim Laden gelesen. Der Kernel kennt heute `wall` (Wand), `slab` (Decke), `window` (Fenster), `door` (Tür), `freeform` (Freeform), `genericObject` (Object), `part` (Promoted Detail) und `stair` (Treppe). Sie kennt ihren Anzeigenamen („Wand“); eine Art ohne eigenen, heute das Object, sagt das und heißt in Meldungen „Bauteil“. Eine unbekannte Art behält ihren Text und wird von der Prüfung gemeldet. Was der Kernel sonst über eine Art weiß (z. B. Parameterliste, Prüfung, Mengen, Typen), steht in ihrem Component Module; die Registry findet es ([ADR 0010](docs/adr/0010-modul-pro-bauteilart.md)).
_Avoid_: Object Type, Typ

**Component Module (Bauteilmodul)**:
Code-Modul einer Component Kind im Project Kernel hinter der Schnittstelle `ComponentModule` (`crates/project-kernel/src/component/`): Parameterliste, Werte lesen und schreiben, Prüfung, Hüllquader, Mengen, ID-Präfix, Rolle, Regeln und Kennwerte für die KI, Werte für Kriterien, Verbindungen, Spiegeln, Asset-Verweise, Verschneidung, Eingaben des Cache Key und Typen. Pflicht sind Art, ID-Präfix und Regeln. Die Registry liefert es zu jeder Art ([ADR 0010](docs/adr/0010-modul-pro-bauteilart.md)). Nicht das Module (Modul) aus Bauteilen wie in Archicad.
_Avoid_: Modul (allein), Werkzeug-Modul

**Component Source**:
Vertrag, über den eine Bauteilart ihre Bauteile in die Szene gibt: ID, Base Storey, Cache Key, Körper und Teile des Grundrisses (`trait ComponentSource` im Application Orchestrator).

**Description (Beschreibung)**:
Freier Text eines 3D Object im Feld `description` seines Project Record, direkt nach `name`, höchstens 500 Zeichen, z. B. „Aussenwand Nord, tragend“. Er ist ein Feld des Elements, kein Parameter seines Main Node ([ADR 0020](docs/adr/0020-grundsaetze-des-node-graphen.md)); die Parameterliste jeder Component Kind zeigt ihn zusätzlich, Nutzer und KI setzen ihn mit *Einstellungen ändern*, und die Übersicht der KI zeigt ihn. Werkzeug-Voreinstellungen, Pipette und Spritze lassen ihn aus: Er gehört zu einem Bauteil, nicht zu einem Werkzeug.
_Avoid_: Kommentar, Notiz

**Block**:
3D Object, das allein auf einem Storey steht, z. B. eine Wand (`role` `block`). Sein Ordner `objects/<ID>/` enthält auch die Dateien aller Subblocks, die auf irgendeiner Ebene in ihm sitzen ([ADR 0022](docs/adr/0022-verschachtelung-und-promotion.md)).
_Avoid_: Host Object

**Subblock**:
3D Object, das nur in seinem Host existiert, z. B. ein Fenster (`role` `subblock`). Fenster, Tür und Promoted Detail sind immer Subblock, Freiform und Objekt dürfen Block oder Subblock sein. Kann selbst Subblocks haben, ohne Tiefenbegrenzung; seine Datei liegt immer im Ordner des obersten Blocks ([ADR 0022](docs/adr/0022-verschachtelung-und-promotion.md)). Darf aus seinem Host herausragen (kein Fehler, keine Warnung), muss ihn aber immer berühren ([ADR 0018](docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md)).
_Avoid_: Child Object

**hostRef**:
Feld `references.hostRef` eines Subblocks mit der ID seines Hosts, eines Bauteils beliebiger Art. Von Host zu Host führt es zum obersten Block (Host-Kette). Eine Schleife ist der Validation Error `hostCycle`, eine Datei außerhalb des Ordners des obersten Blocks `subblockOutsideBlockFolder`, ein Block mit `hostRef` `blockWithHost`. „In Block aufnehmen“ setzt es bei Freiform und Objekt, „Aus Block lösen“ entfernt es (Befehl `moveIntoBlock`; ein Fenster oder eine Tür hängt `rehostOpening` um) ([ADR 0022](docs/adr/0022-verschachtelung-und-promotion.md)).
_Avoid_: Parent, parentRef

**Freeform (Freiform)**:
Element ohne Werkzeug, gezeichnet oder per Node Workflow aufgebaut: ein Main Node (3D: Position, Geschoss, Drehung und Standard-Baustoff; 2D: die View) und einfache Nodes. Feld `type` `freeform`, IDs `freeform-001` ([ADR 0020](docs/adr/0020-grundsaetze-des-node-graphen.md)). Bis ihr Main Node und ihre Nodes gebaut sind (M11), ist sie ein Quader mit `parameters.size`. Parametrische und mitgelieferte Elemente der Library sind Freeforms; ein importiertes Mesh ist ein Object. In 2D ist sie ein Annotation Object der View.
_Avoid_: Base, Grundkörper, genericObject (das ist das Object)

**Object (Objekt)**:
3D Object aus einer Datei, Feld `type` `genericObject`: ein importiertes Mesh (z. B. OBJ, glTF) als Asset unter `assets/`, platziert, gedreht und pro Achse skaliert, ohne Nodes für seine Form (`parameters.kind` `assetReference`; ein Grundkörper `primitive` ist ein Validation Error, das ist eine Freeform). Liegt wie die Freiform-Vorlagen in der Library. Darf wie die Freeform in einem Bauteil sitzen und selbst Subblocks aufnehmen ([ADR 0022](docs/adr/0022-verschachtelung-und-promotion.md)).
_Avoid_: Bibliotheksobjekt (für mitgelieferte parametrische Elemente, das sind Freeforms), Asset (das ist die Datei)

**Promoted Detail (Gefördertes Detail)**:
Detail eines Fensters oder einer Tür (Rahmen, Verglasung, Fensterbank innen oder außen, Zarge, Türblatt), das durch Promotion ein Subblock mit eigener ID und Datei ist, Feld `type` `part`, IDs `part-001`. `parameters.part` nennt das Detail, seine eigenen Werte stehen daneben unter demselben Pfad wie vorher im Host und gelten vor dessen Typ. Layer, Geschoss, Umbau-Status, Sichtbarkeit und AI-Lock hat es vom Host. *Detail zurücknehmen* gibt die Werte zurück ([ADR 0022](docs/adr/0022-verschachtelung-und-promotion.md)).
_Avoid_: Bauteil im Fenster, Teil (allein)

**Library (Bibliothek)**:
Katalog der Freiform-Vorlagen und Objects mit Kategorien, Schlagworten, Vorschaubild und Suche, in drei Ablagen: mitgeliefert mit der App, im Projekt (versioniert) und persönlich über alle Projekte. Was man daraus platziert, kommt als Kopie ins Projekt. Ergänzungs-Vorlagen sind keine Einträge der Library, sondern Node Templates ([ADR 0020](docs/adr/0020-grundsaetze-des-node-graphen.md)).
_Avoid_: Objektbibliothek, GDL

**Stair (Treppe)**:
Block, der von seinem Base Storey zu einem höheren Top Storey führt, je mit Versatz. Feld `type` `stair`, IDs `stair-001`. Gezeichnet wird ihre Walking Line; Anzahl und Höhe der Steigungen (Riser), Auftritt (Going), Läufe und Podeste (Landing, eines an jedem Knick) berechnet der Kernel daraus und aus den Geschosshöhen und speichert sie nie. Massiv mit Laufplatte oder mit Wangen (Stringer) innerhalb der Laufbreite. Experimentell auch gewendelt (`winder`: Keilstufen statt des Podests am Knick) und als Spindeltreppe (`spiral`: Stufen rund um eine Säule, mit Drehsinn und Drehwinkel) ([Treppe](Documentation/zeichenwerkzeuge/treppe.md), Kernel gebaut mit [#603](https://github.com/ghostcrawler24/Formwerk/issues/603), Anlegen mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604)).
_Avoid_: Staircase, Treppenhaus (das ist der Raum)

**Walking Line (Lauflinie)**:
Polylinie einer Stair vom Antritt unten zum Austritt oben, Feld `placement.walkingLine`, Punkte `[x, y]` in Metern. Sie liegt in der Mitte des Laufs oder an seiner linken oder rechten Kante (`walkingLineSide`, aufwärts gesehen). Ihre Punkte zwischen Anfang und Ende heißen Knicke; „Lauflinie bearbeiten“ verschiebt einen Punkt, fügt einen Knick ein oder löscht ihn, die letzten zwei Punkte bleiben. Bei einer Spindeltreppe hat sie genau zwei Punkte, den Antritt und die Mitte der Säule; ihr Abstand ist der Radius der Lauflinie ([Festlegung](Documentation/zeichenwerkzeuge/treppe.md#spindeltreppe)).
_Avoid_: Achse, Reference Line

**Riser Ratio (Steigungsverhältnis)**:
Steigungshöhe und Auftritt einer Stair, z. B. 17,5 / 28 cm. Der Kernel berechnet beide (`riserHeight`, `going`) und speichert sie nie; die KI liest sie in der Übersicht und mit `read_component`. Man ändert sie über `targetRiser` oder `stepRule`, mit `riserCountOverride` oder `goingOverride` ([Treppe](Documentation/zeichenwerkzeuge/treppe.md#ki)).
_Avoid_: Steigmaß, Schrittmaß (das ist 2 Steigungen + 1 Auftritt)

**Break Line (Bruchlinie)**:
Linie quer über eine Stair im Grundriss, wo sie die Schnitthöhe erreicht: davor ist die Treppe durchgezogen, darüber gestrichelt ([Treppe](Documentation/zeichenwerkzeuge/treppe.md#grundriss)).
_Avoid_: Schnittlinie

**Object Component**:
Inneres Detail eines Bauteils ohne eigene ID: Wandschicht, Rahmen, Glas, Loch.
_Avoid_: Part

**Architectural Rule**:
Fachregel, welche Rollen und Beziehungen zwischen Bauteilen gültig sind.
_Avoid_: Hard-Coded Type, Storage Rule

**Storey**:
Geschoss.
_Avoid_: Floor, Level

**Storey Reference**:
Bezug der Höhenlage oder Höhe eines Bauteils auf einen Storey, meist mit Versatz. Ändert sich der Storey, passt sich das Bauteil an.
_Avoid_: Storey Ownership, Floor Assignment

**Base / Top Storey Reference**:
Storey Reference der Unter- bzw. Oberkante eines Bauteils, mit Versatz.
_Avoid_: Home Story, Origin Storey, Top Link, Upper Storey

**Coordinate System (Koordinatensystem)**:
Das Koordinatensystem des Projekts, in Metern. Im Grundriss zeigt +x nach rechts (Osten) und +y nach oben (Norden). In Schnitt und Ansicht zeigt nach oben z, die Höhe über dem Projektnullpunkt; ein Storey liegt auf seiner Höhe (`elevation`), waagrecht verläuft die Schnitt- oder Blickrichtung. In 3D gelten x und y wie im Grundriss, z ist die Höhe. Die Achse einer Wand, die Mitte einer Öffnung und die Kennwerte der KI nennen Punkte als `[x, y]` in diesem System.
_Avoid_: Weltkoordinaten, Raster

**Hosting Relationship**:
Beziehung, in der ein Host, Block oder Subblock, einem Subblock Platz und Kontext gibt (`hostRef`). Wird der Host gelöscht, gehen alle abhängigen Elemente mit, auf jeder Ebene.
_Avoid_: Folder Containment

**Dependency Relationship**:
„Hängt fachlich ab von“.
_Avoid_: Parent-Child Link, File Relationship

**Organizing Relationship**:
„Ist nur einsortiert unter“, ohne fachliche Abhängigkeit.
_Avoid_: Hosting, Containment

**Connection (Verknüpfung)**:
Gespeicherte Verbindung zweier Elemente über ihre Main Nodes, z. B. eine Wandecke.

**Reference Side (Bezugsseite)**:
Wo Achse bzw. Höhe im Querschnitt liegt: Kante, Mitte, Schicht (Übergang zwischen zwei Schichten) oder frei (Wert innerhalb der Gesamtdicke). Links und rechts gelten in Richtung der Achse, vom Anfang zum Ende gesehen: Bei `left` ist die Achse die linke Längsseite der Wand, die Wand liegt rechts davon, bei `right` umgekehrt; Schicht und frei zählen von der linken Seite.

**Element Side (Seite)**:
Benannte Fläche eines Bauteils nach ihrer Bedeutung, z. B. Wand innen, außen, oben oder Kante eines Umrisses; Ziel von Oberflächen-Overrides und Textur-Ausrichtung.
_Avoid_: Face, Mesh-Fläche

**Zone**:
3D Object, das einen Raum beschreibt: Name, Nummer, Kategorie und Flächen.
_Avoid_: Space, Room-Objekt

**Arch (Stichbogen, Rundbogen)**:
Oberer Abschluss eines Fensters als Kreisbogen über seinem Bogenansatz: der Stichbogen (`segmentalArch`) mit eigener Stichhöhe (`archRise`), höchstens der halben Breite, der Rundbogen (`roundArch`) als Halbkreis mit der halben Breite als Stich. Die Höhe des Fensters misst bis zum Scheitel. Daneben das Rundfenster (`round`), ein Kreis so breit wie hoch.
_Avoid_: Segmentbogen, Bogenhöhe (für die Stichhöhe)

**Opening (Öffnung)**:
Oberbegriff für Fenster und Tür: ein Subblock, der in seiner Wand ein Loch schneidet; im Code `component/opening/` für das, was beide teilen. Nicht das Werkzeug Durchbruch (Penetration).
_Avoid_: Durchbruch, Hole

**Penetration (Durchbruch)**:
Subblock des Werkzeugs *Durchbruch* (`penetration`, M20), der eine Aussparung beliebiger Form in Wand, Decke oder Dach schneidet, auch durch weitere Bauteile. Nicht zu verwechseln mit der Opening (Fenster, Tür), der Aussparung (innerer Umriss einer Decke) und dem Loch (Object Component).
_Avoid_: Öffnung (das ist der Oberbegriff für Fenster und Tür), Hole

**Empty Window (leeres Fenster)**:
Fenster ohne Rahmen und Glas, z. B. ein Durchgang oder eine Nische, mit allem, was ein Fenster in seiner Wand kann. Kein Durchbruch (Penetration): Es sitzt nur in einer Wand und hat die Form eines Fensters.
_Avoid_: Leere Öffnung

**Panelled Leaf (Kassettentürblatt)**:
Türblatt mit Kassetten: rechteckige Vertiefungen auf beiden Seiten in Zeilen und Spalten, getrennt von Friesen gleicher Breite am Rand und zwischen den Kassetten. Blattart `panelled` mit `leaf.panels`; ohne Glas.
_Avoid_: Füllungstür (für das Blatt), Paneel

**Slope Area (Gefällefläche)**:
Teil einer Decke oder einer ihrer Schichten mit eigenem Gefälle, begrenzt vom Umriss und von Teilungslinien (Grat, Kehle). Benachbarte Gefälleflächen treffen sich an ihrer Teilungslinie auf gleicher Höhe. Gespeichert werden nur die Teilungslinien und je Gefällefläche ein Pfeil, nie die Fläche selbst; ohne Pfeil liegt sie eben.
_Avoid_: Gefällezone

**Solid Operation (Verschneidung)**:
Beziehung, in der ein Operator-Element den Körper eines Ziel-Elements verändert (abziehen, Schnittmenge, vereinigen) und bei jeder Änderung neu wirkt. Gespeichert nur als Nodes im Graphen des Ziels: Boolean mit einem Element-Verweis auf den Operator ([ADR 0020](docs/adr/0020-grundsaetze-des-node-graphen.md)).
_Avoid_: Trim, Boolean (für die Beziehung; Boolean ist der Node)

**Renovation Status (Umbau-Status)**:
Ob ein Bauteil Bestand (`existing`), Abbruch (`demolish`) oder Neu (`new`) ist. Das Feld `renovationStatus` steht am Rahmen der Bauteil-Datei jeder Bauteilart; fehlt es, gilt Neu, und Neu wird nie geschrieben. Es ist ein Parameter im gemeinsamen Teil der Parameterliste, ein Feld der Werkzeug-Voreinstellungen und ein Kriterium der Abfrage, unabhängig vom Layer. Ein Feld des Elements, kein Parameter seines Main Node. Der Renovation Filter blendet nach ihm aus, das Stiftset „Umbau“ färbt nach ihm (#327).
_Avoid_: Phase

**Renovation Filter (Umbau-Filter)**:
Benannter Eintrag in `cad/renovation-filters.json`, der je Renovation Status sagt, ob seine Bauteile gezeigt werden (`visible`; fehlt das Feld, gezeigt) und wie: Stift (`pen`), Farbe (`color`) und Linientyp (`lineTypeRef`), zusätzlich zum Stiftset; ein leeres Feld ändert nichts. Mitgeliefert: „Alle“, das ohne Wahl gilt und nur sagt, dass alles gezeigt wird, „Neu und Bestand“, „Abbruch und Bestand“ und „Alle · SIA-Farben“ in SIA-Farben, alle drei auch „· Graustufen“ und „· Entwurf“; ein älteres Projekt bekommt sie beim Öffnen (#579). Eine der Kombinationen einer Saved View (`renovationFilterRef`), gewählt je View: Die Saved View speichert die Wahl, am Grundriss eines Geschosses und in 3D gilt sie für die Sitzung. Was er ausblendet, fehlt dort und wird dort nicht ausgewählt; im Grundriss und in 3D ist die Wand ganz, wo er ein Fenster oder eine Tür ausblendet.
_Avoid_: Filter, Phasenfilter

**CAD Attribute**:
Wiederverwendbare Einstellung: Layer, Building Material, Surface, Hatch Pattern, Aufbau, Stift, Profil, Einheit.
_Avoid_: Style

**Building Material (Baustoff)**:
CAD Attribute, das 2D und 3D verbindet: Schnittschraffur, Stifte der Schnittfläche, Surface, Verschneidungspriorität. Ist ein Parameter im Node, kein eigener Node.
_Avoid_: Material

**Surface (Oberfläche)**:
Aussehen in 3D: Farbe, Textur, Rauheit, Metall, Transparenz, Emission (Leuchten); Transparenz auch aus dem Alphakanal der Textur.

**Hatch Pattern (Schraffur-Muster)**:
Gespeichertes Muster für Schnittflächen und 2D-Schraffuren, selbst aus Nodes aufgebaut.

**Assembly (Aufbau)**:
CAD Attribute mit geordneten Schichten, je Building Material, Dicke und Layer Kind (Schichtart), auf das eine Wand, eine Decke und später ein Dach statt einer Dicke verweisen können (`assemblyRef`; für welche, sagt `useWith`). In der Wand liegen die Schichten in ihrer Reihenfolge von der linken zur rechten Längsseite, in Richtung der Achse vom Anfang zum Ende gesehen; in der Decke von oben nach unten.
_Avoid_: Composite, Mehrschichtaufbau

**Corner Window (Eckfenster)**:
Fenster, das über eine verknüpfte Wandecke (L) in die Partnerwand läuft: ein Schenkel in der eigenen Wand, der zweite in der Partnerwand, die aus der Verknüpfung berechnet wird. Beide Schenkel messen ab dem Schnittpunkt der Wandachsen. Die Schenkel treffen sich an einem Eckpfosten oder als Ganzglasecke; der zweite Schenkel kann eine eigene Teilung haben. Feld `corner` am Fenster, kein Wert des Fenstertyps.
_Avoid_: Winkelfenster

**Window Type / Door Type (Fenstertyp, Türtyp)**:
CAD Attribute, auf das Fenster bzw. Türen verweisen (`typeRef`): Rahmen, Teilung, Verglasung, Türblatt, Zarge, nie Lage und Maße. Ein Fenster überschreibt einzelne Werte seines Typs; eine Änderung am Typ ändert alle Fenster, die den Wert nicht überschreiben. *Auf Typ zurücksetzen* nimmt einen überschriebenen Wert wieder aus dem Typ, *In Typ übernehmen* macht ihn zum Wert des Typs, *Als Typ speichern* macht aus den Werten eines Fensters einen neuen Typ.
_Avoid_: Favorit, Vorlage

**Layer Kind (Schichtart)**:
Art einer Schicht eines Assembly, Feld `kind`: Kern (`core`), andere Schicht (`other`) oder Endbearbeitung (`finish`). An Anschlüssen gewinnt ein Kern gegen eine Endbearbeitung, sonst entscheidet die Verschneidungspriorität des Building Material.

**Sliding Door (Schiebetür)**:
Tür (`doorKind` `sliding`) mit einem Blatt, das nicht aufschlägt, sondern läuft: vor der Wand auf der Wandseite `swingSide` (`slidingKind` `surface`), in die Richtung `slideTo` (zum Anfang oder Ende der Wandachse), mit der Überdeckung `overlap` an den Rändern der Öffnung. Bandseite, Drehrichtung nach DIN und Aufschlag-Symbol hat sie nicht. Läuft das Blatt über das Wandende, ist das eine Warnung (`slideBeyondWall`).
_Avoid_: Schiebefenster (anderes Bauteil), Schiebetor

**Wall Pocket (Wandtasche)**:
Hohlraum in der Mitte einer Wand neben der Öffnung einer Schiebetür, die in die Wand läuft (`slidingKind` `pocket`): so hoch wie die Öffnung, so lang wie das Blatt und so dick wie das Blatt plus das Spiel `pocketClearance` der Projekt-Einstellungen auf jeder Seite. Sie gehört zur Tür und wandert mit ihr; reicht sie über das Wandende, ragt die Tür heraus. Überschneidet sie eine andere Öffnung oder deren Tasche (`pocketOverlap`) oder ist die Wand nicht dicker als sie (`wallTooThinForPocket`), ist das ein Fehler.
_Avoid_: Schiebetürkasten, Laufkasten

**Line Type (Linientyp)**:
CAD Attribute, das festlegt, wie eine Linie gezeichnet wird: durchgezogen, gestrichelt oder als Symbollinie.
_Avoid_: Linienart, Line Style

**Pen Set (Stiftset)**:
Benannte Zuordnung aller Stiftnummern zu Farbe und Dicke.
_Avoid_: Pen Table

**Intersection Group (Verschneidungsgruppe)**:
Zahl eines Layers; nur Bauteile, deren Layer dieselbe Zahl haben, verschneiden sich an Anschlüssen.

**Layer Combination (Layer-Kombination)**:
Benannter Zustand aller Layer (sichtbar, gesperrt, Drahtmodell, Verschneidungsgruppe), den eine Saved View wählt (`layerCombinationRef`) und zeigt, ohne ihn auf die Layer anzuwenden; die Sperre bleibt die des Projekts.

**Profile (Profil)**:
CAD Attribute mit einem eigenen Querschnitt, auf den Bauteile verweisen.
_Avoid_: Complex Profile, Node Template

**Criteria Set (Kriterien-Set)**:
Gespeicherte Bedingungen, welche Bauteile gemeint sind, z. B. „alle tragenden Wände im EG“.
_Avoid_: Filter, Query

**Model View Options (Modellansichtsoptionen)**:
Benannter Eintrag in `cad/model-view-options.json`, der nur die Darstellung im Grundriss ändert: `hatches` (Schraffuren an oder aus) und `assemblies` (`full`: alle Schichten eines Aufbaus, `core`: nur die der Schichtart `core`; ein Aufbau ohne Kern bleibt voll), dazu je Bauteilart, deren Component Module Stufen nennt, `display` (`window.display`, `door.display`, `stair.display`: `detailed` detailliert, `simplified` vereinfacht). Mitgeliefert: „Detailliert“ und „Übersicht“; ein älteres Projekt bekommt sie beim Öffnen (#579). Eine der Kombinationen einer Saved View (`modelViewOptionsRef`), gewählt je View; am Grundriss eines Geschosses gilt die Wahl für die Sitzung. 3D und Mengen ändern sie nie.
_Avoid_: Detail Level, LOD, Detailgrad, Model View Settings

**Override Rule (Override-Regel)**:
Eintrag in `cad/override-rules.json`, der ein Criteria Set (`criteriaSetRef`) mit einer Darstellung verbindet: Stift (`pen`), Farbe (`color`), Füllung (`fill`), Linientyp (`lineTypeRef`), Sichtbarkeit (`visibility`), je nur wenn genannt. Ändert nur die Darstellung im Grundriss, nie das Bauteil, seine Geometrie oder 3D. Mehrere gelten in fester Reihenfolge, die spätere gewinnt Feld für Feld; sie kommen nach Stiftset und Umbau-Filter und vor dem View Override. Eine Saved View speichert ihre Regeln mit der Reihenfolge (`overrideRuleRefs`); am Grundriss eines Geschosses gilt die Wahl für die Sitzung.
_Avoid_: Graphic Override Rule, Override-Kombination

**View**:
Das Original, in dem gezeichnet wird. 2D: Grundriss, Schnitt, Ansicht · 3D: Perspektive, Isometrie, Kamera. Jeder Storey hat genau eine Grundriss-View (`views/<view-id>/view.json`, `viewType` `floorPlan`, `storeyRef`), die mit ihm kommt und geht (gebaut mit #577; ältere Projekte bekommen sie beim Öffnen, #579); wie sie aussieht, steht nicht in ihr.
_Avoid_: Generated Drawing, Viewport

**Section (Schnitt)**:
View, die das Modell an einer im Grundriss gezeichneten Linie lotrecht schneidet und in Blickrichtung zeigt: Schnittflächen mit Schraffur und Stiften der Baustoffe, dahinter die Ansichtslinien, alles als Generated View Geometry. Kommt mit M25.
_Avoid_: Querschnitt (das ist der Querschnitt eines Bauteils oder Profils)

**Elevation (Ansicht)**:
View, die das Modell ohne Schnitt von außen in einer Blickrichtung zeigt, gesetzt über eine Linie im Grundriss. Kommt mit M25.
_Avoid_: Fassadenplan

**Section Marker (Schnitt- und Ansichtsmarker)**:
Die Linie im Grundriss, aus der eine Section oder Elevation entsteht, mit Verweis auf ihre View; ein Doppelklick öffnet sie, Nummer und Blatt kommen aus dem Layout, auf dem sie platziert ist.
_Avoid_: Schnittlinie (allein), Section Line

**Saved View (Ausschnitt)**:
View mit festgehaltenem Ausschnitt, Maßstab und Darstellung: Stiftset, Layer-Kombination, Umbau-Filter, Modellansichtsoptionen, Override-Regeln und Stil. Die View Overrides gehören zur View und gelten in allen ihren Saved Views. Eine Umstellung bleibt erst, wenn man sie speichert; statt auf eine benannte Kombination zu verweisen, kann sie eigene Werte nur für sich haben („Eigene Einstellungen“). Eine View hat beliebig viele, je eine Datei unter `saved-views/`; auch die KI legt sie an und stellt sie ein. M14 setzt sie auf Layouts. Nur eine Saved View auf einem Layout hält einen Model Branch im Projekt; die Branch-Wahl einer offenen View ist nutzerlokal.

**Layout (Plan)**:
Blatt mit Title Block, auf dem Saved Views platziert sind. „Plan“ meint in der UI immer das Layout.
_Avoid_: Sheet

**Planset**:
Ordner, der Layouts nummeriert und ordnet.

**Title Block (Plankopf)**:
Feld auf dem Layout mit Projekt, Planinhalt, Maßstab, Datum, Index, aus einer Vorlage.

**Layout Revision (Planindex)**:
Ausgegebener Stand eines Layouts (A, B, C …), gekoppelt an einen Model Commit mit Git-Tag.

**Master Layout (Masterlayout)**:
Vorlage mit Rahmen und Title Block, die viele Layouts teilen; eine Änderung gilt für alle.
_Avoid_: Title Block Template

**Schedule (Liste)**:
View, die Bauteile nach einem Criteria Set als Tabelle zeigt; ihre Zeilen werden berechnet.
_Avoid_: Interactive Schedule, Report

**Label (Beschriftung)**:
Annotation Object, das auf ein Bauteil verweist und dessen Werte zeigt.
_Avoid_: Text, Tag

**Revision Cloud (Änderungswolke)**:
Annotation Object, das eine Änderung zu einer Layout Revision markiert.

**Generated View Geometry**:
Aus 3D berechnete Planlinien und Füllungen, nicht direkt editierbar.
_Avoid_: Annotation, 2D Object

**Annotation Object**:
2D-Element einer View oder eines Layouts: Linie, Polylinie, Kreis, Schraffur, Bemaßung (Maß oder Kote), Text, 2D-Freeform.
_Avoid_: Draft Element, View Geometry

**View Override**:
Änderung der Darstellung in einer View (Stift, Farbe, Füllung, Linientyp, Sichtbarkeit), nie des Bauteils selbst. Im MVP ändert er nie die Geometrie der View. Ein Project Record je Bauteil und View, `views/<view-id>/overrides/<id>.json`, mit `overrideType` `graphical`; er gilt in allen Saved Views der View vor Stiftset, Umbau-Filter und Override Rules und geht mit seinem Bauteil. Auch die KI setzt und entfernt ihn, außer bei Bauteilen, die für sie gesperrt sind.
_Avoid_: Graphical View Override, Geometric View Override, Edited View Geometry, 2D Patch, Style Edit, Graphic Patch, Model Edit, 2D Geometry Edit

**Layout Contract (Layout-Vertrag)**:
Abmachung, über die sich jede Komponente der Oberfläche (Panel, Tab, Dialog, Topbar, Statusleiste) mit id, Titel und bevorzugtem Platz bei der UI Shell anmeldet, ohne ihren Platz je zu erfahren; die Anordnung bestimmt allein die Shell. Hat mit dem Layout (Plan) nichts zu tun.
_Avoid_: Layout (für die Anordnung der Oberfläche), Panel-Layout

**Hotspot**:
Stelle eines Bauteils, die ein Klick im Viewport treffen kann: bei der Wand der Körper (die Längskanten gehören dazu, eine, die nicht die Bezugslinie ist, bis 3 px außerhalb), ein Endpunkt der Achse (eine Ecke) oder die Bezugslinie zwischen den Enden (ein schmaler Streifen um die angezeigte Linie). Bei der Treppe dazu ein Punkt der Lauflinie, die Lauflinie dazwischen und eine Laufkante neben ihr. Der Viewport meldet sie, was ein Klick dort startet, entscheidet die UI.
_Avoid_: Griff, Handle

**Pet Palette**:
Kleine Werkzeugauswahl am Zeiger wie in ArchiCAD, die die Aktionen anbietet, die am getroffenen Hotspot eines ausgewählten Bauteils möglich sind. Ein Klick startet die Aktion des Hotspots sofort; die Pet Palette erscheint daneben, um zu einer anderen zu wechseln.
_Avoid_: Kontextmenü, Quickswitch

**Tool Registry**:
Feste Liste aller Werkzeuge eines Grundrisses (*Auswahl*, *Wand*, *Decke*, *Fenster*, *Tür*, *Messen*, *Markierungsbereich*; `TOOLS` in `app/src/workspace/ToolRegistry.ts`) in der Reihenfolge der Werkzeugleiste. Jedes Werkzeug ist eine Beschreibung (Kennung, Aktion mit Name, Symbol und Titel, Kürzel; bei einem zeichnenden Werkzeug Component Kind und Werkzeugseite) mit einer Instanz für Vorschau, Hinweis, Feld am Zeiger, Live-Anzeige, Palette, Infobox, Klick, Doppelklick, Ziehen und Escape; der Werkzeug-Hook verteilt nur auf das aktive Werkzeug. Ein neues Werkzeug ist eine Datei und ein Eintrag in der Liste.
_Avoid_: Werkzeugliste, Tool-Switch

**Edit Action**:
Bearbeiten-Befehl auf der Auswahl im Grundriss (*Verschieben*, *Drehen*, *Spiegeln*, *Ecke verschieben*, *Wand teilen*, *Teilen*, *Versetzen*, *Kante krümmen*, *Erhöhen*, *Anpassen*, *Multiplizieren*, *Schnittpunkt*, *Löschen*, *Bezugsseite*, *Auf Geschoss*), ein Unterwerkzeug der *Auswahl*. Jede ist eine Beschreibung (Name, Kürzel, Component Kinds, für die sie gilt, Hotspot-Arten, an denen sie startet, Ablehnung abhängig von Auswahl und Bauteilen, Multiplizieren, Kontextmenü) in einer festen Liste; Pet Palette, Kontextmenü, Kürzel, Escape und die Aktionen von *Multiplizieren* leiten sich aus der Liste ab. Höchstens eine läuft, ihre Klicks sind ihre Punkte. Ein neuer Bearbeiten-Befehl ist eine Datei und ein Eintrag in der Liste.
_Avoid_: Mode, Modus (das ist der AI Interaction Mode), Bearbeitungsmodus

**Selection Target**:
Auswahl der gerade gezeigten View, die eine Komponente außerhalb der Views liest und ändert, z. B. das Panel *Suchen & Auswählen*, mit dem Storey, den die View zeigt (`SelectionTarget`).

**Navigator**:
Panel links mit den *Views* und *Saved Views* des Projekts und den *View Overrides* der gewählten View, darunter die Einstellungen der gewählten Saved View; Layouts und Plansets kommen mit M14. Ein Klick wählt einen Eintrag, ein Doppelklick öffnet ihn als Tab in der Mitte; jede Saved View hat ihren eigenen. Das Kontextmenü benennt eine Saved View um, dupliziert und löscht sie (`app/src/workspace/NavigatorPanel.tsx`).
_Avoid_: Projektbaum, Ausschnitt-Mappe

**Infobox**:
Schmale Leiste in Topbar oder Statusleiste mit den wichtigsten Parametern des aktiven Werkzeugs bzw. der ausgewählten Bauteile, dort direkt änderbar.
_Avoid_: Eigenschaftenpanel

**Einstellungsdialog**:
Modaler Dialog mit der vollen Parameterliste der ausgewählten Bauteile oder der Voreinstellungen eines Werkzeugs (Doppelklick, Strg+T).

**Tool Preset (Werkzeug-Voreinstellung)**:
Werte, mit denen ein neues Bauteil eines Werkzeugs startet; nutzerlokal in `tool-presets.json`, nicht im Projekt.
_Avoid_: Favorit (gespeicherte Werkzeug-Einstellung, später)

**Work Environment (Arbeitsumgebung)**:
Einstellungen des Nutzers statt des Projekts, z. B. Fang, Konstruktionsraster und die Diff-Farbpalette (`WorkEnvironment`).
_Avoid_: Projekteinstellungen

**Marquee (Markierungsbereich)**:
Bereich, der das Bearbeiten und die 3D-Darstellung auf seinen Inhalt begrenzt.
_Avoid_: Auswahlrechteck, Selection

**Guide Line (Hilfslinie)**:
Linie, die beim Zeichnen fängt und nie gedruckt wird; temporär beim Überfahren oder dauerhaft in einer View.
_Avoid_: Construction Line

**User Origin (Benutzerursprung)**:
Vorübergehender Nullpunkt eines Nutzers für Koordinaten und Eingaben.
_Avoid_: Project Origin

**Magic Wand (Zauberstab)**:
Erzeugt mit dem aktiven Werkzeug ein Element aus einer vorhandenen Kontur.

**Construction Method (Konstruktionsmethode)**:
Art, wie ein Werkzeug aus Klicks ein Element baut, gewählt im Feld *Methode* der Infobox; bei der Wand z. B. *Einzeln*, *Polywand*, *Rechteck* oder *Bogen: drei Punkte*.
_Avoid_: Modus, Zeichenart

**Segment Kind (Segmentart)**:
Art des nächsten Stücks einer Polywand, gewählt in der Palette *Segment* ab dem ersten Punkt: *Gerade* oder ein Bogen (*tangential*, *drei Punkte*, *Mitte und Radius*). Jede neue Polywand beginnt mit *Gerade*.
_Avoid_: Konstruktionsmethode, Segmenttyp

**Eyedropper (Pipette)**:
Alt+Klick auf ein Bauteil übernimmt seine Einstellungen in die Werkzeug-Voreinstellung seiner Art, wie in ArchiCAD. Kein Undo Step.
_Avoid_: Einstellungen kopieren

**Syringe (Spritze)**:
Strg+Alt+Klick auf ein Bauteil überträgt die Werkzeug-Voreinstellung seiner Art auf es, ohne Lage und Geometrie; ein Undo Step. Wirkt erst, wenn Einstellungen aufgenommen oder gespeichert sind.
_Avoid_: Einstellungen einfügen

**Save**:
Auf die Platte schreiben, ohne Commit.
_Avoid_: Commit, Checkpoint

**Working Changes**:
Noch nicht committete Änderungen.
_Avoid_: Current Version

**Change Entry**:
Eine Änderung, benannt nach dem Bauteil, nicht nach der Datei.
_Avoid_: Changed File, Diff Item

**Undo Step (Undo-Schritt)**:
Eine angenommene Änderung über den Project Kernel, die Rückgängig als Ganzes zurücknimmt und Wiederholen erneut anwendet; lebt nur im Speicher, solange das Projekt offen ist.
_Avoid_: Checkpoint, Version

**Change Description (Befehls-Beschreibung)**:
Was der Project Kernel von einem Befehl weiß: Titel (Name des Undo Step), Fehlertext der Meldung, wenn er blockiert ist, Prüfung (neue IDs und geänderte Records) und ob die Sperren ihn in Ruhe lassen. Eine je Variante von `ProjectChange` (ADR 0011).
_Avoid_: Command Metadata, Change Info

**Change Summary**:
Vom Project Kernel berechneter Vergleich zweier Projektstände: die Liste der Change Entries (erstellt, geändert, gelöscht), jeweils mit Prüfergebnis und den Pfaden der Project Records vorher und nachher. Baustein der Working-Changes-Ansicht.

**Change Proposal**:
Vorgeschlagene Änderungen, bevor sie Working Changes werden.
_Avoid_: Preview, Draft Changes

**Model Commit**:
Git-Commit aus Modellsicht.
_Avoid_: Save Point, Version

**Model Branch**:
Git-Branch aus Modellsicht.
_Avoid_: Copy

**Remote**:
Das GitHub-Repository eines Projekts, mit dem es Model Commits austauscht; im Git-Ordner heißt es `origin`. Ein Projekt hat höchstens eines.
_Avoid_: Server, Cloud, Online-Repository

**Upstream**:
Der Gegenpart eines Model Branch im Remote, z. B. `origin/main`. Der Branch-Knopf zeigt, wie viele Model Commits der Branch voraus (↑) und zurück (↓) ist.
_Avoid_: Tracking Branch

**Remote Host**:
Austauschbarer Anbieter der Remotes hinter `trait RemoteHost`: GitHub oder der Fake der Tests.

**Fetch**:
Die neuen Model Commits aus dem Remote holen, ohne den eigenen Stand zu ändern.
_Avoid_: Aktualisieren (das lädt nur die Ansicht neu), Sync

**Push**:
Die Model Commits des aktuellen Model Branch ins Remote schicken, nie erzwungen; Working Changes bleiben zurück. Lehnt das Remote ab, weil dort neuere Commits liegen, kommt erst Pull.
_Avoid_: Upload, Hochladen, Force Push

**Pull**:
Fetch, dann den Upstream in den aktuellen Model Branch bringen: ohne eigene neue Model Commits wird vorgespult, bei Abweichung startet der Merge pro Bauteil mit dem Upstream als hereinkommendem Stand.
_Avoid_: Download, Sync

**View auf einem Branch**:
View, die einen Model Branch ohne Checkout zeigt. Ist er nicht der aktuelle, ist sie nur lesbar und zeigt den Stand seines letzten Commits. Welcher Branch zu welcher View offen ist, bleibt nutzerlokal und über einen Neustart erhalten.

**Aus Branch übernehmen**:
Ausgewählte Bauteile aus einer View auf einem anderen Branch in den aktuellen holen; eine Änderung des Project Kernel mit Undo Step, kein Merge.
_Avoid_: Merge, Cherry-Pick

**Merge Session**:
Ein laufender Merge des hereinkommenden in den Ziel-Branch mit den bisherigen Antworten des Nutzers, pro Bauteil (`MergeSession`).

**Compare Mode (Vergleichsansicht)**:
Darstellung, die den Vergleich zweier Projektstände farbig zeigt: Bestand, gelöscht, hinzugefügt und geändert.
_Avoid_: Review Mode (das ist der Approval Mode der KI), Diff View, Umbau-Darstellung

**Diff-Farbpalette**:
Die eine Farbpalette aus der Arbeitsumgebung (`compareColors`: unverändert, gelöscht, hinzugefügt, geändert), mit der Compare Mode und Merge färben.

**Comment Thread (Kommentar)**:
An ein Bauteil gehefteter Gesprächsfaden im Projekt, mit Antworten und erledigt-Status.
_Avoid_: Issue (das liegt auf GitHub), Notiz

**Note (Notiz)**:
Frei stehender Text mit Titel im Projekt, einer pro Datei unter `notes/` (Panel Notizblock); hängt an keinem Bauteil und ist nicht die Description eines Bauteils.
_Avoid_: Kommentar (das ist der Comment Thread), Description

**Validation Error (Fehler)**:
Prüfergebnis des Project Kernel, das eine Änderung ungültig macht und blockiert.

**Validation Warning (Warnung)**:
Prüfergebnis des Project Kernel, das nur das betroffene Element markiert; die Änderung bleibt gültig.

**subblockDetached**:
Code des Validation Error für eine Öffnung, deren Rohbaumaß keinen Punkt mit seiner Wand gemeinsam hat; Herausragen allein ist erlaubt ([ADR 0018](docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md)).

**Project Kernel**:
Die einzige Stelle, die Project Records liest, prüft und ändert.

**Cache Key (Cache-Key)**:
Schlüssel eines abgeleiteten Ergebnisses aus ID, Generator-Version und Hash der Project Records, von denen es abhängt; er ändert sich genau dann, wenn neu gerechnet werden muss.

**Mesh Key**:
Schlüssel der Geometrie eines Anzeige-Mesh (`meshKey`): Hash aus Cache Key des Bauteils, Schichtindex und Geometrie-Version der Geometry Engine, 128 Bit als Hex. Gleicher Mesh Key heißt gleiche Geometrie, in jeder Szene; Sperre, Drahtmodell, AI Access und die Kennzeichnung eines Vorschlags der KI ändern ihn nicht ([ADR 0004](docs/adr/0004-typisierte-wandparameter-vom-kernel.md#mesh-key-und-mesh-store)).
_Avoid_: Cache Key (gilt für das Bauteil, nicht für ein Mesh), Mesh-ID

**Plan Key**:
Schlüssel des Grundrisses eines Bauteils (`planKey`): Hash aus seiner ID, seinen Schnittflächen, Umrissen und Linien, den Schraffuren, Stiften und Linientypen, die sie nennen, und seiner Umbau-Farbe, 128 Bit als Hex. Gleicher Plan Key heißt gleicher Grundriss des Bauteils, in jeder Szene; ändert sich nur der Körper, z. B. weil eine Wand in einer Decke wandert, bleibt er ([ADR 0004](docs/adr/0004-typisierte-wandparameter-vom-kernel.md#plan-key-und-gemerkter-grundriss)).
_Avoid_: Cache Key (sagt, wann neu gerechnet wird, nicht, was gezeichnet wird), Mesh Key (gilt für 3D)

**Mesh-Store**:
Speicher der Geometrie der zuletzt gelieferten Szenen unter ihrem Mesh Key, einer für Projekt, Compare Mode, Branches, Merge und Vorschau der KI. Ein unbekannter Mesh Key ist kein Fehler, er wird als fehlend genannt. Die Oberfläche hat ihren eigenen: Er holt nur, was ihm fehlt, und gibt einen Zustand erst weiter, wenn alle seine Meshes da sind.
_Avoid_: Mesh-Cache (rechnet und behält die Meshes eines Zustands)

**AI Interaction Mode**:
Berechtigungsstufe der KI, vom Nutzer gewählt: Ask Mode, Approval Mode oder Full Access Mode.
_Avoid_: AI Permission, Assistant Mode

**Ask Mode**:
AI Interaction Mode, in dem die KI nur antwortet und nichts am Modell ändert. Die Fragen landen nicht im Provenance Log.
_Avoid_: Chat-Only Mode, Read-Only AI

**Approval Mode**:
AI Interaction Mode, in dem die KI ein AI Change Set hervorgehoben im Modell zeigt. Working Changes wird es erst, wenn der Nutzer es ganz oder pro Eintrag annimmt.
_Avoid_: Review Mode, Ask-for-Approval Mode

**Full Access Mode**:
AI Interaction Mode, in dem gültige Änderungen der KI direkt Working Changes werden, mit einer prüfbaren Zusammenfassung. Die Prüfung im Project Kernel und AI Access gelten weiter.
_Avoid_: Agent Mode, Autonomous Mode

**AI Change Set**:
Ein KI-Vorschlag, als Ganzes oder pro Eintrag annehmbar oder ablehnbar.
_Avoid_: AI Changelist, AI Result

**AI Conversation (Gespräch)**:
Ein Chat der KI mit dem Nutzer in einem Projekt, vom ersten Auftrag bis *Neuer Chat*. Jedes Gespräch bleibt als JSON (Quelle) mit einer daraus erzeugten lesbaren Markdown-Datei im Benutzerordner (`ai/chats/<Projekt-ID>/`) erhalten, nie im Projekt; ein leeres Gespräch legt keine Datei an. Im Chat-Tab zeigt *Verlauf* die früheren Gespräche des Projekts zum Lesen und Löschen.
_Avoid_: Chat-Verlauf, Session

**AI Memory (Gedächtnis)**:
Die AI Directives, die über ein Gespräch hinaus gelten: je Projekt `ai/memory/<Projekt-ID>.json`, für alle Projekte `ai/memory/global.json` im Benutzerordner, nie im Projekt und nie in Git. Es gehört nicht zum Modell, also erreicht es kein Undo Step.
_Avoid_: Memory Bank, KI-Notizen, Verlauf

**AI Directive (Vorgabe)**:
Ein Satz des Nutzers, den die KI in jedem Auftrag einhält, z. B. „Innenwände immer 12,5 cm“. Die KI schlägt ihn vor; gemerkt wird er erst, wenn der Nutzer im Chat *Merken* wählt, auch im Full Access Mode. Der aktuelle Auftrag geht einer Vorgabe vor.
_Avoid_: Regel, Einstellung, Notiz

**Agent Guide (Agent-Doku)**:
Die `AGENTS.md` mit den JSON-Schemas unter `schema/`: wie ein Projekt aufgebaut ist und was in seinen Dateien stehen darf. Sie entsteht aus derselben Quelle wie das Werkzeug `describe_type` (Doc-Kommentare, Parameter-Definitionen, dieses Glossar) und trägt eine Versionsnummer im Kopf. Die KI in Formwerk liest sie mit `read_project_file` aus dem Programm; in den Projektordner schreibt Formwerk sie nicht, und was eine frühere Version dort geschrieben hat, entfernt Formwerk beim Öffnen und nach einem Branch-Wechsel. Sie ist kein Project Record.
_Avoid_: README, Handbuch

**AI Example (KI-Beispiel)**:
Ein geprüftes Beispiel zu einem Befehl von `propose_change` unter `fixtures/ai-examples/<Befehl>/`, ein weiteres desselben Befehls unter `<Befehl>-<was>/`; jeder Befehl hat mindestens eines: Projekt vorher, Eingabe der KI, die geänderten und gelöschten Dateien vorher und die Dateien nachher. `describe_type` und der Agent Guide zeigen es an; ein Test spielt es über den Orchestrator nach (Golden Test).
_Avoid_: Beispielprojekt, Demo

**AI Tasks (Testaufträge)**:
Feste Aufträge an die KI unter `fixtures/ai-tasks/`: ein Projekt als Ausgangsstand und je Auftrag Text, AI Interaction Mode, Erwartung an das Projekt danach und eine Lösung für den geskripteten Fake-Anbieter. Tests ohne Netz prüfen, dass die Erwartungen stimmen; ein Lauf gegen Claude misst je Variante der Werkzeuge Erfolg, Werkzeugaufrufe, Tokens und AI Repair Attempts ([ADR 0012](docs/adr/0012-lesen-direkt-schreiben-ueber-befehle.md)).
_Avoid_: Benchmark, Evals

**AI Task Milestone (Meilenstein eines Testauftrags)**:
Der Meilenstein, in dem ein Testauftrag dazukam (`milestone` in `tasks.json`, z. B. `M3.8`). Ein Lauf spielt am Ende eines Meilensteins nur dessen neue Aufträge; ältere laufen nur auf ausdrücklichen Wunsch, per ID. Jeder Auftrag hat dazu eine Kategorie (`category`: `zeichnen`, `raum`, `masse`, `aufbau`, `bearbeiten`, `auswahl`, `frage`, `sperre`), die sagt, was er an der KI misst.
_Avoid_: Release, Sprint

**AI Test Run (Testlauf)**:
Ein Durchgang der Testaufträge gegen einen echten Anbieter, vom Koordinator als Test ausgeführt, nie aus der UI gestartet. Jeder Auftrag wird ein Gespräch mit `testRun` (Lauf, Auswahl, Auftrag, Variante, ✓/✗ je Prüfung, Werkzeugaufrufe, Tokens, Kosten) im Archiv des Testprojekts unter `ai/tests/project/` im Benutzerordner. Dessen *Verlauf* zeigt sie mit dem Filter *Testläufe*, gruppiert nach Lauf, und lässt sie lesen und löschen.
_Avoid_: Benchmark-Lauf, Eval

**Key Values (Kennwerte)**:
Die wenigen Werte eines Bauteils, die die KI in der Übersicht des Modells auf einen Blick sieht (`keyValues`), z. B. Länge, Höhe und Dicke oder Aufbau einer Wand, Breite und Höhe einer Öffnung; Längen in Metern, auf den Millimeter gerundet. Welche es sind, legt das Modul der Component Kind fest; alle Parameter eines Bauteils liest die KI mit `read_component`.
_Avoid_: Mengen, Eckdaten

**AI Patch**:
Schreibweg der KI für ein Feld ohne eigenen Befehl, z. B. den Namen eines Layers: ein JSON Patch (RFC 6902) auf genau eine bestehende Projektdatei (Werkzeug `propose_patch`, nur im Approval Mode und Full Access). Ein AI Patch ist ein Eintrag des AI Change Set wie ein Befehl, mit Prüfung, AI Repair Attempt, Undo Step und Eintrag im Provenance Log. Hat ein geändertes Feld einen Befehl, lehnt Formwerk den Patch ab und nennt den Befehl. Verknüpfungen, IDs, AI Access, die Sperre eines Layers, das Anlegen und das Löschen ändert kein Patch.
_Avoid_: Diff, Edit

**AI Repair Attempt**:
Genau ein automatischer Reparaturversuch nach einem Validation Error.
_Avoid_: Retry, Self-Correction

**AI Access**:
Sperre pro Element nur für die KI: free (darf ändern) oder locked (darf nicht ändern).

**AI Orchestrator**:
Teil des Application Orchestrators, der einen Auftrag an einen KI-Anbieter schickt, die Werkzeugaufrufe der KI ausführt und die Ergebnisse zurückgibt, bis die KI antwortet.
_Avoid_: Agent, AI Runner

**AI Command Registry (Befehls-Register der KI)**:
Liste aller Werkzeuge der KI, je Werkzeug ein Eintrag mit Name, Beschreibung, JSON-Schema, erlaubten AI Interaction Modes und Ausführung. Ein Auftrag bietet der KI die Einträge seines Modus an und führt nur diese aus. Ein weiteres Werkzeug lässt sich von außen anmelden, wie ein AI Provider: Es liest das Projekt nur, und eine Änderung schlägt es als Eintrag im AI Change Set vor.
_Avoid_: Tool Registry (das ist die Werkzeugleiste des Grundrisses), AI Tool Registry, Plugin

**AI Provider (KI-Anbieter)**:
Austauschbarer Zugang zu einem Sprachmodell hinter `trait AiProvider`, z. B. Claude, OpenAI oder der geskriptete Fake-Anbieter der Tests.
_Avoid_: Backend, LLM Client

**Konto (KI-Konto)**:
Zugang des Nutzers zu einem KI-Anbieter, vor allem sein API-Key. Der Key liegt im Schlüsselbund des Betriebssystems hinter `trait SecretStore`, nie im Projekt; die UI sieht nur, ob einer gesetzt ist, und seine letzten vier Zeichen (*Einstellungen › Konten*). Bei einem lokalen OpenAI-kompatiblen Server (Ollama, LM Studio; experimentell) gehören auch seine Adresse und der Modellname dazu, nutzerlokal gespeichert, und der Key ist optional.
_Avoid_: Account-Datei, Token

**Node**:
Geometrischer oder parametrischer Baustein eines Graphen. Nur für Geometrie und Parametrik.

**Main Node (Haupt-Node)**:
Ausgangs-Node jedes Elements, nur mit Geometrie und Parametrik: Lage (`placement`), `parameters`, geometrische Verweise (Host, Anschlüsse) und der aufgelöste Typ bzw. Aufbau. Layer, Umbau-Status und Beschreibung sind Felder des Elements, die die Parameterliste zusätzlich zeigt, keine Parameter des Main Node. Gilt für alle Werkzeuge ([ADR 0020](docs/adr/0020-grundsaetze-des-node-graphen.md)).
_Avoid_: Root Node, Grund-Node

**Parameter Schema (Parameter-Schema)**:
Die Felder eines Records als Daten im Kernel: je Feld Definition mit Grenzen, Pfad im Record, Standardwert und Wert eines neuen Records. Lesen, Schreiben nach Pfad und Prüfen laufen darüber, für CAD Attributes (eine Tabelle je Art) und Projekt-Einstellungen; die Prüfung nimmt die Grenzen aus der Definition.
_Avoid_: Formular, Property

**Basic Node (einfache Node)**:
Werkzeugunabhängiger Node für Formen, Zeichnungen und Strukturen (Extrude, Raster, Boolean …).

**Tool-Specific Node**:
Node, den es nur für ein Werkzeug gibt (Schichten, Verglasung …).

**Supplementary Node (Ergänzungs-Node)**:
Rolle, keine Node-Art: jeder Node, der nicht zum Main Node gehört.

**Node View**:
Node-Ansicht eines einzelnen Bauteils, die den Graphen hinter dem Werkzeug zeigt.

**Node Group (Node-Gruppe)**:
Zusammengefasste Nodes in der Node View, die sich zu einem großen Node zuklappen lassen; der Main Node ist standardmäßig eine. Kommt mit M11.1. Nicht die Group (Gruppe) von Bauteilen.
_Avoid_: Gruppe (allein)

**Node Template (Node-Vorlage)**:
Gespeicherter Ausschnitt eines Node-Graphen, der beim Anwenden kopiert, nicht verknüpft wird: Ergänzungs-Nodes für ein bestehendes Element. Eine ganze Freeform als Vorlage ist ein Eintrag der Library ([ADR 0020](docs/adr/0020-grundsaetze-des-node-graphen.md)).
_Avoid_: Instanz

**Node Workflow**:
Freier, sichtbarer Graph aus Basic Nodes zur Formfindung, der zu einer Freeform gehört.
_Avoid_: 3D Geometry Workflow, Workflow Output Link, Diverged Workflow Output, Broken Object, Detached Output, Geometry Script, Script, AI Command

**Property (Eigenschaft)**:
Selbst definierter Wert an Bauteilen und Baustoffen, fest oder aus einer Formel.
_Avoid_: Parameter (für Werkzeug-Einstellungen reserviert), Attribute

**Classification (Klassifizierung)**:
Zuordnung eines Bauteils zu einem Eintrag eines Systems wie IFC oder eBKP-H.

**Element Number (Nummer)**:
Sichtbare, änderbare Nummer eines Bauteils nach einem Muster, z. B. EG.01. Nicht die ID.
_Avoid_: ID

**Routine**:
Wiederholbare Abfolge von Schritten für Organisation, Dokumentation und Berechnungen, ohne Nodes.
_Avoid_: Technical Workflow, Automation Script, Production Macro

**Provenance Reference**:
Verweis auf den Ursprung einer Änderung.
_Avoid_: Dependency, Parent Link

**Provenance Log**:
Protokoll der ändernden Aktionen der KI und der Merges im Projekt, eine Datei je Eintrag unter `provenance/<quelle>/`: `provenance/ai/` je Auftrag in Approval oder Full Access, `provenance/merge/` je Merge und je Übernahme aus einem Branch. Änderungen des Nutzers werden nicht protokolliert; von einem älteren Protokoll in einer einzigen Datei zählt der Kernel nur die Zeilen.
_Avoid_: Audit Log, History File

**Paritäts-Seam**:
Seam zwischen den Tests am Application Orchestrator (Seam B) und dem Mock der UI-Tests (Seam C): Tests an Seam B halten Aufrufe von `BackendClient` und die Antworten des Kerns als Golden Files fest, ein UI-Test spielt dieselben Aufrufe gegen den Mock und vergleicht. Weicht der Mock vom Kernel ab, wird sie rot; bewusste Abweichungen stehen mit Grund im Test. Siehe ADR 0001.
_Avoid_: Snapshot-Test, Mock-Test
