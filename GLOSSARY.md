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

**Promotion**:
Ein Non-Addressable Detail (z. B. eine Wandschicht) zu einer eigenen Project Entity machen.
_Avoid_: Extraction, Conversion

## 3D-Modell

**3D Object**:
Bauteil mit 3D-Darstellung.
_Avoid_: Body

**Block**:
3D Object, das allein steht, z. B. eine Wand.
_Avoid_: Host Object

**Subblock**:
3D Object, das nur in seinem Host existiert, z. B. ein Fenster. Kann selbst Subblocks haben, ohne Tiefenbegrenzung.
_Avoid_: Child Object

**Freeform (Freiform)**:
Element ohne Werkzeug: importiert, gezeichnet oder per Node Workflow aufgebaut. In 2D ist sie ein Annotation Object der View.
_Avoid_: Base, Grundkörper, genericObject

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
Wo Achse bzw. Höhe im Querschnitt liegt: Kante, Mitte, Schicht (Übergang zwischen zwei Schichten) oder frei (Wert innerhalb der Gesamtdicke).

## CAD Attributes

**CAD Attribute**:
Wiederverwendbare Einstellung: Layer, Building Material, Surface, Hatch Pattern, Aufbau, Stift, Profil, Einheit.
_Avoid_: Style

**Building Material (Baustoff)**:
CAD Attribute, das 2D und 3D verbindet: Schnittschraffur, Stifte der Schnittfläche, Surface, Verschneidungspriorität. Ist ein Parameter im Node, kein eigener Node.
_Avoid_: Material

**Surface (Oberfläche)**:
Aussehen in 3D: Farbe, Textur, Rauheit, Metall, Transparenz.

**Hatch Pattern (Schraffur-Muster)**:
Gespeichertes Muster für Schnittflächen und 2D-Schraffuren, selbst aus Nodes aufgebaut.

## Ansichten und 2D

**View**:
Das Original, in dem gezeichnet wird. 2D: Grundriss, Schnitt, Ansicht · 3D: Perspektive, Isometrie, Kamera.
_Avoid_: Generated Drawing, Viewport

**Saved View (Ausschnitt)**:
View mit festgehaltenem Ausschnitt, Maßstab und Darstellung (Layer-Kombination, Stiftset, View Overrides).

**Layout (Plan)**:
Blatt mit Title Block, auf dem Saved Views platziert sind. „Plan“ meint in der UI immer das Layout.
_Avoid_: Sheet

**Planset**:
Ordner, der Layouts nummeriert und ordnet.

**Title Block (Plankopf)**:
Feld auf dem Layout mit Projekt, Planinhalt, Maßstab, Datum, Index, aus einer Vorlage.

**Layout Revision (Planindex)**:
Ausgegebener Stand eines Layouts (A, B, C …), gekoppelt an einen Model Commit mit Git-Tag.

**Generated View Geometry**:
Aus 3D berechnete Planlinien und Füllungen, nicht direkt editierbar.
_Avoid_: Annotation, 2D Object

**Annotation Object**:
2D-Element einer View oder eines Layouts: Linie, Polylinie, Kreis, Schraffur, Bemaßung (Maß oder Kote), Text, 2D-Freeform.
_Avoid_: Draft Element, View Geometry

**View Override**:
Änderung der Darstellung in einer View (Stift, Farbe, Füllung, Linienart, Sichtbarkeit), nie des Bauteils selbst. Im MVP ändert er nie die Geometrie der View.
_Avoid_: Graphical View Override, Geometric View Override, Edited View Geometry, 2D Patch, Style Edit, Graphic Patch, Model Edit, 2D Geometry Edit

## Oberfläche

**Layout Contract (Layout-Vertrag)**:
Abmachung, über die sich jede Komponente der Oberfläche (Panel, Tab, Dialog, Topbar, Statusleiste) mit id, Titel und bevorzugtem Platz bei der UI Shell anmeldet, ohne ihren Platz je zu erfahren; die Anordnung bestimmt allein die Shell. Hat mit dem Layout (Plan) nichts zu tun.
_Avoid_: Layout (für die Anordnung der Oberfläche), Panel-Layout

**Hotspot**:
Stelle eines Bauteils, die ein Klick im Viewport treffen kann: bei der Wand der Körper (die Längskanten gehören dazu, eine, die nicht die Bezugslinie ist, bis 3 px außerhalb), ein Endpunkt der Achse (eine Ecke) oder die Bezugslinie zwischen den Enden (ein schmaler Streifen um die angezeigte Linie). Der Viewport meldet sie, was ein Klick dort startet, entscheidet die UI.
_Avoid_: Griff, Handle

**Pet Palette**:
Kleine Werkzeugauswahl am Zeiger wie in ArchiCAD, die die Aktionen anbietet, die am getroffenen Hotspot eines ausgewählten Bauteils möglich sind. **Später**, nicht in M2: Seit Nachtrag 2 (M2.1) startet ein Klick auf ein ausgewähltes Bauteil die Aktion seines Hotspots direkt (Körper: Verschieben, Endpunkt: Ecke verschieben, Bezugslinie: neuer Punkt, Wand teilen).
_Avoid_: Kontextmenü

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

**Validation Error (Fehler)**:
Prüfergebnis des Project Kernel, das eine Änderung ungültig macht und blockiert.

**Validation Warning (Warnung)**:
Prüfergebnis des Project Kernel, das nur das betroffene Element markiert; die Änderung bleibt gültig.

**Project Kernel**:
Die einzige Stelle, die Project Records liest, prüft und ändert.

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

**AI Repair Attempt**:
Genau ein automatischer Reparaturversuch nach einem Validation Error.
_Avoid_: Retry, Self-Correction

**AI Access**:
Sperre pro Element nur für die KI: free (darf ändern) oder locked (darf nicht ändern).

## Nodes

**Node**:
Geometrischer oder parametrischer Baustein eines Graphen. Nur für Geometrie und Parametrik.

**Main Node (Haupt-Node)**:
Ausgangs-Node jedes Elements mit seinen Grundeigenschaften; bei Werkzeug-Bauteilen die Werkzeug-Einstellungen.
_Avoid_: Root Node, Grund-Node

**Basic Node (einfache Node)**:
Werkzeugunabhängiger Node für Formen, Zeichnungen und Strukturen (Extrude, Raster, Boolean …).

**Tool-Specific Node**:
Node, den es nur für ein Werkzeug gibt (Schichten, Verglasung …).

**Supplementary Node (Ergänzungs-Node)**:
Rolle, keine Node-Art: jeder Node, der nicht zum Main Node gehört.

**Node View**:
Node-Ansicht eines einzelnen Bauteils, die den Graphen hinter dem Werkzeug zeigt.

**Node Group (Node-Gruppe)**:
Zusammengefasste Nodes, die sich zu einem großen Node zuklappen lassen.

**Node Template (Node-Vorlage)**:
Gespeicherter Ausschnitt eines Node-Graphen, der beim Anwenden kopiert, nicht verknüpft wird.
_Avoid_: Instanz

**Node Workflow**:
Freier, sichtbarer Graph aus Basic Nodes zur Formfindung, der zu einer Freeform gehört.
_Avoid_: 3D Geometry Workflow, Workflow Output Link, Diverged Workflow Output, Broken Object, Detached Output, Geometry Script, Script, AI Command

## Routinen und Herkunft

**Routine**:
Wiederholbare Abfolge von Schritten für Organisation, Dokumentation und Berechnungen, ohne Nodes.
_Avoid_: Technical Workflow, Automation Script, Production Macro

**Provenance Reference**:
Verweis auf den Ursprung einer Änderung.
_Avoid_: Dependency, Parent Link

**Provenance Log**:
Protokoll aller ändernden Aktionen.
_Avoid_: Audit Log, History File
