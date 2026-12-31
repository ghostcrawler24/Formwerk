# Views, Layouts und Plansets

**Stand:** Beschlossen am 13.10.2026 für das MVP. **Gebaut mit M24** sind die Grundriss-Views als Project Records, die Saved Views mit Ausschnitt, Maßstab, Kombinationen, eigenen Einstellungen und Stil im Navigator, die View Overrides und die Befehle der [KI](#ki) dazu; schon vorher gebaut waren 3D als Tab und Views [auf einem anderen Branch](../git-struktur/git-struktur-README.md#vergleich-und-kommentare). Schnitt, Ansicht, Layouts, Plansets, Planindex und Export sind nicht gebaut: Schnitt und Ansicht kommen mit **M25**, Layouts, Plansets und Planindex mit **M14** (nach M25; M14 setzt die Saved Views auf Layouts). Warum die Darstellung in der Saved View liegt: [ADR 0023](../../docs/adr/0023-darstellung-in-der-saved-view.md).

Pläne halten das Modell in einer **bestimmten Darstellung** fest und machen es als **präsentierbare Pläne mit Plankopf** exportierbar. Der Aufbau folgt ArchiCAD: Gezeichnet wird einmal in der View, gezeigt wird es in beliebig vielen gespeicherten Ausschnitten, und diese werden auf Blättern angeordnet.

## Begriffe

| Begriff | In der UI | Was | ArchiCAD |
| --- | --- | --- | --- |
| **View** | Grundriss, Schnitt, Ansicht, 3D | Das Original. Hier wird gezeichnet, hierhin gehören die [2D-Annotationen](../zeichenwerkzeuge/2d-annotationen.md). | Projektmappe |
| **Saved View** | Ausschnitt | View mit festgehaltenen Einstellungen: Ausschnitt, Maßstab, Darstellung | Ansichtsmappe |
| **Layout** | Plan | Blatt mit Plankopf und platzierten Saved Views | Layoutbuch |
| **Planset** | Planset | Ordner, der Layouts nummeriert und ordnet | Teilmappe |

„Plan“ meint in der UI immer das **Layout**, nie den Grundriss.

## Views

- **Typen:** Grundriss, Schnitt, Ansicht und 3D; seit 21.10.2026 dazu die **Liste** (siehe [BIM-Daten](../bim-daten/bim-daten-README.md#listen)). Innenansicht, Detail, Arbeitsblatt und 3D-Dokument kommen später.
- **Schnitt und Ansicht** (M25) entstehen über eine **Linie, die man im Grundriss zeichnet**. Daraus entsteht die View.
- **Grundriss:** Jedes Geschoss hat genau eine Grundriss-View; sie entsteht, heißt und verschwindet mit ihm ([#577](https://github.com/ghostcrawler24/Formwerk/issues/577)). 3D hat keine Datei.
- **Annotationen gehören zur View**, z. B. zum Grundriss EG, und erscheinen in allen Saved Views dieser View. Ein- und ausgeblendet werden sie **über Layer**. Eine Bemaßung, die im Grundriss 1:100 und im Möblierungsplan 1:50 vorkommt, zeichnet man also nur einmal.

## Saved Views

**Stand:** Gebaut mit M24: die Datei mit Prüfung und Merge ([#578](https://github.com/ghostcrawler24/Formwerk/issues/578)), Anlegen und Öffnen im Navigator ([#580](https://github.com/ghostcrawler24/Formwerk/issues/580), siehe [In der Oberfläche](#in-der-oberfläche)), das ausdrückliche Speichern ([#581](https://github.com/ghostcrawler24/Formwerk/issues/581), siehe [Ändern und speichern](#ändern-und-speichern)), Umbenennen, Duplizieren und Löschen ([#582](https://github.com/ghostcrawler24/Formwerk/issues/582)), Stiftset ([#583](https://github.com/ghostcrawler24/Formwerk/issues/583)), Ausschnitt ([#584](https://github.com/ghostcrawler24/Formwerk/issues/584)), Umbau-Filter, Modellansichtsoptionen, Override-Regeln und Stil ([#593](https://github.com/ghostcrawler24/Formwerk/issues/593)), eigene Einstellungen ([#594](https://github.com/ghostcrawler24/Formwerk/issues/594)), Layer-Kombination ([#599](https://github.com/ghostcrawler24/Formwerk/issues/599)) und die Befehle der KI ([#595](https://github.com/ghostcrawler24/Formwerk/issues/595)). M14 setzt sie auf Layouts.

- Eine Saved View hält **Ausschnitt, Maßstab und Darstellung** fest. Jede hat ihren **eigenen Maßstab**.
- **Branch** (beschlossen am 23.10.2026, präzisiert am 23.11.2026): Eine Saved View **auf einem Layout** hält ihren Model Branch fest und zeigt dessen neuesten Stand; optional ist sie auf einen Commit fixiert. So stehen zwei Varianten aus verschiedenen Branches nebeneinander auf einem Layout (M14). Nur das liegt im Projekt: Auf welchem Branch eine offene View steht, ist **nutzerlokal** und kein Teil des Projekts. Offene Views halten ihren Branch seit M8, seit M24 ([#585](https://github.com/ghostcrawler24/Formwerk/issues/585)) auch über einen Neustart hinweg (`view-branches.json` im nutzerlokalen Ordner, siehe [Vergleich und Kommentare](../git-struktur/git-struktur-README.md#vergleich-und-kommentare)).
- **Darstellung wie in ArchiCAD:** Die Saved View verweist auf **benannte Kombinationen** (Layer-Kombination, Stiftset, Umbau-Filter, Modellansichtsoptionen, Override-Regeln, siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)). Ändert man eine Kombination, ändern sich alle Saved Views, die sie nutzen. Alternativ hat eine Saved View **eigene** Einstellungen nur für sich ([#594](https://github.com/ghostcrawler24/Formwerk/issues/594), siehe [Eigene Einstellungen](#eigene-einstellungen)).
- **Ändern heißt speichern:** Man kann die Darstellung einer geöffneten Saved View jederzeit umstellen. Behalten wird die neue Kombination aber nur, wenn man sie **ausdrücklich speichert**. Ebenso der **Maßstab** (präzisiert am 22.10.2026, wie in Archicad): Die Saved View legt ihn als Standard fest; ein geänderter Maßstab gilt beim Arbeiten, beim nächsten Öffnen gilt wieder der Standard. Er ist ein Papiermaßstab, unabhängig vom Zoom, und Bezug für Stiftdicken und papiergebundene Muster (siehe [Darstellung im Grundriss](../ui/ui-README.md#m34-darstellung-im-grundriss)).

## Darstellung nach Archicad

**Stand:** Beschlossen am 21.10.2026 (F2–F8, [Archicad-Kernfunktionen](../archicad-funktionen.md)), teilweise gebaut: Umbau-Filter ([#326](https://github.com/ghostcrawler24/Formwerk/issues/326), [#587](https://github.com/ghostcrawler24/Formwerk/issues/587)), Modellansichtsoptionen ([#588](https://github.com/ghostcrawler24/Formwerk/issues/588)) und Override-Regeln ([#590](https://github.com/ghostcrawler24/Formwerk/issues/590)) je Saved View ([#593](https://github.com/ghostcrawler24/Formwerk/issues/593)), das Stiftset „Umbau“ ([#327](https://github.com/ghostcrawler24/Formwerk/issues/327)) und in 3D nur der Markierungsbereich ([#162](https://github.com/ghostcrawler24/Formwerk/issues/162)). Die Schnitthöhe liegt fest bei 1,1 m; das Übrige ist nicht gebaut.

Die Saved View wählt neben Layer-Kombination und Stiftset weitere **benannte Kombinationen**. Alle liegen als Einträge unter `cad/` und mergen pro Eintrag (siehe [Leitplanken](../archicad-funktionen.md#git)):

| Kombination | Was sie festlegt |
| --- | --- |
| **Modellansichtsoptionen** (F5) | Detailgrad der Darstellung. Gebaut ([#588](https://github.com/ghostcrawler24/Formwerk/issues/588), [#589](https://github.com/ghostcrawler24/Formwerk/issues/589)): Schraffuren an oder aus, Aufbauten voll oder „nur Kern“, Fenster, Türen und Treppen je detailliert oder vereinfacht (Treppen dann ohne Handlauf und Stufennummern), siehe [Modellansichtsoptionen](../zeichenwerkzeuge/cad-attribute.md#modellansichtsoptionen). Mit ihrer Bauteilart kommen Zonen mit oder ohne Füllung (M19). |
| **Override-Regeln** (F6) | Regeln nach Kriterien, z. B. „alle tragenden Wände: Schnittfläche schwarz“. Die Kriterien sind dieselben wie bei *Suchen & Auswählen* ([UI](../ui/ui-README.md#auswahl-nach-archicad)). Sie ändern **nur die Darstellung**, nie das Bauteil (wie der [View Override](../zeichenwerkzeuge/2d-annotationen.md#view-overrides)). Gebaut mit [#590](https://github.com/ghostcrawler24/Formwerk/issues/590), je Saved View mit [#593](https://github.com/ghostcrawler24/Formwerk/issues/593), siehe [Override-Regeln](../zeichenwerkzeuge/cad-attribute.md#override-regeln). |
| **Umbau-Filter** (F2) | Welche Bauteile mit Umbau-Status Bestand, Abbruch, Neu sichtbar sind und mit welchem Stift, welcher Farbe und welchem Linientyp, **zusätzlich zum Stiftset**. Gebaut ([#326](https://github.com/ghostcrawler24/Formwerk/issues/326), [#587](https://github.com/ghostcrawler24/Formwerk/issues/587), je View [#593](https://github.com/ghostcrawler24/Formwerk/issues/593)); mitgeliefert sind „Alle“ (gilt ohne Wahl und lässt die Farben dem Stiftset), „Neu und Bestand“, „Abbruch und Bestand“ und „Alle · SIA-Farben“ in SIA-Farben (Bestand schwarz, Abbruch gelb, Neu rot), alle drei auch als Graustufen und Entwurf, siehe [Umbau-Filter](../zeichenwerkzeuge/cad-attribute.md#umbau-filter). Das Stiftset „Umbau“ ([#327](https://github.com/ghostcrawler24/Formwerk/issues/327)) färbt ohne Filter nach demselben Status. Der Umbau-Status ist keine Ebene (siehe [Gemeinsam für alle 3D-Bauteile](../zeichenwerkzeuge/zeichenwerkzeuge-README.md#gemeinsam-für-alle-3d-bauteile)). |

**Reihenfolge der Darstellung:** Stiftset, Umbau-Filter, Override-Regeln (die spätere vor der früheren), [View Override](../zeichenwerkzeuge/2d-annotationen.md#view-overrides). Jede Stufe gilt Feld für Feld vor den Stufen davor. Was auf einem ausgeblendeten Layer liegt, zeigt keine Stufe. Die Stelle im Code ist `scene/appearance.rs`, für das Ausblenden `scene/visibility.rs`.

- **Darstellen auf Geschossen und Schnittebene** (F3): Jedes Bauteil legt fest, auf welchen Geschossen es erscheint (siehe [Gemeinsam für alle 3D-Bauteile](../zeichenwerkzeuge/zeichenwerkzeuge-README.md#gemeinsam-für-alle-3d-bauteile)). Die **Schnitthöhe des Grundrisses** gilt pro Projekt, pro Geschoss überschreibbar; Teile über der Schnittebene erscheinen gestrichelt.
- **Trace & Reference** (F4): Hinter die aktuelle View lässt sich eine andere View blass legen, verschieben und drehen, z. B. das Geschoss darunter oder ein Schnitt. Nur lokal, nicht im Projekt. Idee für später: einen anderen Git-Stand als Referenz zeigen.
- **3D-Darstellung** (F7): 3D-Schnittebenen (frei setzbar), **Weißmodell** und **verdeckte Linien** als weitere Darstellungsarten, **Schatten mit Sonnenstand** (Ort aus der Projektinfo, Datum, Uhrzeit) und **nur Auswahl/Markierungsbereich** zeigen (siehe [Darstellungsarten der 3D-View](../software-architektur/rendering-export.md#darstellungsarten-der-3d-view)). Die Einstellungen gehören zur 3D-View bzw. ihrer Saved View.
- **Schnitt- und Ansichtsmarker** (F8, M25): Die Linie im Grundriss, aus der ein Schnitt oder eine Ansicht entsteht, ist ein **Marker** mit Verweis auf die View. Ein Doppelklick öffnet sie; Nummer und Blatt kommen automatisch aus dem Layout, auf dem sie platziert ist.
- **Später** (F1): Innenansicht, Detail, Arbeitsblatt, 3D-Dokument.

## Layouts

**Stand:** Beschlossen, kommen mit M14, ebenso Plansets, Planindex, Masterlayout, Autotext und Änderungswolke.

- **Format:** A4 bis A0, Hoch- und Querformat, oder frei.
- Auf einem Layout platziert man **eine oder mehrere Saved Views**, jede mit ihrem Maßstab.
- **2D-Werkzeuge auf dem Layout:** Text, Linien, Logo, Legende usw. zeichnet man direkt auf das Blatt. Diese Elemente gehören zum **Layout**, nicht zu einer View.

### Plankopf

- **Eigene Vorlagen:** Man kann Plankopf-Vorlagen anlegen und wiederverwenden.
- **Kompakt:** wie in ArchiCAD, aber nur das Nötigste.
- **Automatisch gefüllt** aus Projekt, Layout und Planindex, z. B. Projekt, Planinhalt, Plannummer, Maßstab, Datum, Index.
- Pro Layout lässt er sich **mit normalem Text anpassen**.

### Seit 21.10.2026

**Stand:** Beschlossen am 21.10.2026 (H1–H4, EB7), nicht gebaut

- **Masterlayout** (H1, ersetzt die kopierte Plankopf-Vorlage): Rahmen, Logo und Plankopf liegen auf einem Masterlayout pro Format; jedes Layout wählt eines. Ändert man das Masterlayout, ändern sich **alle** Layouts, die es nutzen. Der Plankopf füllt sich über [Autotext](../zeichenwerkzeuge/2d-annotationen.md#werkzeuge).
- **Zeichnungstitel** (H2): Unter jeder platzierten Saved View steht automatisch ein Titel mit Name, Nummer und Maßstab, nach wählbarer Vorlage; er ändert sich mit der Saved View.
- **Änderungswolke** (H4): eine Annotation in View oder Layout, die eine Änderung markiert, mit Verweis auf den Index. Die **Änderungsliste im Plankopf** (Index, Datum, Text) kommt aus den Index-Commits des Layouts (siehe [Planindex](#planindex)) und wird nicht gespeichert.
- **Layer im Layout** (EB7): Layouts haben eigene Layer-Einstellungen, unabhängig vom Modell.

## Plansets

Ein Planset ist ein **Ordner von Layouts**, der sie **nummeriert und ordnet**, z. B. „Baueingabe“ oder „Werkplanung“. Die Plannummer eines Layouts ergibt sich aus seinem Planset.

**Ausgabe über das Planset** (beschlossen am 21.10.2026, H3, statt des Publishers von Archicad): Das Planset trägt die Ausgabe-Einstellungen (Format, Zielordner, Namensschema der Dateien, einzeln oder zusammengefasst). Ein Klick exportiert alle seine Layouts; der Export läuft über `trait Exporter` wie jeder andere.

## Planindex

Ein Planindex (A, B, C …) gilt **pro Layout** und ist an einen **Git-Commit** gekoppelt. So lässt sich jeder ausgegebene Planstand exakt wiederherstellen.

- **Neuer Index:** Auf einem Layout wählt man „Neuer Index“ und schreibt einen kurzen Änderungstext. Formwerk erstellt daraus einen **Commit mit Git-Tag**, z. B. `layout-03/C`.
- Der **Plankopf** übernimmt Index und Datum automatisch.
- **Nur Index-Commits:** In der Git-Historie lässt sich die Ansicht auf die Index-Commits beschränken, um ausgegebene Planstände gezielt anzusehen und zu prüfen (siehe [Git-Struktur](../git-struktur/git-struktur-README.md#umfang-im-mvp)).

## Export

| Was | Formate |
| --- | --- |
| Einzelnes Layout | PDF, DWG, DXF |
| Planset | PDF: **einzelne PDFs pro Layout** oder **ein zusammengefasstes PDF** |

Der Export ist wie alle Exporte eine eigene Funktion des Bausteins Import/Export (siehe [Rendering und Export](../software-architektur/rendering-export.md#drei-ebenen-für-den-export)).

## In der Oberfläche

Views, Saved Views, Layouts und Plansets stehen im **Navigator** im linken Panel. Darunter bearbeitet man, wie in ArchiCAD, die Einstellungen des gewählten Eintrags und legt neue Layouts an. Geöffnet wird alles als **Tab in der Mitte** (siehe [UI](../ui/ui-README.md#grundanordnung)).

**Gebaut mit [#580](https://github.com/ghostcrawler24/Formwerk/issues/580)** (`app/src/workspace/NavigatorPanel.tsx`): der Navigator mit den Abschnitten *Views* (Grundriss je Geschoss, das höchste oben, und 3D) und *Saved Views* (Name und gespeicherter Maßstab). Ein Klick wählt einen Eintrag, ein Doppelklick oder Enter öffnet seinen Tab; der gezeigte ist markiert. Kommt ein Tab nach vorn, ist sein Eintrag gewählt, so dass die Einstellungen darunter zum gezeigten Grundriss gehören. **„Saved View anlegen…“** fragt Name und Maßstab ab und hält den gezeigten Grundriss des aktuellen Branch mit seinem Ausschnitt so fest, wie er gerade gezeichnet ist, ein Undo Step „Saved View anlegen“; vorgeschlagen sind sein Maßstab und „<Geschoss> 1:n“. Die neue Saved View ist gewählt, nicht geöffnet. Jede Saved View hat ihren **eigenen Tab** neben dem Grundriss, auch zwei derselben View, und lässt sich darin zeichnen wie der Grundriss. Beim Öffnen gilt ihr Maßstab; ein im Tab gewählter gilt, bis der Tab geschlossen oder die Saved View gespeichert wird. Gibt es die Saved View nicht mehr (Rückgängig, anderer Branch, gelöschtes Geschoss), schließt ihr Tab. Nach dem Neustart stehen alle im Navigator, geöffnet ist keine.

**Einstellungen der Saved View, gebaut mit [#583](https://github.com/ghostcrawler24/Formwerk/issues/583)** (`SavedViewFields.tsx`): Ist im Navigator eine Saved View gewählt, stehen darunter ihre *Einstellungen* **Maßstab**, **Stiftset**, **Layer-Kombination** ([#599](https://github.com/ghostcrawler24/Formwerk/issues/599)), **Umbau-Filter**, **Modellansichtsoptionen**, **Stil** und **Override-Regeln** mit ihrer Reihenfolge ([#593](https://github.com/ghostcrawler24/Formwerk/issues/593)), wie sie gerade gezeigt wird, mit *Speichern* und *Zurücksetzen*; sie muss dafür nicht offen sein. Dieselben Werte lassen sich im Tab umstellen (alles außer Maßstab und Layer-Kombination unter „Darstellung“ am Grundriss, der Maßstab in der Statusleiste).

**Ausschnitt, gebaut mit [#584](https://github.com/ghostcrawler24/Formwerk/issues/584):** Mittelpunkt und Breite in Metern. Beim Öffnen zeigt der Grundriss genau diesen Bereich: Seine Breite füllt das Fenster, gleich wie groß es ist, die Höhe ergibt sich; ändert sich die Größe des Fensters, bleibt der Ausschnitt stehen, bis man zoomt oder verschiebt. **Zoomen und Verschieben sind frei**, sie machen nichts ungespeichert und fragen das Backend nicht. Der Knopf *Ausschnitt zeigen* neben *Alles zeigen* geht zurück. Unter *Einstellungen* steht seine Breite oder „Ganzer Grundriss“; **„Ausschnitt übernehmen“** setzt den gezeigten Bereich (nur, wenn der Tab der Saved View vorn ist), **„Ganzen Grundriss zeigen“** hebt ihn auf. Beides ist eine Umstellung wie jede andere und bleibt erst nach *Speichern*. Jeder neue Ausschnitt (übernommen, zurückgesetzt, Rückgängig, Merge) ist sofort zu sehen. Liegt ein anderer Tab vorn, z. B. 3D, hält „Saved View anlegen…“ den Ausschnitt der zuletzt gezeigten Saved View fest.

**Eine Szene je offener Saved View** ([#583](https://github.com/ghostcrawler24/Formwerk/issues/583)): Zwei offene Saved Views desselben Geschosses sehen verschieden aus. Der Orchestrator kennt die offenen (`open_saved_view`, `close_saved_view`) und gibt in `ProjectState.viewScenes` je eine Szene, gezeichnet mit ihrem Stand; diese Liste ist zugleich die der offenen Tabs. Die Körper teilen sich alle Szenen, jeder wird nach einer Änderung einmal gebaut. Eine geschlossene Saved View hat keine Szene. Ändert man ein Stiftset, zeigt es jede Saved View, die darauf verweist. Fehlt es im Projekt, gilt das erste, mit einer Warnung in der Prüfung.

**Layer-Kombination der Saved View, gebaut mit [#599](https://github.com/ghostcrawler24/Formwerk/issues/599)**: Der Grundriss der Saved View zeigt das Modell, als wäre die Kombination angewendet: Sichtbarkeit, Drahtmodell und Verschneidungsgruppe je Layer, also auch andere Ecken.

- **Nur in dieser View:** In die Layer schreibt sie nichts; der Grundriss des Geschosses, 3D und „Anwenden“ im Panel *Ebenen* bleiben, wie sie sind. „keine (Layer wie im Projekt)“ ist der Standard; er gilt auch, wenn die Kombination im Projekt fehlt (Warnung in der Prüfung). Ein Layer, den die Kombination nicht nennt, bleibt wie im Projekt.
- **Gesperrt** ist ein Layer nur nach seinem Stand im Projekt, was immer die Kombination sagt: Der Kernel setzt die Sperre für Nutzer und KI durch.
- **Was sie ausblendet**, ist in dieser View weder zu sehen noch auszuwählen: nicht per Klick, mit *Suchen & Auswählen* oder „Gleiche auswählen“ (`select_by_criteria` bekommt dafür die ID der Saved View), nicht im Vergleich (`compare_scene`) und nicht in einem überlagerten Branch (`branch_scene`). Die Liste der Änderungen im Vergleich bleibt vollständig. Umgekehrt zeigt sie auch einen Layer, der im Projekt ausgeblendet ist. „Durchscheinen“ folgt ihr ebenso (siehe unten).
- **Umsetzung:** `ProjectSnapshot::with_layer_states` im Kernel gibt den Zustand mit den Layern der Kombination, nur im Speicher. Der `MeshCache` leitet ihn je Kombination einmal ab und behält seine Körper neben denen des Projekts: Ein Bauteil, das die Kombination nicht ändert, ist derselbe Körper, und das Wechseln zwischen Views baut keinen neu.

**Umbau-Filter, Optionen, Regeln und Stil je View, gebaut mit [#593](https://github.com/ghostcrawler24/Formwerk/issues/593)**: Jede View hat ihre eigenen, auch der Grundriss eines Geschosses. Zwei offene Saved Views mit verschiedenen Filtern zeigen gleichzeitig Verschiedenes, und eine geänderte Kombination ändert alle, die sie nutzen.

- **Stil:** `hiddenLine` („Flächen und Schraffuren“) ist der Standard, `wireframe` („Nur Linien“) zeichnet keine Schnittflächen, Schraffuren und Füllungen; Linien, Umrisse und was ein Klick trifft, bleiben.
- **Wo sie gelten:** Auswahl, Compare Mode, ein überlagerter Branch, „Durchscheinen“ und die Vorschau der KI (`AiPreview.viewScenes`) folgen der View, in der man sie sieht. Die Pläne im Merge zeigen immer alles.
- **„Durchscheinen“** gehört zur View, in der man es sieht: Das Geschoss darunter erscheint, wie diese View ihr eigenes zeigt, mit ihrem Stiftset, ihrer Layer-Kombination, ihrem Umbau-Filter, ihren Regeln und ihrem Stil. Die View Overrides und die Wahl für die Sitzung im Grundriss darunter gelten nur dort. Eine eigene Szene dafür (`ProjectState.scenesBelow` je Grundriss, `ViewScene.sceneBelow` je Saved View) gibt es nur, wo sie vom Grundriss darunter abweicht.
- **3D** hat einen eigenen Umbau-Filter für die Sitzung (`choose_renovation_filter`, Liste im Kopf der 3D-View); Optionen, Regeln und Stil gelten dort nicht.
- **Hinweis zur neuen Wand:** „Die neue Wand liegt auf dem ausgeblendeten Layer …“ richtet sich nach der Saved View, in der gezeichnet wird (`create_wall` und `create_walls` bekommen ihre ID).
- **Ohne View:** Wartet in einem Projekt von vor den Views noch die Frage der Umstellung ([#579](https://github.com/ghostcrawler24/Formwerk/issues/579)), steht das Geschoss für seine View; seine Wahl nennt bis dahin `ProjectState.storeys` und geht dann auf die View über.

### Eigene Einstellungen

**Gebaut mit [#594](https://github.com/ghostcrawler24/Formwerk/issues/594)** (`SavedViewFields.tsx`, `OwnSettingsDialog.tsx`, `SaveAsCombinationDialog.tsx`). Statt auf eine Kombination zu verweisen, trägt eine Saved View auf Wunsch eigene Werte nur für sich, je für *Stiftset*, *Layer-Kombination*, *Umbau-Filter*, *Optionen* und *Override-Regeln*:

- **Eigene Einstellungen** (Knopf neben der Auswahl im Navigator) beginnt mit den Werten, mit denen sie gerade gezeigt wird: denen der gewählten Kombination, auch einer ungespeicherten, sonst denen des Standards; bei der Layer-Kombination „keine“ mit den Layern des Projekts, bei den Override-Regeln mit den eingeschalteten in ihrer Reihenfolge. Das ist ein Undo Step „Eigene Einstellungen“; anderes Ungespeichertes bleibt ungespeichert. Danach folgt sie der Kombination nicht mehr, und die Auswahl zeigt „Eigene Einstellungen“, auch am Grundriss.
- **Bearbeiten…** öffnet dieselben Felder wie der Editor unter *Attribute*, ohne Name; die Override-Regeln stehen als Liste mit *Neu*, *Duplizieren*, *Löschen* und Reihenfolge. OK stellt sie um wie jede andere Einstellung: gezeigt, aber ungespeichert bis *Speichern*. Keine andere View und kein Eintrag des Projekts ändert sich.
- **Als Kombination speichern…** fragt nach dem Namen (bei Regeln je einem), macht daraus einen Eintrag des Projekts, auch aus ungespeicherten Werten, und verweist darauf: ein Undo Step „Als Kombination speichern“.
- **Zurück zu einer Kombination:** einen Eintrag wählen, bei den Regeln *Regeln des Projekts*; ungespeichert wie jede Umstellung.
- **Duplizieren**, „Saved View anlegen…“ aus ihrem Tab und der **Merge** nehmen eigene Werte mit. Hat im Merge eine Seite eigene Werte und die andere einen anderen Verweis, ist das **ein** Widerspruch; beides zugleich entsteht nie.
- Der **Grundriss eines Geschosses** hat keine eigenen Einstellungen, nur seine Wahl für die Sitzung.

### Umbenennen, duplizieren und löschen

**Gebaut mit [#582](https://github.com/ghostcrawler24/Formwerk/issues/582)** (`app/src/workspace/NavigatorMenu.ts`, `RenameSavedViewDialog.tsx`). Das Kontextmenü eines Eintrags im Navigator wählt ihn und bietet *Öffnen*, bei einer Saved View dazu drei Befehle, je ein Undo Step mit dem Namen des Befehls. Sie gelten auf dem **aktuellen Branch**; ein anderer Branch bekommt sie erst mit dem Merge.

- **Umbenennen…** fragt den neuen Namen ab. Ein offener Tab trägt ihn sofort; was in ihm ungespeichert ist, bleibt.
- **Duplizieren** legt eine neue Saved View mit allen Feldern an, **wie sie gespeichert ist**, also ohne das Ungespeicherte. Sie bekommt eine eigene ID und einen eigenen Namen („Umbau Kopie“, dann „Umbau Kopie 2“) und ist danach gewählt, nicht geöffnet. View Overrides gehören zur View und gelten darum auch in der Kopie.
- **Löschen** entfernt nur die Saved View, ohne Rückfrage; ihre View und deren View Overrides bleiben. Ein offener Tab schließt, Ungespeichertes ist weg. Rückgängig bringt sie zurück, wie sie gespeichert war; geöffnet wird sie dabei nicht. Ihre Nummer wird nicht neu vergeben.
- **Grundriss und 3D** lassen sich nicht löschen: *Löschen* ist ausgegraut, der Tooltip nennt den Grund. Ein Grundriss geht nur mit seinem Geschoss.
- **Fehlt die View** einer Saved View im Projekt, sind *Öffnen* und *Duplizieren* ausgegraut; umbenennen und löschen lässt sie sich.

### View Overrides setzen und finden

**Gebaut mit [#592](https://github.com/ghostcrawler24/Formwerk/issues/592)** (`app/src/workspace/ViewAppearanceDialog.tsx`, `NavigatorViewOverrides.tsx`). Was ein [View Override](../zeichenwerkzeuge/2d-annotationen.md#view-overrides) zeichnet, steht dort.

- **Setzen:** *Darstellung in dieser View…* im Kontextmenü eines ausgewählten Bauteils im Grundriss (auch im Tab einer Saved View) öffnet den Dialog mit *Sichtbarkeit*, *Stift*, *Farbe*, *Füllung* und *Linientyp* für die **ganze Auswahl**. Ein leeres Feld sagt nichts; sind sich mehrere Bauteile nicht einig, steht dort „verschieden“. OK setzt nur die berührten Felder, für alle Bauteile in einem Undo Step; ein geleertes Feld fällt bei allen weg.
- **Zurücksetzen** im Dialog entfernt die View Overrides der Auswahl in dieser View, ebenfalls ein Undo Step.
- **Finden:** Der Abschnitt *View Overrides* im Navigator nennt die der zuletzt gewählten View, ob durch Klick auf einen Eintrag oder durch ihren Tab, je Bauteil mit dem, was gesetzt ist. So findet man auch ein **ausgeblendetes** Bauteil wieder: Ein Klick öffnet seinen Dialog, der Knopf dahinter setzt es zurück, *Alle zurücksetzen* alle der View in einem Undo Step. 3D hat keine.
- **Ohne Wirkung:** Ein View Override, dessen Bauteil fehlt, auf einem anderen Geschoss steht oder nicht genannt ist, steht durchgestrichen mit dem Grund in der Liste und lässt sich nur zurücksetzen.
- **Die KI** setzt und entfernt View Overrides auf Zuruf ([#596](https://github.com/ghostcrawler24/Formwerk/issues/596)), z. B. „Zeichne #wall-001 im Grundriss rot“, außer bei Bauteilen, die für sie gesperrt sind. Eine Geometrie nur für eine View lehnt sie mit Grund ab.
- **Nur lesbar:** In einer View auf einem anderen Branch ist der Eintrag im Kontextmenü ausgegraut und nennt den Branch im Tooltip, ebenso der Abschnitt im Navigator.

### KI

**Gebaut mit [#595](https://github.com/ghostcrawler24/Formwerk/issues/595) und [#596](https://github.com/ghostcrawler24/Formwerk/issues/596).** Die KI hat fünf Befehle, alle über `propose_change`: im Approval Mode ein Vorschlag, je ein Undo Step, und die Datei ist dieselbe wie von Hand.

| Befehl | Eingabe | Was er tut |
| --- | --- | --- |
| `createSavedView` | `viewId`, `name`, `scale`, `settings` | legt eine Saved View an; ohne `settings` mit den Standards |
| `changeSavedView` | `savedViewId`, `settings` | ändert ihre Einstellungen und speichert sie gleich |
| `createFloorPlanView` | `storeyId` | gibt einem Geschoss ohne View seine Grundriss-View |
| `setViewOverride` | `viewId`, `entityIds`, `settings` | setzt Felder des View Override, `null` nimmt eines weg |
| `resetViewOverrides` | `viewId`, `entityIds` | entfernt die View Overrides der Bauteile |

- **`settings` einer Saved View** sind Einträge mit `setting`: `scale` und `region` (`value`), `combination` (`kind`, `id`), `overrideRules` (`ids`), `own` (`kind`, `entries`) und `style` (`value`). `settings` eines View Override sind `key` und `value`, `key` eines von `visibility`, `pen`, `color`, `fill`, `lineTypeRef`.
- **Was es nicht gibt**, z. B. ein unbekanntes Stiftset, lehnt Formwerk mit den vorhandenen Einträgen ab. Eine Geometrie nur für eine View lehnt es mit Grund ab.
- **Sperren:** Ein für die KI gesperrtes Bauteil und eines auf einem gesperrten Layer behalten ihre Darstellung in der View. Views und Saved Views ändern kein Bauteil; dafür gelten Sperren nicht.
- **Nicht über die KI:** Umbenennen, Duplizieren und Löschen einer Saved View, „Als Kombination speichern…“ und die Wahl am Grundriss eines Geschosses, die nur für die Sitzung gilt.

Wie Vorschau, Ablehnung und Beispiele gebaut sind, steht im [KI-Änderungsablauf](../software-architektur/ki-aenderungsablauf.md#prüfen-im-modell).

### Ändern und speichern

**Gebaut mit [#581](https://github.com/ghostcrawler24/Formwerk/issues/581)** für den Maßstab, mit [#583](https://github.com/ghostcrawler24/Formwerk/issues/583) für das Stiftset, mit [#599](https://github.com/ghostcrawler24/Formwerk/issues/599) für die Layer-Kombination, mit [#584](https://github.com/ghostcrawler24/Formwerk/issues/584) für den Ausschnitt und mit [#593](https://github.com/ghostcrawler24/Formwerk/issues/593) für Umbau-Filter, Optionen, Regeln und Stil.

- **Umstellen** ändert nur, was der Tab zeigt: keine Datei, keine Working Changes, kein Undo Step. Ist etwas anders als gespeichert, steht ein Punkt hinter dem Namen im Tab und im Navigator und „Ungespeichert“ im Kopf der View. Der Navigator nennt weiter den gespeicherten Maßstab. Stellt man den gespeicherten Wert wieder ein, ist nichts mehr ungespeichert.
- **Speichern** schreibt alles Umgestellte in die Datei der Saved View, als eine Änderung mit dem Undo Step „Saved View speichern“; Felder, die man nicht umgestellt hat, bleiben, wie sie sind. **Zurücksetzen** zeigt wieder den gespeicherten Stand. Beides steht als Knopf im Kopf der View und im Menü *Projekt*, Speichern auch auf **Strg+S**; es gilt immer für die Saved View im gezeigten Tab.
- **Tab schließen** verwirft Ungespeichertes ohne Frage, wie in Archicad; das × sagt es im Tooltip. Beim nächsten Öffnen gilt der gespeicherte Stand. Soll die Umstellung als eigene Saved View bleiben, hält „Saved View anlegen…“ alles Gezeigte fest.
- **Änderung von außen** (Rückgängig, Wiederholen, Pull, Merge, Branch-Wechsel, KI): Was man umgestellt hat, bleibt gezeigt und ungespeichert, jede andere Einstellung folgt dem neuen gespeicherten Stand. Ist der neue gespeicherte Wert derselbe wie der umgestellte, ist er nicht mehr ungespeichert. Bekommt die View oder Saved View dabei eine andere ID (ihre Main ID in einem Merge, ein Wechsel auf einen Branch, der sie noch unter der Branch ID hat, oder die nächste freie Nummer bei einem Pull), bleibt sie offen und ungespeichert ([#579](https://github.com/ghostcrawler24/Formwerk/issues/579)). Gibt es die Saved View nicht mehr, schließt ihr Tab, und das Ungespeicherte ist weg, auch wenn sie später zurückkommt. Vor einem **Branch-Wechsel** und vor *Branch hier anlegen* fragt Formwerk deshalb, wenn es eine Saved View mit Ungespeichertem dort nicht gibt: *Erst speichern* (danach ist es eine Working Change wie jede andere), *Verwerfen und wechseln* oder *Abbrechen*.
- **Projekt schließen** fragt ebenso, wenn in einer Saved View etwas ungespeichert ist: *Erst speichern*, *Verwerfen und schließen* oder *Abbrechen*. *Von GitHub öffnen…*, das das offene Projekt ersetzt, fragt davor mit *Verwerfen und öffnen*. Alle anderen Wege zu einem Projekt gehen über die Startseite, also über *Projekt schließen*. Das Schließen des Fensters verwirft Ungespeichertes ohne Frage.
- **Die KI** legt Saved Views an und stellt sie ein ([#595](https://github.com/ghostcrawler24/Formwerk/issues/595)), z. B. „Leg eine Saved View Umbau 1:50 mit Stiftset Umbau und Filter Neu und Bestand an“; im Approval Mode als Vorschlag. Sie setzt alles, was man von Hand einstellt, und speichert es gleich mit. Alle Befehle: [KI](#ki).

**Eine Stelle für alle Einstellungen:** Der Orchestrator hält für die Sitzung die offenen Saved Views und je View die Liste der umgestellten Einstellungen (`ViewSessions` in `crates/application-orchestrator/src/saved_views.rs`). `ProjectState.savedViews` nennt je Saved View `saved` (gespeicherter Stand), `shown` (Stand der Sitzung) und `unsaved`. Dieselbe Stelle trägt die Wahl am Grundriss eines Geschosses: Seine View hat die Standards, `change_saved_view` nimmt auch ihre ID und alles außer Maßstab und Ausschnitt, `ProjectState.views` nennt ihre Wahl als `shown`, speichern lässt sie sich nicht.

Eine weitere **benannte Kombination** braucht:

1. im Kernel (`crates/project-kernel/src/saved_view.rs`) eine Zeile in `COMBINATIONS` mit dem Feld für den Verweis und dem für eigene Werte, im Mock (`app/src/backend/mock/SavedViews.ts`) dieselbe in `COMBINATIONS`; Prüfen, Umstellen, Schreiben, eigene Werte, der Merge und die Warnung bei fehlendem Eintrag kommen damit,
2. ihre Wirkung auf die Szene: ein Feld in `PlanDisplay` (`crates/application-orchestrator/src/plan_views.rs`), das `scene/mesh_cache.rs` beim Zeichnen liest, und dasselbe in `MockPlanDisplay`,
3. in der Oberfläche ein Feld in `SavedViewFields.tsx`, das `{ setting: "combination", kind, id }` setzt (`id: null` = Standard), ihre Einträge in `CHOICES`, wenn wie beim Stiftset der erste der Standard ist, und der Name in `OWN_KINDS` (beide `app/src/workspace/SavedViews.ts`).

Eine Einstellung anderer Art (wie Maßstab, Ausschnitt, Override-Regeln und Stil) ist im Kernel ein Feld in `SavedViewSettings` und eine Variante von `SavedViewSetting` mit Prüfung und Feld im Record, dazu dasselbe Paar im Orchestrator und im Mock. Alle Stellen zum Andocken, auch für Modellansichtsoptionen, Regeln und View Overrides, nennt das [Rezept](../../docs/agents/neues-werkzeug.md#darstellung-und-views).

Zeichen, Speichern, Zurücksetzen, Schließen und Änderungen von außen kommen damit von selbst.

## Ablage

```text
projekt/
├── views/<view-id>/
│   ├── view.json                    View (Original)                              Gebaut (Grundriss, M24)
│   ├── overrides/*.json             View Overrides                               Gebaut (M24)
│   └── annotations/*.json           Annotationen der View                        Beschlossen
├── saved-views/<saved-view-id>.json Ausschnitt, Maßstab, Verweise auf Kombinationen   Gebaut (M24)
├── layouts/<layout-id>/
│   ├── layout.json                  Format, Plankopf-Vorlage, platzierte Saved Views   Beschlossen
│   └── annotations/*.json           2D-Elemente direkt auf dem Blatt              Beschlossen
├── plansets/<planset-id>.json       Reihenfolge und Nummerierung der Layouts      Beschlossen
└── cad/                             die Kombinationen                             Gebaut
                                     Plankopf-Vorlagen                            Beschlossen
```

- Die Darstellung steht **nicht in `view.json`**, sondern in der Saved View (bestätigt am 23.11.2026; im Prototyp des alten Repos stand sie noch in der View). Die View behält Typ, Geschoss bzw. Schnittlinie und ihre Annotationen.
- **IDs:** Views, Saved Views, Layouts und Plansets sind Project Entities mit Main- oder Branch-ID nach [ADR 0019](../../docs/adr/0019-id-system-branch-id-und-main-id.md), z. B. `view-001`, `layout-001`.
- **Grundriss-View** (gebaut mit #577): `id`, `viewType` `floorPlan`, `name` (folgt dem Namen des Geschosses, solange er gleich ist) und `storeyRef`. Genau eine je Geschoss; ein älteres Projekt bekommt sie beim Öffnen ([#579](https://github.com/ghostcrawler24/Formwerk/issues/579)).
- **Saved View** (gebaut mit #578): `name`, `viewRef`, `scale`, `region`, `penSetRef`, `layerCombinationRef`, `renovationFilterRef`, `modelViewOptionsRef`, `overrideRuleRefs` und `display.style`, dazu eigene Werte statt eines Verweises ([#594](https://github.com/ghostcrawler24/Formwerk/issues/594)), siehe [saved-views/](../text-basiertes-speichern/ordnerstruktur.md#saved-views).
- **View Override** (gebaut mit #591): `overrideType` `graphical`, `references.viewRef`, `references.targetObjectRef` und unter `parameters` `visibility`, `pen`, `color`, `fill`, `lineTypeRef`, siehe [View Overrides](../zeichenwerkzeuge/2d-annotationen.md#view-overrides).
- Die übrigen Feldnamen werden beim Bauen festgelegt (siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)).

## Stand und Widersprüche

- **Bisher später, jetzt im MVP:** Pläne/Layouts und PDF-Export standen unter „Später“ (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).
- **Beim Bauen festzulegen:** Felder des Plankopfs, Feldnamen der neuen Dateien.
