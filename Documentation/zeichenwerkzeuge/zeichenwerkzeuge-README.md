# Zeichenwerkzeuge

In Formwerk ist jedes Werkzeug ein **Objekttyp** im Projektformat. Ein Werkzeug erzeugt eine Datei, die das Bauteil über **Parameter** beschreibt, nicht als fertigen 3D-Körper. Körper, Schichten, Öffnungslöcher und Planlinien werden daraus berechnet.

Weil jedes Werkzeug parametrisch ist, steht hinter jedem Bauteil ein **Graph aus Nodes**, bei 2D-Elementen ein einfacherer als bei 3D-Bauteilen. Die Werkzeug-Einstellungen bilden den **Haupt-Node**. Für den Normalgebrauch reichen sie; wer tiefer eingreifen will, öffnet die [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils) des Bauteils. Welche Nodes und Parameter zu welchem Werkzeug gehören: [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md).

Die Stand-Angaben sind in der [Übersicht](../Documentation-README.md#stand-begriffe) erklärt.

## 3D-Werkzeuge

**Umfang im MVP** (beschlossen am 12.10.2026, angepasst am 13.10.2026): Die Werkzeuge mit Priorität gehören ins MVP. Die **Priorität** legt nur die Reihenfolge fest, in der sie gebaut werden: zuerst die mit Priorität 1.

| Werkzeug | `type` | Rolle | Priorität | Stand | Details |
| --- | --- | --- | --- | --- | --- |
| Wand | `wall` | Block | 1 | Gebaut (gerade Wand, M1) | [wand.md](wand.md) |
| Decke / Boden, mit Aussparungen | `slab` | Block | 1 | Prototyp (vereinfacht) | [decke.md](decke.md) |
| Fenster | `window` | Subblock (in Wand) | 1 | Prototyp | [fenster-tuer.md](fenster-tuer.md) |
| Tür | `door` | Subblock (in Wand) | 1 | Prototyp | [fenster-tuer.md](fenster-tuer.md) |
| Treppe | – | Block | 1 | Beschlossen | [treppe.md](treppe.md) |
| Freiform | `freeform` | Block | 2 | Beschlossen | [freiform.md](freiform.md) |
| Dach | – | Block | 2 | Beschlossen | [dach.md](dach.md) |
| Objekt (Bibliothek, Import) | `genericObject` | Block | 2 | Prototyp | [objekt.md](objekt.md) |
| Stütze, Balken | `column`, `beam` | Block | – | Prototyp, aber **Später** (seit 13.10.2026) | [stuetze-balken.md](stuetze-balken.md) |
| Geländer, Dachfenster, Vorhangfassade, Haustechnik, Räume | – | – | – | Später | [zurueckgestellt.md](zurueckgestellt.md) |

**Block** = steht für sich allein (Wand). **Subblock** = existiert nur in einem Block (Fenster in Wand). Für jedes Werkzeug gibt es im alten Repo unter [`dokumentation/cadagent/tools/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/tools/) eine Datei, **alle sind leer**: Dort steht nur die Werkzeugliste. Die eigentliche Beschreibung steckt in den ADRs.

## Verknüpfung

**Stand:** Beschlossen am 14.10.2026. Für die Wand gebaut in M2 ([#51](https://github.com/ghostcrawler24/Formwerk/issues/51)): gespeichert in `references.connections` beider Wände, geprüft vom Kernel, Fangen beim Zeichnen mit 10 px Fangradius, Lösen beim Verschieben ohne den Partner, Entfernen beim Partner beim Löschen (siehe [Wand](wand.md), *Ecken und Anschlüsse*); „Ecken zusammenfügen“ ([#55](https://github.com/ghostcrawler24/Formwerk/issues/55)); bei *Ecke verschieben* wandern die verknüpften Enden mit, die Verknüpfung bleibt, und das Ziel rastet mit demselben Fangradius ein und verknüpft sich dort ([#54](https://github.com/ghostcrawler24/Formwerk/issues/54), siehe [Wand](wand.md#ecke-verschieben)); bei *Wand teilen* sind die beiden Hälften am neuen Punkt verknüpft, die Verknüpfungen des alten Endes gehen auf die neue Wand über, und das Ziel rastet ebenso ein ([#59](https://github.com/ghostcrawler24/Formwerk/issues/59), siehe [Wand](wand.md#wand-teilen)). Seit M3 auch **T-Anschlüsse** (Ende an Körper, [#72](https://github.com/ghostcrawler24/Formwerk/issues/72)): gespeichert mit `end: "body"` beim stoßenden Ende und in `references.connections.body` der durchlaufenden Wand, geprüft (Ende auf der Bezugslinie echt zwischen den Enden), Fangen auf die Bezugslinie beim Zeichnen und bei *Ecke verschieben* (10 px), Lösen beim Verschieben ohne den Partner und wenn das Ende die Bezugslinie verlässt, Entfernen beim Löschen, Weitergeben bei *Wand teilen*, Verschneidung nach Priorität. Noch nicht gebaut: Verkürzen löst, X-Anschlüsse, die Option zum Abschalten, was pro Verknüpfung fest bleibt, Polywand und die übrigen Werkzeuge.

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
