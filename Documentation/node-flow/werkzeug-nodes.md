# Nodes der Werkzeuge

**Stand:** Beschlossen am 12.10.2026 für das MVP, Parameter beschlossen am 13. bis 15.10.2026, nicht gebaut. Die Liste ist ein Katalog und wächst nach und nach (siehe [Umfang im MVP](node-flow-README.md#umfang-im-mvp)). Die Node-Ansicht, die Freiform, der *Element-Verweis* und die Boolean-Schnittmenge kommen mit M11, die übrigen einfachen Nodes mit M11.1, die Ergänzungs-Nodes von Fenster, Tür und Decke, Profile und Symbollinie mit M11.2; die Nodes der übrigen Werkzeuge mit deren Meilenstein.

Jedes Werkzeug hat einen **Haupt-Node** mit seinen Parametern (= Werkzeug-Einstellungen), und der enthält **nur Geometrie und Parametrik**: Lage, `parameters`, geometrische Verweise (Host, Anschlüsse) und den aufgelösten Typ bzw. Aufbau (beschlossen am 23.11.2026 für alle Werkzeuge, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)). **Werkzeugspezifische Nodes**, die das Element grundlegend definieren, gehören **zum Haupt-Node** und sind Teil der `parameters` (beschlossen am 12.10.2026). Außen hängen die **Ergänzungs-Nodes**: einfache Nodes, die für alle Werkzeuge und freien Formen gleich sind, und werkzeugspezifische Nodes, auf die das Element verzichten kann. Einträge in Klammern sind optional.

**Einfache Nodes sind bei allen Werkzeugen erlaubt** (beschlossen am 13.10.2026), weil sie meist einfache Operationen und Manipulatoren sind. Bei den Werkzeugen stehen nur die typischen.

Längen in m, Winkel in °; die Anzeige ist frei einstellbar (siehe [Einheiten](../zeichenwerkzeuge/cad-attribute.md#einheiten)). Feldnamen werden beim Bauen festgelegt. Auch die Parameter der **optionalen Nodes** und der **einfachen Nodes** sind beschlossen (15.10.2026).

## Für alle Werkzeuge

- **Baustoff** ist ein Parameter in jedem Node mit Körper: im Haupt-Node, in jeder Schicht, in jedem Teil. Er bringt Schnittschraffur und Oberfläche mit; beide sind keine eigenen Nodes (siehe [Baustoff](../zeichenwerkzeuge/cad-attribute.md#baustoff)).
- **Schnittdarstellung** (nur 3D): Konturstift, Trennlinien zwischen den Schichten, Ausrichtung der Schraffur.
- **Verknüpfung** zu anderen Elementen über den Haupt-Node (siehe [Verknüpfung](../zeichenwerkzeuge/zeichenwerkzeuge-README.md#verknüpfung)).
- **AI Access** lässt sich in der Node-Ansicht auch für einzelne Nodes und Parameter setzen (siehe [Sperre für die KI](../software-architektur/ki-aenderungsablauf.md#sperre-für-die-ki)).
- **Seit 21.10.2026** ([Archicad-Kernfunktionen](../archicad-funktionen.md#node-flow)):
  - **Oberflächen pro Seite** und **Textur-Ausrichtung** sind Parameter im Haupt-Node, je Seite mit ihrem Namen (`left`, `right`, `top` …), nie über ein Mesh.
  - **Linientyp** steht neben jedem Stift, **Schichtart** (Kern, andere, Endbearbeitung) ersetzt „Kernschicht ja/nein“ bei den Schichten (gebaut mit [#179](https://github.com/ghostcrawler24/Formwerk/issues/179)).
  - **Verschneidung:** Node *Boolean* nach dem Haupt-Node mit einem *Element-Verweis* auf den Operator (siehe [Verschneidung](../zeichenwerkzeuge/verschneidung.md#im-node-flow)); seit 23.11.2026 **nur so**, ohne Liste in `references` ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)). Element-Verweis und Schnittmenge kommen mit M11.
  - **Push/Pull** im 3D ändert einen Parameter oder fügt einen Node hinzu, nie ein Mesh (siehe [Freiform](../zeichenwerkzeuge/freiform.md)).
  - **Keine Nodes** sind Layer, Umbau-Status, Beschreibung, Darstellen auf Geschossen, Eigenschaften, Klassifizierung und Nummer: Sie beschreiben das Element, nicht seine Geometrie, und stehen am Rahmen der Datei (siehe [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md)). Die Parameterliste zeigt Layer, Umbau-Status und Beschreibung zusätzlich ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)).

## Wand

- **Haupt-Node:**
  - Achse: Start- und Endpunkt, gerade oder gebogen
  - Neigung (schräge Wand)
  - Höhe
  - Dicke **oder** Aufbau; Baustoff bei direkter Dicke
  - Bezugsseite: links, rechts, Mitte, Schicht (zwischen welchen zwei Schichten), frei (Abstand ab linker Kante)
  - Bezugsgeschoss mit Versatz, optional oberes Geschoss mit Versatz
- **Werkzeugspezifisch im Haupt-Node:**
  - **Schichten:** aus dem Aufbau. Pro Schicht Baustoff, Dicke, Schichtart (Kern, andere Schicht, Endbearbeitung) und ein eigener Ausgang, damit man eine Schicht mit Nodes umgestalten kann
  - **Anschluss/Ecke:** verknüpfte Wände, Art L, T, X. Die Form wird berechnet; die Schichten verschneiden sich nach der Baustoff-Priorität
  - **Öffnung:** Fenster und Türen dieser Wand, keine eigenen Eingaben. Das Loch wird berechnet
- **Optional:** (Sockel: Höhe, Vor- oder Rücksprung, Baustoff), (Attika/Krone: Höhe, Dicke, Überstand, Baustoff der Abdeckung). Die Laibungsbekleidung gehört zu Fenster und Tür, nicht zur Wand.
- **Typische einfache Nodes:** Profil, Raster/Array, Extrude, Material, (Unterteilen: Fassadenfelder), (Loft: organische Fassade), (Linie/Kurve: freie Fassadenkontur), (Boolean: eigene Ausschnitte), (Transformieren)

## Decke / Boden

- **Haupt-Node:**
  - Umriss: Polygon mit Bögen
  - Aussparungen: innere Umrisse, nur innerhalb der Decke
  - Kantenwinkel pro Kante des Umrisses und der Aussparungen: senkrecht oder Winkel (seit 02.11.2026)
  - Dicke **oder** Aufbau; Baustoff bei direkter Dicke
  - Bezugsseite: oben, unten, Mitte, Schicht, frei (Abstand ab Oberkante)
  - Bezugsgeschoss + Versatz
  - Funktion: Boden, Decke, Bodenplatte, Flachdach
  - Gefälle: Richtung und Gefälle, für die ganze Decke oder einzelne Schichten; seit 02.11.2026 als Gefällepfeil (Startpunkt mit der Höhe, Richtung, Wert) und mit Teilungslinien für mehrere Gefälleflächen
- **Werkzeugspezifisch im Haupt-Node:** **Schichten** wie bei der Wand
- **Optional** (Ergänzungs-Nodes, M11.2)**:** (Randabschluss/Stirn: Kanten, Höhe, Dicke, Baustoff), (Unterzug: Achse, Breite, Höhe, Baustoff)
- **Typische einfache Nodes:** Boolean, Offset, Extrude, Material, (Unterteilen: Plattenstoß, Felder), (Raster/Array: Rippen, Lattung), (Linie/Kurve: gebogener Rand), (Abrunden/Fase)

## Fenster

**Stand:** Als Parameter des Haupt-Nodes gebaut mit [#331](https://github.com/ghostcrawler24/Formwerk/issues/331) (Lage, Rohbaumaß, Brüstungshöhe, Außenseite), [#333](https://github.com/ghostcrawler24/Formwerk/issues/333) (Einbaufuge, Einbauposition, Rahmen, Verglasung, Fensterbank, leeres Fenster) und [#341](https://github.com/ghostcrawler24/Formwerk/issues/341) (Teilung mit Pfosten, Kämpfern und Feldern mit Öffnungsart und Anschlag, Oberlicht, Fensterband; Feldnamen in [Fenster und Tür › Gebaut in M5](../zeichenwerkzeuge/fenster-tuer.md#gebaut-in-m5)); die Node-Ansicht selbst kommt mit M11.

- **Haupt-Node:**
  - Host-Wand, Abstand der Mitte vom Wandanfang, Breite, Höhe
  - Brüstungshöhe ab Wandunterkante; seit 02.11.2026 Bezug (Wandunterkante, Geschoss, Projektnull) und Anker (Brüstung oder Sturz) wählbar
  - Einbauposition in der Wandtiefe: Bezug außen, innen, Mitte oder Kernschicht + Abstand
  - Einbaufuge (Breite und Höhe sind das Rohbaumaß), Fenstertyp (`typeRef`, optional; seit 02.11.2026)
- **Werkzeugspezifisch im Haupt-Node:**
  - **Rahmen:** Ansichtsbreite (pro Seite, gekoppelt oder entkoppelt), Rahmentiefe, Baustoff
  - **Verglasung:** Glasdicke, Baustoff, 1-, 2- oder 3-fach (nur Info)
  - **Flügel:** Anzahl, pro Flügel Öffnungsart (fest, Dreh, Drehkipp, Kipp) und Anschlag (links/rechts), Flügelrahmen-Breite; seit 02.11.2026 als **Teilung:** Pfosten und Kämpfer mit eigener Breite, Felder frei bemessen, pro Feld Öffnungsart und Anschlag, auch leer (ohne Rahmen und Glas)
  - **Laibung** (seit 02.11.2026): gerade, schräg (Winkel innen/außen), Maueranschlag, schräger Sturz und schräge Brüstung; Umschlag einer Wandschicht bis an den Rahmen
  - **Fensterbank** innen und außen (seit 02.11.2026 im Haupt-Node statt optional, je für sich ein- und ausschaltbar): Ausladung, Dicke, seitlicher Überstand, Baustoff
- **Optional** (Ergänzungs-Nodes, M11.2)**:** (Laibungsbekleidung: Dicke, Baustoff), (Sonnenschutz/Storen: Art, Kastenhöhe, Baustoff), (Sturz: Höhe, Auflagerlänge, Baustoff)
- **Typische einfache Nodes:** Raster/Array (Teilung, Sprossen), Profil (Rahmenquerschnitt), Material, (Boolean: Sonderform der Öffnung), (Linie/Kurve: Rund- oder Bogenfenster), (Objekt: Griff)

## Tür

**Stand:** Als Parameter des Haupt-Nodes gebaut mit [#335](https://github.com/ghostcrawler24/Formwerk/issues/335) (Lage, Rohbaumaß, Schwellenhöhe, Bandseite und Aufschlagseite, Einbau, Türblatt glatt, Blockzarge; Drehrichtung nach DIN und lichtes Maß berechnet; Feldnamen in [Fenster und Tür › Gebaut in M5](../zeichenwerkzeuge/fenster-tuer.md#gebaut-in-m5)); die Node-Ansicht selbst kommt mit M11.

- **Haupt-Node:**
  - Host-Wand, Abstand der Mitte vom Wandanfang, Breite, Höhe
  - Schwellenhöhe; seit 02.11.2026 Bezug Oberkante der Decke darunter (Standard, berechnet), Wandunterkante, Geschoss oder Projektnull, und Anker (Schwelle oder Sturz)
  - Aufschlag: Bandseite (links/rechts) und Aufschlagseite (Wandseite; Außenwand innen/außen, Innenwand Seite A/B)
  - Türart: einflügelige Drehflügeltür (im MVP nur diese); seit 02.11.2026 auch zweiflügelig (M5) und Schiebetür (M5.1)
  - Einbauposition in der Wandtiefe wie beim Fenster
  - Einbaufuge und Türtyp (`typeRef`, optional) wie beim Fenster
- **Werkzeugspezifisch im Haupt-Node:**
  - **Türblatt:** Dicke (Standard 40 mm), Baustoff; seit 02.11.2026 Art (glatt, mit Glasausschnitt, Ganzglas; Füllung mit M5.1), Bodenluft, einfacher Griff
  - **Zarge:** Art (Blockzarge: Ansichtsbreite und Tiefe; Umfassungszarge: Tiefe = Wanddicke), Baustoff
  - **Aufschlag-Symbol (2D):** Öffnungswinkel (Standard 90°), Stift; seit 02.11.2026 Bogen voll, gestrichelt oder aus
- **Optional** (Ergänzungs-Nodes, M11.2)**:** (Oberlicht: Höhe, Kämpferhöhe, Verglasung wie beim Fenster), (Seitenteil: Seite, Breite, Füllung), (Schwelle: Höhe, Tiefe, Baustoff)
- **Typische einfache Nodes:** Objekt (Beschlag), Profil (Zargenquerschnitt), Material, (Raster/Array: Kassetten, Füllungen), (Boolean: Glasausschnitt), (Objekt: Türschließer)

## Treppe

Felder, Standardwerte und Aufteilung der Lauflinie: [Treppe › Feldtabelle](../zeichenwerkzeuge/treppe.md#feldtabelle), gebaut mit [#603](https://github.com/ghostcrawler24/Formwerk/issues/603); das Zeichenwerkzeug mit [#609](https://github.com/ghostcrawler24/Formwerk/issues/609). **Stand:** alle Parameter unten sind mit M6 gebaut, außer der Wahl eines Profils für den Handlauf (mit M11.2; bis dahin ein Rundrohr von 42 mm). Die Nodes selbst kommen mit der Node-Ansicht.

- **Haupt-Node:**
  - Lauflinie: Polylinie; Treppenform gerade, L oder U mit Podest, experimentell gewendelt und Spindel (gebaut mit [#611](https://github.com/ghostcrawler24/Formwerk/issues/611)); bei der Spindel zwei Punkte, Antritt und Mitte, dazu Drehsinn und Drehwinkel
  - Lage der Lauflinie: Mitte, links oder rechts
  - Laufbreite
  - Bezugsgeschoss und oberes Geschoss, je mit Versatz; Gesamthöhe wird berechnet
  - Steigung und Auftritt: über Zielsteigung oder Schrittmaßregel; Anzahl Steigungen wird berechnet, alles überschreibbar
  - Konstruktionsart: massiv (Laufplatte) oder Wangentreppe
- **Werkzeugspezifisch im Haupt-Node:**
  - **Stufe:** Trittstufendicke, Unterschneidung, Setzstufe offen/geschlossen mit Dicke, Baustoff
  - **Podest:** automatisch an jedem Knick; Länge (Standard = Laufbreite), Dicke, Baustoff
  - **Laufplatte** (nur massiv): Dicke, Baustoff
  - **Wange** (nur Wangentreppe): Seite (links, rechts, beide), Höhe, Dicke, Baustoff
  - **2D-Darstellung:** Bruchlinie auf Schnitthöhe, Lauflinie mit Pfeil und Punkt am Antritt, oberer Teil gestrichelt, Stufennummern ja/nein
- **Optional:** (Handlauf: Seite, Höhe, Profil, Abstand zur Wand, Baustoff). **Kein Node schreibt in die Decke** (beschlossen am 23.11.2026): Den Deckenausschnitt über der Treppe zeichnet man in M6 von Hand als [Aussparung](../zeichenwerkzeuge/decke.md#aussparungen-deckenausschnitt) der Decke; mit M20 kommt er als [Durchbruch](../zeichenwerkzeuge/oeffnung.md) bei der Decke mit einem *Element-Verweis* auf die Treppe.
- **Typische einfache Nodes:** Raster/Array (Stufen entlang der Lauflinie), Profil (Stufenquerschnitt), (Linie/Kurve: freie Lauflinie), (Loft: Freiform-Wange), (Abrunden/Fase: Stufenkante)

## Dach

Einzeldachfläche (Grundbaustein); das Mehrflächendach ist experimentell (siehe [Dach](../zeichenwerkzeuge/dach.md)).

- **Haupt-Node:**
  - Umriss wie bei der Decke (beschlossen am 23.11.2026): Polygon mit Bögen (Bulge) in der Draufsicht, mit denselben Befehlen der Pet Palette
  - Bezugslinie (Traufe): Start- und Endpunkt
  - Höhe der Bezugslinie: Bezugsgeschoss + Versatz
  - Neigung in Grad
  - Dicke **oder** Aufbau; Baustoff bei direkter Dicke
  - Bezugsseite: oben, unten, Mitte, Schicht, frei
  - Kantenwinkel je Kante des Umrisses wie bei der Decke (`edgeAngle`); Standard: Ortgang senkrecht, Traufe nach Wahl
  - Aussparungen wie bei der Decke
- **Werkzeugspezifisch im Haupt-Node:**
  - **Schichten** wie bei der Wand
  - **Verschneidung:** verknüpfte Dachflächen, was beim Anpassen fest bleibt (Standard: Traufen); First, Grat und Kehle werden berechnet
- **Optional:** keine im MVP (Entwässerung, Dachfenster und Details am Dachüberstand kommen später)
- **Typische einfache Nodes:** Material, Raster/Array (Lattung, Ziegelreihen), Boolean

## Objekt

- **Haupt-Node:** Datei (Verweis auf das Asset, aus einem Import oder der Bibliothek), Position, Drehung, Skalierung pro Achse, Baustoff-Override, Geschoss. Das Objekt ist ein importiertes Mesh; parametrische Elemente der Bibliothek sind Freiformen.
- **Typische einfache Nodes:** Transformieren, Raster/Array

## Freiform

- **Haupt-Node:** 3D: Position, Geschoss, Drehung, Standard-Baustoff · 2D: die View
- **Einfache Nodes:** alle
- **Vorlagen:** Eine ganze Freiform als Vorlage liegt in der Bibliothek, nicht unter den Node-Vorlagen (beschlossen am 23.11.2026).

## Schraffur (2D)

- **Haupt-Node:** View, Umriss (Polygon mit Bögen, Löcher), Schraffur-Muster (Verweis), Vorder- und Hintergrundstift, Ausrichtung (Ursprung, Drehung), Konturlinie (ja/nein, Stift, Linienart)
- **Typische einfache Nodes:** die, die in 2D Sinn ergeben: Punkt, Linie/Kurve, Polygon, Offset, Raster/Array, Boolean, Transformieren, (Unterteilen)

Die übrigen 2D-Werkzeuge (Linie, Polylinie, Kreis, Bemaßung, Text) haben noch keinen Katalog.

## Zone

Seit 21.10.2026 ([Zone](../zeichenwerkzeuge/zone.md)).

- **Haupt-Node:** Innenpunkt (automatisch) oder Umriss (Polygon mit Bögen), Geschoss, Höhe über Base / Top Storey Reference, Kategorie, Raumstempel (Vorlage, Lage)
- **Berechnet:** Umriss aus den Wänden, Flächen nach SIA 416, Volumen

## Durchbruch

Seit 21.10.2026 ([Durchbruch](../zeichenwerkzeuge/oeffnung.md), bis 23.11.2026 „Öffnung“; M20).

- **Haupt-Node:** Host, weitere geschnittene Bauteile, Umriss (Polygon mit Bögen), Richtung, Tiefe (durchgehend oder fest)
- Ihr Körper geht als *Boolean* (abziehen) in den Graphen des Hosts.

## Gespeichert wird die Zusammensetzung

**Stand:** Beschlossen am 12.10.2026

Nodes gelten nur für die **parametrische Definition des Grundelements**. Gespeichert wird die Zusammensetzung der Nodes, **nie das Ergebnis**.

Beispiel: Eine mehrschichtige Wand, deren Fassadenschicht über *Unterteilen* und *Raster/Array* in einzelne Paneele aufgeteilt wird. Gespeichert sind nur die Nodes der Fassadenschicht mit ihren Parametern (Anzahl, Abstand, Profil …). Die Paneele selbst werden berechnet, nie gespeichert, wie Wandschichten und Öffnungslöcher (siehe [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md#regeln)). Sie sind keine eigenen Bauteile und haben keine eigene ID.

## Einfache Nodes

Jeder Node hat Eingänge, Parameter und einen Ausgang (siehe [Nodes](node-flow-README.md#nodes)).

| Node | Eingang | Parameter | Ausgang |
| --- | --- | --- | --- |
| Punkt | – | X, Y, Z | Punkt |
| Linie/Kurve | Punkte (mind. 2) | Art (gerade, Bogen, Spline), Krümmung (Bulge) oder Radius, geschlossen ja/nein | Kurve |
| Polygon | Punkte (mind. 3) oder geschlossene Kurve | Bogen pro Abschnitt (Bulge, 0 = gerade) | geschlossener Umriss |
| Profil | optional Polygon (eigene Form) | Form (Rechteck, Kreis, eigene), Breite/Höhe bzw. Radius, Bezugspunkt (Mitte, Ecke, frei), Drehung | 2D-Querschnitt |
| Extrude | Profil oder Polygon, optional Pfad | Länge oder „entlang Pfad“, Richtung (senkrecht zum Profil oder Vektor), beidseitig ja/nein | Körper |
| Loft | 2 oder mehr Profile oder Kurven | Übergang (gerade, glatt), geschlossen ja/nein, Ergebnis Körper oder Fläche | Körper oder Fläche |
| Offset | Kurve oder Fläche | Abstand (+ außen, − innen), Ecken (spitz, rund, gefast) | Kurve oder Fläche |
| Raster/Array | Element, optional Kurve | Art (Reihe, Raster, entlang Kurve), Anzahl oder Abstand pro Richtung, Startversatz, an Kurve ausrichten | mehrere Elemente |
| Boolean | Körper A, Körper B (einer oder mehrere) | Operation (vereinigen, abziehen, Schnittmenge; Schnittmenge mit M11) | Körper |
| Transformieren | Element | Verschieben X/Y/Z, Drehen (Winkel und Drehpunkt), Skalieren (Faktor und Bezugspunkt) | Element |
| Objekt (M11) | optional Punkt | eine vorhandene Freiform oder Datei (aus dem Projekt oder der Bibliothek), Position, Drehung, Skalierung, Baustoff-Override | Körper |
| Material | Körper oder Fläche, z. B. selbst gebaute Geometrie | Baustoff (bringt Schnittschraffur und Oberfläche mit), Oberfläche überschreiben (optional), gilt für ganzen Körper oder eine benannte Seite; seit 21.10.2026 Ursprung und Richtung der Textur | Körper oder Fläche mit Baustoff |
| Element-Verweis (seit 21.10.2026, M11) | – | ID eines anderen 3D Object, in einem Feld, das auf `Ref` endet ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)) | dessen berechneter Körper, z. B. als Operator einer [Verschneidung](../zeichenwerkzeuge/verschneidung.md); Zyklen sind ein Validation Error |
| (Unterteilen) | Kurve oder Fläche | Art (gleich oder frei), Anzahl oder Abschnittslänge, bei Flächen pro Richtung | Abschnitte oder Teilflächen |
| (Abrunden/Fase) | Körper und ausgewählte Kanten | Art (Abrunden oder Fase), Radius bzw. Fasenbreite | Körper |
