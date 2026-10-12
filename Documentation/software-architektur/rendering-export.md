# Rendering und Export

**Stand:** Beschlossen am 08.10.2026, nicht gebaut

## Womit gerendert wird

Gerendert wird mit **three.js** in der Webview, im Browser bzw. in der Tauri-Webview. three.js ist eine JavaScript-Bibliothek für Szene, Kamera, Materialien, Licht und Auswahl per Klick. Darunter zeichnet die Grafikkarte über **WebGPU**, mit **WebGL2** als Rückfallebene. „three.js oder WebGPU“ ist also kein Entweder-oder, es sind zwei Schichten.

Die schwere Rechenarbeit liegt in Rust. three.js zeigt nur fertige Geometrie an.

```mermaid
flowchart TD
    json["1. Projektdateien (JSON)<br/>nur Parameter"] --> kernel["2. Project Kernel<br/>prüft"]
    kernel --> geo["3. Geometry-Crate (Rust)<br/>berechnet Meshes und Planlinien → .cache"]
    geo -->|"4. Tauri IPC: Binärdaten<br/>Eckpunkte, Dreiecke, Linien, IDs"| vp["5. Viewport (three.js)<br/>baut Szene"]
    vp --> gpu["6. WebGPU / WebGL2<br/>zeichnet aufs canvas"]
    vp -->|"7. Klick → Bauteil-ID"| ui["UI schickt Absicht ans Backend"]
```

## Viewport als abgeschlossene Komponente

Der Renderer läuft technisch in der UI: three.js hängt ein `<canvas>` in den Viewport-Bereich der Seite. Damit die UI und die Engine trotzdem getrennt bleiben, ist der Viewport eine **abgeschlossene Komponente** mit kleiner Schnittstelle:

```
Backend ──(Anzeige-Daten)──► Viewport.setScene(...)
Viewport ──(Klick auf Bauteil)──► onPick("wall-001") ──► UI ──► Absicht ans Backend
```

- Die übrige UI weiß nicht, welche Engine im Viewport zeichnet.
- Die Engine kennt nur Anzeige-Daten und IDs, keine Projektlogik und keinen UI-Zustand.
- Das Backend schickt Daten, keine three.js-Objekte.

So lässt sich die Engine austauschen, ohne die restliche UI anzufassen. Weil three.js überall im Browser läuft, funktioniert derselbe Viewport auf Desktop, Web und iPad (siehe [Plattformen](plattformen.md)).

## Drei Ebenen für den Export

Gespeichert werden nur Parameter und Bedeutung (siehe [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md)). Jedes Format wird daraus neu erzeugt.

```
Ebene 1  Projektmodell (JSON)          einzige Wahrheit: Parameter + Bedeutung
            │  Geometry-Crate berechnet
Ebene 2  Neutrales Zwischenmodell      abgeleitet, im .cache
            ├─ Bedeutung: Bauteilbaum, IDs, Klassen, Layer, Materialien, Stifte
            ├─ Exakte Geometrie: Volumenkörper (B-Rep, später OpenCascade)
            ├─ Meshes: Dreiecke für Anzeige und 3D-Formate
            └─ 2D-Plangeometrie pro View: Linien, Schraffuren, Bemaßung
            │
Ebene 3  Exporter, je ein Crate mit  trait Exporter
```

| Format | Nutzt aus Ebene 2 | Hinweis |
| --- | --- | --- |
| **IFC (BIM)** | Bedeutung + exakte Geometrie | Zuordnungstabelle Formwerk-Typ → IFC-Klasse (`wall` → `IfcWall`) |
| **DXF** | 2D-Plangeometrie, Layer, Stifte | Offenes Format |
| **DWG** | wie DXF | Proprietär; sauber nur mit der kostenpflichtigen Bibliothek der Open Design Alliance |
| **STEP** | Exakte Geometrie | Über OpenCascade |
| **glTF, USD, FBX, OBJ** | Meshes + Materialien | **Weg zu Unreal Engine 5**, das glTF, FBX und USD direkt importiert |

### Regeln

1. **Stabile IDs gehen in jeden Export mit** (IFC-GlobalId, glTF-`extras`, DWG-XData). Nur so kann ein Zielprogramm später aktualisieren statt neu importieren.
2. **Einheiten sind im Modell eindeutig festgelegt.** Gespeichert wird in Metern; was der Nutzer sieht, ist frei einstellbar (siehe [Einheiten](../zeichenwerkzeuge/cad-attribute.md#einheiten)).
3. **Achsen und Einheiten des Zielformats rechnet nur der Exporter um.** Unreal arbeitet z. B. mit Z nach oben und Zentimetern, glTF mit Y nach oben und Metern. Das Modell bleibt neutral.
4. **Layer, Materialien und Stifte sind feste Felder**, keine Freitexte (siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)). Ohne sie gibt es kein sauberes IFC oder DWG.
5. **Export ist eine Einbahnstraße** und nie ein zweites Speichern.

| Formwerk | DWG / DXF | IFC | glTF / USD |
| --- | --- | --- | --- |
| Layer | Layer | Layer-Zuordnung | Knoten-Gruppe |
| Stift | Linienstärke + Farbe | – | – |
| Material | – | `IfcMaterial` | Material |

## Import

Fremddateien kommen **zuerst als Asset** ins Projekt: Sie liegen unter `assets/<asset-id>/` und werden mit committet. Umwandlungen für die Anzeige sind abgeleitete Caches (ADR [0087](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0087-mvp-imported-assets-are-committed-project-data.md)–[0092](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0092-mvp-imported-asset-conversions-are-derived-caches.md), siehe [Objekt](../zeichenwerkzeuge/objekt.md)).

Danach werden die Elemente **in das Textformat umgewandelt** und, wo möglich, über den Node-Flow parametrisiert. Was keinem Werkzeug entspricht, wird eine [Freiform](../zeichenwerkzeuge/freiform.md). Im MVP werden **DWG, DXF, IFC und OBJ** umgewandelt. Das ist seit dem 12.10.2026 Teil des MVP (siehe [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md#import)); bisher war es ein späterer Schritt. Import bleibt deutlich schwerer als Export, deshalb gilt „wo möglich“.

## Unreal Engine 5

Unreal ist **kein Viewport-Renderer** für Formwerk, sondern **später eine externe Option für Präsentationen**, angebunden über ein austauschbares Dateiformat (glTF, USD oder FBX). Als Arbeits-Viewport passt es nicht: Es kann nicht in die Webview zeichnen, bietet keine CAD-Darstellung (Pläne, Linienstärken, präzises Fangen) und würde die Web- und iPad-Version verhindern.
