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

- **Typen:** Grundriss, Schnitt, Ansicht und 3D. Mehr braucht das MVP nicht.
- **Schnitt und Ansicht** entstehen über eine **Linie, die man im Grundriss zeichnet**. Daraus entsteht die View.
- **Annotationen gehören zur View**, z. B. zum Grundriss EG, und erscheinen in allen Saved Views dieser View. Ein- und ausgeblendet werden sie **über Layer**. Eine Bemaßung, die im Grundriss 1:100 und im Möblierungsplan 1:50 vorkommt, zeichnet man also nur einmal.

## Saved Views

- Eine Saved View hält **Ausschnitt, Maßstab und Darstellung** fest. Jede hat ihren **eigenen Maßstab**.
- **Darstellung wie in ArchiCAD:** Die Saved View verweist auf **benannte Kombinationen** (Layer-Kombination, Stiftset, Override-Kombination, siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)). Ändert man eine Kombination, ändern sich alle Saved Views, die sie nutzen. Alternativ hat eine Saved View **eigene** Einstellungen nur für sich.
- **Ändern heißt speichern:** Man kann die Darstellung einer geöffneten Saved View jederzeit umstellen. Behalten wird die neue Kombination aber nur, wenn man sie **ausdrücklich speichert**.

## Layouts

- **Format:** A4 bis A0, Hoch- und Querformat, oder frei.
- Auf einem Layout platziert man **eine oder mehrere Saved Views**, jede mit ihrem Maßstab.
- **2D-Werkzeuge auf dem Layout:** Text, Linien, Logo, Legende usw. zeichnet man direkt auf das Blatt. Diese Elemente gehören zum **Layout**, nicht zu einer View.

### Plankopf

- **Eigene Vorlagen:** Man kann Plankopf-Vorlagen anlegen und wiederverwenden.
- **Kompakt:** wie in ArchiCAD, aber nur das Nötigste.
- **Automatisch gefüllt** aus Projekt, Layout und Planindex, z. B. Projekt, Planinhalt, Plannummer, Maßstab, Datum, Index.
- Pro Layout lässt er sich **mit normalem Text anpassen**.

## Plansets

Ein Planset ist ein **Ordner von Layouts**, der sie **nummeriert und ordnet**, z. B. „Baueingabe“ oder „Werkplanung“. Die Plannummer eines Layouts ergibt sich aus seinem Planset.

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
