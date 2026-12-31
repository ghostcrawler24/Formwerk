# MVP / Version 1.0 (Abgabe BMA)

**Stand:** Beschlossen am 12.10.2026, Werkzeuge präzisiert am 13. bis 15.10.2026

Die erste Version ist eine **Desktop-App** (Web und iPad kommen später, siehe [Plattformen](software-architektur/plattformen.md)). Diese Seite fasst zusammen, was sie enthalten muss; die Details stehen in den einzelnen Bereichen.

| Bereich | Im MVP | Details |
| --- | --- | --- |
| **Git** | Lokal und mit GitHub verbunden: Commit, Push, Pull, Branch, Merge mit Konfliktlösung, Issues in der App. Zusammenarbeit an mindestens zwei Computern. Commits und Branches als Grafik. | [Git-Struktur](git-struktur/git-struktur-README.md#umfang-im-mvp) |
| **Routinen** | **Nicht im MVP**, sie kommen danach. Der Export ist eine eigene Funktion und braucht keine Routine. | [Routinen](routinen/routinen-README.md#stand-und-widersprüche) |
| **Node-Flow** | Teil der Grundstruktur jedes Elements. Zuerst die Werkzeug-Einstellungen nach ArchiCAD-Art (= Haupt-Node), die Node-Ansicht wird parallel entwickelt und wächst nach und nach. Darin ein Vorschau-Fenster nur für das bearbeitete Element, mit wählbaren Ebenen darüber (beschlossen am 16.10.2026). | [Node-Flow](node-flow/node-flow-README.md#umfang-im-mvp), [Nodes der Werkzeuge](node-flow/werkzeug-nodes.md) |
| **Software-Architektur** | Vollständig wie dokumentiert. Plugins nicht im Fokus. | [Software-Architektur](software-architektur/software-architektur-README.md#umfang-im-mvp) |
| **Text-basiertes Speichern** | Verschachtelung ohne Tiefenbegrenzung; Importe aus DWG, DXF, IFC und OBJ werden ins Textformat umgewandelt und, wo möglich, parametrisiert. Einheiten frei einstellbar wie in ArchiCAD. | [Verschachtelung](text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung), [Import](text-basiertes-speichern/text-basiertes-speichern-README.md#import) |
| **KI** | Die drei AI Interaction Modes Ask, Approval und Full Access. Im Approval Mode sind die Änderungen im Modell hervorgehoben, bis alle angenommen oder abgelehnt sind. Sperre nur für die KI (free / locked), pro Element und in der Node-Ansicht auch pro Node oder Parameter; bei einem Verstoß fragt Formwerk um Erlaubnis. Gezielte Referenzen auf Storeys, Elemente und Parameter; Anhänge (PDF, Foto, Datei, Webseite). Anbieter Claude und OpenAI über API-Key, Modell frei wählbar, lokale Modelle experimentell, Verbrauch und Kosten pro Tag und Monat (beschlossen am 16.10.2026). | [KI-Änderungsablauf](software-architektur/ki-aenderungsablauf.md) |
| **UI** | Konzept des Templates, aber präziser. Feste Grundanordnung (links Navigator und Git, Mitte Tabs mit bis zu 4 Split-Views, rechts KI-Chat mit zuschaltbarer Bauteil-Liste), per Snapping frei umstellbar. Parameter im Einstellungsdialog per Doppelklick oder Tastenkürzel. Startseite (neues Projekt, öffnen, zuletzt verwendet), Storey-Verwaltung als Popup aus der Topbar, Auswählen, Verschieben, Löschen und Undo/Redo wie in ArchiCAD (beschlossen am 16.10.2026). Einstellungen getrennt nach Projekt, Attributen, Geschossen, Werkzeug-Voreinstellungen (pro Nutzer) und Arbeitsumgebung, alle als modale Popups, erreichbar über das Menü in der Topbar; Werkzeug-Popups mit Vorschau in 2D und 3D; Infobox wie in ArchiCAD (beschlossen am 16.10.2026). | [UI](ui/ui-README.md#umfang-im-mvp) |
| **Pläne** | Views (Grundriss, Schnitt, Ansicht, 3D), Saved Views mit Darstellungs-Kombinationen nach ArchiCAD-Art, Layouts A4–A0 mit Plankopf-Vorlagen, Plansets, Planindex pro Layout als Commit mit Git-Tag. Export: Layout als PDF, DWG, DXF; Planset als einzelne oder zusammengefasste PDFs. | [Views, Layouts und Plansets](plaene/plaene-README.md) |
| **2D-Werkzeuge** | Alle: Linie, Polylinie, Kreis, Schraffur (Vollfläche, Muster, Mischschraffur), Bemaßung (Maß und Kote), Text, Freiform (2D) | [2D-Annotationen](zeichenwerkzeuge/2d-annotationen.md#werkzeuge) |
| **3D-Werkzeuge** | In dieser Reihenfolge: **Priorität 1** Wand (auch gebogen und schräg), Decke/Boden mit Aussparungen und Gefälle, Fenster, Tür, Treppe · **Priorität 2** Freiform, Dach (Einzeldachfläche; Mehrflächendach experimentell), Objekt · **Priorität 3** (seit 21.10.2026) Zone, Durchbruch (bis 23.11.2026 „Öffnung“), Verschneidung. **Nicht im MVP** (seit 13.10.2026, bestätigt am 21.10.2026): Stütze, Balken, Geländer; dazu Vorhangfassade, Gelände, Dachfenster. Verknüpfung bei allen Werkzeugen gleich. | [Zeichenwerkzeuge](zeichenwerkzeuge/zeichenwerkzeuge-README.md#3d-werkzeuge), [Nodes der Werkzeuge](node-flow/werkzeug-nodes.md) |
| **Konto** | Eigenes Formwerk-Konto (E-Mail oder Google) für Einstellungen abgleichen, Lizenz und als Vorbereitung für Web und iPad. Wird als Letztes gebaut (beschlossen am 16.10.2026). | [Formwerk-Konto](software-architektur/konto.md) |
| **Baustoffe** | Baustoff verbindet Schnittschraffur und Oberfläche und ist ein Parameter im Node. Schraffur-Muster aus Nodes, Standardsatz nach SIA 400. Seit 21.10.2026 Oberfläche pro Seite (vorher eine für alle Seiten). | [CAD-Attribute](zeichenwerkzeuge/cad-attribute.md#baustoff) |
| **Archicad-Kernfunktionen** | Beschlossen am 21.10.2026: Kernfunktionen von Archicad als Kopie, Abweichungen festgelegt. Attribute (Layer-Status, Linientypen, 255 Stifte, Oberflächen-Maler …), Zone, Durchbruch, Verschneidung, Bearbeiten (Pet Palette, Drehen, Spiegeln, Multiplizieren …), Eingabehilfen (Winkel mit Shift, Hilfslinien, Raster, Tracker, Zauberstab), Arbeiten im 3D, Suchen & Auswählen, Umbau-Darstellung, Modellansichtsoptionen, Beschriftung, automatische Bemaßung, Masterlayout, BIM-Daten mit Listen, Module. Alles unter Leitplanken, die Textformat, Git, Node-Flow und Modularität schützen. | [Archicad-Kernfunktionen](archicad-funktionen.md), [BIM-Daten](bim-daten/bim-daten-README.md) |

## Geänderte ADRs

Diese ADRs werden an die Beschlüsse ab dem 12.10.2026 **angepasst**. Sie liegen im alten Repo und werden nicht kopiert (siehe [Übernahme aus dem alten Repo](Documentation-README.md#übernahme-aus-dem-alten-repo)); bis sie neu geschrieben sind, gilt diese Dokumentation. Die Spalte *Ersetzt durch* nennt das ADR von Formwerk, das den neuen Beschluss festhält, wo es eines gibt.

| Thema | Bisher (ADR) | Jetzt | Ersetzt durch |
| --- | --- | --- | --- |
| Remote-Git | Rein lokal, kein Push/Pull (0030) | Push/Pull mit GitHub | – |
| Merge | Nur Branches vergleichen (0031) | Echtes Mergen mit Konfliktlösung | [ADR 0016](../docs/adr/0016-merge-pro-bauteil-in-zwei-schritten.md) |
| Treppe | Später, bis dahin Import oder Grundkörper (0102) | Im MVP, gebaut mit M6 ([Nachtrag](#nachtrag-zu-adr-0102-treppe)) | – |
| Dach | Später (0101) | Im MVP | – |
| Stütze, Balken | Im MVP (0075–0084) | Später (beschlossen am 13.10.2026). Das Geländer (0103) bleibt später. | – |
| Wandachse | Nur gerade Strecken (0064) | Auch gebogen; dazu schräge Wände (beschlossen am 13.10.2026) | – |
| Wandanschlüsse | Nur aus der Geometrie abgeleitet (0065) | Verknüpfung wird gespeichert (Fangen, Polywand); die Form der Ecke wird berechnet (beschlossen am 14.10.2026) | – |
| Material | Ein Material pro Bauteil für das Aussehen (0067, 0081) | Baustoff mit Schnittschraffur, Oberfläche und Priorität (beschlossen am 13.10.2026) | – |
| Löcher in Decken | Keine (0074) | Aussparungen durch Darüberzeichnen | [ADR 0013](../docs/adr/0013-decke-als-umriss-mit-bulges.md) |
| Ungültig machende Wandänderung | Blockiert (0022) | Erlaubt: Ein Fenster oder eine Tür darf aus der Wand ragen (weder Fehler noch Warnung, nur eine Benachrichtigung im Einstellungsdialog); blockiert wird erst, wenn es die Wand nicht mehr berührt | [ADR 0014](../docs/adr/0014-warnung-statt-sperre.md) (geändert durch [ADR 0016](../docs/adr/0016-merge-pro-bauteil-in-zwei-schritten.md) und [ADR 0018](../docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md)) |
| Verglasung, Rahmen, Aufschlag, Flügel | Später | Im MVP Pflicht; Türen im MVP nur einflügelig | – |
| Import in Formwerk-Bauteile | Späterer Schritt | Im MVP, wo möglich | – |
| Verschachtelte Subblöcke | Subblock nur in einem Block; Promotion nach dem MVP | Beliebig tief, flach im Ordner des Blocks abgelegt; Promotion im MVP bei Bedarf, gebaut mit M7 für die Details von Fenster und Tür | [ADR 0022](../docs/adr/0022-verschachtelung-und-promotion.md) |
| Grundkörper | `genericObject` mit `kind: primitive` (0061) | Neues Element *Freeform* (Freiform) | [ADR 0020](../docs/adr/0020-grundsaetze-des-node-graphen.md) (Freiform `freeform`, Objekt `genericObject`) |
| Bezugsseite Wand / Decke | Nur Kanten und Mitte (0068, 0080) | Dazu **Schicht** und **frei**; Mitte bei beiden `center` (ADR 0068: `centered`) | [ADR 0013](../docs/adr/0013-decke-als-umriss-mit-bulges.md) (für 0080) |
| Routinen | Ein Graph-Schema mit Node Workflows in `workflows/` (0032) | Eigenes Format in `routines/` | – |
| Freie Node Workflows | Eigener Graph in `workflows/`, Ergebnisse als gebackene Bauteile mit Workflow Output Link (0012) | Freiform mit Nodes in ihrer Datei, Ergebnis nur berechnet | [ADR 0020](../docs/adr/0020-grundsaetze-des-node-graphen.md) (Graph in der Datei, Ergebnis berechnet, nie gespeichert) |
| Neuberechnung von Nodes | Nicht automatisch (0035) | Live, in beiden Node-Workflows | [ADR 0020](../docs/adr/0020-grundsaetze-des-node-graphen.md) für den Graphen; live: [Neuberechnung](node-flow/node-flow-README.md#neuberechnung) |
| KI-Nodes | Mechanische und KI-Nodes (Ursprungsidee) | Nur mechanische Nodes; die KI baut Graphen | – |
| View Overrides | Eingeschränkt geometrisch erlaubt (0114) | Nur Darstellung | – |
| Export | IFC-Austausch später (0129) | DWG, DXF, IFC und OBJ im MVP | – |
| Pläne/Layouts, PDF-Export | Später | Im MVP, mit Plansets und Planindex (beschlossen am 13.10.2026) | – |
| Räume / Zonen | Keine eigenen 3D Objects (0100) | Zone im MVP, mit Flächen nach SIA 416 (beschlossen am 21.10.2026) | – |
| Wiederholte Objekte | Nur einzelne Kopien (0099) | Module als verknüpfte Instanzen im Projekt; Overrides an Instanzen später (beschlossen am 21.10.2026) | – |
| Bauteillisten | Später (0126) | Listen als View im MVP (beschlossen am 21.10.2026) | – |
| IDs beim Merge | Gleiche neue ID beim Merge umnummeriert ([ADR 0016](../docs/adr/0016-merge-pro-bauteil-in-zwei-schritten.md), [#367](https://github.com/ghostcrawler24/Formwerk/issues/367), Formwerk M8) | Branch-ID im Branch, Main-ID beim ersten Ankommen in `main`, kein Umnummerieren (beschlossen am 23.11.2026, gebaut in M9.3 mit [#454](https://github.com/ghostcrawler24/Formwerk/issues/454) bis [#467](https://github.com/ghostcrawler24/Formwerk/issues/467)) | [ADR 0019](../docs/adr/0019-id-system-branch-id-und-main-id.md) |

### Nachtrag zu ADR 0102: Treppe

30.12.2026, gebaut mit M6 (Spec [#574](https://github.com/ghostcrawler24/Formwerk/issues/574)). Die Treppe ist kein Import und kein Grundkörper, sondern eine eigene Bauteilart `stair` (Block, IDs `stair-001`), gebaut nach dem Component Module von [ADR 0010](../docs/adr/0010-modul-pro-bauteilart.md). Gespeichert sind die Lauflinie und die Eingaben; Steigungen, Auftritt, Läufe und Podeste berechnet der Kernel. Gerade, L- und U-Treppe mit Podest, massiv oder mit Wangen, mit einfachem Handlauf; gewendelte Stufen und Spindeltreppe experimentell. Keine Treppentypen. Die Treppe ändert nie die Decke: Den Ausschnitt zeichnet man von Hand, mit M20 kommt der Durchbruch. Geländer, Holmtreppe und Normprüfer bleiben später. Beschreibung: [Treppe](zeichenwerkzeuge/treppe.md).

## Noch offen

- **Beim Bauen festzulegen:** `type` und Feldnamen des Dachs; Feldnamen von Freiform, AI Access einzelner Nodes und Parameter (für ganze Bauteile `aiAccess`, gebaut mit [#225](https://github.com/ghostcrawler24/Formwerk/issues/225)), Layout und Planset; Dateinamen der noch nicht gebauten Attribute in `cad/`; Felder des Plankopfs; Tastenkürzel der noch nicht gebauten Werkzeuge. Fest sind unter anderem die Felder der [Wand](zeichenwerkzeuge/wand.md) (auch Bezugsseite Schicht und frei, Bogen und Neigung), der [Decke](zeichenwerkzeuge/decke.md) (auch Gefälle), von [Fenster und Tür](zeichenwerkzeuge/fenster-tuer.md), der [Treppe](zeichenwerkzeuge/treppe.md), von [View](text-basiertes-speichern/ordnerstruktur.md#views), [Saved View](text-basiertes-speichern/ordnerstruktur.md#saved-views) und [View Override](zeichenwerkzeuge/2d-annotationen.md#view-overrides).
- **Design:** Flow Mode und Topbar werden noch überarbeitet (siehe [UI](ui/ui-README.md#flow-mode)); Node-Kataloge für Linie, Polylinie, Kreis, Bemaßung und Text
- **Archicad-Kernfunktionen** (21.10.2026): Strg+K für *Größe ändern* (kommt mit M13) gegen die mögliche Befehlsleiste (M4); entschieden im Spec von M3.3 ([#136](https://github.com/ghostcrawler24/Formwerk/issues/136)): Tab schaltet überlagerte Elemente durch, F2/F3 wechseln Grundriss/3D; Feldnamen der noch nicht gebauten Felder (siehe [Archicad-Kernfunktionen](archicad-funktionen.md#offen))
- **Nach dem MVP:** Normprüfer, der nicht normgerechte Elemente rot und grenzwertige gelb markiert (siehe [Treppe](zeichenwerkzeuge/treppe.md#normprüfung))
- **DWG:** Sauber lesen und schreiben lässt es sich nur mit der kostenpflichtigen Bibliothek der Open Design Alliance. Offen ist, ob sie für das MVP angeschafft wird (siehe [Rendering und Export](software-architektur/rendering-export.md#drei-ebenen-für-den-export)).
- **Mit Web und iPad:** Flow Mode auf dem iPad, exakte Geometrie im Web (siehe [Plattformen](software-architektur/plattformen.md#offen))
