# Performance-Verbesserungen

Stand: 24.11.2026, eingeplant am 26.11.2026 als M26–M30 (siehe unten). Grundlage ist eine
Code-Analyse; die Messwerte vor und nach M26 stehen in [Abschnitt 12](#12-messungen). Anlass: Das Projekt `Test-8` (420 Wände, 81 Decken,
3 Geschosse, 501 Objekte) friert die App beim Öffnen ein. Ziel: 1000–5000 Elemente öffnen
und bearbeiten, ohne Absturz und ohne Freeze.

Alle Aufwands- und Wirkungsangaben in den Abschnitten 0–11 sind Schätzungen. Vor dem Umsetzen
kommt die Messung (Abschnitt 1); sie entscheidet die genaue Reihenfolge. **Gebaut sind davon
das Messen** (Profil, Generator, Mess-Skript)**, der optimierte Build**
([3.1](#31-optimierter-build))**, der Backend-Thread mit Fortschritt und Sperre**
([3.2](#32-schwere-commands-aus-dem-haupt-thread-nehmen))**, der Index im Kernel**
([3.3](#33-index-statt-linearer-suche-im-kernel))**, das `DerivedModel`**
([3.4](#34-einmal-ableiten-mehrfach-nutzen))**, das einmalige Laden und Prüfen beim Öffnen
und bei einer Änderung und die Working Changes ohne beides**
([3.5](#35-doppeltes-laden-und-validieren-streichen))**, der gefilterte Schnittpunkt-Fang**
([3.6](#36-fang-auf-schnittpunkte-ohne-on-pro-mausbewegung))**, die kleinen Punkte im Backend**
([6.4](#64-kleinere-punkte)) **und der gebündelte Zoom** ([7.2](#72-hauptproblem-zoomen-baut-alles-neu)).
Die Abschnitte 0 und 2 beschreiben den Ablauf der Analyse; was M26 daran geändert hat, steht dabei.

**Entschieden am 26.11.2026:** Jeder Punkt von Stufe 0–4 und der 2D-Block ist mit dem Nutzer
durchgegangen ([Abschnitt 11](#11-entscheidungen-26112026)). Wo Abschnitt 11 vom Text der
Analyse abweicht, gilt Abschnitt 11.

**Meilensteine** ([Plan](../../docs/plan.md)):

| Meilenstein | Abschnitte | Bedingung |
|---|---|---|
| M26 Performance: Messen und schnelle Gewinne | 1, 3.1–3.6, 7.2 (Übergang), 6.4 (Backend) | als Nächstes, parallel zu M5.2 |
| M27 Performance: nur Änderungen übertragen und zeichnen | 4.1–4.4 | nach M26 |
| M28 Performance: erstes Öffnen schnell | 5.1–5.4 | nach M27, nur wenn die Messung es verlangt |
| M29 Performance: 2D-Ansichten | 7.3–7.7, 7.8 (Konzept als ADR) | nach M27, vor M25 |
| M30 Performance: Rendering skalieren | 6.1–6.3, 6.4 (Frontend) | nach M27, nur wenn die Messung es verlangt |

---

## Inhalt

0. [Kurzfassung](#0-kurzfassung)
1. [Messen zuerst](#1-messen-zuerst)
2. [Der heutige Ablauf](#2-der-heutige-ablauf)
3. [Stufe 1: Schnelle Gewinne](#3-stufe-1-schnelle-gewinne)
4. [Stufe 2: Nur Änderungen übertragen und zeichnen](#4-stufe-2-nur-änderungen-übertragen-und-zeichnen)
5. [Stufe 3: Gestaffeltes Laden, Parallelität, Disk-Cache](#5-stufe-3-gestaffeltes-laden-parallelität-disk-cache)
6. [Stufe 4: Rendering und Bedienung skalieren](#6-stufe-4-rendering-und-bedienung-skalieren)
7. [2D-Ansichten: Darstellung und Berechnung](#7-2d-ansichten-darstellung-und-berechnung)
8. [Was schon gut ist](#8-was-schon-gut-ist)
9. [Fahrplan](#9-fahrplan)
10. [Abnahmekriterien](#10-abnahmekriterien)
11. [Entscheidungen 26.11.2026](#11-entscheidungen-26112026)
12. [Messungen](#12-messungen)

---

## 0. Kurzfassung

Das Problem ist nicht in erster Linie fehlendes LOD oder Culling im 3D. Die App macht bei
jedem Schritt **alles komplett neu**: rechnen, kopieren, senden, zeichnen. Und das im
Fenster-Thread.

So war es bei der Analyse. Seit M26 rechnet ein Backend-Thread statt des Fenster-Threads (3.2),
das Ableiten läuft einmal pro Stand (3.3, 3.4) und der Grundriss wird beim Zoomen erst danach neu
gebaut (7.2). Alle Meshes als JSON und der Neuaufbau im Frontend bleiben bis M27.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    A[Projekt öffnen<br/>oder 1 Wand ändern] --> B[Alles neu ableiten<br/>mehrfach, teils O n²]
    B --> C[Alle Meshes in<br/>OCCT bauen<br/>seriell]
    C --> D[Alle Meshes kopieren<br/>pro Geschoss + 3D]
    D --> E[Alles als JSON<br/>über IPC senden]
    E --> F[3D + Grundriss<br/>komplett verwerfen<br/>und neu bauen]
    F --> G[Fenster reagiert<br/>wieder]

    style A fill:#1e3a5f,stroke:#5b8def,color:#e8f0fe
    style G fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
    style B fill:#5c4214,stroke:#e0a040,color:#fff4e0
    style C fill:#5c4214,stroke:#e0a040,color:#fff4e0
    style D fill:#5c4214,stroke:#e0a040,color:#fff4e0
    style E fill:#5c4214,stroke:#e0a040,color:#fff4e0
    style F fill:#5c4214,stroke:#e0a040,color:#fff4e0
```

Die fünf Hauptursachen:

| # | Ursache | Ort |
|---|---|---|
| 1 | Tauri-Commands sind synchron und laufen im Haupt-Thread: das Fenster blockiert, solange OCCT rechnet (behoben mit #501, Abschnitt 3.2) | [commands.rs](../../app/src-tauri/src/commands.rs) |
| 2 | Es läuft ein Debug-Build ohne Optimierung (`target/debug/formwerk-desktop.exe`, kein Profil im Workspace) | [Cargo.toml](../../Cargo.toml) |
| 3 | Jede Aktion liefert den ganzen `ProjectState` mit allen Meshes zurück, als JSON-Zahlenlisten, jedes Mesh doppelt (Geschoss + 3D) (behoben mit #623: der Zustand nennt die Meshes nur noch, Abschnitt 4.1) | [state.rs:20-60](../../crates/application-orchestrator/src/state.rs#L20-L60), [changes.rs:114-135](../../crates/application-orchestrator/src/changes.rs#L114-L135) |
| 4 | Das Frontend verwirft bei jedem neuen Zustand alle three.js-Objekte und baut sie neu, inkl. `EdgesGeometry` und Schraffuren | [ModelViewport.ts:489](../../app/src/viewport/ModelViewport.ts#L489), [Viewport.ts:429](../../app/src/viewport/Viewport.ts#L429) |
| 5 | Der Grundriss baut sogar bei **jeder Zoom-Stufe** alles neu (Schraffuren, Strichlinien, Triangulierung, Materialien; seit #505 einmal nach dem Zoomen, Abschnitt 7.2), mit einem Mesh und Material pro Linie (Kapitel 7) | [Viewport.ts:1213](../../app/src/viewport/Viewport.ts#L1213), [Viewport.ts:1310](../../app/src/viewport/Viewport.ts#L1310) |

---

## 1. Messen zuerst

Bevor etwas umgebaut wird, braucht es Zahlen für `Test-8`. Ohne Messung lässt sich nicht
sagen, ob OCCT, das Ableiten im Kernel, JSON oder das Frontend den größten Anteil hat.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    M0[Test-8 öffnen] --> M1[t1: load_project + Validierung]
    M1 --> M2[t2: derive_* Wände/Decken/Öffnungen]
    M2 --> M3[t3: OCCT Booleans + Tessellierung]
    M3 --> M4[t4: ProjectState bauen + klonen]
    M4 --> M5[t5: JSON serialisieren + IPC]
    M5 --> M6[t6: JSON parsen im Webview]
    M6 --> M7[t7: setScene 3D]
    M7 --> M8[t8: setScene Grundriss]
    M8 --> M9[t9: React-Render]
```

Vorschlag:

- **Backend:** Zeitstempel mit `std::time::Instant` an den Stufen t1–t5, ausgegeben ins Log
  (nur mit einer Umgebungsvariable, z. B. `FORMWERK_PROFILE=1`). Dazu die Größe der
  JSON-Antwort in Bytes.
- **Frontend:** `performance.mark` / `performance.measure` um `setScene` (3D, Grundriss) und
  um den Empfang des Zustands; der Chrome/WebView2-Profiler zeigt den Rest.
- **Je einmal im Debug- und im Release-Build messen.** Der Unterschied zeigt, wie viel
  allein Stufe 1.1 bringt.
- **Testprojekte:** Test-8 (≈500), dazu generierte Projekte mit 1000, 2500 und 5000
  Elementen als Fixtures, damit die Messung wiederholbar ist.

---

## 2. Der heutige Ablauf

### 2.1 Projekt öffnen

```mermaid
%%{init: {'theme': 'dark'}}%%
sequenceDiagram
    autonumber
    participant UI as Webview (React)
    participant T as Backend-Thread
    participant O as Orchestrator (Mutex)
    participant K as Project Kernel
    participant G as Geometry + OCCT

    UI->>T: open_project(folder)
    Note over T: eigener Thread (seit #501):<br/>das Fenster bleibt bedienbar
    T->>O: lock()
    O->>K: load_project (einmal)
    O->>K: complete_loaded_project<br/>(schreibt nur, wenn etwas fehlt)
    O->>K: validate_project (einmal)
    O->>K: DerivedModel::of (einmal)
    loop für jede Wand und jede Decke (seriell)
        O->>G: Körper + Booleans + Tessellierung (1 mm)
    end
    O->>O: Szenen pro Geschoss + Gesamtszene<br/>(jedes Mesh geklont)
    O->>O: ProjectState::of klont alle Szenen
    O-->>T: ProjectState (alle Meshes)
    T-->>UI: JSON (Zahlenlisten)
    Note over UI: JSON.parse großer Arrays
    UI->>UI: 3D: alle Geometrien + EdgesGeometry neu
    UI->>UI: Grundriss: structuredClone + Schraffuren + Linien-Meshes
    UI->>T: workingChanges()
    T->>O: lock()
    O->>K: load_project: Stand des letzten Commits<br/>(nur, wenn HEAD ein anderer ist)
    O->>K: Vergleich mit dem offenen Stand
    O-->>UI: Änderungen
```

### 2.2 Eine einzige Wand ändern

Der Mesh-Cache verhindert, dass OCCT alle Wände neu rechnet. Alles andere läuft trotzdem
komplett:

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    A[Wand verschieben] --> B[load_project<br/>+ with_changes klont alle Records]
    B --> C[validate_project]
    C --> D[change_summary<br/>lineare Suche pro Objekt]
    D --> E[schreiben]
    E --> F["Stand der Änderung übernehmen<br/>(#499, vorher laden + prüfen)"]
    F --> G["DerivedModel::after<br/>nur Betroffene (#631),<br/>vorher alle Elemente"]
    G --> H{Cache-Key<br/>bekannt?}
    H -- ja: fast alle --> I[Mesh aus Cache]
    H -- nein: Wand + Partner + Decken --> J[OCCT]
    I --> K["plan_pieces für ALLE Wände neu<br/>WallBody::joined erneut"]
    J --> K
    K --> L[alle Meshes klonen<br/>+ ProjectState klonen]
    L --> M[voller JSON-Zustand an UI]
    M --> N[3D + Grundriss<br/>komplett neu]
    N --> O["workingChanges: Vergleich im Speicher<br/>(#500, vorher laden + prüfen)"]

    style I fill:#1f4d2c,stroke:#5cb874,color:#e6f4ea
    style G fill:#5c4214,stroke:#e0a040,color:#fff4e0
    style K fill:#5c4214,stroke:#e0a040,color:#fff4e0
    style L fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
    style M fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
    style N fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
```

### 2.3 Wo die Daten mehrfach liegen

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    C[(MeshCache<br/>1×)] -->|as_shown klont| S1[StoreyScene<br/>2×]
    C -->|as_shown klont| S2[AllStoreysScene<br/>3×]
    S1 -->|ProjectState::of klont| P[ProjectState<br/>4× / 5×]
    S2 --> P
    P -->|serde JSON| J[JSON-String<br/>Zahlen als Text<br/>≈ 3–4× größer als binär]
    J -->|IPC| W[Webview: JSON.parse<br/>number arrays]
    W -->|structuredClone Grundriss| W2[Kopie]
    W -->|Float32BufferAttribute| GPU[GPU-Buffer]
```

---

## 3. Stufe 1: Schnelle Gewinne

Kleine Änderungen, große Wirkung. Sie ändern keine Schnittstellen.

### 3.1 Optimierter Build

**Gebaut (#494), im Dev-Build enger als vorgeschlagen.** Optimiert sind dort `geometry`,
`project-kernel` und `geometry-occt` und von den Fremd-Crates nur die, durch die sie im Lauf
arbeiten (OpenCascade-Bindings, `serde_json`, `git2` und deren Helfer). Mit `"*"` für alle
Fremd-Crates, wie unten vorgeschlagen, rechnete die App gleich schnell, ein kalter Build
dauerte aber rund 10 Minuten länger. Der Release-Build ist wie vorgeschlagen.
`crates/geometry/tests/build_profiles.rs` hält die Profile fest. Debug-Assertions und
Overflow-Prüfungen bleiben im Dev-Build an. OpenCascade baut deshalb nicht neu; Belege, die
Messung beider Varianten und die Dauer des kalten Builds stehen in
[`third_party/README.md`](../../third_party/README.md#build-profile-und-kalter-build).

Vorschlag der Analyse: den Debug-Build für Rust-Abhängigkeiten und den eigenen Geometrie-Code optimieren:

```toml
# Cargo.toml (Workspace)
[profile.dev.package."*"]
opt-level = 2          # Fremd-Crates optimiert, ändern sich selten

[profile.dev.package.geometry]
opt-level = 2

[profile.dev.package.project-kernel]
opt-level = 2

[profile.release]
lto = "thin"
codegen-units = 1
```

- **Wirkung:** Im Rust-Teil oft Faktor 5–20. Zuerst messen: Test-8 einmal mit
  `--release` öffnen.
- **Kosten:** Etwas längere Erst-Kompilierung; inkrementelle Builds bleiben schnell.

### 3.2 Schwere Commands aus dem Haupt-Thread nehmen

**Gebaut (#501).** Vorher lief jeder Command im Haupt-Thread: Das Fenster war eingefroren,
solange der Orchestrator rechnete. Jetzt rechnet **ein Backend-Thread mit einer
Warteschlange** (FIFO).

```mermaid
%%{init: {'theme': 'dark'}}%%
sequenceDiagram
    participant UI as Webview
    participant M as Tauri Main-Thread
    participant W as Backend-Thread
    participant O as Orchestrator

    rect rgb(92, 31, 31)
    Note over UI,O: Vorher
    UI->>M: open_project
    M->>O: lock + rechnen (Sekunden)
    Note over M: Fenster eingefroren
    O-->>M: State
    M-->>UI: State
    end

    rect rgb(31, 77, 44)
    Note over UI,O: Seit #501
    UI->>M: move_objects
    M->>W: Auftrag 1 einreihen
    UI->>M: undo
    M->>W: Auftrag 2 einreihen
    Note over M: Main-Thread frei, Fenster bedienbar
    W->>O: Auftrag 1
    O-->>W: State
    W-->>UI: Antwort 1 (JSON)
    W->>O: Auftrag 2
    O-->>W: State
    W-->>UI: Antwort 2 (JSON)
    end
```

- **Baustein:** `BackendThread` in
  [backend_thread.rs](../../crates/application-orchestrator/src/backend_thread.rs) hält den
  Orchestrator, ohne Tauri testbar. `run(work, answer)` reiht einen Auftrag ein und kehrt
  sofort zurück; `answer` läuft auf dem Backend-Thread vor dem nächsten Auftrag. Die App
  verwaltet nur den `BackendThread`, nie den `Mutex<Orchestrator>`: Ein Command kommt nicht
  anders an den Orchestrator.
- **Reihenfolge:** Aufträge werden in der Reihenfolge ausgeführt und beantwortet, in der Tauri
  die Aufrufe annimmt. Dafür sind die Commands *keine* `async fn`: Deren ganzer Aufruf wird
  eine Aufgabe der async-Laufzeit, und zwei Aufgaben können sich überholen (auch
  `spawn_blocking` je Command sichert keine Reihenfolge). Stattdessen gibt jeder Command ein
  `Answer<T>` zurück ([answer.rs](../../app/src-tauri/src/answer.rs)); Tauri reiht den Auftrag
  damit noch im Aufruf im Haupt-Thread ein, und die Antwort folgt später. Außerhalb liegt, in
  welcher Reihenfolge die Webview zwei gleichzeitige Aufrufe zustellt und Antworten liest.
- **Netz und KI:** Diese Commands laufen mit `run_beside` auf einem eigenen Thread und sperren
  den Orchestrator nur für ihre Schritte. Sie starten, wenn sie in der Schlange an der Reihe
  sind: Ein Push gleich nach einem Model Commit schickt diesen Commit. Spätere Aufträge warten
  nicht auf sie.
- **Absturz:** Bricht ein Auftrag mit einem Panic ab, bekommt sein Aufrufer eine
  Fehlermeldung, und die nächsten Aufträge laufen weiter.
- **Schließen:** `BackendThread::finish` nimmt nichts mehr an und wartet, bis alle
  eingetroffenen Aufträge fertig sind; erst dann endet der Prozess. Das Fenster ist da schon
  zu. Auf das Netz wartet es nicht, und kein weiterer Schritt eines Netz-Commands beginnt.
- **Installieren einer neuen Version (M17):** `updates::install_update` wartet auf die
  Warteschlange, dann auf die Netz-Commands (`OffTheLock`), und beendet die Warteschlange auf
  dem Haupt-Thread mit `finish`. Scheitert das Installieren, nimmt sie mit `resume` wieder
  Aufträge an ([ADR 0008](../../docs/adr/0008-netzzugriff-nur-in-den-adapter-crates.md)). In der
  UI sperrt es nichts, es kommt nur nach allem, was vorher geschickt wurde (`BackendGuard`).
- **Regel für den Lock:** Ein Auftrag hält den Lock des Orchestrators, solange er arbeitet; wer
  den Lock hat, weiß also, dass gerade nichts geschrieben wird. Wer den Lock hält (oder auf dem
  Backend-Thread läuft), wartet nie auf den Haupt-Thread: kein `run_on_main_thread` mit
  Antwort, kein nativer Dialog. Denn der Haupt-Thread wartet selbst auf die Aufträge, beim
  Schließen und beim Installieren einer neuen Version (M17); sonst stünden beide für immer.
  Der Ordner-Dialog (`pick_folder`) läuft deshalb außerhalb der Schlange und ohne Lock.
- **Fortschritt (#502, gebaut):** Beim Öffnen (auch nach dem Klonen) meldet der Orchestrator
  „n / total Bauteile“ an einen Listener
  ([progress.rs](../../crates/application-orchestrator/src/progress.rs),
  `set_progress_listener`). Gezählt wird in `MeshCache::scenes`, wo jedes Bauteil zur
  Geometrie-Engine geht; ein Treffer im Cache zählt sofort. Gemeldet wird nur, wenn sich das
  ganze Prozent ändert, also höchstens 101 Mal. Der Listener läuft unter dem Lock und legt die
  Meldung nur in einen Channel; ein eigener Thread schickt daraus das Event `backendProgress`
  (`{ action, done, total }`,
  [progress_event.rs](../../app/src-tauri/src/progress_event.rs)).
- **Wie gut der Balken die Zeit trifft** (Release, 29.12.2026, Rechner nebenher belastet, nur
  das Verhältnis zählt): Nach `total / total` kommen nur noch 0,1–0,2 s. Vor der ersten Meldung
  liegen Laden, Prüfen und Ableiten; so lange ist der Balken unbestimmt. Das ist kurz, wenn die
  Dateien im Cache von Windows liegen, sonst nicht:

  | Projekt | Gesamt | davon Laden | davon OCCT |
  | --- | --- | --- | --- |
  | 1000 Bauteile, Dateien im Cache | 40,7 s | 0,7 s | 39,4 s |
  | 2500 Bauteile, Dateien nicht im Cache | 140,8 s | 22,0 s | 116,0 s |
  | Test-8 (1241), Dateien nicht im Cache | 93,3 s | 18,7 s | 72,1 s |

- **Branch-Wechsel und Merge (#503, gebaut):** Jeder Weg, der den Branch wechselt oder einen
  Merge abschließt, ist eine lange Aktion mit eigenem Text. Der Balken zählt immer dasselbe, die
  Bauteile des neuen Stands beim Laden, und steigt je Aktion genau einmal:

  | Weg | Aktion | Zahl | Sperre |
  | --- | --- | --- | --- |
  | Branch wechseln, auch auf einen Branch von GitHub | `switchBranch` | ja | ab Beginn |
  | Neuer Branch, „Branch hier anlegen“ | `createBranch` | ja | ab Beginn |
  | Branch auf das ID-System umstellen | `migrateBranch` | ja | ab Beginn |
  | Pull | `pull` | nur beim Vorspulen | ab dem Rechnen |
  | Branch aktualisieren | `updateBranch` | nein | ab dem Rechnen |
  | Merge starten | `startMerge` | nein | ab Beginn |
  | „In main mergen“ starten (mit Fetch) | `startMerge` | nur beim Vorspulen | ab dem Rechnen |
  | Merge abschließen, auch mit Push | `finishMerge` | ja | ab Beginn |
  | Aus einem Branch übernehmen | `takeOver` | ja | keine |

  Ein Merge-Start vergleicht nur Stände und lädt keine Bauteile; dort bleibt der Balken
  unbestimmt. Lehnt GitHub den Push von „In main mergen“ ab, lädt der Orchestrator mehrmals,
  meldet aber nur das erste Mal; danach pulst der volle Balken, bis der Push durch ist. „Branch
  hier anlegen“ lädt nur noch einmal, nach dem ersten Commit des Branch. „Merge abbrechen“ und
  das Ändern eines Kürzels sind keine langen Aktionen, der aktuelle Branch lässt sich nicht
  löschen, und eine offene Merge-Prüfung sperrt nichts.
- **Sperre beim Netz (#503, gebaut):** Während des Fetch bleibt das Projekt frei, denn danach
  prüft der Orchestrator Branch und Working Changes neu und bricht ab, statt etwas zu
  überschreiben. Hat er den Lock wieder und rechnet, meldet er einmal `0 / 0`; ab da sperrt der
  Wächter. Der Abschluss mit Push sperrt dagegen ganz: Sein Merge-Commit steht schon in `main`,
  bevor die Ansicht ihn zeigt, und eine Änderung dazwischen verhindert, dass `main` nach einem
  abgelehnten Push zurückgesetzt wird. Das Übernehmen ist eine Änderung mit Undo Step; ihre
  Reihenfolge wahrt die Warteschlange.
- **Sperre im UI (#502, gebaut):** Ein Wächter
  ([BackendGuard.ts](../../app/src/backend/BackendGuard.ts)) steht im `BackendProvider`
  zwischen allen Komponenten und dem `BackendClient`. Er weiß, welche lange Aktion läuft (vom
  Aufruf bis zur Antwort, auch bei Fehler und Absturz), und lehnt bis dahin jede ändernde
  Methode mit dem Grund ab, ohne das Backend zu rufen. So führt kein Weg daran vorbei, auch
  keine Taste. Die Liste der Methoden prüft der Compiler: Eine neue mit `ChangeResult` oder
  `ProjectState` in der Antwort braucht dort einen Eintrag. Sichtbar wird es nach 200 ms, damit
  ein kurzes Öffnen nicht flackert: der Balken (`ActionProgress`), ausgegraute Aktionen
  (`changesProject` im Layout-Vertrag) und Infobox. Lesen, Auswählen, Messen und Navigieren
  bleiben frei. Gesperrt ist jedes Werkzeug, das zeichnet (`ToolDescription.draws`); seine
  Voreinstellungen bleiben frei, sie gehören dem Nutzer und nicht dem Projekt. Eine weitere lange
  Aktion ist ein Wert in `ProgressAction`, ein Text in `ACTION_TEXTS` und ihre Methode in
  `LONG_ACTIONS`, mit dem Beginn der Sperre. Der Balken steht in der Shell und, solange ein Dialog
  offen ist, in diesem, weil er über allem liegt.
- **Sperre im Panel *Git* (#503, gebaut):** Was der Wächter ablehnt, ist auch dort ausgegraut,
  mit dem Grund als Tooltip: *Commit*, *Pull*, *Neuer Branch…*, die Branches der Liste, die
  Einträge der Kontextmenüs von Branch und Commit, die Knöpfe der Git-Dialoge, der Merge und das
  Band einer View auf einem anderen Branch. Knöpfe sind dafür ein `LockableButton`, Einträge
  eines `ContextMenu` tragen `changesProject`. Beide sind `aria-disabled` statt `disabled`, damit
  der Fokus bleibt; Enter in einem Feld löst dann nichts aus. Die Felder bleiben beschreibbar.
- **Branch-Name mit dem Modell (#503, gebaut):** Nach einem Wechsel fragt jede Komponente das
  Backend nach ihren Daten, und die Schlange beantwortet das der Reihe nach. Die Frage der Tabs
  und der Statusleiste nach den Branches stand hinter den Working Changes und dem Verlauf, so
  lange blieb dort der alte Name. Jetzt fragt der Wächter nach `switchBranch` und
  `createBranchAt` selbst nach den Branches, bevor er die Antwort weitergibt
  (`BackendActivity.branchesOf`); alle Stellen lesen sie über `useBranches` (`Branches.ts`) und
  zeigen den Namen im selben Bild wie das Modell.
- **Eingaben bleiben (#502, gebaut):** Eine Ablehnung verwirft nichts, was getippt oder begonnen
  ist, auch nicht in den ersten 200 ms. Klick und Enter, die eine Zeichnung oder Edit Action
  beenden würden, hält `Tools.ts` vorher an (`BackendActivity.refusal`). Eine Notiz behält den
  Text als Entwurf für die Sitzung, bis sie gespeichert ist, auch nach einem Projektwechsel.
- **Reihenfolge im UI (#502, gebaut):** Was erst liest und dann ändert (Wand anlegen) oder
  mehrmals ändert (mehrere Rückgängig), läuft als ein Schritt (`inOrder`); Späteres wartet
  dahinter. Überholen sich eine Antwort neben der Schlange (Pull) und eine aus ihr, liest der
  Wächter den Stand neu. Punkte, Kanten und Gefälle nennt die UI mit ihrer Nummer in der
  gezeigten Szene; solange eine Änderung läuft, lehnt er solche Aufrufe ab.

### 3.3 Index statt linearer Suche im Kernel

**Gebaut (#495).** Vorher ging jede Suche nach Pfad oder ID die ganze Liste durch: pro Wand
grob 10–20 Mal, dazu je Wand alle Objekte auf der Suche nach ihren Öffnungen. Dadurch wuchs
der Aufwand quadratisch.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    subgraph Vorher
        A1[Wand i] --> B1[records.iter.find<br/>über alle N]
        B1 --> C1[N × 15 × N<br/>= O N²]
    end
    subgraph Jetzt
        A2[Wand i] --> B2[HashMap.get<br/>O 1]
        B2 --> C2[N × 15<br/>= O N]
    end
```

- `ProjectSnapshot::from_records` baut einmal den `SnapshotIndex`
  ([snapshot_index.rs](../../crates/project-kernel/src/snapshot_index.rs)): Positionen in den
  Listen nach Record-Pfad, Storey-ID, Objekt-ID, Host-ID (`references.hostRef`) und
  CAD-Attribut-ID, dazu die Project Entity eines Records für die Diagnosen. Bei doppelten IDs
  hält er alle Positionen. Die Listen bleiben für die Reihenfolge; gespeichert wird nichts.
- Jeder Snapshot entsteht dort (Laden, Änderung, Merge) und ändert seine Listen danach nicht:
  Ein veralteter Index ist nicht möglich. Er liegt in einem `Arc`, ein Klon kopiert ihn nicht.
- **Suchen gehen über den Snapshot**, auch in den Component Modules: `record`, `first_object`,
  `last_object`, `objects_with_id`, `objects_hosted_by`, `first_storey`, `cad_attribute`,
  `cad_attribute_of`. Kein `objects().iter().find(…)` nach einer ID.
- **Decken nach Lage (#507):** Der Index hält je Base Storey seine Decken mit dem Rahmen ihres
  Umrisses im Grundriss, Bögen eingeschlossen. Die Suche nach der Decke unter einer Öffnung
  (`slabTop`, [slab_below.rs](../../crates/project-kernel/src/component/opening/slab_below.rs))
  liest damit nur die Umrisse, in deren Rahmen die Mitte der Öffnung liegt; vorher las jede
  Öffnung alle Decken ihres Geschosses.
- **Abweichung von Abschnitt 11** („alle linearen Suchen“): Der Index umfasst zusätzlich Storeys
  und Hosts. Umgestellt sind die Suchen nach Pfad und ID in den Listen des Snapshots; einzelne
  Änderungen suchen in einer selbst abgeleiteten Wandliste weiter linear (`reference_side_switch.rs`,
  `slab_from_walls.rs`), und die Prüfung der Typ-Codes vergleicht über alle CAD-Attribute
  (`cad_validation.rs`).
- **Richtwert** (Release, erzeugte Projekte, andere Läufe daneben; die Messung nach M26 steht in
  Abschnitt 12): `derive_wall_parameters` bei 1000 Elementen 10,0 → 1,2 s, bei 2500
  165 → 3,6 s; Prüfen bei 2500 6,2 → 1,7 s.

### 3.4 Einmal ableiten, mehrfach nutzen

**Gebaut (#496, #497).** Vorher leitete jede Bauteil-Quelle die Parameter selbst ab:

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    S["ComponentSources::of"] --> W[wall_sources]
    S --> SL[slab_sources]
    S --> OP[opening_sources]
    W --> DW1[derive_wall_parameters]
    W --> DS1[derive_slab_parameters]
    SL --> DW2[derive_wall_parameters]
    SL --> DS2[derive_slab_parameters]
    OP --> DW3[derive_wall_parameters]
    OP --> DO[derive_opening_parameters]
    DW1 & DW2 & DW3 --> J[je: join_bodies + derive_opening_parameters]

    style DW2 fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
    style DW3 fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
    style DS2 fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
```

Jetzt gibt es eine gemeinsame, abgeleitete Sicht pro Snapshot.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    S[ProjectSnapshot] --> D["DerivedModel::of<br/>1× ableiten"]
    D --> |Arc| W[wall_sources]
    D --> |Arc| SL[slab_sources]
    D --> |Arc| OP[opening_sources]
    D --> M["geometry: Ecken, Stöße,<br/>Verschneidung, Meshes"]
    D --> L["component_quantities<br/>1× je Stand"] --> B[Bauteil-Liste]
```

- `DerivedModel::of(&ProjectSnapshot)`
  ([derived_model.rs](../../crates/project-kernel/src/derived_model.rs)) hält `walls()`,
  `slabs()` und `openings()` in der Reihenfolge der einzelnen `derive_*`-Funktionen und findet
  ein Bauteil mit `wall(id)`, `slab(id)` und `opening(id)` über eine Map. Die Öffnungen leitet es einmal ab und gruppiert sie
  einmal nach Wand. `derive_wall_parameters`, `derive_slab_parameters` und
  `derive_opening_parameters` bleiben für Aufrufer mit nur einem Bedarf.
- **Wer es hält:** das offene Projekt neben seinem Snapshot (Pen Set und Umbau-Filter wechseln
  leitet nicht neu ab; nach einer Änderung entsteht es aus dem vorigen, siehe unten #631), jeder gemerkte Commit (Vergleich und Ansicht eines Branches), und je
  Vorschau eines AI Change Set und je Seite eines Merges eines beim Zeichnen. Der Snapshot
  selbst merkt sich nichts.
- **Im Profil** ist das Bauen des Modells ein Lauf der Stufe `derive`: einer statt sechs beim
  Öffnen und je Änderung.
- **Feldtabelle einmal je Bauteilart:** Jeder gelesene Wert eines Fensters oder einer Tür baute
  vorher die ganze Feldtabelle neu, rund 1 ms je Öffnung und damit fast die ganze Zeit des
  Ableitens. Die Tabellen von Wand, Decke, Fenster und Tür (`component/*/fields.rs`) entstehen
  jetzt einmal; das macht auch das Prüfen schneller.
- **Richtwert** (Release, erzeugte Projekte, ohne OCCT, andere Läufe daneben; die Messung nach
  M26 steht in Abschnitt 12): Ableiten beim Öffnen bei 1000 Elementen 2,6–3,2 → 0,18 s, bei 2500
  7,5–7,7 → 0,35 s.
- **Verschneidung (#497):** Das Modell hält je Bauteil einen `JoinBody` (Layer, Hüllquader,
  Umriss im Grundriss) mit seinen Partnern (`join_bodies()`,
  [intersection_group.rs](../../crates/project-kernel/src/intersection_group.rs)). Vorher
  rechneten Wände und Decken die Körper der jeweils anderen Seite und dazu den eigenen je
  einmal. Die Partner beider Seiten kommen aus einem Durchgang über die Paare Wand × Decke; der
  Vergleich verwirft erst nach Layer und Hüllquader und rechnet nur beim Rest mit den Umrissen.
  Ein räumlicher Index lohnt dafür nicht: Bei 2500 Elementen (846 Wände × 163 Decken) braucht
  `derive_slab_parameters` samt allen Körpern und Paaren 7 ms.
- **Meshes (#497):** `wall_meshes`, `slab_meshes`, `WallBody::joined` und die beiden
  `meeting` in `geometry` nehmen `&DerivedModel` und leiten nichts selbst ab; Partner finden
  sie über die ID statt mit einer Suche durch alle Wände.
- **Bauteil-Liste (#497):** `component_list` leitete vorher je Aufruf alle Öffnungen neu ab und
  lief nach jedem Schritt viermal, weil „Bauteile“, „KI-Chat“, „Kommentare“ und „Notizen“ sie
  je selbst luden. Jetzt entstehen die Mengen aus dem Modell, einmal je Stand
  (`component_quantities`), in der eigenen Stufe `quantities` des Profils, und die Oberfläche
  lädt die Liste je Projektstand einmal für alle
  ([ComponentListSource.tsx](../../app/src/workspace/ComponentListSource.tsx)).
- **Eine neue Bauteilart** bekommt ihr typisiertes Feld im `DerivedModel` und eine Quelle in
  `ComponentSources`. Wird sie mit anderen verschnitten, gibt ihr Modul die Fläche dafür
  (`ComponentModule::join_plan`), und das der Art, deren Fuß oder Kopf in der anderen liegt,
  nennt die andere (`cut_against`, [#549](https://github.com/ghostcrawler24/Formwerk/issues/549)).
  Der Trait hält auch das Ableiten nach einer Änderung richtig: Was der Schlüssel der Art nennt,
  löst es neu aus; findet sie ein Bauteil durch Suchen statt über einen Verweis, nennt sie es in
  `searched_components`.
- **Nach einer Änderung nur Betroffene, gebaut (#631).** `DerivedModel::after(vorher, nachher)`
  macht das Modell eines Stands aus dem des Stands davor. Das Ergebnis ist dasselbe wie
  `DerivedModel::of(nachher)`; neu abgeleitet werden nur Bauteile, für die sich etwas geändert
  hat. Es gibt dazu keine eigene Liste von Regeln: Die Eingaben des Cache-Key (`CacheInput`)
  nennen die Entity, von der sie kommen, und das Modell merkt sich diese Namen je Bauteil
  ([changed_entities.rs](../../crates/project-kernel/src/changed_entities.rs)).
  - **Geändert** (`ChangedEntities`) ist jede Entity, die in den beiden Ständen nicht gleich ist:
    3D Objects, Geschosse und CAD-Attribute einzeln, die Projekteinstellungen als Ganzes. Nur
    Records mit anderem Text werden dafür angesehen; der übrige Inhalt ist geteilt und wird nicht
    verglichen.
  - **Ein Verweis, der ins Leere führte,** steht in keinem Schlüssel. Kommt eine Entity dazu, gilt
    darum auch alles als geändert, dessen Record ihre ID nennt.
  - **Suchen ohne Verweis** werden nach jeder Änderung wiederholt: die Öffnungen einer Wand samt
    Eckfenstern aus der Nachbarwand und die Decke unter einer Öffnung mit `slabTop`. Findet die
    Suche andere, wird das Bauteil neu abgeleitet.
  - **Verschneidung:** Nur Körper betroffener Wände und Decken entstehen neu, und nur Paare mit
    ihnen werden geprüft. Wer danach andere Partner hat, wird auch neu abgeleitet, ebenso jede
    Wand, in der eine neu abgeleitete oder weggefallene Öffnung liegt.
  - **Im Zweifel alles:** bei zwei 3D Objects mit derselben ID, bei geänderten
    Projekteinstellungen ohne Projekt-ID und nach einem Modell, dem Wände fehlen (`with_walls`).
  - **Wer es nutzt:** das offene Projekt nach jeder Änderung, auch nach Rückgängig und einem Laden
    im selben Ordner, und die Vorschau eines AI Change Set. Stände von Commits leiten weiter ganz
    ab. Das Profil zählt die abgeleiteten Bauteile (`components` an der Stufe `derive`).
  - **Test:** `crates/project-kernel/tests/derived_after_change.rs` vergleicht Stand und Modell nach
    jedem Schritt zufälliger Folgen (fester Startwert, alle Fixtures) mit frisch gebauten; der
    Orchestrator der Tests vergleicht das Modell nach jeder Änderung in allen Testprogrammen.
  - **Zeiten** (Release, Median aus 9, erzeugte Projekte, ohne OCCT; daneben liefen Builds anderer
    Tickets, darum zwei Durchgänge). Höhe einer Wand geändert, 11 Bauteile neu abgeleitet:

    | Bauteile | Stand vorher | Stand nachher | Ableiten vorher | Ableiten nachher |
    |---|---|---|---|---|
    | 1000 | 12,9 / 22,2 ms | 0,08 / 0,12 ms | 50 / 80 ms | 11 / 16 ms |
    | 2500 | 45,6 / 56,9 ms | 0,14 / 0,17 ms | 200 / 251 ms | 29 / 34 ms |
    | 5000 | 84,6 / 96,8 ms | 0,16 / 0,24 ms | 400 / 505 ms | 45 / 61 ms |

    Eine Änderung an allen Baustoffen betrifft bei 5000 fast alles (4674 Bauteile) und dauert so
    lange wie ganz ableiten. Ohne jede Änderung kostete das Übernehmen bei 5000 noch 31–36 ms;
    seitdem teilen die Modelle die übernommenen Werte, statt sie zu kopieren. Danach ist nicht
    neu gemessen.
- **Die Prüfung** nutzt das Modell nicht: `validate_project` leitet nichts ab, sondern liest die
  Records selbst, weil es auch meldet, was nicht lesbar ist und im Modell fehlt.
- **Nach einer Änderung nur Betroffenes prüfen, gebaut (#632).** `ValidationReport::after(nachher)`
  macht den Bericht eines Stands aus dem eines früheren. Das Ergebnis ist dasselbe wie
  `validate_project(nachher)`, auch in der Reihenfolge; neu geprüft werden nur 3D Objects, für die
  sich etwas geändert hat.
  - **Wovon eine Prüfung abhängt, wird aufgezeichnet, nicht aufgezählt**
    ([snapshot_reads.rs](../../crates/project-kernel/src/snapshot_reads.rs)): Während ein 3D Object
    geprüft wird, merkt sich der `ProjectSnapshot`, wonach es fragt: ein Record, ein Geschoss, ein
    CAD-Attribut oder 3D Objects mit einer ID, die Öffnungen eines Host, die Decken eines
    Geschosses, die Assets, das ID-Schema. Auch eine Suche ohne Treffer zählt. Der Cache-Key
    reicht dafür nicht: Die Prüfung liest auch Geschwister in der Wand, Eckfenster aus der
    Nachbarwand und bei doppelter ID das letzte 3D Object.
  - **Geändert** ist, was die Records mit anderem Text vorher und nachher beantworten
    (`ChangedReads`). Eine Prüfung gilt weiter, wenn nichts davon in ihren Fragen steht. Fragt sie
    nach einer ganzen Liste, läuft sie nach jeder Änderung.
  - **Je Bauteil oder Paar** läuft alles in `check_object` (`validation.rs`): Felder, Verweise,
    Host, Verbindungen, Überschneidungen und Wandtaschen, Prüfungen der Art
    (`ComponentModule::validate`).
  - **Projektweit** laufen weiter ganz: Pflicht-Records, lesbares JSON, Projekt, Geschosse, Zähler,
    Kürzel, CAD-Attribute, Assets, Form der IDs, Ansichten, Kommentare, Notizen, Dokumentation,
    doppelte IDs, Provenance und Merge Logs.
  - **Wer es nutzt:** jede Änderung am offenen Projekt, auch Rückgängig und Wiederholen, die
    Einträge eines AI Change Set und der Stand vor einer Änderung, wo er zum Vergleich geprüft wird
    (Löschen, „Records ersetzen“). Ganz geprüft wird beim Öffnen, nach Branch-Wechsel, Pull und
    Merge, nach einem Schreibfehler und für Stände von Commits.
  - **Test:** `crates/project-kernel/tests/validation_after_change.rs` vergleicht nach jedem
    Schritt zufälliger Folgen (alle Fixtures, auch fehlerhafte, doppelte IDs, kaputte Records) mit
    der vollen Prüfung und hat je Suche ohne Verweis einen eigenen Fall; der Orchestrator der Tests
    vergleicht den Bericht nach jeder Änderung.
  - **Zeiten** (Release, Median aus 9, erzeugte Projekte; daneben liefen Builds anderer Tickets,
    vorher und nachher in getrennten Läufen). Höhe einer Wand geändert:

    | Bauteile | Prüfen vorher | Prüfen nachher | neu geprüft |
    |---|---|---|---|
    | 1000 | 34 ms | 3,7 ms | 5 |
    | 2500 | 84 ms | 6,0 ms | 5 |
    | 5000 | 191 ms | 7,4 ms | 6 |

    Eine Änderung an allen Baustoffen betrifft bei 5000 fast alles (4674 Bauteile) und dauert mit
    137 ms so lange wie ganz prüfen (144 ms im selben Lauf). Ganz prüfen dauert mit dem
    Aufzeichnen in zwei Läufen 144 und 201 ms, vorher ohne 191 ms: Ein Aufschlag geht in der
    Streuung unter.
  - **Was projektweit bleibt,** kostet bei 5000 zusammen rund 6 ms, keine Regel mehr als 2 ms
    (doppelte Branch-IDs 1,8, doppelte IDs 1,2, Form der IDs 1,2). Ein eigener Weg je Regel lohnt
    dafür nicht. Nur die Form der IDs brauchte vorher 8 ms, weil sie den Pfad jedes 3D Object mit
    allen anderen Dateien verglich; jetzt überspringt sie 3D Objects.
- **Richtwert zu #497** (Release, erzeugte Projekte, ohne OCCT): `component_list` bei 1000
  Elementen 81 → 5 ms, bei 2500 333–402 → 14 ms, jede weitere Liste desselben Stands 2 bzw.
  4 ms. Das Ableiten selbst bleibt etwa gleich (2500: 360 → 339 ms); rund zwei Drittel davon
  sind die Öffnungen.

### 3.5 Doppeltes Laden und Validieren streichen

| Ablauf | heute | Ziel |
|---|---|---|
| Öffnen | gebaut (#498): 1× / 1×; vorher 3× `load_project`, 3× `validate_project` | 1× / 1× |
| Änderung | gebaut (#499): 1× / 1× (Löschen 1× / 3×), seit #630 liest das Laden nur geänderte Dateien; vorher 2× / 2× (2× / 4×) | 1× laden, danach weder laden noch prüfen |
| `workingChanges()` nach jedem Zustand | gebaut (#500): 0× / 0×; vorher 2× / 2×, je Schritt zweimal gerufen | 0× / 0× |

- **Änderung, gebaut (#499).** Vorher lud der Kernel das Projekt für die Änderung, prüfte den
  Stand danach und schrieb ihn; dann las und prüfte `reload()` denselben Stand noch einmal.
  - Jetzt lädt [state_on_disk.rs](../../crates/application-orchestrator/src/state_on_disk.rs)
    den Ordner einmal **vor** dem Anwenden (`load_for_change`), wendet die Änderung darauf an
    (`apply_to_disk`) und übernimmt Snapshot und `ValidationReport` des Kernels als offenes
    Projekt (`adopt`). Das gilt für jede Änderung über `Orchestrator::apply`, für Rückgängig und
    Wiederholen, für die Einträge eines AI Change Set (zusammen einmal laden; jeder Eintrag geht
    auf den Stand nach dem vorigen) und für den Provenance Log der KI (einmal laden, einmal
    prüfen).
  - **Änderungen von Hand im Projektordner** kommen mit diesem einen Laden in den Zustand: Der
    Kernel baut den Stand danach aus dem geladenen, nicht aus dem im Speicher. Eine von Hand
    geänderte Datei steht also nach der nächsten Änderung im Zustand, wie vorher. Was jemand
    zwischen dem Laden und dem Ende des Schreibens an anderen Dateien ändert, kommt erst mit der
    nächsten Änderung dazu.
  - Eine blockierte Änderung lässt das offene Projekt, wie es ist, ohne neues Ableiten. Nur wenn
    der geladene Stand ein anderer ist (von Hand geändert), wird er geprüft und übernommen;
    ebenso, wenn Rückgängig eine von außen geänderte Datei meldet.
  - Nach einem Schreibfehler wird der Ordner neu geladen, weil niemand sicher weiß, was darauf
    steht. Das ID-Schema wird für jeden übernommenen Stand neu bestimmt (`branch-codes.json`);
    lässt sich der Branch dann nicht lesen, bleibt das der Änderung, denn sie ist geschrieben
    ([#678](https://github.com/ghostcrawler24/Formwerk/issues/678)).
  - Weiter geladen wird, wo nicht der Kernel geschrieben hat: Branch-Wechsel, Merge, Pull,
    Migration der IDs, neues Kürzel (`branch-codes.json`).
  - Dass der Stand im Speicher der auf der Platte ist (Records mit Text und Reihenfolge,
    Projektionen, Project Index, ID-Schema, Diagnosen, seit #631 das `DerivedModel`), prüft der Orchestrator der Tests nach
    **jeder** Änderung in allen Testprogrammen (`set_after_change`, `assert_as_on_disk` in
    `tests/support`).
  - **Richtwert** (Release, erzeugte Projekte, ohne OCCT, andere Läufe daneben; Median aus zehn
    Wänden, in Klammern die Spanne): Wand anlegen bei 1000 Elementen 0,9 (0,7–1,7) → 0,5 s
    (0,4–0,6), bei 2500 2,7 (1,8–4,0) → 1,8 s (1,3–3,4). Im ruhigeren der beiden Durchgänge bei
    2500 verteilt sich das so: Laden 0,8–1,1 → 0,5–0,6 s, Prüfen 0,5–0,6 → 0,3 s, Ableiten
    unverändert 0,3–0,4 s, Rest 0,1 s. Größter Posten blieb das eine Laden, das jede Datei des
    Ordners las; seit #630 liest es nur die geänderten (nächster Punkt).
- **Nur geänderte Dateien lesen, gebaut (#630).** Das Laden vor einer Änderung geht den Ordner
  durch, liest aber nur Dateien, von denen nicht sicher ist, dass sie noch den Text ihres Records
  im offenen Stand haben; die übrigen Records übernimmt es samt gelesenem JSON
  (`RecordFiles::load(&snapshot)` in
  [record_files.rs](../../crates/project-kernel/src/record_files.rs)). Das Ergebnis ist der Stand,
  den `load_project` gibt. Es nennt dazu die Pfade der geänderten, neuen und fehlenden Records
  (`LoadedRecords::changed`) und die Zahl der gelesenen Dateien (`files_read`, im Profil
  `filesRead` an der Stufe `load`).
  - **Auch im Speicher nur Geändertes (#631):** Ein Stand teilt mit dem davor den Inhalt jedes
    unveränderten Records und jede Liste (3D Objects, Geschosse, CAD-Attribute …), die gleich
    bleibt. Gelesen werden nur die geänderten Records, ihre Einträge kommen an ihren Platz in der
    Reihenfolge der Pfade. Project Index und Positionen entstehen nur neu, wenn sich eine Liste
    ändert, beim Verschieben einer Wand also nicht.
  - **Woran eine unveränderte Datei erkannt wird** (`Stamp` in
    [file_stamp.rs](../../crates/project-kernel/src/file_stamp.rs)): Größe, Zeit des letzten
    Schreibens, Zeit der letzten Änderung an der Datei (`ctime`, unter Windows `ChangeTime`) und
    Nummer der Datei auf dem Laufwerk. Größe und Schreibzeit allein reichen nicht: Entpacken und
    Kopieren behalten die Zeit des Originals, manche Werkzeuge setzen sie zurück, und zwei gleich
    große Dateien mit gleicher Zeit können die Namen tauschen.
  - **Im Zweifel wird gelesen:** eine Datei, deren letzte Änderung beim Lesen keine 3 s her war
    (eine zweite Änderung könnte dieselbe Zeit tragen, wie bei Git), eine mit einer Zeit in der
    Zukunft, ein Link und eine, zu der das Dateisystem nichts sagt.
  - **Gefragt wird die Datei, nicht ihr Ordner.** Windows führt Größe und Zeit auch im Ordner,
    dort bleiben sie aber alt, wenn über einen Hardlink geschrieben wurde. Die Frage je Datei
    kostet bei 5000 Elementen (5013 Dateien, Rechner unter Last) in einem Thread 0,5–0,8 s, in
    acht rund 0,12 s; darum fragen bis zu acht Threads, und auch der Gang durch die Ordner läuft
    so.
  - **Unbemerkt** bleibt nur, was ein Programm in eine Datei geschrieben hat, die es noch offen
    hält: Windows setzt die Zeiten erst beim Schließen. Danach wird sie gelesen.
  - Das Öffnen liest jede Datei und merkt sie sich, sodass schon die erste Änderung danach nur
    Geändertes liest. Ganz gelesen wird weiter nach einem Schreibfehler, einem Branch-Wechsel,
    Merge und Pull und beim Schreiben von `branch-codes.json`. Auch die Working Changes lesen
    nach einer Handänderung nur die geänderten Dateien.
- **Öffnen, gebaut (#498).** Vorher lud `complete_cad_attributes` das Projekt für das ID-Schema
  und noch einmal für die Ergänzung und prüfte es davor und danach, auch wenn nichts fehlte;
  dann lud und prüfte das Öffnen selbst.
  - Jetzt lädt `open_project`
    ([projects.rs](../../crates/application-orchestrator/src/projects.rs)) einmal, nach der
    ID-Migration und dem Entfernen der alten Agent-Doku. Der Kernel stellt mit
    `complete_loaded_project(&snapshot)` am geladenen Stand fest, ob etwas fehlt. Fehlt nichts,
    prüft und schreibt er nichts, und der geladene Stand wird einmal geprüft.
  - Fehlt etwas (Projekte aus M1 bis M3), gelten der Snapshot und der `ValidationReport` aus dem
    Ergebnis der Ergänzung: 1× laden, 2× prüfen (der ergänzte Stand, dazu der davor für die
    Regel „nur ein neuer Fehler blockiert“). Lässt sich die Ergänzung nicht schreiben, lädt das
    Öffnen den Ordner noch einmal, damit der Speicher sicher dem Stand auf der Platte gleicht.
  - Ein geprüfter Stand heißt im Orchestrator `CheckedSnapshot` (Snapshot mit ID-Schema und
    seine Prüfung); `load_checked` macht daraus das offene Projekt, ohne zu laden oder zu prüfen.
  - Auch das Feststellen baute den Snapshot vorher dreimal neu auf (`with_changes` ohne
    Änderungen) und kopierte jeden Record; beides entfällt, wenn nichts fehlt.
  - Klonen öffnet über denselben Weg. Eine Migration lädt zusätzlich die Stände der Branches,
    die sie umstellt.
  - **Alte Freiformen suchen (#553)** darf ein Projekt ohne sie fast nichts kosten. Die
    Versionsverwaltung liest dafür mit `files_in_folders` über alle Branches nur die Ordner
    `objects/generic…` der letzten Commits und jeden gleichen Ordner einmal; Stände lädt das
    Öffnen erst, wenn dort eine liegt. Gemessen an 400 Bauteilen (davon 10 Objekte) und 20
    Branches neben `main` (Debug-Profil, andere Läufe daneben, Median aus sechs Runden, in
    Klammern die Spanne): Die Suche kostet 51 ms (41–67) statt 3,7 s (3,3–6,2) im ersten
    Entwurf, der jeden Commit mit dem Ordner verglich, und liest 10 statt 210 Dateien. Dazu
    kommt ein weiteres Auflisten der Branches mit 34 ms (27–54); das ganze Öffnen dauert so
    0,61 s (0,54–0,87).
  - **Fehlende Views suchen (#579)** liest je Branch nur vier Records und die Views und View
    Overrides unter `views/` des letzten Commits; Stände lädt das Öffnen erst, wenn einem Branch
    etwas fehlt. Alle drei Suchen (ID-System, Freiform, Views) lesen nur Branches, deren letzter
    Commit nicht in `migrated-branches.json` steht (nutzerlokal, `migrated_branches.rs`): Ein
    umgestelltes Projekt ohne neue Commits kostet nur das Auflisten der Branches, danach ein
    Branch je neuem letztem Commit. Zeiten sind noch nicht gemessen.
  - Nach einem Wechsel des Branch und einem Pull prüft `reload_after_checkout` nur den Stand, den
    es ohnehin lädt; die anderen Branches liest es erst, wenn dieser von vorher ist.
  - **Richtwert** (Release, erzeugte Projekte, ohne OCCT, andere Läufe daneben; die Messung nach
    M26 steht in Abschnitt 12): Öffnen im Orchestrator bei 1000 Elementen 1,1–1,8 → 0,5–0,6 s,
    bei 2500 3,1–4,9 → 1,5–2,2 s. Ohne den ersten Lauf nach dem Build: Er lud 8,6 s (1000) und
    18,9 s (2500), vermutlich weil die Dateien nicht mehr im Cache von Windows lagen. Dieses
    erste Lesen von der Platte bleibt auch bei einem einzigen Laden.
- **Working Changes, gebaut (#500).** Vorher lud `working_changes()` bei jedem Aufruf den Ordner
  und den Stand des letzten Commits und prüfte den Ordner zweimal (Change Summary und
  `commitBlocked`).
  - Jetzt vergleicht es ([working_changes.rs](../../crates/application-orchestrator/src/working_changes.rs))
    zwei Stände im Speicher: das offene Projekt mit seinem `ValidationReport` und den Stand des
    letzten Commits (`LastCommit`, höchstens einer). Der Kernel nimmt die Prüfungen als Argument
    (`summarize_checked_change`).
  - **Der Commit-Stand hängt an der Commit-ID**, nicht an Aufrufstellen: Jeder Aufruf fragt
    `head_commit`. Steht dort ein anderer Commit (Model Commit, Branch-Wechsel, Merge, Pull, auch
    ein `git commit` neben Formwerk), entsteht dessen Stand einmal, beim ersten Aufruf danach.
    Mit den Szenen eines Commits (`KeptStates`, `commit_snapshot`) teilt er sich den Snapshot.
    Seine Prüfung entsteht einmal, wenn das erste gelöschte Bauteil sie braucht.
  - **Der Commit-Stand kommt aus dem Stand des Projektordners** (`commit_state_like`), ohne nach
    `.cache/commits/` zu schreiben und ohne ihn von dort zu laden. `VersionControl`
    (`differences_of_commit`) vergleicht die Records im Speicher mit dem Baum des Commits über
    die Hashes, mit denen Git Dateien und Ordner benennt; ein Ordner mit gleichem Hash hat
    dieselben Dateien und wird nicht weiter gelesen. Ohne Unterschied sind es genau die Records
    des Commits, und der Kernel übernimmt sie (`ProjectSnapshot::as_loaded_from`, kein *Laden*).
    Sonst liest Git nur die Dateien, die anders sind, und der Kernel baut den Stand damit neu
    (ein *Laden* im Profil).
  - Weil der Inhalt des Commits entscheidet und nicht, was Formwerk zuletzt getan hat, stimmt der
    Stand auch bei Records, die `.gitignore` ausschließt, bei Filtern und Zeilenenden
    (`core.autocrlf`, `.gitattributes`) und bei einer Handänderung vor, während oder nach dem
    Commit. Der übernommene Stand hat wie ein geladener kein ID-Schema und als `root` den Ordner
    unter `.cache/commits/`, der dafür nicht existieren muss.
  - Nach `.cache/commits/` schreibt weiter, wer die Dateien eines Commits oder einen beliebigen
    anderen Commit aus einem Ordner braucht (`commit_state`): der Merge. Die Umstellungen beim
    Öffnen und die Auflösung alter IDs lesen ihre Commits im Speicher
    ([#579](https://github.com/ghostcrawler24/Formwerk/issues/579)); sonst erschienen sie in einem
    Repository, dessen `.gitignore` `.cache/` nicht ausschließt, als Working Changes.
  - **Änderungen von Hand im Projektordner** erscheinen wie vorher. `RecordFiles`
    ([record_files.rs](../../crates/project-kernel/src/record_files.rs)) sagt ohne Laden, ob der
    Ordner noch die Records des offenen Stands enthält: Es geht den Ordner durch und merkt sich
    je gelesener Datei ihren `Stamp` und den Hash des Texts. Nur Dateien mit einem neuen `Stamp`
    liest es und vergleicht den Text mit dem Record; so braucht kein Schreiben von Formwerk etwas
    zu melden. Was der `Stamp` enthält und was unbemerkt bleibt, steht oben bei #630. Passt der
    Ordner nicht, wird er geladen und geprüft, bis ihn die nächste Änderung in den Zustand nimmt.
  - **Der Model Commit** liest vor dem Commit jede Datei neu und vergleicht sie mit dem offenen
    Stand; nur wenn alle gleich sind, gilt dessen Prüfung. Sonst lädt und prüft er wie vorher.
    Eine Handänderung mit Fehler kommt so in keinem Fall in die History.
  - Eine Branch ID auf `main` (`branchIdOnMain`) ist ein Fehler des offenen Stands und sperrt
    den Model Commit wie jeder andere (#544); auch ein neu geladener Ordner wird mit dem
    ID-Schema des aktuellen Branch geprüft. Bekommt ein `main` ohne Commit beim Öffnen Main IDs
    für seine Branch IDs, prüft der Kernel den Stand danach ein zweites Mal; geladen wird auch
    dann nur einmal.
  - **Branch-Wechsel neben Formwerk:** Macht Git auf der Konsole einen anderen Branch zum
    aktuellen (`git switch main`, `git merge --ff-only variante`), können die Records im Ordner
    dieselben bleiben, aber ob eine Branch ID ein Fehler ist, ändert sich. Wer die Prüfung des
    offenen Stands verwendet (`working_changes`, `model_commit`, Projektzustand, Übersicht der
    KI), fragt deshalb zuerst `Orchestrator::rechecked`
    ([id_scheme.rs](../../crates/application-orchestrator/src/id_scheme.rs)): Weicht das
    ID-Schema des aktuellen Branch ab, prüft der Kernel den offenen Stand damit einmal neu, ohne
    zu laden; sonst bleibt es bei 0× / 0×. Das Schema bestimmen heißt, `HEAD` und den schon
    geladenen Record `branch-codes.json` zu lesen: rund 6 ms bei 2513 Records im Debug-Build,
    unter 1 % der 680 ms, die `working_changes` dort insgesamt braucht.
  - Dass Einträge, Reihenfolge und `commitBlocked` die eines frischen Ladens sind, prüft der
    Orchestrator der Tests bei **jedem** Aufruf und seit #629 bei jedem Zustand in allen
    Testprogrammen (`set_after_working_changes`, `assert_fresh_working_changes` in
    `tests/support`).
  - Richtwert je Aufruf (vor #629) (Release, generierte Projekte, Median, Rechner unter Last): 1000 Elemente
    0,9 s → 0,11 s, 2500 Elemente 2,9 s → 0,3 s. Was bleibt, ist fast nur der Gang durch den
    Ordner (0,08–0,16 s bzw. 0,23–0,37 s); alle Dateien zu lesen kostete dort 0,2–0,3 s bzw.
    0,6–0,8 s.
  - Richtwert des **ersten** Aufrufs nach einem neuen Commit (Release, 2500 Elemente, 2513
    Dateien, Rechner unter Last): nach einem Model Commit 8,3–8,8 → 0,3–0,6 s, nach einem
    Branch-Wechsel 8,5–9,3 → 0,3–0,4 s, nach dem Öffnen mit einer offenen Änderung 13,9 → 1,3 s;
    jeder weitere 0,2–0,3 s. Die Zeit kosteten vorher die vielen kleinen Dateien: Ordner anlegen
    1,7–2,6 s, Dateien schreiben 3,7–4,9 s, Blobs aus Git lesen 1,6–2,3 s, Laden 0,8–1,5 s;
    Umbenennen nur 0,01 s. Dieselben Bytes in **eine** Datei zu schreiben dauert 0,01 s, es liegt
    also am Preis je Datei (Dateisystem und Virenscanner, nicht getrennt gemessen).
- **Working Changes mit jedem Zustand, gebaut
  ([#629](https://github.com/ghostcrawler24/Formwerk/issues/629)).** Vorher rief das Panel *Git*
  nach jedem Schritt `workingChanges()` auf, und das ging jedes Mal den Projektordner durch und
  verglich alle Entities.
  - Jeder `ProjectState` trägt `workingChanges`, denselben Typ wie die Antwort des Commands. Der
    Command bleibt für andere Aufrufer, z. B. die Frage vor einem Pull.
  - **Verglichen werden nur geänderte Dateien:** `summarize_checked_change` nimmt die Records, die
    in beiden Ständen nicht dieselben sind (`records_changed_to`: gemeinsame Records erkennt es am
    Zeiger, sonst am Text), und vergleicht nur deren Entities. Ist eine Datei unter `cad/` anders,
    zählen alle CAD-Attribute, weil eine doppelte ID dort über Dateien hinweg gilt.
  - **Nichts wird fortgeschrieben:** Verglichen wird immer der Stand jetzt mit dem des letzten
    Commits, nicht mit den Working Changes davor. Darum kann nach Rückgängig, Branch-Wechsel, Merge,
    Pull oder einem Commit neben Formwerk nichts veralten.
  - Nach einer Änderung, einem Wechsel oder beim Öffnen steht der Stand gerade so auf der Platte;
    niemand geht den Ordner dafür noch einmal durch. Nur `projectState()` (*Aktualisieren*) sieht im
    Ordner nach und zeigt so auch Änderungen von Hand.
  - Das erste gelöschte Bauteil braucht die Prüfung des Commit-Stands. Sie entsteht aus der des
    offenen Stands (#632), geprüft wird nur, was seit dem Commit anders ist.
  - **Ohne Git-Repository oder bei einem Git-Fehler** gilt die Änderung trotzdem: Der Zustand trägt
    statt `workingChanges` den Grund als `workingChangesFailure`, und das Panel zeigt ihn.
  - **Oberfläche:** Liste, Commit-Knopf und die Markierung im Verlauf lesen aus dem Projekt-Store.
    Nach einem Model Commit holt der Workspace den Zustand neu (`useStateAfterCommit`). Remote,
    Branches und Verlauf lädt das Panel nur nach, wenn sich das Repository geändert haben kann.
  - Zufällige Folgen vergleichen mit der vollen Berechnung: `derived_after_change.rs` im Kernel und
    `state_working_changes.rs` im Orchestrator (Änderung, Rückgängig, Commit, Branch, Merge, Pull,
    Handänderung, Commit neben Formwerk).
  - Gemessen am 30.12.2026 **vor** dem Umbau (Commit `c4e1e019`, Release, 5000 Bauteile, 20
    Änderungen, neben anderen Läufen): eine Änderung 463 ms im Median (384 bis 664), der Aufruf
    `workingChanges()` danach noch einmal 254 ms (216 bis 282), der erste 1357 ms. Dieser Aufruf
    entfällt.
  - Gemessen am 2.1.2027 **nach** dem Umbau (Commit `6268b762`, Release, 5000 Bauteile, 20 Änderungen,
    mit einer Test-Engine statt OpenCascade, ohne andere Läufe): eine Änderung **302 ms** im Median
    (290 bis 335), samt Working Changes; die erste nach einem Model Commit 787 ms. Der Aufruf
    `workingChanges()` danach, den die Oberfläche nicht mehr macht, kostet 128 ms (116 bis 149).
    Vorher liefen andere Programme mit, der Abstand ist also nicht allein der Umbau.

### 3.6 Fang auf Schnittpunkte ohne O(n²) pro Mausbewegung

Gebaut mit M26 (#504). Vorher schnitt `snapToIntersection` bei jeder Mausbewegung **alle**
Wandpaare (bei 400 Wänden etwa 80 000 Schnittberechnungen pro Event).

- [DrawingAid.ts](../../app/src/workspace/DrawingAid.ts) schneidet paarweise nur noch Wände,
  deren verlängerte Achse den Fangkreis trifft (exakter Abstand Punkt–Gerade, mit 1 µm Reserve
  für die Rundung am Rand). Gefundene Punkte und Auswahl sind dieselben wie beim Vergleich
  aller Paare.
- Bogenwände nehmen am Schnittpunkt-Fang nicht teil, es braucht für sie keinen Kreisabstand.
- Nichts wird pro Szene vorberechnet. Ein räumlicher Index bleibt Thema von 6.3.

---

## 4. Stufe 2: Nur Änderungen übertragen und zeichnen

Der größte Hebel für flüssiges Bearbeiten. Vor M27 floss bei jeder Änderung das ganze Modell
durch die Kette; Ziel war, dass nur das Geänderte fließt.

**Gebaut mit M27** ([Spec #487](https://github.com/ghostcrawler24/Formwerk/issues/487)). Die Diagramme unten zeigen den
Entwurf vom November 2026; was davon wie gebaut ist, sagt der Absatz **Gebaut** im Abschnitt.

- **Statt eines Deltas ein Key je Mesh:** Das Backend schickt den ganzen Zustand, darin aber nur
  Verweise auf Meshes. Die Oberfläche holt binär, was ihr fehlt (#618, #619, #620, #622, #623), und
  zeichnet in 3D (#621) und im Grundriss (#625) nur neu, was einen neuen Key hat.
- **Im Backend** rechnet nach einer Änderung nur neu, was sie betrifft: Laden (#630), Ableiten
  (#631), Prüfen (#632), Working Changes (#629) und Geometrie. Seit
  [#633](https://github.com/ghostcrawler24/Formwerk/issues/633) hängt eine Wand dabei nur noch an den
  Verbindungen, die sie formen: Wer eine Trennwand verschiebt, rechnet die Außenwand neu, in die sie
  stößt, aber nicht mehr deren Fenster und Nachbarn.
- **In der Oberfläche** hören Panels nur auf ihren Teil des Zustands (#627), und Folgeaufrufe laufen
  nur, wenn sich ihre Antwort geändert haben kann (#628).
- **Wirkung:** Eine Wand verschieben dauert noch ein Siebtel bis zwei Fünftel der Zeit; die Zielzeit
  ist verfehlt ([Messung](#wand-verschieben-bis-neu-gezeichnet)).

### 4.1 Szenen-Diff im Backend

**Gebaut davon (#618): Mesh Key und Mesh-Store**, nach der Entscheidung in
[Abschnitt 11](#stufe-2) statt des Deltas unten. Jedes `SceneMesh` nennt seine Geometrie mit
`meshKey` (Cache-Key, Schicht und Geometrie-Version), und ein gemeinsamer Mesh-Store im
Orchestrator hält sie für die zuletzt gelieferten Zustände, lesbar ohne den Backend-Thread
([ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md#mesh-key-und-mesh-store)).
Holen lässt sie sich mit `meshes(keys)` ([4.2](#42-binär-statt-json)). Im Zustand steht sie seit
[#623](https://github.com/ghostcrawler24/Formwerk/issues/623) nicht mehr: `SceneMesh` ist ein
Verweis aus Bauteil-ID, Mesh Key, Schicht, Oberfläche und den Angaben des Layers
([Größe vorher und nachher](#größe-des-projektzustands)). Der Mesh-Store der UI (#620, `app/src/backend/MeshStore.ts`) holt je Zustand
in einem Aufruf nur die fehlenden Keys und gibt den Zustand erst weiter, wenn alle da sind; er hält
die Meshes des gezeigten Zustands und nicht mehr benutzte, zusammen bis 512 MB. Vergleich, 3D-View
eines anderen Branches, Merge und Vorschau der KI holen ihre Meshes seit #622 aus demselben Store
([Meshes holen](../../app/README.md#meshes-holen)).

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    subgraph Backend
        A[Neue Szene] --> B{Vergleich mit<br/>zuletzt gesendeter<br/>Szene je entityId}
        B --> C[added: neue Meshes]
        B --> D[changed: neue Meshes]
        B --> E[removed: nur IDs]
        B --> F[flags: locked / wireframe /<br/>aiAccess geändert<br/>ohne Geometrie]
    end
    C & D & E & F --> P[SceneDelta]
    P -->|IPC, klein| UI[Frontend]
```

- Der Orchestrator merkt sich pro Entity den Cache-Key, den das Frontend zuletzt bekommen hat.
- `ChangeResult` und `ProjectState` tragen statt `scenes` / `allStoreysScene` ein
  `SceneDelta { revision, added, changed, removed, flags }`. Beim Öffnen ist das Delta einfach
  „alles added“.
- Die Revision schützt vor verlorenen Deltas: Passt sie nicht, fordert das Frontend einen
  vollen Stand an.
- Meshes nur **einmal** senden; die Geschosse verweisen nur auf die Entity-IDs. Das halbiert
  die Datenmenge sofort.
- Grundriss-Daten (Linien, Schnittflächen, Schraffuren) genauso pro Entity bündeln, damit
  sie ebenfalls als Delta reisen.

### 4.2 Binär statt JSON

**Gebaut (#619):** der Command `meshes(keys)` und das Format unten. Er liest den Mesh-Store direkt,
an der Warteschlange des Backend-Threads vorbei, und nennt unbekannte Keys als fehlend.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    subgraph Heute
        A1[Vec f32] -->|serde_json| B1["[0.125, 3.0, …] als Text"]
        B1 -->|JSON.parse| C1[number Array<br/>64 Bit pro Wert]
        C1 -->|new Float32BufferAttribute| D1[Float32Array<br/>Kopie]
    end
    subgraph Ziel
        A2[Vec f32] -->|Bytes| B2["tauri::ipc::Response<br/>ArrayBuffer"]
        B2 -->|"new Float32Array(buffer, offset)"| D2[Float32Array<br/>ohne Kopie]
    end
```

- Tauri 2 kann rohe Bytes zurückgeben (`tauri::ipc::Response`); im Webview kommen sie als
  `ArrayBuffer` an.
- Format: ein Header (JSON, klein) mit Mesh Key, Gruppen, Offsets und Längen, dazu ein Binärblock
  mit allen Zahlen (siehe [Das Binärformat](#das-binärformat)).
- Die Metadaten (Wände, Decken, Öffnungen für die Werkzeuge) bleiben JSON; nur die großen
  Zahlenarrays gehen binär.
- **Wirkung:** etwa 3–4× weniger Bytes, kein Parsen von Zahlen-Text, keine Kopie in JS.

#### Das Binärformat

Formatversion 1, alles Little Endian, ohne Lücke hintereinander:

| Teil | Größe | Inhalt |
| --- | --- | --- |
| Kennung | 4 Byte | `FWMB` in ASCII |
| Formatversion | u32 | `1` |
| Länge des Headers | u32 | in Byte, ohne das Auffüllen |
| Header | wie angegeben | JSON in UTF-8 |
| Auffüllen | 0–3 Byte | Nullen bis zum nächsten Vielfachen von 4 Byte ab dem Anfang |
| Zahlen | je 4 Byte | je Mesh in der Reihenfolge des Headers: Positionen (f32), Normalen (f32), Indizes (u32), Kanten (f32) |

```json
{
  "meshes": [
    {
      "meshKey": "3f…",
      "groups": [{ "name": "left", "start": 0, "count": 6, "surfaceId": null }],
      "positions": { "offset": 0, "length": 72 },
      "normals": { "offset": 72, "length": 72 },
      "indices": { "offset": 144, "length": 36 },
      "edges": { "offset": 180, "length": 72 }
    }
  ],
  "missing": []
}
```

- `offset` und `length` zählen Zahlen, nicht Bytes; `offset` ab der ersten Zahl nach dem Header.
  Die Abschnitte schließen aneinander an und füllen den Rest der Daten genau.
- `positions` und `normals` haben je Ecke drei Zahlen und sind gleich lang, `indices` je Dreieck
  drei, `edges` je Segment sechs (x, y, z beider Enden). `groups` sind die Flächen mit Namen und
  Oberfläche ([ADR 0007](../../docs/adr/0007-flaechen-tragen-namen.md)), `start` und `count`
  zählen Indizes des Mesh.
- `missing` nennt die angefragten Mesh Keys, die der Mesh-Store nicht hält.
- Jeder Abschnitt beginnt auf einem Vielfachen von 4 Byte, damit `Float32Array` und `Uint32Array`
  ohne Kopie darauf zeigen.
- Beide Leser (`mesh_bytes.rs` im Orchestrator, `app/src/backend/MeshBytes.ts`) lehnen eine fremde
  Kennung, eine andere Version, abgeschnittene Daten und Längen, die nicht zusammenpassen, mit einer
  Meldung ab. Wer das Format ändert, erhöht die Formatversion.

### 4.3 Inkrementelle Szene im Frontend

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    D[SceneDelta] --> R{pro Entity}
    R -- removed --> X[Objekt entfernen<br/>Geometrie disposen]
    R -- added --> N[Geometrie bauen<br/>Kanten bauen]
    R -- changed --> U[nur dieses Objekt ersetzen]
    R -- flags --> F[Material / Sichtbarkeit<br/>umschalten, keine Geometrie]
    X & N & U & F --> RR[requestRender 1×]
```

- `ModelViewport.setScene` ([ModelViewport.ts:489-535](../../app/src/viewport/ModelViewport.ts#L489-L535))
  wird zu `applyDelta`: eine `Map<entityId, { group, geometry, edges, cacheKey }>` hält den
  Bestand.
- `EdgesGeometry` nur für neue/geänderte Entities rechnen. Noch besser: die Kanten im Backend
  aus den OCCT-Kanten liefern; die kennt OCCT ohnehin. Die Geometry Engine liefert sie seit
  [#617](https://github.com/ghostcrawler24/Formwerk/issues/617) am Anzeige-Mesh (`DisplayMesh.edges`).
  **Gebaut** ([#621](https://github.com/ghostcrawler24/Formwerk/issues/621)), mit dem Mesh Key
  statt eines Deltas: `setScene` vergleicht gegen eine Tabelle `meshKey` → Flächen und Kanten,
  baut nur neue Keys und gibt weggefallene frei
  ([Viewport](rendering-export.md#viewport-als-abgeschlossene-komponente)). Vergleich, Merge und
  Vorschau der KI zeichnen aus derselben Tabelle
  ([#622](https://github.com/ghostcrawler24/Formwerk/issues/622)).
- `Viewport.setScene` ([Viewport.ts:429-451](../../app/src/viewport/Viewport.ts#L429-L451)):
  `structuredClone` streichen (die Daten gehören nach dem Empfang ohnehin dem Viewport),
  Schraffuren und Linien-Meshes pro Entity cachen. **Gebaut** ([#625](https://github.com/ghostcrawler24/Formwerk/issues/625)):
  `PlanShapes` (`app/src/viewport/PlanShapes.ts`) behält die Teile eines Bauteils, solange sein
  Plan Key gleich bleibt, und baut nur neue; `structuredClone` ist weg, der Viewport verändert die
  Szene nicht. Das Durchscheinen eines Geschosses behält seine Linien ebenso
  ([Zeiten](#setscene-des-grundrisses-nach-einer-geänderten-wand)).
- Schraffuren nicht bei jeder Zoom-Stufe neu erzeugen; `#drawPlan` hängt heute am Zoom (siehe 7.2):
  Schraffur im Shader zeichnen oder erst nach Zoom-Ende neu erzeugen (debounce).

### 4.4 React-Zustand aufteilen

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    subgraph Heute
        A[App: useState ProjectState] --> B[Workspace<br/>1269 Zeilen, ~40 Hooks]
        B --> C[alle Panels + alle Views<br/>rendern bei jeder Änderung]
    end
    subgraph Ziel
        S[(Szenen-Store<br/>außerhalb von React)] --> V3[3D-View abonniert Deltas]
        S --> V2[Grundriss abonniert<br/>aktives Geschoss]
        P[(Projekt-Meta:<br/>Name, Geschosse, Undo,<br/>Diagnosen)] --> UI[Panels mit React.memo<br/>und Selektoren]
    end
```

- Die Meshes gehören nicht in den React-State. Ein kleiner Store (z. B. `useSyncExternalStore`)
  hält die Szene; die Viewports wenden Deltas direkt an, ohne React-Render.
- Panels bekommen nur ihre Slices und `React.memo`; teure Ableitungen
  (`FindSelectPanel.tsx:242`, `Workspace.tsx:279-289`, `CommentBubbles.tsx:51`) bekommen
  `useMemo` mit stabilen Abhängigkeiten.
- Listen mit vielen Zeilen ([ComponentListPanel.tsx](../../app/src/workspace/ComponentListPanel.tsx),
  Find/Select) virtualisieren: nur sichtbare Zeilen im DOM.

**Gebaut ([#627](https://github.com/ghostcrawler24/Formwerk/issues/627)): der Projekt-Store**
(`app/src/project/`, Schnittstelle in [app/README.md](../../app/README.md#projekt-store)), mit
`useSyncExternalStore`, ohne neue Abhängigkeit. Er hält den ganzen Zustand, nicht nur die Szene:
Ansichten und Panels lesen aus derselben Quelle und zeigen so nie verschiedene Stände. Grundriss
und 3D-View lesen ihre Szene selbst; der Rahmen (`Workspace`) rendert nach einer Änderung an
Bauteilen nicht.

Weil jeder Zustand neu aus JSON kommt, ersetzt der Store gleich gebliebene Teile durch die Objekte
von vorher. Schnittflächen, Umrisse und Linien nimmt er dabei nach dem Plan Key. Gemessen am
30.12.2026 mit einem erzeugten Zustand (5000 Wände, je drei Meshes, drei Schnittflächen, ein Umriss
und zehn Linien; 16,5 MB JSON; Vitest unter Node, Median aus sieben Läufen, neben anderer Last):

| | mit Plan Keys | alles verglichen |
|---|---|---|
| eine Wand geändert | 58 ms | 255 ms |
| nichts geändert | 65 ms | 239 ms |

Zum Vergleich: `JSON.parse` desselben Zustands brauchte 191 bis 212 ms.

**Gebaut ([#628](https://github.com/ghostcrawler24/Formwerk/issues/628)): Panels lesen nur, was sie
zeigen, und fragen nur, was anders sein kann.** Der `BackendGuard` leitet aus den Change Entries ab,
welche Antworten des Kerns eine Änderung betrifft; ohne diese Angabe (Branch-Wechsel, Pull, Merge,
„Aktualisieren“) gelten alle. Fragen mehrere Panels dasselbe, geht ein Aufruf hinaus. Regeln in
[app/README.md](../../app/README.md#projekt-store).

Gezählt am 30.12.2026 im Test (`app/tests/panel-renders.test.tsx`, Mock, alle Panels eingehängt)
nach dem Verschieben **einer Wand**, die einen Kommentar trägt:

| Frage an den Kern | vorher | nachher | gefragt von |
|---|---|---|---|
| `componentList` | 1 | 1 | Bauteile, KI-Chat, Kommentare, Notizblock, 3D-View (geteilt) |
| `parameterList` | 3 | 0 | KI-Chat, Kommentare, Notizblock |
| `cadAttributes` | 3 | 0 | Suchen & Auswählen, Ebenen, Oberflächen-Katalog |
| `commentThreads` | 2 | 0 | Kommentare, Kommentar-Blasen |
| `notes` | 1 | 0 | Notizblock |
| `aiOpenSet` | 1 | 0 | KI-Chat (1, solange Vorschläge offen sind) |
| `remoteOnGithub` | 2 | 0 | Workspace, Kommentare |
| `branches` | 5 | 0 | Workspace, Panel *Git* mit Verlauf (#629) |
| `remote`, `history` | 2 | 0 | Panel *Git* (#629) |
| `workingChanges` | 1 | 0 | Panel *Git*; kommt jetzt mit dem Zustand (#629) |
| **Summe** | **21** | **1** | |
| zusätzlich bei ausgewählter Wand | 3 | 1 | Infobox: `objectParameters` |
| zusätzlich mit Remote auf GitHub: `knownGithubIssues` | 1 | 0 | Issues |

| Panel | gerendert vorher | nachher |
|---|---|---|
| Topbar (Rückgängig) | 1 | 1 |
| Git (zeigt die Wand in den Working Changes) | nicht gezählt | 1 |
| Kommentar-Blasen (die Blase wandert mit) | 4 | 1 |
| Bauteile | 3 | 0 |
| Suchen & Auswählen, Ebenen, Oberflächen-Katalog, Kommentare, Notizblock, KI-Chat, Statusleiste | je 2 | 0 |
| Prüfung | 1 | 0 |

Eine **gelöschte** Wand rendert jedes Panel, das Bauteile nennt, einmal; die Bauteil-Liste ein
zweites Mal, weil die Virtualisierung danach andere Zeilen zeigt. Neue `parameterList`-Aufrufe
bringt nur eine Änderung an Attributen oder Geschossen, deren Namen in den Listen stehen.

**Umgesetzt (#626)** mit `@tanstack/react-virtual` 3.15.5 und dessen `@tanstack/virtual-core` 3.22.3
(beide MIT, ohne weitere Abhängigkeiten):

- **Bauteil-Liste:** Im DOM stehen die sichtbaren Zeilen, dazu die Zeile mit dem Fokus und ihre
  Nachbarn (für Tab und Umschalt+Tab) sowie zu jeder Zeile die Überschrift ihrer Gruppe und zu
  jeder alle ihre Hosts. Jede Zeile nennt Position und Zeilenzahl ihrer Liste
  (`aria-posinset`, `aria-setsize`). Aufgeklappte Mengen merkt die Liste, nicht die Zeile. Eine
  Auswahl, die nicht aus der Liste kommt, rollt die Gruppe „Auswahl“ ins Bild.
- **Suchen & Auswählen:** Die einzige Liste mit einer Zeile je Bauteil ist der Wert von „Wand“. Sie
  ist statt eines `<select>` ein [`LongSelect`](../../app/src/preview/LongSelect.tsx) mit denselben
  Tasten.

---

## 5. Stufe 3: Gestaffeltes Laden, Parallelität, Disk-Cache

Damit wird das **erste** Öffnen großer Projekte schnell, und man sieht sofort etwas.

### 5.1 Gestaffeltes Laden: zuerst sehen, dann präzisieren

```mermaid
%%{init: {'theme': 'dark'}}%%
sequenceDiagram
    autonumber
    participant UI as Webview
    participant O as Orchestrator (Worker)
    participant C as Disk-Cache
    participant G as OCCT-Pool

    UI->>O: open_project
    O->>O: laden + ableiten (schnell nach Stufe 1)
    O-->>UI: Meta + Grundriss-Linien aus Parametern<br/>+ einfache Quader (ohne Booleans)
    Note over UI: Nach unter 1 s Modell sichtbar,<br/>Navigation möglich
    O->>C: Meshes mit bekanntem Cache-Key?
    C-->>O: Treffer
    O-->>UI: Delta: exakte Meshes aus Cache
    O->>O: Rest nach Priorität sortieren:<br/>1. aktives Geschoss<br/>2. im Kamera-Frustum<br/>3. Rest
    par parallel
        O->>G: Batch 1
        O->>G: Batch 2
        O->>G: Batch n
    end
    G-->>O: Meshes
    O->>C: speichern
    O-->>UI: Delta pro Batch (z. B. alle 100 ms)
    Note over UI: Quader werden laufend<br/>durch exakte Körper ersetzt
```

- **Stufe A, Platzhalter:** Für jede Wand ein Prisma aus Achse, Dicke und Höhe, für jede Decke
  eine Extrusion des Umrisses. Ohne OCCT, ohne Booleans, in Rust in Millisekunden.
  Im UI leicht transparent oder grau, damit man sieht, dass noch gerechnet wird.
- **Stufe B, exakt:** Die OCCT-Meshes mit Ecken, T-Stößen, Decken-Schnitten und Öffnungen.
- **Priorität:** aktives Geschoss im Grundriss zuerst; im 3D die Entities, deren Bounding Box
  im Kamera-Frustum liegt, nach Abstand zur Kamera sortiert.
- Der Grundriss braucht keine OCCT-Meshes: `plan_pieces` arbeitet auf `WallBody` in reinem
  Rust. Er kann vor allen 3D-Meshes fertig sein.
- Arbeit abbrechen, wenn das Projekt geschlossen oder geändert wird (Generation-Zähler).

### 5.2 OCCT parallel

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    subgraph Heute
        Q1[Wand 1] --> Q2[Wand 2] --> Q3[...] --> Q4[Wand N]
    end
    subgraph Ziel["Ziel: rayon / Worker-Pool"]
        S[Solid-Beschreibungen<br/>reine Daten, Send] --> P1[Thread 1]
        S --> P2[Thread 2]
        S --> P3[Thread 3]
        S --> P4[Thread n]
        P1 & P2 & P3 & P4 --> R[DisplayMeshes]
    end
```

Voraussetzungen:

- `Rc` in `WallSource` / `SlabSource` / `OpeningSource` durch `Arc` ersetzen: **erledigt (#496)**,
  die Quellen teilen das `DerivedModel` als `Arc`
  ([scene/wall.rs](../../crates/application-orchestrator/src/scene/wall.rs)).
- `GeometryEngine: Send + Sync` ([geometry/src/lib.rs:216-220](../../crates/geometry/src/lib.rs#L216-L220)).
  `OpenCascadeEngine` ist eine zustandslose Unit-Struct; jeder Körper baut seine eigene Shape.
- **Zu prüfen:** Thread-Sicherheit von opencascade-rs / OCCT (`BRepMesh` und Booleans auf
  getrennten Shapes gelten als parallel nutzbar, globale Handles aber nicht immer). Erst mit
  einem Stresstest absichern; notfalls ein Pool von Prozessen statt Threads.
- Erst die Liste der zu bauenden Körper sammeln (alle Cache-Misses), dann parallel bauen,
  dann seriell in den Cache schreiben.
- **Wirkung:** etwa Faktor Anzahl Kerne (4–16) auf den OCCT-Anteil beim ersten Öffnen.

### 5.3 Mesh-Cache auf der Platte

ADR 0004 sieht `.cache/` „wenn große Projekte es verlangen“ vor
([0004-typisierte-wandparameter-vom-kernel.md](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md)).
Das ist jetzt der Fall.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    K[Cache-Key der Komponente] --> H[Hash, z. B. blake3]
    H --> L{".cache/meshes/ab/abcdef.bin<br/>vorhanden?"}
    L -- ja --> R[lesen: Bytes direkt<br/>als DisplayMesh]
    L -- nein --> O[OCCT bauen]
    O --> W[schreiben]
    R & W --> M[MeshCache im Speicher]
```

- Der Cache-Key enthält heute schon alles, was die Geometrie bestimmt (Wand, Partner, Decken,
  Öffnungen). Er ist ein langer Text; als Dateiname dient sein Hash. Eine Versionsnummer der
  Geometrie gehört mit in den Hash, damit ein Update alte Einträge ungültig macht.
- Format: dasselbe [Binärformat](#das-binärformat) wie für IPC (4.2), dann kann der Cache-Inhalt fast direkt
  weitergereicht werden.
- `.cache/` ist schon in Git ignoriert (dort liegt `.cache/commits`); Aufräumen nach Alter bzw.
  Größe.
- **Wirkung:** Das zweite Öffnen desselben Projekts braucht für die Meshes fast keine
  OCCT-Zeit mehr. Gilt auch beim Branch-Wechsel, weil gleiche Wände gleiche Keys haben.

### 5.4 Zahl der Booleans senken

- Decken werden von jeder Wand geschnitten, die sie treffen; dafür wird `WallBody::joined`
  plus alle Schichtkörper pro getroffene Wand neu gebaut
  ([slab_joint.rs:29-35](../../crates/geometry/src/slab_joint.rs#L29-L35)). Diese Körper sind
  dieselben wie beim Bau der Wand selbst → einmal bauen, für beide nutzen.
- Mehrere `Difference`-Operanden zu **einem** Boolean mit einer Werkzeugliste zusammenfassen
  (OCCT `BRepAlgoAPI_Cut` mit mehreren Tools ist deutlich schneller als eine Kette einzelner
  Cuts), sofern opencascade-rs das erlaubt.
- Booleans auslassen, wenn sich die Bounding Boxes nicht berühren (für Decke/Wand gibt es
  den Box-Test schon, für Ecken und Öffnungen prüfen).
- `plan_pieces` und `bodies` nutzen denselben `WallBody::joined`; einmal pro Wand bauen und
  merken ([scene/wall.rs:62-64](../../crates/application-orchestrator/src/scene/wall.rs#L62-L64),
  [scene/wall.rs:104-128](../../crates/application-orchestrator/src/scene/wall.rs#L104-L128)).
- `plan_pieces` wie die Meshes unter dem Cache-Key cachen, statt bei jeder Änderung für alle
  Wände neu zu rechnen. **Gebaut ([#624](https://github.com/ghostcrawler24/Formwerk/issues/624))**, siehe
  [7.7](#77-backend-grundriss-nur-für-das-was-man-sieht).

---

## 6. Stufe 4: Rendering und Bedienung skalieren

Erst sinnvoll, wenn Stufe 1–2 stehen. Vorher ist der Engpass nicht das Rendern.

### 6.1 Weniger Draw Calls

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    subgraph Heute
        A[500 Elemente × Schichten] --> B[1 Mesh + 1 LineSegments<br/>pro Schicht]
        B --> C[≈ 1000–2000 Draw Calls 3D<br/>≈ 1500–2500 im Grundriss]
    end
    subgraph Ziel
        D[Statische Elemente] --> E[pro Surface/Material<br/>zu einem Batch zusammengeführt]
        F[ausgewählt / bearbeitet] --> G[eigene Meshes]
        E & G --> H[≈ 10–50 Draw Calls]
    end
```

- **3D:** `BatchedMesh` (three.js ≥ r159) pro Surface. Einzelne Entities bleiben
  ein-/ausblendbar und austauschbar, ohne den ganzen Batch neu zu bauen. Auswahl und Hover
  über eine Farb-Instanz-ID oder ein Overlay-Mesh.
- **Kanten:** alle Kanten in **einen** `LineSegments`-Buffer (bzw. `LineSegments2` für dicke
  Linien), Bereiche pro Entity.
- **Grundriss:** Linien heute als ein Mesh plus ein Material **pro Linie**
  ([Viewport.ts:1310-1493](../../app/src/viewport/Viewport.ts#L1310-L1493)). Ziel: ein Buffer pro
  Stift (Farbe + Strichstärke), Linienbreite im Shader statt `strokeOf` in JS, dann bleibt die
  Linienbreite beim Zoomen ohne Neuaufbau richtig.
- Materialien nach Schlüssel (Farbe, Strichstärke, Surface) teilen statt pro Linie neu
  anzulegen.

### 6.2 Sichtweite, Culling, LOD

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    E[Entity] --> F{Bounding Box<br/>im Frustum?}
    F -- nein --> X[nicht zeichnen]
    F -- ja --> D{Abstand zur Kamera}
    D -- nah --> L0[volles Mesh + Kanten]
    D -- mittel --> L1[Mesh ohne Kanten]
    D -- weit --> L2[Platzhalter-Quader<br/>aus Stufe 5.1]
```

- three.js macht Frustum Culling pro Objekt schon. Nach dem Batching (6.1) gilt das pro
  Batch; deshalb Batches räumlich bilden (z. B. pro Geschoss × Kachel), nicht nur pro Material.
- **LOD** lohnt bei Architektur-Modellen weniger als bei Spielen, weil Wände wenige Dreiecke
  haben. Der größte Gewinn ist: **Kanten** in der Ferne weglassen und bei Gesamtansicht
  nicht sichtbare Geschosse ausblenden.
- Bei Kamerabewegung Kanten und Schatten kurz abschalten und nach dem Stillstand wieder
  zeigen („progressive Qualität“).

### 6.3 Räumlicher Index für Fang, Hover und Auswahl

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    M[Mausposition] --> G[Grid-Zelle<br/>+ Nachbarn]
    G --> C[Kandidaten:<br/>wenige Elemente]
    C --> S[exakter Test:<br/>Fang, Hit, Schnittpunkt]
```

- Ein Grid (Zellgröße ≈ typische Wandlänge) oder Quadtree über Wandachsen, Deckenkanten und
  vorberechnete Schnittpunkte; einmal pro Szenen-Delta aktualisieren.
- Verwenden in `DrawingAid.ts` (alle Fang-Arten), `HitTest.ts` (`bodiesAt`),
  `Viewport.#hitAt` (statt `#shownWalls()`/`#shownSlabs()` pro Hover neu zu bauen,
  [Viewport.ts:1135-1175](../../app/src/viewport/Viewport.ts#L1135-L1175)).
- Rechteckauswahl: `ids.includes` in der Schleife durch ein `Set` ersetzen.
- **3D-Picking:** `three-mesh-bvh` für die Meshes
  ([ModelViewport.ts:944-957](../../app/src/viewport/ModelViewport.ts#L944-L957)); alternativ
  GPU-Picking über ein ID-Render-Target, was mit `BatchedMesh` gut zusammenpasst.

### 6.4 Kleinere Punkte

- `surfaces_of` ([mesh_cache.rs](../../crates/application-orchestrator/src/scene/mesh_cache.rs)):
  `Vec::contains` → `HashMap`. **Gebaut (#497).**
- `PlanAttributes::plan` ([plan.rs](../../crates/application-orchestrator/src/scene/plan.rs)):
  `used_pens.contains` und die schon genannten Schraffuren und Linientypen → `HashSet`,
  Reihenfolge der ersten Verwendung wie vorher. **Gebaut (#497).**
- `opening_sources`: `walls.iter().find` pro Öffnung → `HashMap` aus dem `DerivedModel`.
  **Gebaut (#496).**
- `HitTest.ts`: `shapeOf(body)` baut Strings mit `positions.join(",")`; durch Entity-ID +
  Cache-Key ersetzen.
- `setComparison` im 3D nutzt `structuredClone`; prüfen, ob eine Referenz reicht. **Gebaut
  (#622):** kopiert werden nur noch Farben und Marken, nicht die Meshes der Basis.

---

## 7. 2D-Ansichten: Darstellung und Berechnung

Heute gibt es als 2D-Ansicht nur den Grundriss. Schnitt und Ansicht kommen mit **M25** (als
weitere Views), Layouts mit **M14**. Der Grundriss hat eigene Kosten, die mit dem 3D nichts zu
tun haben, und er wird **viel öfter** neu gebaut als das 3D: nicht nur bei jeder Änderung,
sondern auch bei jeder Zoom-Stufe.

Die Darstellung ist fachlich anspruchsvoll: Stifte mit Papierbreite, Linientypen mit
Strichmustern, Schraffuren mit Familien, Ausrichtung und Massstab, Umbau-Farben,
Vergleichsmodus. Heute wird all das in JavaScript in einzelne Dreiecke „eingebacken“. Genau
das macht jeden Wechsel teuer.

### 7.1 Heutiger Ablauf des Grundrisses

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    subgraph Backend["Backend, pro Geschoss, bei jedem Neuaufbau"]
        A[für jede Komponente<br/>plan_pieces] --> B["WallBody::joined<br/>(2. Mal nach bodies)"]
        B --> C[plan_cut: Schnittflächen<br/>bei Schnitthöhe]
        B --> D["SceneLine::of_wall:<br/>Linien nach Art"]
        C & D --> E[StoreyPlan: cutPolygons,<br/>outlines, lines, Stifte,<br/>Schraffuren, Linientypen]
    end
    E -->|JSON, alle Geschosse| F[Viewport.setScene<br/>structuredClone]
    F --> G[drawPlan]
    subgraph Frontend["Frontend drawPlan, alles neu"]
        G --> H[pro Schnittfläche:<br/>ShapeGeometry earcut<br/>+ Material]
        G --> I[pro Schraffur-Familie:<br/>hatchSegments<br/>+ strokeOf + Material]
        G --> J[pro Umriss: Pick-Fläche earcut<br/>+ unsichtbare Hairline]
        G --> K[pro Linie: dashSegments<br/>+ strokeOf + Mesh<br/>+ eigenes Material]
    end
    H & I & J & K --> L[Tausende Meshes,<br/>alle transparent,<br/>je eigener Draw Call]

    style L fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
    style B fill:#5c4214,stroke:#e0a040,color:#fff4e0
    style F fill:#5c4214,stroke:#e0a040,color:#fff4e0
```

Was den Grundriss bis M26 **komplett** neu baute (Spalte *Neu gebaut*) und was seit
[#625](https://github.com/ghostcrawler24/Formwerk/issues/625) im Frontend noch gebaut wird:

| Auslöser | Stelle | Neu gebaut (bis M26) | Seit #625 im Frontend |
|---|---|---|---|
| jede Änderung, Undo, Branch-Wechsel | `setScene` in [Viewport.ts](../../app/src/viewport/Viewport.ts) | Backend + Frontend, alle Geschosse | nur Bauteile mit neuem Plan Key |
| Zoomen (Mausrad, Trackpad, gekoppelte Ansicht) | `#zoomed` in [Viewport.ts](../../app/src/viewport/Viewport.ts) | alles im Frontend, seit M26 einmal 150 ms nach dem letzten Ereignis | nur Linien, deren Breite sich ändert (dünner als 1 px, oder *Dünne Linien*) |
| Vergleichsmodus | `setComparison` | alles im Frontend | nichts, nur andere Materialien |
| Strichstärke „dünn“ / „Stift“ | `setLineWeight` | alles im Frontend | die Linien, deren Breite sich ändert |
| Papiermassstab | `setPaperScale` | alles im Frontend | Schraffuren und Striche mit Längen auf Papier, Linien mit neuer Breite; keine Flächen |
| Stiftset, Umbau-Filter | Backend-Command → neuer Zustand | Backend + Frontend | Bauteile mit neuem Plan Key |

Pan (Verschieben) baut nichts neu, nur das Raster. Das ist gut.

### 7.2 Hauptproblem: Zoomen baut alles neu

Schraffurabstände, Strichlängen und Stiftbreiten hängen vom **Papiermassstab** ab, nicht vom
Zoom (`hatchLength`, `dashLength`, `penWidth` in
[PlanGeometry.ts](../../app/src/viewport/PlanGeometry.ts)). Vom Zoom hängt nur die
Mindestbreite von 1 px ab, bzw. alle Linien im Modus „dünn“ (Kommentar in
[Viewport.ts:1303-1309](../../app/src/viewport/Viewport.ts#L1303-L1309)).

Trotzdem wurden bis M26 bei jeder Zoom-Stufe alle Schraffuren neu geschnitten, alle Strichlinien neu
zerlegt, alle Flächen neu trianguliert und alle Materialien neu angelegt. `#zoomAt` rief
`#updateCamera` direkt pro Mausrad-Event auf, ohne Bündelung pro Frame. Ein Trackpad liefert
60–120 Events pro Sekunde.

```mermaid
%%{init: {'theme': 'dark'}}%%
sequenceDiagram
    participant U as Mausrad / Trackpad
    participant V as Viewport
    participant G as GPU

    rect rgb(92, 31, 31)
    Note over U,G: Heute
    loop jedes Event (60–120 pro s)
        U->>V: wheel
        V->>V: updateCamera
        V->>V: drawPlan: alles verwerfen,<br/>Schraffuren, Striche, earcut,<br/>Materialien neu
        V->>G: neue Buffer hochladen
    end
    end

    rect rgb(31, 77, 44)
    Note over U,G: Ziel
    loop jedes Event
        U->>V: wheel
        V->>V: Kamera + Uniform pixelsPerMetre
    end
    V->>G: 1 Render pro Frame,<br/>keine neue Geometrie
    end
```

**Lösung:**

- **Linienbreite im Shader:** Die Geometrie jeder Linie einmal in Metern bauen. Jeder Vertex
  trägt Start, Ende, Seite (±1) und Stiftbreite in mm. Der Vertex-Shader rechnet die Breite:
  `max(stiftbreite_mm × papiermassstab / 1000, 1 px / pixelsPerMetre)`. Zoomen setzt dann nur
  noch ein Uniform. Vorbild: `LineSegments2` / `LineMaterial` aus three.js (mit
  `worldUnits`), oder ein eigenes `ShaderMaterial`.
- **Übergang bis dahin (gebaut mit M26, #505):** Maßstab und Mitte ändern sich mit dem
  Ereignis, die Kamera (samt Raster, Zeiger und Vorschau) folgt höchstens einmal pro Frame
  über `requestAnimationFrame`, und den Grundriss baut `#drawPlan` einmal 150 ms nach dem
  letzten Zoom-Ereignis neu. Die Linien sind bis dahin kurz zu dick oder zu dünn, dafür
  flüssig. Ein neuer Zustand, ein Stiftset oder ein Wechsel der Darstellung baut sofort und
  hebt den wartenden Neubau auf.

### 7.3 Draw Calls, Materialien, Transparenz

Heute bekommt jede Linie ein eigenes Mesh, seit #625 mit einem `MeshBasicMaterial` je Farbe und
Deckkraft statt je Linie (`PlanShapes.ts`), alle mit `transparent: true`. Alle Striche einer Linie
und alle Linien einer Schraffur sind je ein Mesh. three.js sortiert transparente Objekte in **jedem** Frame; bei Tausenden
Teilen kostet schon das Sortieren Zeit, dazu kommen Tausende Draw Calls.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    subgraph Heute
        A1[Linie 1: Mesh + Material] --> DC1[Draw Call]
        A2[Linie 2: Mesh + Material] --> DC2[Draw Call]
        A3[...] --> DC3[...]
        A4[Linie 20 000: Mesh + Material] --> DC4[Draw Call]
    end
    subgraph Ziel["Ziel: Batches nach Rolle"]
        B1[Füllflächen<br/>Farbe pro Vertex] --> E1[1 Draw Call]
        B2[Schraffuren<br/>Muster pro Vertex] --> E2[1 Draw Call]
        B3[Linien<br/>Stift, Farbe, Linientyp<br/>pro Vertex] --> E3[1 Draw Call]
        B4[Auswahl-Overlay] --> E4[1 Draw Call]
    end
```

- **Ein Buffer pro Rolle** (Füllung, Schraffur, Pick, Linie), nach Bedarf zusätzlich pro
  Geschoss oder Kachel für Culling. Farbe, Stiftbreite und Linientyp-Index als
  Vertex-Attribute.
- **Die Reihenfolge bleibt**: die heutigen `renderOrder`-Stufen (Füllung 0, Schraffur 0.25,
  Pick 0.5, Linie 0.75) werden zur Reihenfolge der Batches.
- **Transparent nur, was wirklich durchscheint** (Schraffur-Deckkraft < 100 %); alles andere
  opak, ohne Sortierung.
- **Pro Entity ein Bereich im Buffer:** Ändert sich eine Wand, wird nur ihr Bereich
  überschrieben (`BufferAttribute.updateRanges`). Wächst sie, kommt sie ans Ende, der alte
  Bereich wird frei (gelegentlich verdichten).
- **Auswahl und Hover** als eigener Overlay-Batch mit den Bereichen der ausgewählten
  Entities, statt Materialien pro Objekt zu tauschen (`#applyHighlight`,
  [Viewport.ts:1265](../../app/src/viewport/Viewport.ts#L1265)).

### 7.4 Schraffuren

Heute: `hatchSegments` ([PlanGeometry.ts:133](../../app/src/viewport/PlanGeometry.ts#L133))
schneidet pro Schnittfläche und Familie jede Schraffurlinie mit allen Kanten des Polygons
(O(Linien × Kanten)); danach macht `strokeOf` aus jedem Stück ein Rechteck aus 4 Vertices.
Bei dichten Mustern (Mauerwerk 45°) und 5000 Wänden sind das Hunderttausende Stücke, und das
bei jeder Zoom-Stufe.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    P[Schnittfläche + Muster] --> Q{Ansatz}
    Q -->|a: Cache| A[Segmente pro Entity<br/>+ Muster + Massstab<br/>einmal berechnen]
    Q -->|b: Shader| B[nur die Fläche als Mesh<br/>Linien im Fragment-Shader<br/>aus Abstand zur Linienschar]
    Q -->|c: LOD| C[Abstand unter 2 px:<br/>als Fläche mit<br/>gemischter Deckkraft]
    A --> R[neu nur bei Änderung<br/>von Fläche, Muster, Massstab]
    B --> S[beliebig zoombar,<br/>keine Geometrie pro Linie]
    C --> T[keine Moiré-Muster,<br/>keine unnötigen Linien]

    style B fill:#1f4d2c,stroke:#5cb874,color:#e6f4ea
```

- **(a) Cache:** Die Segmente hängen nicht vom Zoom ab. Pro Entity, Muster und Massstab
  cachen; neu nur, wenn sich eines davon ändert. **Gebaut** ([#625](https://github.com/ghostcrawler24/Formwerk/issues/625)).
- **(b) Schraffur im Shader:** Die Schnittfläche wird nur als Fläche gezeichnet. Der
  Fragment-Shader zeichnet die Linien aus `fract(dot(p, quer) / abstand)` mit Kantenglättung
  über `fwidth`. Winkel, Abstand, Versatz und Ausrichtung (lokal am Element) kommen als
  Attribute oder Uniforms; mehrere Familien als kleines Array bzw. Muster-Textur. Kein
  Zerschneiden, keine Geometrie pro Linie, die Linienbreite stimmt bei jedem Zoom.
- **(c) LOD:** Liegen die Linien enger als etwa 2 px, die Fläche mit gemischter Deckkraft
  füllen, wie das Raster es mit `GRID_MIN_PIXELS` schon macht.
- **Achtung Export:** PDF/DXF (M15) brauchen echte Segmente. Die rechnet dann das Backend,
  unabhängig vom Bildschirm.
- **Empfehlung:** kurzfristig (a) + (c), mittelfristig (b).

### 7.5 Linientypen (Strichlinien)

Heute zerlegt `dashSegments` jede gestrichelte Linie in JavaScript in einzelne Striche, jeder
Strich ein eigenes Rechteck. Ziel wie bei den Schraffuren: pro Vertex die **Lauflänge entlang
der Linie** speichern, der Fragment-Shader verwirft die Lücken nach dem Muster (Uniform-Array
oder Textur pro Linientyp). Dasselbe Prinzip nutzt die Vorschau schon mit `LineDashedMaterial`
(`#dashedPreviewMaterial`). Ein Wechsel des Linientyps ist dann nur ein Attribut-Update.

### 7.6 Füllflächen und Pick-Flächen

- Jede Schnittfläche und jeder Umriss wird bei jedem Neuaufbau (auch beim Zoomen) mit
  `ShapeGeometry` (earcut) neu trianguliert. Die Dreiecke hängen nur vom Polygon ab: einmal
  pro Entity rechnen, am besten gleich im Backend, und mit dem Cache-Key cachen. **Gebaut davon**
  ([#625](https://github.com/ghostcrawler24/Formwerk/issues/625)): einmal je Bauteil im Frontend, gemerkt unter dem Plan Key.
- Pro Umriss wird eine unsichtbare Hairline (`LineSegments`) nur für die Vorschau gebaut.
  Sie erst bauen, wenn eine Vorschau sie braucht.

### 7.7 Backend: Grundriss nur für das, was man sieht

**Gebaut davon ([#624](https://github.com/ghostcrawler24/Formwerk/issues/624)): gemerkte Teile und Plan Key.** Der
Orchestrator merkt sich die Teile jedes Bauteils unter Cache-Key und Schnitthöhe und rechnet sie
nur neu, wenn sich davon oder von den CAD-Attributen, nach denen das Bauteil fragt, etwas ändert;
ein anderes Stiftset rechnet nichts neu. Jede Szene nennt je Bauteil einen `planKey`, der genau
dann ein anderer ist, wenn der Grundriss des Bauteils anders aussieht
([ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md#plan-key-und-gemerkter-grundriss)).
Der Absatz unten beschreibt den Stand davor.

Heute berechnet `MeshCache::scenes` bei jedem Neuaufbau den Grundriss **aller** Geschosse
([mesh_cache.rs:111-150](../../crates/application-orchestrator/src/scene/mesh_cache.rs#L111-L150)),
obwohl man eins sieht (plus das Geschoss darunter als Unterlage). `plan_pieces` baut dabei
`WallBody::joined` ein zweites Mal und wird nicht gecacht. Jede `StoreyScene` trägt außerdem
die 3D-Meshes ihres Geschosses mit; der Grundriss-Viewport nutzt sie nur, wenn die Szene keine
Grundriss-Daten hat ([Viewport.ts:429-443](../../app/src/viewport/Viewport.ts#L429-L443)).

Ziel: **Geometrie und Darstellung trennen.**

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart LR
    subgraph Geo["Geometrie-Schicht (Backend, gecacht)"]
        G1["Schnittflächen pro Entity<br/>+ Baustoff/Schicht"]
        G2["Linien pro Entity<br/>+ Art (Kontur, Ansicht, Schichtlinie)"]
        G3["Dreiecke der Flächen"]
        K[(Cache-Key<br/>+ Schnitthöhe)] --- G1 & G2 & G3
    end
    subgraph Dar["Darstellungs-Schicht (Tabellen, klein)"]
        D1[Stiftset: Farbe, Breite]
        D2[Linientypen]
        D3[Schraffur-Muster]
        D4[Umbau-/Vergleichsfarben]
        D5[Massstab, Strichstärke]
    end
    Geo -->|nur bei Geometrie-Änderung| GPU[GPU-Buffer]
    Dar -->|Uniforms / Attribut-Update| GPU

    style Geo fill:#1e3a5f,stroke:#5b8def,color:#e8f0fe
    style Dar fill:#3d2457,stroke:#a77be0,color:#f3e8fd
```

- **Plan-Stücke pro Entity cachen**, mit Cache-Key und Schnitthöhe als Schlüssel; sie sind
  eine reine Funktion davon. Stift, Linientyp und Schraffur nicht in die Stücke einbacken,
  sondern als Referenz (Baustoff, Linienart) mitgeben.
- **Ein Wechsel von Stiftset, Umbau-Farben, Vergleichsmodus, Strichstärke oder Massstab
  berechnet dann keine Geometrie neu**, weder im Backend noch im Frontend. Es fließen nur die
  Tabellen.
- **Geschosse nach Bedarf:** nur das aktive Geschoss und die Unterlage berechnen und senden;
  die anderen im Hintergrund vorberechnen und beim Wechsel aus dem Cache liefern.
- **Keine 3D-Meshes in der `StoreyScene`** für den Grundriss (siehe auch 4.1: Meshes nur einmal).
- **Kleinigkeiten** in [plan.rs](../../crates/application-orchestrator/src/scene/plan.rs):
  `used_pens` ist seit #497 ein `HashSet` (6.4); `hatch_pattern`, `line_type` und `cut_fill`
  suchen linear → `HashMap`.

### 7.8 Künftige 2D-Ansichten: Schnitt, Ansicht, Layout (M25, M14)

Schnitte und Ansichten sind deutlich teurer als der Grundriss: Sie brauchen den Schnitt der
3D-Körper mit einer beliebigen Ebene und für die Ansichtskanten eine **Verdeckungsrechnung**
(Hidden Line Removal, HLR). OCCT-HLR (`HLRBRep`) braucht bei großen Modellen Sekunden. Das
sollte man **vor** M25 als Architektur festlegen, damit es nicht nachträglich umgebaut werden
muss.

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    V[View: Schnitt / Ansicht<br/>Ebene, Richtung, Tiefe] --> I[Räumlicher Index im Kernel:<br/>nur Entities im Sichtbereich]
    I --> S1[Stufe 1, sofort:<br/>Schnittflächen pro Entity<br/>+ Kanten ohne Verdeckung<br/>oder per GPU-Tiefenpuffer]
    S1 --> UI[Anzeige]
    I --> S2[Stufe 2, Hintergrund:<br/>exaktes HLR,<br/>nach Sichtbarkeit sortiert]
    S2 --> C[(View-Cache<br/>pro View-ID + Cache-Keys)]
    C -->|Delta| UI
    UI --> R[derselbe 2D-Renderer<br/>wie der Grundriss:<br/>Stifte, Schraffuren,<br/>Linientypen im Shader]
    R --> L[Layout M14:<br/>dieselben Buffer<br/>mit Transform + Clip<br/>wiederverwenden]

    style S1 fill:#1f4d2c,stroke:#5cb874,color:#e6f4ea
    style S2 fill:#5c4214,stroke:#e0a040,color:#fff4e0
```

- **Jede View hat einen eigenen Cache**, mit den Cache-Keys der Entities und den
  View-Parametern als Schlüssel. Eine geänderte Wand rechnet nur ihren Teil der Ansicht neu,
  soweit die Verdeckung das zulässt. Verdeckung ist nicht lokal: eine Wand kann Kanten
  dahinter verdecken; dann nur die Entities neu, deren Bounding Box in Blickrichtung
  überlappt.
- **Nur Sichtbares:** Bounding Box gegen Schnittebene und Tiefe der View, über einen
  räumlichen Index (BVH oder Grid in Rust).
- **Zweistufig wie 5.1:** sofort eine Vorschau (Schnittflächen und Kanten ohne exakte
  Verdeckung), exaktes HLR im Hintergrund, als Delta nachgereicht.
- **Ein 2D-Renderer für alles:** Grundriss, Schnitt, Ansicht und Layout nutzen dieselbe
  Darstellungs-Schicht (7.7) und dieselben Shader (7.2–7.5).
- **Layouts zeigen Views nur an**, sie berechnen nichts neu: dieselben GPU-Buffer mit
  Transformation und Ausschnitt (Clip), mehrere Ansichten auf einem Blatt ohne Kopien.
- **Disk-Cache** wie 5.3, auch für HLR-Ergebnisse.

### 7.9 Zusammenfassung 2D

| Maßnahme | Aufwand | Wirkung |
|---|---|---|
| 7.2 Zoom bündeln + verzögert neu bauen (Übergang) | klein | Zoomen sofort flüssig |
| 7.6 Triangulierung pro Entity cachen | klein | weniger Arbeit bei jedem Neuaufbau |
| 7.4 a+c Schraffur-Segmente cachen, LOD bei dichten Mustern | klein–mittel | Neuaufbau deutlich billiger |
| 7.7 Geschosse nach Bedarf, keine 3D-Meshes im Grundriss | mittel | Backend und Payload ÷ Anzahl Geschosse |
| 7.7 Geometrie und Darstellung trennen, Plan-Stücke cachen | mittel–groß | Stiftset, Umbau, Vergleich ohne Neuberechnung |
| 7.3 Batches nach Rolle, Bereiche pro Entity | mittel–groß | Draw Calls von Tausenden auf ≈ 10 |
| 7.2/7.4b/7.5 Breite, Schraffur, Striche im Shader | groß | Zoom kostet nichts mehr |
| 7.8 Architektur für Schnitt/Ansicht/Layout festlegen | Konzept | vermeidet Umbau in M25/M14 |

---

## 8. Was schon gut ist

- **Rendern nur bei Bedarf:** `#requestRender` fasst Änderungen in ein
  `requestAnimationFrame` zusammen, es gibt keine Dauerschleife.
- **Mesh-Cache im Speicher mit korrektem Cache-Key:** unveränderte Bauteile gehen nicht noch
  einmal an OCCT; abgelehnte Körper werden ebenfalls gemerkt.
- **Saubere Freigabe** von Geometrien und Materialien: kein GPU-Leck.
- **Schatten** sind schaltbar und nur im gerenderten Modus aktiv.
- **Geometrie-Crate ohne OCCT-Abhängigkeit:** Parallelität und Disk-Cache lassen sich lokal
  an der `GeometryEngine`-Schnittstelle einbauen.
- **Laden der Dateien** ist ein einfacher linearer Durchlauf; Git-Arbeit beim Öffnen ist klein.

---

## 9. Fahrplan

```mermaid
%%{init: {'theme': 'dark'}}%%
flowchart TD
    M[1. Messen<br/>Profiling + Fixtures 1k/2.5k/5k] --> S1

    subgraph S1[Stufe 1: Schnelle Gewinne]
        A1[3.1 optimierter Build]
        A2[3.2 async Commands +<br/>Ladeanzeige]
        A3[3.3 HashMap-Index]
        A4[3.4 einmal ableiten]
        A5[3.5 doppeltes Laden<br/>streichen]
        A6[3.6 Fang mit Radiusfilter]
        A7[7.2 Zoom bündeln<br/>+ verzögert neu bauen]
    end

    S1 --> S2

    subgraph S2[Stufe 2: Nur Änderungen]
        B1[4.1 Szenen-Delta<br/>Meshes nur 1×]
        B2[4.2 Binär-IPC]
        B3[4.3 inkrementelle Viewports]
        B4[4.4 React-State aufteilen<br/>+ Virtualisierung]
        B1 --> B2
        B1 --> B3
        B3 --> B4
    end

    S2 --> S3

    subgraph S3[Stufe 3: Erstes Öffnen schnell]
        C1[5.1 Platzhalter + Priorität]
        C2[5.2 OCCT parallel]
        C3[5.3 Disk-Cache]
        C4[5.4 weniger Booleans]
    end

    S2 --> S2D

    subgraph S2D[2D-Ansichten]
        E1[7.4/7.6 Schraffur + earcut cachen]
        E2[7.7 Geometrie/Darstellung trennen<br/>Geschosse nach Bedarf]
        E3[7.3 Batches nach Rolle]
        E4[7.2/7.4b/7.5 Shader für Breite,<br/>Schraffur, Striche]
        E5[7.8 Konzept Schnitt/Ansicht<br/>vor M25]
        E1 --> E2 --> E3 --> E4
    end

    S3 --> S4

    subgraph S4[Stufe 4: Rendering]
        D1[6.1 Batching]
        D2[6.2 Culling / LOD]
        D3[6.3 räumlicher Index + BVH]
    end

    style M fill:#1e3a5f,stroke:#5b8def,color:#e8f0fe
    style S1 fill:#1f4d2c,stroke:#5cb874,color:#e6f4ea
    style S2 fill:#5c4214,stroke:#e0a040,color:#fff4e0
    style S3 fill:#5c1f1f,stroke:#e06c6c,color:#fde8e8
    style S2D fill:#1e3a5f,stroke:#5b8def,color:#e8f0fe
    style S4 fill:#3d2457,stroke:#a77be0,color:#f3e8fd
```

| Stufe | Maßnahme | Aufwand | Wirkung | Abhängigkeit |
|---|---|---|---|---|
| 0 | Messen, Fixtures 1k/2.5k/5k | klein | Grundlage | – |
| 1 | 3.1 optimierter Build | sehr klein | Rust-Teil ×5–20 | – |
| 1 | 3.2 async Commands + Ladeanzeige | klein | kein Freeze | – |
| 1 | 3.3 HashMap-Index im Snapshot | klein | O(n²) → O(n) | – |
| 1 | 3.4 einmal ableiten | klein–mittel | Ableiten ×3 | 3.3 hilfreich |
| 1 | 3.5 doppeltes Laden/Validieren | mittel | Änderung ×2 | – |
| 1 | 3.6 Fang mit Radiusfilter | klein | flüssige Maus | – |
| 2 | 4.1 Szenen-Delta | mittel–groß | Bearbeiten unabhängig von Projektgröße | – |
| 2 | 4.2 Binär-IPC | mittel | Payload ÷3–4 | 4.1 |
| 2 | 4.3 inkrementelle Viewports | mittel | kein Voll-Neuaufbau | 4.1 |
| 2 | 4.4 React-State + Virtualisierung | mittel | weniger Re-Renders | 4.3 |
| 3 | 5.1 Platzhalter + Priorität | groß | sofort sichtbar | 3.2, 4.1 |
| 3 | 5.2 OCCT parallel | mittel–groß | ×Kerne beim ersten Öffnen | Thread-Test OCCT |
| 3 | 5.3 Disk-Cache | mittel | zweites Öffnen fast sofort | 4.2 (Format) |
| 3 | 5.4 weniger Booleans | mittel | OCCT-Zeit ↓ | – |
| 4 | 6.1 Batching | mittel–groß | Draw Calls ÷20+ | 4.3 |
| 4 | 6.2 Culling / LOD | mittel | Bildrate bei 5k | 6.1 |
| 4 | 6.3 räumlicher Index + BVH | klein–mittel | Hover/Fang O(1) | – |
| 1 | 7.2 Zoom bündeln + verzögert neu bauen | klein | Zoomen flüssig | – |
| 2D | 7.4/7.6 Schraffur-Segmente + Triangulierung cachen, Schraffur-LOD | klein–mittel | Neuaufbau billiger | – |
| 2D | 7.7 Geometrie/Darstellung trennen, Geschosse nach Bedarf | mittel–groß | Stiftset/Umbau/Vergleich ohne Neuberechnung | 4.1 |
| 2D | 7.3 Batches nach Rolle | mittel–groß | Draw Calls ≈ 10 | 4.3 |
| 2D | 7.2/7.4b/7.5 Shader für Breite, Schraffur, Striche | groß | Zoom ohne Neuaufbau | 7.3 |
| 2D | 7.8 Konzept Schnitt/Ansicht/Layout | Konzept | kein Umbau in M25/M14 | vor M25 |

Im [Plan](../../docs/plan.md) (26.11.2026): Stufe 0+1 ist **M26**, Stufe 2 ist **M27**, Stufe 3
**M28**, der 2D-Teil **M29** und Stufe 4 **M30**. M28 und M30 laufen nur, wenn die Messung nach
M27 die Abnahmekriterien (Abschnitt 10) verfehlt; sonst rücken sie nach hinten.

---

## 10. Abnahmekriterien

Gemessen mit Release-Build auf dem Entwicklungsrechner, Fixtures aus Abschnitt 1.

| Szenario | 500 (Test-8) | 1000 | 5000 |
|---|---|---|---|
| Fenster reagiert während des Öffnens | immer | immer | immer |
| Modell sichtbar (Platzhalter oder exakt) | < 1 s | < 1 s | < 2 s |
| Alle exakten Meshes, erstes Öffnen | < 3 s | < 5 s | < 20 s |
| Alle exakten Meshes, zweites Öffnen (Disk-Cache) | < 1 s | < 1 s | < 3 s |
| Eine Wand verschieben bis neu gezeichnet | < 100 ms | < 100 ms | < 200 ms |
| Mausbewegung mit Fang im Grundriss | 60 fps | 60 fps | ≥ 30 fps |
| 3D-Orbit, gerendert ohne Schatten | 60 fps | 60 fps | ≥ 30 fps |
| Zoomen im Grundriss (Mausrad, Trackpad) | 60 fps | 60 fps | ≥ 30 fps |
| Geschoss wechseln im Grundriss | < 200 ms | < 200 ms | < 500 ms |
| Stiftset, Umbau-Filter oder Vergleichsmodus wechseln | < 200 ms | < 200 ms | < 500 ms |

Die Zahlen sind Zielwerte, keine Messwerte.

**Stand nach M27** (2.1.2027, Release-Build, [Messung](#nach-m27-212027)):

| Szenario | 500 (Test-8) | 1000 | 5000 | Erfüllt? |
|---|---|---|---|---|
| Fenster reagiert während des Öffnens | ja (M26) | nicht gemessen | nicht gemessen | `Test-8` ja |
| Modell sichtbar | 47 s | 30 s | 178 s | nein, M28 |
| Alle exakten Meshes, erstes Öffnen | 47 s | 30 s | 178 s | nein, M28 |
| Alle exakten Meshes, zweites Öffnen | wie das erste, kein Disk-Cache | wie das erste | wie das erste | nein, M28 |
| Eine Wand verschieben bis neu gezeichnet | 725 ms | 217 ms | 643 ms | nein ([Anteile](#wand-verschieben-bis-neu-gezeichnet)) |
| Mausbewegung, 3D-Orbit, Zoomen (fps) | nicht gemessen | nicht gemessen | nicht gemessen | offen, M29 und M30 |
| Geschoss, Stiftset, Umbau-Filter, Vergleich wechseln | nicht gemessen | nicht gemessen | nicht gemessen | offen, M29 |

Bei den drei Zeilen zum Öffnen enthalten die Werte eine Umstellung, die nur einmal je Projekt läuft
([warum](#nach-m27-212027)).

---

## 11. Entscheidungen 26.11.2026

Punkt für Punkt mit dem Nutzer durchgegangen. Ergänzungen gegenüber der Analyse oben sind
als *Korrektur* markiert.

### Stufe 0 und 1

| Punkt | Entscheidung |
|---|---|
| 1 Messen | Zeitmessung t1–t9 (`FORMWERK_PROFILE=1` im Backend, `performance.mark` im UI) **und** generierte Fixtures mit 1000 / 2500 / 5000 Elementen, vor Stufe 1. Vorher/Nachher für jeden Punkt. |
| 3.1 Build | `opt-level = 2` im Dev-Profil für alle Fremd-Crates **und** `geometry` + `project-kernel`; Release mit `lto = "thin"`, `codegen-units = 1`. *Korrektur:* OpenCascade in `C:/Users/pswaa/occt-7.8.1` ist schon ein Release-Build; schneller wird nur der Rust-Anteil, nicht die Booleans/Tessellierung. |
| 3.2 Thread | **Ein eigener Backend-Thread mit Warteschlange (FIFO)** statt `spawn_blocking` pro Command. *Korrektur:* Mit `spawn_blocking` entscheidet der `Mutex` die Reihenfolge; schnelle Folgen (Verschieben → Undo) könnten vertauscht ankommen. Im UI ein **Fortschrittsbalken** („120 / 501 Bauteile“) per Tauri-Event; Modelländerungen während einer laufenden Aktion gesperrt, Navigation bleibt möglich. |
| 3.3 Index | `HashMap`-Index im `ProjectSnapshot` (Pfad, Objekt-ID, CAD-Attribut-ID → Position); die Liste bleibt für die Reihenfolge. Alle linearen Suchen im Kernel umstellen. |
| 3.4 Ableiten | Explizites `DerivedModel` (Wände, Decken, Öffnungen nach Wand gruppiert, `JoinBody`), einmal pro Snapshot, per `Arc` an Wand-, Decken-, Öffnungsquellen und Validierung. Kein Lazy-Cache im Snapshot, kein inkrementelles Ableiten in Stufe 1 (seit M27 leitet #631 nach einer Änderung nur Betroffene ab). |
| 3.5 Laden | Alle drei Teile: (a) Snapshot des Kernels nach einer Änderung übernehmen statt `reload()` von der Platte, abgesichert durch einen Test „Speicher == frisch geladen“; (b) `complete_cad_attributes` beim Öffnen nur, wenn etwas fehlt; (c) Commit-Stand geparst im Orchestrator halten. Die **Working Changes kommen mit jedem Zustand mit**, das UI ruft `workingChanges()` nicht mehr separat auf. |
| 3.6 Fang | Exakter Achsen-Filter: nur Wände, deren verlängerte Achse durch den Fangkreis läuft, paarweise schneiden. Gleiches Ergebnis wie heute. *Korrektur:* Vorberechnen aller Schnittpunkte pro Szene bleibt O(n²) pro Änderung (5000 Wände → 12,5 Mio. Punkte) und entfällt. |
| 7.2 Zoom | Übergang: beim Zoomen nur die Kamera pro Frame bewegen, `#drawPlan()` einmal 150 ms nach dem letzten Event. Die Shader-Lösung bleibt im 2D-Block. |

### Stufe 2

| Punkt | Entscheidung |
|---|---|
| 4.1 Diff | **Pull per Cache-Key** statt Push-Delta. `SceneMesh` verliert `positions`/`normals`/`indices` und bekommt einen `meshKey` (Hash aus Cache-Key + Schicht); `entityId`, `layerIndex`, `surfaceId`, `proposed` bleiben. Neuer Command `meshes(keys)`. Metadaten der Bauteile (Wände, Decken, Öffnungen für Werkzeuge, Fang, Infobox) und die Grundriss-Daten bleiben vorerst JSON im Zustand. Im Frontend ein Mesh-Store `meshKey → Geometrie`; der Zustand geht erst an die Viewports, wenn alle Meshes da sind (kein Flackern). Der Mock passt sich an **einer** Stelle in `MockBackendClient` an, nicht in den 42 Dateien unter `mock/changes/`. |
| 4.2 Binär | `meshes()` antwortet per `tauri::ipc::Response`: kleiner Header (meshKey, Offsets, Längen) + ein Block aller Zahlen; `Float32Array` ohne Kopie. Dasselbe Format für den Disk-Cache (5.3). *Klarstellung:* Binär ist nur der Transport der abgeleiteten Anzeige-Meshes. Projektdateien bleiben Text und Source of Truth in Git; die KI arbeitet über `cad-agent-kernel` auf den Projektdaten und sieht keine Meshes (einzige Berührung: Markierung `proposed` im Approval Mode, die im Verweis bleibt). |
| 4.3 Viewports | 3D: Tabelle `meshKey → { Mesh, Kanten }`, nur neue Keys bauen, Markierungen ohne neue Geometrie. **Kanten kommen aus OCCT** (echte Modellkanten, mit dem Mesh binär übertragen) statt `EdgesGeometry`. Grundriss: `structuredClone` streichen, gebaute Flächen, Schraffuren und Linien pro Entity + Cache-Key merken, nur Betroffenes neu. |
| 4.4 React | Eigener Store mit `useSyncExternalStore` (keine neue Abhängigkeit), Selektoren pro Panel, `React.memo`/`useMemo` an den teuren Stellen; Viewports abonnieren den Store direkt. Lange Listen (Bauteil-Liste, Find/Select) mit `@tanstack/react-virtual`. |

### Stufe 3

| Punkt | Entscheidung |
|---|---|
| 5.1 Staffeln | Platzhalter + Priorität: sofort Grundriss (braucht kein OCCT) und graue, leicht transparente Prismen im 3D; exakte Meshes im Hintergrund nach Priorität (aktives Geschoss → im Kamerabild → Rest), per Event „Keys fertig“ gemeldet und mit `meshes()` geholt (passt zu 4.1). Abbruch über einen Generation-Zähler bei Änderung oder Schließen. |
| 5.2 Parallel | Threads mit `rayon` über alle Cache-Misses, Ergebnisse seriell in den Cache. **Vorher Stresstest** (parallel vs. seriell, tausendfach, Ergebnis vergleichen); besteht OCCT ihn nicht, Prozess-Pool. `Rc` → `Arc` in den Quellen, `GeometryEngine: Send + Sync`. |
| 5.3 Disk-Cache | Ort **`%LOCALAPPDATA%\Formwerk\mesh-cache`** (auf macOS das Cache-Verzeichnis des Systems), nicht im Projektordner: kein Sync über OneDrive/Dropbox, ein Cache für alle Projekte und Klone. ADR 0004 wird ergänzt. Dateiname = Hash (blake3) aus Cache-Key + Geometrie-Version; Format wie 4.2. Aufräumen: **max. 2 GB, LRU**, Grenze später in den Einstellungen. |
| 5.4 Booleans | Alle vier Teile: (1) `Difference`-Ketten zu einem `BRepAlgoAPI_Cut` mit Werkzeugliste, mit Erweiterung von `third_party/opencascade-sys`; (2) Wandkörper samt Ecken/Stößen einmal bauen für eigenes Mesh, Deckenschnitt und `plan_pieces`; (3) Hüllquader-Test vor Booleans für Ecken und Öffnungen; (4) `plan_pieces` unter Cache-Key + Schnitthöhe cachen. |

### Stufe 4

| Punkt | Entscheidung |
|---|---|
| 6.1 Batching | `BatchedMesh` (three.js 0.186) pro Surface × Geschoss (× Kachel, siehe 6.2), Kanten in einem Linienpuffer mit Bereich pro Bauteil, Hover/Auswahl per `setColorAt` bzw. Overlay. Bauteile bleiben einzeln austauschbar und ausblendbar. Kein `mergeGeometries`. |
| 6.2 Culling | Alle vier Bausteine: (a) Batches zusätzlich nach Kacheln (≈ 20 × 20 m) + `perObjectFrustumCulled`, damit das Culling nach 6.1 bleibt; (b) Kanten ab einem Kameraabstand ausblenden; (c) progressive Qualität: Kanten und Schatten während der Kamerabewegung aus, 150 ms nach Stillstand wieder an; (d) LOD mit den Platzhaltern aus 5.1 für ferne Bauteile, lohnt vor allem mit detailreichen Fenstern/Türen. |
| 6.3 Index | Grundriss: eigenes gleichmäßiges Raster (≈ 5 × 5 m) in TypeScript, pro Delta nur geänderte Bauteile; für `#hitAt`, alle Fang-Arten in `DrawingAid.ts`, `HitTest.bodiesAt`, Rechteckauswahl. 3D-Picking: `three-mesh-bvh` (auch für `BatchedMesh`). |
| 6.4 Klein | Alle vier: (1) `HashSet`/`HashMap` in `surfaces_of` und `PlanAttributes::plan`; (2) `shapeOf` vergleicht über `meshKey`; (3) `Set` statt `ids.includes` in der Auswahl; (4) `structuredClone` in `setComparison` durch Verweis ersetzen, wenn die Daten danach unverändert bleiben. `opening_sources` ist mit 3.4 erledigt. |

### 2D-Block

| Punkt | Entscheidung |
|---|---|
| 7.6 Flächen | Triangulierung der Schnitt- und Umrissflächen **im Backend** (Rust), unter dem Cache-Key gemerkt, im Disk-Cache und binär übertragen wie 4.2. Das Frontend rechnet kein earcut mehr; der spätere PDF/DXF-Export nutzt dieselben Daten. |
| 7.4 Schraffur | Schraffur-Segmente pro Bauteil + Muster + Papiermassstab + Ausrichtung merken, neu nur bei deren Änderung. **Kein Schraffur-LOD**: #182 gilt weiter („Schraffuren werden immer echt gezeichnet, nie vereinfacht“). Dichte Muster werden später durch die Shader-Schraffur billig. |
| 7.7 Trennen | Alle drei Teile, geprüft gegen ADR 0004, 0012 und 0016 (kein Konflikt): (a) Stiftset, Umbau-Filter, Vergleich, Strichstärke, Massstab schicken nur die Tabellen, das Backend rechnet keine Geometrie; der Wechsel bleibt ein Befehl über den Kernel, nur die Antwort wird schlanker. (b) Grundriss zuerst nur für aktives Geschoss + Unterlage, übrige im Hintergrund vorrechnen; Validierung und 3D weiter für alle Geschosse. Approval-Vorschau und Vergleichsansichten (`MergePlans`, `BranchFloorPlan`) nehmen denselben Weg. (c) Rückfall auf 3D-Meshes im Grundriss ([Viewport.ts:445](../../app/src/viewport/Viewport.ts#L445)) streichen; Tests/Mocks ohne Grundriss-Daten anpassen. |
| 7.3 Batches | Ein Puffer pro Rolle (Füllung, Schraffur, Pick, Linie) × Geschoss, Farbe/Deckkraft/Stiftbreite pro Vertex, fester Bereich pro Bauteil (`updateRanges`), Overlay-Puffer für Hover und Auswahl. *Korrektur:* **Alles bleibt transparent.** „Nur transparent, was durchscheint“ entfällt, weil three.js erst undurchsichtige, dann transparente Objekte zeichnet und `renderOrder` nur innerhalb jeder Liste sortiert; mit ~5–20 Batches kostet die Sortierung nichts mehr. |
| Shader | Alle drei Teile mit einem **eigenen `ShaderMaterial`** (nicht `LineMaterial`, weil Breite und Muster dort pro Material statt pro Vertex gelten): (1) Linienbreite aus Stift-mm, Massstab und 1-px-Minimum im Vertex-Shader, Zoom setzt nur ein Uniform; (2) Schraffur im Fragment-Shader aus Winkel, Abstand, Versatz und Ausrichtung (Ursprung + zwei Achsen), exakt im Sinne von #182; (3) Strichlinien über die Lauflänge pro Vertex. Damit wird der Segment-Cache aus 7.4 zum Übergang. PDF/DXF-Export (M15) rechnet echte Segmente im Backend. |
| 7.8 Konzept | ADR **in M29**, wie im Plan. Verdeckung **zweistufig**: sofort Vorschau mit Verdeckung über den Tiefenpuffer der GPU, exaktes OCCT-HLR (`HLRBRep`) im Hintergrund als Delta, Ergebnis im View-Cache (Cache-Keys der Bauteile + View-Parameter) und Disk-Cache; Export immer exakt. Ein 2D-Renderer für Grundriss, Schnitt, Ansicht und Layout; Layouts zeigen dieselben GPU-Puffer mit Transformation und Ausschnitt; räumlicher Index im Backend für den Sichtbereich. |

---

## 12. Messungen

Gemessen mit dem Mess-Skript (`tools/performance/measure.ts`, Aufruf in [`app/README.md`](../../app/README.md#zeiten-messen-mit-dem-mess-skript)). Je Lauf: Projekt öffnen, Tab *3D* zeigen, im Grundriss eine Wand anlegen; seit M27 danach die Strecke [Wand verschieben bis neu gezeichnet](#wand-verschieben-bis-neu-gezeichnet).

### Wand verschieben bis neu gezeichnet

Die Strecke, an der die Zielzeiten aus den [Abnahmekriterien](#10-abnahmekriterien) hängen ([#616](https://github.com/ghostcrawler24/Formwerk/issues/616)).

- **Von – bis:** vom Senden des Commands (`moveObjects`) bis zum ersten gezeichneten Bild danach, also dem Animation Frame nach dem, in dem eine Ansicht die Szene der Antwort gerendert hat (`formwerk-profile:command-to-frame`). Das Zeichnen auf der GPU danach ist nicht enthalten.
- **Wand:** per Regel aus den Records (`tools/performance/wall.ts`), in jeder Fixture dieselbe: unter den geraden Wänden des Erdgeschosses unter einer Decke eine, die mit beiden Enden an andere Wände stößt (sonst irgendeine), davon die mit der kleinsten ID (mit ihren Partnern an beiden Enden). Bei den erzeugten Projekten ist das die Trennwand `wall-005`; die ID steht als *Hinweis* in der Tabelle.
- **Ablauf:** Nach dem Anlegen der Wand nimmt das Skript sie zurück, zoomt auf die Wand und verschiebt sie zehnmal um 0,1 m quer zu ihrer Achse (Abstand und Winkel getippt, gemessen ab Enter). Nach jeder Verschiebung stellt *Rückgängig* sie samt ihren Anschlüssen zurück; das zählt nicht mit.
- **Je Verschiebung** außerdem: Backend gesamt, JSON/IPC/Parsen, `setScene` des Grundrisses, die Folgeaufrufe mit Zahl und Zeit sowie die Bytes der Antworten von Zustand und `meshes()` (diese, sobald es den Command gibt).
- **Angaben:** Mittel und Spanne über alle Verschiebungen aller Läufe.

**Vor M27**, Release-Build:

| | `Test-8` | 1000 | 2500 | 5000 |
| --- | --- | --- | --- | --- |
| **Senden bis gezeichnet** | **1,9 s** (1,5–2,3 s) | **1,2 s** (1,0–1,5 s) | **2,5 s** (2,2–3,9 s) | **4,0 s** (3,9–4,4 s) |
| Zielzeit | < 100 ms | < 100 ms | – | < 200 ms |
| Backend gesamt | 1,3 s (1,0–1,5 s) | 673 ms (572–861 ms) | 1,3 s (1,1–2,7 s) | 2,1 s (2,0–2,3 s) |
| JSON, IPC und Parsen | 230 ms (194–287 ms) | 156 ms (141–202 ms) | 384 ms (343–451 ms) | 756 ms (693–893 ms) |
| `setScene` Grundriss | 41 ms (31–59 ms) | 35 ms (27–54 ms) | 107 ms (92–153 ms) | 201 ms (183–268 ms) |
| Folgeaufrufe im Backend danach | 33×, 555 ms (435–688 ms) | 33×, 258 ms (227–317 ms) | 33×, 396 ms (353–458 ms) | 33×, 524 ms (470–681 ms) |
| Größe der Antwort (Zustand) | 12,6 MB | 9,4 MB | 23,6 MB | 47,5 MB |
| Verschiebungen | 30 (`wall-008`) | 30 (`wall-005`) | 20 (`wall-005`) | 20 (`wall-005`) |

- **Stand der App:** Commit `599dc01b`, das ist `main` nach M26 mit dieser Strecke. `meshes()` gab es noch nicht, die Körper steckten in der Antwort.
- **Messung:** 30.12.2026, 23:02 bis 23:41, auf demselben Rechner wie die Tabellen unten; `Test-8` und 1000 je 3 Läufe, 2500 und 5000 je 2. Bei der Kontrolle vor und nach jedem Block und einmal je Minute lief kein anderer Bau- oder Testlauf.
- **Abstand zum Ziel:** `Test-8` das 19-Fache, 1000 Elemente das 12-Fache, 5000 Elemente das 20-Fache.
- **Der größte Posten** ist überall das Backend mit gut der Hälfte bis zwei Dritteln der Zeit. Bei `Test-8` rechnet darin auch OpenCascade Körper neu (beim Anlegen einer Wand 0,5 s).

**Nach M27**, Release-Build:

| | `Test-8` | 1000 | 2500 | 5000 |
| --- | --- | --- | --- | --- |
| **Senden bis gezeichnet** | **725 ms** (648–819 ms) | **217 ms** (201–253 ms) | **353 ms** (320–405 ms) | **643 ms** (597–767 ms) |
| Zielzeit | < 100 ms | < 100 ms | – | < 200 ms |
| Vor M27 | 1,9 s | 1,2 s | 2,5 s | 4,0 s |
| Backend gesamt | 643 ms (576–728 ms) | 156 ms (145–190 ms) | 237 ms (214–270 ms) | 414 ms (386–479 ms) |
| JSON, IPC und Parsen | 48 ms (43–55 ms) | 36 ms (32–41 ms) | 79 ms (72–93 ms) | 159 ms (144–249 ms) |
| `setScene` Grundriss | 4,2 ms (2,8–7,5 ms) | 2,5 ms (1,8–4,1 ms) | 5,6 ms (4,6–7,6 ms) | 12 ms (9,4–21 ms) |
| Folgeaufrufe im Backend danach, 2 bis 3 | 8,2 ms (6,7–11 ms) | 5,8 ms (4,9–6,8 ms) | 15 ms (12–21 ms) | 32 ms (27–40 ms) |
| Größe der Antwort (Zustand) | 2,7 MB | 2,1 MB | 5,2 MB | 10,4 MB |
| Meshes dazu (`meshes()`, erste Verschiebung) | 51,3 kB | 15,8 kB | 15,8 kB | 15,8 kB |
| Verschiebungen | 30 (`wall-008`) | 30 (`wall-005`) | 20 (`wall-005`) | 20 (`wall-005`) |

**Woraus die Zeit besteht**, Median je Stufe:

| Stufe | `Test-8` | 1000 | 2500 | 5000 |
| --- | --- | --- | --- | --- |
| OpenCascade | **495 ms** (8 Bauteile) | 51 ms (4) | 49 ms (4) | 51 ms (4) |
| Laden: nach geänderten Dateien sehen (#630) | 42 ms | 34 ms | 73 ms | **146 ms** |
| Prüfen und Ableiten | 11 ms | 8 ms | 16 ms | 33 ms |
| Zustand bauen | 24 ms | 16 ms | 40 ms | 89 ms |
| Übriges im Backend (u. a. Dateien schreiben), nicht einzeln gemessen | 51 ms | 44 ms | 58 ms | 85 ms |
| JSON, IPC und Parsen | 48 ms | 36 ms | 79 ms | **159 ms** |
| Oberfläche bis zum Bild (Rest) | 34 ms | 25 ms | 37 ms | 70 ms |

- **Zielzeit verfehlt**, trotz Faktor 2,6 (`Test-8`) bis 7 (2500): `Test-8` braucht das 7-Fache, 1000 Elemente das 2-Fache, 5000 das 3-Fache.
- **`Test-8` hängt an OpenCascade:** zwei Drittel der Zeit für acht Bauteile, rund 60 ms je Bauteil gegen 13 ms bei den erzeugten Projekten. Ohne OpenCascade wären es noch rund 0,2 s.
- **1000 und 5000** hängen an mehreren Posten zugleich. Keiner allein bringt das Ziel; bei 5000 sind *Laden* und *JSON, IPC und Parsen* die größten, und sie wachsen mit dem Projekt, nicht mit der Änderung.
- **Stand der App:** Commit `6268b762` (`m27-diff`, mit allen Tickets und `main` bis #683).
- **Messung:** 2.1.2027, 12:58 bis 13:24, Rechner, Projekte, Wände und Ablauf wie vor M27. Bei der Kontrolle vor und nach jedem Block und einmal je Minute lief kein anderer Bau- oder Testlauf.

### `setScene` des Grundrisses nach einer geänderten Wand

Vor und nach [#625](https://github.com/ghostcrawler24/Formwerk/issues/625), 5000 Wände, jede mit drei Schnittflächen (eine schraffiert), einem Umriss und drei Linien (eine gestrichelt); Median je Lauf:

| Schritt | vorher | nachher |
| --- | --- | --- |
| `setScene`, eine Wand geändert | 1,7–1,9 s | **58–128 ms** |
| `setUnderlay` (Durchscheinen), eine Wand geändert | 98–121 ms | 10–15 ms |
| Vergleich ein- und ausschalten | 1,3–1,5 s | 61–70 ms |
| Neuzeichnen nach dem Zoomen | 1,5 s | 274–309 ms |

- **Wie:** `Viewport` in Vitest mit jsdom, ohne WebGL, am 30.12.2026 auf dem Messrechner von Lane B; zwei Läufe vorher (Zoomen: einer), drei nachher. Der Rechner war nicht frei, der höchste Wert nachher stammt aus einem Lauf unter Last.
- **Nicht gemessen:** die App selbst. Die Werte zeigen nur das Verhältnis. In der App kostet `setScene` nach einer verschobenen Wand bei 5000 Elementen noch 12 ms statt 201 ms ([oben](#wand-verschieben-bis-neu-gezeichnet)).

### Größe des Projektzustands

Seit [#623](https://github.com/ghostcrawler24/Formwerk/issues/623) nennt der Zustand die Meshes nur noch, ihre Zahlen holt die Oberfläche mit `meshes(keys)`. Größe der Antwort beim Öffnen und nach einer Änderung (beide gleich groß):

| Projekt | vorher | nachher | davon Verweise auf Meshes |
| --- | --- | --- | --- |
| `Test-8` | 12,6 MB | **2,7 MB** | nicht gemessen |
| 1000 | 9,4 MB | **2,1 MB** | 0,3 MB |
| 2500 | 23,6 MB | **5,2 MB** | 0,8 MB |
| 5000 | 47,5 MB | **10,4 MB** | 1,6 MB |

- **Vorher:** in der App gemessen, siehe [Nach M26](#nach-m26-30122026).
- **Nachher:** ohne App im Orchestrator gemessen, als Länge der Antwort in JSON (Öffnen; Wand `wall-005` um 0,1 m verschoben), mit einer Test-Engine statt OpenCascade. Auf die Größe hat die Engine keinen Einfluss mehr, weil keine Zahl eines Mesh im Zustand steht. Zeiten sind dabei nicht gemessen.
- **Der Rest** ist, was der Zustand sonst enthält, z. B. die Bauteile und der Grundriss-Schnitt; einzeln ist es nicht gemessen.

### Nach M27 (2.1.2027)

- **Rechner und Projekte:** dieselben wie vor und nach M26, erzeugt mit dem Generator von M26.
- **Stand der App:** Commit `6268b762` (`m27-diff`, mit allen Tickets und `main` bis #683). Danach kam noch eine Änderung dazu, die nicht nachgemessen ist: Decken werden nur noch um die Fenster und Türen herum geschnitten, deren Loch in die Decke reicht (#633).
- **Läufe:** Median, in Klammern die Spanne; ohne Klammer ein Lauf. Release: `Test-8` und 1000 je 3, 2500 und 5000 je 2. Debug: je 1. Alle ganz gemessen, von 12:58 bis 13:41, ohne anderen Bau- oder Testlauf.

**Vergleich im Release-Build**, *Gesamt vom Aufruf bis zum Bild*:

| Projekt | Wand anlegen nach M26 | nach M27 | Wand verschieben vor M27 | nach M27 | Öffnen nach M26 | nach M27 |
| --- | --- | --- | --- | --- | --- | --- |
| `Test-8` | 2,2 s | **0,93 s** | 1,9 s | **0,73 s** | 40,6 s | 47,3 s |
| 1000 | 1,2 s | **0,29 s** | 1,2 s | **0,22 s** | 21,8 s | 30,1 s |
| 2500 | 3,6 s | **0,66 s** | 2,5 s | **0,35 s** | 58,0 s | 84,1 s |
| 5000 | 7,7 s | **1,3 s** | 4,0 s | **0,64 s** | 126,1 s | 177,8 s |

**Was die Zahlen zeigen**

- **Öffnen dauert länger als nach M26, aber nicht wegen OpenCascade:** Mehr Zeit brauchen das Laden (1000 Elemente 2,8 → 4,4 s, 5000 31,3 → 35,0 s, jetzt zweimal statt einmal) und *Übriges im Backend* (77 ms → 7,4 s und 101 ms → 54,8 s). Ein Teil davon fällt **einmal je Projekt** an: Die erzeugten Projekte stammen von vor M24, und das Öffnen stellt sie um und ergänzt ihre Grundriss-Views ([#579](https://github.com/ghostcrawler24/Formwerk/issues/579)); dafür liest es auch den letzten Commit.
- **Dieselben Projekte im heutigen Format** (je ein Lauf, neben einem anderen Lauf, darum nur als Richtwert): einmal Laden statt zweimal, *Übriges* 4,2 s (1000) und 11,0 s (5000). Der Rest über dem Wert nach M26 ist nicht untersucht; er gehört zum Öffnen und damit zu M28. Seit [#629](https://github.com/ghostcrawler24/Formwerk/issues/629) stehen auch die Working Changes schon in dieser Antwort, die vorher ein Folgeaufruf holte. Die Wand zu verschieben dauert mit dem heutigen Format gleich lang (228 und 719 ms, unter Last).
- **OpenCascade ist nicht langsamer geworden:** Nach M26 lag es beim Öffnen etwas über den Werten davor, ohne dass sich an der Rechnung etwas geändert hatte. Jetzt sind 1000, 2500 und 5000 Elemente wieder schneller (18,0 → 17,5 s, 41,7 → 40,9 s, 88,9 → 85,2 s). Wie weit dieselbe Arbeit streut, zeigt `Test-8` am selben Tag: 37,6 s im Release-Build, 33,4 s im Debug-Build, mit derselben fertig gebauten OpenCascade-Bibliothek. Die Unterschiede von 7 bis 9 % nach M26 liegen in dieser Streuung.
- **Zeichnen (t9) ist schneller, nicht langsamer:** nach der Wand bei `Test-8` 662 → 202 ms (vor M26 512 ms), bei 1000 Elementen 570 → 131 ms (494 ms). Die Beobachtung aus M26 ist damit erledigt.
- **Die 3D-View** baut ihre Szene beim ersten Zeigen in 22 bis 104 ms statt 171 bis 883 ms.
- **Debug-Build:** Der Zustand und sein JSON kosten dort das 7- bis 21-Fache des Release-Builds; eine Wand verschieben dauert bei 5000 Elementen 2,0 s statt 0,64 s. Für Zeiten zählt nur der Release-Build.

#### `Test-8` nach M27

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 3 von 3 ganz gemessen | 1 von 1 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 4,6 s (4,3 s – 12,3 s) · 6× | 10,9 s · 6× |
| t1 Prüfen | 59 ms (43 ms – 63 ms) · 2× | 50 ms · 2× |
| t2 Ableiten | 122 ms (121 ms – 131 ms) · 1× | 106 ms · 1× |
| t3 OCCT | 37,6 s (37,2 s – 39,8 s) · 1241× | 33,4 s · 1241× |
| t4 `ProjectState` bauen | 49 ms (49 ms – 51 ms) · 1× | 414 ms · 1× |
| Übriges im Backend | 2,0 s (2,0 s – 3,0 s) | 2,5 s |
| Backend gesamt | 46,4 s (44,1 s – 53,1 s) | 47,4 s |
| t5 + t6 JSON, IPC und Parsen | 53 ms (51 ms – 53 ms) | 174 ms |
| davon t5 JSON serialisieren | 9,2 ms (8,6 ms – 10 ms) · 1× | 135 ms · 1× |
| t7 `setScene` 3D (erst im Tab 3D) | 31 ms (27 ms – 33 ms) · 1× | 27 ms · 1× |
| t8 `setScene` Grundriss | 55 ms (49 ms – 56 ms) · 1× | 52 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 816 ms (772 ms – 826 ms) | 891 ms |
| Gesamt vom Aufruf bis zum Bild | 47,3 s (45,0 s – 54,0 s) | 48,5 s |
| Folgeaufrufe im Backend danach | 237 ms (229 ms – 268 ms) · 36× | 238 ms · 36× |
| Größe der Antwort | 2,7 MB (2,7 MB – 2,7 MB) | 2,7 MB |
| **Wand anlegen** |  |  |
| t1 Laden | 45 ms (42 ms – 49 ms) · 1× | 41 ms · 1× |
| t1 Prüfen | 5,1 ms (3,9 ms – 5,4 ms) · 1× | 4,4 ms · 1× |
| t2 Ableiten | 13 ms (10 ms – 15 ms) · 1× | 11 ms · 1× |
| t3 OCCT | 507 ms (462 ms – 535 ms) · 5× | 430 ms · 5× |
| t4 `ProjectState` bauen | 30 ms (25 ms – 37 ms) · 1× | 172 ms · 1× |
| Übriges im Backend | 76 ms (69 ms – 89 ms) | 77 ms |
| Backend gesamt | 665 ms (622 ms – 730 ms) | 735 ms |
| t5 + t6 JSON, IPC und Parsen | 49 ms (48 ms – 53 ms) | 166 ms |
| davon t5 JSON serialisieren | 9,2 ms (8,6 ms – 11 ms) · 1× | 133 ms · 1× |
| t8 `setScene` Grundriss | 5,6 ms (5,6 ms – 5,7 ms) · 1× | 5,0 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 202 ms (201 ms – 215 ms) | 193 ms |
| Gesamt vom Aufruf bis zum Bild | 934 ms (877 ms – 991 ms) | 1,1 s |
| Folgeaufrufe im Backend danach | 7,2 ms (6,6 ms – 11 ms) · 2× | 8,9 ms · 2× |
| Größe der Antwort | 2,7 MB (2,7 MB – 2,7 MB) | 2,7 MB |
| **Wand verschieben** |  |  |
| Senden bis gezeichnet | 725 ms (648 ms – 819 ms) · 30 | 958 ms (929 ms – 1,1 s) · 10 |
| Backend gesamt | 643 ms (576 ms – 728 ms) · 30 | 754 ms (732 ms – 847 ms) · 10 |
| t5 + t6 JSON, IPC und Parsen | 48 ms (43 ms – 55 ms) · 30 | 172 ms (167 ms – 184 ms) · 10 |
| t8 `setScene` Grundriss | 4,2 ms (2,8 ms – 7,5 ms) · 1× · 30 | 3,8 ms (2,8 ms – 4,4 ms) · 1× · 10 |
| Folgeaufrufe im Backend danach | 8,2 ms (6,7 ms – 11 ms) · 2/3× · 30 | 10 ms (9,3 ms – 11 ms) · 2/3× · 10 |
| Größe der Antwort (Zustand) | 2,7 MB (2,7 MB – 2,7 MB) · 30 | 2,7 MB (2,7 MB – 2,7 MB) · 10 |
| Größe der Antworten von `meshes()` | 51,3 kB (51,3 kB – 51,3 kB) · 1× · 3 | 51,3 kB (51,3 kB – 51,3 kB) · 1× · 1 |

#### 1000 Elemente (erzeugt) nach M27

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 3 von 3 ganz gemessen | 1 von 1 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 4,4 s (4,1 s – 5,1 s) · 2× | 7,0 s · 2× |
| t1 Prüfen | 29 ms (29 ms – 31 ms) · 1× | 35 ms · 1× |
| t2 Ableiten | 57 ms (55 ms – 57 ms) · 1× | 66 ms · 1× |
| t3 OCCT | 17,5 s (17,2 s – 17,5 s) · 1000× | 19,0 s · 1000× |
| t4 `ProjectState` bauen | 36 ms (33 ms – 39 ms) · 1× | 350 ms · 1× |
| Übriges im Backend | 7,4 s (6,8 s – 8,6 s) | 10,7 s |
| Backend gesamt | 29,4 s (28,1 s – 31,3 s) | 37,2 s |
| t5 + t6 JSON, IPC und Parsen | 41 ms (41 ms – 47 ms) | 140 ms |
| davon t5 JSON serialisieren | 8,1 ms (6,0 ms – 8,2 ms) · 1× | 106 ms · 1× |
| t7 `setScene` 3D (erst im Tab 3D) | 22 ms (22 ms – 23 ms) · 1× | 22 ms · 1× |
| t8 `setScene` Grundriss | 46 ms (44 ms – 46 ms) · 1× | 44 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 521 ms (513 ms – 542 ms) | 610 ms |
| Gesamt vom Aufruf bis zum Bild | 30,1 s (28,7 s – 31,9 s) | 38,0 s |
| Folgeaufrufe im Backend danach | 121 ms (107 ms – 122 ms) · 36× | 140 ms · 36× |
| Größe der Antwort | 2,1 MB (2,1 MB – 2,1 MB) | 2,1 MB |
| **Wand anlegen** |  |  |
| t1 Laden | 35 ms (34 ms – 37 ms) · 1× | 34 ms · 1× |
| t1 Prüfen | 3,8 ms (2,7 ms – 5,1 ms) · 1× | 3,3 ms · 1× |
| t2 Ableiten | 6,8 ms (6,6 ms – 8,5 ms) · 1× | 9,2 ms · 1× |
| t3 OCCT | 9,7 ms (7,9 ms – 11 ms) · 2× | 8,6 ms · 2× |
| t4 `ProjectState` bauen | 20 ms (18 ms – 23 ms) · 1× | 141 ms · 1× |
| Übriges im Backend | 56 ms (48 ms – 60 ms) | 57 ms |
| Backend gesamt | 131 ms (117 ms – 144 ms) | 253 ms |
| t5 + t6 JSON, IPC und Parsen | 33 ms (33 ms – 35 ms) | 129 ms |
| davon t5 JSON serialisieren | 5,9 ms (5,9 ms – 6,3 ms) · 1× | 101 ms · 1× |
| t8 `setScene` Grundriss | 4,0 ms (3,7 ms – 4,4 ms) · 1× | 4,0 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 131 ms (126 ms – 139 ms) | 133 ms |
| Gesamt vom Aufruf bis zum Bild | 294 ms (287 ms – 321 ms) | 519 ms |
| Folgeaufrufe im Backend danach | 5,2 ms (5,2 ms – 6,1 ms) · 2× | 7,5 ms · 2× |
| Größe der Antwort | 2,1 MB (2,1 MB – 2,1 MB) | 2,1 MB |
| **Wand verschieben** |  |  |
| Senden bis gezeichnet | 217 ms (201 ms – 253 ms) · 30 | 478 ms (436 ms – 564 ms) · 10 |
| Backend gesamt | 156 ms (145 ms – 190 ms) · 30 | 313 ms (283 ms – 367 ms) · 10 |
| t5 + t6 JSON, IPC und Parsen | 36 ms (32 ms – 41 ms) · 30 | 138 ms (128 ms – 159 ms) · 10 |
| t8 `setScene` Grundriss | 2,5 ms (1,8 ms – 4,1 ms) · 1× · 30 | 2,8 ms (1,9 ms – 3,9 ms) · 1× · 10 |
| Folgeaufrufe im Backend danach | 5,8 ms (4,9 ms – 6,8 ms) · 2/3× · 30 | 8,0 ms (6,9 ms – 9,1 ms) · 2/3× · 10 |
| Größe der Antwort (Zustand) | 2,1 MB (2,1 MB – 2,1 MB) · 30 | 2,1 MB (2,1 MB – 2,1 MB) · 10 |
| Größe der Antworten von `meshes()` | 15,8 kB (15,8 kB – 15,8 kB) · 1× · 3 | 15,8 kB (15,8 kB – 15,8 kB) · 1× · 1 |

#### 2500 Elemente (erzeugt) nach M27

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 2 von 2 ganz gemessen | 1 von 1 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 16,5 s (15,2 s – 17,8 s) · 2× | 17,9 s · 2× |
| t1 Prüfen | 71 ms (71 ms – 71 ms) · 1× | 88 ms · 1× |
| t2 Ableiten | 137 ms (134 ms – 141 ms) · 1× | 173 ms · 1× |
| t3 OCCT | 40,9 s (38,7 s – 43,0 s) · 2500× | 43,3 s · 2500× |
| t4 `ProjectState` bauen | 85 ms (76 ms – 94 ms) · 1× | 883 ms · 1× |
| Übriges im Backend | 25,3 s (23,5 s – 27,2 s) | 28,4 s |
| Backend gesamt | 83,0 s (82,0 s – 84,1 s) | 90,7 s |
| t5 + t6 JSON, IPC und Parsen | 89 ms (88 ms – 89 ms) | 394 ms |
| davon t5 JSON serialisieren | 17 ms (15 ms – 19 ms) · 1× | 308 ms · 1× |
| t7 `setScene` 3D (erst im Tab 3D) | 44 ms (43 ms – 46 ms) · 1× | 49 ms · 1× |
| t8 `setScene` Grundriss | 86 ms (79 ms – 92 ms) · 1× | 91 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 866 ms (769 ms – 964 ms) | 1,3 s |
| Gesamt vom Aufruf bis zum Bild | 84,1 s (83,1 s – 85,0 s) | 92,4 s |
| Folgeaufrufe im Backend danach | 122 ms (105 ms – 140 ms) · 36× | 169 ms · 36× |
| Größe der Antwort | 5,2 MB (5,2 MB – 5,2 MB) | 5,2 MB |
| **Wand anlegen** |  |  |
| t1 Laden | 91 ms (83 ms – 98 ms) · 1× | 97 ms · 1× |
| t1 Prüfen | 5,2 ms (4,4 ms – 6,0 ms) · 1× | 5,9 ms · 1× |
| t2 Ableiten | 17 ms (16 ms – 18 ms) · 1× | 23 ms · 1× |
| t3 OCCT | 65 ms (57 ms – 74 ms) · 6× | 78 ms · 6× |
| t4 `ProjectState` bauen | 46 ms (42 ms – 49 ms) · 1× | 380 ms · 1× |
| Übriges im Backend | 77 ms (71 ms – 82 ms) | 100 ms |
| Backend gesamt | 301 ms (275 ms – 327 ms) | 685 ms |
| t5 + t6 JSON, IPC und Parsen | 87 ms (85 ms – 88 ms) | 314 ms |
| davon t5 JSON serialisieren | 17 ms (16 ms – 19 ms) · 1× | 252 ms · 1× |
| t8 `setScene` Grundriss | 7,0 ms (6,7 ms – 7,3 ms) · 1× | 8,0 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 266 ms (248 ms – 285 ms) | 315 ms |
| Gesamt vom Aufruf bis zum Bild | 661 ms (615 ms – 707 ms) | 1,3 s |
| Folgeaufrufe im Backend danach | 16 ms (14 ms – 18 ms) · 2× | 17 ms · 2× |
| Größe der Antwort | 5,2 MB (5,2 MB – 5,2 MB) | 5,2 MB |
| **Wand verschieben** |  |  |
| Senden bis gezeichnet | 353 ms (320 ms – 405 ms) · 20 | 940 ms (913 ms – 975 ms) · 10 |
| Backend gesamt | 237 ms (214 ms – 270 ms) · 20 | 577 ms (562 ms – 609 ms) · 10 |
| t5 + t6 JSON, IPC und Parsen | 79 ms (72 ms – 93 ms) · 20 | 320 ms (313 ms – 335 ms) · 10 |
| t8 `setScene` Grundriss | 5,6 ms (4,6 ms – 7,6 ms) · 1× · 20 | 6,0 ms (5,0 ms – 8,1 ms) · 1× · 10 |
| Folgeaufrufe im Backend danach | 15 ms (12 ms – 21 ms) · 2/3× · 20 | 21 ms (18 ms – 28 ms) · 2/3× · 10 |
| Größe der Antwort (Zustand) | 5,2 MB (5,2 MB – 5,2 MB) · 20 | 5,2 MB (5,2 MB – 5,2 MB) · 10 |
| Größe der Antworten von `meshes()` | 15,8 kB (15,8 kB – 15,8 kB) · 1× · 2 | 15,8 kB (15,8 kB – 15,8 kB) · 1× · 1 |

#### 5000 Elemente (erzeugt) nach M27

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 2 von 2 ganz gemessen | 1 von 1 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 35,0 s (34,3 s – 35,8 s) · 2× | 34,9 s · 2× |
| t1 Prüfen | 147 ms (140 ms – 153 ms) · 1× | 175 ms · 1× |
| t2 Ableiten | 295 ms (279 ms – 311 ms) · 1× | 338 ms · 1× |
| t3 OCCT | 85,2 s (83,7 s – 86,8 s) · 5000× | 85,2 s · 5000× |
| t4 `ProjectState` bauen | 171 ms (169 ms – 172 ms) · 1× | 1,8 s · 1× |
| Übriges im Backend | 54,8 s (53,9 s – 55,8 s) | 53,0 s |
| Backend gesamt | 175,7 s (174,0 s – 177,5 s) | 175,5 s |
| t5 + t6 JSON, IPC und Parsen | 168 ms (166 ms – 170 ms) | 674 ms |
| davon t5 JSON serialisieren | 31 ms (30 ms – 33 ms) · 1× | 534 ms · 1× |
| t7 `setScene` 3D (erst im Tab 3D) | 104 ms (96 ms – 112 ms) · 1× | 95 ms · 1× |
| t8 `setScene` Grundriss | 165 ms (162 ms – 168 ms) · 1× | 164 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 1,7 s (1,7 s – 1,7 s) | 2,1 s |
| Gesamt vom Aufruf bis zum Bild | 177,8 s (176,0 s – 179,5 s) | 178,4 s |
| Folgeaufrufe im Backend danach | 165 ms (161 ms – 168 ms) · 36× | 203 ms · 36× |
| Größe der Antwort | 10,4 MB (10,4 MB – 10,4 MB) | 10,4 MB |
| **Wand anlegen** |  |  |
| t1 Laden | 179 ms (178 ms – 180 ms) · 1× | 180 ms · 1× |
| t1 Prüfen | 9,5 ms (9,0 ms – 10 ms) · 1× | 9,2 ms · 1× |
| t2 Ableiten | 39 ms (37 ms – 41 ms) · 1× | 41 ms · 1× |
| t3 OCCT | 54 ms (49 ms – 59 ms) · 7× | 66 ms · 7× |
| t4 `ProjectState` bauen | 110 ms (101 ms – 120 ms) · 1× | 705 ms · 1× |
| Übriges im Backend | 116 ms (110 ms – 122 ms) | 152 ms |
| Backend gesamt | 508 ms (485 ms – 530 ms) | 1,2 s |
| t5 + t6 JSON, IPC und Parsen | 199 ms (194 ms – 205 ms) | 621 ms |
| davon t5 JSON serialisieren | 42 ms (40 ms – 44 ms) · 1× | 507 ms · 1× |
| t8 `setScene` Grundriss | 18 ms (16 ms – 20 ms) · 1× | 19 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 555 ms (533 ms – 578 ms) | 529 ms |
| Gesamt vom Aufruf bis zum Bild | 1,3 s (1,3 s – 1,3 s) | 2,3 s |
| Folgeaufrufe im Backend danach | 30 ms (28 ms – 33 ms) · 2× | 39 ms · 2× |
| Größe der Antwort | 10,4 MB (10,4 MB – 10,4 MB) | 10,4 MB |
| **Wand verschieben** |  |  |
| Senden bis gezeichnet | 643 ms (597 ms – 767 ms) · 20 | 2,0 s (1,7 s – 2,2 s) · 10 |
| Backend gesamt | 414 ms (386 ms – 479 ms) · 20 | 1,2 s (1,0 s – 1,3 s) · 10 |
| t5 + t6 JSON, IPC und Parsen | 159 ms (144 ms – 249 ms) · 20 | 741 ms (620 ms – 826 ms) · 10 |
| t8 `setScene` Grundriss | 12 ms (9,4 ms – 21 ms) · 1× · 20 | 14 ms (9,9 ms – 18 ms) · 1× · 10 |
| Folgeaufrufe im Backend danach | 32 ms (27 ms – 40 ms) · 2/3× · 20 | 41 ms (38 ms – 47 ms) · 2/3× · 10 |
| Größe der Antwort (Zustand) | 10,4 MB (10,4 MB – 10,4 MB) · 20 | 10,4 MB (10,4 MB – 10,4 MB) · 10 |
| Größe der Antworten von `meshes()` | 15,8 kB (15,8 kB – 15,8 kB) · 1× · 2 | 15,8 kB (15,8 kB – 15,8 kB) · 1× · 1 |

- Die Stufen sind wie nach M26 definiert. *Wand verschieben*: 10 Verschiebungen je Lauf.

### Nach M26 (30.12.2026)

- **Rechner und Projekte:** dieselben wie vor M26.
- **Stand der App:** Commit `f8d0ab24` (alle Tickets von M26 bis auf den Index der Decken, siehe unten).
- **Läufe:** Median, in Klammern die Spanne; ohne Klammer ein Lauf. Release: `Test-8` und 1000 je 3, 2500 und 5000 je 2. Debug: `Test-8` und 1000 je 2, 2500 und 5000 je 1. Alle ganz gemessen (Öffnen, Tab *3D*, Wand), Zeitlimit 600 s, von keinem erreicht. Die Frage nach der ID-Umstellung bei `Test-8` schloss das Skript mit *Abbrechen*.
- **Mitläufer:** Bei der Kontrolle vor und nach jedem Block und einmal je Minute lief kein anderer Bau- oder Testlauf. Die ersten Release-Läufe liefen neben fremden Builds; sie sind verworfen und wiederholt.

**Vergleich im Release-Build**, *Gesamt vom Aufruf bis zum Bild*; vor M26 ohne die JSON-Messung des Profils, die es heute nicht mehr gibt:

| Projekt | Öffnen vorher | Öffnen nachher | Wand vorher | Wand nachher | Folgeaufrufe nach der Wand |
| --- | --- | --- | --- | --- | --- |
| `Test-8` | 104,9 s | **40,6 s** | 66,9 s | **2,2 s** | 14,4 → 0,5 s |
| 1000 | 61,1 s | **21,8 s** | 38,4 s | **1,2 s** | 10,3 → 0,3 s |
| 2500 | 539,2 s | **58,0 s** | nicht gemessen | **3,6 s** | – |
| 5000 | über 180 s | **126,1 s** | nicht gemessen | **7,7 s** | – |

#### `Test-8` nach M26

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 3 von 3 ganz gemessen | 2 von 2 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 4,2 s (4,2 s – 9,4 s) · 1× | 7,4 s (4,1 s – 10,6 s) · 1× |
| t1 Prüfen | 117 ms (85 ms – 125 ms) · 1× | 131 ms (109 ms – 152 ms) · 1× |
| t2 Ableiten | 155 ms (117 ms – 173 ms) · 1× | 185 ms (159 ms – 211 ms) · 1× |
| t3 OCCT | 33,1 s (29,6 s – 35,4 s) · 1241× | 36,6 s (30,5 s – 42,7 s) · 1241× |
| t4 `ProjectState` bauen | 32 ms (30 ms – 40 ms) · 1× | 61 ms (51 ms – 71 ms) · 1× |
| Übriges im Backend | 637 ms (615 ms – 673 ms) | 679 ms (611 ms – 747 ms) |
| Backend gesamt | 39,9 s (38,3 s – 40,5 s) | 45,0 s (42,1 s – 47,9 s) |
| t5 + t6 JSON, IPC und Parsen | 205 ms (194 ms – 245 ms) | 795 ms (641 ms – 949 ms) |
| davon t5 JSON serialisieren | 49 ms (47 ms – 59 ms) · 1× | 637 ms (501 ms – 773 ms) · 1× |
| t7 `setScene` 3D (erst im Tab 3D) | 221 ms (202 ms – 223 ms) · 1× | 262 ms (217 ms – 308 ms) · 1× |
| t8 `setScene` Grundriss | 67 ms (50 ms – 68 ms) · 1× | 62 ms (53 ms – 71 ms) · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 614 ms (456 ms – 654 ms) | 639 ms (515 ms – 764 ms) |
| Gesamt vom Aufruf bis zum Bild | 40,6 s (39,2 s – 41,5 s) | 46,5 s (43,3 s – 49,7 s) |
| Folgeaufrufe im Backend danach | 1,1 s (883 ms – 1,1 s) · 48× | 1,1 s (1,0 s – 1,1 s) · 48× |
| Größe der Antwort | 12,6 MB (12,6 MB – 12,6 MB) | 12,6 MB (12,6 MB – 12,6 MB) |
| **Wand anlegen** |  |  |
| t1 Laden | 304 ms (222 ms – 310 ms) · 1× | 284 ms (250 ms – 318 ms) · 1× |
| t1 Prüfen | 82 ms (79 ms – 82 ms) · 1× | 98 ms (97 ms – 98 ms) · 1× |
| t2 Ableiten | 116 ms (109 ms – 125 ms) · 1× | 136 ms (135 ms – 137 ms) · 1× |
| t3 OCCT | 574 ms (463 ms – 690 ms) · 9× | 552 ms (471 ms – 634 ms) · 9× |
| t4 `ProjectState` bauen | 28 ms (26 ms – 34 ms) · 1× | 54 ms (49 ms – 60 ms) · 1× |
| Übriges im Backend | 74 ms (68 ms – 78 ms) | 93 ms (82 ms – 105 ms) |
| Backend gesamt | 1,2 s (967 ms – 1,3 s) | 1,2 s (1,1 s – 1,4 s) |
| t5 + t6 JSON, IPC und Parsen | 201 ms (192 ms – 228 ms) | 684 ms (676 ms – 693 ms) |
| davon t5 JSON serialisieren | 49 ms (46 ms – 61 ms) · 1× | 526 ms (505 ms – 547 ms) · 1× |
| t8 `setScene` Grundriss | 81 ms (65 ms – 83 ms) · 1× | 72 ms (61 ms – 84 ms) · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 662 ms (522 ms – 687 ms) | 671 ms (554 ms – 787 ms) |
| Gesamt vom Aufruf bis zum Bild | 2,2 s (1,7 s – 2,3 s) | 2,6 s (2,4 s – 2,9 s) |
| Folgeaufrufe im Backend danach | 547 ms (436 ms – 587 ms) · 31× | 512 ms (456 ms – 568 ms) · 31× |
| Größe der Antwort | 12,6 MB (12,6 MB – 12,6 MB) | 12,6 MB (12,6 MB – 12,6 MB) |

#### 1000 Elemente (erzeugt) nach M26

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 3 von 3 ganz gemessen | 2 von 2 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 2,8 s (2,7 s – 6,9 s) · 1× | 5,6 s (3,1 s – 8,1 s) · 1× |
| t1 Prüfen | 68 ms (62 ms – 74 ms) · 1× | 101 ms (98 ms – 104 ms) · 1× |
| t2 Ableiten | 89 ms (77 ms – 92 ms) · 1× | 117 ms (109 ms – 125 ms) · 1× |
| t3 OCCT | 18,0 s (17,8 s – 18,3 s) · 1000× | 21,3 s (20,9 s – 21,6 s) · 1000× |
| t4 `ProjectState` bauen | 27 ms (26 ms – 30 ms) · 1× | 51 ms (51 ms – 51 ms) · 1× |
| Übriges im Backend | 77 ms (76 ms – 77 ms) | 103 ms (102 ms – 104 ms) |
| Backend gesamt | 21,1 s (20,9 s – 25,4 s) | 27,2 s (25,1 s – 29,3 s) |
| t5 + t6 JSON, IPC und Parsen | 157 ms (153 ms – 158 ms) | 661 ms (646 ms – 675 ms) |
| davon t5 JSON serialisieren | 41 ms (40 ms – 44 ms) · 1× | 534 ms (527 ms – 541 ms) · 1× |
| t7 `setScene` 3D (erst im Tab 3D) | 171 ms (171 ms – 174 ms) · 1× | 209 ms (189 ms – 230 ms) · 1× |
| t8 `setScene` Grundriss | 61 ms (60 ms – 65 ms) · 1× | 69 ms (60 ms – 78 ms) · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 537 ms (496 ms – 538 ms) | 593 ms (573 ms – 614 ms) |
| Gesamt vom Aufruf bis zum Bild | 21,8 s (21,6 s – 26,2 s) | 28,5 s (26,5 s – 30,6 s) |
| Folgeaufrufe im Backend danach | 526 ms (460 ms – 579 ms) · 48× | 605 ms (599 ms – 612 ms) · 48× |
| Größe der Antwort | 9,4 MB (9,4 MB – 9,4 MB) | 9,4 MB (9,4 MB – 9,4 MB) |
| **Wand anlegen** |  |  |
| t1 Laden | 220 ms (216 ms – 257 ms) · 1× | 287 ms (281 ms – 294 ms) · 1× |
| t1 Prüfen | 58 ms (56 ms – 69 ms) · 1× | 98 ms (97 ms – 98 ms) · 1× |
| t2 Ableiten | 74 ms (73 ms – 76 ms) · 1× | 111 ms (110 ms – 113 ms) · 1× |
| t3 OCCT | 7,4 ms (7,4 ms – 7,8 ms) · 2× | 11 ms (10 ms – 11 ms) · 2× |
| t4 `ProjectState` bauen | 23 ms (22 ms – 31 ms) · 1× | 55 ms (53 ms – 57 ms) · 1× |
| Übriges im Backend | 56 ms (53 ms – 58 ms) | 81 ms (75 ms – 86 ms) |
| Backend gesamt | 449 ms (431 ms – 484 ms) | 643 ms (631 ms – 655 ms) |
| t5 + t6 JSON, IPC und Parsen | 137 ms (136 ms – 175 ms) | 612 ms (562 ms – 662 ms) |
| davon t5 JSON serialisieren | 36 ms (36 ms – 47 ms) · 1× | 497 ms (458 ms – 535 ms) · 1× |
| t8 `setScene` Grundriss | 59 ms (52 ms – 71 ms) · 1× | 65 ms (58 ms – 72 ms) · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 570 ms (517 ms – 646 ms) | 588 ms (539 ms – 637 ms) |
| Gesamt vom Aufruf bis zum Bild | 1,2 s (1,2 s – 1,4 s) | 1,9 s (1,8 s – 2,0 s) |
| Folgeaufrufe im Backend danach | 263 ms (231 ms – 280 ms) · 31× | 282 ms (250 ms – 315 ms) · 31/29× |
| Größe der Antwort | 9,4 MB (9,4 MB – 9,4 MB) | 9,4 MB (9,4 MB – 9,4 MB) |

#### 2500 Elemente (erzeugt) nach M26

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 2 von 2 ganz gemessen | 1 von 1 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 14,0 s (11,5 s – 16,5 s) · 1× | 17,8 s · 1× |
| t1 Prüfen | 292 ms (249 ms – 335 ms) · 1× | 289 ms · 1× |
| t2 Ableiten | 365 ms (305 ms – 425 ms) · 1× | 353 ms · 1× |
| t3 OCCT | 41,7 s (38,4 s – 45,0 s) · 2500× | 39,9 s · 2500× |
| t4 `ProjectState` bauen | 71 ms (58 ms – 85 ms) · 1× | 113 ms · 1× |
| Übriges im Backend | 80 ms (75 ms – 85 ms) | 106 ms |
| Backend gesamt | 56,6 s (55,6 s – 57,5 s) | 58,6 s |
| t5 + t6 JSON, IPC und Parsen | 390 ms (344 ms – 436 ms) | 1,3 s |
| davon t5 JSON serialisieren | 97 ms (85 ms – 109 ms) · 1× | 1,0 s · 1× |
| t7 `setScene` 3D (erst im Tab 3D) | 447 ms (371 ms – 523 ms) · 1× | 399 ms · 1× |
| t8 `setScene` Grundriss | 109 ms (92 ms – 126 ms) · 1× | 110 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 922 ms (712 ms – 1,1 s) | 942 ms |
| Gesamt vom Aufruf bis zum Bild | 58,0 s (56,8 s – 59,2 s) | 60,9 s |
| Folgeaufrufe im Backend danach | 869 ms (659 ms – 1,1 s) · 48× | 1,1 s · 48× |
| Größe der Antwort | 23,6 MB (23,6 MB – 23,6 MB) | 23,6 MB |
| **Wand anlegen** |  |  |
| t1 Laden | 665 ms (496 ms – 835 ms) · 1× | 621 ms · 1× |
| t1 Prüfen | 293 ms (233 ms – 353 ms) · 1× | 286 ms · 1× |
| t2 Ableiten | 376 ms (290 ms – 461 ms) · 1× | 342 ms · 1× |
| t3 OCCT | 467 ms (371 ms – 562 ms) · 24× | 382 ms · 24× |
| t4 `ProjectState` bauen | 56 ms (56 ms – 57 ms) · 1× | 101 ms · 1× |
| Übriges im Backend | 107 ms (102 ms – 112 ms) | 140 ms |
| Backend gesamt | 2,0 s (1,5 s – 2,4 s) | 1,9 s |
| t5 + t6 JSON, IPC und Parsen | 328 ms (323 ms – 332 ms) | 1,2 s |
| davon t5 JSON serialisieren | 87 ms (86 ms – 88 ms) · 1× | 963 ms · 1× |
| t8 `setScene` Grundriss | 166 ms (133 ms – 199 ms) · 1× | 157 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 1,1 s (953 ms – 1,2 s) | 1,1 s |
| Gesamt vom Aufruf bis zum Bild | 3,6 s (3,0 s – 4,2 s) | 4,3 s |
| Folgeaufrufe im Backend danach | 354 ms (293 ms – 416 ms) · 31× | 353 ms · 31× |
| Größe der Antwort | 23,6 MB (23,6 MB – 23,6 MB) | 23,6 MB |

#### 5000 Elemente (erzeugt) nach M26

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 2 von 2 ganz gemessen | 1 von 1 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 31,3 s (28,6 s – 34,1 s) · 1× | 35,0 s · 1× |
| t1 Prüfen | 1,4 s (1,4 s – 1,4 s) · 1× | 1,9 s · 1× |
| t2 Ableiten | 1,6 s (1,5 s – 1,6 s) · 1× | 2,0 s · 1× |
| t3 OCCT | 88,9 s (87,2 s – 90,6 s) · 5000× | 106,5 s · 5000× |
| t4 `ProjectState` bauen | 145 ms (129 ms – 160 ms) · 1× | 275 ms · 1× |
| Übriges im Backend | 101 ms (101 ms – 101 ms) | 165 ms |
| Backend gesamt | 123,5 s (118,9 s – 128,0 s) | 145,9 s |
| t5 + t6 JSON, IPC und Parsen | 697 ms (695 ms – 700 ms) | 3,1 s |
| davon t5 JSON serialisieren | 183 ms (182 ms – 183 ms) · 1× | 2,5 s · 1× |
| t7 `setScene` 3D (erst im Tab 3D) | 883 ms (830 ms – 936 ms) · 1× | 1,1 s · 1× |
| t8 `setScene` Grundriss | 197 ms (196 ms – 198 ms) · 1× | 207 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 1,8 s (1,7 s – 1,9 s) | 1,9 s |
| Gesamt vom Aufruf bis zum Bild | 126,1 s (121,5 s – 130,8 s) | 151,0 s |
| Folgeaufrufe im Backend danach | 2,1 s (1,9 s – 2,2 s) · 48× | 2,0 s · 48× |
| Größe der Antwort | 47,5 MB (47,5 MB – 47,5 MB) | 47,5 MB |
| **Wand anlegen** |  |  |
| t1 Laden | 1,3 s (1,1 s – 1,4 s) · 1× | 1,3 s · 1× |
| t1 Prüfen | 981 ms (890 ms – 1,1 s) · 1× | 1,2 s · 1× |
| t2 Ableiten | 1,2 s (1,1 s – 1,3 s) · 1× | 1,9 s · 1× |
| t3 OCCT | 341 ms (316 ms – 366 ms) · 22× | 384 ms · 22× |
| t4 `ProjectState` bauen | 121 ms (120 ms – 122 ms) · 1× | 233 ms · 1× |
| Übriges im Backend | 198 ms (186 ms – 209 ms) | 301 ms |
| Backend gesamt | 4,1 s (3,8 s – 4,4 s) | 5,3 s |
| t5 + t6 JSON, IPC und Parsen | 863 ms (820 ms – 906 ms) | 2,9 s |
| davon t5 JSON serialisieren | 177 ms (175 ms – 180 ms) · 1× | 2,1 s · 1× |
| t8 `setScene` Grundriss | 334 ms (297 ms – 372 ms) · 1× | 376 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 2,4 s (2,2 s – 2,7 s) | 2,7 s |
| Gesamt vom Aufruf bis zum Bild | 7,7 s (7,1 s – 8,3 s) | 11,2 s |
| Folgeaufrufe im Backend danach | 596 ms (553 ms – 640 ms) · 31× | 673 ms · 31× |
| Größe der Antwort | 47,5 MB (47,5 MB – 47,5 MB) | 47,5 MB |

- t5 + t6: Zeit vom Aufruf bis zur gelesenen Antwort ohne *Backend gesamt*. Darin stecken das Serialisieren der Antwort (*davon t5*), die Übertragung, das Parsen und eine Wartezeit in der Schlange des Backends. Vor M26 stand die Zeit der JSON-Messung in einer eigenen Zeile und kam in *Gesamt* dazu; die übrigen Zeilen sind vergleichbar.
- Die anderen Stufen sind wie vor M26 definiert.

**Was die Zahlen zeigen**

- **Eine Wand anlegen** dauert bei `Test-8` noch ein Dreißigstel der Zeit.
- **Das Fenster bleibt beim Öffnen bedienbar:** eigener Lauf mit `Test-8` im Release-Build, neben zwei fremden Builds (Öffnen deshalb 80 s). In dieser Zeit wurde das Fenster 38-mal maximiert und wiederhergestellt, im Median in je 0,2 s, höchstens 1,1 s. Es zeichnete rund 10 900 Bilder; zehn Pausen waren länger als 0,1 s, die längste 1,0 s. Der Balken zählte bis zum Ende.
- **Ableiten (t2)** war der größte Posten und fällt beim Öffnen von 63 s auf 0,2 s (`Test-8`) und von 461 s auf 0,4 s (2500). **Prüfen** fällt von 4,2 auf 0,1 s, weil es einmal statt dreimal läuft und nichts mehr linear sucht.
- **Beim Öffnen bleiben OCCT und Laden:** im Release-Build zusammen 93 bis 99 % der Zeit im Backend (OCCT 72 bis 85 %, Laden 11 bis 25 %). OCCT wächst ungefähr mit dem Projekt (5-mal so viele Elemente: 4,9-fach), Laden stärker (11-fach). Dafür ist M28 da ([Abschnitt 5](#5-stufe-3-gestaffeltes-laden-parallelität-disk-cache)).
- **Laden** schwankt stark: Der erste Lauf eines Projekts liest die Dateien von der Platte (`Test-8` 9,4 s), die weiteren aus dem Cache des Betriebssystems (4,2 s).
- **OCCT ist beim Öffnen nicht schneller geworden**, eher etwas langsamer: 1000 Elemente 16,5 → 18,0 s, `Test-8` 30,8 → 33,1 s, 2500 38,6 → 41,7 s, bei gleich vielen Körpern. Eine Änderung an der Rechnung selbst gab es nicht; die Ursache ist nicht untersucht.
- **Zeichnen (t9) ist nach der Wand etwas langsamer als vorher:** `Test-8` 512 → 662 ms (522 bis 687 ms), 1000 Elemente 494 → 570 ms (517 bis 646 ms); beim Öffnen von 2500 Elementen 793 → 922 ms (712 ms bis 1,1 s, vorher nur ein Lauf). Auch OCCT nach der Wand liegt bei `Test-8` höher, 474 → 574 ms (463 bis 690 ms). Die Ursache ist nicht untersucht; *Gesamt* sinkt trotzdem auf ein Dreißigstel.
- **Nach der Wand** braucht bei 5000 Elementen das Backend am längsten (4,1 s von 7,7 s, davon Laden, Prüfen und Ableiten zusammen 3,5 s), dann React und Zeichnen mit 2,4 s und Übertragen und Parsen mit 0,9 s bei 47,5 MB Antwort. Das ist das Thema von M27 (nur Änderungen übertragen).
- **Debug-Build:** `Test-8` öffnet in 46,5 statt 202,9 s, auch weil die rechnenden Crates dort jetzt optimiert sind ([3.1](#31-optimierter-build)).
- **Nach der Messung behoben:** Prüfen und Ableiten wuchsen von 2500 auf 5000 Elemente auf das 4- bis 5-Fache, weil jede Tür und jedes Fenster mit `slabTop` die Umrisse aller Decken des Geschosses las. Jetzt sucht der Index nur in der Nähe ([3.3](#33-index-statt-linearer-suche-im-kernel)). Im Kernel allein, im Dev-Build (`opt-level = 2`) und ohne die App gemessen, 5000 Elemente: Prüfen 1,4 → 0,27 s, Ableiten 1,9 → 0,41 s; bei 2500: 0,32 → 0,14 s und 0,39 → 0,20 s. Die Tabellen oben zeigen den Stand davor.

### Vor M26 (29.12.2026)

- **Rechner:** AMD Ryzen 7 4800H, 16 Threads, 15 GB RAM, Windows 11 Pro (10.0.26300, x64).
- **Stand der App:** Commit `b8cb332b` (mit Profil und Generator, vor jeder Optimierung).
- **Läufe:** Median, in Klammern die Spanne; ohne Klammer ein Lauf. 1000: Release 3, Debug 1. `Test-8`: Öffnen Release 5, Debug 2; Tab *3D* und Wand Release 2, Debug 1.² 2500 und 5000: je 1 Lauf, nur Öffnen; Zeitlimit 600 s für 2500 Release, sonst 180 s.
- **Mitläufer:** Bei der Kontrolle vor und nach jedem Block und einmal je Minute lief kein anderer Bau- oder Testlauf.

¹ Wie ausgeliefert optimiert; nur das Crate `formwerk-desktop` hat `debug-assertions`, damit es die Test-Variablen liest (`overflow-checks` aus).

² `Test-8` hat Working Changes auf einem Branch aus der Zeit vor dem ID-System. Die App fragt deshalb nach dem Öffnen, ob sie ihn umstellen soll. Das Skript schließt den Dialog mit *Abbrechen*; der Branch bleibt im alten Format. In den ersten vier Läufen kannte es ihn noch nicht und kam nur bis zum Ende des Öffnens (44 statt 52 Folgeaufrufe, weil die Schritte danach fehlen). Zusätzliche Folgeaufrufe bringt der Dialog nicht. Anders als bei den erzeugten Projekten sind die Working Changes hier nicht leer. Ob die Umstellung anderer Branches in *Übriges im Backend* steckt, trennt das Profil nicht.

#### `Test-8`

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 2 von 5 ganz gemessen; 3× nur Öffnen (Dialog)² | 1 von 2 ganz gemessen; 1× nur Öffnen (Dialog)² |
| **Öffnen** |  |  |
| t1 Laden | 4,2 s (4,1 s – 9,9 s) · 3× | 6,2 s (4,6 s – 7,8 s) · 3× |
| t1 Prüfen | 4,2 s (3,8 s – 4,4 s) · 3× | 11,0 s (10,9 s – 11,0 s) · 3× |
| t2 Ableiten | 63,0 s (60,3 s – 68,2 s) · 6× | 141,1 s (140,5 s – 141,8 s) · 6× |
| t3 OCCT | 30,8 s (28,0 s – 31,4 s) · 1241× | 41,0 s (40,6 s – 41,4 s) · 1241× |
| t4 `ProjectState` bauen | 29 ms (28 ms – 29 ms) · 1× | 101 ms (99 ms – 103 ms) · 1× |
| Übriges im Backend | 799 ms (775 ms – 977 ms) | 1,2 s (1,1 s – 1,4 s) |
| Backend gesamt | 104,1 s (102,6 s – 108,8 s) | 200,7 s (197,8 s – 203,5 s) |
| JSON-Messung des Profils (zusätzlich) | 42 ms (40 ms – 44 ms) · 1× | 787 ms (785 ms – 789 ms) · 1× |
| t5 + t6 JSON, IPC und Parsen (nicht trennbar) | 189 ms (181 ms – 229 ms) | 927 ms (925 ms – 929 ms) |
| t7 `setScene` 3D (erst im Tab 3D) | 217 ms (207 ms – 227 ms) · 1× · 2 von 5 Läufen | 207 ms · 1× · 1 von 2 Läufen |
| t8 `setScene` Grundriss | 58 ms (50 ms – 68 ms) · 1× | 51 ms (51 ms – 51 ms) · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 573 ms (455 ms – 665 ms) | 436 ms (430 ms – 441 ms) |
| Gesamt vom Aufruf bis zum Bild | 104,9 s (103,3 s – 109,8 s) | 202,9 s (200,0 s – 205,7 s) |
| Folgeaufrufe im Backend danach | 14,9 s (14,0 s – 15,6 s) · 44/52× | 37,4 s (37,2 s – 37,7 s) · 44/52× |
| Größe der Antwort | 12,6 MB (12,6 MB – 12,6 MB) | 12,6 MB (12,6 MB – 12,6 MB) |
| **Wand anlegen** |  |  |
| t1 Laden | 522 ms (454 ms – 589 ms) · 2× · 2 von 5 Läufen | 655 ms · 2× · 1 von 2 Läufen |
| t1 Prüfen | 2,7 s (2,6 s – 2,8 s) · 2× · 2 von 5 Läufen | 7,3 s · 2× · 1 von 2 Läufen |
| t2 Ableiten | 62,1 s (60,5 s – 63,7 s) · 6× · 2 von 5 Läufen | 140,5 s · 6× · 1 von 2 Läufen |
| t3 OCCT | 474 ms (460 ms – 488 ms) · 9× · 2 von 5 Läufen | 673 ms · 9× · 1 von 2 Läufen |
| t4 `ProjectState` bauen | 28 ms (27 ms – 28 ms) · 1× · 2 von 5 Läufen | 98 ms · 1× · 1 von 2 Läufen |
| Übriges im Backend | 226 ms (223 ms – 229 ms) · 2 von 5 Läufen | 481 ms · 1 von 2 Läufen |
| Backend gesamt | 66,0 s (64,2 s – 67,8 s) · 2 von 5 Läufen | 149,7 s · 1 von 2 Läufen |
| JSON-Messung des Profils (zusätzlich) | 41 ms (40 ms – 42 ms) · 1× · 2 von 5 Läufen | 789 ms · 1× · 1 von 2 Läufen |
| t5 + t6 JSON, IPC und Parsen (nicht trennbar) | 210 ms (204 ms – 217 ms) · 2 von 5 Läufen | 962 ms · 1 von 2 Läufen |
| t8 `setScene` Grundriss | 87 ms (80 ms – 94 ms) · 1× · 2 von 5 Läufen | 79 ms · 1× · 1 von 2 Läufen |
| t9 React, Layout und Zeichnen (nicht trennbar) | 512 ms (469 ms – 555 ms) · 2 von 5 Läufen | 458 ms · 1 von 2 Läufen |
| Gesamt vom Aufruf bis zum Bild | 66,9 s (65,0 s – 68,7 s) · 2 von 5 Läufen | 151,9 s · 1 von 2 Läufen |
| Folgeaufrufe im Backend danach | 14,4 s (13,8 s – 15,0 s) · 35× · 2 von 5 Läufen | 37,4 s · 35× · 1 von 2 Läufen |
| Größe der Antwort | 12,6 MB (12,6 MB – 12,6 MB) · 2 von 5 Läufen | 12,6 MB · 1 von 2 Läufen |

#### 1000 Elemente (erzeugt)

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 3 von 3 ganz gemessen | 1 von 1 ganz gemessen |
| **Öffnen** |  |  |
| t1 Laden | 6,1 s (5,1 s – 6,1 s) · 3× | 7,0 s · 3× |
| t1 Prüfen | 2,7 s (2,6 s – 3,4 s) · 3× | 8,2 s · 3× |
| t2 Ableiten | 34,8 s (34,5 s – 36,0 s) · 6× | 83,1 s · 6× |
| t3 OCCT | 16,5 s (16,1 s – 16,5 s) · 1000× | 26,5 s · 1000× |
| t4 `ProjectState` bauen | 25 ms (25 ms – 25 ms) · 1× | 123 ms · 1× |
| Übriges im Backend | 249 ms (247 ms – 308 ms) | 640 ms |
| Backend gesamt | 60,3 s (58,6 s – 62,2 s) | 125,6 s |
| JSON-Messung des Profils (zusätzlich) | 34 ms (32 ms – 35 ms) · 1× | 770 ms · 1× |
| t5 + t6 JSON, IPC und Parsen (nicht trennbar) | 146 ms (146 ms – 147 ms) | 918 ms |
| t7 `setScene` 3D (erst im Tab 3D) | 182 ms (176 ms – 225 ms) · 1× | 246 ms · 1× |
| t8 `setScene` Grundriss | 64 ms (54 ms – 64 ms) · 1× | 65 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 557 ms (540 ms – 559 ms) | 569 ms |
| Gesamt vom Aufruf bis zum Bild | 61,1 s (59,4 s – 63,0 s) | 127,9 s |
| Folgeaufrufe im Backend danach | 20,7 s (19,1 s – 21,9 s) · 52× | 40,1 s · 52× |
| Größe der Antwort | 9,4 MB (9,4 MB – 9,4 MB) | 9,4 MB |
| **Wand anlegen** |  |  |
| t1 Laden | 471 ms (440 ms – 499 ms) · 2× | 699 ms · 2× |
| t1 Prüfen | 1,8 s (1,8 s – 2,0 s) · 2× | 5,2 s · 2× |
| t2 Ableiten | 35,1 s (34,9 s – 35,9 s) · 6× | 86,0 s · 6× |
| t3 OCCT | 7,7 ms (7,3 ms – 10 ms) · 2× | 14 ms · 2× |
| t4 `ProjectState` bauen | 26 ms (25 ms – 29 ms) · 1× | 128 ms · 1× |
| Übriges im Backend | 152 ms (150 ms – 181 ms) | 393 ms |
| Backend gesamt | 37,6 s (37,4 s – 38,7 s) | 92,4 s |
| JSON-Messung des Profils (zusätzlich) | 32 ms (31 ms – 33 ms) · 1× | 772 ms · 1× |
| t5 + t6 JSON, IPC und Parsen (nicht trennbar) | 172 ms (160 ms – 173 ms) | 754 ms |
| t8 `setScene` Grundriss | 76 ms (75 ms – 86 ms) · 1× | 79 ms · 1× |
| t9 React, Layout und Zeichnen (nicht trennbar) | 494 ms (490 ms – 525 ms) | 537 ms |
| Gesamt vom Aufruf bis zum Bild | 38,4 s (38,1 s – 39,5 s) | 94,5 s |
| Folgeaufrufe im Backend danach | 10,3 s (10,3 s – 10,6 s) · 35× | 29,3 s · 35× |
| Größe der Antwort | 9,4 MB (9,4 MB – 9,4 MB) | 9,4 MB |

#### 2500 Elemente (erzeugt)

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 0 von 1 ganz gemessen; 1× Zeitlimit von 600 s in den Folgeaufrufen beim Öffnen | 0 von 1 ganz gemessen; 1× Zeitlimit von 180 s beim Öffnen |
| **Öffnen** |  |  |
| t1 Laden | 18,3 s · 3× | fehlt |
| t1 Prüfen | 18,6 s · 3× | fehlt |
| t2 Ableiten | 461,5 s · 6× | fehlt |
| t3 OCCT | 38,6 s · 2500× | fehlt |
| t4 `ProjectState` bauen | 61 ms · 1× | fehlt |
| Übriges im Backend | 824 ms | fehlt |
| Backend gesamt | 537,9 s | fehlt |
| JSON-Messung des Profils (zusätzlich) | 81 ms · 1× | fehlt |
| t5 + t6 JSON, IPC und Parsen (nicht trennbar) | 408 ms | fehlt |
| t7 `setScene` 3D (erst im Tab 3D) | fehlt | fehlt |
| t8 `setScene` Grundriss | 102 ms · 1× | fehlt |
| t9 React, Layout und Zeichnen (nicht trennbar) | 793 ms | fehlt |
| Gesamt vom Aufruf bis zum Bild | 539,3 s | fehlt |
| Folgeaufrufe im Backend danach | fehlt | fehlt |
| Größe der Antwort | 23,6 MB | fehlt |
| **Wand anlegen** (alle Stufen) | fehlt | fehlt |

#### 5000 Elemente (erzeugt)

| Stufe | Release¹ | Debug |
| --- | --- | --- |
| Ergebnis | 0 von 1 ganz gemessen; 1× Zeitlimit von 180 s beim Öffnen | 0 von 1 ganz gemessen; 1× Zeitlimit von 180 s beim Öffnen |
| **Öffnen** (alle Stufen) | fehlt | fehlt |
| **Wand anlegen** (alle Stufen) | fehlt | fehlt |

- „fehlt“: Der Lauf hat dafür keinen Wert hinterlassen. „n×“: so oft lief die Stufe.
- t5 + t6: Zeit vom Aufruf bis zur gelesenen Antwort ohne *Backend gesamt* und ohne die JSON-Messung. Darin stecken das Serialisieren durch Tauri, die Übertragung und das Parsen. Die JSON-Messung serialisiert die Antwort nur für das Profil ein zweites Mal; sie ist in *Gesamt* enthalten.
- t7 läuft beim Öffnen nicht, sondern erst, wenn der Tab *3D* gezeigt wird; er zählt nicht zu *Gesamt*.
- t9: vom Ende des Parsens bis nach dem ersten Bild mit dem Grundriss, ohne `setScene`; das Zeichnen auf der GPU danach ist nicht enthalten.
- *Folgeaufrufe*: was die Oberfläche danach vom Backend verlangt (z. B. Working Changes); beim Öffnen bis zum Anlegen der Wand.

**Größte Folgeaufrufe**, Summe je Schritt im Release-Build (Debug), Median:

| Projekt | Schritt | `working_changes` (2×) | `component_list` (4×) |
| --- | --- | --- | --- |
| `Test-8` | Öffnen | 6,2 s (15,7 s) | 7,9 s (21,1 s) |
| `Test-8` | Wand anlegen | 5,9 s (15,6 s) | 8,1 s (21,2 s) |
| 1000 | Öffnen | 14,9 s (23,4 s) | 5,6 s (16,2 s) |
| 1000 | Wand anlegen | 4,7 s (12,8 s) | 5,5 s (16,0 s) |

**Was die Zahlen zeigen**

- **Ableiten (t2) kostet am meisten:** im Release-Build beim Öffnen 58 % der Zeit im Backend bei 1000 Elementen, 60 % bei `Test-8` und 86 % bei 2500; beim Anlegen einer Wand 93 % (1000) und 94 % (`Test-8`).
- **Es wächst weit stärker als das Projekt:** Von 1000 auf 2500 Elemente dauert t2 beim Öffnen 13-mal so lang, Prüfen 7-mal, Laden 3-mal, OCCT 2,3-mal.
- **OCCT (t3) ist beim Öffnen der zweite Posten** (1000: 27 %, `Test-8`: 30 %), bei einer Änderung unter 0,5 s, weil die Meshes aus dem Cache kommen.
- **Laden und Prüfen (t1)** laufen beim Öffnen je dreimal, bei einer Änderung je zweimal, zusammen 8 bis 15 % des Öffnens bei 1000 und `Test-8`.
- **Übertragen, Parsen und Zeichnen (t5–t9)** bleiben im Release-Build zusammen unter 1,5 s, auch bei 2500 Elementen und 23,6 MB Antwort.
- **Nach jedem Schritt** hält die Oberfläche das Backend mit Folgeaufrufen weiter beschäftigt, im Release-Build 10 bis 21 s. Fast alles davon sind `working_changes` und `component_list`. `component_list` leitet die Mengen aller Bauteile bei jedem Aufruf neu ab; diese Zeit steht in keiner Stufe des Profils.
- **5000 Elemente** öffnen in keinem Build innerhalb von 180 s, 2500 im Debug-Build ebenfalls nicht. Wie lange sie brauchen, ist nicht gemessen.
