# Rendering und Export

**Stand:** Beschlossen am 08.10.2026. Gebaut ist der Weg von den Projektdateien bis zum Bild für Wände (auch gebogene), Decken, Fenster und Türen: die Geometrie (P1, seit M1 in den Crates `geometry` und `geometry-occt`, siehe [Womit gerendert wird](#womit-gerendert-wird)), der Application Orchestrator mit der Szene eines Storeys, `BackendClient` über Tauri IPC und der Viewport als Grundriss (alle M1, siehe [Aufbau](#aufbau-schichten-und-schnittstellen) und [Viewport](#viewport-als-abgeschlossene-komponente)), seit M3 dazu die 3D-View, einfach schattiert ([#77](https://github.com/ghostcrawler24/Formwerk/issues/77)) und voll gerendert ([#78](https://github.com/ghostcrawler24/Formwerk/issues/78)), und der Grundriss mit Schnittschraffur und Stiften ([#70](https://github.com/ghostcrawler24/Formwerk/issues/70)). Nicht gebaut sind Binärdaten über IPC, `.cache/` und der Export.

## Womit gerendert wird

Gerendert wird mit **three.js** in der Webview, im Browser bzw. in der Tauri-Webview. three.js ist eine JavaScript-Bibliothek für Szene, Kamera, Materialien, Licht und Auswahl per Klick. Darunter zeichnet die Grafikkarte über **WebGPU**, mit **WebGL2** als Rückfallebene. „three.js oder WebGPU“ ist also kein Entweder-oder, es sind zwei Schichten.

Die schwere Rechenarbeit liegt in Rust. three.js zeigt nur fertige Geometrie an.

**Geometrie-Kern:** Auf dem Desktop rechnet **OpenCascade** (beschlossen am 12.10.2026), der verbreitete offene CAD-Kern, den z. B. FreeCAD nutzt. Er liefert exakte Geometrie und robuste Operationen für Nodes wie Boolean, Loft und Abrunden/Fase. Er ist eine C++-Bibliothek, wird aus Rust angebunden und sitzt austauschbar hinter `trait GeometryEngine`. Der Project Kernel selbst bleibt ohne CAD-Kern, wie in ADR [0131](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0131-project-kernel-prototype-starts-in-rust-without-native-cad-kernel-dependencies.md); nur `OpenCascadeEngine` nutzt OpenCascade. Sie liegt in einem eigenen Crate `geometry-occt`, getrennt vom Crate `geometry` mit der Schnittstelle (siehe [Crates und Abhängigkeiten](#crates-und-abhängigkeiten), [Modularität](software-architektur-README.md#modularität)). Für das Web bleibt offen, ob eine leichtere Engine oder ein Server rechnet (siehe [Plattformen](plattformen.md#offen)).

**Binding und Build** (beschlossen am 17.10.2026 nach dem Prototyp P1, [ADR 0002](../../docs/adr/0002-opencascade-binding-und-build.md)): Das Crate `geometry-occt` ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)) bindet OpenCascade 7.8.1 über das Binding **opencascade-rs** an, gepatcht in `third_party/`, bis ein Release den Fix für MSVC enthält. Gebaut wird mit dem Feature `builtin`: Der erste Build kompiliert OpenCascade mit CMake und Ninja aus dem Quellcode (lokal rund 45 Minuten), das Programm linkt es statisch und braucht keine DLLs von OpenCascade. Als Anzeige-Meshes gebaut sind Wände (auch gebogene), Decken, Fenster und Türen. Messwerte, Alternativen und die LGPL-Folgen für die Weitergabe stehen im ADR.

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

**Stand:** Gebaut zuerst für die gerade Wand (P1, seit M1 in zwei Crates), heute auch für gebogene Wände, Decken (M5) und Öffnungen (M5, M5.1). Den Application Orchestrator gibt es seit M1 (`crates/application-orchestrator`, [#23](https://github.com/ghostcrawler24/Formwerk/issues/23)); für die Szene eines Storeys ruft er die Engine mit jeder Wand auf, deren Cache-Key er noch nicht kennt ([#26](https://github.com/ghostcrawler24/Formwerk/issues/26)). `BackendClient` gibt es seit M1, auf dem Desktop über Tauri IPC ([#27](https://github.com/ghostcrawler24/Formwerk/issues/27)), ebenso den Viewport, in M1 als Grundriss ([#30](https://github.com/ghostcrawler24/Formwerk/issues/30), siehe [Viewport](#viewport-als-abgeschlossene-komponente)).

Der Baustein *Geometry and Rendering* hat zwei Hälften in drei Sprachen:

- **Backend, Rust:** Die Geometrie macht aus geprüften Bauteilen Anzeige-Meshes. Sie besteht aus zwei Crates, der Schnittstelle (`crates/geometry`) und der Umsetzung mit OpenCascade (`crates/geometry-occt`, siehe [Crates und Abhängigkeiten](#crates-und-abhängigkeiten)). Die Umsetzung ruft **OpenCascade** auf, eine fertige **C++**-Bibliothek (rund 5.400 Quelldateien). Formwerk schreibt bisher keinen C++-Code: Das Binding **opencascade-rs** übersetzt die Aufrufe, und `cxx` baut darin die Brücke zwischen Rust und C++. Rust, weil das Tauri-Backend und der Project Kernel Rust sind: Kernel und Geometrie laufen in einem Programm, und die Daten wechseln die Sprache nur an der Grenze zu OpenCascade (③).
- **UI, TypeScript:** Der Viewport mit three.js zeigt die Meshes nur an und rechnet keine Geometrie. Er spricht nicht selbst mit dem Backend: Die übrige UI holt die Anzeige-Daten über `BackendClient` und gibt sie mit `setScene` an den Viewport.

```mermaid
flowchart TB
    kernel["Project Kernel<br/>lädt und prüft das Projekt"]
    orch["Application Orchestrator<br/>kennt nur trait GeometryEngine"]

    subgraph geoif["geometry · Rust · nur die Schnittstelle"]
        direction TB
        api["Schnittstelle · lib.rs<br/>trait GeometryEngine: Solid → DisplayMesh oder GeometryError<br/>WallBody aus den typisierten Wandparametern → Solid"]
    end
    subgraph geoocct["geometry-occt · Rust · Umsetzung mit OpenCascade"]
        direction TB
        occe["OpenCascadeEngine · lib.rs, check.rs<br/>jede Operation prüfen → Extrusion mit Linien und Kreisbögen,<br/>Vereinigung, Differenz → Triangulierung → flache Listen"]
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
        vp["Viewport<br/>setScene · setPreview · onPick · onPointer"]
        three["three.js<br/>Szene, Kamera, Licht"]
        gpu["WebGPU / WebGL2"]
    end

    kernel -->|"① typisierte Wandparameter"| orch
    orch -->|"② GeometryEngine"| api
    api -->|umgesetzt von| occe
    occe --> hl
    hl --> sys
    sys --> occt
    orch <-->|"④ Tauri IPC"| bc
    bc -->|Anzeige-Daten| shell
    shell -->|Absicht| bc
    shell -->|"⑤ setScene · setPreview"| vp
    vp -->|"⑤ onPick(id) · onPointer"| shell
    vp --> three --> gpu

    classDef built fill:#c8e6c9,stroke:#2e7d32,color:#000
    class kernel,orch,api,occe,hl,sys,occt,bc,shell,vp,three built
```

*Grün: gebaut (P1, seit M1 in zwei Crates und mit typisierten Wandparametern, [ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md); in M1 der Orchestrator mit der Szene eines Storeys, [#26](https://github.com/ghostcrawler24/Formwerk/issues/26), `BackendClient`, [#27](https://github.com/ghostcrawler24/Formwerk/issues/27), die UI mit Startseite, Shell, Wandwerkzeug, Prüfung und Model Commit, [#28](https://github.com/ghostcrawler24/Formwerk/issues/28)–[#33](https://github.com/ghostcrawler24/Formwerk/issues/33), und der Viewport mit three.js als Grundriss, [#30](https://github.com/ghostcrawler24/Formwerk/issues/30)). Blau: beschlossen, nicht gebaut; der Viewport zeichnet in M1 über WebGL2, WebGPU kommt später. Die Rahmen `geometry` und `geometry-occt` sind die beiden Crates der Geometrie ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md), siehe [Crates und Abhängigkeiten](#crates-und-abhängigkeiten)).*

*Als Datei: [SVG](diagramme/svg/geometry-aufbau.svg) · [PNG](diagramme/png/geometry-aufbau.png)*

### Schnittstellen

| | Grenze | Schnittstelle | Was darüber geht | Stand |
| --- | --- | --- | --- | --- |
| ① | Project Kernel → Orchestrator und `geometry` | typisierte Wandparameter: `derive_wall_parameters(&ProjectSnapshot)` → `WallParameters` | pro Wand mit lesbaren Werten: ID, Base Storey, Achse (zwei 3D-Punkte in Metern), Schichten (Dicke, Baustoff, Oberfläche, Priorität, Kern) und Gesamtdicke, Höhe und Cache-Key (Record plus Einträge von Aufbau, Baustoffen und Oberflächen) | Gebaut für die Wand ([#21](https://github.com/ghostcrawler24/Formwerk/issues/21), [ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md)), ebenso für Decke (`derive_slab_parameters`) und Öffnungen (`derive_opening_parameters`). `geometry` macht daraus Körper wie `WallBody` und liest kein JSON. |
| ② | Orchestrator → `geometry` | `trait GeometryEngine` mit `tessellate(&Solid, entity_id) -> Result<DisplayMesh, GeometryError>` ([ADR 0006](../../docs/adr/0006-geometry-engine-mit-allgemeinen-operationen.md)); `WallBody::layer_solids` macht aus einer Wand eine Extrusion je Schicht (lückenlos nebeneinander), `WallBody::display_meshes(&dyn GeometryEngine)` gibt sie der Engine; dazu `wall_meshes(&dyn GeometryEngine, &ProjectSnapshot)` für alle Wände mit typisierten Wandparametern | rein: ein Körper als Baum aus `Extrude { profile, vector }` (geschlossenes Profil aus Linien und Bögen), `Union`, `Difference` und `Trim { solid, plane, name }` (Schnitt mit einer Ebene) in Metern · raus pro Körper: Eckpunkte, Normalen, Dreiecke, Modellkanten und ID oder ein Fehler | Gebaut zuerst für die gerade Wand (eine senkrechte Extrusion, [#62](https://github.com/ghostcrawler24/Formwerk/issues/62)), heute auch für gebogene Wände, Decken, Fenster und Türen. Der Orchestrator ruft `display_meshes` für jede Wand mit typisierten Wandparametern auf, deren Base Storey ein Storey des Projekts ist, und hält das Ergebnis unter dem Cache-Key im Speicher; nur Wände mit neuem Key gehen an die Engine ([#26](https://github.com/ghostcrawler24/Formwerk/issues/26), [ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md)). `wall_meshes` nutzen Tests und der Messbefehl in `geometry-occt` (`examples/measure.rs`). Seit [#169](https://github.com/ghostcrawler24/Formwerk/issues/169) trägt jede Extrusion einen Namen je Kante und Deckel (`names`), und das `DisplayMesh` gruppiert seine Dreiecke nach diesen Namen (`groups`); `layer_solids` benennt die Flächen nach den Seiten der Wand ([ADR 0007](../../docs/adr/0007-flaechen-tragen-namen.md)). Seit [#312](https://github.com/ghostcrawler24/Formwerk/issues/312) kann der Baum einen Körper mit einer Ebene schneiden (`Solid::Trim`, `Plane { point, normal }`): Er behält den Teil hinter der Ebene, und die Schnittfläche trägt den Namen `name`; `OpenCascadeEngine` prüft die Ebene vorher (`SolidDefect::OutOfRange`, `ZeroNormal`, `TrimmedAway`). Seit [#617](https://github.com/ghostcrawler24/Formwerk/issues/617) trägt das `DisplayMesh` die Modellkanten des Körpers als Liniensegmente (`edges`), ohne Kanten mit weniger als 1° Knick, und `geometry_version()` nennt die Geometrie-Version der Engine; sie steigt, wenn sich Triangulierung oder Kanten ändern. Seit [#618](https://github.com/ghostcrawler24/Formwerk/issues/618) nennt jedes `SceneMesh` seine Geometrie mit einem Mesh Key, und ein Mesh-Store hält sie samt Kanten für alle Szenen ([ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md#mesh-key-und-mesh-store)). |
| ③ | `geometry-occt` → OpenCascade | opencascade-rs: `opencascade` (Rust-API) über `opencascade-sys` (Brücke mit `cxx`) | Typen von OpenCascade (`Shape`, `Solid`, `Mesh`); sie verlassen `geometry-occt` nicht | Gebaut (P1) |
| ④ | Backend ↔ übrige UI | `BackendClient`, auf dem Desktop über Tauri IPC; einzige Verbindung der UI zum Backend | zur UI: Anzeige-Daten (Eckpunkte, Normalen, Dreiecke, später Linien, je mit ID) und Prüfergebnisse · zum Backend: Absichten wie „Wand anlegen“. Die Meshes reisen als Binärdaten; bis M27 schickte M1 sie als Zahlenfolgen im JSON ([#15](https://github.com/ghostcrawler24/Formwerk/issues/15)) | Gebaut in M1 ([#27](https://github.com/ghostcrawler24/Formwerk/issues/27)), damals mit den Meshes als Zahlenfolgen im JSON. Seit M27 nennt der Projektzustand sie nur noch ([#623](https://github.com/ghostcrawler24/Formwerk/issues/623)), die Zahlen holt `meshes(keys)` als Binärdaten ([#619](https://github.com/ghostcrawler24/Formwerk/issues/619)). Der Orchestrator liefert die Anzeige-Daten als einfache Daten im Projektzustand: `scenes` mit einer Szene pro Storey (`SceneMesh` je Schicht mit Bauteil-ID, Schichtindex, Oberflächen-ID und Mesh Key, die Geometrie dazu in Projektkoordinaten, Meter, Z oben; ferner die Tabelle `surfaces` der verwendeten Oberflächen und seit [#70](https://github.com/ghostcrawler24/Formwerk/issues/70) der Grundriss-Schnitt `cutPolygons`, `outlines`, `hatchPatterns` und `pens`, siehe [Viewport](#viewport-als-abgeschlossene-komponente)), seit [#77](https://github.com/ghostcrawler24/Formwerk/issues/77) `allStoreysScene`, die Szene „alle Storeys“ für die 3D-View (`meshes` aller Storeys zusammen in der Reihenfolge der 3D Objects, jedes auf seiner Höhe, und `surfaces`), und `geometryHints` mit Bauteil-ID und Meldung jeder Wand, die die Engine ablehnt ([#26](https://github.com/ghostcrawler24/Formwerk/issues/26)). |
| ⑤ | Viewport ↔ übrige UI | `setScene(...)`, `setPreview(...)`, `setHighlighted(...)`, `onPick(id)`, `onPointer(...)` und `onDrag(...)` | Anzeige-Daten, die Formen der Vorschau (Linie, Rechteck, Umrisse von Bauteilen an einem Versatz) und die IDs der hervorgehobenen Bauteile (z. B. der Auswahl; bei Wänden zeigt er dazu die Bezugslinie mit ihren Endpunkten) hinein; die Bauteil-ID eines Klicks, die Zeigerposition in Projektkoordinaten (Meter), ob Shift gedrückt war, und beim Ziehen die Ecken des Rechtecks und die IDs der Bauteile, die es berührt, heraus. Der Viewport kennt `BackendClient` nicht und nicht die Logik der Auswahl (siehe [Viewport](#viewport-als-abgeschlossene-komponente)) | Gebaut für den Grundriss ([#30](https://github.com/ghostcrawler24/Formwerk/issues/30)), in `app/src/viewport/`; `setHighlighted` seit M2 ([#38](https://github.com/ghostcrawler24/Formwerk/issues/38)), `onDrag` und das Rechteck in der Vorschau seit [#43](https://github.com/ghostcrawler24/Formwerk/issues/43), die verschobenen Umrisse seit [#42](https://github.com/ghostcrawler24/Formwerk/issues/42), die Bezugslinien hervorgehobener Wände seit [#56](https://github.com/ghostcrawler24/Formwerk/issues/56). Die 3D-View seit [#77](https://github.com/ghostcrawler24/Formwerk/issues/77) mit `setScene` (Meshes und Oberflächen), `setHighlighted`, `onPick(id, Shift)` und `onOpen(id)` für den Doppelklick, ohne Zeiger in Projektkoordinaten und ohne Ziehen |

**Welche Engine rechnet**, legt nur der Start der App fest (Desktop: `OpenCascadeEngine`). Der Orchestrator bekommt sie als `&dyn GeometryEngine` und kennt nur den Trait (siehe [Modularität](software-architektur-README.md#modularität)). Eine andere Engine, etwa für das Web, setzt denselben Trait um; Kernel, Orchestrator und UI bleiben gleich. Damit das ohne Umbau geht, liegen Trait und Umsetzung in getrennten Crates (siehe unten).

### Crates und Abhängigkeiten

**Stand:** Beschlossen am 17.10.2026 ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)). `geometry` und `geometry-occt` sind gebaut ([#18](https://github.com/ghostcrawler24/Formwerk/issues/18)), ebenso der Orchestrator im Crate `application-orchestrator` ([#23](https://github.com/ghostcrawler24/Formwerk/issues/23)) und die Tauri-App im Crate `formwerk-desktop` unter `app/src-tauri/` ([#27](https://github.com/ghostcrawler24/Formwerk/issues/27)).

Die Schnittstelle und die Umsetzung mit OpenCascade sind zwei Crates. Nur die App kennt beide und entscheidet beim Start, welche Engine rechnet; der Orchestrator hängt nur an der Schnittstelle.

```mermaid
flowchart TB
    app["Tauri-App<br/>wählt beim Start die Engine"]
    orch["Application Orchestrator<br/>kennt nur trait GeometryEngine"]
    geo["geometry<br/>trait GeometryEngine, Solid, WallBody,<br/>DisplayMesh, GeometryError"]
    occt["geometry-occt<br/>OpenCascadeEngine"]
    web["andere Engine, z. B. für das Web<br/>später"]
    kernel["project-kernel"]
    ocrs["opencascade-rs<br/>third_party/"]
    lib["OpenCascade 7.8.1 · C++"]

    app --> orch
    app --> occt
    orch --> geo
    orch --> kernel
    occt --> geo
    web -.-> geo
    geo --> kernel
    occt --> ocrs --> lib

    classDef built fill:#c8e6c9,stroke:#2e7d32,color:#000
    classDef notMvp fill:#eceff1,stroke:#90a4ae,stroke-dasharray:5 4,color:#607d8b
    class app,kernel,orch,geo,occt,ocrs,lib built
    class web notMvp
```

*Pfeil: „hängt ab von“ (Eintrag in `Cargo.toml`). Grün: gebaut. Blau: beschlossen, nicht gebaut. Grau gestrichelt: später. Vom Orchestrator führt kein Pfeil zu OpenCascade.*

*Als Datei: [SVG](diagramme/svg/geometry-crates.svg) · [PNG](diagramme/png/geometry-crates.png)*

| Crate | Inhalt | Trägt ein |
| --- | --- | --- |
| `geometry` | `trait GeometryEngine`, `Solid` (Extrusion eines Profils aus Linien und Bögen, Vereinigung, Differenz, Schnitt mit einer Ebene), `WallBody` mit seinem `Solid`, `DisplayMesh` mit Umwandlung in three.js-JSON, `GeometryError`; Zuordnung der Wand des Project Kernel zu `WallBody`; Vertragstests, die jede Engine bestehen muss | `project-kernel`, `serde_json`; kein OpenCascade |
| `geometry-occt` | `OpenCascadeEngine` mit Prüfung jeder Operation vor OpenCascade, Extrusion, Vereinigung, Differenz, Triangulierung; Messbefehl; Tests mit OpenCascade | `geometry`, `opencascade`, `glam` |
| `application-orchestrator` | Application Orchestrator; nutzt die Engine nur über den Trait | `geometry`, dazu `project-kernel`, `version-control`, `ai-provider`, `remote-host`, `serde`, `serde_json`, `base64`, `json-patch`, `specta` |
| Tauri-App (`formwerk-desktop`) | erzeugt `OpenCascadeEngine` und `GitVersionControl` und übergibt beide dem Orchestrator; trägt dort auch die KI-Anbieter, den Schlüsselbund, den Seitenlader und GitHub ein | `application-orchestrator`, `geometry-occt`, `version-control-git`, `ai-provider`, `ai-claude`, `ai-openai`, `ai-http`, `remote-host`, `remote-github`, `keyring`, `git2`, `serde`, Tauri (`tauri`, `tauri-specta`, `specta`, `specta-typescript`, `tauri-plugin-dialog`) |

- **Engine wechseln:** ein neues Crate, das `GeometryEngine` umsetzt, und eine Zeile in der App. Kernel, Orchestrator, UI und die Projekte (sie speichern nur Parameter) bleiben unverändert.
- **Kein Cargo-Feature:** Cargo vereinigt Features über alle Crates eines Builds; mit einem Feature `occt` in `geometry` hätte bei `cargo test --workspace` auch der Orchestrator OpenCascade (siehe ADR 0003).

### Was die Trennung garantiert

| Mittel | Was es garantiert | Wer es durchsetzt |
| --- | --- | --- |
| **Abhängigkeiten in `Cargo.toml`** | Der Project Kernel hängt nur von `serde` und `serde_json` ab und kann OpenCascade nicht aufrufen. Nur `geometry-occt` trägt `opencascade` ein. | Cargo: Ohne Eintrag kompiliert `use opencascade` nicht |
| **Getrennte Crates** | Der Orchestrator trägt nur `geometry` ein und kann `OpenCascadeEngine` nicht einmal benennen; nur die App kennt OpenCascade. Weder `geometry` noch der Orchestrator haben OpenCascade im Abhängigkeitsbaum. | Cargo; ein Test prüft den Abhängigkeitsbaum von `geometry`, `version-control` und dem Orchestrator (`crates/geometry/tests/dependency_tree.rs`, [ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)) |
| **Eine Richtung** | `geometry-occt` hängt von `geometry` ab, `geometry` vom Kernel, nie umgekehrt. | Cargo lehnt Zyklen zwischen Crates ab; nur Test-Abhängigkeiten (`dev-dependencies`) dürften zurückzeigen |
| **Private Module** | Prüfung, Grundriss und Umwandlung sind private Funktionen von `geometry-occt` und lassen sich nicht direkt aufrufen. Von außen sichtbar sind nur die Typen und Vertragstests aus `geometry` sowie `OpenCascadeEngine` und `StepTimings`. | Rust-Compiler |
| **Neutrale Typen** | Ein- und Ausgabe sind Zahlen, Listen und Text; einen Fehler von OpenCascade gibt `GeometryError::Engine` als Text weiter. Wer die Schnittstelle nutzt, braucht OpenCascade nicht zu kennen. | Nur Konvention und Review: Der Compiler ließe Typen von OpenCascade in der Schnittstelle zu |
| **Trait-Objekt** | `wall_meshes` nimmt `&dyn GeometryEngine` und läuft mit jeder Engine, auch mit einer Test-Engine. | Rust-Compiler |
| **Test an der Seam** | `crates/geometry-occt/tests/display_mesh.rs` (Seam G, [ADR 0001](../../docs/adr/0001-teststrategie.md)) vergleicht jedes Mesh mit Hüllquader und Volumen, die der Kernel für dieselbe Wand ableitet, und belegt jede Prüfung vor OpenCascade mit ungültiger Eingabe. | CI |
| **Vertragstests** | Jede Engine liefert dasselbe: Bauteil-ID am Mesh, Indizes im Bereich, Normalen mit Länge 1, Hüllquader und Volumen passend zur Wand, Modellkanten auf dem Mesh und vollständig (`geometry::contract`). `geometry` führt sie mit einer Test-Engine ohne OpenCascade aus, `geometry-occt` mit `OpenCascadeEngine`. | CI; eine neue Engine ruft sie in ihren eigenen Tests auf |

**Nicht garantiert:**

- **Trennung zur Laufzeit.** OpenCascade läuft im selben Prozess wie Kernel und Orchestrator. Eine C++-Ausnahme beendet das ganze Programm; davor schützt nur die Prüfung jeder Eingabe, bevor OpenCascade sie sieht ([ADR 0002](../../docs/adr/0002-opencascade-binding-und-build.md#triangulierung-und-ausnahmen)).
- **Der Kernel als einziger Leser.** `ProjectRecord::json` gibt das rohe JSON jedes Records heraus. Dass nur der Kernel Records auslegt, ist deshalb eine Regel, keine Sperre. Seit M1 hält sich auch `geometry` daran: Es bekommt die Wand als typisierte Wandparameter (①, [ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md)) und liest keine Records mehr; in P1 las es das JSON der Wand selbst.
- **Eine Schnittstelle ohne Bauteile** (entschieden in [ADR 0006](../../docs/adr/0006-geometry-engine-mit-allgemeinen-operationen.md)). `GeometryEngine` hat allgemeine Operationen statt einer Methode pro Bauteil: Sie macht aus einem `Solid` (Extrusion eines Profils aus Linien und echten Bögen, Vereinigung, Differenz, Schnitt mit einer Ebene) ein `DisplayMesh`. Wie aus Achse und Dicke der Grundriss wird, steht in neutralem Code in `geometry` (`WallBody::solid`); eine zweite Engine muss nur die Operationen können und die Vertragstests bestehen. Decke, Fenster, Tür und Dach kommen als neutraler Code dazu, der einen `Solid` baut. Exakte Geometrie (B-Rep) für IFC und STEP kann später als zweite Methode auf demselben Baum dazukommen. Die Flächen tragen Namen durch die Engine: neutrale Texte je Kante des Profils und je Deckel, die *Union* und *Difference* behalten und nach denen das `DisplayMesh` seine Dreiecke gruppiert ([ADR 0007](../../docs/adr/0007-flaechen-tragen-namen.md), [#169](https://github.com/ghostcrawler24/Formwerk/issues/169)).

## Viewport als abgeschlossene Komponente

Der Renderer läuft technisch in der UI: three.js hängt ein `<canvas>` in den Viewport-Bereich der Seite. Damit die UI und die Engine trotzdem getrennt bleiben, ist der Viewport eine **abgeschlossene Komponente** mit kleiner Schnittstelle:

```
Backend ──(Anzeige-Daten über BackendClient)──► UI ──► Viewport.setScene(...)
Werkzeug in der UI ──► Viewport.setPreview(Formen: Linie, Rechteck, verschobene Umrisse; oder keine)
Auswahl in der UI ──► Viewport.setHighlighted(IDs, die hervorgehoben sind; bei Wänden mit Bezugslinie und Endpunkten)
Viewport ──(Klick auf Bauteil)──► onPick("wall-001", Klick, Hotspots: Endpunkt, Bezugslinie, Körper mit Wand-ID) ──► UI ──► Absicht über BackendClient ans Backend
Viewport ──(Zeiger bewegt / geklickt)──► onPointer(Punkt in Projektkoordinaten, Meter; Shift; Maßstab) ──► Werkzeug in der UI
Viewport ──(Ziehen mit der linken Taste)──► onDrag(Ecken; beim Loslassen berührte IDs) ──► Werkzeug in der UI
```

- Die übrige UI weiß nicht, welche Engine im Viewport zeichnet. Außer dem Viewport importiert kein Modul der UI three.js; ein Test in `app/tests/three-boundary.test.ts` prüft das.
- Die Engine kennt nur Anzeige-Daten und IDs, keine Projektlogik und keinen UI-Zustand.
- Das Backend schickt Daten, keine three.js-Objekte.
- Der Viewport hat keine Logik der Auswahl und der Werkzeuge: Er meldet bei einem Klick, welche **Hotspots** der Zeiger trifft (Endpunkte der Achse einer Wand mit einem Fangradius von 6 px auf dem Bildschirm, dann ihre Bezugslinie zwischen den Enden in einem Streifen von ±3 px mit dem Punkt darauf, dann der Körper, neben jedem Körper auch bis 3 px außerhalb einer Längskante, die nicht die Bezugslinie ist; dazu bekommt er mit der Szene je Wand Achse, Dicke und Bezugsseite). Was ein Hotspot startet, entscheidet die UI außerhalb des Viewports ([#50](https://github.com/ghostcrawler24/Formwerk/issues/50); seit [#58](https://github.com/ghostcrawler24/Formwerk/issues/58) direkt, ohne Pet Palette, und ohne Längskanten als eigene Hotspots, eine Längskante ist Körper). Die Bezugslinie ist seit [#59](https://github.com/ghostcrawler24/Formwerk/issues/59) eine eigene Art (*Wand teilen*); eine neue Stelle ist eine neue Art von Hotspot.
- Bei hervorgehobenen Wänden zeigt der Viewport die **Bezugslinie** (die Achse aus der Szene) und ihre beiden Endpunkte als anfassbare Punkte, Quadrate von 7 px bei jedem Zoom, in `--accent` über der Szene ([#56](https://github.com/ghostcrawler24/Formwerk/issues/56)). Welche Wände das sind, folgt allein aus `setHighlighted` und der Szene; eine Wand ohne Umriss im Grundriss zeigt keine.
- Der Renderer lässt sich abschalten. Szenenaufbau (ein Objekt pro Bauteil), Bezugslinien, Klick auf Bauteil samt Hotspots und Umrechnung in Projektkoordinaten laufen auch ohne ihn, deshalb lassen sie sich in jsdom ohne WebGL testen (Seam C in [ADR 0001](../../docs/adr/0001-teststrategie.md)).

**Gebaut in M1** ([#30](https://github.com/ghostcrawler24/Formwerk/issues/30)): der Grundriss, eine orthografische Draufsicht auf die Anzeige-Meshes (Blick von oben auf Z) mit Verschieben über die mittlere Maustaste und Zoom mit dem Mausrad. Er zeichnet über WebGL2; WebGPU kommt später.

**Grundriss-Schnitt, gebaut in M3** ([#70](https://github.com/ghostcrawler24/Formwerk/issues/70)): Der Grundriss zeichnet Wände wie einen Plan statt als Draufsicht auf die Meshes.

- **Schnittebene:** 1,10 m über der Höhenlage des Storey, fest in M3 (`geometry::CUT_PLANE_HEIGHT`); einstellbar wird sie mit den Views (M14).
- **Neutraler Code in `geometry`:** `WallBody::plan_cut(z)` liefert ohne Engine, was der Grundriss von einer Wand zeigt: Schneidet die Ebene die Wand (Unterkante ≤ z < Oberkante), je Schicht ein Polygon von der linken zur rechten Fläche, benachbarte Schichten mit gleichem Baustoff als ein Polygon ohne Trennlinie; liegt die Wand darunter, ihr Umriss als Ansichtslinie; liegt sie darüber, nichts. Bögen werden für die Anzeige in Polylinien mit höchstens 1 mm Sehnenabstand zerlegt (`CHORD_TOLERANCE`).
- **Szene** (je Storey; so gebaut für die Wände mit Mesh, seit M5 kommen Decken und Öffnungen dazu, `StoreyScene.slabs` und `openings`): `cutPolygons` (je Schnittfläche mit Baustoff Polygon, Schichtindizes, Muster-ID aus `cutHatchRef`, Vorder- und Hintergrundstift aus `cutForegroundPen`/`cutBackgroundPen` des Baustoffs), `outlines` (Umriss jeder Schnittfläche, `cut`, und Ansichtslinien, `view`, im Konturstift `parameters.cutContourPen`, Standard 1) und die Tabellen `hatchPatterns` (die verwendeten Muster) und `pens` (die verwendeten Stifte des ersten Stiftsets; seit [#185](https://github.com/ghostcrawler24/Formwerk/issues/185) des für die View gewählten Sets, `penSetId`). Das Set wählt die UI je View über `change_saved_view`; der Orchestrator merkt es sich für die Sitzung, eine Saved View speichert es. Jede offene Saved View hat ihre eigene Szene ihres Geschosses (`ProjectState.viewScenes`, [#583](https://github.com/ghostcrawler24/Formwerk/issues/583)), mit denselben Körpern wie die Szene des Geschosses (nur eine Wand, in der ihr Umbau-Filter ein Fenster ausblendet, hat [einen eigenen](#wand-ohne-loch)). Das weicht vom Spec von M3.4 ([#167](https://github.com/ghostcrawler24/Formwerk/issues/167)) ab, nach dem die Anfrage der Szene die ID des Sets mitbringt: So tragen auch die Szenen nach einer Änderung, Rückgängig und Wiederholen das gewählte Set (siehe [Stiftsets](../zeichenwerkzeuge/cad-attribute.md#stiftsets)). Die Stifte und Muster legt der Kernel aus (`derive_cut_fills`, `derive_hatch_patterns`, `derive_pens`). Eine Fläche ohne Baustoff, oder mit einem Baustoff ohne lesbares Muster, hat nur ihren Umriss. Die Schnitte rechnet der Orchestrator ohne Engine; seit [#624](https://github.com/ghostcrawler24/Formwerk/issues/624) merkt er sich die Teile je Bauteil und nennt sie mit einem Plan Key (`planKeys`, je Bauteil einer; [ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md#plan-key-und-gemerkter-grundriss)).
- **Viewport:** Hintergrund (Hintergrundstift oder transparent), darüber die Vollfläche oder die Linienscharen im Vordergrundstift mit der Deckkraft des Musters, darüber die Umrisse. Stiftdicken gelten seit [#193](https://github.com/ghostcrawler24/Formwerk/issues/193) im **Papiermaßstab** des Grundrisses (Standard 1:100: 0,25 mm sind 0,025 m im Modell, bei 1:50 0,0125 m), mindestens 1 px; der Zoom ändert sie im Modell nicht (siehe [Darstellung im Grundriss](../ui/ui-README.md#m34-darstellung-im-grundriss)). Den Maßstab setzt die UI mit `Viewport.setPaperScale(n)`; er ist reine Darstellung. Papiergebundene Muster haben ihren Abstand in mm auf dem Papier in diesem Maßstab (bis #193 in mm auf dem Bildschirm, wodurch Schraffuren beim Hineinzoomen fast schwarz wurden); modellgebundene haben ihre echte Größe in m. Linienscharen sind am Projektursprung ausgerichtet. Getroffen wird ein Bauteil innerhalb seiner Umrisse; eine Wand über der Schnittebene erscheint nicht und hat keine Hotspots. `outlines` ist Pflicht: Was keinen Umriss hat, zeigt der Grundriss nicht (bis [#664](https://github.com/ghostcrawler24/Formwerk/issues/664) zeigte eine Szene ohne `outlines` die Meshes von oben).
- **Linien nach Art** (seit [#170](https://github.com/ghostcrawler24/Formwerk/issues/170)): `WallBody::plan_lines(z)` liefert die Linien einer Wand getrennt nach Kontur, Schichtlinie, Endlinie und Ansichtslinie (siehe [Wand, Ecken und Anschlüsse](../zeichenwerkzeuge/wand.md)). Die Szene trägt sie als `lines` (`entityId`, `points` als offene Polylinie, eine geschlossene wiederholt ihren ersten Punkt, `pen`, `kind`, `layer`). Hat eine Szene `lines`, zeichnet der Viewport diese statt der Umrisse; die Umrisse geben dann nur die Fläche, die ein Klick trifft, und die Vorschau. Im Inhalt für Tests nennt `plan.lines` je gezeichnete Linie ihre Art.
- **Linientypen** (seit [#178](https://github.com/ghostcrawler24/Formwerk/issues/178)): Jede Linie der Szene nennt ihren Linientyp (`lineType`, `null` = durchgezogen), die Szene die verwendeten Linientypen (`lineTypes`: `id`, `kind`, `dashes: [{ dash, gap }]`, `scale`). Der Viewport zeichnet eine gestrichelte Linie in Strichen, ab dem ersten Punkt und über Ecken weiter, seit [#660](https://github.com/ghostcrawler24/Formwerk/issues/660) im Shader (siehe unten; `dashSegments` in `PlanGeometry.ts` rechnet dasselbe für den Inhalt der Tests); Papier-Längen gelten wie Stiftdicken im Papiermaßstab (`dashLength`, 3 mm sind bei 1:100 0,3 m im Modell, seit [#193](https://github.com/ghostcrawler24/Formwerk/issues/193) im gewählten Maßstab), Modell-Längen in m, beim Zoomen unverändert im Modell. Im Inhalt für Tests trägt eine gestrichelte Linie zusätzlich `dashes` (Strich und Lücke in m im Modell) und `pieces` (Zahl der gezeichneten Stücke). Ein geänderter Linientyp schickt keine Wand an die Engine: Linientypen stehen nicht im Cache-Key, nur der Verweis in der Bauteil-Datei.
- **Ausrichtung der Schraffur** (seit [#182](https://github.com/ghostcrawler24/Formwerk/issues/182)): Jede Schnittfläche trägt die Ausrichtung ihres Musters, `hatchOrientation` mit `origin`, `xAxis` und `yAxis` (`SceneHatchOrientation`): Ursprung und Achsen der Koordinaten des Musters, in denen Winkel, Abstand und Versatz der Linienscharen gelten; der Punkt (u, v) des Musters liegt bei `origin + u · xAxis + v · yAxis`. Der Orchestrator setzt sie aus `parameters.hatchOrientation` der Wand: *global* der Projektursprung mit x und y (wie bisher), *am Element* der Anfang der Achse, `xAxis` entlang der Achse (beim Bogen entlang der Sehne) und `yAxis` links davon, beide 1 lang. Der Viewport zeichnet **jede** Schraffur über diese allgemeine Ausrichtung (jede Ecke der Fläche trägt ihre Koordinate im Muster, die Linienscharen findet dort der Shader, siehe unten); gedrehte, gestreckte oder schiefe Achsen gehen gleich, sodass die verzerrte Ausrichtung (M5, M12, M13) nur Daten braucht. Fehlt sie an einer Fläche, gilt global. Schraffuren werden **immer echt** gezeichnet: Linienscharen enger als ein Pixel bleiben stehen (vorher fielen sie weg und nur der Hintergrund blieb). Tests lesen die Linien einer Fläche mit `drawnHatchLines` (`app/tests/planAreas.ts`) aus Puffer und Tabelle.
- **Anschlüsse von Mehrschicht- und einschichtiger Wand** (seit [#191](https://github.com/ghostcrawler24/Formwerk/issues/191)): An L-Ecke und T-Anschluss trägt jede Schnittfläche Muster und Stifte ihres Baustoffs, keine fehlt und keine liegt doppelt. Ein Stück einer ausgesparten Schicht ohne Länge (stoßende Wand bündig an der Fläche, an der die Schicht an einer L-Ecke endet) entfällt in `plan_cut`, `plan_lines` und den Körpern, statt den Körper für die Engine ungültig zu machen; vorher fehlte die Wand dann ganz, auch im Grundriss, weil die Szene nur Wände mit Mesh zeigt (Einzelheiten unter [Wand, Ecken und Anschlüsse](../zeichenwerkzeuge/wand.md)).

**Gebaut in M3** ([#77](https://github.com/ghostcrawler24/Formwerk/issues/77)): die 3D-View im selben Modul (`ModelViewport`), eine perspektivische Kamera, die um einen Zielpunkt kreist: Ziehen mit der linken Maustaste dreht, die mittlere Maustaste verschiebt, das Mausrad zoomt zum Zielpunkt hin. Sie zeigt die Szene „alle Storeys“ *einfach schattiert* oder *voll gerendert* (seit [#78](https://github.com/ghostcrawler24/Formwerk/issues/78), siehe [Darstellungsarten](#darstellungsarten-der-3d-view)). Ein Klick meldet das getroffene Bauteil, ein Doppelklick das Bauteil, dessen Einstellungen sich öffnen sollen; Bearbeiten geht nur im Grundriss. Auch sie lässt sich ohne Renderer in jsdom testen.

**Nur neue Meshes** ([#621](https://github.com/ghostcrawler24/Formwerk/issues/621)): `ModelViewport.setScene` baut nicht mehr die ganze Szene neu. Eine Tabelle `meshKey` → Flächen und Kanten (`app/src/viewport/MeshTable.ts`) hält die Geometrie, solange die Szene den [Mesh Key](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md#mesh-key-und-mesh-store) nennt; gebaut wird nur, was neu ist, und was wegfällt, wird sofort freigegeben. Die Objekte bleiben eins pro Bauteil-ID. Hervorheben, Drahtmodell, Marken, Vergleich, Farben und Darstellungsart wechseln nur Material und Sichtbarkeit. Die Kanten sind die **Modellkanten** aus der Geometry Engine. Den Mesh-Store der UI kennt der Viewport nicht: Er bekommt eine Funktion `geometryOf(meshKey)` und zeichnet direkt aus deren Arrays. Vergleich, Marken eines Merge und Vorschau der KI nehmen ihre Meshes aus derselben Tabelle ([#622](https://github.com/ghostcrawler24/Formwerk/issues/622)), auch im Grundriss, wo sie ohne Umrisse gebraucht werden. Fehlt ein Mesh in `geometryOf`, zeichnet der Viewport dafür nichts und fragt mit der nächsten Szene erneut.

<a id="wand-ohne-loch"></a>**Wand ohne das Loch einer ausgeblendeten Öffnung** ([#655](https://github.com/ghostcrawler24/Formwerk/issues/655)): Blendet der [Umbau-Filter](../zeichenwerkzeuge/cad-attribute.md#umbau-filter) einer Szene ein Fenster oder eine Tür aus, deren Wand sie zeigt, nennt sie für die Wand einen zweiten Körper ohne dieses Loch, beim Eckfenster für beide Wände, samt Modellkanten. Das gilt in jeder Szene mit einem Umbau-Filter: 3D und die 3D-View eines Branches mit dem der Sitzung, die Szene eines Geschosses und einer offenen Saved View mit dem ihrer View. `ComponentSource::with_closed_openings` gibt die Wand ohne die Löcher; ihr Cache-Key ist der der Wand und dahinter die IDs der geschlossenen Öffnungen dieser Wand, und aus ihm folgt wie immer der Mesh Key. Ohne geschlossene Öffnung bleiben Körper und Schlüssel, wie sie sind. Beide Körper liegen im selben Mesh-Speicher: Gerechnet wird nur die Wand mit der ausgeblendeten Öffnung, und nur einmal, solange die Wand so im Projekt steht: Ein Filter hin und zurück rechnet nichts neu ([#666](https://github.com/ghostcrawler24/Formwerk/issues/666)). Der Körper mit allen Löchern wird weiter mitgerechnet, damit der Geometrie-Hinweis einer Wand nicht am Filter hängt. Der Viewport merkt davon nur den anderen Mesh Key.

**Nur geänderte Bauteile im Grundriss** ([#625](https://github.com/ghostcrawler24/Formwerk/issues/625)): `PlanShapes` (`app/src/viewport/PlanShapes.ts`) behält die Bereiche eines Bauteils in den Puffern der Hintergründe, der Vollflächen und Schraffuren, der Pick-Flächen und der Linien, solange sein Plan-Geometrie-Schlüssel (`geometryKey`) gleich bleibt, auch während es ausgeblendet ist (seit [#666](https://github.com/ghostcrawler24/Formwerk/issues/666), höchstens 5000 nicht gezeigte Formen); ohne Schlüssel schreibt es das Bauteil mit jeder Szene neu. Was nicht im Schlüssel steht, bringt es am Vorhandenen nach: Stiftset, Umbau- und Vergleichsfarben schreiben nur Farbe und Breite im Puffer, die Hervorhebung nur ihren eigenen Index; Papiermaßstab, Zoom und *Dünne Linien* bauen nichts. Der Platz in der Szene steht nur im Index des Puffers, egal wo die Vertices liegen. Der Viewport kopiert die Szene nicht und verändert sie nie; wer sie übergibt, darf sie danach auch nicht mehr verändern.

**Linien des Grundrisses in einem Puffer** ([#660](https://github.com/ghostcrawler24/Formwerk/issues/660), erster Teil von [ADR 0024](../../docs/adr/0024-2d-renderer-und-view-cache.md)): Alle Linien eines Geschosses liegen in einem Puffer und sind ein Draw Call; das Modul ist `app/src/viewport/plan2d/`.

- **Puffer** (`StoreyBuffer` mit `LINE_LAYOUT`): Jedes gerade Stück sind vier Vertices mit Lage, Richtung, Seite und Lauflänge (Geometrie) sowie Farbe, Deckkraft, Stiftbreite in mm und Zeile des Linientyps (Darstellung). Jedes Bauteil hat einen Bereich; eine Änderung lädt nur ihn. Er kommt in die erste passende Lücke, sonst ans Ende. Reicht der Platz nicht, entsteht ein Puffer mit der anderthalbfachen Größe ohne Lücken, ebenso bei mehr als einem Drittel Lücken (ab 1024 Stücken). Die Reihenfolge der Szene steht nur im Index.
- **Shader** (`LineMaterials`): Er schiebt die Vertices um die halbe Breite nach außen (Stift-mm im Papiermaßstab, mindestens 1 px, mit *Dünne Linien* genau 1 px) und sucht die Striche in einer kleinen Tabelle der Linientypen. Zoom, *Dünne Linien* und Papiermaßstab setzen nur Werte. Enden von Strichen glättet er selbst an vier Stellen je Pixel, weil MSAA nur Kanten von Dreiecken glättet.
- **Hervorhebung:** ein zweiter Index auf dieselben Vertices, in einer Farbe über dem ganzen Grundriss gezeichnet.
- **Genauigkeit:** Alle Puffer eines Geschosses zählen ab einem gemeinsamen Ursprung (`PlanOrigin`) nahe der Mitte des Grundrisses, auf ganze Meter gerundet; er rückt nach, wenn sie über 250 m gewandert ist. Die Umrisse, die die Vorschau verschiebt, zählen ab einer Ecke ihres Bauteils. Unterlage, Überlagerungen, Marken, Vergleich und Approval-Vorschau zählen ab demselben Ursprung (seit [#664](https://github.com/ghostcrawler24/Formwerk/issues/664)); die Szene führt ihn, ohne Szene die erste dieser Quellen.
- **Geprüft:** Puffer, Bereiche, Index und die Formeln des Shaders (in TypeScript daneben) in Vitest. Das Bild selbst belegt der [Bildvergleich](performance.md#74-schraffuren) an `Test-8` im Fenster: 216 von 216 Bildern in der Grenze.

**Vollflächen und Schraffuren in einem Puffer** ([#661](https://github.com/ghostcrawler24/Formwerk/issues/661), zweiter Teil von ADR 0024): Alle Vollflächen und Schraffuren eines Geschosses liegen in einem zweiten Puffer derselben Bauart und sind ein Draw Call. Niemand schneidet mehr Schraffurlinien: Gezeichnet werden die Dreiecke der Fläche, die Linien findet der Shader.

- **Puffer** (`StoreyBuffer` mit `AREA_LAYOUT`): Jede Ecke der Fläche trägt ihre Lage, ihre Koordinate im Muster und deren Änderung je Meter (die Achsen, auch schiefe), dazu Farbe, Deckkraft, Stiftbreite und Zeile des Musters. Die Dreiecke liefert seit #663 das Backend (siehe unten).
- **Tabelle der Muster** (`HatchTable`): eine Textur mit Richtung, Abstand und Versatz je Linienschar, in f64 gerechnet. Ein anderer Papiermaßstab schreibt nur sie. *Am Element* und *verzerrt* zählt die Koordinate ab dem Ursprung der Schraffur, *global* ab dem des Geschosses; dafür hat jedes Muster zwei Zeilen, und die zweite trägt den Rest bis zum Projekt-Nullpunkt im Versatz.
- **Shader** (`AreaMaterials`): Er zählt an den vier Stellen, an denen auch MSAA einen Pixel abtastet, wie viele Schraffurlinien darüber liegen, und mischt sie wie übereinander gezeichnete Linien: *n* Lagen mit Deckkraft α geben 1 − (1 − α)ⁿ. Gezeichnet werden nur die bedeckten Stellen (`drawSamples`, `OES_sample_variables`), sonst mischte sich der Pixel mit einer Linie daneben zu dunkel. Das ist der erste Ausweg aus ADR 0024; das zuerst vorgesehene Integral über den Pixel war im Vergleich zu weit vom bisherigen Bild ([Zahlen](performance.md#74-schraffuren)).
- **Immer echt** ([#182](https://github.com/ghostcrawler24/Formwerk/issues/182)): keine Schwelle, kein Ausblenden, keine Ersatzfläche; für dichte Muster gilt dieselbe Rechnung.
- **Rand:** Die Schraffur endet an der Fläche. Bis dahin ragte sie um die halbe Stiftbreite darüber hinaus; meist verdeckt das die Umrisslinie.
- **Geprüft:** in Vitest Puffer, Bereiche, Index, Tabelle und die Formel des Shaders (in TypeScript daneben) gegen die geschnittenen Linien von `hatchSegments`; einmalig das Bild einer künstlichen Szene, mit Software gerendert; dazu der [Bildvergleich](performance.md#74-schraffuren) an `Test-8` im Fenster.

**Hintergründe, Pick-Flächen und Auswahl** ([#663](https://github.com/ghostcrawler24/Formwerk/issues/663), dritter Teil von ADR 0024): Auch sie liegen in Puffern derselben Bauart mit demselben Ursprung. Ein Geschoss braucht so drei Draw Calls, mit einer Auswahl fünf.

- **Hintergründe** (`BACKGROUND_LAYOUT`): Lage und Farbe je Ecke, unter allen Vollflächen und Schraffuren. Umbau- und Vergleichsfarben tönen sie nicht.
- **Pick-Flächen** (`PICK_LAYOUT`): nur die Lage. Gezeichnet werden sie nur für hervorgehobene Bauteile, als Tönung; den Klick rechnet der Viewport aus den Umrissen der Szene.
- **Auswahl als Overlay:** Tönung und Linien der hervorgehobenen Bauteile haben je einen eigenen Index auf die Vertices ihrer Rolle und liegen über dem ganzen Grundriss. Puffer und Indizes der Zeichnung bleiben, wie sie sind.
- **Dreiecke aus dem Backend:** `planKeys[].geometryKey` nennt den Plan-Geometrie-Schlüssel, die Option `planGeometryOf` des Viewports gibt die Dreiecke aus dem Mesh-Store: die n-te Füllung ist die der n-ten Schnittfläche des Bauteils, der n-te Umriss die seines n-ten Umrisses. Ihr Anker wird in f64 auf den Ursprung umgerechnet. Ohne Schlüssel schneidet der Viewport selbst, nur in `ComponentTriangles.ts`.
- **Geprüft:** Bereiche, Index, Reihenfolge, Zahl der Draw Calls und Genauigkeit in Vitest. Bild, Zeiten und der Abgleich mit den Zählern des Renderers stehen im Fenster an `Test-8` noch aus.

**Alles neben der Szene auf demselben Weg** ([#664](https://github.com/ghostcrawler24/Formwerk/issues/664), vierter Teil von ADR 0024): *Unterlage* (*Durchscheinen*), überlagerte Branches, Marken eines Merge, was der Vergleich aus der Basis zeichnet und die Approval-Vorschau liegen in Puffern derselben Bauart (`PlanOutlines`). Jede dieser Quellen hat höchstens zwei: ihre Füllungen und darüber ihre Linien, alle einen Gerätepixel breit, bei jeder Skalierung von Windows. Die Linien der Szene selbst sind mindestens einen CSS-Pixel breit.

| Quelle | Linien | Füllung | Draw Calls bei jeder Größe | Reihenfolge |
|---|---|---|---|---|
| Unterlage | `--dim`, 50 % | keine | 1 | unter allem |
| überlagerte Branches | Farbe des Branches, 85 % | keine | 1 für alle zusammen | über der Unterlage, unter der Szene |
| Approval-Vorschau | `--accent`, Gelöschtes `--dim` und gestrichelt | keine | 1 | über der Szene und ihrer Auswahl, unter Werkzeug-Vorschau, Bezugslinien und Griffen |
| Marken eines Merge | Diff-Farben, Gelöschtes gestrichelt | 35 %, Gelöschtes keine | höchstens 2 | darüber |
| Vergleich, aus der Basis | Farbe für Gelöschtes | nur Gelöschtes, 25 % | höchstens 2 | darüber |

- **Vergleich ein und aus** baut und schreibt keine Geometrie der Zeichnung, nur ihre Farben. Gelöschtes und der alte Stand von Geändertem kommen als eigene Quelle dazu.
- **Ausgeschaltet** wird eine Quelle nur ausgeblendet: kein Draw Call, kein Treffer. Ihre Puffer behalten den zuletzt gezeigten Inhalt. Kommt derselbe wieder, wird nichts gebaut oder geschrieben; kommt ein anderer, nur was sich unterscheidet. Frei wird alles, wenn die View schließt.
- **Dreiecke** kommen aus dem Backend: beim Vergleich unter `basePlanKeys`, beim Merge unter den `planKeys` der Seite und `deletedPlanKeys`. Unterlage, Überlagerungen und Approval-Vorschau zeichnen nur Linien und brauchen keine; ihre Schlüssel sagen nur, welche Bereiche bleiben.
- **Aussparungen** bleiben in der Füllung frei: Marken und Vergleich nehmen die Dreiecke `areas` der `PlanGeometry`, den Umriss ohne seine Aussparungen. Der Klick rechnet weiter mit dem ganzen Umriss, er trifft eine Decke also auch in ihrer Aussparung.
- **Bauteile ohne Umriss** erscheinen im Grundriss nicht, seit #664 auch nicht in Vergleich und Merge. Keinen Umriss hat, was ganz über der Schnittebene liegt (1,10 m über dem Geschoss), z. B. eine Decke mit Unterkante bei 2,50 m. Vorher zeichneten Vergleich und Merge dafür die Kanten des 3D-Körpers in den Plan. Der Grund: Ein Vergleich soll nur zeigen, was der Grundriss selbst zeigt, und dafür keine Meshes laden. Die 3D-View zeigt solche Bauteile in beiden Fällen.
- **Der Grundriss kennt keine Anzeige-Meshes mehr.** Zeichnung, Klick und Rechteck rechnen nur mit den Umrissen. Liegen Bauteile übereinander, kommt das erste der Szene zuerst, eine deckungsgleiche Kopie vor ihrem Original. Vergleich und Merge laden Meshes nur für 3D.
- **Geprüft:** in Vitest Puffer, Farben, Reihenfolge, Zahl der Draw Calls bei 4 und 400 Bauteilen und Koordinaten weit vom Ursprung. **Noch offen:** das Bild im Fenster, vor allem Ecken durchscheinender Linien und die Striche von Gelöschtem.

**Ein Renderer für alle Grundrisse** ([#665](https://github.com/ghostcrawler24/Formwerk/issues/665), fünfter Teil von ADR 0024): Bis dahin legte jeder Grundriss einen eigenen WebGL-Kontext an, bei jedem Wechsel des Geschosses neu, samt Shadern und Puffern.

- **Ein Kontext** (`PlanRenderer`): Er zeichnet auf ein unsichtbares Canvas, unten links in der Größe der Ansicht, und kopiert das Bild im selben Frame mit `drawImage` in das 2D-Canvas der Ansicht. Das unsichtbare Canvas ist so groß wie die größte Ansicht und wächst nur. Jede Ansicht zeichnet nur, wenn sich bei ihr etwas ändert; zwei nebeneinander stören sich nicht. Der Renderer entsteht mit dem ersten Grundriss und endet mit dem letzten offenen. MSAA (4x) bleibt.
- **Die Puffer gehören der offenen View** (`PlanDrawing`), nicht der gerade eingehängten Komponente. Der Tab sagt mit einem `AbortSignal`, wie lange er offen ist (`useTabLifetime`). Kommt ein anderer nach vorn, bleiben die Puffer liegen; kommt er zurück, schreibt der Viewport nur, was sich inzwischen geändert hat. Ein geschlossener Tab gibt sie frei. In einem Merge hat jede Ansicht je Geschoss eigene.
- **Was der Nutzer in einer View tut, bleibt davon getrennt:** Ausschnitt, Zoom, Auswahl, Raster und Vorschau setzt jeder Viewport neu, wie bisher.
- **Verlorener Kontext:** Die Ansichten zeigen ihr letztes Bild weiter. Gibt der Browser den Kontext zurück, zeichnen alle neu, aus den Puffern im Speicher. Kommt er nach 3 s nicht zurück, sagt die Ansicht das, und *Neu zeichnen* legt einen neuen Renderer an.
- **Andere Skalierung im Betrieb** (anderer Monitor, Dock, Windows-Skalierung): `onPixelRatioChange` meldet sie allen offenen Grundrissen und der 3D-View. Sie zeichnen im nächsten Frame scharf neu, mit neuer Größe des Canvas und neuem `devicePixel` im Shader; gebaut wird nichts.
- **Grenzen:** Zwei Views desselben Geschosses haben noch je eigene Puffer; geteilt werden sie mit dem Layout (M14). Die 3D-View behält ihren eigenen Kontext.
- **Geprüft:** in Vitest mit einem Ersatz für `WebGLRenderer`, der Renderer, Bilder und Kopien zählt. **Noch offen:** im Fenster die Zahl der Kontexte, das Bild und die Dauer der Kopie (Annahme im ADR: höchstens etwa 2 ms).

**2D-Renderer, beschlossen für M29** ([ADR 0024](../../docs/adr/0024-2d-renderer-und-view-cache.md), gebaut für den Grundriss): Grundriss, Schnitt, Ansicht und Layout zeichnet ein gemeinsamer Renderer mit einem WebGL-Kontext. Er hält je Rolle und Geschoss einen Puffer mit einem Bereich pro Bauteil und rechnet Linienbreite, Striche und Schraffuren im Shader. Geometrie und Darstellung sind getrennt; ein Layout zeigt dieselben Puffer in seinem Maßstab. Der Export nimmt nie das Bild, sondern Segmente und exakte Verdeckung aus dem Backend. Gebaut davon ([#662](https://github.com/ghostcrawler24/Formwerk/issues/662)): Die Dreiecke der Schnittflächen und Umrisse rechnet das Backend, einmal je Form, und liefert sie unter dem Plan-Geometrie-Schlüssel (`planKeys[].geometryKey`) über `meshes(keys)` ([Performance › 7.6](performance.md#76-füllflächen-und-pick-flächen)); ein Export kann dieselben nehmen.

Schnittstelle und Bedienung im Einzelnen: *Viewport* in [`app/README.md`](../../app/README.md#viewport).

So lässt sich die Engine austauschen, ohne die restliche UI anzufassen. Weil three.js überall im Browser läuft, funktioniert derselbe Viewport auf Desktop, Web und iPad (siehe [Plattformen](plattformen.md)).

## Darstellungsarten der 3D-View

**Stand:** Beschlossen am 16.10.2026, gebaut in M3: *einfach schattiert* mit [#77](https://github.com/ghostcrawler24/Formwerk/issues/77), *voll gerendert* und der Schalter mit [#78](https://github.com/ghostcrawler24/Formwerk/issues/78).

- **Schalter:** Der Tab *3D* zeigt oben links die Darstellungsart *Einfach schattiert* / *Voll gerendert*. Die Wahl gilt pro Tab, solange das Projekt offen ist, auch wenn man zwischendurch einen Grundriss anzeigt. Sie steht nicht im Projekt und geht nicht ans Backend; ein neu geöffnetes Projekt beginnt *einfach schattiert*.
- **Einfach schattiert, wie gebaut:** jede Schicht in der Farbe ihrer Oberfläche (ohne Oberfläche ein neutrales Grau, `#c8c8c8`), beleuchtet von einem weichen Himmel- und Bodenlicht und einem Licht von der Kamera, mit dünnen Kanten; keine Schatten.
- **Voll gerendert, wie gebaut:** PBR-Material (`MeshStandardMaterial` von three.js) je Oberfläche: Farbe, Rauheit, Metall und Deckkraft = 1 − Transparenz; eine transparente Schicht schreibt keine Tiefe, damit das Dahinterliegende sichtbar bleibt. Eine mitgelieferte Textur (`builtin:<name>`) wird per **Box Mapping** aufgebracht: Jeder Eckpunkt wird entlang der Hauptachse seiner Normalen projiziert (Flächen nach oben/unten auf x und y, Flächen in x-Richtung auf y und z, in y-Richtung auf x und z); die Textur des Materials wiederholt sich so, dass eine Wiederholung `textureSize` Meter abdeckt. Die Texturgröße steckt also im Material, nicht in der Geometrie. Die Farbe der Oberfläche tönt die Textur. Licht: eine Sonne von Südwesten und schräg oben, die Schatten auf das Modell und auf einen unsichtbaren Boden knapp unter dem Modell wirft, dazu schwächeres Himmel- und Kameralicht; keine Kanten. Seit [#188](https://github.com/ghostcrawler24/Formwerk/issues/188) leuchtet eine Oberfläche mit `emission` in deren Farbe und Stärke (`emissive`, `emissiveIntensity`), und mit `textureAlpha` schneidet das Material Pixel der Textur unter 50 % Alpha aus (`alphaTest` 0,5, auch im Schatten); ohne `textureAlpha` ist jedes Pixel der Textur deckend.
- **Material je Seite** (seit [#187](https://github.com/ghostcrawler24/Formwerk/issues/187)): Ein Mesh mit Flächengruppen (`MeshGeometry.groups`, bis #623 `SceneMesh.groups`, [ADR 0007](../../docs/adr/0007-flaechen-tragen-namen.md)) bekommt je Gruppe das Material ihrer Oberfläche (`BufferGeometry.groups` mit einem Material-Array), in beiden Darstellungsarten; jede Gruppe zeigt ihre Textur in der Texturgröße ihrer Oberfläche. Hervorgehoben zeigt das ganze Mesh das Material der Hervorhebung, ein Mesh ohne Gruppen das Material seiner Schicht.
- **Mitgelieferte Texturen:** `beton`, `ziegel`, `putz`, `holz`, `daemmung`, `metall`. Die Namen kennt der Project Kernel (`BUILTIN_TEXTURES`); eine Oberfläche mit einem anderen Namen ist ein Validation Error (siehe [Oberfläche](../zeichenwerkzeuge/cad-attribute.md#oberfläche)). Die Bilder (128 × 128 px, hell und fast grau, nahtlos kachelnd) erzeugt der Viewport selbst im Code (`app/src/viewport/BuiltinTextures.ts`); die App liefert keine Bilddateien aus. Kennt der Viewport einen Namen nicht, zeichnet er die Schicht ohne Textur. Seit [#188](https://github.com/ghostcrawler24/Formwerk/issues/188) dazu `lochblech` und `gitterrost` mit Alphakanal (Löcher bzw. Zwischenräume durchsichtig).

Jede 3D-View lässt sich zwischen zwei Darstellungsarten umschalten:

- **Einfach schattiert:** Farbe der [Oberfläche](../zeichenwerkzeuge/cad-attribute.md#oberfläche) mit einfacher Beleuchtung, ohne Texturen und Schatten. Schnell, für das Arbeiten am Modell. Die [Vorschau der Node-Ansicht](../node-flow/node-flow-README.md#vorschau) nutzt immer diese Art.
- **Voll gerendert:** Oberflächen mit Textur, Rauheit, Metall und Transparenz, dazu Licht und Schatten, in Echtzeit mit three.js.

Fotorealistische Bilder sind nicht Teil des Viewports; dafür ist später [Unreal Engine 5](#unreal-engine-5) vorgesehen.

**Seit 21.10.2026** (F7, E1, OF2/OF4, [Archicad-Kernfunktionen](../archicad-funktionen.md#modularität)), beschlossen; gebaut sind bisher nur das Drahtmodell pro Layer und der Schnitt eines Körpers mit einer Ebene (siehe unten):

- **Weitere Darstellungsarten:** **Weißmodell** (alle Flächen weiß, mit Schatten) und **verdeckte Linien** (nur sichtbare Kanten, wie ein Plan; dieselbe Berechnung nutzen Ansichten und Schnitte in M25).
- **3D-Schnittebenen**, frei setzbar, und **nur Auswahl/Markierungsbereich** zeigen: im Viewport (Clipping in three.js); die Einstellungen gehören zur View, nicht zum Bauteil.
- **Schatten mit Sonnenstand:** Sonne aus Ort (Projektinfo), Datum und Uhrzeit, gezeichnet von three.js.
- **Drahtmodell pro Layer** (EB1): Bauteile auf einem Layer mit 3D-Status *Drahtmodell* zeigt der Viewport nur als Kanten. Gebaut seit [#172](https://github.com/ghostcrawler24/Formwerk/issues/172) für Wände: `SceneMesh.wireframe` aus dem Layer (siehe [Layer](../zeichenwerkzeuge/cad-attribute.md#layer)); die 3D-View blendet die Flächen aus und zeigt die Kanten in beiden Darstellungsarten, einfach schattiert und voll gerendert.
- **Treffer im 3D:** `onPick` meldet in der 3D-View wie im Grundriss Hotspots, dazu die getroffene **Seite mit ihrem Namen** (`left`, `top`, Kante *n* …) und den Punkt auf ihr. Dafür bekommt jedes Dreieck des Anzeige-Meshes beim Erzeugen den Namen seiner Seite mit; der Name kommt aus dem neutralen Code in `geometry`, nicht aus der Engine.
- **Geometry Engine:** Verdeckte Linien und Schnitte brauchen neue **allgemeine** Operationen (Schnitt eines Körpers mit einer Ebene, gebaut als `Solid::Trim` in [#312](https://github.com/ghostcrawler24/Formwerk/issues/312); sichtbare Kanten aus einer Richtung), die Schnittmenge der [Verschneidung](../zeichenwerkzeuge/verschneidung.md) eine dritte Boolesche Operation neben `Union` und `Difference` ([ADR 0006](../../docs/adr/0006-geometry-engine-mit-allgemeinen-operationen.md)). Keine Methode pro Bauteil.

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
