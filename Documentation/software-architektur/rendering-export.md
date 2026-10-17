# Rendering und Export

**Stand:** Beschlossen am 08.10.2026, nicht gebaut. Ausnahme: das Geometry-Crate für die gerade Wand (P1, siehe [Womit gerendert wird](#womit-gerendert-wird)).

## Womit gerendert wird

Gerendert wird mit **three.js** in der Webview, im Browser bzw. in der Tauri-Webview. three.js ist eine JavaScript-Bibliothek für Szene, Kamera, Materialien, Licht und Auswahl per Klick. Darunter zeichnet die Grafikkarte über **WebGPU**, mit **WebGL2** als Rückfallebene. „three.js oder WebGPU“ ist also kein Entweder-oder, es sind zwei Schichten.

Die schwere Rechenarbeit liegt in Rust. three.js zeigt nur fertige Geometrie an.

**Geometrie-Kern:** Auf dem Desktop rechnet **OpenCascade** (beschlossen am 12.10.2026), der verbreitete offene CAD-Kern, den z. B. FreeCAD nutzt. Er liefert exakte Geometrie und robuste Operationen für Nodes wie Boolean, Loft und Abrunden/Fase. Er ist eine C++-Bibliothek, wird aus Rust angebunden und sitzt austauschbar hinter `trait GeometryEngine`. Der Project Kernel selbst bleibt ohne CAD-Kern, wie in ADR [0131](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0131-project-kernel-prototype-starts-in-rust-without-native-cad-kernel-dependencies.md); nur das Geometry-Crate nutzt OpenCascade (siehe [Modularität](software-architektur-README.md#modularität)). Für das Web bleibt offen, ob eine leichtere Engine oder ein Server rechnet (siehe [Plattformen](plattformen.md#offen)).

**Binding und Build** (beschlossen am 17.10.2026 nach dem Prototyp P1, [ADR 0002](../../docs/adr/0002-opencascade-binding-und-build.md)): Das Geometry-Crate bindet OpenCascade 7.8.1 über das Binding **opencascade-rs** an, gepatcht in `third_party/`, bis ein Release den Fix für MSVC enthält. Gebaut wird mit dem Feature `builtin`: Der erste Build kompiliert OpenCascade mit CMake und Ninja aus dem Quellcode (lokal rund 45 Minuten), das Programm linkt es statisch und braucht keine DLLs von OpenCascade. Gebaut ist bisher nur die gerade Wand als Anzeige-Mesh. Messwerte, Alternativen und die LGPL-Folgen für die Weitergabe stehen im ADR.

```mermaid
flowchart TD
    json["1. Projektdateien (JSON)<br/>nur Parameter"] --> kernel["2. Project Kernel<br/>prüft"]
    kernel --> geo["3. Geometry-Crate (Rust, OpenCascade)<br/>berechnet Meshes und Planlinien → .cache"]
    geo -->|"4. Tauri IPC: Binärdaten<br/>Eckpunkte, Dreiecke, Linien, IDs"| vp["5. Viewport (three.js)<br/>baut Szene"]
    vp --> gpu["6. WebGPU / WebGL2<br/>zeichnet aufs canvas"]
    vp -->|"7. Klick → Bauteil-ID"| ui["UI schickt Absicht ans Backend"]
```

*Als Datei: [SVG](diagramme/svg/rendering-pipeline.svg) · [PNG](diagramme/png/rendering-pipeline.png)*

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

## Darstellungsarten der 3D-View

**Stand:** Beschlossen am 16.10.2026, nicht gebaut

Jede 3D-View lässt sich zwischen zwei Darstellungsarten umschalten:

- **Einfach schattiert:** Farbe der [Oberfläche](../zeichenwerkzeuge/cad-attribute.md#oberfläche) mit einfacher Beleuchtung, ohne Texturen und Schatten. Schnell, für das Arbeiten am Modell. Die [Vorschau der Node-Ansicht](../node-flow/node-flow-README.md#vorschau) nutzt immer diese Art.
- **Voll gerendert:** Oberflächen mit Textur, Rauheit, Metall und Transparenz, dazu Licht und Schatten, in Echtzeit mit three.js.

Fotorealistische Bilder sind nicht Teil des Viewports; dafür ist später [Unreal Engine 5](#unreal-engine-5) vorgesehen.

## Drei Ebenen für den Export

Gespeichert werden nur Parameter und Bedeutung (siehe [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md)). Jedes Format wird daraus neu erzeugt.

```
Ebene 1  Projektmodell (JSON)          einzige Wahrheit: Parameter + Bedeutung
            │  Geometry-Crate berechnet
Ebene 2  Neutrales Zwischenmodell      abgeleitet, im .cache
            ├─ Bedeutung: Bauteilbaum, IDs, Klassen, Layer, Baustoffe, Oberflächen, Stifte
            ├─ Exakte Geometrie: Volumenkörper (B-Rep, OpenCascade)
            ├─ Meshes: Dreiecke für Anzeige und 3D-Formate
            └─ 2D-Plangeometrie pro View: Linien, Schraffuren, Bemaßung
            │
Ebene 3  Exporter, je ein Crate mit  trait Exporter
```

**Im MVP** (beschlossen am 12.10.2026): **DWG, DXF, IFC und OBJ**, dieselben Formate wie beim [Import](#import). Die übrigen kommen später (grau gestrichelt).

**Pläne** (beschlossen am 13.10.2026): Ein [Layout](../plaene/plaene-README.md#export) lässt sich als **PDF, DWG oder DXF** exportieren, ein Planset als einzelne PDFs pro Layout oder als ein zusammengefasstes PDF. Grundlage ist die 2D-Plangeometrie der platzierten Saved Views plus Plankopf und die 2D-Elemente des Layouts.

Der Export ist eine **eigene Funktion** des Bausteins Import/Export und **keine Routine** (beschlossen am 12.10.2026). Nach dem MVP kann eine [Routine](../routinen/routinen-README.md) einen Export als Schritt auslösen.

```mermaid
flowchart LR
    model["Ebene 1<br/>Projektmodell (JSON)"] -->|Geometry-Crate| mid
    subgraph mid["Ebene 2 – Neutrales Zwischenmodell (.cache)"]
        direction TB
        sem["Bedeutung<br/>IDs, Klassen, Layer, Stifte"]
        brep["Exakte Geometrie<br/>B-Rep, OpenCascade"]
        mesh["Meshes"]
        plan["2D-Plangeometrie<br/>pro View"]
    end
    sem --> ifc["IFC"]
    brep --> ifc
    plan --> dxf["DXF"]
    plan --> dwg["DWG"]
    plan --> pdf["PDF<br/>Layouts, Plansets"]
    mesh --> obj["OBJ"]
    brep -.-> step["STEP<br/>später"]
    mesh -.-> gltf["glTF, USD, FBX<br/>später"]

    classDef notMvp fill:#eceff1,stroke:#90a4ae,stroke-dasharray:5 4,color:#607d8b
    class step,gltf notMvp
```

*Als Datei: [SVG](diagramme/svg/export-ebenen.svg) · [PNG](diagramme/png/export-ebenen.png)*

| Format | Nutzt aus Ebene 2 | Stand | Hinweis |
| --- | --- | --- | --- |
| **IFC (BIM)** | Bedeutung + exakte Geometrie | MVP | Zuordnungstabelle Formwerk-Typ → IFC-Klasse (`wall` → `IfcWall`) |
| **DXF** | 2D-Plangeometrie, Layer, Stifte | MVP | Offenes Format |
| **DWG** | wie DXF | MVP | Proprietär; sauber nur mit der kostenpflichtigen Bibliothek der Open Design Alliance |
| **OBJ** | Meshes + Materialien | MVP | |
| **STEP** | Exakte Geometrie | Später | Über OpenCascade |
| **glTF, USD, FBX** | Meshes + Materialien | Später | **Weg zu Unreal Engine 5**, das glTF, FBX und USD direkt importiert |

### Regeln

1. **Stabile IDs gehen in jeden Export mit** (IFC-GlobalId, glTF-`extras`, DWG-XData). Nur so kann ein Zielprogramm später aktualisieren statt neu importieren.
2. **Einheiten sind im Modell eindeutig festgelegt.** Gespeichert wird in Metern; was der Nutzer sieht, ist frei einstellbar (siehe [Einheiten](../zeichenwerkzeuge/cad-attribute.md#einheiten)).
3. **Achsen und Einheiten des Zielformats rechnet nur der Exporter um.** Unreal arbeitet z. B. mit Z nach oben und Zentimetern, glTF mit Y nach oben und Metern. Das Modell bleibt neutral.
4. **Layer, Baustoffe, Oberflächen und Stifte sind feste Felder**, keine Freitexte (siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)). Ohne sie gibt es kein sauberes IFC oder DWG.
5. **Export ist eine Einbahnstraße** und nie ein zweites Speichern.

| Formwerk | DWG / DXF | IFC | glTF / USD |
| --- | --- | --- | --- |
| Layer | Layer | Layer-Zuordnung | Knoten-Gruppe |
| Stift | Linienstärke + Farbe | – | – |
| Baustoff | – | `IfcMaterial` | – |
| Oberfläche | – | – | Material |

## Import

Fremddateien kommen **zuerst als Asset** ins Projekt: Sie liegen unter `assets/<asset-id>/` und werden mit committet. Umwandlungen für die Anzeige sind abgeleitete Caches (ADR [0087](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0087-mvp-imported-assets-are-committed-project-data.md)–[0092](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0092-mvp-imported-asset-conversions-are-derived-caches.md), siehe [Objekt](../zeichenwerkzeuge/objekt.md)).

Danach werden die Elemente **in das Textformat umgewandelt** und, wo möglich, über den Node-Flow parametrisiert. Was keinem Werkzeug entspricht, wird eine [Freiform](../zeichenwerkzeuge/freiform.md). Im MVP werden **DWG, DXF, IFC und OBJ** umgewandelt. Das ist seit dem 12.10.2026 Teil des MVP (siehe [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md#import)); bisher war es ein späterer Schritt. Import bleibt deutlich schwerer als Export, deshalb gilt „wo möglich“.

## Unreal Engine 5

Unreal ist **kein Viewport-Renderer** für Formwerk, sondern **später eine externe Option für Präsentationen**, angebunden über ein austauschbares Dateiformat (glTF, USD oder FBX). Als Arbeits-Viewport passt es nicht: Es kann nicht in die Webview zeichnen, bietet keine CAD-Darstellung (Pläne, Linienstärken, präzises Fangen) und würde die Web- und iPad-Version verhindern.
