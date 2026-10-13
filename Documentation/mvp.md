# MVP / Version 1.0 (Abgabe BMA)

**Stand:** Beschlossen am 12.10.2026

Die erste Version ist eine **Desktop-App** (Web und iPad kommen später, siehe [Plattformen](software-architektur/plattformen.md)). Diese Seite fasst zusammen, was sie enthalten muss; die Details stehen in den einzelnen Bereichen.

| Bereich | Im MVP | Details |
| --- | --- | --- |
| **Git** | Lokal und mit GitHub verbunden: Commit, Push, Pull, Branch, Merge mit Konfliktlösung, Issues in der App. Zusammenarbeit an mindestens zwei Computern. Commits und Branches als Grafik. | [Git-Struktur](git-struktur/git-struktur-README.md#umfang-im-mvp) |
| **Routinen** | **Nicht im MVP**, sie kommen danach. Der Export ist eine eigene Funktion und braucht keine Routine. | [Routinen](routinen/routinen-README.md#stand-und-widersprüche) |
| **Node-Flow** | Teil der Grundstruktur jedes Elements. Zuerst die Werkzeug-Einstellungen nach ArchiCAD-Art (= Haupt-Node), die Node-Ansicht wird parallel entwickelt und wächst nach und nach. | [Node-Flow](node-flow/node-flow-README.md#umfang-im-mvp), [Nodes der Werkzeuge](node-flow/werkzeug-nodes.md) |
| **Software-Architektur** | Vollständig wie dokumentiert. Plugins nicht im Fokus. | [Software-Architektur](software-architektur/software-architektur-README.md#umfang-im-mvp) |
| **Text-basiertes Speichern** | Verschachtelung ohne Tiefenbegrenzung; Importe aus DWG, DXF, IFC und OBJ werden ins Textformat umgewandelt und, wo möglich, parametrisiert. Einheiten frei einstellbar wie in ArchiCAD. | [Verschachtelung](text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung), [Import](text-basiertes-speichern/text-basiertes-speichern-README.md#import) |
| **KI** | Die drei AI Interaction Modes Ask, Approval und Full Access. Im Approval Mode sind die Änderungen im Modell hervorgehoben, bis alle angenommen oder abgelehnt sind. Sperre pro Element nur für die KI (free / locked). Gezielte Referenzen auf Storeys, Elemente und Parameter; Anhänge (PDF, Foto, Datei, Webseite). | [KI-Änderungsablauf](software-architektur/ki-aenderungsablauf.md) |
| **UI** | Konzept des Templates, aber präziser. Feste Grundanordnung (links Navigator und Git, Mitte Tabs mit bis zu 4 Split-Views, rechts KI-Chat mit zuschaltbarer Bauteil-Liste), per Snapping frei umstellbar. Parameter im Einstellungsdialog per Doppelklick oder Tastenkürzel. | [UI](ui/ui-README.md#umfang-im-mvp) |
| **Pläne** | Views (Grundriss, Schnitt, Ansicht, 3D), Saved Views mit Darstellungs-Kombinationen nach ArchiCAD-Art, Layouts A4–A0 mit Plankopf-Vorlagen, Plansets, Planindex pro Layout als Commit mit Git-Tag. Export: Layout als PDF, DWG, DXF; Planset als einzelne oder zusammengefasste PDFs. | [Views, Layouts und Plansets](plaene/plaene-README.md) |
| **2D-Werkzeuge** | Linie, Polylinie, Kreis, Schraffur, Bemaßung (Maß und Kote), Text, Freiform (2D) | [2D-Annotationen](zeichenwerkzeuge/2d-annotationen.md#werkzeuge) |
| **3D-Werkzeuge** | Alle im MVP, in dieser Reihenfolge: **Priorität 1** Wand, Decke/Boden, Fenster, Tür, Treppe · **Priorität 2** Freiform, Dach, Stütze, Balken, Geländer, Objekt | [Zeichenwerkzeuge](zeichenwerkzeuge/zeichenwerkzeuge-README.md#3d-werkzeuge) |

## Geänderte ADRs

Diese ADRs werden an die Beschlüsse vom 12.10.2026 **angepasst**. Sie liegen im alten Repo und werden nicht kopiert (siehe [Übernahme aus dem alten Repo](Documentation-README.md#übernahme-aus-dem-alten-repo)); bis sie neu geschrieben sind, gilt diese Dokumentation.

| Thema | Bisher (ADR) | Jetzt |
| --- | --- | --- |
| Remote-Git | Rein lokal, kein Push/Pull (0030) | Push/Pull mit GitHub |
| Merge | Nur Branches vergleichen (0031) | Echtes Mergen mit Konfliktlösung |
| Treppe, Dach, Geländer | Später (0101–0103) | Im MVP |
| Löcher in Decken | Keine (0074) | Aussparungen durch Darüberzeichnen |
| Ungültig machende Wandänderung | Blockiert (0022) | Erlaubt, mit Hinweis |
| Verglasung, Rahmen, Aufschlag, Flügel | Später | Im MVP Pflicht |
| Import in Formwerk-Bauteile | Späterer Schritt | Im MVP, wo möglich |
| Verschachtelte Subblöcke | Subblock nur in einem Block; Promotion nach dem MVP | Beliebig tief, flach im Ordner des Blocks abgelegt; Promotion im MVP bei Bedarf |
| Grundkörper | `genericObject` mit `kind: primitive` (0061) | Neues Element *Freeform* (Freiform) |
| Bezugsseite Wand / Decke | Nur Kanten und Mitte (0068, 0080) | Dazu **Schicht** und **frei**; Mitte bei beiden `center` (ADR 0068: `centered`) |
| Routinen | Ein Graph-Schema mit Node Workflows in `workflows/` (0032) | Eigenes Format in `routines/` |
| Freie Node Workflows | Eigener Graph in `workflows/`, Ergebnisse als gebackene Bauteile mit Workflow Output Link (0012) | Freiform mit Nodes in ihrer Datei, Ergebnis nur berechnet |
| Neuberechnung von Nodes | Nicht automatisch (0035) | Live, in beiden Node-Workflows |
| KI-Nodes | Mechanische und KI-Nodes (Ursprungsidee) | Nur mechanische Nodes; die KI baut Graphen |
| View Overrides | Eingeschränkt geometrisch erlaubt (0114) | Nur Darstellung |
| Export | IFC-Austausch später (0129) | DWG, DXF, IFC und OBJ im MVP |
| Pläne/Layouts, PDF-Export | Später | Im MVP, mit Plansets und Planindex (beschlossen am 13.10.2026) |

## Noch offen

- **Offen, für das MVP zu klären:** Parameter von Treppe, Dach und Geländer (siehe [Jetzt im MVP](zeichenwerkzeuge/zurueckgestellt.md#jetzt-im-mvp))
- **Beim Bauen festzulegen:** Feldnamen (Bezugsseite, Verglasung, Rahmen, Aufschlag, Freiform, AI Access, Saved View, Layout, Planset), Felder des Plankopfs, Tastenkürzel für den Einstellungsdialog
- **Design:** Flow Mode und Topbar werden noch überarbeitet (siehe [UI](ui/ui-README.md#flow-mode)) und Node-Kataloge für Dach, Stütze, Balken, Geländer, Freiform und die 2D-Werkzeuge
- **DWG:** Sauber lesen und schreiben lässt es sich nur mit der kostenpflichtigen Bibliothek der Open Design Alliance. Offen ist, ob sie für das MVP angeschafft wird (siehe [Rendering und Export](software-architektur/rendering-export.md#drei-ebenen-für-den-export)).
- **Mit Web und iPad:** Flow Mode auf dem iPad, exakte Geometrie im Web (siehe [Plattformen](software-architektur/plattformen.md#offen))
