# Zeichenwerkzeuge

In Formwerk ist jedes Werkzeug ein **Objekttyp** im Projektformat. Ein Werkzeug erzeugt eine Datei, die das Bauteil über **Parameter** beschreibt, nicht als fertigen 3D-Körper. Körper, Schichten, Öffnungslöcher und Planlinien werden daraus berechnet.

Weil jedes Werkzeug parametrisch ist, steht hinter jedem Bauteil ein **Graph aus Nodes**. Für den Normalgebrauch reichen die Werkzeug-Einstellungen; wer tiefer eingreifen will, öffnet die [Node-Ansicht](../node-flow/README.md#node-ansicht-eines-bauteils) des Bauteils.

Die Stand-Angaben sind in der [Übersicht](../README.md#stand-begriffe) erklärt.

## 3D-Werkzeuge

| Werkzeug | `type` | Rolle | Stand | Details |
| --- | --- | --- | --- | --- |
| Wand | `wall` | Block | Prototyp | [wand.md](wand.md) |
| Fenster | `window` | Subblock (in Wand) | Prototyp | [fenster-tuer.md](fenster-tuer.md) |
| Tür | `door` | Subblock (in Wand) | Prototyp | [fenster-tuer.md](fenster-tuer.md) |
| Decke / Boden | `slab` | Block | Prototyp (vereinfacht) | [decke.md](decke.md) |
| Stütze | `column` | Block | Prototyp (vereinfacht) | [stuetze-balken.md](stuetze-balken.md) |
| Balken | `beam` | Block | Prototyp (vereinfacht) | [stuetze-balken.md](stuetze-balken.md) |
| Objekt (Grundkörper oder Import) | `genericObject` | Block | Prototyp | [objekt.md](objekt.md) |
| Dach, Dachfenster, Treppe, Geländer, Vorhangfassade, Haustechnik, Räume | – | – | Später | [zurueckgestellt.md](zurueckgestellt.md) |

**Block** = steht für sich allein (Wand). **Subblock** = existiert nur in einem Block (Fenster in Wand). Für jedes Werkzeug gibt es im alten Repo unter [`dokumentation/cadagent/tools/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/dokumentation/cadagent/tools/) eine Datei, **alle sind leer**: Dort steht nur die Werkzeugliste. Die eigentliche Beschreibung steckt in den ADRs.

## 2D und Einstellungen

| Thema | Details |
| --- | --- |
| Bemaßung, Text, Linie, Schraffur; Views und View Overrides | [2d-annotationen.md](2d-annotationen.md) |
| Layer, Materialien, Aufbauten, Stifte, Schraffuren, Profile, Einheiten | [cad-attribute.md](cad-attribute.md) |

## Siehe auch

- [Aufbau einer Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md): die gemeinsamen Felder aller Werkzeuge
- [UI: Werkzeugleiste und Tastenkürzel](../ui/README.md#tastenkürzel)
