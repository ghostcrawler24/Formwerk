# Software-Architektur

| Thema | Details |
| --- | --- |
| Zielarchitektur und Bausteine | diese Seite |
| Wie KI-Änderungen geprüft und übernommen werden | [ki-aenderungsablauf.md](ki-aenderungsablauf.md) |
| Der vorhandene Code (Project Kernel) als Flowchart | [project-kernel.md](project-kernel.md) |
| Desktop zuerst, später Web und iPad | [plattformen.md](plattformen.md) |
| Womit gerendert wird; Export in IFC, DWG, glTF … | [rendering-export.md](rendering-export.md) |

## Zielarchitektur

Beschlossen, aber bis auf den Project Kernel **nicht gebaut**. Grün markiert: das, was es schon gibt.

```mermaid
flowchart TB
    user(["CAD/BIM-Nutzer"])
    dev(["Plugin-Entwickler"])

    subgraph desktop["Desktop Application – Tauri"]
        ui["UI Shell<br/>React + TypeScript"]
        orch["Application Orchestrator<br/>Rust"]
        kernel["Project Kernel<br/>Rust – einzige Stelle, die<br/>Records liest und prüft"]
        ai["AI Orchestrator<br/>Rust"]
        gitint["Git Integration<br/>Rust"]
        plug["Plugin Manager<br/>Rust"]
        geo["Geometry and Rendering<br/>Rust + React/TS"]
    end

    ws[("Project Workspace<br/>Ordner mit JSON/JSONL<br/>= Git-Repo")]
    gitext{{"Git – extern"}}
    llm{{"KI-Anbieter – extern"}}

    user --> ui
    dev -.-> plug
    ui <-->|Tauri IPC| orch
    orch --> kernel
    orch --> ai
    orch --> gitint
    orch --> plug
    orch --> geo
    ai -->|Änderungen prüfen lassen| kernel
    gitint -->|Änderungen prüfen lassen| kernel
    plug -->|Änderungen prüfen lassen| kernel
    geo -->|holt geprüfte Daten| kernel
    geo -->|Anzeige-Geometrie| ui
    kernel <-->|lesen / schreiben| ws
    gitint --> ws
    gitint --> gitext
    ai <--> llm

    classDef built fill:#c8e6c9,stroke:#2e7d32,color:#000
    class kernel,ws built
```

## Bausteine

| Baustein | Aufgabe | Mehr dazu |
| --- | --- | --- |
| **UI Shell** | Zeigt die CAD-Oberfläche und schickt grobe Absichten („Wand verschieben“) an den Rust-Kern | [UI](../ui/ui-README.md) |
| **Application Orchestrator** | Koordiniert alle Bausteine; interpretiert selbst keine Projektdaten | |
| **Project Kernel** | **Wichtigster Baustein.** Einzige Stelle, die Projektdateien liest, prüft und ändert | [project-kernel.md](project-kernel.md) |
| **AI Orchestrator** | Baut KI-Anfragen, wertet strukturierte Antworten aus, leitet Änderungen durch den Kernel | [ki-aenderungsablauf.md](ki-aenderungsablauf.md) |
| **Git Integration** | Branches, Working Changes, Historie, Commits, Push/Pull, Merge und Issues mit GitHub | [Git-Struktur](../git-struktur/git-struktur-README.md) |
| **Plugin Manager** | Findet und koordiniert Plugins. Ein Plugin kann neue Nodes (Custom Nodes), Werkzeuge oder Routinen mitbringen. **Nicht im Fokus des MVP** (siehe unten). | [Node-Flow](../node-flow/node-flow-README.md#stand-und-widersprüche) |
| **Geometry and Rendering** | Berechnet Anzeige-Geometrie aus geprüften Daten in Rust; three.js zeigt sie über WebGPU/WebGL2 an. Exakter CAD-Kern auf dem Desktop: **OpenCascade** (beschlossen am 12.10.2026). | [rendering-export.md](rendering-export.md) |

**Grundregel:** UI, KI, Git, Plugins und Importe ändern das Modell **nur über den Project Kernel**. So gibt es nur eine Definition davon, was ein gültiges Projekt ist.

## Umfang im MVP

**Stand:** Beschlossen am 12.10.2026

Die Architektur wird im MVP **vollständig so aufgebaut wie oben beschrieben**. Nur **Plugins** treten in den Hintergrund: Zuerst muss das Grundgerüst stehen. Der Plugin Manager und die Plugin-Dokumentation sind nicht der Fokus des MVP.

## Modularität

**Stand:** Beschlossen am 08.10.2026

Jeder Backend-Baustein ist ein **eigenes Rust-Crate mit einer Trait-Schnittstelle**. Der Application Orchestrator kennt nur die Traits, nicht die Umsetzungen. Ein Refactoring bleibt so auf ein Crate begrenzt, und eine Umsetzung lässt sich austauschen, ohne die anderen Bausteine anzufassen.

| Trait | Baustein | Mögliche Umsetzungen |
| --- | --- | --- |
| `AiProvider` | AI Orchestrator | verschiedene KI-Anbieter |
| `VersionControl` | Git Integration | lokales Git (Desktop), Anbieter wie GitHub (Web, iPad) |
| `ProjectStore` | Projektablage | Ordner auf der Festplatte, Browser-Speicher, Gerätespeicher |
| `GeometryEngine` | Geometry and Rendering | OpenCascade (Desktop, MVP); später eine leichtere Engine für das Web |
| `Exporter` | Export | im MVP DWG, DXF, IFC, OBJ; später STEP, glTF, USD … |

- **Der Project Kernel ist bewusst nicht austauschbar.** Er ist die eine Stelle, die festlegt, was gültig ist. Alle anderen Bausteine hängen von ihm ab, nicht voneinander.
- **Der feste Vertrag ist das Dateiformat** (JSON/JSONL). Solange es stabil bleibt, kann alles dahinter umgebaut werden.
- **Die UI** spricht nur über eine Schnittstelle `BackendClient` mit dem Kern. Tauri IPC ist nur eine Umsetzung davon (siehe [Plattformen](plattformen.md)). Die TypeScript-Typen für diese Schnittstelle werden aus den Rust-Typen erzeugt (z. B. mit `specta` oder `ts-rs`), damit beide Seiten nicht auseinanderlaufen.

Quellen: [`docs/2026-09-10-cad-agent-introduction.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/2026-09-10-cad-agent-introduction.md) (beste Gesamtübersicht) · [`target-application-architecture-proposal.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/target-application-architecture-proposal.md) · C4-Modell: [`workspace.dsl`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/c4-architecture/workspace.dsl) · ADR [0023](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0023-all-model-change-paths-use-the-same-validation-rules.md), [0131](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0131-project-kernel-prototype-starts-in-rust-without-native-cad-kernel-dependencies.md) · Ursprungsidee: [`CADAgent_Projektanweisung.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/ideas/CADAgent_Projektanweisung.md)
