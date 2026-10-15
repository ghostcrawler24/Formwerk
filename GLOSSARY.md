# Formwerk

Formwerk ist eine CAD/BIM-App für Architektur, in der ein Projekt ein Git-Ordner aus kleinen Textdateien ist und eine KI mitzeichnet. Die Fachbegriffe sind englisch und fest definiert; sie bleiben auch in deutschen Texten englisch, damit Menschen, KI und Code dieselben Wörter benutzen.

## Projekt und Speicherung

**Project Entity**:
Alles mit stabiler Identität: Storey, Bauteil, View, Baustoff, Routine.

**Project Record**:
Die gespeicherte Textform einer Project Entity (Datei, Ordner oder Eintrag).

**Addressable / Non-Addressable**:
Hat eine eigene stabile ID – oder ist nur ein berechnetes Detail eines Besitzers.

**Promotion**:
Ein Non-Addressable Detail (z. B. eine Wandschicht) zu einer eigenen Project Entity machen.

## 3D-Modell

**3D Object**:
Bauteil mit 3D-Darstellung.

**Block**:
3D Object, das allein steht, z. B. eine Wand.

**Subblock**:
3D Object, das nur in seinem Host existiert, z. B. ein Fenster. Kann selbst Subblocks haben, ohne Tiefenbegrenzung.

**Freeform (Freiform)**:
Element ohne Werkzeug: importiert, gezeichnet oder per Node Workflow aufgebaut. In 2D ist sie ein Annotation Object der View.
_Avoid_: Base, Grundkörper, genericObject

**Object Component**:
Inneres Detail eines Bauteils ohne eigene ID: Wandschicht, Rahmen, Glas, Loch.

**Architectural Rule**:
Fachregel, welche Rollen und Beziehungen zwischen Bauteilen gültig sind.

**Storey**:
Geschoss.
_Avoid_: Floor, Level

**Base / Top Storey Reference**:
Bezug der Unter- bzw. Oberkante eines Bauteils auf einen Storey, mit Versatz.

**Hosting Relationship**:
Beziehung, in der ein Block einem Subblock Platz und Kontext gibt. Wird der Host gelöscht, gehen alle abhängigen Elemente mit.

**Dependency Relationship**:
„Hängt fachlich ab von“.

**Organizing Relationship**:
„Ist nur einsortiert unter“, ohne fachliche Abhängigkeit.

**Connection (Verknüpfung)**:
Gespeicherte Verbindung zweier Elemente über ihre Main Nodes, z. B. eine Wandecke.

**Reference Side (Bezugsseite)**:
Wo Achse bzw. Höhe im Querschnitt liegt: Kante, Mitte, Schicht (Übergang zwischen zwei Schichten) oder frei (Wert innerhalb der Gesamtdicke).

## CAD Attributes

**CAD Attribute**:
Wiederverwendbare Einstellung: Layer, Building Material, Surface, Hatch Pattern, Aufbau, Stift, Profil, Einheit.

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

**Annotation Object**:
2D-Element einer View oder eines Layouts: Linie, Polylinie, Kreis, Schraffur, Bemaßung (Maß oder Kote), Text, 2D-Freeform.

**View Override**:
Änderung der Darstellung in einer View, nie des Bauteils selbst.

## Git und Änderungen

**Save**:
Auf die Platte schreiben, ohne Commit.

**Working Changes**:
Noch nicht committete Änderungen.

**Change Entry**:
Eine Änderung, benannt nach dem Bauteil, nicht nach der Datei.

**Change Proposal**:
Vorgeschlagene Änderungen, bevor sie Working Changes werden.

**Model Commit**:
Git-Commit aus Modellsicht.

**Model Branch**:
Git-Branch aus Modellsicht.

**Validation Error (Fehler)**:
Prüfergebnis des Project Kernel, das eine Änderung ungültig macht und blockiert.

**Validation Warning (Warnung)**:
Prüfergebnis des Project Kernel, das nur das betroffene Element markiert; die Änderung bleibt gültig.

**Project Kernel**:
Die einzige Stelle, die Project Records liest, prüft und ändert.

## KI

**AI Interaction Mode**:
Berechtigungsstufe der KI: Ask (nur antworten), Approval (vorschlagen, Nutzer gibt frei), Full Access (direkt ändern).

**AI Change Set**:
Ein KI-Vorschlag, als Ganzes oder pro Eintrag annehmbar oder ablehnbar.

**AI Repair Attempt**:
Genau ein automatischer Reparaturversuch nach einem Validation Error.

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
_Avoid_: 3D Geometry Workflow, Workflow Output Link, Diverged Workflow Output

## Routinen und Herkunft

**Routine**:
Wiederholbare Abfolge von Schritten für Organisation, Dokumentation und Berechnungen, ohne Nodes.
_Avoid_: Technical Workflow

**Provenance Reference**:
Verweis auf den Ursprung einer Änderung.

**Provenance Log**:
Protokoll aller ändernden Aktionen.
