# Zeichenwerkzeuge

In Formwerk ist jedes Werkzeug ein **Objekttyp** im Projektformat. Ein Werkzeug erzeugt eine Datei, die das Bauteil über **Parameter** beschreibt, nicht als fertigen 3D-Körper. Körper, Schichten, Öffnungslöcher und Planlinien werden daraus berechnet.

Weil jedes Werkzeug parametrisch ist, steht hinter jedem Bauteil ein **Graph aus Nodes**, bei 2D-Elementen ein einfacherer als bei 3D-Bauteilen. Die Werkzeug-Einstellungen bilden den **Haupt-Node**. Für den Normalgebrauch reichen sie; wer tiefer eingreifen will, öffnet die [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils) des Bauteils. Welche Nodes zu welchem Werkzeug gehören: [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md).

Die Stand-Angaben sind in der [Übersicht](../Documentation-README.md#stand-begriffe) erklärt.

## 3D-Werkzeuge

**Umfang im MVP** (beschlossen am 12.10.2026): Alle Werkzeuge der Tabelle gehören ins MVP. Die **Priorität** legt nur die Reihenfolge fest, in der sie gebaut werden: zuerst die mit Priorität 1.

| Werkzeug | `type` | Rolle | Priorität | Stand | Details |
| --- | --- | --- | --- | --- | --- |
| Wand | `wall` | Block | 1 | Prototyp | [wand.md](wand.md) |
| Decke / Boden | `slab` | Block | 1 | Prototyp (vereinfacht) | [decke.md](decke.md) |
| Fenster | `window` | Subblock (in Wand) | 1 | Prototyp | [fenster-tuer.md](fenster-tuer.md) |
| Tür | `door` | Subblock (in Wand) | 1 | Prototyp | [fenster-tuer.md](fenster-tuer.md) |
| Treppe | – | Block | 1 | Beschlossen, Parameter offen | [treppe.md](treppe.md) |
| Freiform | `freeform` | Block | 2 | Beschlossen | [freiform.md](freiform.md) |
| Dach | – | Block | 2 | Beschlossen, Parameter offen | [zurueckgestellt.md](zurueckgestellt.md#jetzt-im-mvp) |
| Stütze (Säule) | `column` | Block | 2 | Prototyp (vereinfacht) | [stuetze-balken.md](stuetze-balken.md) |
| Balken | `beam` | Block | 2 | Prototyp (vereinfacht) | [stuetze-balken.md](stuetze-balken.md) |
| Geländer | – | Block | 2 | Beschlossen, Parameter offen | [zurueckgestellt.md](zurueckgestellt.md#jetzt-im-mvp) |
| Objekt (Bibliothek, Import) | `genericObject` | Block | 2 | Prototyp | [objekt.md](objekt.md) |
| Dachfenster, Vorhangfassade, Haustechnik, Räume | – | – | – | Später | [zurueckgestellt.md](zurueckgestellt.md) |

**Block** = steht für sich allein (Wand). **Subblock** = existiert nur in einem Block (Fenster in Wand). Für jedes Werkzeug gibt es im alten Repo unter [`dokumentation/cadagent/tools/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/tools/) eine Datei, **alle sind leer**: Dort steht nur die Werkzeugliste. Die eigentliche Beschreibung steckt in den ADRs.

## 2D und Einstellungen

| Thema | Details |
| --- | --- |
| Linie, Polylinie, Kreis, Schraffur, Bemaßung, Text, Freiform (2D); Views und View Overrides | [2d-annotationen.md](2d-annotationen.md) |
| Layer, Materialien, Aufbauten, Stifte, Schraffuren, Profile, Einheiten | [cad-attribute.md](cad-attribute.md) |

## Siehe auch

- [Aufbau einer Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md): die gemeinsamen Felder aller Werkzeuge
- [UI: Werkzeugleiste und Tastenkürzel](../ui/ui-README.md#tastenkürzel)
