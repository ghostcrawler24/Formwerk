# Formwerk

Formwerk ist eine CAD/BIM-App für Architektur, in der ein Projekt ein Git-Ordner aus kleinen Textdateien ist und eine KI mitzeichnet. Die Fachbegriffe sind englisch und fest definiert; sie bleiben auch in deutschen Texten englisch, damit Menschen, KI und Code dieselben Wörter benutzen.

## Projekt und Speicherung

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
Ein Non-Addressable Detail (z. B. eine Wandschicht) zu einer eigenen Project Entity machen.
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

## 3D-Modell

**3D Object**:
Bauteil mit 3D-Darstellung.
_Avoid_: Body

**Component Kind (Bauteilart)**:
Art eines 3D Object, aus dem Feld `type` seines Project Record beim Laden gelesen. Der Kernel kennt heute `wall` (Wand), `slab` (Decke), `window` (Fenster), `door` (Tür), `freeform` (Freeform), `genericObject` (Object) und `stair` (Treppe). Sie kennt ihren Anzeigenamen („Wand“); eine Art ohne eigenen, heute das Object, sagt das und heißt in Meldungen „Bauteil“. Eine unbekannte Art behält ihren Text und wird von der Prüfung gemeldet. Was der Kernel sonst über eine Art weiß (z. B. Parameterliste, Prüfung, Mengen, Typen), steht in ihrem Component Module; die Registry findet es ([ADR 0010](docs/adr/0010-modul-pro-bauteilart.md)).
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
3D Object, das allein steht, z. B. eine Wand.
_Avoid_: Host Object

**Subblock**:
3D Object, das nur in seinem Host existiert, z. B. ein Fenster. Kann selbst Subblocks haben, ohne Tiefenbegrenzung. Darf aus seinem Host herausragen (kein Fehler, keine Warnung), muss ihn aber immer berühren ([ADR 0018](docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md)).
_Avoid_: Child Object

**Freeform (Freiform)**:
Element ohne Werkzeug, gezeichnet oder per Node Workflow aufgebaut: ein Main Node (3D: Position, Geschoss, Drehung und Standard-Baustoff; 2D: die View) und einfache Nodes. Feld `type` `freeform`, IDs `freeform-001` ([ADR 0020](docs/adr/0020-grundsaetze-des-node-graphen.md)). Bis ihr Main Node und ihre Nodes gebaut sind (M11), ist sie ein Quader mit `parameters.size`. Parametrische und mitgelieferte Elemente der Library sind Freeforms; ein importiertes Mesh ist ein Object. In 2D ist sie ein Annotation Object der View.
_Avoid_: Base, Grundkörper, genericObject (das ist das Object)

**Object (Objekt)**:
3D Object aus einer Datei, Feld `type` `genericObject`: ein importiertes Mesh (z. B. OBJ, glTF) als Asset unter `assets/`, platziert, gedreht und pro Achse skaliert, ohne Nodes für seine Form (`parameters.kind` `assetReference`; ein Grundkörper `primitive` ist ein Validation Error, das ist eine Freeform). Liegt wie die Freiform-Vorlagen in der Library. Kann keine Subblocks aufnehmen.
_Avoid_: Bibliotheksobjekt (für mitgelieferte parametrische Elemente, das sind Freeforms), Asset (das ist die Datei)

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
Beziehung, in der ein Block einem Subblock Platz und Kontext gibt. Wird der Host gelöscht, gehen alle abhängigen Elemente mit.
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

## CAD Attributes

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

## Ansichten und 2D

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

## Oberfläche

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

## Git und Änderungen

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
Speicher der Geometrie der zuletzt gelieferten Szenen, einer für Projekt, Compare Mode, Branches, Merge und Vorschau der KI: die Anzeige-Meshes unter ihrem Mesh Key, die Dreiecke der Grundrisse unter ihrem Plan-Geometrie-Schlüssel. Ein unbekannter Schlüssel ist kein Fehler, er wird als fehlend genannt. Die Oberfläche hat ihren eigenen: Er holt nur, was ihm fehlt, und gibt einen Zustand erst weiter, wenn alle seine Meshes und Dreiecke da sind.
_Avoid_: Mesh-Cache (rechnet und behält die Meshes eines Zustands)

**Plan Geometry Key (Plan-Geometrie-Schlüssel)**:
Schlüssel der Form eines Bauteils in einer 2D-Ansicht: Hash aus seiner ID, seinen Schnittflächen, Umrissen und Linien und der Ausrichtung seiner Schraffur. Stifte, Muster, Linientypen, Farben und Sichtbarkeit ändern ihn nicht. Unter ihm liegen die Dreiecke im Mesh-Store. Der Grundriss im Viewport hängt nur an ihm; der Plan Key sagt weiter, ob die ganze Zeichnung gleich ist ([ADR 0024](docs/adr/0024-2d-renderer-und-view-cache.md#schlüssel-und-caches)).
_Avoid_: Plan Key (enthält auch das Aussehen), Mesh Key (gilt für 3D)

**Pieces Key (Stücke-Schlüssel)**:
Schlüssel der Stücke eines Bauteils im Grundriss (`piecesKey`): Hash aus seinen Schnittflächen, Umrissen und Linien mit den Nummern und IDs, mit denen sie Stifte, Muster und Linientypen nennen, ohne deren Einträge. Ein anderes Stiftset ändert ihn nicht. Unter ihm nennt ein Display Change Stücke, die die Oberfläche schon hat.
_Avoid_: Plan Key (enthält auch die Einträge der Tabellen), Plan Geometry Key (enthält nur die Form)

**Display Change (Wechsel der Darstellung)**:
Antwort auf eine andere Einstellung einer View (Stiftset, Umbau-Filter, Optionen, Override-Regeln, Stil, Layer Combination) und auf den Umbau-Filter in 3D: nur was anders gezeichnet wird, also Tabellen, Farben und Sichtbarkeit, mit den Daten eines Bauteils nur, wo sie der Oberfläche fehlen. Sie setzt daraus den ganzen Zustand zusammen ([ADR 0024](docs/adr/0024-2d-renderer-und-view-cache.md#der-wechsel-der-darstellung-so-gebaut)).
_Avoid_: Change (ändert das Projekt), Delta

**Pending Scene (Nachlieferung)**:
Grundriss oder Körper, der im Zustand noch fehlt, weil die App ihn gerade nicht zeigt (`ProjectState.pending`). Ein solcher Grundriss steht mit seinen Bauteilen da, aber ohne Stücke, und ist darum nie mit einem leeren zu verwechseln. Er kommt Stück für Stück als Display Change nach; am Ende steht derselbe Zustand, als wäre alles auf einmal gerechnet ([ADR 0024](docs/adr/0024-2d-renderer-und-view-cache.md#das-gezeigte-geschoss-zuerst)).
_Avoid_: Pending Migration (wartet auf eine Antwort), leerer Grundriss

**Plan Role (Rolle)**:
Stufe, in der ein Teil einer 2D-Ansicht gezeichnet wird, von unten nach oben: Hintergrund, Vordergrund (Vollfläche oder Schraffur), Pick (Fläche, die ein Klick trifft), Linie. Je Rolle und Geschoss gibt es ab M29 einen Puffer ([ADR 0024](docs/adr/0024-2d-renderer-und-view-cache.md#puffer)).
_Avoid_: Layer (ist ein CAD Attribute), Ebene

**View-Cache**:
Gemerkte Ergebnisse von Schnitt und Ansicht, je Bauteil unter einem Schlüssel aus den Parametern der View, seinem Cache Key und denen der Bauteile, die es verdecken können. Wird nur berechnet, nie im Projekt gespeichert. Kommt mit M25 ([ADR 0024](docs/adr/0024-2d-renderer-und-view-cache.md#schlüssel-und-caches)).
_Avoid_: Mesh-Store (hält Meshes und Dreiecke des Grundrisses, keine Ergebnisse von Schnitt und Ansicht)

**Plan Drawing (Zeichnung einer View)**:
Was eine offene 2D-Ansicht zeichnet: ihre Puffer und Materialien. Sie gehört der View, bleibt liegen, solange deren Tab offen ist, auch hinter einem anderen, und wird mit ihm frei. Ausschnitt, Zoom und Auswahl gehören nicht dazu ([ADR 0024](docs/adr/0024-2d-renderer-und-view-cache.md)).
_Avoid_: Zeichnung (für das 2D-Element), View-Cache (Ergebnisse des Backends)

## KI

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

## Nodes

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

## BIM-Daten

**Property (Eigenschaft)**:
Selbst definierter Wert an Bauteilen und Baustoffen, fest oder aus einer Formel.
_Avoid_: Parameter (für Werkzeug-Einstellungen reserviert), Attribute

**Classification (Klassifizierung)**:
Zuordnung eines Bauteils zu einem Eintrag eines Systems wie IFC oder eBKP-H.

**Element Number (Nummer)**:
Sichtbare, änderbare Nummer eines Bauteils nach einem Muster, z. B. EG.01. Nicht die ID.
_Avoid_: ID

## Routinen und Herkunft

**Routine**:
Wiederholbare Abfolge von Schritten für Organisation, Dokumentation und Berechnungen, ohne Nodes.
_Avoid_: Technical Workflow, Automation Script, Production Macro

**Provenance Reference**:
Verweis auf den Ursprung einer Änderung.
_Avoid_: Dependency, Parent Link

**Provenance Log**:
Protokoll der ändernden Aktionen der KI und der Merges im Projekt, eine Datei je Eintrag unter `provenance/<quelle>/`: `provenance/ai/` je Auftrag in Approval oder Full Access, `provenance/merge/` je Merge und je Übernahme aus einem Branch. Änderungen des Nutzers werden nicht protokolliert; von einem älteren Protokoll in einer einzigen Datei zählt der Kernel nur die Zeilen.
_Avoid_: Audit Log, History File

## Tests

**Paritäts-Seam**:
Seam zwischen den Tests am Application Orchestrator (Seam B) und dem Mock der UI-Tests (Seam C): Tests an Seam B halten Aufrufe von `BackendClient` und die Antworten des Kerns als Golden Files fest, ein UI-Test spielt dieselben Aufrufe gegen den Mock und vergleicht. Weicht der Mock vom Kernel ab, wird sie rot; bewusste Abweichungen stehen mit Grund im Test. Siehe ADR 0001.
_Avoid_: Snapshot-Test, Mock-Test
