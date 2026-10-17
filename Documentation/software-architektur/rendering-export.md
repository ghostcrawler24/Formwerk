# Rendering und Export

**Stand:** Beschlossen am 08.10.2026, nicht gebaut. Ausnahme: das Geometry-Crate für die gerade Wand (P1, siehe [Womit gerendert wird](#womit-gerendert-wird) und [Aufbau](#aufbau-schichten-und-schnittstellen)).

## Womit gerendert wird

Gerendert wird mit **three.js** in der Webview, im Browser bzw. in der Tauri-Webview. three.js ist eine JavaScript-Bibliothek für Szene, Kamera, Materialien, Licht und Auswahl per Klick. Darunter zeichnet die Grafikkarte über **WebGPU**, mit **WebGL2** als Rückfallebene. „three.js oder WebGPU“ ist also kein Entweder-oder, es sind zwei Schichten.

Die schwere Rechenarbeit liegt in Rust. three.js zeigt nur fertige Geometrie an.

**Geometrie-Kern:** Auf dem Desktop rechnet **OpenCascade** (beschlossen am 12.10.2026), der verbreitete offene CAD-Kern, den z. B. FreeCAD nutzt. Er liefert exakte Geometrie und robuste Operationen für Nodes wie Boolean, Loft und Abrunden/Fase. Er ist eine C++-Bibliothek, wird aus Rust angebunden und sitzt austauschbar hinter `trait GeometryEngine`. Der Project Kernel selbst bleibt ohne CAD-Kern, wie in ADR [0131](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0131-project-kernel-prototype-starts-in-rust-without-native-cad-kernel-dependencies.md); nur `OpenCascadeEngine` im Geometry-Crate nutzt OpenCascade. Ab M1 liegt sie in einem eigenen Crate `geometry-occt`, getrennt vom Crate `geometry` mit der Schnittstelle (siehe [Crates und Abhängigkeiten](#crates-und-abhängigkeiten), [Modularität](software-architektur-README.md#modularität)). Für das Web bleibt offen, ob eine leichtere Engine oder ein Server rechnet (siehe [Plattformen](plattformen.md#offen)).

**Binding und Build** (beschlossen am 17.10.2026 nach dem Prototyp P1, [ADR 0002](../../docs/adr/0002-opencascade-binding-und-build.md)): Das Geometry-Crate (ab M1 das Crate `geometry-occt`, [ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)) bindet OpenCascade 7.8.1 über das Binding **opencascade-rs** an, gepatcht in `third_party/`, bis ein Release den Fix für MSVC enthält. Gebaut wird mit dem Feature `builtin`: Der erste Build kompiliert OpenCascade mit CMake und Ninja aus dem Quellcode (lokal rund 45 Minuten), das Programm linkt es statisch und braucht keine DLLs von OpenCascade. Gebaut ist bisher nur die gerade Wand als Anzeige-Mesh. Messwerte, Alternativen und die LGPL-Folgen für die Weitergabe stehen im ADR.

```mermaid
flowchart TD
    json["1. Projektdateien (JSON)<br/>nur Parameter"] --> kernel["2. Project Kernel<br/>prüft"]
    kernel --> geo["3. GeometryEngine (Rust, Desktop: OpenCascade)<br/>berechnet Meshes und Planlinien → .cache"]
    geo -->|"4. Tauri IPC: Binärdaten<br/>Eckpunkte, Dreiecke, Linien, IDs"| vp["5. Viewport (three.js)<br/>baut Szene"]
    vp --> gpu["6. WebGPU / WebGL2<br/>zeichnet aufs canvas"]
    vp -->|"7. Klick → Bauteil-ID"| ui["UI schickt Absicht ans Backend"]
```

*Als Datei: [SVG](diagramme/svg/rendering-pipeline.svg) · [PNG](diagramme/png/rendering-pipeline.png)*

## Aufbau: Schichten und Schnittstellen

**Stand:** Prototyp für die gerade Wand (P1). Application Orchestrator, `BackendClient` (auf dem Desktop über Tauri IPC) und Viewport sind beschlossen, nicht gebaut.

Der Baustein *Geometry and Rendering* hat zwei Hälften in drei Sprachen:

- **Backend, Rust:** Das Geometry-Crate (`crates/geometry`) macht aus geprüften Bauteilen Anzeige-Meshes. Mit M1 teilt es sich in die Schnittstelle (`geometry`) und die Umsetzung mit OpenCascade (`geometry-occt`, siehe [Crates und Abhängigkeiten](#crates-und-abhängigkeiten)). Dafür ruft es **OpenCascade** auf, eine fertige **C++**-Bibliothek (rund 5.400 Quelldateien). Formwerk schreibt bisher keinen C++-Code: Das Binding **opencascade-rs** übersetzt die Aufrufe, und `cxx` baut darin die Brücke zwischen Rust und C++. Rust, weil das Tauri-Backend und der Project Kernel Rust sind: Kernel und Geometrie laufen in einem Programm, und die Daten wechseln die Sprache nur an der Grenze zu OpenCascade (③).
- **UI, TypeScript:** Der Viewport mit three.js zeigt die Meshes nur an und rechnet keine Geometrie. Er spricht nicht selbst mit dem Backend: Die übrige UI holt die Anzeige-Daten über `BackendClient` und gibt sie mit `setScene` an den Viewport.

```mermaid
flowchart TB
    kernel["Project Kernel<br/>lädt und prüft das Projekt"]
    orch["Application Orchestrator<br/>kennt nur trait GeometryEngine"]

    subgraph geo["Geometry-Crate · Rust · heute ein Crate: crates/geometry"]
        direction TB
        subgraph geoif["geometry · ab M1 nur die Schnittstelle"]
            direction TB
            rec["wall_record.rs<br/>liest Achse, Dicke, Höhe"]
            api["Schnittstelle · lib.rs<br/>trait GeometryEngine<br/>StraightWall → DisplayMesh oder GeometryError"]
        end
        subgraph geoocct["geometry-occt · ab M1 eigenes Crate"]
            direction TB
            occe["OpenCascadeEngine · open_cascade.rs<br/>Eingabe prüfen → Grundriss → Extrusion<br/>→ Triangulierung → flache Listen"]
        end
    end

    subgraph bind["③ Binding opencascade-rs · third_party/"]
        direction TB
        hl["opencascade · Rust<br/>Shape, Solid, Mesher"]
        sys["opencascade-sys · Rust und C++<br/>Brücke mit cxx"]
    end

    occt["OpenCascade 7.8.1 · C++<br/>aus dem Quellcode gebaut, statisch gelinkt"]

    subgraph ui["UI · TypeScript in der Webview"]
        direction TB
        bc["BackendClient<br/>einzige Verbindung zum Backend"]
        shell["übrige UI<br/>Panels, Werkzeuge, Dialoge"]
        vp["Viewport<br/>setScene · onPick"]
        three["three.js<br/>Szene, Kamera, Licht"]
        gpu["WebGPU / WebGL2"]
    end

    kernel -->|"① ProjectSnapshot"| orch
    kernel -.->|"① rohes JSON, nur P1"| rec
    orch -->|"② GeometryEngine"| api
    rec --> api
    api -->|umgesetzt von| occe
    occe --> hl
    hl --> sys
    sys --> occt
    orch <-->|"④ Tauri IPC"| bc
    bc -->|Anzeige-Daten| shell
    shell -->|Absicht| bc
    shell -->|"⑤ setScene"| vp
    vp -->|"⑤ onPick(id)"| shell
    vp --> three --> gpu

    classDef built fill:#c8e6c9,stroke:#2e7d32,color:#000
    class kernel,rec,api,occe,hl,sys,occt built
    style geoif stroke:#1565c0,stroke-width:2px,stroke-dasharray:6 4
    style geoocct stroke:#1565c0,stroke-width:2px,stroke-dasharray:6 4
```

*Grün: gebaut (P1). Blau: beschlossen, nicht gebaut. Gestrichelte Linie: Abweichung aus P1, die M1 auflöst ([ADR 0002](../../docs/adr/0002-opencascade-binding-und-build.md#offene-punkte-für-m1)). Blau gestrichelte Rahmen: die beiden Crates, in die sich das Geometry-Crate mit M1 teilt ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)); der Code darin ist gebaut, liegt heute aber noch zusammen in `crates/geometry` (siehe [Crates und Abhängigkeiten](#crates-und-abhängigkeiten)).*

*Als Datei: [SVG](diagramme/svg/geometry-aufbau.svg) · [PNG](diagramme/png/geometry-aufbau.png)*

### Schnittstellen

| | Grenze | Schnittstelle | Was darüber geht | Stand |
| --- | --- | --- | --- | --- |
| ① | Project Kernel → Geometry-Crate | `ProjectSnapshot` aus `load_project` | das geladene Projekt mit seinen Records | Prototyp. `wall_record.rs` liest daraus das rohe JSON der Wand und legt es selbst aus. Ob der Kernel die Wandparameter typisiert anbietet, entscheidet M1 ([ADR 0002](../../docs/adr/0002-opencascade-binding-und-build.md#offene-punkte-für-m1)). |
| ② | Orchestrator → Geometry-Crate | `trait GeometryEngine` mit `wall_mesh(&StraightWall) -> Result<DisplayMesh, GeometryError>`, dazu `wall_meshes(&dyn GeometryEngine, &ProjectSnapshot)` für alle Wände | rein: ID, Achse, Dicke und Höhe in Metern · raus pro Wand: Eckpunkte, Normalen, Dreiecke und ID oder ein Fehler | Prototyp für die gerade Wand. Den Orchestrator gibt es noch nicht; heute rufen Tests und `examples/measure.rs` die Schnittstelle auf. |
| ③ | Geometry-Crate → OpenCascade | opencascade-rs: `opencascade` (Rust-API) über `opencascade-sys` (Brücke mit `cxx`) | Typen von OpenCascade (`Shape`, `Solid`, `Mesh`); sie verlassen `open_cascade.rs` nicht | Prototyp |
| ④ | Backend ↔ übrige UI | `BackendClient`, auf dem Desktop über Tauri IPC; einzige Verbindung der UI zum Backend | zur UI: Anzeige-Daten (Eckpunkte, Normalen, Dreiecke, später Linien, je mit ID) und Prüfergebnisse · zum Backend: Absichten wie „Wand anlegen“. Ziel sind Binärdaten; M1 schickt die Meshes zuerst als Zahlenfolgen im JSON ([#15](https://github.com/ghostcrawler24/Formwerk/issues/15)) | Beschlossen |
| ⑤ | Viewport ↔ übrige UI | `setScene(...)` und `onPick(id)` | Anzeige-Daten hinein, Bauteil-ID heraus. Der Viewport kennt `BackendClient` nicht (siehe [Viewport](#viewport-als-abgeschlossene-komponente)) | Beschlossen |

**Welche Engine rechnet**, legt nur der Start der App fest (Desktop: `OpenCascadeEngine`). Der Orchestrator bekommt sie als `&dyn GeometryEngine` und kennt nur den Trait (siehe [Modularität](software-architektur-README.md#modularität)). Eine andere Engine, etwa für das Web, setzt denselben Trait um; Kernel, Orchestrator und UI bleiben gleich. Damit das ohne Umbau geht, liegen Trait und Umsetzung ab M1 in getrennten Crates (siehe unten).

### Crates und Abhängigkeiten

**Stand:** Beschlossen am 17.10.2026 ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)), umgesetzt mit M1 ([#15](https://github.com/ghostcrawler24/Formwerk/issues/15)). Heute liegen Trait und `OpenCascadeEngine` noch in einem Crate.

Die Schnittstelle und die Umsetzung mit OpenCascade sind zwei Crates. Nur die App kennt beide und entscheidet beim Start, welche Engine rechnet; der Orchestrator hängt nur an der Schnittstelle.

```mermaid
flowchart TB
    app["Tauri-App<br/>wählt beim Start die Engine"]
    orch["Application Orchestrator<br/>kennt nur trait GeometryEngine"]
    geo["geometry<br/>trait GeometryEngine, StraightWall,<br/>DisplayMesh, GeometryError"]
    occt["geometry-occt<br/>OpenCascadeEngine"]
    web["andere Engine, z. B. für das Web<br/>später"]
    kernel["project-kernel"]
    ocrs["opencascade-rs<br/>third_party/"]
    lib["OpenCascade 7.8.1 · C++"]

    app --> orch
    app --> occt
    orch --> geo
    occt --> geo
    web -.-> geo
    geo --> kernel
    occt --> ocrs --> lib

    classDef built fill:#c8e6c9,stroke:#2e7d32,color:#000
    classDef notMvp fill:#eceff1,stroke:#90a4ae,stroke-dasharray:5 4,color:#607d8b
    class kernel,ocrs,lib built
    class web notMvp
```

*Pfeil: „hängt ab von“ (Eintrag in `Cargo.toml`). Grün: gebaut. Blau: beschlossen, nicht gebaut. Grau gestrichelt: später. Vom Orchestrator führt kein Pfeil zu OpenCascade.*

*Als Datei: [SVG](diagramme/svg/geometry-crates.svg) · [PNG](diagramme/png/geometry-crates.png)*

| Crate | Inhalt | Trägt ein |
| --- | --- | --- |
| `geometry` | `trait GeometryEngine`, `StraightWall`, `DisplayMesh` mit Umwandlung in three.js-JSON, `GeometryError`; Zuordnung der Wand des Project Kernel zu `StraightWall`; Vertragstests, die jede Engine bestehen muss | `project-kernel`, `serde_json`; kein OpenCascade |
| `geometry-occt` | `OpenCascadeEngine` mit Prüfung vor OpenCascade, Grundriss, Extrusion, Triangulierung; Messbefehl; Tests mit OpenCascade | `geometry`, `opencascade`, `glam` |
| Application Orchestrator | nutzt die Engine nur über den Trait | `geometry` |
| Tauri-App | erzeugt `OpenCascadeEngine` und übergibt sie dem Orchestrator | Orchestrator, `geometry-occt` |

- **Engine wechseln:** ein neues Crate, das `GeometryEngine` umsetzt, und eine Zeile in der App. Kernel, Orchestrator, UI und die Projekte (sie speichern nur Parameter) bleiben unverändert.
- **Kein Cargo-Feature:** Cargo vereinigt Features über alle Crates eines Builds; mit einem Feature `occt` in `geometry` hätte bei `cargo test --workspace` auch der Orchestrator OpenCascade (siehe ADR 0003).

### Was die Trennung garantiert

| Mittel | Was es garantiert | Wer es durchsetzt |
| --- | --- | --- |
| **Abhängigkeiten in `Cargo.toml`** | Der Project Kernel hängt nur von `serde_json` ab und kann OpenCascade nicht aufrufen. Nur das Geometry-Crate trägt `opencascade` ein, ab M1 nur `geometry-occt`. | Cargo: Ohne Eintrag kompiliert `use opencascade` nicht |
| **Getrennte Crates** (ab M1) | Der Orchestrator trägt nur `geometry` ein und kann `OpenCascadeEngine` nicht einmal benennen; nur die App kennt OpenCascade. `geometry` hat OpenCascade nicht im Abhängigkeitsbaum. | Cargo; ein Test prüft den Abhängigkeitsbaum von `geometry` ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)) |
| **Eine Richtung** | Das Geometry-Crate hängt vom Kernel ab, nie umgekehrt. | Cargo lehnt Zyklen zwischen Crates ab; nur Test-Abhängigkeiten (`dev-dependencies`) dürften zurückzeigen |
| **Private Module** | `open_cascade.rs` und `wall_record.rs` sind private Module. Von außen sichtbar sind nur die Typen aus `lib.rs` und `OpenCascadeEngine`; Prüfung, Grundriss und Umwandlung lassen sich nicht direkt aufrufen. | Rust-Compiler |
| **Neutrale Typen** | Ein- und Ausgabe sind Zahlen, Listen und Text; einen Fehler von OpenCascade gibt `GeometryError::Engine` als Text weiter. Wer die Schnittstelle nutzt, braucht OpenCascade nicht zu kennen. | Nur Konvention und Review: Der Compiler ließe Typen von OpenCascade in der Schnittstelle zu |
| **Trait-Objekt** | `wall_meshes` nimmt `&dyn GeometryEngine` und läuft mit jeder Engine, auch mit einer Test-Engine. | Rust-Compiler |
| **Test an der Seam** | `crates/geometry/tests/display_mesh.rs` vergleicht jedes Mesh mit Hüllquader und Volumen, die der Kernel für dieselbe Wand ableitet. | CI |

**Nicht garantiert:**

- **Trennung zur Laufzeit.** OpenCascade läuft im selben Prozess wie Kernel und Orchestrator. Eine C++-Ausnahme beendet das ganze Programm; davor schützt nur die Prüfung jeder Eingabe, bevor OpenCascade sie sieht ([ADR 0002](../../docs/adr/0002-opencascade-binding-und-build.md#triangulierung-und-ausnahmen)).
- **Der Kernel als einziger Leser.** `ProjectRecord::json` gibt das rohe JSON jedes Records heraus. Dass nur der Kernel Records auslegt, ist deshalb eine Regel, keine Sperre; das Geometry-Crate weicht in P1 davon ab (①).
- **Dass nur die App OpenCascade kennt (bis M1).** Heute liegen Trait und `OpenCascadeEngine` im selben Crate. Wer den Trait nutzt, baut und linkt OpenCascade mit, und eine Engine ohne OpenCascade ließe sich nicht einsetzen, ohne das Crate erst aufzuteilen. Behoben mit M1 durch die [getrennten Crates](#crates-und-abhängigkeiten).
- **Eine Schnittstelle ohne Bauteile.** `GeometryEngine` hat eine Methode pro Bauteil (`wall_mesh`), und wie aus Achse und Dicke der Grundriss wird, steht in `OpenCascadeEngine`. Eine zweite Engine müsste die Wand nachbauen. Wie viel eine neue Engine leisten muss, entscheidet der Aufbau des Traits, nicht die Aufteilung der Crates: Mit einer Methode pro Bauteil baut jede Engine jedes Bauteil nach; mit allgemeinen Operationen (Extrusion, Boolean, Triangulierung …) und der Bauteil-Logik in neutralem Code davor muss sie nur diese Operationen können. **Offen:** wie die Schnittstelle mit Decke, Fenster, Tür und Dach wächst; entschieden wird es im Spec von M3, bevor der Trait wächst. Ebenso offen: wie exakte Geometrie (B-Rep) für IFC und STEP neutral aus der Engine kommt ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)).

## Viewport als abgeschlossene Komponente

Der Renderer läuft technisch in der UI: three.js hängt ein `<canvas>` in den Viewport-Bereich der Seite. Damit die UI und die Engine trotzdem getrennt bleiben, ist der Viewport eine **abgeschlossene Komponente** mit kleiner Schnittstelle:

```
Backend ──(Anzeige-Daten über BackendClient)──► UI ──► Viewport.setScene(...)
Viewport ──(Klick auf Bauteil)──► onPick("wall-001") ──► UI ──► Absicht über BackendClient ans Backend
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
            │  GeometryEngine berechnet (Desktop: OpenCascade)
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
    model["Ebene 1<br/>Projektmodell (JSON)"] -->|GeometryEngine| mid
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
