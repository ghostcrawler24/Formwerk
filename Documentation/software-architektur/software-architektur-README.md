# Software-Architektur

| Thema | Details |
| --- | --- |
| Zielarchitektur und Bausteine | diese Seite |
| Wie KI-Änderungen geprüft und übernommen werden | [ki-aenderungsablauf.md](ki-aenderungsablauf.md) |
| Was die KI kann und was fehlt, Testaufträge und ihre Läufe | [ki-inventar.md](ki-inventar.md) |
| Der vorhandene Code (Project Kernel) als Flowchart | [project-kernel.md](project-kernel.md) |
| Desktop zuerst, später Web und iPad | [plattformen.md](plattformen.md) |
| Formwerk-Konto: Anmeldung, Einstellungen abgleichen, Lizenz | [konto.md](konto.md) |
| Womit gerendert wird; Export in IFC, DWG, glTF … | [rendering-export.md](rendering-export.md) |
| Performance großer Projekte (1000–5000 Elemente): Ursachen, Stufen, Abnahmekriterien | [performance.md](performance.md) |

## Zielarchitektur

Beschlossen. **Gebaut** ist der Walking Skeleton aus M1, in jedem Baustein nur so weit, wie die gerade Wand ihn braucht: der Project Kernel, die UI Shell in der Tauri-App (Startseite, feste Anordnung, Grundriss mit Wandwerkzeug, Prüfung, Model Commit), der Application Orchestrator (Projekt anlegen, öffnen und schließen, zuletzt verwendet, Wand anlegen, Szene eines Storeys), die Git Integration (lokales Repository, Model Commit) und die Geometrie (gerade Wand über OpenCascade, seit P1; Schnittstelle `geometry` und Umsetzung `geometry-occt` seit M1 in getrennten Crates). Seither ist in späteren Meilensteinen mehr dazugekommen (Stand je Seite und in [`docs/plan.md`](../../docs/plan.md)); nicht gebaut sind unter anderem der Export und das Formwerk-Konto.

- **Grün:** gebaut (Prototyp oder M1).
- **Blau:** im MVP (Desktop), beschlossen, nicht gebaut.
- **Grau gestrichelt:** nicht im MVP (Plugins, Web, iPad).

```mermaid
flowchart TB
    user(["CAD/BIM-Nutzer"])
    dev(["Plugin-Entwickler<br/>nach dem MVP"])
    llm{{"KI-Anbieter – extern"}}
    gh{{"GitHub – extern<br/>Push/Pull, Issues"}}

    subgraph desktop["Desktop Application – Tauri · MVP"]
        ui["UI Shell<br/>React + TypeScript"]
        orch["Application Orchestrator<br/>Rust"]
        ai["AI Orchestrator<br/>Rust"]
        gitint["Git Integration<br/>Rust"]
        io["Import / Export<br/>Rust – DWG, DXF, IFC, OBJ"]
        geo["Geometry and Rendering<br/>Rust + three.js, OpenCascade"]
        plug["Plugin Manager<br/>Rust – nach dem MVP"]
        kernel["Project Kernel – Rust<br/>prüft jede Änderung;<br/>einzige Stelle, die Records<br/>liest und schreibt"]
    end

    ws[("Project Workspace<br/>Ordner mit JSON/JSONL<br/>= Git-Repo")]

    subgraph later["Später – nicht im MVP"]
        direction LR
        web["Web-Version<br/>gleiche UI, Kern als WebAssembly"]
        ipad["iPad-Version<br/>gleiche UI, Tauri 2"]
    end

    user --> ui
    ui <-->|"Tauri IPC (BackendClient)"| orch
    orch --> ai & gitint & io & geo
    orch -->|Nutzer-Änderungen| kernel
    orch -.-> plug
    dev -.-> plug
    ai <--> llm
    gitint <--> gh
    ai & gitint & io --> kernel
    plug -.-> kernel
    kernel -->|geprüfte Daten| geo
    geo -.->|Anzeige-Geometrie| ui
    kernel <-->|lesen / schreiben| ws
    gitint --> ws
    ws ~~~ later

    classDef built fill:#c8e6c9,stroke:#2e7d32,color:#000
    classDef notMvp fill:#eceff1,stroke:#90a4ae,stroke-dasharray:5 4,color:#607d8b
    class kernel,ws,ui,orch,gitint,geo built
    class plug,dev,web,ipad notMvp
    style later fill:#fafafa,stroke:#b0bec5,stroke-dasharray:5 4,color:#607d8b
```

*Als Datei: [SVG](diagramme/svg/software-architektur.svg) · [PNG](diagramme/png/software-architektur.png)*

## Bausteine

| Baustein | Aufgabe | Mehr dazu |
| --- | --- | --- |
| **UI Shell** | Zeigt die CAD-Oberfläche und schickt grobe Absichten („Wand verschieben“) an den Rust-Kern | [UI](../ui/ui-README.md) |
| **Application Orchestrator** | Koordiniert alle Bausteine; interpretiert selbst keine Projektdaten | [`crates/application-orchestrator`](../../crates/application-orchestrator/) |
| **Project Kernel** | **Wichtigster Baustein.** Einzige Stelle, die Projektdateien liest, prüft und ändert | [project-kernel.md](project-kernel.md) |
| **AI Orchestrator** | Baut KI-Anfragen, wertet strukturierte Antworten aus, leitet Änderungen durch den Kernel | [ki-aenderungsablauf.md](ki-aenderungsablauf.md) |
| **Git Integration** | Branches, Working Changes, Historie, Commits, Push/Pull, Merge und Issues mit GitHub | [Git-Struktur](../git-struktur/git-struktur-README.md) |
| **Plugin Manager** | Findet und koordiniert Plugins. Ein Plugin kann neue Nodes (Custom Nodes), Werkzeuge oder Routinen mitbringen. **Nicht im Fokus des MVP** (siehe unten). | [Node-Flow](../node-flow/node-flow-README.md#stand-und-widersprüche) |
| **Geometry and Rendering** | Berechnet Anzeige-Geometrie aus geprüften Daten in Rust; three.js zeigt sie über WebGPU/WebGL2 an. Exakter CAD-Kern auf dem Desktop: **OpenCascade** (beschlossen am 12.10.2026). | [rendering-export.md](rendering-export.md), [Aufbau und Schnittstellen](rendering-export.md#aufbau-schichten-und-schnittstellen), [Crates](rendering-export.md#crates-und-abhängigkeiten) |
| **Import / Export** | Wandelt DWG, DXF, IFC und OBJ ins Textformat um (Änderung über den Project Kernel) und erzeugt Exporte aus dem Zwischenmodell, je Format ein Crate mit `trait Exporter` | [rendering-export.md](rendering-export.md#drei-ebenen-für-den-export) |

**Grundregel:** UI, KI, Git, Plugins und Importe ändern das Modell **nur über den Project Kernel**. So gibt es nur eine Definition davon, was ein gültiges Projekt ist.

## Fehler und Warnungen

**Stand:** Beschlossen am 12.10.2026. Gebaut in M1: das Blockieren im Project Kernel bei „Wand anlegen“ (siehe [Neue Wand](../zeichenwerkzeuge/wand.md#neue-wand)), die Anzeige in der UI (Panel [Prüfung](../ui/ui-README.md#prüfung) mit Stufe, Bauteil-ID und Meldung, Zähler „n Fehler · m Warnungen“ in der Statusleiste, eine blockierte Wand als kurze Meldung) und die Warnungen in der Nachricht des Model Commit (siehe [Stand der Git-Struktur](../git-struktur/git-struktur-README.md#stand)). Markieren im Modell, KI, Import und Merge folgen mit ihren Meilensteinen.

Der Project Kernel teilt jedes Prüfergebnis in zwei Stufen ein, wie sein `ValidationReport` schon heute (siehe [Project Kernel](project-kernel.md)). Das gilt für jeden Weg: Nutzer, KI, Import und Merge.

| Stufe | Was | Beispiele | Folge |
| --- | --- | --- | --- |
| **Fehler** | Das Modell wäre kaputt | Ungültiges JSON oder Schema, fehlendes Pflichtfeld, Verweis auf ein Element, das es nicht gibt, doppelte ID, falscher Host-Typ (Fenster in einer Decke), Maße ≤ 0, Subblock berührt seinen Host nicht ([ADR 0018](../../docs/adr/0018-subblock-darf-herausragen-muss-beruehren.md); Herausragen allein ist weder Fehler noch Warnung) | Die Änderung ist **ungültig** und wird **blockiert** |
| **Warnung** | Jedes Element ist in sich korrekt, passt aber nicht mehr zu einem anderen | Bemaßung veraltet oder verwaist, verwaiste Nodes | Die Änderung ist **gültig**. Das Element wird markiert, die UI zeigt einen **Hinweis**. Ein Model Commit bleibt möglich, die Warnungen stehen in seiner Zusammenfassung. |

- **„Ungültig“ heißt immer: mindestens ein Fehler.** Ein Element mit Warnung ist nicht ungültig.
- **KI:** Den AI Repair Attempt gibt es nur bei Fehlern. Warnungen zeigt sie an, der Nutzer entscheidet (siehe [KI-Änderungsablauf](ki-aenderungsablauf.md)). Ändert die KI ein Element, das für sie gesperrt ist, ist das ein Fehler (siehe [Sperre für die KI](ki-aenderungsablauf.md#sperre-für-die-ki)).
- **Prototyp:** Er behandelt „Öffnung liegt außerhalb der Wand“ noch als Fehler.

## Umfang im MVP

**Stand:** Beschlossen am 12.10.2026

Die Architektur wird im MVP **vollständig so aufgebaut wie oben beschrieben**. Nur **Plugins** treten in den Hintergrund: Zuerst muss das Grundgerüst stehen. Der Plugin Manager und die Plugin-Dokumentation sind nicht der Fokus des MVP.

## Modularität

**Stand:** Beschlossen am 08.10.2026, präzisiert am 17.10.2026 (getrennte Crates, [ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md))

Jeder Backend-Baustein ist ein **eigenes Rust-Crate mit einer Trait-Schnittstelle**. Der Application Orchestrator kennt nur die Traits, nicht die Umsetzungen. Ein Refactoring bleibt so auf ein Crate begrenzt, und eine Umsetzung lässt sich austauschen, ohne die anderen Bausteine anzufassen.

| Trait | Baustein | Mögliche Umsetzungen |
| --- | --- | --- |
| `AiProvider` | AI Orchestrator | Claude und OpenAI im MVP, lokale Modelle über die OpenAI-Schnittstelle; später weitere |
| `VersionControl` | Git Integration | lokales Git über libgit2 (Desktop, MVP; im eigenen Crate `version-control-git`), Anbieter wie GitHub (Web, iPad) |
| `ProjectStore` | Projektablage | Ordner auf der Festplatte, Browser-Speicher, Gerätespeicher |
| `GeometryEngine` | Geometry and Rendering | OpenCascade (Desktop, MVP; im eigenen Crate `geometry-occt`); später eine leichtere Engine für das Web |
| `AccountService` | Formwerk-Konto | gehosteter Dienst für Anmeldung und Abgleich (z. B. Supabase, Firebase, Clerk) |
| `Exporter` | Export | im MVP DWG, DXF, IFC, OBJ; später STEP, glTF, USD … |

- **Trait und Umsetzung in getrennten Crates** (beschlossen am 17.10.2026, [ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)): Braucht eine Umsetzung eine native Bibliothek oder ist sie an eine Plattform gebunden, liegt der Trait mit seinen neutralen Typen in einem eigenen Crate und jede Umsetzung in einem weiteren. Der Orchestrator trägt nur die Trait-Crates ein und kann die Umsetzungen deshalb nicht erreichen; welche Umsetzung läuft, legt die App beim Start fest. So setzt Cargo durch, dass der Orchestrator nur die Traits kennt.

  | Trait | Trait-Crate | Umsetzung (Crate) | Ab |
  | --- | --- | --- | --- |
  | `GeometryEngine` | `geometry` | `geometry-occt` (OpenCascade, C++); siehe [Crates und Abhängigkeiten](rendering-export.md#crates-und-abhängigkeiten) | M1 |
  | `VersionControl` | `version-control` | `version-control-git` (lokales Git über libgit2, C); später eine Umsetzung über GitHub für Web und iPad | M1 |
  | `AiProvider`, `Exporter`, `AccountService`, `ProjectStore` | voraussichtlich nach derselben Regel; Namen legt der Spec des jeweiligen Meilensteins fest | | M10, M15, M17, später |
- **Archicad-Funktionen** (beschlossen am 21.10.2026) bringen keinen neuen Baustein und keine Ausnahme von diesen Regeln: neue Panels über den Layout-Vertrag, Treffer im 3D über den Viewport, neue Geometrie nur über allgemeine Operationen der `GeometryEngine`, Listen und Stiftsets über `Exporter`, Kriterien für Suchen, Regeln, Listen und KI ausgewertet im Project Kernel (siehe [Leitplanken](../archicad-funktionen.md#modularität)).
- **Der Project Kernel ist bewusst nicht austauschbar.** Er ist die eine Stelle, die festlegt, was gültig ist. Alle anderen Bausteine hängen von ihm ab, nicht voneinander.
- **Der feste Vertrag ist das Dateiformat** (JSON/JSONL). Solange es stabil bleibt, kann alles dahinter umgebaut werden.
- **Die UI** spricht nur über eine Schnittstelle `BackendClient` mit dem Kern. Tauri IPC ist nur eine Umsetzung davon (siehe [Plattformen](plattformen.md)). Die TypeScript-Typen für diese Schnittstelle werden aus den Rust-Typen erzeugt (z. B. mit `specta` oder `ts-rs`), damit beide Seiten nicht auseinanderlaufen.

Quellen: [`docs/2026-09-10-cad-agent-introduction.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/2026-09-10-cad-agent-introduction.md) (beste Gesamtübersicht) · [`target-application-architecture-proposal.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/target-application-architecture-proposal.md) · C4-Modell: [`workspace.dsl`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/c4-architecture/workspace.dsl) · ADR [0023](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0023-all-model-change-paths-use-the-same-validation-rules.md), [0131](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0131-project-kernel-prototype-starts-in-rust-without-native-cad-kernel-dependencies.md) · Ursprungsidee: [`CADAgent_Projektanweisung.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/ideas/CADAgent_Projektanweisung.md)
