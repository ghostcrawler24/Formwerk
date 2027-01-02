# Zeichenwerkzeuge

In Formwerk ist jedes Werkzeug ein **Objekttyp** im Projektformat. Ein Werkzeug erzeugt eine Datei, die das Bauteil über **Parameter** beschreibt, nicht als fertigen 3D-Körper. Körper, Schichten, Öffnungslöcher und Planlinien werden daraus berechnet.

Weil jedes Werkzeug parametrisch ist, steht hinter jedem Bauteil ein **Graph aus Nodes**, bei 2D-Elementen ein einfacherer als bei 3D-Bauteilen. Die Werkzeug-Einstellungen bilden den **Haupt-Node**. Für den Normalgebrauch reichen sie; wer tiefer eingreifen will, öffnet die [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils) des Bauteils. Welche Nodes und Parameter zu welchem Werkzeug gehören: [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md).

Die Stand-Angaben sind in der [Übersicht](../Documentation-README.md#stand-begriffe) erklärt.

## Bedienung

### Welche Werkzeuge gibt es
<!-- Stichwörter: Werkzeugleiste, Funktionen, Bauteile, Überblick -->
Im Grundriss ist immer genau ein Werkzeug aktiv: **Auswahl** (Taste Q), **Wand** (W), **Decke** (F), **Fenster** (N), **Tür** (D), **Treppe** (T), **Messen** (M) und **Markierungsbereich** (ohne Taste). Ein Klick auf den Knopf in der Werkzeugleiste oder die Taste schaltet es ein, Escape führt Schritt für Schritt zurück zur Auswahl. Fenster und Tür sitzen immer in einer Wand. Andere Bauteile wie Dach oder Stütze lassen sich noch nicht zeichnen.

## 3D-Werkzeuge

**Umfang im MVP** (beschlossen am 12.10.2026, angepasst am 13.10.2026): Die Werkzeuge mit Priorität gehören ins MVP. Die **Priorität** legt nur die Reihenfolge fest, in der sie gebaut werden: zuerst die mit Priorität 1.

| Werkzeug | `type` | Rolle | Priorität | Stand | Details |
| --- | --- | --- | --- | --- | --- |
| Wand | `wall` | Block | 1 | Gebaut (gerade Wand, M1) | [wand.md](wand.md) |
| Decke / Boden, mit Aussparungen | `slab` | Block | 1 | Gebaut (M5, KI seit M5.1); Ergänzungs-Nodes mit M11.2 | [decke.md](decke.md) |
| Fenster | `window` | Subblock (in Wand) | 1 | Gebaut (M5, Formen und KI seit M5.1); Ergänzungs-Nodes mit M11.2 | [fenster-tuer.md](fenster-tuer.md) |
| Tür | `door` | Subblock (in Wand) | 1 | Gebaut (M5, Formen und KI seit M5.1); Ergänzungs-Nodes mit M11.2 | [fenster-tuer.md](fenster-tuer.md) |
| Gefördertes Detail (kein Werkzeug) | `part` | Subblock (in Fenster oder Tür) | 1 | Gebaut (M7, [#572](https://github.com/ghostcrawler24/Formwerk/issues/572)): fördern, zurücknehmen, bearbeiten, auch mit der KI | [detail.md](detail.md) |
| Treppe | `stair` | Block | 1 | Massive Treppe und Wangentreppe mit Podesten und Handlauf, Grundriss und Werkzeug gebaut (M6, [#609](https://github.com/ghostcrawler24/Formwerk/issues/609)); Lauflinie bearbeiten ([#610](https://github.com/ghostcrawler24/Formwerk/issues/610)); gewendelte Stufen und Spindeltreppe experimentell ([#611](https://github.com/ghostcrawler24/Formwerk/issues/611)) | [treppe.md](treppe.md) |
| Freiform | `freeform` | Block oder Subblock (in jedem Bauteil) | 2 | Bauteilart mit Quader gebaut (M5.3), Nodes und Werkzeug mit M11 ([ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)) | [freiform.md](freiform.md) |
| Dach | – | Block | 2 | Beschlossen, kommt mit M12 | [dach.md](dach.md) |
| Objekt (importiertes Mesh, Bibliothek) | `genericObject` | Block oder Subblock (in jedem Bauteil) | 2 | Prototyp; Node *Objekt* mit M11, Werkzeug und Bibliothek mit M12 | [objekt.md](objekt.md) |
| Zone / Raum | `zone` | Block | 3 | Beschlossen am 21.10.2026, kommt mit M19 | [zone.md](zone.md) |
| Durchbruch (bis 23.11.2026 „Öffnung“) | `penetration` | Subblock (in Wand, Decke, Dach) | 3 | Beschlossen am 21.10.2026, kommt mit M20 | [oeffnung.md](oeffnung.md) |
| Verschneidung (kein Bauteil, Beziehung) | – | – | 3 | Beschlossen am 21.10.2026; Element-Verweis und Schnittmenge mit M11, Werkzeug mit M20 | [verschneidung.md](verschneidung.md) |
| Stütze, Balken | `column`, `beam` | Block | – | **Später** (seit 13.10.2026, bestätigt am 21.10.2026); nicht im Kernel | [stuetze-balken.md](stuetze-balken.md) |
| Geländer, Dachfenster, Vorhangfassade, Gelände, Haustechnik | – | – | – | Später | [zurueckgestellt.md](zurueckgestellt.md) |

**Priorität 3** (seit 21.10.2026, [Archicad-Kernfunktionen](../archicad-funktionen.md)): im MVP, gebaut nach Priorität 1 und 2. `type` der Zone ist ein Vorschlag, fest wird er im Spec; der Durchbruch heißt `penetration` (beschlossen am 23.11.2026). „Öffnung“ ist der Oberbegriff für Fenster und Tür.

## Gemeinsam für alle 3D-Bauteile

**Stand:** Beschlossen am 21.10.2026; gebaut ist der Umbau-Status (M5), das Übrige nicht. Felder am Rahmen jeder Bauteil-Datei (siehe [Aufbau einer Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md)):

- **Umbau-Status** (F2): Bestand, Abbruch oder Neu (Standard Neu). Die Saved View filtert und färbt danach (siehe [Pläne](../plaene/plaene-README.md#darstellung-nach-archicad)). Ein **eigener Zustand, keine Ebene**: unabhängig vom Layer, ein Bauteil auf jedem Layer kann jeden Status haben (präzisiert am 23.10.2026). **Gebaut in M5 mit [#319](https://github.com/ghostcrawler24/Formwerk/issues/319):** das Feld `renovationStatus` am Rahmen jeder Bauteil-Datei (`existing`, `demolish`, `new`; fehlt = Neu, Neu wird nie geschrieben, siehe [Aufbau einer Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md)), der Parameter *Umbau-Status* in der Parameterliste jeder Bauteilart (Einstellungsdialog, Infobox der Wand, Werkzeug-Voreinstellung der Wand) und das Kriterium `renovationStatus` in *Suchen & Auswählen* und in den Kriterien-Sets. Decke, Fenster und Tür bekommen ihn über denselben gemeinsamen Teil der Parameterliste, wenn sie gebaut sind. **Darstellung gebaut mit [#326](https://github.com/ghostcrawler24/Formwerk/issues/326):** der **Umbau-Filter** am Grundriss blendet Bauteile nach ihrem Status aus, in 2D und mit eigener Wahl in 3D, und sie sind nicht wählbar, wie Bauteile auf ausgeblendeten Layern; er ist unabhängig von den Layern, gilt je View, und eine Saved View speichert ihn ([#593](https://github.com/ghostcrawler24/Formwerk/issues/593)); in die Bauteile wird nichts geschrieben. **Farben gebaut mit [#327](https://github.com/ghostcrawler24/Formwerk/issues/327):** das mitgelieferte Stiftset „Umbau“ zeichnet jedes Bauteil im Grundriss in der Farbe seines Status (Neu rot, Abbruch gelb, Bestand schwarz), siehe [Stiftsets](cad-attribute.md#stiftsets). Stift, Farbe und Linientyp je Status legt seit [#587](https://github.com/ghostcrawler24/Formwerk/issues/587) der [Umbau-Filter](cad-attribute.md#umbau-filter) fest.
- **Darstellen auf Geschossen** (F3): nur Heimatgeschoss (Standard), eins darüber, eins darunter, alle relevanten, alle.
- **Eigenschaften, Klassifizierung, Nummer** (I1–I4, siehe [BIM-Daten](../bim-daten/bim-daten-README.md)).
- **Oberfläche pro Seite** (OF1) bei Bauteilen mit Fläche (siehe [Oberfläche](cad-attribute.md#oberfläche)).

## Geometriemethoden und Gravitation

**Stand:** Beschlossen am 21.10.2026 (B11, B12). Die Geometriemethoden sind für die Wand (M3.3, M3.5) und die Decke samt Aussparungen (M5) gebaut; Dach, Zone und Durchbruch bekommen sie mit ihren Werkzeugen. Die Gravitation ist nicht gebaut.

- **Geometriemethoden wie in Archicad:** Decke, Dach, Zone und Durchbruch: Polygon (mit Bögen), Rechteck, gedrehtes Rechteck, die Decke und ihre Aussparungen dazu den Kreis (bestätigt am 02.11.2026, siehe [Decke](decke.md)); Wand dazu einzelne Wand, **Polywand** und drei Bogenarten (Mitte und Radius, drei Punkte, tangential). Gewählt wird über Kästchen am Zeiger beim Zeichnen und in der Infobox (siehe [UI](../ui/ui-README.md#bearbeiten-nach-archicad)); seit 22.10.2026 (M3.5) die Methode nur in der Infobox und am Zeiger ab dem ersten Punkt die Segmentart, gerade oder Bogen (siehe [UI](../ui/ui-README.md#m35-zeichnen-und-shell)). Die Methode ist nur eine Eingabehilfe: Gespeichert wird immer dasselbe Format (Achse bzw. Umriss mit Bögen als Bulge), die Methode selbst nicht.
- **Gravitation:** Ein Schalter in der Leiste (aus / auf Decke / auf Dach, auf Gelände erst mit dem Gelände) setzt beim Platzieren von Objekten, Freiformen und Zonen die Höhe auf die Oberseite der Decke bzw. des Dachs unter dem Zeiger. Gespeichert wird der berechnete Versatz zum Geschoss; eine spätere Änderung der Decke verschiebt das Element nicht.

**Block** = steht für sich allein (Wand). **Subblock** = existiert nur in seinem Host (Fenster in Wand); der Host ist ein Block oder selbst ein Subblock, beliebig tief ([ADR 0022](../../docs/adr/0022-verschachtelung-und-promotion.md)). Für jedes Werkzeug gibt es im alten Repo unter [`dokumentation/cadagent/tools/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/tools/) eine Datei, **alle sind leer**: Dort steht nur die Werkzeugliste. Die eigentliche Beschreibung steckt in den ADRs.

## Verknüpfung

**Stand:** Beschlossen am 14.10.2026. Für die Wand gebaut in M2 ([#51](https://github.com/ghostcrawler24/Formwerk/issues/51)): gespeichert in `references.connections` beider Wände, geprüft vom Kernel, Fangen beim Zeichnen mit 10 px Fangradius, Lösen beim Verschieben ohne den Partner, Entfernen beim Partner beim Löschen (siehe [Wand](wand.md), *Ecken und Anschlüsse*); „Ecken zusammenfügen“ ([#55](https://github.com/ghostcrawler24/Formwerk/issues/55)); bei *Ecke verschieben* wandern die verknüpften Enden mit, die Verknüpfung bleibt, und das Ziel rastet mit demselben Fangradius ein und verknüpft sich dort ([#54](https://github.com/ghostcrawler24/Formwerk/issues/54), siehe [Wand](wand.md#ecke-verschieben)); bei *Wand teilen* sind die beiden Hälften am neuen Punkt verknüpft, die Verknüpfungen des alten Endes gehen auf die neue Wand über, und das Ziel rastet ebenso ein ([#59](https://github.com/ghostcrawler24/Formwerk/issues/59), siehe [Wand](wand.md#wand-teilen)). Seit M3 auch **T-Anschlüsse** (Ende an Körper, [#72](https://github.com/ghostcrawler24/Formwerk/issues/72)): gespeichert mit `end: "body"` beim stoßenden Ende und in `references.connections.body` der durchlaufenden Wand, geprüft (Ende auf der Bezugslinie echt zwischen den Enden), Fangen auf die Bezugslinie beim Zeichnen und bei *Ecke verschieben* (10 px), Lösen beim Verschieben ohne den Partner und wenn das Ende die Bezugslinie verlässt, Entfernen beim Löschen, Weitergeben bei *Wand teilen*, Verschneidung nach Priorität. Die Polywand verknüpft ihre Stücke. Noch nicht gebaut: Verkürzen löst, X-Anschlüsse, die Option zum Abschalten, was pro Verknüpfung fest bleibt, und die übrigen Werkzeuge.

Elemente werden bei **allen Werkzeugen gleich** verknüpft, wie in ArchiCAD:

- **In einem Zug gezeichnet** (z. B. eine Polywand): Die Elemente sind direkt verknüpft.
- **Einzeln gezeichnet:** Sie werden verknüpft, sobald man nahe an den Anschlusspunkt kommt (Fangen).
- **Wegziehen oder Verkürzen** löst die Verknüpfung.
- Das ist der **Standard** und lässt sich als **Option umstellen**.
- **Was beim Anpassen fest bleibt**, ist pro Verknüpfung umstellbar, z. B. bei verknüpften Dachflächen die Traufen (siehe [Dach](dach.md#verknüpfte-dachflächen)).
- Verknüpft werden die Haupt-Nodes der Elemente (siehe [Node-Flow](../node-flow/node-flow-README.md#regeln)). Gespeichert wird, **welche** Elemente verknüpft sind; die Form des Anschlusses wird berechnet.

## 2D und Einstellungen

Alle 2D-Werkzeuge gehören ins MVP.

| Thema | Details |
| --- | --- |
| Linie, Polylinie, Kreis, Schraffur, Bemaßung, Text, Freiform (2D); Views und View Overrides | [2d-annotationen.md](2d-annotationen.md) |
| Layer, Baustoffe, Oberflächen, Schraffur-Muster, Aufbauten, Stifte, Profile, Einheiten | [cad-attribute.md](cad-attribute.md) |

## Siehe auch

- [Aufbau einer Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md): die gemeinsamen Felder aller Werkzeuge
- [UI: Werkzeugleiste und Tastenkürzel](../ui/ui-README.md#tastenkürzel)
