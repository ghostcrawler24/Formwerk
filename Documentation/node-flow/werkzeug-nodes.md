# Nodes der Werkzeuge

**Stand:** Beschlossen am 12.10.2026 für das MVP, nicht gebaut. Die Liste der Nodes ist ein erster Katalog und wächst nach und nach (siehe [Umfang im MVP](node-flow-README.md#umfang-im-mvp)).

Jedes Werkzeug hat einen **Haupt-Node** mit seinen Parametern (= Werkzeug-Einstellungen). **Werkzeugspezifische Nodes** (\*), die das Element grundlegend definieren, gehören **zum Haupt-Node** und sind Teil der `parameters` (beschlossen am 12.10.2026). Außen hängen die **Ergänzungs-Nodes**: einfache Nodes, die für alle Werkzeuge und freien Formen gleich sind, und werkzeugspezifische Nodes, auf die das Element verzichten kann. Einträge in Klammern sind optional, also mögliche Erweiterungen.

Die Werkzeuge stehen in der Reihenfolge ihrer Priorität. Details zu den Parametern: [Zeichenwerkzeuge](../zeichenwerkzeuge/zeichenwerkzeuge-README.md).

## Wand

- **Haupt-Node:** Achse (Start- und Endpunkt), Höhe, Dicke oder Aufbau, Bezugsseite (links, rechts, Mitte, Schicht, frei), Bezugsgeschoss, optional oberes Geschoss, Schichten\*, Anschluss/Ecke\*, Öffnung\*
- **Ergänzungs-Nodes:** Profil, Raster/Array, Extrude, Material
- **Optional:** (Sockel\*), (Laibung\*), (Attika/Krone\*), (Unterteilen: Fassadenfelder), (Loft: organische Fassade), (Linie/Kurve: freie Fassadenkontur), (Boolean: eigene Ausschnitte), (Transformieren)

## Decke / Boden

- **Haupt-Node:** Umriss (Polygon), Aussparungen (innere Umrisse), Dicke oder Aufbau, Bezugsseite (oben, unten, Mitte, Schicht, frei), Geschoss/Höhe, Schichten\*
- **Ergänzungs-Nodes:** Boolean, Offset, Extrude, Material
- **Optional:** (Gefälle\*), (Randabschluss/Stirn\*), (Unterzug\*), (Unterteilen: Plattenstoß, Felder), (Raster/Array: Rippen, Lattung), (Linie/Kurve: gebogener Rand), (Abrunden/Fase)

## Fenster

- **Haupt-Node:** Host-Wand, Abstand der Mitte vom Wandanfang, Breite, Höhe, Brüstungshöhe, Rahmen\*, Verglasung\*
- **Ergänzungs-Nodes:** Fensterbank\*, Raster/Array (Teilung, Sprossen), Profil (Rahmenquerschnitt), Material
- **Optional:** (Laibung\*), (Sonnenschutz/Storen\*), (Öffnungsart/Flügel\*), (Sturz\*), (Boolean: Sonderform der Öffnung), (Linie/Kurve: Rund- oder Bogenfenster), (Objekt: Griff)

## Tür

- **Haupt-Node:** Host-Wand, Abstand der Mitte vom Wandanfang, Breite, Höhe, Schwellenhöhe, Aufschlagrichtung, Flügelanzahl, Türblatt\*, Zarge\*, Aufschlag-Symbol (2D)\*
- **Ergänzungs-Nodes:** Objekt (Beschlag), Profil (Zargenquerschnitt), Material
- **Optional:** (Oberlicht\*), (Seitenteil\*), (Schwelle\*), (Raster/Array: Kassetten, Füllungen), (Boolean: Glasausschnitt), (Objekt: Türschließer)

## Treppe

Vorschlag, die Parameter der Treppe sind noch nicht festgelegt (siehe [Treppe](../zeichenwerkzeuge/treppe.md)).

- **Haupt-Node:** Geschoss unten/oben, Lauflinie, Laufbreite, Steigung/Auftritt, Treppentyp (gerade, L, U, Wendel), Stufe\*, Podest\*, Wange/Holm\*
- **Ergänzungs-Nodes:** Raster/Array (Stufen entlang der Lauflinie), Profil (Stufenquerschnitt), Material
- **Optional:** (Geländer\*), (Handlauf\*), (Setzstufe\*), (Linie/Kurve: freie Lauflinie), (Unterteilen: Stufenverteilung), (Extrude: Stufenkörper), (Loft: Wendel- oder Freiformwange), (Abrunden/Fase: Stufenkante)

## Gespeichert wird die Zusammensetzung

**Stand:** Beschlossen am 12.10.2026

Nodes gelten nur für die **parametrische Definition des Grundelements**. Gespeichert wird die Zusammensetzung der Nodes, **nie das Ergebnis**.

Beispiel: Eine mehrschichtige Wand, deren Fassadenschicht über *Unterteilen* und *Raster/Array* in einzelne Paneele aufgeteilt wird. Gespeichert sind nur die Nodes der Fassadenschicht mit ihren Parametern (Anzahl, Abstand, Profil …). Die Paneele selbst werden berechnet und liegen nur im `.cache/`, wie Wandschichten und Öffnungslöcher (siehe [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md#regeln)). Sie sind keine eigenen Bauteile und haben keine eigene ID.

## Einfache Nodes

| Node | Was er tut |
| --- | --- |
| Punkt | Setzt eine Koordinate; Grundlage für Linien, Kurven und Positionen |
| Linie/Kurve | Verbindet Punkte gerade oder gekrümmt, z. B. als Achse, Lauflinie oder Pfad |
| Polygon | Geschlossener Umriss aus Punkten, z. B. für Flächen oder Aussparungen |
| Profil | 2D-Querschnitt (Rechteck, Kreis, eigene Form), der extrudiert oder entlang eines Pfads geführt wird |
| Extrude | Zieht ein Profil oder Polygon um eine Länge oder entlang eines Pfads zu einem Körper |
| Loft | Erzeugt einen Körper oder eine Fläche zwischen mehreren Profilen oder Kurven, z. B. für organische Formen |
| Offset | Verschiebt eine Kurve oder Fläche parallel um einen Abstand nach innen oder außen |
| Raster/Array | Vervielfältigt ein Element in Reihe, Raster oder entlang einer Kurve, mit Anzahl oder Abstand |
| Boolean | Vereinigt Körper oder zieht einen von einem anderen ab, z. B. für Aussparungen |
| Transformieren | Verschiebt, dreht oder skaliert ein Element |
| Objekt | Setzt ein Bibliotheksobjekt ein, z. B. einen Beschlag (siehe [Objekt](../zeichenwerkzeuge/objekt.md)) |
| Material | Weist einer Fläche oder einem Körper Material und Textur zu |
| (Unterteilen) | Teilt eine Kurve oder Fläche in gleiche oder freie Abschnitte, z. B. Fassadenfelder oder Stufen |
| (Abrunden/Fase) | Rundet Kanten ab oder schrägt sie an |

## Offen

- **Dach, Stütze, Balken, Geländer, Freiform und die 2D-Werkzeuge** haben noch keinen Node-Katalog.
