# Views, Layouts und Plansets

**Stand:** Beschlossen am 13.10.2026 für das MVP, nicht gebaut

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
- **Schnitt und Ansicht** entstehen über eine **Linie, die man im Grundriss zeichnet**. Daraus entsteht die View.
- **Annotationen gehören zur View**, z. B. zum Grundriss EG, und erscheinen in allen Saved Views dieser View. Ein- und ausgeblendet werden sie **über Layer**. Eine Bemaßung, die im Grundriss 1:100 und im Möblierungsplan 1:50 vorkommt, zeichnet man also nur einmal.

## Saved Views

- Eine Saved View hält **Ausschnitt, Maßstab und Darstellung** fest. Jede hat ihren **eigenen Maßstab**.
- **Branch** (beschlossen am 23.10.2026, M14): Eine Saved View hält auch ihren Model Branch fest und zeigt dessen neuesten Stand; optional ist sie auf einen Commit fixiert. So stehen zwei Varianten aus verschiedenen Branches nebeneinander auf einem Layout. Offene Views halten ihren Branch schon ab M8 (siehe [Vergleich und Kommentare](../git-struktur/git-struktur-README.md#vergleich-und-kommentare)).
- **Darstellung wie in ArchiCAD:** Die Saved View verweist auf **benannte Kombinationen** (Layer-Kombination, Stiftset, Override-Kombination, siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)). Ändert man eine Kombination, ändern sich alle Saved Views, die sie nutzen. Alternativ hat eine Saved View **eigene** Einstellungen nur für sich.
- **Ändern heißt speichern:** Man kann die Darstellung einer geöffneten Saved View jederzeit umstellen. Behalten wird die neue Kombination aber nur, wenn man sie **ausdrücklich speichert**. Ebenso der **Maßstab** (präzisiert am 22.10.2026, wie in Archicad): Die Saved View legt ihn als Standard fest; ein geänderter Maßstab gilt beim Arbeiten, beim nächsten Öffnen gilt wieder der Standard. Er ist ein Papiermaßstab, unabhängig vom Zoom, und Bezug für Stiftdicken und papiergebundene Muster (siehe [Darstellung im Grundriss](../ui/ui-README.md#m34-darstellung-im-grundriss)).

## Darstellung nach Archicad

**Stand:** Beschlossen am 21.10.2026 (F2–F8, [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut

Die Saved View wählt neben Layer-Kombination und Stiftset weitere **benannte Kombinationen**. Alle liegen als Einträge unter `cad/` und mergen pro Eintrag (siehe [Leitplanken](../archicad-funktionen.md#git)):

| Kombination | Was sie festlegt |
| --- | --- |
| **Modellansichtsoptionen** (F5) | Detailgrad der Darstellung, z. B. Fenster/Türen vereinfacht oder detailliert, Treppen mit oder ohne Stufennummern, Schraffuren an/aus, Aufbauten voll oder „nur Kern“, Zonen mit oder ohne Füllung |
| **Override-Regeln** (F6) | Regeln nach Kriterien, z. B. „alle tragenden Wände: Schnittfläche schwarz“. Die Kriterien sind dieselben wie bei *Suchen & Auswählen* ([UI](../ui/ui-README.md#auswahl-nach-archicad)). Sie ändern **nur die Darstellung**, nie das Bauteil (wie der [View Override](../zeichenwerkzeuge/2d-annotationen.md#view-overrides)). |
| **Umbau-Filter** (F2) | Welche Bauteile mit Umbau-Status Bestand, Abbruch, Neu sichtbar sind und wie: Bestand grau, Abbruch gelb, Neu rot nach SIA, z. B. „Bestand“, „Umbauplan“, „Neuer Zustand“. Seit 23.10.2026: Der Filter legt je Status Stift, Farbe und Linientyp fest und wirkt **zusätzlich zum Stiftset**; zu Standard, Graustufen und Entwurf gibt es je einen passenden mitgelieferten Umbau-Filter (z. B. in Graustufen Abbruch gestrichelt statt gelb). Der Umbau-Status ist keine Ebene (siehe [Gemeinsam für alle 3D-Bauteile](../zeichenwerkzeuge/zeichenwerkzeuge-README.md#gemeinsam-für-alle-3d-bauteile)). |

- **Darstellen auf Geschossen und Schnittebene** (F3): Jedes Bauteil legt fest, auf welchen Geschossen es erscheint (siehe [Gemeinsam für alle 3D-Bauteile](../zeichenwerkzeuge/zeichenwerkzeuge-README.md#gemeinsam-für-alle-3d-bauteile)). Die **Schnitthöhe des Grundrisses** gilt pro Projekt, pro Geschoss überschreibbar; Teile über der Schnittebene erscheinen gestrichelt.
- **Trace & Reference** (F4): Hinter die aktuelle View lässt sich eine andere View blass legen, verschieben und drehen, z. B. das Geschoss darunter oder ein Schnitt. Nur lokal, nicht im Projekt. Idee für später: einen anderen Git-Stand als Referenz zeigen.
- **3D-Darstellung** (F7): 3D-Schnittebenen (frei setzbar), **Weißmodell** und **verdeckte Linien** als weitere Darstellungsarten, **Schatten mit Sonnenstand** (Ort aus der Projektinfo, Datum, Uhrzeit) und **nur Auswahl/Markierungsbereich** zeigen (siehe [Darstellungsarten der 3D-View](../software-architektur/rendering-export.md#darstellungsarten-der-3d-view)). Die Einstellungen gehören zur 3D-View bzw. ihrer Saved View.
- **Schnitt- und Ansichtsmarker** (F8): Die Linie im Grundriss, aus der ein Schnitt oder eine Ansicht entsteht, ist ein **Marker** mit Verweis auf die View. Ein Doppelklick öffnet sie; Nummer und Blatt kommen automatisch aus dem Layout, auf dem sie platziert ist.
- **Später** (F1): Innenansicht, Detail, Arbeitsblatt, 3D-Dokument.

## Layouts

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

## Ablage

```text
projekt/
├── views/<view-id>/                 View (Original) mit ihren Annotationen       Prototyp
├── saved-views/<saved-view-id>.json Ausschnitt, Maßstab, Verweise auf Kombinationen   Beschlossen
├── layouts/<layout-id>/
│   ├── layout.json                  Format, Plankopf-Vorlage, platzierte Saved Views   Beschlossen
│   └── annotations/*.json           2D-Elemente direkt auf dem Blatt              Beschlossen
├── plansets/<planset-id>.json       Reihenfolge und Nummerierung der Layouts      Beschlossen
└── cad/                             auch Layer-Kombinationen und Plankopf-Vorlagen    Beschlossen
```

- Bisher steht die Darstellung in `view.json`. Sie wandert in die Saved Views; die View behält Typ, Geschoss bzw. Schnittlinie und ihre Annotationen.
- Feldnamen werden beim Bauen festgelegt (siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)).

## Stand und Widersprüche

- **Bisher später, jetzt im MVP:** Pläne/Layouts und PDF-Export standen unter „Später“ (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).
- **Beim Bauen festzulegen:** Felder des Plankopfs, Feldnamen der neuen Dateien.
