# Archicad-Kernfunktionen

**Stand:** Beschlossen am 21.10.2026 für das MVP, teilweise gebaut (vor allem mit M3.2 bis M3.5 und M5; was, steht auf den verlinkten Seiten). Nicht gebaut sind unter anderem Zone, Durchbruch, Verschneidung, BIM-Daten, Module, das Zeichnen und Bearbeiten in 3D, die Annotationen und die Layouts. Grundlage: Durchgang durch die Kernfunktionen von Archicad, festgehalten in `Verbesserungen/verbesserungen_PW.md` (Codes EB1 … J3).

**Regel:** Formwerk übernimmt die Kernfunktionen von Archicad als **Kopie**. Abweichungen („anders“) und was später kommt, stehen unten. Alles, was übernommen wird, gehört ins MVP.

Diese Seite hat zwei Teile:

1. **[Leitplanken](#leitplanken):** Wie jede übernommene Funktion umgesetzt wird, damit sie das Textformat, Git, den Node-Flow und die Modularität **nicht einschränkt**. Sie gelten für jeden Spec, der eine dieser Funktionen baut.
2. **[Beschlüsse](#beschlüsse):** Was übernommen wird, je mit Code, Kurzfassung und der Seite, auf der die Details stehen.

## Leitplanken

### Text-basiertes Speichern

- **Jede dauerhafte Sache ist eine Project Entity im Textformat** mit stabiler ID: Bauteile unter `objects/`, CAD-Attribute und Kombinationen unter `cad/` (eine Datei pro Art), Inhalte einer View unter `views/<view-id>/`, Gruppen und Module in eigenen Ordnern (siehe [Ordnerstruktur](text-basiertes-speichern/ordnerstruktur.md)). Nichts liegt binär oder nur in der App.
- **Gespeichert werden Eingaben, nie Ergebnisse.** Berechnet und höchstens im `.cache/` gepuffert werden: Flächen und Volumen der Zone, Ergebnisse von Verschneidungen und Öffnungen, Werte aus Formeln, Inhalte von Listen, Schatten, verdeckte Linien, die Änderungsliste im Plankopf. Gespeichert wird nur, was ein Mensch oder die KI festgelegt hat, z. B. eine Nummer, die man von Hand vergibt.
- **Flächen werden über ihre Bedeutung angesprochen, nie über ein Mesh.** Oberfläche pro Seite, Oberflächen-Maler, Textur ausrichten und Push/Pull verweisen auf benannte Seiten (Wand: `left`, `right`, `start`, `end`, `top`, `bottom`; Decke/Dach: `top`, `bottom`, Kante *n* des Umrisses; Freiform: Ausgang eines Nodes und dessen Seite). So überlebt ein Override jede Neuberechnung, und ein Diff zeigt „Wand wall-001, Oberfläche außen: Holz“.
- **Lokal pro Nutzer, nicht im Projekt:** Auswahl, Benutzerursprung, temporäre Hilfslinien, Trace & Reference, Tracker-Felder, Fangradius, Winkel-Liste, Konstruktionsraster mit Rasterfang, aktive Ebene, Pet Palette. Sie liegen in der **Arbeitsumgebung** (über das [Formwerk-Konto](software-architektur/konto.md) abgeglichen) und erzeugen nie Working Changes.
- **Kataloge liefert die App** (Oberflächen, Objekte, Klassifizierung eBKP-H): Ins Projekt kommt nur, was man daraus übernimmt, als normaler Eintrag unter `cad/` bzw. als Freiform. Wie bei den Standardtexturen versioniert das Projekt keinen ganzen Katalog.

### Git

- **Ein Bauteil = eine Datei bleibt.** Neue Beziehungen stehen **beim abhängigen Element**: die Verschneidung beim Ziel, die Öffnung über `hostRef` beim Host, die Mitglieder einer Gruppe in der Gruppe. So bleibt der Merge pro Bauteil und Parameter ([Merge und Konflikte](git-struktur/git-struktur-README.md#merge-und-konflikte)), und eine Beziehung ändert nur eine Datei.
- **Befehle mit vielen Änderungen** (Multiplizieren, Neu nummerieren, Spritze, Auf Geschoss kopieren, Ebene umstellen) sind **ein Undo-Schritt**, aber jedes betroffene Bauteil ist ein eigener **Change Entry**. Die KI schlägt sie als AI Change Set vor, das sich pro Eintrag annehmen lässt.
- **Kombinationen** (Layer-Kombination, Stiftset, Modellansichtsoptionen, Override-Regeln, Kriterien-Sets) sind je ein Eintrag mit eigener ID. Zwei Branches, die verschiedene Kombinationen ändern, mergen ohne Konflikt.
- **Git ersetzt Teamwork:** keine Reservierung (J1). Planindex, Änderungsliste im Plankopf und „wer hat was geändert“ kommen aus den Commits und dem Provenance Log, sie werden nicht doppelt gespeichert.
- **Gesperrte Ebenen** (EB1) schützen vor versehentlichem Ändern in der UI und durch die KI (wie AI Access `locked`). Merge, Import und Undo ändern auch Elemente auf gesperrten Ebenen, damit ein Projektstand immer zusammengeführt werden kann.

### Node-Flow

- **Jede Werkzeug-Funktion ist ein Parameter im Haupt-Node oder ein Node.** Es gibt keine Geometrie außerhalb des Graphen eines Elements (siehe [Node-Flow](node-flow/node-flow-README.md)).
- **Verschneidung** (B5) ist ein Node *Boolean* im Graphen des Ziels, dessen zweiter Eingang die Geometrie eines anderen Elements ist (Verweis über die ID). Sie rechnet live neu wie jeder Node; Zyklen (A schneidet B, B schneidet A) sind ein Validation Error.
- **Öffnung** (B6) ist ein Subblock wie das Fenster: Ihr Körper geht als *Boolean* (abziehen) in den Graphen des Hosts.
- **Push/Pull** (B8) ändert nie ein Mesh. An einem Werkzeug-Bauteil ändert es einen Parameter des Haupt-Nodes, wo einer passt (Höhe, Dicke, Kante des Umrisses); an einer Freiform fügt es einen Node hinzu oder ändert einen.
- **Aus Nodes gebaut:** Symbollinie (LT1), Kachel der Schraffur, Profil (MB5), Bibliotheksobjekte (B10). Profil und Linientyp sind Attribute, auf die Bauteile **verweisen** (eine Änderung wirkt überall), Node-Vorlagen werden dagegen **kopiert**.
- **Oberfläche pro Seite und Textur-Ausrichtung** (OF1, OF4) sind Parameter im Haupt-Node bzw. im Node *Material*, mit der Seite als Bezug.
- **Keine Nodes:** Formeln der Eigenschaften, Listen, Nummerierung und Bemaßung sind Berechnungen und Dokumentation, keine Geometrie (Nodes gelten nur für Geometrie und Parametrik, siehe [Glossar](../GLOSSARY.md#nodes)).
- **AI Access gilt für jede neue Funktion,** auch für Befehle wie Spritze oder Neu nummerieren: Ein gesperrtes Element oder ein gesperrter Node bleibt unverändert.

### Modularität

- **Panels melden sich über den Layout-Vertrag an** (Ebenen, Suchen & Auswählen, Listen, Oberflächen-Katalog) und kennen ihren Platz nicht ([Layout-Vertrag](ui/ui-README.md#layout-vertrag)).
- **Der Viewport meldet Treffer, die UI entscheidet:** Im 3D meldet er wie im Grundriss Hotspots, dazu Flächen mit ihrem Namen aus der Leitplanke oben. Pet Palette, Zauberstab und Pipette liegen in der UI und schicken Absichten über den `BackendClient`.
- **`GeometryEngine` bleibt bei allgemeinen Operationen** ([ADR 0006](../docs/adr/0006-geometry-engine-mit-allgemeinen-operationen.md)): Verschneidung, Öffnung und Push/Pull nutzen `Union` und `Difference`; 3D-Schnitt, verdeckte Linien und Ansichten brauchen neue **allgemeine** Operationen (Schnitt mit einer Ebene, verdeckte Kanten), nie eine Methode pro Bauteil. Zonen-Erkennung und Flächen rechnet neutraler Code in 2D, ohne Engine.
- **Darstellung ist Sache des Renderings:** Weißmodell, Schatten mit Sonnenstand und 3D-Schnittebenen zeichnet three.js im Viewport. Der Kernel kennt nur die gespeicherten Einstellungen.
- **Eine Abfrage für alles:** Suchen & Auswählen, Override-Regeln, Listen und die KI-Auswahl nutzen dieselben Kriterien, ausgewertet vom Project Kernel. Kein Baustein hat eine eigene Abfragesprache.
- **Export bleibt bei `Exporter`:** Listen als CSV/Excel, Stiftsets als JSON (später STB) und die Ausgabe über Plansets sind Exporter, keine Sonderwege.
- **Daten statt Code:** Klassifizierungssysteme, Kataloge, Muster der Nummerierung und die Winkel-Liste sind Daten. Ein neues System oder ein neuer Winkel braucht keinen neuen Code.

## Beschlüsse

| Code | Beschluss | Abweichung | Details |
| --- | --- | --- | --- |
| **A Attribute** | | | [CAD-Attribute](zeichenwerkzeuge/cad-attribute.md) |
| EB1–EB4 | Ebene: sichtbar, gesperrt, Drahtmodell in 3D, Verschneidungsgruppe (0 = nie), Ordner; Layer-Kombination speichert alle Werte | – | [Layer](zeichenwerkzeuge/cad-attribute.md#layer) |
| EB5–EB7 | Ebenen-Panel im Navigator + Rechtsklick am Element; Ebene pro Werkzeug-Voreinstellung, Option aktive Ebene; eigene Ebenen im Layout | Panel statt Palette | [Layer](zeichenwerkzeuge/cad-attribute.md#layer) |
| LT1–LT3 | Linientypen durchgezogen, gestrichelt, Symbol; Papier oder Modell; überall, wo ein Stift ist | Symbollinie aus Nodes | [Linientypen](zeichenwerkzeuge/cad-attribute.md#linientypen) |
| SR1–SR5 | Kategorien Zeichnung/Schnitt/Deck; Deckschraffur; Ausrichtung global, am Element, verzerrt; immer echte Darstellung | – | [Schraffur-Muster](zeichenwerkzeuge/cad-attribute.md#schraffur-muster) |
| BS1–BS4 | Prioritäten-Ansicht; Eigenschaften und Klassifizierung; Umweltwerte speichern; Vorschau in jeder Auswahlliste | – | [Baustoff](zeichenwerkzeuge/cad-attribute.md#baustoff) |
| MB1–MB5 | Aufbau „verwenden mit“; Schichtlinien und Endlinien; Kern / andere / Endbearbeitung; Grafik mit M4; Profile | Profil aus dem Node *Profil* | [Aufbau](zeichenwerkzeuge/cad-attribute.md#aufbau), [Profile](zeichenwerkzeuge/cad-attribute.md#profile) |
| ST1–ST5 | 255 Stifte; Sets Standard, Graustufen, Entwurf; Raster mit Beschreibung; Austausch als JSON | Set direkt bearbeiten | [Stiftsets](zeichenwerkzeuge/cad-attribute.md#stiftsets) |
| OF1–OF6 | Oberfläche pro Seite; Oberflächen-Maler; Katalog (rund 30); Textur ausrichten; Vektorschraffur | Emission und Alpha statt Archicad-Engines | [Oberfläche](zeichenwerkzeuge/cad-attribute.md#oberfläche) |
| **B Konstruktion 3D** | | | [Zeichenwerkzeuge](zeichenwerkzeuge/zeichenwerkzeuge-README.md) |
| B3 | Zone/Raum mit Raumstempel, Flächen nach SIA 416, Erkennung aus Wänden | – | [Zone](zeichenwerkzeuge/zone.md) |
| B5 | Verschneidung: Subtraktion (auch mit Extrusion nach oben/unten), Schnittmenge, Vereinigung, assoziativ; Wand an Dach anpassen | über den Node *Boolean* | [Verschneidung](zeichenwerkzeuge/verschneidung.md) |
| B6 | Öffnung durch Wand, Decke, Dach, auch über mehrere Bauteile | – | [Durchbruch](zeichenwerkzeuge/oeffnung.md) (Werkzeug heißt seit 23.11.2026 „Durchbruch“) |
| B8 | Push/Pull im 3D | Freiform statt Morph und Schale | [Freiform](zeichenwerkzeuge/freiform.md) |
| B10–B12 | Rund 30 Objekte + Import; alle Geometriemethoden; Gravitation | Objekte als Freiformen | [Objekt](zeichenwerkzeuge/objekt.md), [Zeichenwerkzeuge](zeichenwerkzeuge/zeichenwerkzeuge-README.md#geometriemethoden-und-gravitation) |
| **C Bearbeiten** | Pet Palette, Drehen, Spiegeln, Multiplizieren, Kopie mit Strg, Versetzen und Krümmen, Stutzen/Anpassen/Schnittpunkt/Teilen, Erhöhen, Größe ändern, Gruppieren, Pipette/Spritze, auf Geschoss verschieben/kopieren | Klick startet die Aktion sofort, die Palette wechselt nur; Wanddicke nicht über Kanten | [UI: Bearbeiten nach Archicad](ui/ui-README.md#bearbeiten-nach-archicad) |
| **D Eingabehilfen** | Winkel mit Shift (16 Richtungen), Hilfslinien, Konstruktionsraster, Fang auf Teilung, Abstand, Lot, Tangente, Zentrum; Benutzerursprung; Tracker mit allen Feldern; Zauberstab; Fangradius; Alt = ohne Punktfang | Shift statt dauerndes Einrasten | [UI: Eingabehilfen nach Archicad](ui/ui-README.md#eingabehilfen-nach-archicad) |
| **E Auswahl** | Arbeiten im 3D; Auswahlrechteck; Markierungsbereich; Suchen & Auswählen, Tab, alle gleichen | zusätzlich KI-Auswahl | [UI: Auswahl nach Archicad](ui/ui-README.md#auswahl-nach-archicad) |
| **F Views** | Umbau (Bestand/Abbruch/Neu), Darstellen auf Geschossen, Trace & Reference, Modellansichtsoptionen, Override-Regeln, 3D-Schnitt, Weißmodell, Schatten, Marker | – | [Views, Layouts und Plansets](plaene/plaene-README.md#darstellung-nach-archicad) |
| **G Annotation** | Beschriftung, Radius/Durchmesser, Winkel, Höhenkote, automatische Bemaßung, Autotext | – | [2D-Annotationen](zeichenwerkzeuge/2d-annotationen.md#werkzeuge) |
| **H Pläne** | Masterlayout, Zeichnungstitel, Änderungswolken und Änderungsliste | Ausgabe über Plansets statt Publisher; Liste aus Git | [Views, Layouts und Plansets](plaene/plaene-README.md#layouts) |
| **I BIM-Daten** | Eigenschaften mit Formeln, IFC + eBKP-H, Listen, Nummerierung | – | [BIM-Daten](bim-daten/bim-daten-README.md) |
| **J Zusammenarbeit** | Module als verknüpfte Instanzen im Projekt | Git statt Teamwork, keine Reservierung | [Module](text-basiertes-speichern/text-basiertes-speichern-README.md#gruppen-und-module) |

### Später

Bildschraffur (SR1), STB-Import und -Export (ST5), Stütze und Balken (B1), Geländer (B2), Vorhangfassade (B4), Gelände/Netz (B7), Dachfenster (B9), Ausrichten/Verteilen (C8), Innenansicht, Detail, Arbeitsblatt und 3D-Dokument (F1), Bogenlänge (G2), Spline und Figur (G4), Hotlinks aus anderen Projekten (J2), verknüpfte externe Zeichnungen (J3).

### Offen

- **Feldnamen** der noch nicht gebauten Felder und Dateien: legt der Spec des jeweiligen Meilensteins fest (siehe [Plan](../docs/plan.md)).
