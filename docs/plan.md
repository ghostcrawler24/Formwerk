# Plan: Formwerk MVP

**Stand:** 26.11.2026 (Performance als M26–M30 eingeplant; zuvor 23.11.2026: Reihenfolge, Abhängigkeiten und neue Meilensteine nach der Prüfung von Doku und Plan neu geplant)

Dieser Plan teilt das [MVP](../Documentation/mvp.md) in **Meilensteine**. Jeder Meilenstein wird mit `/to-spec` zu genau einem **Spec-Issue** und mit `/to-tickets` zu Tickets mit Blocking-Kanten. Der Plan legt Reihenfolge, Umfang, Abhängigkeiten und Termine fest. **Was** gebaut wird, steht in [`Documentation/`](../Documentation/Documentation-README.md); bei Widersprüchen gilt die Dokumentation. Fachbegriffe: [`GLOSSARY.md`](../GLOSSARY.md).

## Vor dem Start

Einmal pro Rechner, bevor M0 beginnt:

- [x] Git, Node, Rust (rustup), GitHub CLI `gh`, VS 2022 Build Tools mit C++ installiert (16.10.2026)
- [x] **Bei GitHub anmelden (16.10.2026):** im Prompt von Claude Code `! gh auth login` eingeben (das `!` führt den Befehl direkt im Terminal aus), dann *GitHub.com* → *HTTPS* → *Login with a web browser* wählen und den angezeigten Code im Browser bestätigen. Prüfen mit `! gh auth status`.
- [ ] **CMake und Ninja in den PATH (ab P1):** Das Crate `geometry-occt` baut OpenCascade beim ersten Build aus dem Quellcode und braucht dafür CMake und Ninja im PATH. Beide liegen in den VS 2022 Build Tools, Cargo findet sie dort aber nicht von selbst. Einmal in PowerShell ausführen, danach Terminal, VS Code und Claude Code neu starten:
  ```powershell
  $cm = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake'
  $user = [Environment]::GetEnvironmentVariable('Path', 'User')
  [Environment]::SetEnvironmentVariable('Path', "$user;$cm\CMake\bin;$cm\Ninja", 'User')
  ```
  Prüfen mit `cmake --version` und `ninja --version`. Eine eigene Installation von CMake (auch 4.x) und Ninja geht ebenso; Generator und CMake-Richtlinie setzt `.cargo/config.toml`.
  **Der erste Build dauert rund 45 Minuten:** Der erste `cargo build` oder `cargo test --workspace` kompiliert OpenCascade 7.8 (rund 5.400 Dateien; gemessen am 16.10.2026 mit `-j 8` auf 8 Kernen/16 Threads und 16 GB RAM: 34,5 Minuten OpenCascade, rund 4 Minuten Bindings und Crates; ein kalter `cargo test --workspace --no-run` in einem Lauf am 17.10.2026: 46,5 Minuten ohne Ruhezustand). Danach dauert ein Build nach einer Änderung in `geometry-occt` Sekunden; der erste `cargo build --release` braucht noch einmal rund 5 Minuten (OpenCascade wird nur geprüft, die Bindings neu kompiliert). Jeder Worktree mit eigenem `target/` und jedes `cargo clean` baut OpenCascade neu. Bei wenig freiem RAM mit `-j 8` oder `-j 4` bauen. Den Pfad zum `target/`-Ordner kurz halten (höchstens rund 110 Zeichen), sonst stoßen die Objektdateien von OpenCascade an die Pfadgrenze von Windows (260 Zeichen).

## Termine

| Termin | Was |
| --- | --- |
| bis 20.12.2026 | Feinschliff und Dokumentation; M17.1 Formwerk-Konto als Letztes, vor dem User Testing |
| nach Neujahr | Abgabe der BMA |

Der frühere Termin 31.10.2026 für alle Meilensteine und der Tagesplan dazu sind überholt. Die offenen Meilensteine haben keine Tagesdaten mehr, nur eine Reihenfolge. Jeder Meilenstein startet mit `/to-spec` und `/to-tickets`; parallele Meilensteine laufen in getrennten Sessions mit eigenem Worktree (siehe [Wegweiser](wegweiser.md)).

**Reihenfolge (neu geplant am 23.11.2026):**

1. **M9.3** ID-System und Git-Szenarien, als Allererstes vor allen anderen offenen Meilensteinen (fertig).
2. **M5.2** Nachbesserungen nach M5 und M5.1 und **M26** Performance: Messen und schnelle Gewinne, parallel (eingeplant am 26.11.2026, weil `Test-8` mit rund 500 Elementen die App beim Öffnen einfriert).
3. **M5.3** Struktur verbessern, vor M11 und vor den nächsten Werkzeugen, nach M5.2 und M26; daneben **M27** Performance: nur Änderungen übertragen und zeichnen, möglichst vor M24.
4. **M24** Views-Grundlage und **M7** Blöcke und Verschachtelung, parallel möglich.
5. **M11** Node-Ansicht und Freiform (Kern), danach **M11.1** und **M11.2**.
6. **2D-Strang** ab M24: **M13** → **M13.1** und **M29** (Performance 2D, nach M27) → **M25** → **M14**, parallel zu den Nodes oder danach.
7. Die übrigen Werkzeug-Meilensteine (M6, M12, M18, M19, M20, M21, M22, M15, M16) in der Reihenfolge ihrer Abhängigkeiten.
8. **M17** Installer, Signieren und Updates **früh**, sobald die GitHub-Abrechnung geklärt ist; unabhängig von den Punkten 2–7.
9. **M17.1** Formwerk-Konto **zuletzt**.

**M28** (erstes Öffnen schnell) und **M30** (Rendering skalieren) laufen nur, wenn die Messung nach M27 die [Abnahmekriterien](../Documentation/software-architektur/performance.md#10-abnahmekriterien) verfehlt; dann direkt nach M27, sonst nach Punkt 7.

M4 baut der Partner unabhängig von allen Meilensteinen; M23 (AI Harness) ist ebenfalls unabhängig.

## Rollen

| Wer | Was |
| --- | --- |
| **Pascal** | Alle Meilensteine außer den markierten |
| **Partner** | M4 UI-Grundanordnung, unabhängig von allen Meilensteinen (seit 21.10.2026), mit den weiteren Verbesserungen der Gestaltung; die Bedienung des Grundrisses aus seinem M4L-Branch ist in M4L übernommen; außerdem die BMA-Dokumentation außerhalb dieses Repos |

## Regeln

- **Ablauf pro Meilenstein:** Spec und Tickets entstehen **direkt vor dem Bauen**, damit sie sich auf den Code beziehen, den es dann gibt. Welche Skills wann: [Wegweiser](wegweiser.md).
- **Ein Meilenstein = ein Branch, ein Ticket = ein Commit mit Test.** Branch `m<x>-<slug>`, Commit `… (#n)`, am Ende PR nach `main`. Wer was claimt, welche Tickets parallel laufen können und wie man zwischen Branches wechselt: [`docs/agents/workflow.md`](agents/workflow.md).
- **Teststrategie:** [ADR 0001](adr/0001-teststrategie.md). Fachlogik über den Project Kernel mit Fixtures, UI gegen gemockten `BackendClient`, End-to-End nur für die „Fertig, wenn“-Demos.
- **Feldnamen** („Beim Bauen festzulegen“): Der Spec schlägt sie vor, du bestätigst sie, das Issue trägt sie in die Doku-Seite nach, die sie offen lässt.
- **ADRs:** `docs/adr/` bekommt nur neue Entscheidungen (Ergebnisse von P1 und P2, Entscheidungen aus Specs). Die Tabelle [Geänderte ADRs](../Documentation/mvp.md#geänderte-adrs) wird nicht nachgeschrieben; es gilt die Doku.
- **GitHub:** Pro Meilenstein ein GitHub Milestone `M0`…`M30`, `M3.1`…`M3.8`, `M5.1`…`M5.3`, `M9.1`…`M9.3`, `M11.1`, `M11.2`, `M13.1`, `M17.1`, `M4L`, `P1`, `P2`.
- **KI-Werkzeuge je Werkzeug** (Beschluss 22.11.2026): Jeder Meilenstein, der ein Werkzeug oder eine Bauteilart bringt, macht sie im selben Meilenstein auch für die KI voll nutzbar. Das gehört zum Werkzeug, nicht zu den Verbesserungen der KI:
  - **Nutzung:** Die KI legt das Bauteil über einen eigenen Befehl an (wie `CreateWall` für die Wand), mit allen Werten, die das Werkzeug in der UI setzt.
  - **Bearbeitung:** Die KI ändert Parameter und Geometrie über dieselben Befehle wie die UI (Verschieben, Umriss, Typ, Bezugsgeschoss …), im Approval Mode mit Vorschau wie bei der Wand.
  - **Erkennung:** Die Übersicht nennt das Bauteil mit Kennwerten und Lage (Koordinaten, Geschoss, Host), `read_component` und `select_by_criteria` finden es.
  - **Verständnis:** Begriffe, Regeln und Felder stehen in `describe_type` und der erzeugten `AGENTS.md`, mit einem Golden Test je Werkzeug (Projekt vorher, Befehl, Projekt nachher); dazu der Bezug zur Arbeits- und Modellumgebung (Geschoss, Host, Ebene, innen und aussen).
  - **Struktur bleibt:** Agent-Loop, Memory, Aufbau von Kontext und Übersicht, AI Change Set und der Ablauf der Testaufträge (Runner, Archiv, Kommentar) ändern sich dabei nicht. Sie gehören zum AI Harness (M23, Beschluss 02.11.2026). Geprüft wird mit Tests ohne Netz (vorgegebene Antwort des Modells; sie prüfen nur die Verdrahtung und zählen nicht als KI-Test), mit dem Testauftrag des Meilensteins (Regel unten) und von Pascal im echten Fenster.
- **Testaufträge je Werkzeug-Meilenstein** (Beschluss 22.11.2026): Jeder Meilenstein, der ein Werkzeug oder eine Bauteilart bringt, legt seine Testaufträge mit seiner Kennung (`milestone`) in `fixtures/ai-tasks/tasks.json` an, nur mit Funktionen, die die App dann hat. Am Ende des Meilensteins führt Claude als Koordinator **nur die neuen** Aufträge aus: gegen die echte API, nur mit Haiku 5.5 (`claude-haiku-5-5`), höchstens 5 USD je Lauf; nie automatisch, nie in der CI, nie aus der UI. Das Ergebnis kommt ins [KI-Inventar](../Documentation/software-architektur/ki-inventar.md). Ablauf: [Workflow › KI-Testaufträge](agents/workflow.md#ki-testaufträge).
- **Werkzeug-Muster** (Beschluss 23.11.2026, verbindlich wie *KI-Werkzeuge je Werkzeug*): Jedes Werkzeug bringt dieselben Teile mit, damit sich alle gleich bedienen und für die KI gleich lesen:
  - **Methode** in der Infobox (Einzeln, Polygon, Rechteck …) und Segmentart in der Palette am Zeiger;
  - **Infobox** mit den Feldern des aktiven Werkzeugs und denen der Auswahl;
  - **Einstellungsdialog** aus der Parameterliste;
  - **Pet Palette** mit den Bearbeiten-Befehlen der Art;
  - **Werkzeug-Voreinstellung**, deren Werte schon beim aktiven Werkzeug in der Infobox stehen;
  - **Typ** nach [ADR 0015](adr/0015-typen-mit-ueberschreibung.md) (ob eine Art Typen hat, entscheidet ihr Spec);
  - **Kürzel** und **Symbol** in der Werkzeugleiste;
  - **Flächennamen** nach [ADR 0007](adr/0007-flaechen-tragen-namen.md);
  - **Mengen** (Derived Outputs);
  - in seiner Werkzeugseite unter `Documentation/zeichenwerkzeuge/` ein Abschnitt **KI** (Nutzung, Bearbeitung, Erkennung, Verständnis) neben Feldtabelle, Flächennamen und Voreinstellung.

  Jedes „Fertig, wenn“ eines Werkzeugs prüft das Muster und den Testauftrag, auch wo es dort nicht eigens steht. Die Checkliste dazu steht in `docs/agents/neues-werkzeug.md` (entsteht in M5.3).
- **Layout-Vertrag:** Jede UI-Komponente (Panel, Dialog, Popup) meldet sich nur über den Layout-Vertrag aus M1 an und kennt ihren Platz im Layout nicht. So lässt sich M4L durch M4 ersetzen, ohne die Komponenten anzufassen.

## Übersicht

Status: offen · Spec · Tickets · in Arbeit · fertig

| ID | Meilenstein | Abhängig von | Strang | Wer | Status | Spec-Issue |
| --- | --- | --- | --- | --- | --- | --- |
| M0 | Übernahme und Tooling | – | Basis | Pascal | fertig | [#1](https://github.com/ghostcrawler24/Formwerk/issues/1) |
| P1 | Prototyp: OpenCascade aus Rust | M0 | Basis | Pascal | fertig | [#8](https://github.com/ghostcrawler24/Formwerk/issues/8) |
| M1 | Walking Skeleton | P1 | Basis | Pascal | fertig | [#15](https://github.com/ghostcrawler24/Formwerk/issues/15) |
| M2 | Bearbeiten und Storeys | M1 | Werkzeuge | Pascal | fertig | [#36](https://github.com/ghostcrawler24/Formwerk/issues/36) |
| M3 | Wand vollständig und CAD-Attribute | M2 | Werkzeuge | Pascal | fertig | [#61](https://github.com/ghostcrawler24/Formwerk/issues/61) |
| M3.1 | Zeichenhilfen und Messen | M3 | Werkzeuge | Pascal | fertig | [#98](https://github.com/ghostcrawler24/Formwerk/issues/98) |
| M4L | Minimal-Shell | M1 | UI | Pascal | fertig | [#81](https://github.com/ghostcrawler24/Formwerk/issues/81) |
| M4 | UI-Grundanordnung | – | UI | Partner | offen | |
| M5 | Decke, Fenster, Tür | M3.7 | Werkzeuge | Pascal | fertig | [#301](https://github.com/ghostcrawler24/Formwerk/issues/301) (A Decke, Tickets #303–#320), [#302](https://github.com/ghostcrawler24/Formwerk/issues/302) (B Fenster und Tür, Tickets #330–#350), PR [#321](https://github.com/ghostcrawler24/Formwerk/pull/321) |
| M5.1 | Fenster- und Türformen, KI für Decke, Fenster und Tür | M5 | Werkzeuge | Pascal | fertig | [#431](https://github.com/ghostcrawler24/Formwerk/issues/431) (Tickets #432–#446, Nachtrag #448–#452, PR [#447](https://github.com/ghostcrawler24/Formwerk/pull/447)) |
| M5.2 | Nachbesserungen nach M5 und M5.1 | M5.1, M9.3 | Werkzeuge | Pascal | offen | |
| M5.3 | Struktur verbessern vor M11 | M5.2, M26 | Basis | Pascal | offen | |
| M6 | Treppe | M5, M5.3 | Werkzeuge | Pascal | offen | |
| M7 | Blöcke und Verschachtelung | M5, M5.3 | Werkzeuge | Pascal | offen | |
| P2 | Prototyp: Merge pro Bauteil | M5 | Git | Pascal | fertig | [#351](https://github.com/ghostcrawler24/Formwerk/issues/351) (Prototyp, [ADR 0016](adr/0016-merge-pro-bauteil-in-zwei-schritten.md)) |
| M8 | Git lokal: Branch, Verlauf, Merge | P2, M4L | Git | Pascal | fertig | [#354](https://github.com/ghostcrawler24/Formwerk/issues/354) (A Git, Tickets #352, #356–#371, Nachtrag #373–#381, Demo `demo-m8`, PR [#372](https://github.com/ghostcrawler24/Formwerk/pull/372)), [#355](https://github.com/ghostcrawler24/Formwerk/issues/355) (B Vergleich und Kommentare, Tickets #382–#397, Demo `demo-m8-vergleich`, PR [#399](https://github.com/ghostcrawler24/Formwerk/pull/399)) |
| M9 | GitHub: Push/Pull, Issues | M8 | Git | Pascal | fertig | [#404](https://github.com/ghostcrawler24/Formwerk/issues/404) (Tickets #405–#416, Demo `demo-m9`, PR [#417](https://github.com/ghostcrawler24/Formwerk/pull/417)) |
| M9.1 | Mit GitHub anmelden im Browser | M9 | Git | Pascal | fertig | [#418](https://github.com/ghostcrawler24/Formwerk/issues/418) (Tickets #419–#421, PR [#422](https://github.com/ghostcrawler24/Formwerk/pull/422)) |
| M9.2 | Nachbesserungen nach M9.1 | M9.1 | UI | Pascal | fertig | [#423](https://github.com/ghostcrawler24/Formwerk/issues/423) (Tickets #424–#427, #429, #430, #400, #401, PR [#428](https://github.com/ghostcrawler24/Formwerk/pull/428)) |
| M9.3 | ID-System und Git-Szenarien | M9.2 | Git | Pascal | fertig | [#453](https://github.com/ghostcrawler24/Formwerk/issues/453) (Tickets #454–#467, PR [#468](https://github.com/ghostcrawler24/Formwerk/pull/468)) |
| M10 | KI: Ask, Approval, Full Access | M3, M4L | KI | Pascal | fertig | [#216](https://github.com/ghostcrawler24/Formwerk/issues/216) |
| M11 | Node-Ansicht und Freiform | M3, M4L, M7, M24 | Nodes | Pascal | offen | |
| M11.1 | Nodes: Vorschau, Node-Gruppen und Node-Vorlagen | M11 | Nodes | Pascal | offen | |
| M11.2 | Ergänzungs-Nodes, Profile und Symbollinie | M5, M11 | Nodes | Pascal | offen | |
| M12 | Dach und Objekt | M5, M11 | Werkzeuge | Pascal | offen | |
| M13 | 2D-Werkzeuge | M2, M24 | 2D/Pläne | Pascal | offen | |
| M13.1 | 2D-Werkzeuge: Ergänzungen | M13 | 2D/Pläne | Pascal | offen | |
| M14 | Pläne: Layouts, Plansets, Index | M8, M13, M25 | 2D/Pläne | Pascal | offen | |
| M15 | Export | M12, M14 | 2D/Pläne | Pascal | offen | |
| M16 | Import | M7, M12, M13, M15 | Werkzeuge | Pascal | offen | |
| M17 | Installer, Signieren und Updates | M4L, M9.1 | Basis | Pascal | offen | |
| M17.1 | Formwerk-Konto | M10, M17 | Basis | Pascal | offen | |
| M3.2 | Eingabehilfen nach Archicad | M3.1 | Werkzeuge | Pascal | fertig | [#114](https://github.com/ghostcrawler24/Formwerk/issues/114) |
| M3.3 | Bearbeiten und Auswahl nach Archicad | M3.2, M4L | Werkzeuge | Pascal | fertig | [#136](https://github.com/ghostcrawler24/Formwerk/issues/136) |
| M3.4 | Attribute nach Archicad | M3, M4L | Werkzeuge | Pascal | fertig | [#167](https://github.com/ghostcrawler24/Formwerk/issues/167) |
| M3.5 | Nachbesserungen nach M3.3 | M3.3 | Werkzeuge | Pascal | fertig | [#197](https://github.com/ghostcrawler24/Formwerk/issues/197) |
| M3.6 | Struktur verbessern | M3.5 | Basis | Pascal | fertig | [#237](https://github.com/ghostcrawler24/Formwerk/issues/237) |
| M3.7 | Bedienung mit Symbolen | M3.6 | UI | Pascal | fertig | [#269](https://github.com/ghostcrawler24/Formwerk/issues/269) |
| M3.8 | KI: Gesprächsarchiv und Projektverständnis | M10, M3.7 | KI | Pascal | fertig | [#279](https://github.com/ghostcrawler24/Formwerk/issues/279) |
| M18 | Arbeiten im 3D | M3.3, M3.4, M11 | Werkzeuge | Pascal | offen | |
| M19 | Zone und Raum | M5, M13.1 | Werkzeuge | Pascal | offen | |
| M20 | Verschneidung und Durchbruch | M6, M12 | Werkzeuge | Pascal | offen | |
| M21 | BIM-Daten und Listen | M13.1, M14, M19 | BIM | Pascal | offen | |
| M22 | Gruppen und Module | M7, M3.3 | Werkzeuge | Pascal | offen | |
| M23 | AI Harness | – | KI | Pascal | offen | |
| M24 | Views-Grundlage | M5.3, M8 | 2D/Pläne | Pascal | offen | |
| M25 | Schnitt und Ansicht | M13, M24, M29 | 2D/Pläne | Pascal | offen | |
| M26 | Performance: Messen und schnelle Gewinne | M9.3 | Performance | Pascal | offen | |
| M27 | Performance: nur Änderungen übertragen und zeichnen | M26 | Performance | Pascal | offen | |
| M28 | Performance: erstes Öffnen schnell | M27 | Performance | Pascal | offen | |
| M29 | Performance: 2D-Ansichten | M27 | Performance | Pascal | offen | |
| M30 | Performance: Rendering skalieren | M27 | Performance | Pascal | offen | |

```mermaid
---
config:
  layout: elk
---
flowchart TB
    M0["M0 Übernahme und Tooling"] --> P1["P1 Prototyp OpenCascade"] --> M1["M1 Walking Skeleton"]
    M1 --> M2["M2 Bearbeiten und Storeys"] & M4L["M4L Minimal-Shell"]
    M2 --> M3["M3 Wand und CAD-Attribute"]
    M3 --> M31["M3.1 Zeichenhilfen und Messen"] --> M32["M3.2 Eingabehilfen"] --> M33["M3.3 Bearbeiten und Auswahl"]
    M3 & M4L --> M34["M3.4 Attribute"]
    M3 & M4L --> M10["M10 KI"]
    M4L --> M33
    M33 --> M35["M3.5 Nachbesserungen"] --> M36["M3.6 Struktur verbessern"] --> M37["M3.7 Bedienung mit Symbolen"] --> M5["M5 Decke, Fenster, Tür"]
    M10 & M37 --> M38["M3.8 KI: Gesprächsarchiv und Projektverständnis"]
    M5 --> P2["P2 Prototyp Merge"] & M51["M5.1 Fenster- und Türformen<br/>KI für Decke, Fenster, Tür"]
    P2 --> M8["M8 Git lokal"] --> M9["M9 GitHub"] --> M91["M9.1 Anmeldung im Browser"] --> M92["M9.2 Nachbesserungen"] --> M93["M9.3 ID-System und Git-Szenarien"]
    M91 --> M17["M17 Installer, Signieren und Updates"]
    M51 & M93 --> M52["M5.2 Nachbesserungen M5/M5.1"] --> M53["M5.3 Struktur verbessern"]
    M93 --> M26["M26 Performance:<br/>Messen, schnelle Gewinne"] --> M53
    M26 --> M27["M27 Performance:<br/>nur Änderungen"]
    M27 --> M28["M28 Performance:<br/>erstes Öffnen"] & M29["M29 Performance:<br/>2D-Ansichten"] & M30["M30 Performance:<br/>Rendering"]
    M53 --> M6["M6 Treppe"] & M7["M7 Blöcke und Verschachtelung"] & M24["M24 Views-Grundlage"]
    M7 & M24 --> M11["M11 Node-Ansicht und Freiform"]
    M11 --> M111["M11.1 Vorschau, Node-Gruppen, Node-Vorlagen"] & M112["M11.2 Ergänzungs-Nodes, Profile, Symbollinie"] & M12["M12 Dach und Objekt"]
    M34 & M11 --> M18["M18 Arbeiten im 3D"]
    M7 --> M22["M22 Gruppen und Module"]
    M24 --> M13["M13 2D-Werkzeuge"]
    M13 --> M131["M13.1 2D-Werkzeuge: Ergänzungen"] & M25["M25 Schnitt und Ansicht"]
    M29 --> M25
    M25 --> M14["M14 Pläne: Layouts, Plansets, Index"]
    M131 --> M19["M19 Zone und Raum"]
    M6 & M12 --> M20["M20 Verschneidung und Durchbruch"]
    M12 & M14 --> M15["M15 Export"] --> M16["M16 Import"]
    M14 & M19 --> M21["M21 BIM-Daten und Listen"]
    M10 & M17 --> M171["M17.1 Formwerk-Konto"]
    M4["M4 UI-Grundanordnung<br/>Partner, unabhängig"]
    M23["M23 AI Harness<br/>unabhängig"]

    classDef done fill:#c8e6c9,stroke:#2e7d32,color:#000
    classDef open fill:#ffffff,stroke:#455a64,color:#000
    class M0,P1,M1,M2,M3,M31,M32,M33,M34,M35,M4L,M10,M36,M37,M38,M5,M51,P2,M8,M9,M91,M92,M93 done
    class M4,M52,M53,M6,M7,M24,M11,M111,M112,M12,M13,M131,M25,M14,M15,M16,M17,M171,M18,M19,M20,M21,M22,M23,M26,M27,M28,M29,M30 open
```

**Legende:** grün = fertig · weiß = offen (auch in Arbeit). Von oben nach unten in der Reihenfolge der Abhängigkeiten; den Strang jedes Meilensteins zeigt die Tabelle. M4 steht allein, weil der Partner es ohne Abhängigkeit baut; M23 steht allein, weil der AI Harness die fertige KI aus M10 und M3.8 ersetzt und kein Meilenstein auf ihn wartet. Kanten, die schon über einen anderen Weg gelten, sind weggelassen (z. B. M5 → M12 über M5.3 und M11, M13 → M14 über M25, M12 → M16 über M15); die Tabelle nennt sie trotzdem, wo sie fachlich gemeint sind.

*Als Datei: [SVG](diagramme/svg/plan-abhaengigkeiten.svg) · [PNG](diagramme/png/plan-abhaengigkeiten.png)*

**Parallel möglich:** Als Nächstes läuft **M9.3** allein, danach **M5.2** und **M5.3** nacheinander, weil sie IDs und Struktur festlegen, auf die alles Weitere baut. **M26** (Performance) läuft parallel zu M5.2 in einem eigenen Worktree, **M27** parallel zu M5.3. Ab M5.3 laufen **M24** (Views), **M7** (Blöcke) und **M6** (Treppe) nebeneinander. Ab M24 gehen **2D** (M13 → M13.1 und M25 → M14) und, sobald auch M7 steht, **Nodes** (M11 → M11.1, M11.2, M12) getrennt weiter. **M17** (Installer) hängt nur an M9.1 und läuft daneben, sobald die GitHub-Abrechnung geklärt ist. **M4** baut der Partner unabhängig, **M23** ist unabhängig; beide blockieren nichts. Innerhalb eines Meilensteins entscheidet die Frontier (siehe [Workflow](agents/workflow.md#frontier)).

**Warum diese Kanten:** P2 braucht Fenster und Wand, um die Reihenfolge „Fenster nach Wand“ zu testen (M5). M8 zeigt Git im linken Panel (M4L). M10 braucht Chat und Bauteil-Liste im rechten Panel (M4L) und echte Parameter (M3). M4 hat keine Kante: Der Partner baut es unabhängig, und es ersetzt die Shell aus M4L, sobald es fertig ist. Archicad-Meilensteine: M3.2 baut auf den Zeichenhilfen aus M3.1 auf; M3.3 braucht die Eingabehilfen (M3.2) und die Shell (M4L) für die Pet Palette und das Panel *Suchen & Auswählen*; M3.4 braucht M4L für das Ebenen-Panel. M3.5 bessert M3.3 und die Shell aus M4L nach; M3.6 baut danach die stark gewachsenen Module um, bevor M5 neue Werkzeuge daraufsetzt; M3.7 stellt Paletten, Infobox und Popups auf Symbole und schmale Breiten um, damit M5 seine Werkzeuge gleich so einhängt; M3.8 setzt auf den Chat und die Werkzeuge der KI aus M10 und auf die Shell nach M3.7 und blockiert nichts; M5 wartet auf M3.5–M3.7, weil die Decke ihr Polygon mit Bögen über dieselbe Aufteilung in Methode (Infobox) und Segmentart (Palette) zeichnet. M5.1 baut die Sonderformen von Fenster und Tür auf Teilung, Laibung und Typen aus M5 und holt die KI-Werkzeuge für Decke, Fenster und Tür nach.

Neu am 23.11.2026: **M9.3** setzt auf Git und GitHub aus M8 bis M9.2 auf; **M5.2** wartet auf M9.3, weil ab dann jede neue ID nach den neuen Regeln entsteht, und bessert M5 und M5.1 nach. **M5.3** baut danach die Struktur um (Rezept für neue Werkzeuge, Werkzeug-Muster, art-spezifischer Code hinter dem Component Module, `freeform` als eigene Art), bevor **M6**, **M7** und **M24** neue Arten und Records daraufsetzen. **M24** übernimmt dazu den Branch pro View aus M8. **M11** braucht Views als Records für die 2D-Freiform (M24) und Blöcke und Verschachtelung (M7, Beschluss 23.11.2026); den Platz für die Node View (M4L) und echte Parameter (M3) hat es über diese Wege. **M11.1** und **M11.2** erweitern den Kern aus M11; M11.2 hängt Ergänzungs-Nodes an Fenster, Tür und Decke (M5). **M12** braucht den Umriss der Decke als Vorbild für den Dach-Umriss (M5) und den Node *Objekt* für die Bibliothek (M11). **M13** legt Annotationen in den Ordner einer View (M24); **M13.1** ergänzt M13; **M25** zeichnet Schnitte und Ansichten als Views (M24) mit Annotationen (M13); **M14** setzt Saved Views und einen Schnitt aufs Layout (M25) und braucht Git-Tags für den Planindex (M8). **M15** exportiert Modell (M12) und Layouts (M14); **M16** liest DWG und DXF als Annotationen (M13), legt verschachtelte Blöcke an (M7), parametrisiert in alle Bauteilarten (M12) und prüft die Rundreise mit dem Export (M15). **M18** braucht Bearbeiten (M3.3), Attribute mit Oberfläche pro Seite (M3.4) und Freiform (M11) für Push/Pull. **M19** braucht Wände und Decken (M5) und den Zauberstab aus Konturen (M13.1). **M20** braucht das Dach (M12) mit den Nodes *Boolean* und *Element-Verweis* aus M11 und die Treppe (M6) für den Durchbruch in der Decke. **M21** braucht Layouts (M14) und Zonen (M19) für Listen und das Label (M13.1), das die Nummer zeigt. **M22** braucht Verschachtelung (M7) und Bearbeiten (M3.3). **M17** braucht die Anmeldung bei GitHub (M9.1) und die Startseite der Shell (M4L) in der installierten App; **M17.1** hängt das Konto in *Einstellungen › Konten* ein, wo schon die KI-Zugänge liegen (M10), und setzt die installierte App mit Updates voraus (M17).

Neu am 26.11.2026 (aus `Verbesserungen/performance-verbesserungen.md`, jetzt [Performance](../Documentation/software-architektur/performance.md)): `Test-8` mit rund 500 Elementen friert die App beim Öffnen ein; Ziel sind 1000–5000 Elemente ohne Freeze. **M26** misst zuerst und holt die schnellen Gewinne; es hängt technisch an nichts, startet aber erst auf dem Stand nach M9.3. **M5.3** wartet auf M26, weil M26 das Ableiten in `derivation.rs` und den Bauteil-Quellen des Orchestrators auf ein gemeinsames `DerivedModel` umstellt und M5.3 denselben Code hinter das Component Module schiebt; so wird er nur einmal umgebaut. **M27** baut auf der Messung und den async Commands aus M26 auf. **M28**, **M29** und **M30** brauchen das Szenen-Delta und die inkrementellen Viewports aus M27. **M25** wartet auf M29, weil Schnitt und Ansicht denselben 2D-Renderer (Stifte, Schraffuren, Linientypen im Shader) und den View-Cache nutzen, deren Architektur M29 als ADR festlegt.

## Meilensteine

### M0 – Übernahme und Tooling

- **Ziel:** Der vorhandene Project Kernel baut und testet im neuen Repo, und jede Änderung wird automatisch geprüft.
- **Umfang:** `crates/`, `tests/support/`, `fixtures/`, `Cargo.toml`, `Cargo.lock` 1:1 übernehmen, `rust-toolchain.toml` mit Rust fest auf 1.99.1. Fachlich bleibt der Kernel unverändert; nur die beiden Windows-Fehler (Pfadtrenner, Clippy) werden behoben. Wo er vom aktuellen Plan abweicht, steht in [#1](https://github.com/ghostcrawler24/Formwerk/issues/1) unter *Bekannte Abweichungen*; angepasst wird er in den Meilensteinen unten, jeweils in der Zeile **Kernel anpassen**. Die alte `CONTEXT.md` **nicht** als Datei übernehmen: fehlende Begriffe und ihre `_Avoid_`-Synonyme in [`GLOSSARY.md`](../GLOSSARY.md) nachtragen. CI (GitHub Actions) mit `cargo test`, `cargo clippy` und `cargo fmt --check`. GitHub Milestones und Labels anlegen.
- **Fertig, wenn:** Ein Pull Request auf `main` startet die CI, und sie ist grün.
- **Doku:** [Übernahme aus dem alten Repo](../Documentation/Documentation-README.md#übernahme-aus-dem-alten-repo), [Project Kernel](../Documentation/software-architektur/project-kernel.md)

### P1 – Prototyp: OpenCascade aus Rust

- **Frage:** Lässt sich OpenCascade aus Rust hinter `trait GeometryEngine` anbinden und unter Windows bauen, und wie schnell entsteht daraus Anzeige-Geometrie für three.js?
- **Fertig, wenn:** Eine Wand aus einer Fixture wird über OpenCascade zu einem Mesh und als ADR ist festgehalten, welches Binding und welcher Build gewählt sind.
- **Doku:** [Rendering und Export](../Documentation/software-architektur/rendering-export.md#womit-gerendert-wird)

### M1 – Walking Skeleton

- **Ziel:** Ein dünner Pfad durch die ganze Architektur.
- **Umfang:** Tauri-App mit React-Shell; [Startseite](../Documentation/ui/ui-README.md#startseite) mit neuem Projekt, Öffnen und zuletzt verwendet; `BackendClient` mit aus Rust erzeugten TypeScript-Typen; Application Orchestrator; Viewport als abgeschlossene Komponente; **Layout-Vertrag** (Plätze Topbar, links, Mitte mit Tabs, rechts, Statusleiste; wie sich eine Komponente mit id, Titel und bevorzugtem Platz anmeldet) mit einer einfachen Shell, die ihn erfüllt; `GeometryEngine` mit dem Ergebnis aus P1, Schnittstelle (`geometry`) und OpenCascade (`geometry-occt`) in getrennten Crates ([ADR 0003](adr/0003-trait-und-umsetzung-in-getrennten-crates.md)); gerade Wand mit Achse, Dicke und Höhe im Grundriss eines Standard-Storeys; Validation Errors und Warnings sichtbar; lokaler Model Commit über `trait VersionControl`, Trait (`version-control`) und lokales Git (`version-control-git`) ebenfalls in getrennten Crates; CI um Frontend-Tests und Typecheck erweitert.
- **Kernel anpassen (erste Tickets):** Ein leeres Projekt ist gültig (vorher Validation Error „mindestens ein 3D Object“); `.git/` beim Laden überspringen; Schreiben über den Kernel: Projekt anlegen (`project.json`, `storeys.json` mit Standard-Storey), Wand anlegen und speichern; Projekttyp `cadAgentProject` in `formwerkProject` umbenennen.
- **Nicht drin:** Einstellungsdialog, Schichten, 3D-View, Bearbeiten, Branches.
- **Fertig, wenn:** App starten → neues Projekt → Wand zeichnen → Model Commit; das Projekt schließen und über „Zuletzt verwendet“ wieder öffnen, die Wand ist da, und `git log` im Projektordner zeigt den Commit.
- **Doku:** [Software-Architektur](../Documentation/software-architektur/software-architektur-README.md), [Fehler und Warnungen](../Documentation/software-architektur/software-architektur-README.md#fehler-und-warnungen), [Schnittstelle zum Backend](../Documentation/ui/ui-README.md#schnittstelle-zum-backend), [Viewport](../Documentation/software-architektur/rendering-export.md#viewport-als-abgeschlossene-komponente), [Ordnerstruktur](../Documentation/text-basiertes-speichern/ordnerstruktur.md), [Git-Ablauf](../Documentation/git-struktur/git-struktur-README.md#ablauf)

### M2 – Bearbeiten und Storeys

- **Ziel:** Die Grundmechanik, auf der alle Werkzeuge aufbauen.
- **Umfang:** [Auswählen, Verschieben, Löschen, Undo/Redo](../Documentation/ui/ui-README.md#bearbeiten-auswählen-verschieben-löschen-undoredo) wie in ArchiCAD, jede Aktion als Änderung über den Project Kernel; [Storey-Verwaltung](../Documentation/ui/ui-README.md#storey-verwaltung) als Popup aus der Topbar; Tastenkürzel dazu.
- **Kernel anpassen:** Verschieben, Löschen sowie Storeys anlegen und ändern als Änderungen über den Kernel; Löschen nimmt Subblocks über `hostRef` mit.
- **Fertig, wenn:** Zwei Storeys anlegen, auf jedem eine Wand zeichnen, eine verschieben, eine löschen, beides rückgängig machen und wiederholen; nach Neustart ist der Stand derselbe.
- **Doku:** [UI](../Documentation/ui/ui-README.md), [Tastenkürzel](../Documentation/ui/ui-README.md#tastenkürzel)

### M3 – Wand vollständig und CAD-Attribute

- **Ziel:** Die Wand ist so einstellbar wie in ArchiCAD und erscheint korrekt in Grundriss und 3D.
- **Vorher entscheiden:** wie `GeometryEngine` wächst, bevor Mehrschicht-, Bogen- und schräge Wand dazukommen: eine Methode pro Bauteil oder allgemeine Operationen (Extrusion, Boolean, Triangulierung …) mit der Bauteil-Logik in neutralem Code davor. Davon hängt ab, wie viel eine andere Engine später nachbauen muss ([ADR 0003](adr/0003-trait-und-umsetzung-in-getrennten-crates.md#consequences)).
- **Umfang:** Alle Wand-Parameter (Reference Side inkl. Schicht und frei, Bogen, Neigung, Versatz, Connection, Anschlüsse, Base/Top Storey Reference); [Einstellungsdialog](../Documentation/ui/ui-README.md#einstellungsdialog) als Main Node, **automatisch aus den Parametern erzeugte Parameterliste**, modal; Werkzeug-Voreinstellungen pro Nutzer; Building Materials, Aufbau, Hatch Patterns, Stifte, Layer, Surfaces, je als einfacher modaler [Attribut-Editor](../Documentation/ui/ui-README.md#einstellungen), geöffnet über die Menüs *Projekt*, *Attribute* und *Einstellungen* in der Topbar; Projekt-Einstellungen (Einheiten, Projektinfo, Bezugshöhe); 3D-View mit den [Darstellungsarten](../Documentation/software-architektur/rendering-export.md#darstellungsarten-der-3d-view) einfach schattiert und voll gerendert.
- **Nicht drin (kommt mit M3.1):** Zeichenhilfen (Live-Anzeige, sichtbarer Fang, Winkel-Einrasten, Rechnen im Feld), Linienstärken-Schalter und Messen.
- **Kernel anpassen:** Wandachse nicht mehr nur gerade (heute genau 2 Punkte, sonst wird die Prüfung „Öffnung passt in die Wand“ still übersprungen); Reference Side mit `center` (Testdaten nutzen noch `centered`); Versatz bei Base/Top Storey Reference; Connection; `layerRef` als Pflicht prüfen (alle Fixtures nachziehen); `cad/` als Project Records indizieren und Verweise wie `assemblyRef` auflösen, Gesamtdicke aus dem Aufbau statt pauschal 0,25; Projekt-Einstellungen in `project.json`; Eingabe des Cache-Keys um CAD Attributes und Storeys erweitern.
- **Fertig, wenn:** Eine mehrschichtige Wand mit Bezugsseite „Schicht“ wird über den Einstellungsdialog angelegt, eine Ecke per Connection gebildet, und Grundriss (Schnittschraffur) und 3D zeigen sie richtig.
- **Doku:** [Wand](../Documentation/zeichenwerkzeuge/wand.md), [Verknüpfung](../Documentation/zeichenwerkzeuge/zeichenwerkzeuge-README.md#verknüpfung), [CAD-Attribute](../Documentation/zeichenwerkzeuge/cad-attribute.md), [Einstellungsdialog](../Documentation/ui/ui-README.md#einstellungsdialog), [Bauteil-Datei](../Documentation/text-basiertes-speichern/bauteil-datei.md)

### M3.1 – Zeichenhilfen und Messen

- **Ziel:** Ergänzung zu M3: Der Grundriss gibt beim Zeichnen Rückmeldung, und man kann nachmessen. Trennt die Verbesserungen aus dem Durchgang nach M2 von M3, damit M3 ohne sie umgesetzt werden kann.
- **Umfang** ([UI](../Documentation/ui/ui-README.md#verbesserungen-nach-m2)): Live-Anzeige von Länge und Winkel mit Eingabefeld beim Zeichnen; sichtbarer Fang mit Symbol, Hinweistext und Schalter; Winkel-Einrasten (0°/90°/180°/270° und parallel/rechtwinklig zu vorhandenen Wänden, Alt hebt auf) beim Zeichnen, Verschieben und Ecke verschieben; Rechnen im Feld („3,2 + 0,3“), auch im Einstellungsdialog aus M3; Schalter dünn/echte Linienstärke; Werkzeug *Messen* (temporäre Maßlinie, kein Undo-Schritt, Umwandlung in Bemaßung erst mit M13).
- **Nicht drin:** Zeichnen und Auswählen im 3D (eigenes Vorhaben, erst Wände auf der Grundebene des aktiven Storeys).
- **Fertig, wenn:** Beim Ziehen einer Wand zeigen Zeiger und Statusleiste Länge und Winkel, ein getippter Wert „3,2 + 0,3“ setzt die Länge auf 3,5 m, die Richtung rastet auf 90° und parallel zu einer bestehenden Wand ein (Alt hebt es auf), und Messen zeigt zwischen zwei Wandenden Abstand, Winkel und Δx/Δy, ohne dass ein Undo-Schritt entsteht.
- **Doku:** [Verbesserungen nach M2](../Documentation/ui/ui-README.md#verbesserungen-nach-m2), [Wand](../Documentation/zeichenwerkzeuge/wand.md)

### M3.2 – Eingabehilfen nach Archicad

- **Ziel:** Zeichnen und Bearbeiten im Grundriss mit den Eingabehilfen von Archicad (Bereich D der [Archicad-Kernfunktionen](../Documentation/archicad-funktionen.md)).
- **Umfang** ([UI](../Documentation/ui/ui-README.md#eingabehilfen-nach-archicad)): Punktfang immer, Winkel nur mit Shift auf die Winkel-Liste (Vielfache von 30° und 45°) und parallel/rechtwinklig zu Wänden; Alt hebt den Punktfang auf; temporäre Hilfslinien beim Überfahren; Fang auf Teilung, Abstand von einem Punkt, Lot, Tangente und Zentrum; Benutzerursprung; Tracker mit Länge, Winkel, Δx, Δy, X, Y; Konstruktionsraster mit Rasterfang; Fangradius einstellbar. Alles Bedienung, nichts davon im Projekt.
- **Ändert M3.1:** Das Winkel-Einrasten ohne Shift und „Alt hebt das Winkel-Einrasten auf“ entfallen; betroffene Tests anpassen.
- **Nicht drin:** Zauberstab (braucht Konturen aus M13.1 und Zonen aus M19) und dauerhafte Hilfslinien (Annotation, mit M13.1).
- **Fertig, wenn:** Ohne Shift folgt eine neue Wand frei dem Zeiger und fängt nur an Punkten; mit Shift rastet sie auf 30° ein; mit Alt fängt sie nirgends; ein Fang auf „Teilung 3“ setzt den Punkt auf ein Drittel einer Wand; nach „Benutzerursprung“ an eine Wandecke zeigt der Tracker dort X = 0, Y = 0, und `git status` zeigt keine Änderung.

### M3.3 – Bearbeiten und Auswahl nach Archicad

- **Ziel:** Bearbeiten und Auswählen wie in Archicad (Bereiche C und E ohne Arbeiten im 3D).
- **Umfang** ([UI](../Documentation/ui/ui-README.md#bearbeiten-nach-archicad)): Pet Palette neben der direkten Aktion; Konstruktionsmethoden am Zeiger und in der Infobox; Drehen, Spiegeln, Kopie mit Strg (auch mehrfach), Multiplizieren, Versetzen, Kante krümmen, Stutzen, Anpassen, Schnittpunkt, Teilen, Erhöhen, Pipette/Spritze, auf Geschoss verschieben/kopieren; Auswahlrechteck mit Methode, Markierungsbereich, Panel *Suchen & Auswählen* mit Kriterien-Sets (`cad/criteria.json`, im Kernel ausgewertet), alle gleichen auswählen, überlagerte Elemente durchschalten, KI-Auswahl als Schnittstelle für M10. Dazu (Nachtrag 21.10.2026 aus dem E2E-Test von M4L): *Messen* misst bei einem Klick in den Wandkörper die Wand, auch wenn die Bezugslinie im Fangradius liegt ([#135](https://github.com/ghostcrawler24/Formwerk/issues/135)). Dazu (Nachtrag 21.10.2026 aus `verbesserungen_PW.md`): **Messen wie in Archicad**, ohne Maßlinien und vollständig temporär: Segmente mit Summe und Fläche, Aufruf mitten in einem anderen Werkzeug mit Übernahme in den Tracker ([UI](../Documentation/ui/ui-README.md#m31-messen)).
- **Kernel anpassen:** Kriterien auswerten; Befehle mit vielen Bauteilen als eine Änderung mit einem Change Entry pro Bauteil.
- **Entschieden im Spec (#136, 21.10.2026):** Tab schaltet überlagerte Elemente durch wie in Archicad, Grundriss und *3D* wechseln dafür über F2/F3; *Größe ändern* (Strg+K) wandert nach M13 (seit 23.11.2026 M13.1), weil es bisher nur Wände gibt, Strg+K bleibt bis zur Befehlsleiste aus M4 frei; alle sieben Konstruktionsmethoden der Wand (Polywand ohne Bogensegmente).
- **Fertig, wenn:** Eine Wand wird mit Strg+E um 90° gedreht, mit Strg+U dreimal im Abstand 3 m kopiert und zwei Wände über *Schnittpunkt* verknüpft; „alle Wände mit Aufbau Außenwand“ als Kriterien-Set wählt genau diese aus; jede Aktion ist ein Undo-Schritt.

### M3.4 – Attribute nach Archicad

- **Ziel:** Die CAD-Attribute haben den Umfang von Archicad (Bereich A, ohne was 3D-Auswahl oder Pläne braucht).
- **Umfang** ([CAD-Attribute](../Documentation/zeichenwerkzeuge/cad-attribute.md)): Layer mit gesperrt, Drahtmodell, Verschneidungsgruppe und Ordnern; Layer-Kombinationen mit allen Werten; Ebenen-Panel und Rechtsklick; Layer pro Werkzeug-Voreinstellung und aktive Ebene; Linientypen (durchgezogen, gestrichelt, Symbol aus Nodes sobald M11.2 steht) überall neben dem Stift; Schraffur-Kategorien (mit Deckschraffur), Ausrichtung global und am Element; Baustoff mit Prioritäten-Ansicht und Umweltwerten; Vorschau in jeder Auswahlliste; Aufbau mit „verwenden mit“, Schichtart und Schichtlinien/Endlinien; 255 Stifte mit Beschreibung, drei Sets, Raster; Oberfläche pro Seite, Emission, Textur mit Alpha, Katalog.
- **Kernel anpassen:** Neue Dateien `cad/line-types.json`, Zonenkategorien folgen mit M19; neue Felder mit Standard, damit alte Projekte ohne Umschreiben gültig bleiben; Kernschicht → Schichtart migrieren; Verschneidung an Anschlüssen nur bei gleicher Verschneidungsgruppe.
- **Entschieden im Spec (#167, 22.10.2026):** Der Kernel blockiert jede Änderung an Bauteilen auf gesperrten Layern, für Nutzer und KI gleich, außer Rückgängig/Wiederholen und der Pflege von Verknüpfungen; „nach Kriterien auswählen“ lässt ausgeblendete und gesperrte Bauteile aus. Der Parameter Deckschraffur wandert zu Decke (M5) und Dach (M12), die verzerrte Ausrichtung zu M5, M12 und M13 (seit 23.11.2026 M13.1), der JSON-Austausch der Stiftsets nach M15. Textur mit Alpha über mitgelieferte Texturen; das Stiftset des Grundrisses und die aktive Ebene gelten bis M24 (Saved Views, vorher M14) bzw. M4 für die Sitzung. Flächen tragen Namen durch die Geometry Engine (ADR 0007).
- **Nachtrag 22.10.2026** (aus `verbesserungen_PW.md`, [UI](../Documentation/ui/ui-README.md#m34-darstellung-im-grundriss), Tickets [#191](https://github.com/ghostcrawler24/Formwerk/issues/191)–[#193](https://github.com/ghostcrawler24/Formwerk/issues/193)): **Darstellung im Grundriss wie in Archicad.** Schraffuren richtig, auch wo eine Mehrschichtwand auf eine einschichtige Wand trifft; *Dünne Linien* gilt für alle Linien, auch für Schraffuren und Kanten; der Maßstab des Grundrisses ist der Bezug für Stiftdicken und papiergebundene Muster (bisher fest 1:100), und zwar ein Papiermaßstab unabhängig vom Zoom, den wie in Archicad die Saved View als Standard festlegt (M24, vorher M14); bis dahin Standard 1:100, in der Statusleiste pro Tab für die Sitzung änderbar, nichts im Projekt. Scharf und geglättet in jedem Zoom wie eine Vektorgrafik; ein Wechsel weg von WebGL ist nicht festgelegt (beides entschieden 22.10.2026).
- **Nachtrag 23.10.2026** (aus `verbesserungen_PW.md`, [CAD-Attribute](../Documentation/zeichenwerkzeuge/cad-attribute.md), Tickets [#195](https://github.com/ghostcrawler24/Formwerk/issues/195), [#196](https://github.com/ghostcrawler24/Formwerk/issues/196)): Die Ausrichtung der Schnittschraffur (global / am Element) ist zusätzlich pro Schicht im Aufbau einstellbar; das leere Wandfeld heißt bei Aufbau „aus dem Aufbau“. Der Oberflächen-Override einer Wand gilt standardmäßig für alle Seiten und wird erst mit *Seiten einzeln* pro Seite eingestellt.
- **Nicht drin:** Oberflächen-Maler und Textur ausrichten (M18), Layer im Layout und Vektorschraffur der Oberfläche (M14), Profile (mit M11.2, Node *Profil*), Deckschraffur als Parameter und verzerrte Ausrichtung (M5, M12, M13.1), JSON-Austausch der Stiftsets (M15).
- **Fertig, wenn:** Ein gesperrter Layer lässt seine Wand nicht auswählen und die KI nicht ändern; eine Wand auf Verschneidungsgruppe 0 verschneidet nicht mit ihrer Nachbarin; eine Wand bekommt außen eine andere Oberfläche als innen, und der Diff zeigt nur diese Seite.

### M3.5 – Nachbesserungen nach M3.3

- **Ziel:** Was im Durchgang nach M3.3 aufgefallen ist, ist behoben, bevor M5 die nächsten Werkzeuge auf dieselbe Bedienung setzt. Zwischenmeilenstein, weil es die fertigen M3.3 und M4L betrifft und beim Zeichnen stört; die Titelleiste ist aus M4 vorgezogen (beschlossen am 22.10.2026).
- **Umfang** ([UI](../Documentation/ui/ui-README.md#verbesserungen-nach-m33)): **Zeiger** immer schwarz, auch über ausgewählten Bauteilen (heute kehrt das Fadenkreuz von Windows die Farbe um), einstellbar Fadenkreuz oder Mauszeiger; Pipette und Spritze zeigen sich beim Aktivieren. **Palette der Konstruktionsmethoden:** Die Methode (Einzeln, Polywand, Rechteck, gedrehtes Rechteck, Bögen) wählt man vorab in der Infobox; die Palette am Zeiger erscheint erst ab dem ersten Punkt und zwischen den Punkten und bietet nur die Segmentart des nächsten Stücks (gerade oder Bogen), sodass eine Polywand mitten im Zug von gerade auf rund wechselt. In der App gehen heute nur *Einzeln* und *Polywand*; Rechteck, gedrehtes Rechteck und die Bögen müssen dort funktionieren, und die gewählte Methode bleibt lesbar (heute verschwindet die Beschriftung des gedrückten Knopfs). **Tabs:** Geschlossene View-Tabs lassen sich sichtbar wieder einblenden (heute nur über F2, F3 und den Storey-Wechsler). **Panel *Suchen & Auswählen*** ein- und ausblendbar. **Titelleiste wie in VS Code** (aus M4 vorgezogen): die Menüs *Projekt*, *Attribute* und *Einstellungen* in einer dünnen Leiste auf der Höhe der Fensterknöpfe; die Topbar darunter nur mit Schaltern und kleinen Symbolen, möglichst ohne Text.
- **Im Spec zu entscheiden:** welche Segmentarten die Palette bietet und ob die drei Bögen daneben eigene Methoden in der Infobox bleiben; das kippt „Polywand ohne Bogensegmente“ aus dem Spec von M3.3 ([#136](https://github.com/ghostcrawler24/Formwerk/issues/136)). Ein Bogensegment wird eine Wand mit `placement.arcAngle`, im Projekt kommt nichts Neues dazu. Wo die Einstellung des Zeigers liegt (Arbeitsumgebung; bis M4 für die Sitzung) und welche Symbole die Topbar bekommt.
- **Nachtrag 23.10.2026** (aus dem Code-Review von M3.4, [#167](https://github.com/ghostcrawler24/Formwerk/issues/167)): Die E2E-Demo `demo-m3` ist rot, weil die Befehle aus M3.3 die Topbar bei 1280 px in eine zweite Zeile umbrechen; die neue Topbar mit Symbolen macht sie wieder grün (entschieden vom Nutzer). Außerdem: Ein X aus zwei T-Anschlüssen an derselben Stelle überlappt in der durchlaufenden Wand (doppelte Fläche, siehe [Wand](../Documentation/zeichenwerkzeuge/wand.md), „Offen“); eine neue Wand ohne Voreinstellung hat keinen Baustoff (keine Schraffur, Priorität 0); die Werkzeug-Voreinstellung lässt Konturstift und Linientyp der Kontur leer; der Knopf *Katalog* schließt den Oberflächen-Editor samt ungespeicherten Änderungen. Aus `verbesserungen_PW.md` (23.10.2026): Zieht man die gemeinsame Ecke zweier verbundener Wände und ist nur eine davon ausgewählt, löst sich heute die Verbindung; künftig bewegt sich nur die ausgewählte Wand, die Verbindung bleibt gespeichert und wird neu verschnitten (entschieden vom Nutzer; [Wand](../Documentation/zeichenwerkzeuge/wand.md), Ecken und Anschlüsse).
- **Nachtrag 23.10.2026** (nach dem Code-Review von M3.5, entschieden vom Nutzer): Der Standard-Baustoff einer neuen Wand ist ein eigener weißer Baustoff „Allgemein“ (Priorität 500, wird in bestehenden Projekten ergänzt; [#214](https://github.com/ghostcrawler24/Formwerk/issues/214)); die Symbole tragen ihr Kürzel zusätzlich als `aria-keyshortcuts` ([#215](https://github.com/ghostcrawler24/Formwerk/issues/215)).
- **Nicht drin:** Darstellung im Grundriss (Schraffuren, Linien, Maßstab; Nachtrag zu M3.4), Andocken und Umstellen der Panels und Speichern der Anordnung (M4).
- **Fertig, wenn:** Eine Polywand beginnt gerade, wechselt über die Palette auf einen Bogen und wieder auf gerade und ist ein Undo-Schritt; Rechteck und gedrehtes Rechteck entstehen mit der Methode aus der Infobox; der Zeiger bleibt über einer ausgewählten Wand schwarz; ein geschlossener Grundriss-Tab und das Panel *Suchen & Auswählen* lassen sich ohne Tastenkürzel wieder einblenden; die Menüs stehen in der Titelleiste neben den Fensterknöpfen.
- **Doku:** [Verbesserungen nach M3.3](../Documentation/ui/ui-README.md#verbesserungen-nach-m33), [Wände anlegen](../Documentation/zeichenwerkzeuge/wand.md#wände-anlegen-polywand-und-rechteck), [Geometriemethoden](../Documentation/zeichenwerkzeuge/zeichenwerkzeuge-README.md#geometriemethoden-und-gravitation)

### M3.6 – Struktur verbessern

- **Ziel:** Die Module, die in jedem Meilenstein wachsen und in fast jedem Ticket angefasst werden, sind vertieft (wenige, tiefe Module mit schmaler Schnittstelle), bevor M5 Decke, Fenster und Tür auf dieselben Teile setzt. Ein neues Werkzeug oder ein neuer Befehl berührt danach weniger Dateien, Tickets laufen parallel mit weniger Merge-Konflikten, und Tests prüfen über schmalere Seams. **Kein neues Verhalten.** Zwischenmeilenstein, beschlossen am 23.10.2026 (aus dem Code-Review von M3.5).
- **Vorgehen mit den Skills:**
  1. **`/improve-codebase-architecture`** über die Hotspots unten: HTML-Bericht mit Kandidaten (vorher/nachher, Empfehlung). Je gewähltem Kandidaten ein Grilling; Entscheidungen, die künftige Reviews kennen müssen, als ADR in `docs/adr/`; neue Begriffe ins `GLOSSARY.md`.
  2. **`/code-review`** auf Standards über den Bestand seit M3 (fester Punkt: Merge von M3), damit Befunde zu Konventionen und Smells (doppelter Code, verstreute Änderungen, zu große Hooks) in dieselbe Liste kommen.
  3. **`/to-spec`** und **`/to-tickets`:** ein Spec mit einem Ticket je Kandidat; Reihenfolge so, dass sich die Tickets möglichst wenig überschneiden.
  4. **`/implement-spec`**, am Ende **`/code-review`** über den ganzen Meilenstein.
- **Hotspots (Stand 23.10.2026, Auswahl im Bericht):**
  - `app/src/backend/MockBackendClient.ts` (über 5000 Zeilen, seit 1.9. in 85 Commits geändert): jede Backend-Änderung muss den Kernel im Mock nachbauen.
  - Neue Backend-Methode = Änderungen in Orchestrator, Tauri-Command, `BackendClient`, `TauriBackendClient`, Mock und Bindings (verstreute Änderung).
  - `app/src/viewport/Viewport.ts` (rund 3000 Zeilen): Grundriss zeichnen, Eingaben und seit M3.5 der eigene Zeiger in einer Datei.
  - `app/src/workspace/Tools.ts` (`useTools`, 68 Commits) mit Zeiger-, Paletten- und Werkzeugzustand; `Commands`/`PanelSwitches` (aus dem Code-Review von M3.5).
  - Kernel: `validation.rs`, `derivation.rs`, `representation.rs`, `object_parameters.rs`, `cad_attribute_change.rs` (je 1000–1700 Zeilen), `lib.rs` (52 Commits); Orchestrator `scene.rs`; geometry `corner.rs`.
  - `app/src/styles.css` (64 Commits).
- **Entschieden 25.10.2026** (Architektur-Analyse mit `codebase-design` statt HTML-Bericht, Fragen und Antworten in `verbesserungen_PW.md`): Vor dem Spec läuft das Standards-Review (Schritt 2), seine Befunde kommen in dieselbe Liste. Gewählte Kandidaten:
  - **Frontend:** *Tool Registry*, ein Objekt pro Werkzeug (Name, Symbol, Kürzel, Palette, Infobox, Klick/Ziehen), `useTools` verteilt nur auf das aktive, Sitzungs-Einstellungen ohne Prop-Drilling; darin der Zeiger-Zustand als eigener Hook (aus dem Code-Review von M3.5, [#197](https://github.com/ghostcrawler24/Formwerk/issues/197)). *Bearbeiten-Befehle als Liste*, aus der Pet Palette, Kontextmenü und Escape-Kette abgeleitet werden, direkt nach der Tool Registry. `Viewport.ts` in Hit-Test, Gesten, Vorschau-Zeichnen, Zeiger-Schicht (#197) und Typen aufteilen, die Schnittstelle des Viewports bleibt. CSS neben der Komponente, in `styles.css` bleiben Variablen und Grundlagen (Kaskaden-Regel als ADR). *Commands*/*PanelSwitches*: eine Regel im Layout-Vertrag, wo eine Aktion erscheint, als letztes Ticket vor M3.7 (#197).
  - **Backend-Kette:** `BackendClient` aus den Bindings abgeleitet, `TauriBackendClient` entfällt, die Doku einer Methode steht nur noch im Rust-Command; Tauri-Commands per Makro (KI-Commands bleiben von Hand); `MockBackendClient` aufteilen und mit einem Paritätstest gegen Ergebnisse aus den Rust-Tests prüfen. **Später:** echter Orchestrator als WebAssembly statt Mock und ein Command für alle Änderungen (mit Web und `ProjectStore`, eigenes ADR zu Seam C).
  - **Kernel:** ein Modul pro Bauteilart (`elements/wall` …) mit gemeinsamer Schnittstelle, darin die Felder der Wand als Tabelle und die Prüfung „Öffnung passt in die Wand“ für Fenster/Tür; ein gemeinsames Parameter-Schema für CAD-Attribute, die Prüfung leitet die Grenzen aus der Definition ab; `scene.rs` aufteilen, jede Bauteilart liefert Körper und Grundriss-Stücke über eine gemeinsame Schnittstelle; `derivation.rs` teilen, *Derived Outputs* bleiben in eigener Datei (Mengen für M21); in `geometry` die 2D-Mathematik nach `planar.rs` und `WallBody` nach `wall.rs`. `lib.rs` nur, wenn das Modul pro Bauteilart die Exporte ohnehin neu ordnet; `cad-agent-kernel` bleibt.
  - **Aus dem Standards-Review** (`/code-review` seit dem Merge von M3, 5dce75b, 25.10.2026; keine harten Verstöße): **Test-Helfer als erstes Ticket**: gemeinsames Setup der UI-Tests (Größe 800 × 600, Projekt öffnen), Punkte in Metern statt fester Pixel (heute rund 600 Literale in 74 Dateien, sie würden beim Umbau von `Viewport.ts` brechen), gemeinsame Helfer der E2E-Demos (`e2e/support.ts`). **Befehle im Kernel** mit einer Beschreibung je Befehl (Titel, Fehlertext, Prüfung, Ergebnis) statt verteilt über `ProjectChange`, `check_change`, `ai/proposal.rs` und die Orchestrator-Methode. **Gespiegelte Datentypen** zwischen Kernel und Orchestrator: eine Umwandlung pro Typ an einer Stelle, der Kernel bleibt ohne specta. **2D-Mathematik** in `planar.rs` für Kernel und `geometry` mit einer Toleranz, im Frontend `planar.ts` mit Punkt-Typ und benannter Toleranz. **Dialoge melden sich selbst an**, ihr Zustand wandert aus `Workspace.tsx` in den Dialog. **`<CommitInput>`** für Eingaben mit Enter/Blur/Escape. **Fangarten als Tabelle** (finden, Symbol, Name) für `DrawingAid.ts` und das Fang-Symbol des Viewports. **Placement typisiert lesen** im Modul der Bauteilart. Dazu bei den gewählten Kandidaten: Die Edit-Modes bekommen einen gemeinsamen Vertrag und heißen **Edit Action** (`MoveMode` → `MoveAction`, ins `GLOSSARY.md`); die Bauteilart wird ein eigener Typ statt Text, mit ihren Anzeigenamen; der Paritätstest des Mocks umfasst auch `app/src/plan/`; der Mock behält seine Exporte am alten Pfad, und der abgeleitete `BackendClient` behält echte Methoden (für `vi.spyOn`); `tests/computedColours.ts` und die festen Farben in `PreviewPicture.tsx` ziehen mit dem CSS-Umbau mit. Die KI-Befunde (Preise, `ai/approval.rs`, `ai/change_set.rs`, `ai-http`) gehen an den AI Harness.
  - **Reihenfolge:** bestimmen `/to-spec` und `/to-tickets`.
- **Regeln:** Tests an den Seams aus [ADR 0001](adr/0001-teststrategie.md) bleiben grün und möglichst unverändert, denn sie sind die Schnittstelle; ändert ein Umbau eine Seam, nennt das Ticket es ausdrücklich. Bestehende ADRs werden nur mit Grund neu aufgerollt.
- **Nicht drin:** neues Verhalten, Gestaltung der UI (M4), Geschwindigkeit.
- **Fertig, wenn:** Die im Spec gewählten Kandidaten sind umgebaut; Rust-Workspace, clippy, `npm test` und alle E2E-Demos sind grün; der PR zeigt für jeden Kandidaten an einer typischen Änderung (z. B. „neuer Befehl“, „neues Feld der Wand“), welche Dateien sie vorher und nachher berührt; das abschließende Code-Review hat keine harten Befunde; `GLOSSARY.md` und ADRs sind nachgeführt.
- **Doku:** [ADR 0001](adr/0001-teststrategie.md), [ADR 0003](adr/0003-trait-und-umsetzung-in-getrennten-crates.md), `app/README.md` (Layout-Vertrag), `GLOSSARY.md`
- **Stand 25.10.2026: fertig** (Tickets #238–#267, Spec [#237](https://github.com/ghostcrawler24/Formwerk/issues/237)); neue ADRs [0009](adr/0009-kaskade-der-stylesheets.md), [0010](adr/0010-modul-pro-bauteilart.md), [0011](adr/0011-befehls-beschreibung-im-kernel.md), Paritäts-Seam in ADR 0001; der PR zeigt je Kandidat vorher/nachher.

### M3.7 – Bedienung mit Symbolen

- **Ziel:** Weniger Text, mehr Symbole: Paletten, Infobox und Werkzeugleiste zeigen Symbole mit kurzem Tooltip, Popups und Attribut-Editoren passen ohne seitliches Wischen ins Fenster, Ecken sind schärfer, und der Zeiger ist in 2D und 3D derselbe. Zwischenmeilenstein, beschlossen am 23.10.2026 (aus `verbesserungen_PW.md`, Verbesserungen 3.5); vorgezogen aus der Gestaltung von M4 wie die Topbar in M3.5, damit M5 seine Werkzeuge gleich so einhängt.
- **Umfang** ([UI](../Documentation/ui/ui-README.md#m37-bedienung-mit-symbolen)): **Symbole statt Text** mit Tooltip (Name und Kürzel, `aria-label` bleibt der Name) in Pet Palette, Palette *Segment*, Fang-Palette, den Methoden der Infobox (Einzeln, Polywand, Rechteck, gedrehtes Rechteck, Bögen) und der Werkzeugleiste; Grundsatz für alle neuen Knöpfe. **Aufbau-Editor** (*Attribute › Aufbauten*) und das Popup der Attribute passen bei 1280 px ohne waagrechtes Scrollen (Tabelle *Schichten* und Parameterliste schmaler bzw. umbrechend statt breiter). **Eckradien** eine Stufe schärfer: 1 / 2 / 3 / 4 / 5 px statt 1 / 3 / 4 / 6 / 8 px, vor allem sichtbar an Einstellungen, Projekt- und Attribut-Dialogen ([Eckradien](../Documentation/ui/ui-README.md#eckradien)). **Zeiger in 3D wie im Grundriss:** dieselbe Einstellung (Fadenkreuz oder Mauszeiger, immer schwarz) gilt auch in der *3D*-View.
- **Im Spec zu entscheiden:** welche Symbole (Satz der Shell aus [#207](https://github.com/ghostcrawler24/Formwerk/issues/207) erweitern); wo ein Text bleiben muss, weil ein Symbol nicht eindeutig ist (z. B. Namen von Attributen in Listen).
- **Nicht drin:** Farbkonzept, Schrift, 4-px-Raster und die visuellen Werkzeug-Popups (M4); Arbeiten im 3D (M18).
- **Fertig, wenn:** Pet Palette, Segment-, Fang-Palette und Methoden der Infobox zeigen nur Symbole, und jedes nennt beim Hover Name und Kürzel; ein Test schlägt fehl, wenn ein Knopf dort Text statt Symbol zeigt; der Aufbau-Editor mit vier Schichten und das Attribut-Popup brauchen bei 1280 × 800 px keinen waagrechten Scrollbalken; Dialoge haben 5 px Eckradius; der Zeiger über der *3D*-View ist derselbe wie im Grundriss.
- **Doku:** [M3.7: Bedienung mit Symbolen](../Documentation/ui/ui-README.md#m37-bedienung-mit-symbolen), [Eckradien](../Documentation/ui/ui-README.md#eckradien)
- **Stand 25.10.2026: fertig** (Tickets #270–#277, Spec [#269](https://github.com/ghostcrawler24/Formwerk/issues/269)); im End-to-End-Test `demo-m3-7` ([#277](https://github.com/ghostcrawler24/Formwerk/issues/277)) bei 1280 × 800 px durchgespielt. Kein Attribut-Editor lief dort noch waagrecht über, auch nicht nach der Umstellung des Aufbau-Editors in [#275](https://github.com/ghostcrawler24/Formwerk/issues/275).

### M3.8 – KI: Gesprächsarchiv und Projektverständnis

- **Ziel:** Jedes KI-Gespräch bleibt als Datei erhalten, und die KI versteht das Projekt besser: Sie weiß, was sie kann und was ihr fehlt, liest die Projektdateien direkt und bekommt eine aus dem Code erzeugte Doku mit Beispielen; der Schreibweg über geprüfte Patches ist als Prototyp entschieden. Grundlage für den geplanten AI Harness, der Harness selbst ist nicht drin. Zwischenmeilenstein, beschlossen am 01.11.2026 (aus `verbesserungen_PW.md`, Verbesserungen 30.10.2026; Fragen und Antworten dort).
- **Umfang:**
  - **Gesprächsarchiv:** eine Datei pro Gespräch im Benutzerordner (`ai/chats/`, nie in Git, wie #220); *Neuer Chat* beginnt eine neue Datei, statt die alte zu überschreiben. JSON ist die Quelle, daraus erzeugt eine Markdown-Datei mit Kopf (Datum, Anbieter, Modell, Modus) und gekennzeichneten Abschnitten Nutzer / KI, Systemzeilen und Vorschläge als kurze Zeile (Titel, Entscheidung), Anhänge nur mit Namen. Alte Gespräche im Chat-Tab **nur lesen** und einzeln **löschen** (beide Dateien).
  - **Inventar:** Dokument „Was die KI kann und was fehlt“ (Werkzeuge, Befehle, Modi, Grenzen), gemessen an rund 10 festen Testaufträgen als Fixture (z. B. „Raum 4 × 5 m aus Wänden“, „alle Aussenwände 30 cm“), von Hand gegen Claude gelaufen: **zu Beginn** als Ausgangswert und **am Ende** nochmals, Vergleich von Erfolg und Tokens im Dokument.
  - **Lesen und Schreiben:** Die KI liest die JSON-Dateien des Projekts direkt. Der Schreibweg als **Patch** an den Dateien (Formwerk prüft **vor** dem Anwenden; Operationen mit Fachlogik wie Wand teilen, Ecke verschieben, Verschieben mit Subblöcken bleiben Befehle) wird in M3.8 nur als **Prototyp** an den Testaufträgen gebaut und als ADR entschieden; der volle Bau mit Approval-Vorschau, AI Access, Undo und Provenance kommt mit dem AI Harness.
  - **Doku für die KI aus dem Code:** eine Quelle (Rust-Doc-Kommentare und `GLOSSARY.md`) mit Begriffen, Regeln/Gültigkeit und Bedeutung der Felder; daraus erzeugt das Werkzeug `describe_type` für die integrierte KI sowie `AGENTS.md` und Schema im Projektordner für externe Agents. Diese schreibt Formwerk nur beim Anlegen des Projekts und beim Wechsel der Schema-Version (Version im Kopf), damit ein App-Update keinen Diff in Git erzeugt. Je Standard-Werkzeug ein Beispiel als **Golden Test** (Projekt vorher, Befehl, Projekt nachher), auf das die Doku verweist.
  - **Element-JSON:** Feld `description` pro Bauteil (freier Text von Nutzer oder KI), geht in die Übersicht der KI; die Übersicht zeigt dazu kompakt Länge, Höhe, Dicke, Aufbau und verbundene Wände (abgeleitet, nicht gespeichert).
  - **Nachtrag 02.11.2026 – KI-Testaufträge je Meilenstein** (aus `verbesserungen_PW.md`, Verbesserungen 01.11.2026): Die Testaufträge sind ein Test, den der Koordinator am Ende jedes Meilensteins mit KI-Bezug durchführt. Er läuft nie automatisch, nie in der CI und nie aus der UI. Es laufen nur die Aufträge, die im Meilenstein neu dazukommen (`milestone`, `FORMWERK_AI_TASKS_MILESTONE`); alte nur gezielt (`FORMWERK_AI_TASKS_IDS`). Modell ist `claude-sonnet-5-5`, höchstens 5 USD je Lauf. Jeder Auftrag wird ein Gespräch mit ✓/✗ im Archiv der App. Das Testprojekt liegt danach unter `ai/tests/project/`, und sein Verlauf zeigt die Läufe gruppiert, mit den früheren Ergebnissen je Auftrag. Neue Aufträge prüfen Zeichnen, räumliches Verständnis (Grundriss +x Osten, +y Norden; Schnitt, Ansicht und 3D mit z als Höhe), Masse, innen und aussen und Bearbeiten. Dafür nennt die Übersicht die Koordinaten der Bauteile. Tickets #293–#299 (#298 entfällt) im [Spec](https://github.com/ghostcrawler24/Formwerk/issues/279).
- **Im Spec zu entscheiden:** Größe und Reihenfolge der Tickets (`/to-spec`, `/to-tickets`); Format des Patches im Prototyp; Ort von `AGENTS.md` und Schema im Projektordner; die Testaufträge.
- **Nicht drin:** der AI Harness; der volle Patch-Schreibweg (Approval-Vorschau, Undo, Provenance, AI Access); alte Gespräche weiterführen; MCP-Server und Plugin für Claude Code/OpenAI; abgeleitete Werte oder Feld-Doku in `object.json`; Fragen zur Software aus der Doku ([#233](https://github.com/ghostcrawler24/Formwerk/issues/233)).
- **Fertig, wenn:** Zwei Gespräche nacheinander liegen als zwei JSON- und zwei daraus erzeugte Markdown-Dateien mit Nutzer- und KI-Abschnitten im Benutzerordner; das erste lässt sich im Chat-Tab lesen, das zweite löschen (beide Dateien weg); das Inventar zeigt die Testaufträge vorher und nachher im Vergleich; der Patch-Prototyp lehnt an den Testaufträgen einen ungültigen Patch vor dem Anwenden ab, und das ADR zum Schreibweg liegt vor; `describe_type` und die erzeugte `AGENTS.md` nennen Begriffe, Regeln und Felder, ein zweites Öffnen ohne neue Schema-Version ändert `AGENTS.md` nicht, und die Golden Tests je Standard-Werkzeug sind grün; ein Bauteil mit `description` erscheint so in der Übersicht der KI. Nachtrag: Der Lauf der neuen Aufträge von M3.8 steht im KI-Inventar, und seine Gespräche lassen sich im Verlauf des Testprojekts mit ✓/✗ lesen.
- **Doku:** [KI-Änderungsablauf](../Documentation/software-architektur/ki-aenderungsablauf.md), [KI-Chat](../Documentation/ui/ui-README.md#ki-chat), [Bauteil-Datei](../Documentation/text-basiertes-speichern/bauteil-datei.md), `GLOSSARY.md`
- **Stand 02.11.2026: fertig** – Nachtrag „KI-Testaufträge je Meilenstein“ mit Tickets #293–#297, #299 und #300 (#298 entfällt). Testaufträge prüfen nur Funktionen der aktuellen App, also keine Fenster und Türen. Lauf der 15 neuen Aufträge am 02.11.2026: 15 von 15 erreicht für 0,99 USD (`claude-sonnet-5-5`, Variante `lesen`). Die geänderten Aufträge liefen mit Kommentar der KI. Die Gespräche lassen sich im Verlauf des Testprojekts lesen, die Kommentare liegen unter `ai/tests/kommentare/`.
- **Beschluss 02.11.2026:** An der KI wird ausserhalb des AI Harness nichts mehr geändert; weitere Verbesserungen der KI kommen mit dem Harness. Er ersetzt die heutige Struktur (Kontext und Übersicht, Werkzeuge, AI Change Set, Testaufträge und ihr Lauf). Was M10 und M3.8 gebaut haben, dient ihm nur noch als Referenz und zur Optimierung. Offene KI-Punkte (u. a. Regel der Reparaturversuche, `baseOffset`/`topOffset` in den Kennwerten, Rolle einer Wand, Kontext der Nachfrage) stehen im [KI-Inventar](../Documentation/software-architektur/ki-inventar.md#folgerungen-für-den-ai-harness) und gehen an den Harness.
- **Präzisiert 22.11.2026:** Der Beschluss gilt weiter für die **Struktur** der KI (Agent-Loop, Memory, Kontext, AI Change Set, Testaufträge). Die **Werkzeugnutzung** ist davon ausgenommen: Jedes Werkzeug bringt seine KI-Befehle in seinem eigenen Meilenstein mit (Regel *KI-Werkzeuge je Werkzeug*); Decke, Fenster und Tür holt M5.1 nach. Der Harness ist jetzt der eigene Meilenstein M23.
- **Stand 01.11.2026: fertig** (Tickets #280–#291, Spec [#279](https://github.com/ghostcrawler24/Formwerk/issues/279), PR [#292](https://github.com/ghostcrawler24/Formwerk/pull/292)); im End-to-End-Test `demo-m3-8` ([#291](https://github.com/ghostcrawler24/Formwerk/issues/291)) durchgespielt. Testaufträge gegen `claude-sonnet-5-5`: vorher 8 von 10, nachher 9 von 10 (`heute`, `lesen`) und 7 von 10 (`patch`); Entscheid in [ADR 0012](adr/0012-lesen-direkt-schreiben-ueber-befehle.md): lesen direkt, schreiben über Befehle, Patch bleibt Prototyp. Zahlen und Folgerungen für den AI Harness im [KI-Inventar](../Documentation/software-architektur/ki-inventar.md).

### M4L – Minimal-Shell

- **Ziel:** Eine vereinfachte Grundanordnung, die den Layout-Vertrag erfüllt, damit M8, M10 und M11 ihre Panels einhängen können, ohne auf M4 zu warten.
- **Wann:** Am 21.10.2026 nach M3.2, vor M3.3 und M3.4.
- **Umfang:** Feste Grundanordnung (Topbar minimal, linkes Panel, Mitte mit Tabs, rechtes Panel, Statusleiste); Seitenpanels ein- und ausblenden; eine View pro Tab; Werkzeugleiste fest links; [Infobox](../Documentation/ui/ui-README.md#infobox) fest in der Topbar; Gestaltungsregeln und Eckradien.
- **Bedienung des Grundrisses (Nachtrag 21.10.2026):** Werkzeugleiste, Infobox, Rechtsklick-Menü, Rückgängig-Verlauf, Storey-Wechsler mit Durchscheinen, Navigation und Maßstab sind **wieder in M4L**. Der Partner hat sie im Branch `m4l-minimal-shell` (PR #97) gebaut, noch auf dem Stand vor M3; sie werden auf `main` portiert, das Backend bleibt auf dem Stand von M3.2 (einzige Ausnahme: die Namen der Undo-Schritte, nur lesend). Das Raster ist das Konstruktionsraster aus M3.2. Dazu kommen die Funktionen aus M3.1 und M3.2 in die neue UI: *Messen* in die Werkzeugleiste, Fang-Palette, Infobox nach Parameterliste ([#128](https://github.com/ghostcrawler24/Formwerk/issues/128)–[#132](https://github.com/ghostcrawler24/Formwerk/issues/132)). Die weitere Gestaltung bleibt in **M4** beim Partner.
- **Pragmatisch:** Alles muss funktionieren, aber nicht visuell ansprechend sein. Dialoge sind Parameterlisten ohne visuelle Darstellung; die Gestaltung kommt mit M4.
- **Nicht drin (bleibt für M4):** Snapping und Andock-Zonen, Anordnung pro Nutzer speichern, Split-Views, View auf zweitem Bildschirm, Werkzeugleiste an 4 Seiten.
- **Fertig, wenn:** Ein Test-Panel lässt sich links und rechts einhängen, Tabs öffnen und schließen sich, und beide Seitenpanels lassen sich ein- und ausblenden; Storey-Popup (M2) und Einstellungsdialog (M3) laufen darin unverändert.
- **Doku:** [Grundanordnung](../Documentation/ui/ui-README.md#grundanordnung), [Gestaltung](../Documentation/ui/ui-README.md#gestaltung-was-vermeiden)

### M4 – UI-Grundanordnung

- **Ziel:** Die Oberfläche hat ihre volle Grundanordnung und lässt sich per Snapping umstellen. **Unabhängig von allen Meilensteinen** (beschlossen am 21.10.2026): Der Partner baut M4 parallel auf dem Layout-Vertrag aus M1; ist es fertig, ersetzt es die Shell aus M4L. Der Layout-Vertrag bleibt, sodass alle Panels unverändert weiterlaufen. Kein anderer Meilenstein wartet auf M4.
- **Umfang:** Alles, was M4L auslässt: Snapping und Andock-Zonen, Panels frei umstellen, Anordnung lokal pro Nutzer, zurück zur Grundanordnung, Tabs mit bis zu 4 Split-Views, View auf zweitem Bildschirm, Werkzeugleiste an 4 Seiten, Infobox wahlweise in Topbar oder Statusleiste. **Bedienung des Grundrisses** kommt seit dem Nachtrag vom 21.10.2026 aus M4L ([UI](../Documentation/ui/ui-README.md#m4l-bedienung-des-grundrisses)); M4 übernimmt sie über den Layout-Vertrag, ebenso Zeiger, Titelleiste und Topbar aus M3.5 (seit 22.10.2026 vorgezogen) und Symbole, Eckradien und schmale Popups aus M3.7 (seit 23.10.2026 vorgezogen), und ergänzt die Einträge aus M3.3/M3.4 im Rechtsklick-Menü (z. B. *Ebene sperren*). **Visuelle Werkzeug-Popups** mit Vorschau in 2D und 3D, optionale Teile erst sichtbar, wenn sie eingeschaltet sind (siehe [Einstellungsdialog](../Documentation/ui/ui-README.md#einstellungsdialog)); sie bauen auf der Parameterliste aus M3 auf, ein Werkzeug nach dem anderen, sobald es gebaut ist. **Gestaltung** ([UI](../Documentation/ui/ui-README.md#verbesserungen-nach-m2)): reduziertes Farbkonzept (Weiß und Schwarzgrau, Orange nur als Akzent), Linien statt Kästen mit 1 px, eigene Schrift und festes 4-px-Raster, einheitliche Linien-Icons für die Werkzeugleiste.
- **Vorher entscheiden:** ob es eine Befehlsleiste (Strg+K) gibt; die UI-Doku schließt sie bisher aus.
- **Nicht drin:** Flow Mode (wird überarbeitet). Das Topbar-Design kommt vorgezogen mit M3.5.
- **Fertig, wenn:** Das rechte Panel per Ziehen nach links docken, App neu starten, die Anordnung ist erhalten; „Grundanordnung“ stellt sie wieder her; alle bis dahin eingehängten Panels laufen ohne Änderung weiter; Doppelklick auf eine Wand öffnet das visuelle Popup mit 2D- und 3D-Vorschau, und Einschalten des Sockels blendet seinen Abschnitt ein.
- **Doku:** [UI](../Documentation/ui/ui-README.md), [`Documentation/Refernez/formwerk-ui.html`](../Documentation/Refernez/formwerk-ui.html)

### M5 – Decke, Fenster, Tür

- **Ziel:** Die übrigen Werkzeuge der Priorität 1 außer der Treppe.
- **Umfang:** Decke/Boden mit Reference Side, Gefälle und Aussparungen durch Darüberzeichnen; Fenster und Tür als Subblocks der Wand mit Rahmen, Verglasung, Flügel, Aufschlag, Fensterbank, Türblatt, Zarge; eine Wandänderung, die ein Fenster ungültig macht, ist erlaubt und erzeugt eine Warnung.
- **Beschlossen in der Fragerunde vom 02.11.2026** (Details in der Doku unten, je Abschnitt *Beschlossen für M5*):
  - **Decke:** Umriss bearbeiten über die Pet Palette (Punkt einfügen, verschieben, löschen, Polygon addieren und abziehen); Kantenwinkel pro Kante; Kreis als Methode; Gefälle über einen Gefällepfeil mit der Höhe am Startpunkt und mehrere Gefälleflächen über Teilungslinien; Wand und Decke verschneiden nach der Baustoff-Priorität; Zauberstab für die Decke aus den Wänden (aus M13 vorgezogen); Mengen brutto, netto, Umfang, Kantenfläche, Volumen und pro Schicht. Ein Umriss, der sich selbst schneidet, und Gefälleflächen, die sich nicht treffen, sind ein Validation Error.
  - **Fenster und Tür:** Setzen wie in Archicad (Ankerpunkt, zweiter Klick für die Seite), entlang der Wand verschieben, in eine andere Wand ziehen, Multiplizieren entlang der Wand, Fang auf Wandmitte; Höhenbezug und Anker wählbar, die Tür standardmäßig ab Oberkante der Decke (berechnet); Breite und Höhe als Rohbaumaß mit Einbaufuge, lichtes Maß berechnet; Laibung gerade, schräg, mit Anschlag, schräger Sturz und Brüstung; Umschlag einer Wandschicht; Sehne in der Bogenwand; Fenster- und Türtypen als CAD-Attribute mit Überschreibung; überlappende Öffnungen sind ein Validation Error; Befehl *In Wand einpassen*; Panel *Prüfung* mit Klick zum Bauteil und Warnsymbol im Grundriss; Grundriss voll wie 1:50.
  - **Fenster:** Teilung mit Pfosten und Kämpfern, Fensterband, leeres Fenster.
  - **Tür:** zweiflügelig; Türblatt glatt, mit Glasausschnitt, Ganzglas; Bodenluft, einfacher Griff; Aufschlag-Symbol wählbar; Drehrichtung nach DIN.
  - **Formwerk-DNA:** Alles sind Parameter des Haupt-Nodes und seiner Teile, damit M11 sie ohne Umbau als Nodes zeigt. Einstellungsdialog aus der Parameterliste und Infobox wie bei der Wand; die visuelle Vorschau hängt M4 an. Normprüfungen (kleines Gefälle, schmale Tür) sind abschaltbare Hinweise mit Grenzwerten als Daten.
- **Kernel anpassen:** Fenster oder Tür, die nicht in die Wand passen, sind eine Validation Warning statt eines Validation Error (betroffene Tests anpassen); Decke als Polygon mit Aussparungen statt Rechteck aus `size`, dazu Kantenwinkel, Gefälle und Teilungslinien; Fenster- und Türtypen unter `cad/` mit `typeRef` und überschriebenen Werten; Körper von Rahmen, Glas, Türblatt und Zarge und das Loch in der Wand über `Difference` der `GeometryEngine`. Die ADRs 0022, 0074 und 0080 des alten Repos gelten nicht mehr; die neuen Entscheidungen kommen als ADRs aus den Specs.
- **Nachtrag 04.11.2026** (aus `verbesserungen_PW.md`, *Verbesserungen M5 A*; vor Teil B zu bauen): gebundene Wand setzt Versatz und Versatz oben auf 0 ([#323](https://github.com/ghostcrawler24/Formwerk/issues/323)); Bezugsgeschoss von Wand und Decke einstellbar, das Bauteil wandert mit ([#324](https://github.com/ghostcrawler24/Formwerk/issues/324)); Kopieren und Einfügen mit Strg+C/Strg+V an gleicher Stelle auf dem offenen Geschoss ([#325](https://github.com/ghostcrawler24/Formwerk/issues/325)); **aus M14 vorgezogen:** Umbau-Filter „Alle“, „Neu und Bestand“, „Abbruch und Bestand“ für die Sitzung in 2D und 3D ([#326](https://github.com/ghostcrawler24/Formwerk/issues/326)) und Stiftset „Umbau“ mit Neu rot, Abbruch gelb, Bestand schwarz ([#327](https://github.com/ghostcrawler24/Formwerk/issues/327)).
- **Zwei Specs:** A Decke ([#301](https://github.com/ghostcrawler24/Formwerk/issues/301), mit Umbau-Status, Deckschraffur und der neuen Operation „Schnitt mit einer Ebene“ der `GeometryEngine`), B Fenster und Tür ([#302](https://github.com/ghostcrawler24/Formwerk/issues/302), mit Typen, dem Ausbau des Panels *Prüfung* und der Demo `demo-m5`).
- **Nicht drin:** Eckfenster, Rund- und Bogenfenster, Schiebetür und Türblatt mit Füllung (M5.1); Randabschluss, Unterzug, Laibungsbekleidung, Storen, Sturz, Oberlicht und Seitenteil als Ergänzungs-Nodes (M11.2); einfachere Darstellungsstufen (M24, Darstellung der Saved View) und Öffnungslinien in Ansicht und Schnitt (M25); der übrige Zauberstab (2D-Konturen M13.1, Zonen und Wände aus Konturen M19). Die KI-Werkzeuge für Decke, Fenster und Tür und ihren Testauftrag `decke-fenster-tuer` hat M5.1 nachgeholt (Beschluss 22.11.2026).

- **Fertig, wenn:** Eine Decke mit Aussparung und zwei Gefälleflächen und eine Wand mit Fenster und Tür; die Wand wird so gekürzt, dass das Fenster herausragt, und das Fenster ist mit Warnung markiert und steht im Panel *Prüfung*, wo *In Wand einpassen* sie behebt. Eine Änderung am Fenstertyp ändert alle Fenster dieses Typs, und der Diff zeigt nur die Datei der Typen.
- **Doku:** [Decke](../Documentation/zeichenwerkzeuge/decke.md), [Fenster und Tür](../Documentation/zeichenwerkzeuge/fenster-tuer.md), [Fenster- und Türtypen](../Documentation/zeichenwerkzeuge/cad-attribute.md#fenster--und-türtypen), [Nodes der Werkzeuge](../Documentation/node-flow/werkzeug-nodes.md)

### M5.1 – Fenster- und Türformen, KI für Decke, Fenster und Tür

- **Ziel:** Die Sonderformen von Fenster und Tür, die in der Fragerunde vom 02.11.2026 ins MVP kamen und M5 zu groß machen würden. Dazu holt M5.1 die KI-Werkzeuge für Decke, Fenster und Tür nach: Heute kann die KI nur Wände anlegen (`CreateWall`, `CreateWalls`), ein Auftrag für eine Decke, ein Fenster oder eine Tür scheitert (Beobachtung von Pascal, 22.11.2026). Zwischenmeilenstein, beschlossen am 02.11.2026, erweitert am 22.11.2026.
- **Umfang:**
  - **Formen:** **Eckfenster** über eine verknüpfte Wandecke (mit Eckpfosten oder Ganzglasecke); **Rund- und Bogenfenster** (oberer Abschluss als Bogen oder ganz rund); **Schiebetür** vor der Wand laufend und in die Wand laufend; **Türblatt mit Füllung/Kassetten**.
  - **Subblock darf herausragen** (Beschluss 22.11.2026, [ADR 0018](adr/0018-subblock-darf-herausragen-muss-beruehren.md), ändert ADR 0016 und 0014): Ein Fenster oder eine Tür darf über Länge oder Höhe der Wand hinausragen und wird voll dargestellt; das ist weder Fehler noch Warnung, nur eine kleine Benachrichtigung im Einstellungsdialog, und erzeugt beim Merge keinen Widerspruch. Validation Error ist nur ein Subblock, der seinen Host nicht mehr berührt (`subblockDetached`). Ersetzt den Fehler `openingDoesNotFit` aus #352.
  - **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*), für Decke, Fenster und Tür samt den neuen Formen:
    - **Nutzung:** Decke anlegen mit Umriss (Polygon mit Bögen), Aussparungen, Dicke oder Aufbau, Bezugsgeschoss und Reference Side, auch über den Zauberstab aus den Wänden; Fenster und Tür in eine Wand setzen mit Wand, Lage entlang der Wand, Seite, Höhenbezug und Anker, Breite und Höhe als Rohbaumaß, Typ oder eigene Werte, Aufschlag und Drehrichtung.
    - **Bearbeitung:** Umriss der Decke (Punkt einfügen, verschieben, löschen, Polygon addieren und abziehen), Kantenwinkel, Gefälle mit Teilungslinien; Fenster und Tür entlang der Wand verschieben, in eine andere Wand ziehen, entlang der Wand multiplizieren, *In Wand einpassen*, Typ wechseln oder Werte überschreiben; Fenster- und Türtypen unter `cad/` ändern.
    - **Erkennung:** Die Übersicht nennt Decken mit Umriss, Fläche, Dicke, Gefälle und Geschoss und Fenster und Türen mit Wand, Lage entlang der Wand, Brüstung, Breite, Höhe, Typ und Aufschlag sowie die Warnungen aus dem Panel *Prüfung*; `select_by_criteria` findet sie nach Bauteilart, Typ, Wand und Geschoss.
    - **Verständnis:** `describe_type` und `AGENTS.md` erklären Decke, Fenster, Tür und ihre Typen (Begriffe, Felder, Regeln wie „überlappende Öffnungen sind ein Validation Error“, „ein Fenster, das aus der Wand ragt, ist erlaubt, ohne Fehler und Warnung“ und „ein Fenster, das seine Wand nicht berührt, ist ein Validation Error“ ([ADR 0018](adr/0018-subblock-darf-herausragen-muss-beruehren.md))); Golden Test je Werkzeug; die KI weiß, welche Seite einer Wand innen und aussen ist und auf welchem Geschoss eine Decke liegt.
- **Nachtrag 22.11.2026** (Funde aus dem echten KI-Lauf mit Haiku 5.5 und den vollen Suiten, Beschluss des Nutzers): Höhenbezug „Oberkante Decke“ der Tür nimmt die Decke unter der Tür ([#448](https://github.com/ghostcrawler24/Formwerk/issues/448)); `exteriorDirection` der Tür ist die Außenseite der Wand, die Aufschlagrichtung heißt `swingDirection` ([#449](https://github.com/ghostcrawler24/Formwerk/issues/449)); UI-Tests warten auf den Undo-Titel ([#450](https://github.com/ghostcrawler24/Formwerk/issues/450)); die Spur zählt Zeit außerhalb des Grundrisses nicht mehr als Verweilen, damit ist der wackelige Schritt „Teilungslinie“ in `demo-m5` behoben ([#451](https://github.com/ghostcrawler24/Formwerk/issues/451)). Die Höchstzahl der Runden eines KI-Auftrags ist nicht mehr fest 10, sondern im Chat einstellbar (1–100, Standard 10, pro Nutzer gespeichert) ([#452](https://github.com/ghostcrawler24/Formwerk/issues/452)). Echte KI-Tests laufen nur noch gegen die echte API mit Haiku 5.5; M5.1 hat dafür den Testauftrag `decke-fenster-tuer`.
- **Fertig, wenn:** Ein Fenster in einer Brüstungswand von 1,20 m ragt oben heraus, wird voll dargestellt, und sein Einstellungsdialog zeigt die Benachrichtigung, ohne Eintrag im Panel *Prüfung*; ein Fenster, das die Wand nicht mehr berührt, ist blockiert. Ein Eckfenster läuft über eine verknüpfte Wandecke und passt sich an, wenn eine der beiden Wände dicker wird; ein Rundbogenfenster und eine in die Wand laufende Schiebetür erscheinen in Grundriss und 3D. Im Approval Mode legt die KI (Test ohne Netz) über einem Raum aus vier Wänden eine Decke an, setzt in die Südwand ein Fenster und in die Ostwand eine Tür, macht das Fenster breiter und verschiebt die Tür; die Übersicht nennt danach Fenster und Tür mit ihrer Wand und Lage. Im echten Fenster gelingt Pascal derselbe Auftrag im Chat.
- **Doku:** [Fenster und Tür](../Documentation/zeichenwerkzeuge/fenster-tuer.md#beschlossen-für-m5), [Decke](../Documentation/zeichenwerkzeuge/decke.md), [KI-Änderungsablauf](../Documentation/software-architektur/ki-aenderungsablauf.md)

### M5.2 – Nachbesserungen nach M5 und M5.1

- **Ziel:** Was nach M5 und M5.1 offen geblieben ist und was die Prüfung von Doku und Plan vom 23.11.2026 als veraltet gefunden hat, ist behoben, bevor M5.3 die Struktur umbaut und neue Werkzeuge dazukommen. Zwischenmeilenstein, beschlossen am 23.11.2026; kommt direkt nach M9.3.
- **Umfang:**
  - **Offene Punkte:** Der Einstellungsdialog einer View auf einem anderen Branch ist nur lesbar wie ihre Infobox (offen seit dem Code-Review von M8 Teil B, siehe [M8](#m8--git-lokal-branch-verlauf-merge)). Der Markierungsbereich begrenzt auch das Bearbeiten: Verschieben, Kopieren und Ausschneiden wirken nur auf die Bauteile darin (in der [UI](../Documentation/ui/ui-README.md#auswahl-nach-archicad) unter *Markierungsbereich* als „nicht gebaut“ vermerkt).
  - **Decke wie die Wand:** Oberfläche pro Seite, Konturstift und Linientyp der Kontur, in Einstellungsdialog, Infobox und Werkzeug-Voreinstellung.
  - **Eine Diff-Farbpalette** (Beschluss 23.11.2026): Merge und Vergleich (Compare Mode) nehmen dieselben Farben aus der Arbeitsumgebung statt zwei verschiedener Paletten.
  - **Veraltete Doku** aus der Prüfung vom 23.11.2026, soweit sie nicht schon mit den Beschlüssen vom selben Tag nachgeführt ist: „nicht gebaut“ bei Gebautem (u. a. KI-Änderungsablauf, KI-Inventar, UI-README, Werkzeugseiten); Ablage der Provenance unter `provenance/<quelle>/…` an allen Stellen; Zahlen und Tabellen in `project-kernel.md`, `rendering-export.md` und `ordnerstruktur.md` (IDs, Darstellung, Overrides); Trait-Tabelle der Software-Architektur; Spalte „ersetzt durch“ in `mvp.md`; Feldtabellen der Werkzeugseiten (Umbau-Status, Beschreibung); reservierte Tastenkürzel; fehlende Begriffe im Glossar. Die ADR-Nachträge gehören zu M5.3.
  - **Nach Absprache:** Punkte aus `Verbesserungen/verbesserungen_PW.md` (Abschnitt „Noch Offen“), die M5 oder M5.1 betreffen; welche, entscheidet Pascal vor dem Spec.
- **Kernel anpassen:** neue Felder der Decke mit Standard, damit alte Projekte ohne Umschreiben gültig bleiben.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Die KI setzt Oberfläche pro Seite, Konturstift und Linientyp der Decke; Übersicht und `describe_type` nennen die neuen Felder.
- **Nicht drin:** Umbau der Struktur und ADR-Nachträge (M5.3); neue Werkzeuge.
- **Fertig, wenn:** Der Einstellungsdialog einer Wand in der View auf einem anderen Branch zeigt ihre Werte und lässt nichts ändern; mit einem Markierungsbereich verschiebt Verschieben nur die Wände darin; eine Decke bekommt oben eine andere Oberfläche als unten und einen eigenen Konturstift, und der Diff zeigt nur diese Felder; Merge und Vergleich zeigen ein hinzugefügtes Bauteil in derselben Farbe, und eine geänderte Farbe in der Arbeitsumgebung gilt in beiden; die Doku-Stellen aus der Prüfung sind nachgeführt.
- **Doku:** [Decke](../Documentation/zeichenwerkzeuge/decke.md), [UI-README](../Documentation/ui/ui-README.md), [Vergleich und Kommentare](../Documentation/git-struktur/git-struktur-README.md#vergleich-und-kommentare)

### M5.3 – Struktur verbessern vor M11

- **Ziel:** Ein neues Werkzeug entsteht nach einem festen Rezept, und der art-spezifische Code steckt an einer Stelle, bevor M6, M7, M24, M11 und die weiteren Werkzeuge neue Arten und Records daraufsetzen. Wie M3.6 **kein neues Verhalten** für den Nutzer, außer der Migration der Freiform. Zwischenmeilenstein, beschlossen am 23.11.2026 (aus der Prüfung von Doku und Plan).
- **Umfang:**
  - **Rezept** `docs/agents/neues-werkzeug.md`, zugleich die Checkliste der Regel *Werkzeug-Muster*: Modul der Art → `ProjectChange` und Befehls-Beschreibung → Operation im Orchestrator und Anbindung → `ProposedChange` mit Beispiel → Körper und Flächennamen → `ComponentSource` → Tool Registry und Edit Action → Mock und Paritätstest → `describe_type`, Kennwerte und Kriterien → Testauftrag → Glossar und ADR; in der UI Methode, Segment-Palette, Infobox (Werkzeug und Auswahl), Einstellungsdialog, Pet Palette, Voreinstellung, Typ, Kürzel und Symbol.
  - **Werkzeug-Muster prüfbar:** Ein Test über die Tool Registry schlägt fehl, wenn einem Werkzeug ein Teil des Musters fehlt (z. B. Symbol, Voreinstellung, Abschnitt *KI* in der Werkzeugseite).
  - **ADR-Nachträge:** [0004](adr/0004-typisierte-wandparameter-vom-kernel.md) typisierte Parameter und Cache-Key (mit den referenzierten Records) je Art statt nur für die Wand, als Grundlage für den Element-Verweis in M11; [0006](adr/0006-geometry-engine-mit-allgemeinen-operationen.md) heutige Operationen, Schnittmenge `Intersection`, Objekt-Mesh ohne Solid als Ausnahme; [0007](adr/0007-flaechen-tragen-namen.md) Tabelle der Flächennamen je Art (für Fenster und Tür bisher nur in der Werkzeugseite) und `Intersection`; [0010](adr/0010-modul-pro-bauteilart.md) Pflichtmethoden des Moduls (`kind`, `id_prefix`, Regeln) und heutige Dateien; [0012](adr/0012-lesen-direkt-schreiben-ueber-befehle.md) überholte Stellen zu M5; [0015](adr/0015-typen-mit-ueberschreibung.md) Typen für alle Arten.
  - **Typen-Mechanik allgemein** (Beschluss 23.11.2026, [ADR 0020](adr/0020-grundsaetze-des-node-graphen.md)): `opening/types.rs` wird `component/types.rs`; jede Art entscheidet in ihrem Spec, ob sie Typen hat.
  - **Benennung Haupt-Node:** Wo der Code Layer, Umbau-Status und Beschreibung „Parameter des Haupt-Node“ nennt (u. a. `renovation.rs`, `description.rs`), heißen sie Felder des Elements, wie ADR 0020 es festlegt.
  - **Art-spezifischer Code hinter dem Component Module:** Die `match` über Bauteilarten in `intersection_group.rs`, `criteria.rs`, `derived_outputs.rs`, `connection.rs`, `derivation.rs` und im Orchestrator in `parameters.rs` und `tool_presets.rs` wandern hinter `ComponentModule`/`ComponentSource`, sodass [ADR 0010](adr/0010-modul-pro-bauteilart.md) wieder stimmt.
  - **column und beam** aus `ComponentKind` und aus der Rollen-Regel (`role` in `representation.rs`) nehmen; Stütze und Balken sind seit 13.10.2026 nicht im MVP.
  - **`freeform` als eigene Art** (Beschluss 23.11.2026): Die Freiform heißt im Code `freeform` (`freeform-001`) statt `GenericObject`; das Objekt behält `genericObject`; `genericObject` mit `kind: primitive` entfällt (Fixture und Tests). Migration beim Laden: Ordner, `id` und Verweise wechseln einmal, die alte ID steht in der Zuordnungstabelle aus M9.3.
  - **Ein Vertrag für Voreinstellung, Methode und Infobox:** ein Weg für Werkzeug-Voreinstellungen statt `presets` und `componentPresets`, ein Feld *Methode* statt drei eigener (Wand, Decke, Fenster); Fenster und Tür zeigen beim aktiven Werkzeug die Werte ihrer Voreinstellung in der Infobox wie die Wand.
  - **Agent Guide:** Pfad der Provenance (`provenance/ai/` statt `provenance.jsonl`) und Stellen im Widerspruch zu [ADR 0017](adr/0017-agent-doku-nicht-im-projektordner.md) berichtigen; Version des Agent Guide +1.
  - **Werkzeugseiten:** Abschnitt *KI*, Feldtabelle, Flächennamen und Voreinstellung für Wand, Decke, Fenster und Tür nachtragen.
- **Vorgehen** wie M3.6: `/code-review` auf Standards über den Bestand seit M3.6, dann `/to-spec` und `/to-tickets` mit einem Ticket je Punkt.
- **Regeln:** Tests an den Seams aus [ADR 0001](adr/0001-teststrategie.md) bleiben grün und möglichst unverändert; ändert ein Umbau eine Seam, nennt das Ticket es ausdrücklich.
- **Nicht drin:** neue Werkzeuge; Node-Graph der Freiform (M11); übrige veraltete Doku (M5.2).
- **Fertig, wenn:** `docs/agents/neues-werkzeug.md` liegt vor, der Test des Werkzeug-Musters ist für Wand, Decke, Fenster und Tür grün und wird rot, wenn ein Teil fehlt; der PR zeigt an einer neuen Bauteilart, dass sie außerhalb ihres Moduls nur die Stellen berührt, die das Rezept nennt; ein Projekt mit einer alten Freiform öffnet sie als `freeform-001`; `ComponentKind` kennt column und beam nicht mehr; Fenster und Tür zeigen beim aktiven Werkzeug die Voreinstellung in der Infobox; die ADR-Nachträge sind geschrieben; Rust-Workspace, clippy, `npm test` und alle E2E-Demos sind grün.
- **Doku:** [ADR 0010](adr/0010-modul-pro-bauteilart.md), [ADR 0015](adr/0015-typen-mit-ueberschreibung.md), [ADR 0020](adr/0020-grundsaetze-des-node-graphen.md), [Freiform]
(../Documentation/zeichenwerkzeuge/freiform.md), [Objekt](../Documentation/zeichenwerkzeuge/objekt.md), `GLOSSARY.md`

### M6 – Treppe

- **Ziel:** Die Treppe als letztes Werkzeug der Priorität 1, gebaut nach dem Rezept und dem Werkzeug-Muster aus M5.3.
- **Umfang** ([Treppe](../Documentation/zeichenwerkzeuge/treppe.md)): Formen gerade, L und U mit Podest (gewendelte Stufen und Spindeltreppe experimentell); Zeichnen über die Lauflinie; Laufbreite; Geschosskopplung vom Bezugs- bis zum oberen Geschoss mit Versatz; Steigung und Auftritt über Zielsteigung oder Schrittmaßregel; massiv oder Wangentreppe; Stufen; Podeste an jedem Knick; einfacher Handlauf; Grundriss mit Bruchlinie, Lauflinie und Stufennummern.
- **Kernel anpassen:** Treppe als Modul nach [ADR 0010](adr/0010-modul-pro-bauteilart.md) und Eintrag in `ComponentKind`.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Treppe anlegen zwischen zwei Geschossen (Form, Lauf, Steigung, Breite, Antritt), Parameter ändern; die Übersicht nennt Geschosse, Lauflinie und Steigungsverhältnis; `describe_type` erklärt die Treppe mit ihren Regeln.
- **Im Spec zu entscheiden:** `type` und Feldnamen; welche Schnitthöhe die Bruchlinie nimmt, bis M25 die Schnitthöhe der View bringt.
- **Nicht drin:** Verknüpfung mit der Decke und der Knopf „Deckenausschnitt erzeugen“ (Beschluss 23.11.2026): Den Deckenausschnitt zeichnet man von Hand als [Aussparung](../Documentation/zeichenwerkzeuge/decke.md#aussparungen-deckenausschnitt); verknüpft wird er erst in M20 als Durchbruch bei der Decke mit Element-Verweis auf die Treppe. Geländer und Holmtreppe (zurückgestellt), Normprüfer (nach dem MVP).
- **Fertig, wenn:** Eine Treppe verbindet zwei Storeys, ihre Parameter sind im Einstellungsdialog änderbar, und Grundriss und 3D zeigen sie; der Deckenausschnitt darüber entsteht von Hand als Aussparung. Die KI legt im Test ohne Netz eine Treppe vom Erdgeschoss ins Obergeschoss an und ändert ihre Breite.
- **Doku:** [Treppe](../Documentation/zeichenwerkzeuge/treppe.md), [Nodes der Werkzeuge](../Documentation/node-flow/werkzeug-nodes.md)

### M7 – Blöcke und Verschachtelung

- **Ziel:** Blöcke und Subblocks beliebig tief, flach im Ordner des Blocks abgelegt, mit Promotion bei Bedarf.
- **Kernel anpassen:** Ein Subblock darf Host sein (heute nur ein Block); die Regel „nur window und door sind Subblock“ für Promotion öffnen; prüfen, dass alle Subblocks im Ordner ihres obersten Blocks liegen und `hostRef` keine Zyklen bildet; Löschen über alle Ebenen; Cache-Key über die ganze Host-Kette.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Block anlegen, Subblock fördern (Promotion), Bauteile in einen Block nehmen; die Übersicht zeigt die Host-Kette, `read_component` und `select_by_criteria` gehen über alle Ebenen; `describe_type` erklärt Block, Subblock und `hostRef`.
- **Fertig, wenn:** Ein Fensterrahmen bekommt einen eigenen Subblock (Promotion), die Dateien liegen flach im Ordner der Wand, und Löschen der Wand löscht alles darunter. Die KI fördert im Test ohne Netz denselben Fensterrahmen und nennt danach seine Host-Kette.
- **Doku:** [Verschachtelung](../Documentation/text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung), [Ordnerstruktur](../Documentation/text-basiertes-speichern/ordnerstruktur.md)

### P2 – Prototyp: Merge pro Bauteil

- **Frage:** Wie sieht Konfliktlösung pro Bauteil auf dem Textformat aus, inkl. Umnummerierung von IDs und Abhängigkeitsreihenfolge (Fenster nach Wand)?
- **Fertig, wenn:** Zwei Branches ändern dieselbe Wand und ihr Fenster unterschiedlich, der Prototyp löst den Konflikt pro Bauteil, und das Zustandsmodell ist als ADR festgehalten.
- **Ergebnis** (18.11.2026, [#351](https://github.com/ghostcrawler24/Formwerk/issues/351)): [ADR 0016](adr/0016-merge-pro-bauteil-in-zwei-schritten.md) Merge pro Bauteil in zwei Schritten; Prototyp auf dem Branch `prototype/p2-merge-pro-bauteil`.
- **Doku:** [Merge und Konflikte](../Documentation/git-struktur/git-struktur-README.md#merge-und-konflikte)

### M8 – Git lokal: Branch, Verlauf, Merge

- **Ziel:** Model Branches anlegen, wechseln, vergleichen und mit Konfliktlösung mergen; Verlauf als Grafik im linken Panel.
- **Kernel anpassen:** Die Change Summary vergleicht pro Bauteil und Parameter statt über den Text (heute zählt reine Formatierung als Änderung, und neue Storey-Felder bleiben unsichtbar); Typ-Präfix der ID prüfen; Umnummerieren beim Merge im Provenance Log festhalten.
- **Merge nach [ADR 0016](adr/0016-merge-pro-bauteil-in-zwei-schritten.md)** (aus P2, 18.11.2026): Der Ziel-Branch ist der Grundbaustein; Schritt 1 bestätigt seine Änderungen seit dem gemeinsamen Stand (behalten / zurücknehmen), Schritt 2 bearbeitet, was hereinkommt (übernehmen / nicht, bei Widerspruch wählen), Host vor Subblock; drei Grundrisse (Ziel, hereinkommend, Ergebnis nach beiden Schritten). Vorlage ist das Zustandsmodell im Prototyp auf `prototype/p2-merge-pro-bauteil`.
- **Erstes Ticket:** [#352](https://github.com/ghostcrawler24/Formwerk/issues/352) Ein Subblock, der nicht in seinen Host passt, ist ein Fehler statt einer Warnung (ändert [ADR 0014](adr/0014-warnung-statt-sperre.md)).
- **Zwei Specs:** A Git ([#354](https://github.com/ghostcrawler24/Formwerk/issues/354), Tickets #352, #356–#371, mit der Demo `demo-m8`), B Vergleich und Kommentare ([#355](https://github.com/ghostcrawler24/Formwerk/issues/355), Tickets #382–#397, baut auf der Change Summary pro Parameter und dem Lesen von Ständen aus Commits auf).
- **Stand (18.11.2026):** Teil A ist gebaut: Subblock, der nicht passt, als Fehler; Typ-Präfix der ID; Change Summary pro Parameter mit CAD-Attributen; Panel *Git* links mit Working Changes, Model Commit mit Titel und Beschreibung, Branches (anlegen, wechseln, auch mit Working Changes, löschen) und Verlauf als Grafik; Merge pro Bauteil in zwei Schritten mit Widerspruch pro Parameter, gelöscht gegen geändert, drei Grundrissen, Prüfung und Nachbesserungen des Ergebnisses, Umnummerieren gleicher neuer IDs, CAD-Attributen, Einstellungen und übrigen Dateien, Merge-Commit und Provenance-Datei unter `provenance/merge/` ([Git-Struktur › Stand](../Documentation/git-struktur/git-struktur-README.md#stand)). Die Demo `demo-m8` (`app/e2e/demo-m8.e2e.ts`) spielt „Fertig, wenn“ in der gebauten App durch und prüft danach im Projektordner Merge-Commit mit zwei Eltern, Wandhöhe, Lage des Fensters und die eine Provenance-Datei. Teil B ist offen.
- **Nachtrag 19.11.2026 (Verbesserungen M8, Darstellung wie VS Code):** Verlauf mit durchgehenden, gebogenen Linien ([#373](https://github.com/ghostcrawler24/Formwerk/issues/373)); Working Changes mit Commit im Panel und einklappbaren Bauteilen ([#374](https://github.com/ghostcrawler24/Formwerk/issues/374)), lesbare Werte für Lage und Anschlüsse ([#375](https://github.com/ghostcrawler24/Formwerk/issues/375)); Branch-Knopf statt Abschnitt Branches, Kopfzeile des Verlaufs mit Icons, verstellbare Höhe ([#376](https://github.com/ghostcrawler24/Formwerk/issues/376)); Merge-Liste im Tab MERGE links ([#377](https://github.com/ghostcrawler24/Formwerk/issues/377)), Splitscreen mit großem Ergebnis und Vollbild ([#378](https://github.com/ghostcrawler24/Formwerk/issues/378)), Ansichten auch in 3D ([#379](https://github.com/ghostcrawler24/Formwerk/issues/379)); Provenance-Datei sperrt den Merge nicht ([#380](https://github.com/ghostcrawler24/Formwerk/issues/380)); `demo-m8` und Doku ([#381](https://github.com/ghostcrawler24/Formwerk/issues/381)). Push, Pull und Fetch im Panel kommen mit M9.
- **Stand (19.11.2026):** Der Nachtrag ist gebaut (#373–#380). Die Demo `demo-m8` spielt denselben Fall jetzt über die neue Darstellung: Model Commit aus den Feldern *Titel* und *Beschreibung* im Panel, die Höhe in der aufgeklappten Zeile der Wand, Branch anlegen und wechseln über die Liste des Branch-Knopfs, Merge-Start per Rechtsklick dort, die Liste des Merge im Tab *Merge* links, Ziel und hereinkommend im Splitscreen (eine Ansicht auf 3D und zurück), danach das Ergebnis als große Ansicht, im Verlauf eine Linie und eine Kurve vom Merge-Commit zu seinen Eltern. Die Prüfungen im Projektordner sind unverändert.
- **Stand (19.11.2026, Teil B):** Teil B ist gebaut ([#355](https://github.com/ghostcrawler24/Formwerk/issues/355), Tickets #382–#397): Compare Mode im Grundriss und in 3D mit Farben und wählbarer Basis, View auf einen Branch (nur lesbar, folgt dem Branch, Auswahl übernehmen, Überlagerung), Kommentare an Bauteilen mit Sprechblase, Antworten, Erledigt und Merge, Notizblock mit Verweisen. Die Demo `demo-m8-vergleich` ([#397](https://github.com/ghostcrawler24/Formwerk/issues/397)) spielt es durch: Wand und Fenster auf `main` und `variante` (Fenster verschoben, neue Wand), View auf `variante`, Compare Mode dieser View gegen `main` (neue Wand hinzugefügt, Fenster geändert), die neue Wand übernommen, Kommentar und Notiz mit `#wall-002`, Model Commit, `git show --stat` mit Dateien unter `objects/`, `comments/` und `notes/`.
- **Stand 20.11.2026: fertig** (Spec A [#354](https://github.com/ghostcrawler24/Formwerk/issues/354) mit PR [#372](https://github.com/ghostcrawler24/Formwerk/pull/372), Spec B [#355](https://github.com/ghostcrawler24/Formwerk/issues/355) mit PR [#399](https://github.com/ghostcrawler24/Formwerk/pull/399)); Code-Review von Teil B mit Fix-Runde: festgelegte View auf dem aktuellen Branch bearbeitbar, jeder Tab mit seinem Branch, View auf Branch als Selection Target mit Infobox nur lesbar, gemeinsamer Kopf des Vergleichs mit Symbolknöpfen. Offen geblieben: Einstellungsdialog einer View auf einem anderen Branch nur lesbar (die Infobox ist es).
- **Fertig, wenn:** Der Fall aus P2 läuft in der App: zwei Branches, Widerspruch an einer Wand, Schritt 1 und 2 mit den drei Grundrissen, Merge-Commit im Verlaufsbaum sichtbar.
- **Doku:** [Git-Struktur](../Documentation/git-struktur/git-struktur-README.md), [Linkes Panel](../Documentation/ui/ui-README.md#linkes-panel-navigator-und-git)

### M9 – GitHub: Push/Pull, Issues

- **Umfang:** OAuth im Browser, Zugang im Schlüsselbund; Push/Pull (mit Push, Pull und Fetch als Icons in der Kopfzeile des Verlaufs im Panel Git, wie VS Code, Nachtrag M8 vom 19.11.2026); verständliche Meldung bei abgelehntem Push; Issues anzeigen und erstellen mit `#id`-Links auf Bauteile.
- **Spec:** [#404](https://github.com/ghostcrawler24/Formwerk/issues/404), Tickets #405–#416, mit dem Comment Thread ↔ Issue aus *Erweiterungen bestehender Meilensteine*.
- **Stand 21.11.2026: fertig** (PR [#417](https://github.com/ghostcrawler24/Formwerk/pull/417)): Mit Remote/GitHub verbinden, Push, Fetch und Pull (vorspulen oder Merge pro Bauteil) als Icons im Verlauf, ↑/↓ am Branch-Knopf, `origin/<Branch>` im Verlauf; Klonen über *Von GitHub öffnen…* (Menü *Projekt* und Startbildschirm); Anmeldung mit dem Device Flow, Zugang im Schlüsselbund, *Einstellungen › Konten*; Tab *Issues* mit Links auf Bauteile (wechselt das Geschoss), Issue anlegen, Issues am Bauteil (alte IDs über das Provenance Log, nur wenn die ID im Modell fehlt), Comment Thread mit Issue verknüpfen (Feld `issue`). Code-Review mit Fix-Runde. Die Demo `demo-m9` spielt zwei Rechner gegen ein lokales Bare-Repository mit einem GitHub-Fake durch. Client-ID der OAuth App „Formwerk“: erledigt mit M9.1 (Anmeldung im Browser statt Device Flow, Client-ID und Secret im Build). Offen: bei 403 nennt die Meldung den Grund von GitHub nicht (libgit2 gibt ihn nicht weiter).
- **Fertig, wenn:** Zwei Computer bearbeiten dasselbe Projekt über GitHub, und ein Issue „#wall-001 zu dünn“ wählt per Klick die Wand aus.
- **Doku:** [Umfang im MVP (Git)](../Documentation/git-struktur/git-struktur-README.md#umfang-im-mvp)

### M9.1 – Mit GitHub anmelden im Browser

- **Ziel:** Die Anmeldung bei GitHub läuft wie in VS Code: Knopf *Mit GitHub anmelden*, der Browser öffnet sich, der Nutzer bestätigt, und Formwerk ist angemeldet. Kein Code zum Abtippen mehr. Zwischenmeilenstein, beschlossen am 21.11.2026; löst den offenen Punkt „Client-ID der OAuth App“ aus M9.
- **Umfang:** OAuth im Browser mit PKCE und `state` statt Device Flow; Empfänger auf `127.0.0.1` in `remote-github`; Client-ID und Client Secret als Build-Variablen (`FORMWERK_GITHUB_CLIENT_ID`, `FORMWERK_GITHUB_CLIENT_SECRET`, nie im Repo); der Knopf *Mit GitHub anmelden* an allen Stellen (*Konten*, Panel *Git*, Tab *Issues*, *Von GitHub öffnen…*, nach abgelaufenem Zugang); Warten mit *Browser erneut öffnen* und *Abbrechen*; danach geht es dort weiter, wo der Nutzer war.
- **Spec:** [#418](https://github.com/ghostcrawler24/Formwerk/issues/418), Tickets #419–#421.
- **Fertig, wenn:** Ein Nutzer meldet sich mit einem Klick im Browser an und landet wieder in Formwerk; abgelehnt, abgebrochen und abgelaufen zeigen eine verständliche Meldung; ein Build ohne Client-ID und Secret meldet, dass die Anmeldung nicht eingerichtet ist. Kein Test braucht Internet.
- **Stand 21.11.2026: fertig** (PR [#422](https://github.com/ghostcrawler24/Formwerk/pull/422)): Anmeldung im Browser mit Empfänger auf `127.0.0.1`, PKCE und `state`; Knopf *Mit GitHub anmelden* in *Konten*, Panel *Git*, Tab *Issues*, *Von GitHub öffnen…* und nach abgelaufenem Zugang, danach geht es dort weiter; Formwerk kommt nach der Anmeldung in den Vordergrund. Code-Review mit Fix-Runde. Die echte Anmeldung gegen GitHub prüft Pascal von Hand in einem Build mit Client-ID und Secret.
- **Doku:** [ADR 0008](adr/0008-netzzugriff-nur-in-den-adapter-crates.md) (Nachtrag 21.11.2026), [GitHub-Konto in der UI](../Documentation/ui/ui-README.md), [Umfang im MVP (Git)](../Documentation/git-struktur/git-struktur-README.md#umfang-im-mvp), [Bauen](../app/README.md#desktop-app-bauen-und-starten)

### M9.2 – Nachbesserungen nach M9.1

- **Ziel:** Sechs Verbesserungen aus der Liste des Nutzers vom 21.11.2026, damit Formwerk sich im Alltag runder anfühlt. Zwischenmeilenstein, beschlossen am 21.11.2026.
- **Umfang:** Seitenpanels in der Breite ziehen (Trenner mit Griff wie VS Code, Breite bleibt über einen Neustart); Verlauf im Panel *Git* mit zwei Zeilen je Commit und Hover-Popup wie VS Code; kein Dialog und kein Popup scrollt horizontal (*Konten* zuerst, #400); Fenster-Vorschau auch auf einer Wand ohne Öffnung (#401); Einfügen an derselben Stelle mit Hinweis „liegen genau auf ihren Originalen“; Panel *Git* ohne doppelten Kopf, Branch-Knopf in der Kopfzeile des Verlaufs und nur zum Wechseln.
- **Spec:** [#423](https://github.com/ghostcrawler24/Formwerk/issues/423), Tickets #424, #425, #400, #401, #426, #427 (#427 wartet auf #425).
- **Fertig, wenn:** Alle sechs Tickets erfüllt, die Prüfungen im echten Fenster (Bilder: *Konten* ohne horizontales Scrollen, blaue Kontur auf einer Wand ohne Fenster) gemacht; Rust-Workspace, `npm test` und die Demos grün.
- **Stand 21.11.2026: fertig** (PR [#428](https://github.com/ghostcrawler24/Formwerk/pull/428)): Trenner der Seitenpanels (`layout/Separator.tsx`, auch im Panel *Git*); Verlauf zweizeilig mit Hover-Popup (`CommitHover.tsx`); Regel `.dialog`/`.popup` gegen seitliches Scrollen, geprüft im E2E `no-sideways-scroll` über alle registrierten Dialoge; Vorschauen und Auswahl über dem Grundriss (Ursache: opake Materialien vor transparentem Grundriss); Hinweis nach *Einfügen* nur, wenn die Originale noch an ihrer Stelle liegen; Panel *Git* ohne doppelten Kopf, Branch-Knopf in der Kopfzeile des Verlaufs; Nachtrag #429 nach der Prüfung im echten Fenster: getrennte Flächen der Shell mit weißem Spalt, Rand, Ecken `--radius-l` und Griff ⋮; Nachtrag #430: Infobox nur bei Bedarf als eigene Fläche, Auswahlmethode als Symbolknopf in der oberen Leiste, keine durchgehende Linie unter der Topbar. Code-Review mit Fix-Runde; `npm test`, `demo-m3`, `demo-m8`, `demo-m8-vergleich`, `demo-m9` und `no-sideways-scroll` grün; kein Rust geändert. Die Prüfung im echten Fenster macht Pascal von Hand.
- **Doku:** [UI-README](../Documentation/ui/ui-README.md)

### M9.3 – ID-System und Git-Szenarien

- **Ziel:** Jedes Objekt hat eine ID, die sich nach dem ersten Ankommen in `main` nie mehr ändert, und alle Abläufe mit Git und GitHub sind mit diesen IDs durchgespielt. Ersetzt das Umnummerieren beim Merge ([ADR 0016](adr/0016-merge-pro-bauteil-in-zwei-schritten.md), [#367](https://github.com/ghostcrawler24/Formwerk/issues/367)) vollständig. Zwischenmeilenstein, beschlossen am 23.11.2026; kommt **als Allererstes** vor allen anderen offenen Meilensteinen, weil jedes neue Werkzeug und jede neue Record-Art (Views in M24, Nodes in M11) ihre IDs nach diesen Regeln vergibt.
- **Regeln** (Beschluss 23.11.2026, festgehalten in [ADR 0019](adr/0019-id-system-branch-id-und-main-id.md)):
  1. **Main-ID** `<präfix>-NNN` wie heute: fortlaufend je Präfix, nie wiederverwendet, auch nach dem Löschen nicht. Vergeben wird sie beim Anlegen direkt auf `main` oder beim **ersten Ankommen** in `main` (Merge in `main`, *Auswahl in main übernehmen* aus [#389](https://github.com/ghostcrawler24/Formwerk/issues/389)), in der Reihenfolge der Erstellungszeit, Hosts vor Subblocks. Objekte, die nie in `main` ankommen (im Branch gelöscht, beim Merge nicht übernommen), verbrauchen keine Main-Nummer.
  2. **Branch-ID:** Auf `main` angelegte Objekte haben nur eine Main-ID. In einem Branch angelegte bekommen eine Branch-ID `<präfix>~<Branch-Kürzel>-<Zufall>`, z. B. `wall~DV-7f3k`. Das Branch-Kürzel entsteht beim Anlegen des Branch aus seinem Namen (änderbar, eindeutig im Projekt); der Zufall macht die ID ohne Abstimmung eindeutig, auch wenn zwei Rechner oder Personen auf demselben Branch arbeiten. Eine Branch-ID ändert sich nie und wird nie wiederverwendet.
  3. **Einmaliger Wechsel beim ersten Ankommen in `main`:** Ordner (`objects/wall~DV-7f3k/` → `objects/wall-015/`), `id` und alle Verweise (Host, Anschlüsse, Element-Verweis, Kommentare, Notizen …) wechseln auf die Main-ID. Die Branch-ID bleibt als Feld `branchId` im Record und in der Zuordnungstabelle unter `provenance/` zur Nachvollziehbarkeit, wird aber nicht mehr verwendet. Danach ändert sich die ID nie wieder. Andere Branches erkennen das Objekt über `branchId` und übernehmen den Wechsel beim nächsten Aktualisieren; bis dahin zeigen sie schon die Main-ID (Zuordnung aus `main`).
  4. **Endgültig, sobald sichtbar:** Mit GitHub ist *In main mergen* holen, mergen und pushen in einem Schritt; scheitert der Push, wird der Merge verworfen und mit dem neuen Stand wiederholt. Eine sichtbare Main-ID ist damit immer endgültig. Ohne Remote ist sie sofort endgültig. Direkt auf `main` gezeichnete, noch nicht gepushte Objekte bekommen die Main-ID sofort; nur wenn mehrere gleichzeitig auf `main` arbeiten, rücken die eigenen, nicht gepushten Objekte nach (einzige Ausnahme, mit Hinweis in der App).
  5. **Branch in Branch:** Ein Objekt behält die Branch-ID seines Ursprungs.
  6. **Kein Rebase in Formwerk:** *Branch aktualisieren* heißt `main` in den Branch mergen (Merge pro Bauteil). Ein Rebase auf der Konsole bricht nichts, weil die IDs in den Dateien stehen.
  7. **Anzeige und Verständnis:** Anzeige, KI, Suche, Kriterien, Befehle und #-Verweise nehmen die Main-ID, sonst die Branch-ID; beide Formen werden überall verstanden. Texte (Kommentare, Notizen, KI-Chat, Commit-Texte, GitHub-Issues) mit alten Branch-IDs werden über die Zuordnungstabelle aufgelöst und mit der aktuellen ID angezeigt.
  8. **Gilt für alle Project Entities:** Bauteile (Host und Subblock), CAD-Attribute, Geschosse, Kommentare, Notizen, Views und Annotationen.
  9. **Migration** automatisch beim Öffnen: Was in `main` ist, behält seine ID als Main-ID; Objekte, die nur in einem Branch liegen, bekommen eine Branch-ID; je Branch ein Commit „ID-System umgestellt“.
  10. **Kein Umnummerieren mehr:** Die Regeln ersetzen das Umnummerieren beim Merge (ADR 0016, #367); kein Nachrücken außer in Regel 4.
  11. **Neue Objekte und Zeitreisen:** Kopieren, Duplizieren, Multiplizieren und Import erzeugen neue Objekte mit neuer ID nach den Regeln des aktuellen Branch. Undo, Revert und Checkout verwenden nie eine ID wieder; die Zähler halten das Maximum.
- **Szenarien** (durchgespielt; jedes wird ein Test, die mit zwei Rechnern gegen ein lokales Bare-Repository):
  - **Branch anlegen und in `main` mergen:** Branch `dachvariante` mit Kürzel `DV`; eine neue Wand heißt `wall~DV-7f3k`, ihr Fenster `window~DV-…` mit `hostRef` auf die Branch-ID. *In main mergen* gibt der Wand die nächste Main-Nummer, danach dem Fenster (Host vor Subblock); Ordner, `id` und `hostRef` wechseln, `branchId` bleibt, die Zuordnung steht in `provenance/`.
  - **Zwei Branches gleichzeitig:** Branch A und B legen je Wände an (`wall~A-…`, `wall~B-…`), nichts kollidiert. A kommt zuerst in `main` und bekommt die nächsten Nummern, B danach die folgenden; die Nummern von A ändern sich dabei nicht.
  - **Zwei Rechner auf demselben Branch:** Beide legen eine Wand an; der Zufall hält die Branch-IDs verschieden, Push und Pull mergen pro Bauteil ohne Widerspruch bei den IDs.
  - **Zwei Rechner direkt auf `main`:** Beide zeichnen eine Wand und bekommen lokal dieselbe nächste Main-ID. Wer zuerst pusht, behält sie; beim anderen rückt die eigene, nicht gepushte Wand beim Pull nach, und die App zeigt den Hinweis (Ausnahme aus Regel 4).
  - **Push abgelehnt:** Während *In main mergen* hat ein anderer Rechner `main` gepusht. Der Push scheitert, Formwerk verwirft den Merge, holt den neuen Stand und mergt erneut; erst danach ist eine Main-ID sichtbar.
  - **`main` in den Branch (Branch aktualisieren):** Objekte, die inzwischen in `main` angekommen sind, erkennt der Merge über `branchId` als dieselben und übernimmt den Wechsel; keine Dopplung.
  - **Branch in Branch:** Ein Objekt aus `DV` kommt in den Branch `DV2` und behält `wall~DV-7f3k`; erst das erste Ankommen in `main` gibt ihm eine Main-ID.
  - **Rebase auf der Konsole:** Formwerk öffnet das Ergebnis normal; IDs und Verweise stehen unverändert in den Dateien.
  - **Im Branch gelöscht, beim Merge nicht übernommen:** Das Objekt verbraucht keine Main-Nummer.
  - **Undo, Revert, Checkout:** Eine auf `main` angelegte und rückgängig gemachte Wand gibt ihre Nummer nicht frei; die nächste Wand bekommt die folgende.
  - **Verweise in Records und Texten:** Records (Host, Anschlüsse, Element-Verweis, Kommentare, Notizen) werden beim Wechsel umgeschrieben. Texte (Kommentare, Notizen, KI-Chat, Commit-Texte, GitHub-Issues) bleiben, wie sie sind; ein `#wall~DV-7f3k` darin zeigt `#wall-015` mit dem Tooltip „früher wall~DV-7f3k“ und wählt die Wand aus.
  - **Kopieren, Duplizieren, *Auswahl in main übernehmen* ([#389](https://github.com/ghostcrawler24/Formwerk/issues/389)):** Kopieren und Duplizieren geben neue IDs nach den Regeln des aktuellen Branch. *Auswahl in main übernehmen* ist ein erstes Ankommen in `main` und gibt dort die Main-ID; kommt der Branch später ganz nach `main`, erkennt der Merge das Objekt über `branchId` und legt es nicht doppelt an.
  - **Klonen und Import:** Ein Klon übernimmt die IDs aus dem Repository, auch die Branch-IDs der Remote-Branches. Ein Import (M16) erzeugt neue Objekte nach den Regeln des aktuellen Branch.
  - **Migration:** Ein Projekt im alten Format mit `main` und einem Branch öffnet ohne Fehler; IDs in `main` bleiben, Objekte nur im Branch bekommen Branch-IDs; je Branch ein Commit „ID-System umgestellt“.
- **Kernel anpassen:**
  - **ID-Vergabe** über `id_counters`: Zähler je Präfix für Main-IDs, die das Maximum halten (nie zurück, auch nicht bei Undo, Revert und Checkout); Branch-IDs aus Präfix, Branch-Kürzel und Zufall.
  - **Branch-Kürzel** im Projekt, eindeutig geprüft.
  - **Feld `branchId`** im Record nach dem Wechsel.
  - **Wechsel beim ersten Ankommen in `main`** statt Umnummerieren (ADR 0016, #367): Ordner umbenennen, `id` und alle Verweise umschreiben, nach Erstellungszeit und Hosts vor Subblocks.
  - **Merge erkennt Objekte über `branchId`:** dasselbe Objekt mit Main-ID auf der einen und Branch-ID auf der anderen Seite ist ein Bauteil, kein Paar aus hinzugefügt und gelöscht.
  - **Zuordnungstabelle** in `provenance/` (Branch-ID → Main-ID mit Commit), aus der Anzeige, Suche, KI und Texte die aktuelle ID auflösen.
  - **Validierung der ID-Formen:** Main-ID oder Branch-ID mit Präfix der Art, Ordnername gleich `id`, `branchId` nur in der Form einer Branch-ID, keine ID doppelt; auf `main` keine Branch-ID nach einem Merge.
  - **Migration** beim Öffnen nach Regel 9.
- **Orchestrator und UI:**
  - *In main mergen* = holen + mergen + pushen; abgelehnter Push verwirft den Merge und wiederholt ihn mit dem neuen Stand; ohne Remote sofort.
  - Beim Anlegen eines Branch schlägt der Dialog das Branch-Kürzel aus dem Namen vor; es ist änderbar und muss im Projekt eindeutig sein.
  - Anzeige überall (Infobox, Panels, Kommentare, Issues, Suche, Kriterien): Main-ID, sonst Branch-ID; an einer gewechselten ID der Tooltip „früher …“.
  - Hinweis in der App, wenn eigene, nicht gepushte Objekte auf `main` nachgerückt sind.
  - *Branch aktualisieren* statt Rebase.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Die KI versteht in Befehlen, `read_component` und `select_by_criteria` beide ID-Formen; der Agent Guide (`describe_type`, erzeugte `AGENTS.md`) erklärt Main-ID, Branch-ID, `branchId` und die Zuordnung; die Übersicht nennt neue Objekte in einem Branch mit ihrer Branch-ID.
- **Im Spec zu entscheiden:** Länge und Zeichen des Zufallsteils; wo das Branch-Kürzel gespeichert wird und wie seine Eindeutigkeit über mehrere Rechner geprüft wird; Format und Pfad der Zuordnungstabelle in `provenance/`; Text des Hinweises beim Nachrücken.
- **Nicht drin:** Rebase in Formwerk; Umnummerieren nach dem ersten Ankommen in `main`.
- **Spec:** [#453](https://github.com/ghostcrawler24/Formwerk/issues/453) (23.11.2026), Tickets #454–#467 (Frontier zu Beginn: #454, #455); entschieden: Zufallsteil 6 Zeichen, Branch Code in `branch-codes.json`, Zuordnung als `mainIds` unter `provenance/merge/`, Hinweistext beim Nachrücken.
- **Hinweis:** Groß genug für zwei Specs (A ID-Vergabe, Wechsel und Migration im Kernel; B Git-Abläufe mit *In main mergen*, Anzeige und die Szenario-Tests), falls `/to-tickets` zu viele Tickets erzeugt.
- **Fertig, wenn:** Ein Szenario-Test mit zwei Klonen gegen ein lokales Bare-Repository mit GitHub-Attrappe (wie `demo-m9`) läuft grün: Rechner A legt den Branch `dachvariante` (Kürzel `DV`) an und zeichnet eine Wand mit Fenster (`wall~DV-…`, `window~DV-…`), Rechner B zeichnet auf demselben Branch eine zweite Wand, beide pushen ohne Widerspruch. B legt danach direkt auf `main` eine Wand an und pusht. A wählt *In main mergen*: der erste Push wird abgelehnt, der Merge wiederholt, und Wände und Fenster bekommen die folgenden Main-IDs, Hosts vor Subblocks, mit `branchId` im Record, umgeschriebenem `hostRef` und der Zuordnung in `provenance/`. B aktualisiert seinen Branch und sieht dieselben Main-IDs ohne Dopplung; ein Kommentar mit `#wall~DV-…` zeigt die Main-ID mit dem Tooltip „früher …“; eine angelegte und rückgängig gemachte Wand gibt ihre Nummer nicht frei; ein Projekt im alten Format wird beim Öffnen mit einem Commit je Branch umgestellt. Im Test ohne Netz ändert die KI eine Wand einmal über ihre Branch-ID und einmal über ihre Main-ID, und die Übersicht nennt eine neue Wand im Branch mit ihrer Branch-ID.
- **Doku:** [Wie IDs vergeben werden](../Documentation/text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden), [Git-Struktur](../Documentation/git-struktur/git-struktur-README.md), [ADR 0016](adr/0016-merge-pro-bauteil-in-zwei-schritten.md), [ADR 0019](adr/0019-id-system-branch-id-und-main-id.md)

### M10 – KI: Ask, Approval, Full Access

- **Umfang:** `AiProvider` mit Adaptern für Claude und OpenAI, API-Key im Schlüsselbund, OpenAI-Adapter mit einstellbarer Adresse für lokale Modelle (experimentell); Modell im Chat frei wählbar, Standardmodell pro Anbieter; Verbrauch und geschätzte Kosten pro Tag und Monat unter *Einstellungen › Konten* (siehe [KI-Anbieter und Zugang](../Documentation/software-architektur/ki-aenderungsablauf.md#ki-anbieter-und-zugang)); die drei AI Interaction Modes; Hervorhebung im Approval Mode, bis alles angenommen oder abgelehnt ist; AI Repair Attempt bei Validation Errors; AI Access free/locked; Referenzen auf Storeys, Elemente, Parameter; Anhänge; Provenance.
- **Kernel anpassen:** AI Access free/locked lesen und prüfen (ein Verstoß ist ein Validation Error); den Provenance Log mit Auftrag und Ergebnis lesen statt nur seine Zeilen zu zählen.
- **Fertig, wenn:** Im Approval Mode schlägt die KI zwei Wände vor, eine wird angenommen, eine abgelehnt; eine gesperrte Wand bleibt unverändert, und der Provenance Log enthält den Auftrag.
- **Doku:** [KI-Änderungsablauf](../Documentation/software-architektur/ki-aenderungsablauf.md), [KI-Chat](../Documentation/ui/ui-README.md#ki-chat)
- **Stand 25.10.2026: fertig** (PR [#236](https://github.com/ghostcrawler24/Formwerk/pull/236), Tickets #217–#232 und #235, E2E-Demo `demo-m10`); Code-Review mit Fix-Runde; Entscheidungen des Nutzers in [KI-Änderungsablauf](../Documentation/software-architektur/ki-aenderungsablauf.md) (Abschnitt „Entscheidungen nach dem Code-Review von M10“). [#233](https://github.com/ghostcrawler24/Formwerk/issues/233) (Fragen zur Software aus der Doku, Story 18) und [#234](https://github.com/ghostcrawler24/Formwerk/issues/234) (Eintrag der KI rückt das Bauteil ins Bild, Story 31) sind ohne Umsetzung geschlossen: Sie und die übrigen KI-Restpunkte geht später der geplante AI Harness an (Entscheidung des Nutzers, 25.10.2026).
- **Nachtrag 24.10.2026** (aus `verbesserungen_PW.md`, [#235](https://github.com/ghostcrawler24/Formwerk/issues/235), [Layout-Vertrag](../Documentation/ui/ui-README.md#layout-vertrag)): Alle Panels links und rechts sind einzeln über Schalter in der Titelleiste ein- und ausblendbar; rechts gibt es einen eigenen Tab **KI** (Chat und Bauteil-Liste, die mit dem Chat zusammen ein- und ausgeblendet wird) und einen Tab **Panels** für die übrigen.

### M11 – Node-Ansicht und Freiform

- **Ziel:** Der Kern des Node-Flows: Der Node-Graph eines Bauteils ist in der Node View sichtbar, bearbeitbar und rechnet live neu; die Freiform (3D und 2D) ist eine eigene Art mit ihrem Node Workflow in ihrer Datei; der Node *Objekt*, der Boolean mit Schnittmenge und der *Element-Verweis* machen Verschneidungen als Nodes möglich. Vorschau, übrige Nodes, Node-Gruppen und Node-Vorlagen kommen mit M11.1, die Ergänzungs-Nodes der Werkzeuge mit M11.2 (aufgeteilt am 23.11.2026).
- **Vorgaben** (Beschlüsse vom 23.11.2026, gelten für alle Werkzeuge; [ADR 0020](adr/0020-grundsaetze-des-node-graphen.md)):
  - **Haupt-Node** = nur Geometrie und Parametrik: Placement, Parameter, geometrische Verweise (Host, Anschlüsse), aufgelöster Typ und Aufbau. Layer, Umbau-Status und Beschreibung sind Felder des Elements, die die Parameterliste zusätzlich zeigt.
  - **Graph-Format:** `nodes` als Objekt je Node-ID, Kanten am Eingang des Ziel-Nodes; Node-Positionen unter einem eigenen Schlüssel; Node-IDs lokal je Datei. So bleibt ein Merge pro Bauteil möglich ([ADR 0016](adr/0016-merge-pro-bauteil-in-zwei-schritten.md): eine Liste ist ein Wert).
  - **Verschneidung nur als Nodes:** Boolean und Element-Verweis im Graphen des Ziels, keine eigene Liste in `references`.
- **Umfang:** Node View eines Bauteils mit seinem Haupt-Node und Supplementary Nodes; Basic Nodes für die Freiform; **Freiform 3D** (`freeform`, Art aus M5.3) mit Node-Graph in ihrer Datei; **2D-Freiform** als Annotation einer View (aus M13 vorgezogen, braucht die Views aus M24); Node **Objekt**, der eine vorhandene Freiform oder Datei platziert; Node **Boolean** mit Vereinigung, Differenz und **Schnittmenge** (aus M20 vorgezogen); Node **Element-Verweis**, der das Ergebnis eines anderen Bauteils in den Graphen holt (aus M20 vorgezogen).
- **Kernel anpassen:** Node-Graph in der Datei der Freiform und als Ergänzung im Bauteil nach dem Graph-Format oben; Schnittmenge `Intersection` als allgemeine Operation der `GeometryEngine`; ein Feld des Element-Verweises endet auf `Ref` bzw. `Refs` (ADR 0016), der Cache-Key hasht das Ziel mit (Nachtrag zu ADR 0004 aus M5.3); Zyklen über Element-Verweise sind ein Validation Error.
- **Im Spec zu entscheiden:** Feldnamen des Graphen; wie zwei Branches auseinandergehalten werden, die in derselben Datei denselben neuen Node-Schlüssel anlegen; wie Live-Neuberechnung und Undo zusammenfassen ([ADR 0005](adr/0005-rueckgaengig-stellt-project-records-wieder-her.md)), damit ein Ziehen am Wert ein Undo-Schritt bleibt; Feldname für AI Access je Node; welche Basic Nodes der Kern braucht.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Node-Graph eines Bauteils lesen; Supplementary Nodes anhängen, Nodes verbinden und Werte ändern; Freiform (3D und 2D) aus Basic Nodes anlegen; Objekt platzieren; Boolean mit Element-Verweis anlegen; `describe_type` erklärt die Node-Arten mit Ein- und Ausgängen, Haupt-Node und Graph-Format.
- **Nicht drin:** Vorschau-Fenster, übrige Nodes, Node-Gruppen und Node-Vorlagen (M11.1); Ergänzungs-Nodes für Fenster, Tür und Decke, Profile und Symbollinie (M11.2); Bibliothek als Katalog (M12); Werkzeug *Verschneidung* und *Durchbruch* (M20).
- **Hinweis:** Groß genug für zwei Specs (A Node View, Graph-Format und Supplementary Nodes; B Freiform 3D und 2D, Objekt, Boolean und Element-Verweis), falls `/to-tickets` zu viele Tickets erzeugt.
- **Fertig, wenn:** Ein Supplementary Node an einer Wand ändert ihre Geometrie live, und eine Freiform aus Basic Nodes wird gespeichert und nach Neustart neu berechnet; eine Wand zieht über Boolean und Element-Verweis eine Freiform ab und passt sich an, wenn die Freiform verschoben wird, und die Schnittmenge zweier Körper ergibt nur den gemeinsamen Teil; der Node *Objekt* platziert dieselbe Freiform zweimal; eine 2D-Freiform liegt in einer Grundriss-View. Die KI hängt im Test ohne Netz einer Wand einen Supplementary Node an und legt eine Freiform aus Basic Nodes an.
- **Doku:** [ADR 0020](adr/0020-grundsaetze-des-node-graphen.md), [Node-Flow](../Documentation/node-flow/node-flow-README.md), [Speichern der Nodes eines Bauteils](../Documentation/node-flow/node-flow-README.md#speichern-der-nodes-eines-bauteils), [Freiform](../Documentation/zeichenwerkzeuge/freiform.md), [Verschneidung › Im Node-Flow](../Documentation/zeichenwerkzeuge/verschneidung.md#im-node-flow)

### M11.1 – Nodes: Vorschau, Node-Gruppen und Node-Vorlagen

- **Ziel:** Der Node-Flow wird alltagstauglich: Vorschau neben dem Graphen, die übrigen Nodes, Node-Gruppen und Node-Vorlagen. Zwischenmeilenstein, beschlossen am 23.11.2026 (aus M11 geteilt).
- **Umfang:** [Vorschau-Fenster](../Documentation/node-flow/node-flow-README.md#vorschau) in der Node View: in eine der 4 Ecken snappbar, frei vergrößerbar, 2D/3D umschaltbar, einfach schattiert; Fokus und Ebenen darüber (fest oder „folgt automatisch“), Rest ausgeblendet; ausgewählter Node wird hervorgehoben. Die übrigen Nodes aus dem [Umfang im MVP](../Documentation/node-flow/node-flow-README.md#umfang-im-mvp), die der Kern aus M11 nicht hat. **Node-Gruppen** im Graphen. **[Node-Vorlagen](../Documentation/node-flow/node-flow-README.md#node-vorlagen)** für Ergänzungen; Freiform-Vorlagen gehören zur Bibliothek (M12).
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): die übrigen Nodes anlegen und verbinden, Nodes zu einer Node-Gruppe zusammenfassen, eine Node-Vorlage speichern und anwenden; `describe_type` erklärt Node-Gruppen und Node-Vorlagen.
- **Fertig, wenn:** Die Vorschau zeigt beim Fenster mit 1 Ebene darüber Fenster und Wand ohne den Rest des Modells, und ein ausgewählter Node ist darin hervorgehoben; drei Nodes werden zu einer Node-Gruppe und lassen sich auf- und zuklappen; eine Node-Vorlage von einer Wand wird an einer zweiten Wand angewendet. Die KI wendet im Test ohne Netz dieselbe Node-Vorlage an.
- **Doku:** [Node-Flow](../Documentation/node-flow/node-flow-README.md)

### M11.2 – Ergänzungs-Nodes, Profile und Symbollinie

- **Ziel:** Was M5 und M3.4 als Nodes zurückgestellt haben. Zwischenmeilenstein, beschlossen am 23.11.2026 (aus M11 geteilt).
- **Umfang:** Ergänzungs-Nodes für Fenster, Tür und Decke aus M5: Randabschluss, Unterzug, Laibungsbekleidung, Storen, Sturz, Oberlicht und Seitenteil ([Nodes der Werkzeuge](../Documentation/node-flow/werkzeug-nodes.md)); [Profile](../Documentation/zeichenwerkzeuge/cad-attribute.md#profile) aus dem Node *Profil*; Symbollinie aus Nodes (Linientyp mit Symbol, aus M3.4).
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Ergänzungs-Nodes an Fenster, Tür und Decke anhängen und ändern, Profil anlegen und zuweisen, Linientyp mit Symbol anlegen; die Übersicht nennt die Ergänzungen je Bauteil.
- **Fertig, wenn:** Ein Fenster bekommt Storen und Sturz, eine Decke einen Randabschluss, und Grundriss und 3D zeigen sie; ein Profil aus dem Node *Profil* wird einer Wand zugewiesen; eine Linie mit einem Linientyp aus Nodes zeigt ihr Symbol. Die KI hängt im Test ohne Netz einem Fenster Storen an.
- **Doku:** [Nodes der Werkzeuge](../Documentation/node-flow/werkzeug-nodes.md), [Profile](../Documentation/zeichenwerkzeuge/cad-attribute.md#profile), [CAD-Attribute](../Documentation/zeichenwerkzeuge/cad-attribute.md)

### M12 – Dach und Objekt

- **Ziel:** Die übrigen 3D-Werkzeuge der Priorität 2 (die Freiform kommt schon mit M11): das Dach und das Objekt-Werkzeug mit der Bibliothek. Stütze, Balken und Geländer sind seit 13.10.2026 nicht im MVP. Seit 23.11.2026 nur das Dach selbst; die Wand am Dach kommt mit M20.
- **Umfang:**
  - **Dach:** Einzeldachfläche mit Neigung in Grad, Ortgang senkrecht, Traufwinkel einstellbar; der **Umriss wird gespeichert wie bei der Decke** (Beschluss 23.11.2026): `outline` mit Bulges und `edgeAngle` je Kante ([ADR 0013](adr/0013-decke-als-umriss-mit-bulges.md)), mit denselben Befehlen der Pet Palette; verknüpfte Dachflächen (Standard: Traufen fest, pro Verknüpfung umstellbar); Assistent Sattel-/Walm-/Pultdach aus Umriss; Ausschnitte in Dachflächen; Mehrflächendach **experimentell**.
  - **Objekt und Bibliothek:** Objekt-Werkzeug zum Platzieren und Skalieren aus der Bibliothek. Die **Bibliothek** ist ein Katalog (Kategorien, Schlagworte, Vorschaubild, Suche) über **Freiform-Vorlagen** (parametrisch, mitgeliefert als Freiform) und **Objekte** (importierte Meshes), in drei Ablagen: mitgeliefert, Projekt und persönlich (Beschluss 23.11.2026). Ergänzungs-Vorlagen bleiben Node-Vorlagen (M11.1).
- **Kernel anpassen:** Dach als Modul nach [ADR 0010](adr/0010-modul-pro-bauteilart.md) eintragen (ein heutiger CLI-Test nutzt ausgerechnet `roof` als ungültigen Typ); „Dicke oder Aufbau“ auch für das Dach; Umriss im Format der Decke.
- **Hinweis:** Groß genug für zwei Specs (Dach / Objekt und Bibliothek), falls `/to-tickets` zu viele Tickets erzeugt.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Dachfläche und Dach aus dem Assistenten (Sattel, Walm, Pult) aus einem Umriss oder aus den Wänden anlegen, Neigung, Traufe, Umriss und Ausschnitte ändern; Objekt aus der Bibliothek suchen, platzieren, drehen und skalieren; die Übersicht nennt Neigung, First, Traufhöhe und die Objekte mit Lage; `describe_type` erklärt Dach, Objekt und Bibliothek.
- **Nicht drin:** Wand an Dach anpassen und Verschneidungen (M20).
- **Fertig, wenn:** Ein Satteldach aus dem Assistenten; die Neigung einer Seite ändern, der First wandert und die andere Seite passt sich an; ein Punkt des Dach-Umrisses wird über die Pet Palette eingefügt wie bei der Decke; ein Objekt wird über die Suche der Bibliothek gefunden, platziert und skaliert, und eine eigene Freiform-Vorlage liegt in der persönlichen Ablage; alles ist im Einstellungsdialog änderbar und erscheint in Grundriss und 3D. Die KI legt im Test ohne Netz auf vier Wänden ein Satteldach an, ändert eine Neigung und platziert ein Objekt.
- **Doku:** [Dach](../Documentation/zeichenwerkzeuge/dach.md), [Objekt](../Documentation/zeichenwerkzeuge/objekt.md), [Zurückgestellte Werkzeuge](../Documentation/zeichenwerkzeuge/zurueckgestellt.md)

### M13 – 2D-Werkzeuge

- **Ziel:** Linie, Polylinie, Kreis, Schraffur, Bemaßung (Maß und Kote) und Text als Annotation Objects einer View. Die 2D-Freiform kommt mit M11; Beschriftung, weitere Koten, automatische Bemaßung, Hilfslinien, Zauberstab und *Größe ändern* mit M13.1.
- **Kernel anpassen:** Annotationen im Ordner `annotations/` ihrer View (Records aus M24); Bemaßungen beim Ändern ihres Bauteils als stale markieren (heute liest der Kernel stale nur aus dem `status` der Datei; orphaned erkennt er schon selbst).
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Linie, Polylinie, Kreis, Schraffur, Maß, Kote und Text in einer View anlegen und ändern, Bemaßung an Bauteile hängen; die Übersicht nennt die Annotationen je View und stale oder orphaned Bemaßungen; `describe_type` erklärt die Annotation Objects.
- **Fertig, wenn:** Jedes Werkzeug legt ein Annotation Object in der View an, das sich mit der Mechanik aus M2 auswählen, verschieben und löschen lässt. Die KI bemaßt im Test ohne Netz eine Wand und beschriftet einen Raum mit Text.
- **Doku:** [2D-Annotationen](../Documentation/zeichenwerkzeuge/2d-annotationen.md)

### M13.1 – 2D-Werkzeuge: Ergänzungen

- **Ziel:** Die 2D-Werkzeuge, die M13 zu groß machen würden. Zwischenmeilenstein, beschlossen am 23.11.2026 (aus M13 geteilt).
- **Umfang** ([2D-Annotationen › Werkzeuge](../Documentation/zeichenwerkzeuge/2d-annotationen.md#werkzeuge)): Beschriftung (Label); Radius-, Winkel- und Höhenkote; automatische Bemaßung; dauerhafte Hilfslinien (aus M3.2); Zauberstab für 2D-Konturen (aus M3.2 und M5); *Größe ändern* (aus M3.3, seit dem Spec #136); verzerrte Ausrichtung der Schraffur (aus M3.4, seit dem Spec #167).
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Label an Bauteile hängen, Radius-, Winkel- und Höhenkote setzen, automatische Bemaßung auslösen, Hilfslinien setzen, Zauberstab aus einer Kontur, *Größe ändern*; die Übersicht nennt Labels mit ihrem Bauteil.
- **Fertig, wenn:** Ein Label an einer Wand zeigt ihren Aufbau und folgt ihr beim Verschieben; die automatische Bemaßung bemaßt eine Wandreihe; der Zauberstab macht aus einer geschlossenen Linienkontur eine Schraffur; *Größe ändern* skaliert eine Wand und eine Linie um einen Faktor. Die KI setzt im Test ohne Netz ein Label an eine Wand und bemaßt eine Wandreihe automatisch.
- **Doku:** [2D-Annotationen](../Documentation/zeichenwerkzeuge/2d-annotationen.md#werkzeuge), [Bearbeiten nach Archicad](../Documentation/ui/ui-README.md#bearbeiten-nach-archicad)

### M14 – Pläne: Layouts, Plansets, Index

- **Ziel:** Layouts A4–A0 mit Title Block, auf denen Saved Views (aus M24) und Schnitte und Ansichten (aus M25) liegen; Plansets; Layout Revision als Model Commit mit Git-Tag. Views und Saved Views selbst kommen seit 23.11.2026 mit M24, Schnitt und Ansicht mit M25.
- **Umfang:** Layouts mit Title Block, Masterlayout und Zeichnungstitel; **Autotext für Pläne** und **Änderungswolke** (aus M13); Saved Views aufs Layout setzen: Nur eine Saved View auf einem Layout hält ihren Branch im Projekt (folgt dem neuesten Stand, optional auf einen Commit fixiert), z. B. zwei Varianten nebeneinander; Plansets; *Neuer Index*; Änderungsliste aus Git; Layer im Layout. Dazu die Darstellung aus der Tabelle der [Erweiterungen](#erweiterungen-bestehender-meilensteine-seit-21102026).
- **Kernel anpassen:** `layouts/` (mit eigenen `annotations/`) und `plansets/` als Project Records erkennen (heute nur auf gültiges JSON geprüft); Branch und Commit einer Saved View auf dem Layout.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Layouts mit Format und Title Block anlegen, Saved Views und Schnitte darauf platzieren, Autotext und Änderungswolke setzen, Plansets zusammenstellen, *Neuer Index* auslösen; die Übersicht nennt Layouts und Plansets; `describe_type` erklärt sie.
- **Fertig, wenn:** Ein Layout A3 mit Grundriss und Schnitt als Saved Views und einem Title Block, dessen Autotext Projektname und Datum zeigt; eine Änderungswolke markiert eine Stelle; „Neuer Index“ erzeugt Tag `layout-01/A`, und die Historie lässt sich auf Index-Commits filtern. Die KI legt im Test ohne Netz dasselbe Layout A3 mit Grundriss und Schnitt an und füllt den Title Block.
- **Doku:** [Layouts](../Documentation/plaene/plaene-README.md#layouts), [Plansets](../Documentation/plaene/plaene-README.md#plansets), [Planindex](../Documentation/plaene/plaene-README.md#planindex)

### M15 – Export

- **Ziel:** Layout als PDF, DWG, DXF; Planset als einzelne oder zusammengefasste PDFs; Modell als IFC und OBJ.
- **Vorher entscheiden:** Lizenz der Open Design Alliance für DWG.
- **Fertig, wenn:** Das Layout aus M14 als PDF und DXF exportiert und in einem fremden Programm geöffnet; das Modell als IFC in einem IFC-Viewer geöffnet.
- **Doku:** [Drei Ebenen für den Export](../Documentation/software-architektur/rendering-export.md#drei-ebenen-für-den-export), [Export (Pläne)](../Documentation/plaene/plaene-README.md#export)

### M16 – Import

- **Ziel:** DWG, DXF, IFC und OBJ werden ins Textformat umgewandelt und, wo möglich, in Formwerk-Bauteile parametrisiert. Was sich nicht parametrisieren lässt, kommt nach dem Beschluss vom 23.11.2026: parametrisch beschreibbare Körper als **Freiform**, Meshes als **Objekt** (`genericObject`) in der Projekt-Ablage der Bibliothek; DWG und DXF als 2D-Annotationen in einer View (M13).
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Import einer Datei auslösen und das Ergebnis erkennen (welche Bauteile parametrisiert sind und welche als Freiform oder Objekt kamen); die KI kann ein importiertes Bauteil, wo möglich, in ein Formwerk-Bauteil umwandeln lassen.
- **Fertig, wenn:** Die IFC-Datei aus M15 wird wieder importiert, Wände kommen als Wand-Bauteile zurück, Unbekanntes als Freiform oder Objekt nach der Regel oben; ein DXF aus M15 kommt als Linien in einer View zurück. Die KI nennt im Test ohne Netz nach dem Import, welche Bauteile als Wand und welche als Freiform oder Objekt kamen.
- **Doku:** [Import](../Documentation/text-basiertes-speichern/text-basiertes-speichern-README.md#import), [Import-Dialog](../Documentation/ui/ui-README.md#import-dialog), [Objekt](../Documentation/zeichenwerkzeuge/objekt.md)

### M17 – Installer, Signieren und Updates

- **Ziel:** Ein Prototyp zum Verteilen: Installer für Windows und macOS, signiert, und Updates, sobald es eine neue Version gibt. Die Anmeldung bei GitHub aus M9.1 funktioniert in der installierten App. Das Formwerk-Konto ist seit 23.11.2026 ein eigener Meilenstein (M17.1).
- **Wann:** Früh (Beschluss 23.11.2026), parallel zu den übrigen Meilensteinen, sobald die GitHub-Abrechnung geklärt ist.
- **Vorher entscheiden:**
  - **GitHub-Abrechnung klären:** Der Release-Workflow baut im privaten Repo auf Windows- und macOS-Runnern; welche Actions-Minuten und welches Ausgabenlimit das Konto dafür hat, entscheidet Pascal vor dem Spec.
  - Signieren: Apple Developer Program (Developer ID und Notarisierung, rund 99 USD im Jahr) und ein Windows-Zertifikat (z. B. Azure Trusted Signing), oder vorerst unsigniert mit Warnung von SmartScreen und Gatekeeper;
  - wo Installer und Update-Infos liegen: Das Repo ist privat, der Updater braucht eine öffentliche Quelle (eigenes öffentliches Repo nur für Releases, z. B. `formwerk-releases`, oder später Hosting beim Konto-Dienst aus M17.1).
- **Umfang:**
  - **Installer:** Windows (NSIS oder MSI) und macOS (`.dmg`, Apple Silicon und Intel) über den Tauri-Bundler; Versionsnummer an einer Stelle.
  - **Signieren:** Authenticode unter Windows, Developer ID und Notarisierung unter macOS (je nach Entscheidung oben).
  - **Updates:** Tauri-Updater; beim Start und auf Wunsch prüfen, Hinweis „Neue Version verfügbar“, Installieren nach Bestätigung. Updates sind mit einem eigenen Schlüsselpaar signiert; der öffentliche Schlüssel steckt in der App, der private nur als CI-Secret.
  - **Release-Workflow:** Ein Tag startet GitHub Actions; die CI baut auf Windows- und macOS-Runnern (OpenCascade auch auf macOS), setzt `FORMWERK_GITHUB_CLIENT_ID`, `FORMWERK_GITHUB_CLIENT_SECRET`, die Signier- und Update-Schlüssel aus Repository-Secrets und legt Installer und Update-Infos am Ort aus der Entscheidung oben ab. Keine Werte im Repo; lokale Builds nehmen sie weiter aus der Datei außerhalb des Repos.
- **Zuerst:** Der macOS-Build mit OpenCascade im CI-Runner ist das größte Risiko und kommt als erstes Ticket.
- **Nicht drin:** Formwerk-Konto und Code-Tausch der GitHub-Anmeldung über dessen Backend (M17.1).
- **Fertig, wenn:**
  - Der Installer läuft auf einem frischen Windows- und einem frischen Mac-Rechner (signiert ohne Warnung), und *Mit GitHub anmelden* klappt in der installierten App.
  - Eine installierte Version 0.1.0 bietet die veröffentlichte 0.1.1 an, installiert sie nach Bestätigung und startet neu; ein Update mit falscher Signatur wird abgelehnt.
- **Doku:** [ADR 0008](adr/0008-netzzugriff-nur-in-den-adapter-crates.md) (Client Secret im Build), `app/README.md` (Bauen mit Client-ID und Secret)

### M17.1 – Formwerk-Konto

- **Ziel:** Ein eigenes Konto mit Anmeldung über E-Mail oder Google: Einstellungen abgleichen, Lizenz prüfen, Web und iPad vorbereiten. Zwischenmeilenstein, beschlossen am 23.11.2026 (aus M17 geteilt).
- **Wann:** Zuletzt, im Feinschliff vor dem User Testing.
- **Vorher entscheiden:** welcher gehostete Dienst für das Konto (z. B. Supabase, Firebase, Clerk).
- **Umfang:** `AccountService`; Anmelden und Konto erstellen auf der Startseite; *Einstellungen › Konten*; Abgleich von Arbeitsumgebung und Werkzeug-Voreinstellungen; Lizenzprüfung; Formwerk läuft ohne Internet weiter. **Optional:** Der Code-Tausch der GitHub-Anmeldung läuft über das Backend des Konto-Dienstes, dann steht das Client Secret nicht mehr in der App (Nachtrag zu ADR 0008); Installer und Update-Infos können dann dort liegen.
- **Fertig, wenn:** Auf Rechner A anmelden und eine Werkzeug-Voreinstellung ändern, auf Rechner B mit demselben Konto anmelden, die Voreinstellung ist da; ohne Internet startet Formwerk und das Projekt lässt sich bearbeiten.
- **Doku:** [Formwerk-Konto](../Documentation/software-architektur/konto.md), [ADR 0008](adr/0008-netzzugriff-nur-in-den-adapter-crates.md)

### M18 – Arbeiten im 3D

- **Ziel:** Auswählen, Zeichnen und Bearbeiten auch in der 3D-View (E1), mit den Funktionen, die es brauchen.
- **Umfang:** Treffer im 3D mit benannten Seiten ([Rendering](../Documentation/software-architektur/rendering-export.md#darstellungsarten-der-3d-view)); Arbeitsebene, 3D-Fang, Hilfsebenen; Zeichnen von Wänden zuerst auf der Grundebene des Storeys; Markierungsbereich als 3D-Ausschnitt; Oberflächen-Maler und Textur ausrichten ([Oberfläche](../Documentation/zeichenwerkzeuge/cad-attribute.md#oberfläche)); Push/Pull an Freiform und Werkzeug-Bauteilen ([Freiform](../Documentation/zeichenwerkzeuge/freiform.md)).
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Oberfläche je benannter Seite setzen und Textur ausrichten, Push/Pull an einer Fläche, Arbeitsebene und Hilfsebenen setzen; die Übersicht nennt die Seiten eines Bauteils mit ihrer Oberfläche.
- **Fertig, wenn:** Im 3D eine Wand anklicken, ihre Außenseite mit Holz bemalen und die Textur dort neu ausrichten; eine Fläche einer Freiform per Push/Pull ziehen, und die Node-Ansicht zeigt den geänderten bzw. neuen Node. Die KI bemalt im Test ohne Netz die Außenseite einer Wand mit Holz und zieht eine Fläche einer Freiform.
- **Doku:** [Darstellungsarten der 3D-View](../Documentation/software-architektur/rendering-export.md#darstellungsarten-der-3d-view), [Oberfläche](../Documentation/zeichenwerkzeuge/cad-attribute.md#oberfläche), [Freiform](../Documentation/zeichenwerkzeuge/freiform.md), [UI-README](../Documentation/ui/ui-README.md)

### M19 – Zone und Raum

- **Ziel:** Räume als Zonen mit Flächen nach SIA 416, nach dem Werkzeug-Muster.
- **Umfang:** [Zone](../Documentation/zeichenwerkzeuge/zone.md) automatisch (Innenpunkt) und manuell, Zonenkategorien mit Flächenart nach SIA 416, Raumstempel, Flächen berechnet; Zauberstab für Zonen und Wände aus Konturen (Konturen aus M13.1).
- **Kernel anpassen:** Typ `zone` eintragen; Warnung, wenn der Innenpunkt in keinem Raum liegt.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Zone über einen Innenpunkt oder manuell anlegen, Name, Nummer und Kategorie ändern, Zonen aus Konturen; die Übersicht nennt Räume mit Fläche nach SIA 416 und angrenzenden Wänden; die KI erkennt Räume aus Wänden auch ohne Zone.
- **Fertig, wenn:** Klick in einen Raum aus vier Wänden ergibt eine Zone mit richtiger Nettofläche im Raumstempel; eine Wand verschieben ändert die Fläche, aber keine Zonen-Datei. Die KI legt im Test ohne Netz für jeden Raum aus Wänden eine Zone an und nennt ihre Nettoflächen.
- **Doku:** [Zone](../Documentation/zeichenwerkzeuge/zone.md), [CAD-Attribute](../Documentation/zeichenwerkzeuge/cad-attribute.md)

### M20 – Verschneidung und Durchbruch

- **Ziel:** Verschneidungen zwischen Bauteilen und das Werkzeug *Durchbruch* (`penetration`, Beschluss 23.11.2026; „Öffnung“ bleibt der Oberbegriff für Fenster und Tür). Beides läuft über die Nodes *Boolean* und *Element-Verweis* aus M11.
- **Umfang:** [Verschneidung](../Documentation/zeichenwerkzeuge/verschneidung.md) mit allen Operationen, **nur als Nodes** im Graphen des Ziels (Boolean und Element-Verweis, Beschluss 23.11.2026), und *Wand an Dach anpassen*; [Durchbruch](../Documentation/zeichenwerkzeuge/oeffnung.md) auch über mehrere Bauteile; **Deckenausschnitt einer Treppe** als Durchbruch bei der Decke mit Element-Verweis auf die Treppe (M6).
- **Kernel anpassen:** Verschneidung beim Ziel als Nodes speichern und prüfen (Zyklen), Operator löschen entfernt seine Nodes bei allen Zielen; Typ `penetration` als Subblock von Wand, Decke und Dach.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Verschneidung zwischen Bauteilen anlegen und lösen, *Wand an Dach anpassen*, Durchbruch über ein oder mehrere Bauteile anlegen, Deckenausschnitt für eine Treppe; die Übersicht nennt Verschneidungen und Durchbrüche je Bauteil.
- **Nicht drin:** Node *Element-Verweis* und Schnittmenge (kommen mit M11).
- **Fertig, wenn:** Eine Giebelwand wird an zwei Dachflächen abgeschnitten und passt sich an, wenn die Neigung sich ändert; ein Schacht-Durchbruch schneidet drei Decken; der Deckenausschnitt über einer Treppe folgt ihr, wenn sie verschoben wird; die Node-Ansicht der Wand zeigt den Boolean. Die KI legt im Test ohne Netz denselben Schacht-Durchbruch durch drei Decken an.
- **Doku:** [Verschneidung](../Documentation/zeichenwerkzeuge/verschneidung.md), [Durchbruch](../Documentation/zeichenwerkzeuge/oeffnung.md), [Treppe](../Documentation/zeichenwerkzeuge/treppe.md)

### M21 – BIM-Daten und Listen

- **Umfang:** [BIM-Daten](../Documentation/bim-daten/bim-daten-README.md): Eigenschaften mit Formeln, Klassifizierung IFC + eBKP-H, Nummerierung mit Mustern, die das Label aus M13.1 anzeigt (Beschluss 23.11.2026), Listen als View (auf dem Layout platzierbar, Werte änderbar, Export CSV/Excel), mitgelieferte Raum-, Tür-, Fenster- und Bauteilliste.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Eigenschaften und Formeln setzen, Klassifizierung (IFC, eBKP-H) zuweisen, nach Muster nummerieren, Listen anlegen und lesen; die Übersicht nennt die Eigenschaften und die Klassifizierung je Bauteil.
- **Fertig, wenn:** Eine Türliste auf einem Layout zeigt Nummer, Breite und die Eigenschaft *Brandschutz*; ein Wert darin geändert ändert die Tür (Undo-Schritt); die Raumliste summiert die Flächen nach SIA 416 und lässt sich als Excel exportieren. Ein Label an einer Tür zeigt ihre Nummer. Die KI nummeriert im Test ohne Netz alle Türen nach Muster und setzt bei zwei Türen *Brandschutz*.


### M22 – Gruppen und Module

- **Umfang:** [Gruppen und Module](../Documentation/text-basiertes-speichern/text-basiertes-speichern-README.md#gruppen-und-module): Gruppieren, auflösen, aussetzen; Module mit Original und Instanzen (Lage, Drehung, Spiegeln), Instanz auflösen.
- **Kernel anpassen:** `groups/` und `modules/` als Project Records; Bauteile einer Instanz berechnen und als `<instanz-id>/<id>` ansprechen; Zyklen prüfen.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): gruppieren, auflösen und aussetzen; Modul aus Bauteilen anlegen, Instanzen platzieren, drehen und spiegeln, Instanz auflösen; die KI erkennt, ob ein Bauteil im Original oder in einer Instanz liegt, und ändert immer das Original.
- **Fertig, wenn:** Ein Wohnungstyp als Modul dreimal platziert; eine Wand im Original verschoben, alle drei Instanzen folgen, und der Diff zeigt nur die Wand im Original. Die KI platziert im Test ohne Netz das Modul ein viertes Mal und verschiebt eine Wand, die sie in einer Instanz gefunden hat, im Original.

### M23 – AI Harness

- **Ziel:** Der AI Harness ersetzt die heutige Struktur der KI aus M10 und M3.8 (Beschluss 02.11.2026); was dort gebaut ist, dient als Referenz und zur Optimierung. **Unabhängig von allen Meilensteinen** (beschlossen am 22.11.2026): Er wartet auf keinen, und keiner wartet auf ihn. Die Werkzeuge bringen ihre KI-Befehle in ihren eigenen Meilensteinen mit (Regel *KI-Werkzeuge je Werkzeug*); der Harness übernimmt sie, ohne sie neu zu bauen.
- **Umfang:**
  - **Agent-Loop:** Planen, Werkzeuge aufrufen, Ergebnis prüfen; die Regel der Reparaturversuche lässt einen Ersatz zu, der gesperrte Bauteile herausnimmt.
  - **Memory:** Gedächtnis zwischen Aufträgen und Gesprächen (heute geht das Archiv nicht an die KI).
  - **Kontext und Übersicht:** neu aufgebaut, mit Katalogen der CAD-Attribute und Kriterien mit Lage und Verbindungen.
  - **Werkzeug-Register:** eine feste Schnittstelle, über die jedes Werkzeug seine Befehle, Kennwerte und seine Doku für die KI anmeldet; die Befehle aus den Werkzeug-Meilensteinen laufen ohne Änderung darüber.
  - **AI Change Set:** der volle Schreibweg über Patches für Felder ohne eigenen Befehl, mit Approval-Vorschau, AI Access, Undo und Provenance ([ADR 0012](adr/0012-lesen-direkt-schreiben-ueber-befehle.md)).
  - **Testaufträge und ihr Lauf:** neu aufgebaut, auch für Doku und Format; die Aufträge, die die Werkzeug-Meilensteine bis dahin angelegt haben (Regel *Testaufträge je Werkzeug-Meilenstein*), laufen ohne Änderung weiter.
  - **Offene Punkte aus M10:** Fragen zur Software aus der Doku ([#233](https://github.com/ghostcrawler24/Formwerk/issues/233)); ein Eintrag der KI rückt das Bauteil ins Bild ([#234](https://github.com/ghostcrawler24/Formwerk/issues/234)).
- **Vorher entscheiden:** eigener Loop oder ein Agent-SDK; Form und Ort des Gedächtnisses (Benutzerordner oder Projekt, nie in Git ohne Zustimmung); ob ein MCP-Server oder ein Plugin für Claude Code und OpenAI dazugehört.
- **Nicht drin:** neue Befehle und Testaufträge für Werkzeuge (kommen mit ihren Meilensteinen).

- **Fertig, wenn:** Die bisherigen Testaufträge laufen über den Harness mindestens so gut wie nach M3.8 (Erfolg und Tokens im KI-Inventar); die KI hält in einem neuen Gespräch eine Vorgabe aus einem früheren ein; ein Patch für ein Feld ohne Befehl erscheint in der Approval-Vorschau und lässt sich rückgängig machen; alle Werkzeug-Befehle aus den Meilensteinen laufen ohne Änderung weiter.
- **Doku:** [KI-Inventar: Folgerungen für den AI Harness](../Documentation/software-architektur/ki-inventar.md#folgerungen-für-den-ai-harness), [KI-Änderungsablauf](../Documentation/software-architektur/ki-aenderungsablauf.md), [ADR 0012](adr/0012-lesen-direkt-schreiben-ueber-befehle.md)

### M24 – Views-Grundlage

- **Ziel:** Views sind Records im Projekt und tragen ihre Annotationen; Saved Views halten Maßstab, Stiftset, Umbau-Filter und Darstellung. Grundlage für die 2D-Freiform (M11), die 2D-Werkzeuge (M13), Schnitt und Ansicht (M25) und die Pläne (M14). Beschlossen am 23.11.2026; kommt vor M11 und M13 und kann parallel zu M7 laufen.
- **Umfang:**
  - **View als Record** mit eigenem Record-Ordner `views/view-…/` (ID nach M9.3) und einem Ordner `annotations/` je View.
  - **Grundriss-View je Geschoss** als Record (heute nur Tabs ohne Datei).
  - **Saved Views** mit Maßstab (bisher Papiermaßstab der Sitzung in der Statusleiste, M3.4), Stiftset (bisher für die Sitzung), Umbau-Filter (bisher für die Sitzung, seit M5: je Status Stift, Farbe und Linientyp, wirkt zusätzlich zum Stiftset; Standard, Graustufen und Entwurf bekommen je einen passenden mitgelieferten Umbau-Filter) und Darstellung (`display.style`, Modellansichtsoptionen, Override-Regeln).
  - **View Overrides** nur für die Darstellung.
  - **Branch pro View** bleibt nutzerlokal in der Arbeitsumgebung, nicht im Projekt (Beschluss 23.11.2026); nur eine Saved View auf einem Layout hält ihren Branch im Projekt (M14).
- **Kernel anpassen:** `views/` und `saved-views/` als Project Records erkennen (heute nur auf gültiges JSON geprüft); die Darstellung (`display.style`, Filter) wandert von der View in die Saved View; View Overrides nur für die Darstellung zulassen; IDs nach den Regeln aus M9.3.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Views und Saved Views anlegen, Maßstab, Stiftset, Umbau-Filter und Darstellung setzen, View Override für die Darstellung setzen; die Übersicht nennt Views und Saved Views; `describe_type` erklärt View, Saved View und View Override.
- **Im Spec zu entscheiden:** Ordner- und Dateinamen (Abgleich mit [Ordnerstruktur](../Documentation/text-basiertes-speichern/ordnerstruktur.md)); wie bestehende Projekte ihre Grundriss-Views bekommen.
- **Nicht drin:** Schnitt und Ansicht (M25); Layouts und Saved Views auf dem Layout (M14).
- **Hinweis:** Groß genug für zwei Specs (A View und Saved View als Records; B Darstellung mit Modellansichtsoptionen und Override-Regeln), falls `/to-tickets` zu viele Tickets erzeugt.
- **Fertig, wenn:** Zwei Geschosse haben je eine Grundriss-View als Record; eine Saved View „Umbau 1:50“ mit Maßstab 1:50, Stiftset „Umbau“ und Umbau-Filter „Neu und Bestand“ wird gespeichert, nach Neustart wiederhergestellt, und der Diff zeigt nur ihre Datei; ein View Override für die Farbe wird angenommen, einer für die Geometrie abgelehnt; eine View auf dem Branch `variante` bleibt nach Neustart auf `variante`, und `git status` zeigt keine Änderung. Die KI legt im Test ohne Netz dieselbe Saved View an.
- **Doku:** [Views](../Documentation/plaene/plaene-README.md#views), [Saved Views](../Documentation/plaene/plaene-README.md#saved-views), [Darstellung nach Archicad](../Documentation/plaene/plaene-README.md#darstellung-nach-archicad), [Ansichten (Views)](../Documentation/zeichenwerkzeuge/2d-annotationen.md#ansichten-views), [View Overrides](../Documentation/zeichenwerkzeuge/2d-annotationen.md#view-overrides), [Ordnerstruktur](../Documentation/text-basiertes-speichern/ordnerstruktur.md)

### M25 – Schnitt und Ansicht

- **Ziel:** Schnitte und Ansichten als Views aus dem 3D-Modell, mit Markern im Grundriss. Aus M14 herausgelöst (Beschluss 23.11.2026), damit M14 nur noch Layouts, Plansets und Index bringt.
- **Umfang:** Schnitt- und Ansichts-Views (Records aus M24) aus dem 3D-Modell, über die Operation „Schnitt mit einer Ebene“ der `GeometryEngine` aus M5; **Marker** für Schnitt und Ansicht im Grundriss (Klick öffnet die View, Ziehen verschiebt die Schnittlinie); **Schnitthöhe** des Grundrisses je View; **3D-Schnitt**; **Öffnungslinien** von Fenster und Tür in Ansicht und Schnitt (aus M5); **verdeckte Linien**, soweit Schnitt und Ansicht sie brauchen; Annotationen (M13) in Schnitt und Ansicht.
- **KI-Werkzeuge** (Regel *KI-Werkzeuge je Werkzeug*): Schnitt und Ansicht anlegen (Linie, Blickrichtung, Tiefe), Schnitthöhe setzen; die Übersicht nennt Schnitte und Ansichten mit ihrer Lage; `describe_type` erklärt sie mit dem räumlichen Bezug (Schnitt und Ansicht mit z als Höhe).
- **Nicht drin:** Layouts (M14); Weißmodell, Sonnenschatten und die übrige Darstellung aus der Tabelle der Erweiterungen (M14).
- **Fertig, wenn:** Ein Schnitt durch einen Raum mit Fenster und Tür zeigt die Wände geschnitten mit Schraffur und die Decke darüber; die Ansicht zeigt das Fenster mit Öffnungslinien; Verschieben des Markers verschiebt den Schnitt; mit Schnitthöhe 1,0 m zeigt der Grundriss ein Fenster mit 1,20 m Brüstung nicht geschnitten. Die KI legt im Test ohne Netz einen Schnitt durch den Raum an und nennt, welche Bauteile er schneidet.
- **Baut auf M29:** derselbe 2D-Renderer wie der Grundriss und der View-Cache nach dem ADR aus M29 ([Performance 7.8](../Documentation/software-architektur/performance.md#78-künftige-2d-ansichten-schnitt-ansicht-layout-m25-m14)).
- **Doku:** [Views](../Documentation/plaene/plaene-README.md#views), [Rendering und Export](../Documentation/software-architektur/rendering-export.md), [Fenster und Tür](../Documentation/zeichenwerkzeuge/fenster-tuer.md)

### M26 – Performance: Messen und schnelle Gewinne

- **Ziel:** Die App friert beim Öffnen und Bearbeiten großer Projekte nicht mehr ein, und es gibt wiederholbare Zahlen, die über M27–M30 entscheiden. Keine Schnittstelle zum Frontend ändert ihre Form. Beschlossen am 26.11.2026; läuft parallel zu M5.2.
- **Umfang** ([Performance](../Documentation/software-architektur/performance.md), Abschnitte 1, 3 und 7.2):
  - **Messen** (Abschnitt 1): Zeitstempel an den Stufen Laden/Prüfen, Ableiten, OCCT, `ProjectState`, JSON mit Größe in Bytes, nur mit `FORMWERK_PROFILE=1`; `performance.mark`/`measure` um Empfang und `setScene` im Frontend; generierte Fixtures mit 1000, 2500 und 5000 Elementen neben `Test-8`; je eine Messung im Debug- und Release-Build vor und nach dem Meilenstein, eingetragen in die Performance-Seite.
  - **Optimierter Build** (3.1): Profile im Workspace-`Cargo.toml` (Fremd-Crates, `geometry`, `project-kernel` mit `opt-level = 2` im Dev-Profil; Release mit thin LTO).
  - **Commands aus dem Haupt-Thread** (3.2): `backend_command!` erzeugt `async`-Commands mit `spawn_blocking` wie in `remote_commands.rs`; Ladeanzeige beim Öffnen; eine laufende Aktion sperrt weitere Klicks.
  - **Index statt linearer Suche** (3.3): `ProjectSnapshot` baut einmal Indizes für Records, Objekte und CAD-Attribute nach ID; die Suchen in `representation.rs`, `intersection_group.rs`, `derivation.rs` und `component/wall/validation.rs` nutzen sie.
  - **Einmal ableiten** (3.4): ein `DerivedModel` pro Snapshot für Wand-, Decken- und Öffnungsquellen; Öffnungen einmal nach Wand gruppiert; `JoinBody::of` nur einmal.
  - **Doppeltes Laden streichen** (3.5): Öffnen und Änderung laden und prüfen je einmal; `reload()` übernimmt den Snapshot aus `apply_change_from`; `complete_cad_attributes` schreibt nur, wenn etwas fehlt; `workingChanges()` verzögert und nur bei sichtbarem Git-Panel.
  - **Fang ohne O(n²)** (3.6): Schnittpunkte nur für Wände im Fangradius um den Zeiger.
  - **Zoom bündeln** (7.2, Übergang): `#updateCamera` einmal pro Frame, Neuaufbau des Grundrisses erst 150 ms nach dem letzten Zoom-Ereignis.
  - **Kleinigkeiten im Backend** (6.4): `surfaces_of`, `PlanAttributes::plan` und `opening_sources` mit `HashSet`/`HashMap` statt linearer Suche.
- **Vorher prüfen:** ob die geänderten Build-Profile OpenCascade neu bauen lassen (mit `FORMWERK_OCCT_ROOT` nur die Bindings) und wie lange ein kalter Build danach dauert; Ergebnis in `third_party/README.md`.
- **Regeln:** Kein Werkzeug, also keine KI-Werkzeuge und keine Testaufträge. Tests an den Seams aus [ADR 0001](adr/0001-teststrategie.md) bleiben unverändert grün; neue Tests zählen Ladevorgänge und Ableitungen am Kernel (z. B. „Öffnen lädt und prüft einmal“, „Ableiten läuft einmal pro Snapshot“) und prüfen den Fang mit vielen Wänden.
- **Nicht drin:** Szenen-Delta und Binär-IPC (M27); Platzhalter, Parallelität und Disk-Cache (M28); Shader und Batches (M29, M30).
- **Fertig, wenn:** `Test-8` öffnet im Release-Build, und das Fenster bleibt währenddessen bedienbar (Ladeanzeige, Menü reagiert); ein zweiter Klick auf *Öffnen* während des Ladens bewirkt nichts; mit `FORMWERK_PROFILE=1` stehen die Zeiten der Stufen und die Größe der Antwort im Log; die Messung vorher und nachher für `Test-8` und die Fixtures 1000/2500/5000 steht in der Performance-Seite; Zoomen mit dem Mausrad im Grundriss von `Test-8` baut höchstens einmal pro Frame und nach dem letzten Ereignis einmal neu; Rust-Workspace, clippy, `npm test` und alle E2E-Demos sind grün.
- **Doku:** [Performance](../Documentation/software-architektur/performance.md), [Project Kernel](../Documentation/software-architektur/project-kernel.md), [ADR 0004](adr/0004-typisierte-wandparameter-vom-kernel.md)

### M27 – Performance: nur Änderungen übertragen und zeichnen

- **Ziel:** Eine Änderung kostet so viel, wie sie ändert, nicht so viel, wie das Projekt groß ist: Backend, IPC und Viewports bewegen nur die geänderten Bauteile. Beschlossen am 26.11.2026.
- **Umfang** ([Performance](../Documentation/software-architektur/performance.md), Abschnitt 4):
  - **Szenen-Delta** (4.1): `ProjectState` und `ChangeResult` tragen ein `SceneDelta` (Revision, hinzugefügt, geändert, entfernt, Flags) statt der ganzen Szenen; Meshes nur einmal, die Geschosse verweisen auf Entity-IDs; Grundriss-Daten pro Entity gebündelt; bei falscher Revision fordert das Frontend den vollen Stand an.
  - **Binär-IPC** (4.2): Meshes als `tauri::ipc::Response` (Header mit Offsets, Binärblock), im Webview `Float32Array` ohne Kopie; die Metadaten bleiben JSON.
  - **Inkrementelle Viewports** (4.3): `ModelViewport` und Grundriss wenden Deltas an (`Map` pro Entity), `EdgesGeometry` nur für neue und geänderte Bauteile, kein `structuredClone` der Szene.
  - **React-Zustand aufteilen** (4.4): Szene in einem Store außerhalb von React, Panels mit Selektoren und `React.memo`, lange Listen virtualisiert.
- **Im Spec zu entscheiden:** Format des Binärblocks (es dient in M28 auch dem Disk-Cache); wie der gemockte `BackendClient` Deltas liefert; ob die Kanten schon aus OCCT kommen oder weiter aus `EdgesGeometry`.
- **Regeln:** wie M26 kein Werkzeug. Die Parität zwischen echtem und gemocktem `BackendClient` bleibt geprüft.
- **Nicht drin:** Platzhalter und gestaffeltes Laden (M28); Grundriss-Shader und Batches (M29, M30).
- **Fertig, wenn:** In `Test-8` und der Fixture mit 5000 Elementen ist eine Wand verschoben und neu gezeichnet in den Zielzeiten der [Abnahmekriterien](../Documentation/software-architektur/performance.md#10-abnahmekriterien); die Antwort auf eine Änderung einer Wand enthält nur diese Wand, ihre Partner und die betroffenen Decken; nach einem absichtlich verlorenen Delta holt das Frontend den vollen Stand und zeigt dasselbe Bild; die Messung aus M26 ist wiederholt und eingetragen, und sie entscheidet, ob M28 und M30 als Nächstes laufen.
- **Doku:** [Performance](../Documentation/software-architektur/performance.md), [Schnittstelle zum Backend](../Documentation/ui/ui-README.md#schnittstelle-zum-backend), [Viewport](../Documentation/software-architektur/rendering-export.md#viewport-als-abgeschlossene-komponente)

### M28 – Performance: erstes Öffnen schnell

- **Ziel:** Ein großes Projekt ist nach dem Öffnen sofort sichtbar und nach wenigen Sekunden exakt; ein zweites Öffnen braucht fast keine OCCT-Zeit. Beschlossen am 26.11.2026; läuft nur, wenn die Messung nach M27 die Abnahmekriterien für das Öffnen verfehlt.
- **Umfang** ([Performance](../Documentation/software-architektur/performance.md), Abschnitt 5): **gestaffeltes Laden** mit Platzhaltern (Prismen aus Achse, Dicke, Höhe; Decken-Extrusion) und Priorität (aktives Geschoss, Kamera-Frustum), Abbruch über einen Generationszähler (5.1); **OCCT parallel** über einen Pool, `Arc` statt `Rc` in den Bauteil-Quellen, `GeometryEngine: Send + Sync` (5.2); **Mesh-Cache auf der Platte** unter `.cache/meshes/` mit Hash des Cache-Keys und Versionsnummer der Geometrie (5.3, [ADR 0004](adr/0004-typisierte-wandparameter-vom-kernel.md)); **weniger Booleans**: Körper für Wand und Deckenschnitt einmal bauen, mehrere Werkzeuge in einem Cut, Box-Test vor Booleans, `plan_pieces` gecacht (5.4).
- **Vorher entscheiden:** ob OCCT in Threads sicher ist; ein Stresstest (viele Booleans und Tessellierungen parallel) entscheidet zwischen Threads und einem Pool von Prozessen; Ergebnis als ADR.
- **Nicht drin:** Batching und LOD (M30).
- **Fertig, wenn:** Die Zeilen „Modell sichtbar“, „alle exakten Meshes, erstes Öffnen“ und „zweites Öffnen“ der [Abnahmekriterien](../Documentation/software-architektur/performance.md#10-abnahmekriterien) sind für `Test-8` und die Fixtures erfüllt und eingetragen; Schließen des Projekts während des Ladens bricht die Arbeit ab; ein Wechsel des Branches nutzt den Disk-Cache für unveränderte Bauteile.
- **Doku:** [Performance](../Documentation/software-architektur/performance.md), [Rendering und Export](../Documentation/software-architektur/rendering-export.md)

### M29 – Performance: 2D-Ansichten

- **Ziel:** Zoomen, Geschosswechsel und Wechsel von Stiftset, Umbau-Filter, Vergleich oder Strichstärke bauen im Grundriss keine Geometrie mehr neu, und Schnitt, Ansicht und Layout (M25, M14) bekommen dieselbe 2D-Darstellung. Beschlossen am 26.11.2026; vor M25.
- **Umfang** ([Performance](../Documentation/software-architektur/performance.md), Abschnitt 7): Schraffur-Segmente und Triangulierung pro Entity cachen, Schraffur-LOD bei dichten Mustern (7.4 a+c, 7.6); **Geometrie und Darstellung trennen**, Plan-Stücke pro Entity mit Cache-Key und Schnitthöhe cachen, Geschosse nach Bedarf, keine 3D-Meshes in der `StoreyScene` (7.7); **Batches nach Rolle** mit Bereichen pro Entity und Auswahl als Overlay (7.3); **Linienbreite, Schraffur und Strichmuster im Shader** (7.2, 7.4b, 7.5); **Konzept für Schnitt, Ansicht und Layout** als ADR: View-Cache, Vorschau und HLR im Hintergrund, ein 2D-Renderer für alle (7.8).
- **Regeln:** Das Bild bleibt gleich: Stiftbreiten nach Papiermaßstab, Mindestbreite 1 px, *Dünne Linien*, Umbau- und Vergleichsfarben wie heute ([M3.4 Darstellung im Grundriss](../Documentation/ui/ui-README.md#m34-darstellung-im-grundriss)); Vergleichsbilder vorher/nachher an `Test-8` belegen es.
- **Nicht drin:** Schnitt und Ansicht selbst (M25); Segmente für PDF/DXF (M15).
- **Fertig, wenn:** Die Zeilen „Zoomen im Grundriss“, „Geschoss wechseln“ und „Stiftset, Umbau-Filter oder Vergleichsmodus wechseln“ der [Abnahmekriterien](../Documentation/software-architektur/performance.md#10-abnahmekriterien) sind erfüllt; der Grundriss von `Test-8` braucht höchstens rund zehn Draw Calls pro Geschoss; ein Zoom erzeugt keine neue Geometrie; der ADR für Schnitt, Ansicht und Layout liegt vor.
- **Doku:** [Performance](../Documentation/software-architektur/performance.md), [Darstellung nach Archicad](../Documentation/plaene/plaene-README.md#darstellung-nach-archicad), [CAD-Attribute](../Documentation/zeichenwerkzeuge/cad-attribute.md)

### M30 – Performance: Rendering skalieren

- **Ziel:** Das 3D und die Bedienung bleiben bei 5000 Elementen flüssig. Beschlossen am 26.11.2026; läuft nur, wenn die Messung nach M27 die Abnahmekriterien für Bildrate und Fang verfehlt.
- **Umfang** ([Performance](../Documentation/software-architektur/performance.md), Abschnitt 6): `BatchedMesh` pro Surface und alle Kanten in einem Buffer (6.1); räumliche Batches, Kanten in der Ferne und beim Bewegen aus (6.2); räumlicher Index für Fang, Hover und Auswahl, `three-mesh-bvh` oder GPU-Picking im 3D, `Set` in der Rechteckauswahl (6.3); `shapeOf` im Hit-Test über Entity-ID und Cache-Key, `setComparison` ohne `structuredClone` (6.4).
- **Nicht drin:** Grundriss-Batches (M29).
- **Fertig, wenn:** Die Zeilen „Mausbewegung mit Fang“ und „3D-Orbit“ der [Abnahmekriterien](../Documentation/software-architektur/performance.md#10-abnahmekriterien) sind für die Fixture mit 5000 Elementen erfüllt; Auswahl, Hover und Ausblenden einzelner Bauteile funktionieren wie vorher; das 3D von `Test-8` braucht höchstens rund 50 Draw Calls.
- **Doku:** [Performance](../Documentation/software-architektur/performance.md), [Darstellungsarten der 3D-View](../Documentation/software-architektur/rendering-export.md#darstellungsarten-der-3d-view)

### Erweiterungen bestehender Meilensteine (seit 21.10.2026)

| Meilenstein | Kommt dazu | Doku |
| --- | --- | --- |
| M4 | Bedienung: Ein Druck mit mehr als 4 px Bewegung bis zum Loslassen zählt im Grundriss als Ziehen und verschluckt den Klick, auch beim Zeichnen; ein Rechteck lässt sich nicht aufziehen. Beim Zeichnen zählt er künftig als Klick an der Stelle des Loslassens, oder Aufziehen wird unterstützt (aus #200, 23.10.2026) | [Bedienung des Grundrisses](../Documentation/ui/ui-README.md#m4l-bedienung-des-grundrisses) |
| M5 | Deckschraffur der Decke mit verzerrter Ausrichtung (aus M3.4, seit dem Spec #167); **Umbau-Status** (Bestand, Abbruch, Neu) als Feld an jedem Bauteil, setzbar in Einstellungsdialog, Infobox und Werkzeug-Voreinstellung und als Kriterium in *Suchen & Auswählen*; ein eigener Zustand, unabhängig von Layern (aus `verbesserungen_PW.md`, 23.10.2026); Umbau-Filter für die Sitzung und Stiftset „Umbau“ vorgezogen aus M14 (Nachtrag 04.11.2026, #326, #327) | [Schraffur-Muster](../Documentation/zeichenwerkzeuge/cad-attribute.md#schraffur-muster), [Umbau-Status](../Documentation/zeichenwerkzeuge/zeichenwerkzeuge-README.md#gemeinsam-für-alle-3d-bauteile) |
| M8 | **Vergleich und Kommentare** (aus `verbesserungen_PW.md`, 23.10.2026): Die Vergleichsansicht (Compare Mode) färbt den Vergleich zweier Stände im Grundriss und in 3D (Bestand schwarz/grau, gelöscht orange, hinzugefügt blau; geändert wahlweise alt und neu überlagert oder violett; Farben in der Arbeitsumgebung änderbar), Basis frei wählbar (Working Changes gegen letzten Commit, gegen einen anderen Branch oder Commit); **Kommentare** zu Bauteilen wie in Word, als Threads im Projekt (Git, pro Thread mergebar); **Notizblock** in der Vergleichsansicht, ein- und ausblendbar, mit Verweisen auf Bauteile, im Projekt; **Branch pro View:** jede 2D- und 3D-View hält ihren Branch, Views verschiedener Branches sind gleichzeitig offen, jede mit farbiger Kennung, und eine View kann weitere Branches in eigener Farbe überlagern; **Commit mit Titel und Beschreibung**. Groß genug für zwei Specs (Git / Vergleich) | [Vergleich und Kommentare](../Documentation/git-struktur/git-struktur-README.md#vergleich-und-kommentare) |
| M9 | Ein Kommentar-Thread aus M8 lässt sich mit einem GitHub-Issue verknüpfen (aus `verbesserungen_PW.md`, 23.10.2026) | [Vergleich und Kommentare](../Documentation/git-struktur/git-struktur-README.md#vergleich-und-kommentare) |
| M11.2 | Profile aus dem Node *Profil*, Symbollinie aus Nodes (bis 23.11.2026 bei M11) | [Profile](../Documentation/zeichenwerkzeuge/cad-attribute.md#profile) |
| M12 | Bibliothek als Katalog über Freiform-Vorlagen und Objekte in drei Ablagen (Beschluss 23.11.2026), mit rund 30 mitgelieferten Freiform-Vorlagen, Gravitation; *Wand an Dach anpassen* wandert nach M20; Deckschraffur des Dachs mit verzerrter Ausrichtung (aus M3.4, seit dem Spec #167) | [Objekt](../Documentation/zeichenwerkzeuge/objekt.md) |
| M13 | Eine am Element ausgerichtete schräge Linienschar wird beim Spiegeln spiegelbildlich (aus dem Code-Review von M3.4, 23.10.2026). Seit 23.11.2026 bei M13.1: *Größe ändern*, Label, Radius-, Winkel- und Höhenkote, automatische Bemaßung, dauerhafte Hilfslinien, Zauberstab für 2D-Konturen, verzerrte Ausrichtung der Schraffur; bei M14: Autotext und Änderungswolke | [2D-Annotationen](../Documentation/zeichenwerkzeuge/2d-annotationen.md#werkzeuge) |
| M14 | Darstellen auf Geschossen, Trace & Reference, Weißmodell, Sonnenschatten, Masterlayout, Zeichnungstitel, Änderungsliste aus Git, Layer im Layout, Vektorschraffur der Oberfläche; Saved View auf dem Layout hält ihren Branch (folgt dem neuesten Stand, optional auf einen Commit fixiert), z. B. zwei Varianten nebeneinander (aus `verbesserungen_PW.md`, 23.10.2026). Seit 23.11.2026 bei M24: Modellansichtsoptionen, Override-Regeln, Umbau-Filter je Saved View (Filter für die Sitzung und Stiftset „Umbau“ seit M5, #326, #327); bei M25: Schnitthöhe, 3D-Schnitt, verdeckte Linien, Marker | [Pläne](../Documentation/plaene/plaene-README.md#darstellung-nach-archicad) |
| M15 | Ausgabe über Plansets; Stiftsets als JSON (Export und Import, aus M3.4 seit dem Spec #167) | [Plansets](../Documentation/plaene/plaene-README.md#plansets) |
| M18 | Auswahl in *3D* an Drahtmodell-Wänden: heute über die unsichtbare Fläche anklickbar, die Hervorhebung ist nicht zu sehen (aus dem Code-Review von M3.4, 23.10.2026) | [CAD-Attribute](../Documentation/zeichenwerkzeuge/cad-attribute.md#layer) |
