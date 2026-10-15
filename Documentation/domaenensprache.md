# Domänensprache

Die Fachbegriffe sind **englisch und fest definiert**. Sie sollten so bleiben, auch in deutschen Texten, damit Menschen, KI und Code dieselben Wörter benutzen. [`CONTEXT.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/CONTEXT.md) ist die maßgebliche Quelle und nennt zu jedem Begriff auch die Synonyme, die man **vermeiden** soll (z. B. *Storey* statt „Floor“ oder „Level“).

## Projekt und Speicherung

→ [Text-basiertes Speichern](text-basiertes-speichern/text-basiertes-speichern-README.md)

| Begriff | Bedeutung |
| --- | --- |
| Project Entity | Alles mit stabiler Identität: Geschoss, Bauteil, View, Baustoff, Routine |
| Project Record | Die gespeicherte Textform einer Entity (Datei, Ordner oder Eintrag) |
| Addressable / Non-Addressable | Hat eine eigene stabile ID – oder ist nur ein berechnetes Detail eines Besitzers |
| Promotion | Ein Detail (z. B. eine Wandschicht) zu einer eigenen Entity machen. Im MVP **bei Bedarf**: erst wenn man das Detail erweitert |

## 3D-Modell

→ [Zeichenwerkzeuge](zeichenwerkzeuge/zeichenwerkzeuge-README.md)

| Begriff | Bedeutung |
| --- | --- |
| 3D Object | Bauteil mit 3D-Darstellung |
| Block / Subblock | Steht allein (Wand) / existiert nur im Host (Fenster). Subblöcke können eigene Subblöcke haben, ohne Tiefenbegrenzung |
| Freeform (Freiform) | Element ohne Werkzeug: importiert, gezeichnet oder per Node-Flow aufgebaut. Ihr Main Node enthält nur Position und Geschoss (3D) oder View (2D). In 2D ist sie ein Annotation Object der View. Vermeiden: *Base* |
| Object Component | Inneres Detail ohne eigene ID: Wandschicht, Rahmen, Glas, Loch |
| Architectural Rule | Fachregel, welche Rollen und Beziehungen gültig sind |
| Storey | Geschoss |
| Base / Top Storey Reference | Bezug der Unter- bzw. Oberkante auf ein Geschoss (mit Versatz) |
| Hosting Relationship | Block gibt einem Subblock Platz und Kontext. Wird der Host gelöscht, werden alle abhängigen Elemente mit gelöscht |
| Dependency / Organizing Relationship | „hängt fachlich ab von“ / „ist nur einsortiert unter“ |
| CAD Attribute | Wiederverwendbare Einstellung: Layer, Baustoff, Oberfläche, Schraffur-Muster, Aufbau, Stift, Profil, Einheit |
| Building Material (Baustoff) | CAD Attribute, das 2D und 3D verbindet: Schnittschraffur, Stifte der Schnittfläche, Oberfläche, Verschneidungspriorität. Ist ein Parameter im Node, kein eigener Node. Im Code bisher `materialRef` |
| Surface (Oberfläche) | Aussehen in 3D: Farbe, Textur, Rauheit, Metall, Transparenz. Ein Baustoff verweist darauf |
| Hatch Pattern (Schraffur-Muster) | Gespeichertes Muster für Schnittflächen und 2D-Schraffuren, selbst aus Nodes aufgebaut |
| Connection (Verknüpfung) | Gespeicherte Verbindung zweier Elemente über ihre Main Nodes, z. B. eine Wandecke. Entsteht beim Zeichnen in einem Zug oder durch Fangen, löst sich durch Wegziehen |
| Reference Side (Bezugsseite) | Wo die Achse bzw. Höhe im Querschnitt liegt: Kante, Mitte, **Schicht** (Übergang zwischen zwei Schichten) oder **frei** (Zahlenwert innerhalb der Gesamtdicke) |

## Ansichten und 2D

→ [2D-Annotationen und Views](zeichenwerkzeuge/2d-annotationen.md) · [Views, Layouts und Plansets](plaene/plaene-README.md)

| Begriff | Bedeutung |
| --- | --- |
| View | Das Original, in dem gezeichnet wird. 2D: Grundriss, Schnitt, Ansicht · 3D: Perspektive, Isometrie, Kamera |
| Saved View (Ausschnitt) | View mit festgehaltenem Ausschnitt, Maßstab und Darstellung (Layer-Kombination, Stiftset, Overrides) |
| Layout (Plan) | Blatt mit Plankopf, auf dem Saved Views platziert sind. „Plan“ meint in der UI immer das Layout. Vermeiden: *Sheet* |
| Planset | Ordner, der Layouts nummeriert und ordnet |
| Title Block (Plankopf) | Feld auf dem Layout mit Projekt, Planinhalt, Maßstab, Datum, Index …, aus einer Vorlage |
| Layout Revision (Planindex) | Ausgegebener Stand eines Layouts (A, B, C …), gekoppelt an einen Commit mit Git-Tag |
| Generated View Geometry | Aus 3D berechnete Planlinien und Füllungen – nicht direkt editierbar |
| Annotation Object | Linie, Polylinie, Kreis, Schraffur, Bemaßung (Maß oder Kote), Text, 2D-Freeform – gehört zu einer View oder direkt zu einem Layout |
| View Override (Graphical / Geometric) | Ändert nur die Darstellung in einer View, nie das Bauteil |

## Git und Änderungen

→ [Git-Struktur](git-struktur/git-struktur-README.md)

| Begriff | Bedeutung |
| --- | --- |
| Save | Auf Platte schreiben – kein Commit |
| Working Changes | Noch nicht committete Änderungen |
| Change Entry | Eine Änderung, benannt nach dem Bauteil, nicht nach der Datei |
| Change Proposal | Vorgeschlagene Änderungen, bevor sie Working Changes werden |
| Model Commit / Model Branch | Git-Commit / Git-Branch aus Modellsicht |
| Validation Error / Warning (Fehler / Warnung) | Prüfergebnis des Project Kernel: Ein Fehler macht eine Änderung ungültig und blockiert sie, eine Warnung markiert nur das betroffene Element |

## KI

→ [KI-Änderungsablauf](software-architektur/ki-aenderungsablauf.md)

| Begriff | Bedeutung |
| --- | --- |
| AI Interaction Mode | Berechtigungsstufe: **Ask** (nur antworten), **Approval** (vorschlagen, Nutzer gibt frei), **Full Access** (direkt ändern) |
| AI Change Set | Ein KI-Vorschlag, als Ganzes oder pro Eintrag annehmbar oder ablehnbar |
| AI Repair Attempt | Genau ein automatischer Reparaturversuch nach fehlgeschlagener Prüfung |
| AI Access | Sperre pro Element: **free** (KI darf ändern) oder **locked** (KI darf in keiner Weise ändern). Gilt nur für die KI, nicht für den Nutzer |

## Nodes, Routinen und Herkunft

→ [Node-Flow](node-flow/node-flow-README.md) · [Routinen](routinen/routinen-README.md)

| Begriff | Bedeutung |
| --- | --- |
| Node | Geometrischer oder parametrischer Baustein eines Graphen. Nur für Geometrie und Parametrik verwenden |
| Main Node (Haupt-Node) | Ausgangs-Node jedes Elements mit seinen Grundeigenschaften: bei Werkzeug-Bauteilen die Werkzeug-Einstellungen, bei einer Freiform nur Position und Geschoss (3D) oder View (2D). Verbindungen zwischen Bauteilen laufen über ihn. Vermeiden: *Root Node*, *Grund-Node* |
| Basic Node (einfache Node) | Werkzeugunabhängiger Node für Formen, Zeichnungen und Strukturen (Extrude, Raster, Boolean …) |
| Tool-Specific Node | Node, den es nur für ein Werkzeug gibt (Schichten, Verglasung …). Kommt nur in der Node View vor. Gehört zum Main Node, wenn er das Element grundlegend definiert, sonst ist er ein Supplementary Node |
| Supplementary Node (Ergänzungs-Node) | Rolle, keine Node-Art: jeder Node, der nicht zum Main Node gehört und damit nicht unverzichtbar für das Element ist. Meist ein Basic Node, seltener ein optionaler Tool-Specific Node |
| Node View | Node-Ansicht eines einzelnen Bauteils (Edit-Node-Workflow): zeigt den Graphen hinter dem Werkzeug und lässt ihn ergänzen |
| Node Group (Node-Gruppe) | Zusammengefasste Nodes, die sich in der Node View zu einem großen Node zuklappen lassen. Der Main Node ist standardmäßig eine Gruppe |
| Node Template (Node-Vorlage) | Gespeicherter Ausschnitt eines Node-Graphen zum Wiederverwenden: als Ergänzungs-Vorlage an ein Element gehängt oder als Freiform-Vorlage neu platziert. Wird beim Anwenden kopiert, nicht verknüpft. Vermeiden: *Instanz* (das wäre eine verknüpfte Vorlage, kommt später) |
| Node Workflow | Freier, sichtbarer und editierbarer Graph aus einfachen Nodes zur Formfindung. Er gehört zu einer Freeform und liegt in ihrer Datei; das Ergebnis wird nur berechnet (bisher *3D Geometry Workflow*). Die früheren Begriffe *Workflow Output Link* und *Diverged Workflow Output* entfallen |
| Routine | Wiederholbare Abfolge von Schritten für Organisation, Dokumentation und Berechnungen. Hat keine Nodes. Vermeiden: *Technical Workflow* |
| Provenance Reference / Log | Verweis auf den Ursprung / das Protokoll aller ändernden Aktionen |
