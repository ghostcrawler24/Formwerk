# Plan: Formwerk MVP

**Stand:** 16.10.2026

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
| **25.10.2026** | Alle Meilensteine gebaut und auf `main` |
| bis 20.12.2026 | Feinschliff und Dokumentation; M17 Formwerk-Konto als Letztes, vor dem User Testing |
| nach Neujahr | Abgabe der BMA |

10–12 Stunden pro Tag. Jeder Tag startet mit `/to-spec` und `/to-tickets` für seine Meilensteine; parallele Meilensteine laufen in getrennten Sessions mit eigenem Worktree (siehe [Wegweiser](wegweiser.md)). Was sich verschiebt, wenn ein Tag ausfällt, zeigt das Diagramm.

| Tag | Pascal | Partner |
| --- | --- | --- |
| Fr 16.10. | M0, P1 | |
| Sa 17.10. | M1, M2 | |
| So 18.10. | M3, **M4L** | |
| Mo 19.10. | M5, M13 | |
| Di 20.10. | M6, M7, P2 | M4 (auf Basis von M4L) |
| Mi 21.10. | M8, M10 | M4 |
| Do 22.10. | M11, M9 | M4 |
| Fr 23.10. | M12 | |
| Sa 24.10. | M14 | |
| So 25.10. | M15, M16 | |

**M4L direkt nach M3:** Sobald M3 fertig ist, kommt M4L, egal an welchem Tag. Danach hängt nichts mehr am Partner: M8, M10 und M11 brauchen nur M4L, das echte M4 ersetzt es später.

**Sehr knapp:** Meilensteine wie M3, M8, M14 oder der Export sind in fertigen CAD-Programmen Arbeit von Monaten. Fällt der Plan zurück, sind das die Kandidaten zum Kürzen, in dieser Reihenfolge (Entscheidung liegt bei dir): M16 Import nur als Freeform statt parametrisiert · DWG in M15 (hängt ohnehin an der Lizenz der Open Design Alliance) · das Mehrflächendach in M12. Was bis 25.10. nicht steht, wandert in den Feinschliff bis 20.12.

## Rollen

| Wer | Was |
| --- | --- |
| **Pascal** | Alle Meilensteine außer den markierten |
| **Partner** | Ab 20.10.: M4 UI-Grundanordnung auf Basis von M4L; außerdem die BMA-Dokumentation außerhalb dieses Repos |

## Regeln

- **Ablauf pro Meilenstein:** Spec und Tickets entstehen **direkt vor dem Bauen**, damit sie sich auf den Code beziehen, den es dann gibt. Welche Skills wann: [Wegweiser](wegweiser.md).
- **Ein Meilenstein = ein Branch, ein Ticket = ein Commit mit Test.** Branch `m<x>-<slug>`, Commit `… (#n)`, am Ende PR nach `main`. Wer was claimt, welche Tickets parallel laufen können und wie man zwischen Branches wechselt: [`docs/agents/workflow.md`](agents/workflow.md).
- **Teststrategie:** [ADR 0001](adr/0001-teststrategie.md). Fachlogik über den Project Kernel mit Fixtures, UI gegen gemockten `BackendClient`, End-to-End nur für die „Fertig, wenn“-Demos.
- **Feldnamen** („Beim Bauen festzulegen“): Der Spec schlägt sie vor, du bestätigst sie, das Issue trägt sie in die Doku-Seite nach, die sie offen lässt.
- **ADRs:** `docs/adr/` bekommt nur neue Entscheidungen (Ergebnisse von P1 und P2, Entscheidungen aus Specs). Die Tabelle [Geänderte ADRs](../Documentation/mvp.md#geänderte-adrs) wird nicht nachgeschrieben; es gilt die Doku.
- **GitHub:** Pro Meilenstein ein GitHub Milestone `M0`…`M17`, `M3.1`, `M4L`, `P1`, `P2`.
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
| M3.1 | Zeichenhilfen und Messen | M3 | Werkzeuge | Pascal | in Arbeit | [#98](https://github.com/ghostcrawler24/Formwerk/issues/98) |
| M4L | Minimal-Shell | M1 | UI | Pascal | offen | |
| M4 | UI-Grundanordnung | M4L | UI | Partner | offen | |
| M5 | Decke, Fenster, Tür | M3 | Werkzeuge | Pascal | offen | |
| M6 | Treppe | M5 | Werkzeuge | Pascal | offen | |
| M7 | Blöcke und Verschachtelung | M5 | Werkzeuge | Pascal | offen | |
| P2 | Prototyp: Merge pro Bauteil | M5 | Git | Pascal | offen | (Prototyp) |
| M8 | Git lokal: Branch, Verlauf, Merge | P2, M4L | Git | Pascal | offen | |
| M9 | GitHub: Push/Pull, Issues | M8 | Git | Pascal | offen | |
| M10 | KI: Ask, Approval, Full Access | M3, M4L | KI | Pascal | offen | |
| M11 | Node-Ansicht und Freiform | M3, M4L | Nodes | Pascal | offen | |
| M12 | Dach und Objekt | M5, M11 | Werkzeuge | Pascal | offen | |
| M13 | 2D-Werkzeuge | M2 | 2D/Pläne | Pascal | offen | |
| M14 | Pläne: Views, Layouts, Plansets | M3, M8, M13 | 2D/Pläne | Pascal | offen | |
| M15 | Export | M12, M14 | 2D/Pläne | Pascal | offen | |
| M16 | Import | M7, M12 | Werkzeuge | Pascal | offen | |
| M17 | Formwerk-Konto | M10, M4L | Basis | Pascal | offen | |

```mermaid
flowchart LR
    M0["M0 Übernahme und Tooling"]
    P1["P1 Prototyp OpenCascade"]
    M1["M1 Walking Skeleton"]
    M2["M2 Bearbeiten und Storeys"]
    M3["M3 Wand und CAD-Attribute"]
    M31["M3.1 Zeichenhilfen und Messen"]
    M4L["M4L Minimal-Shell"]
    M4["M4 UI-Grundanordnung"]
    M5["M5 Decke, Fenster, Tür"]
    M6["M6 Treppe"]
    M7["M7 Blöcke und Verschachtelung"]
    P2["P2 Prototyp Merge"]
    M8["M8 Git lokal"]
    M9["M9 GitHub"]
    M10["M10 KI"]
    M11["M11 Node-Ansicht und Freiform"]
    M12["M12 Dach und Objekt"]
    M13["M13 2D-Werkzeuge"]
    M14["M14 Pläne"]
    M15["M15 Export"]
    M16["M16 Import"]
    M17["M17 Formwerk-Konto"]
    M0 --> P1 --> M1
    M1 --> M2 & M4L
    M4L --> M4
    M2 --> M3 & M13
    M3 --> M31
    M3 --> M5 --> M6 & M7 & P2
    P2 & M4L --> M8 --> M9
    M3 & M4L --> M10 & M11
    M5 & M11 --> M12
    M3 & M8 & M13 --> M14
    M12 & M14 --> M15
    M7 & M12 --> M16
    M10 & M4L --> M17
```

*Als Datei: [SVG](diagramme/svg/plan-abhaengigkeiten.svg) · [PNG](diagramme/png/plan-abhaengigkeiten.png)*

**Parallel möglich:** Ab M1 laufen **UI** (M4L, danach M4 beim Partner) und **Werkzeuge** (M2 →) nebeneinander. Ab M2 kommt **2D** (M13) dazu, ab M5 **Git** (P2 → M8 → M9), ab M3 + M4L **KI** (M10) und **Nodes** (M11). M4 blockiert nichts. Innerhalb eines Meilensteins entscheidet die Frontier (siehe [Workflow](agents/workflow.md#frontier)).

**Warum diese Kanten:** P2 braucht Fenster und Wand, um die Reihenfolge „Fenster nach Wand“ zu testen (M5). M8 zeigt Git im linken Panel (M4L). M10 braucht Chat und Bauteil-Liste im rechten Panel (M4L) und echte Parameter (M3). M11 braucht einen Platz für die Node View (M4L). M4 baut auf M4L auf und ersetzt es. M12 braucht die Aussparungen der Decke für Ausschnitte in Dachflächen und die Wand für das Verschneiden am Dach (M5) sowie den Node *Objekt* (M11). M14 braucht Schnitt und Ansicht aus 3D (M3), Annotationen (M13) und Git-Tags für den Planindex (M8). M16 parametrisiert in alle Bauteilarten (M12) und legt verschachtelte Blöcke an (M7). M17 hängt das Formwerk-Konto in *Einstellungen › Konten* ein, wo schon die KI-Zugänge liegen (M10), und braucht die Startseite in der Shell (M4L).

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

### M4L – Minimal-Shell

- **Ziel:** Eine vereinfachte Grundanordnung, die den Layout-Vertrag erfüllt, damit M8, M10 und M11 ihre Panels einhängen können, ohne auf M4 zu warten.
- **Wann:** Direkt nach M3.
- **Umfang:** Feste Grundanordnung (Topbar minimal, linkes Panel, Mitte mit Tabs, rechtes Panel, Statusleiste); Seitenpanels ein- und ausblenden; eine View pro Tab; Werkzeugleiste fest links; [Infobox](../Documentation/ui/ui-README.md#infobox) fest in der Topbar; Gestaltungsregeln und Eckradien. **Bedienung des Grundrisses** ([UI](../Documentation/ui/ui-README.md#verbesserungen-nach-m2)): Panels ein- und ausblenden als erstes Ticket; Werkzeugleiste mit Symbolen und Tooltips mit Kurzbefehl („Wand (W)“); Infobox mit Dicke, Höhe und Bezugsseite, änderbar; Rechtsklick-Menü am Bauteil (Löschen, Bezugsseite, Eigenschaften); Rückgängig-Verlauf als Ausklappliste (nur lokal, nicht Git); Storey-Wechsler am Rand mit blassem Geschoss darunter; Navigation (Alles zeigen, Leertaste + Ziehen, Zoom-Anzeige, mitzoomendes Raster).
- **Pragmatisch:** Alles muss funktionieren, aber nicht visuell ansprechend sein. Dialoge sind Parameterlisten ohne visuelle Darstellung; die Gestaltung kommt mit M4.
- **Nicht drin (bleibt für M4):** Snapping und Andock-Zonen, Anordnung pro Nutzer speichern, Split-Views, View auf zweitem Bildschirm, Werkzeugleiste an 4 Seiten.
- **Fertig, wenn:** Ein Test-Panel lässt sich links und rechts einhängen, Tabs öffnen und schließen sich, und beide Seitenpanels lassen sich ein- und ausblenden; Storey-Popup (M2) und Einstellungsdialog (M3) laufen darin unverändert.
- **Doku:** [Grundanordnung](../Documentation/ui/ui-README.md#grundanordnung), [Gestaltung](../Documentation/ui/ui-README.md#gestaltung-was-vermeiden)

### M4 – UI-Grundanordnung

- **Ziel:** Die Oberfläche hat ihre volle Grundanordnung und lässt sich per Snapping umstellen. Baut auf M4L auf und ersetzt es; der Layout-Vertrag bleibt, sodass alle Panels unverändert weiterlaufen.
- **Umfang:** Alles, was M4L auslässt: Snapping und Andock-Zonen, Panels frei umstellen, Anordnung lokal pro Nutzer, zurück zur Grundanordnung, Tabs mit bis zu 4 Split-Views, View auf zweitem Bildschirm, Werkzeugleiste an 4 Seiten, Infobox wahlweise in Topbar oder Statusleiste. **Visuelle Werkzeug-Popups** mit Vorschau in 2D und 3D, optionale Teile erst sichtbar, wenn sie eingeschaltet sind (siehe [Einstellungsdialog](../Documentation/ui/ui-README.md#einstellungsdialog)); sie bauen auf der Parameterliste aus M3 auf, ein Werkzeug nach dem anderen, sobald es gebaut ist. **Gestaltung** ([UI](../Documentation/ui/ui-README.md#verbesserungen-nach-m2)): reduziertes Farbkonzept (Weiß und Schwarzgrau, Orange nur als Akzent), Linien statt Kästen mit 1 px, eigene Schrift und festes 4-px-Raster, einheitliche Linien-Icons für die Werkzeugleiste.
- **Vorher entscheiden:** ob es eine Befehlsleiste (Strg+K) gibt; die UI-Doku schließt sie bisher aus.
- **Nicht drin:** Flow Mode und Topbar-Design (werden überarbeitet).
- **Fertig, wenn:** Das rechte Panel per Ziehen nach links docken, App neu starten, die Anordnung ist erhalten; „Grundanordnung“ stellt sie wieder her; Git-Panel, KI-Chat und Node View laufen ohne Änderung weiter; Doppelklick auf eine Wand öffnet das visuelle Popup mit 2D- und 3D-Vorschau, und Einschalten des Sockels blendet seinen Abschnitt ein.
- **Doku:** [UI](../Documentation/ui/ui-README.md), [`Documentation/Refernez/formwerk-ui.html`](../Documentation/Refernez/formwerk-ui.html)

### M5 – Decke, Fenster, Tür

- **Ziel:** Die übrigen Werkzeuge der Priorität 1 außer der Treppe.
- **Umfang:** Decke/Boden mit Reference Side, Gefälle und Aussparungen durch Darüberzeichnen; Fenster und Tür als Subblocks der Wand mit Rahmen, Verglasung, Flügel, Aufschlag, Fensterbank, Türblatt, Zarge; eine Wandänderung, die ein Fenster ungültig macht, ist erlaubt und erzeugt eine Warnung.
- **Kernel anpassen:** Fenster oder Tür, die nicht in die Wand passen, sind eine Validation Warning statt eines Validation Error (betroffene Tests anpassen); Decke als Polygon mit Aussparungen statt Rechteck aus `size`.
- **Fertig, wenn:** Eine Decke mit Aussparung und eine Wand mit Fenster und Tür; die Wand wird so gekürzt, dass das Fenster herausragt, und das Fenster ist mit Warnung markiert.
- **Doku:** [Decke](../Documentation/zeichenwerkzeuge/decke.md), [Fenster und Tür](../Documentation/zeichenwerkzeuge/fenster-tuer.md), [Nodes der Werkzeuge](../Documentation/node-flow/werkzeug-nodes.md)

### M6 – Treppe

- **Kernel anpassen:** Die feste Typliste (wall, slab, column, beam, window, door, genericObject) und die Rollen-Regel durch eine Tabelle pro Typ ersetzen; Treppe eintragen.
- **Fertig, wenn:** Eine Treppe verbindet zwei Storeys, ihre Parameter sind im Einstellungsdialog änderbar, und Grundriss und 3D zeigen sie.
- **Doku:** [Treppe](../Documentation/zeichenwerkzeuge/treppe.md), [Nodes der Werkzeuge](../Documentation/node-flow/werkzeug-nodes.md)

### M7 – Blöcke und Verschachtelung

- **Ziel:** Blöcke und Subblocks beliebig tief, flach im Ordner des Blocks abgelegt, mit Promotion bei Bedarf.
- **Kernel anpassen:** Ein Subblock darf Host sein (heute nur ein Block); die Regel „nur window und door sind Subblock“ für Promotion öffnen; prüfen, dass alle Subblocks im Ordner ihres obersten Blocks liegen und `hostRef` keine Zyklen bildet; Löschen über alle Ebenen; Cache-Key über die ganze Host-Kette.
- **Fertig, wenn:** Ein Fensterrahmen bekommt einen eigenen Subblock (Promotion), die Dateien liegen flach im Ordner der Wand, und Löschen der Wand löscht alles darunter.
- **Doku:** [Verschachtelung](../Documentation/text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung), [Ordnerstruktur](../Documentation/text-basiertes-speichern/ordnerstruktur.md)

### P2 – Prototyp: Merge pro Bauteil

- **Frage:** Wie sieht Konfliktlösung pro Bauteil auf dem Textformat aus, inkl. Umnummerierung von IDs und Abhängigkeitsreihenfolge (Fenster nach Wand)?
- **Fertig, wenn:** Zwei Branches ändern dieselbe Wand und ihr Fenster unterschiedlich, der Prototyp löst den Konflikt pro Bauteil, und das Zustandsmodell ist als ADR festgehalten.
- **Doku:** [Merge und Konflikte](../Documentation/git-struktur/git-struktur-README.md#merge-und-konflikte)

### M8 – Git lokal: Branch, Verlauf, Merge

- **Ziel:** Model Branches anlegen, wechseln, vergleichen und mit Konfliktlösung mergen; Verlauf als Grafik im linken Panel.
- **Kernel anpassen:** Die Change Summary vergleicht pro Bauteil und Parameter statt über den Text (heute zählt reine Formatierung als Änderung, und neue Storey-Felder bleiben unsichtbar); Typ-Präfix der ID prüfen; Umnummerieren beim Merge im Provenance Log festhalten.
- **Fertig, wenn:** Der Fall aus P2 läuft in der App: zwei Branches, Konflikt an einer Wand, Lösung pro Bauteil, Merge-Commit im Verlaufsbaum sichtbar.
- **Doku:** [Git-Struktur](../Documentation/git-struktur/git-struktur-README.md), [Linkes Panel](../Documentation/ui/ui-README.md#linkes-panel-navigator-und-git)

### M9 – GitHub: Push/Pull, Issues

- **Umfang:** OAuth im Browser, Zugang im Schlüsselbund; Push/Pull; verständliche Meldung bei abgelehntem Push; Issues anzeigen und erstellen mit `#id`-Links auf Bauteile.
- **Fertig, wenn:** Zwei Computer bearbeiten dasselbe Projekt über GitHub, und ein Issue „#wall-001 zu dünn“ wählt per Klick die Wand aus.
- **Doku:** [Umfang im MVP (Git)](../Documentation/git-struktur/git-struktur-README.md#umfang-im-mvp)

### M10 – KI: Ask, Approval, Full Access

- **Umfang:** `AiProvider` mit Adaptern für Claude und OpenAI, API-Key im Schlüsselbund, OpenAI-Adapter mit einstellbarer Adresse für lokale Modelle (experimentell); Modell im Chat frei wählbar, Standardmodell pro Anbieter; Verbrauch und geschätzte Kosten pro Tag und Monat unter *Einstellungen › Konten* (siehe [KI-Anbieter und Zugang](../Documentation/software-architektur/ki-aenderungsablauf.md#ki-anbieter-und-zugang)); die drei AI Interaction Modes; Hervorhebung im Approval Mode, bis alles angenommen oder abgelehnt ist; AI Repair Attempt bei Validation Errors; AI Access free/locked; Referenzen auf Storeys, Elemente, Parameter; Anhänge; Provenance.
- **Kernel anpassen:** AI Access free/locked lesen und prüfen (ein Verstoß ist ein Validation Error); den Provenance Log mit Auftrag und Ergebnis lesen statt nur seine Zeilen zu zählen.
- **Fertig, wenn:** Im Approval Mode schlägt die KI zwei Wände vor, eine wird angenommen, eine abgelehnt; eine gesperrte Wand bleibt unverändert, und der Provenance Log enthält den Auftrag.
- **Doku:** [KI-Änderungsablauf](../Documentation/software-architektur/ki-aenderungsablauf.md), [KI-Chat](../Documentation/ui/ui-README.md#ki-chat)

### M11 – Node-Ansicht und Freiform

- **Ziel:** Der Node-Graph eines Bauteils ist in der Node View sichtbar, bearbeitbar und rechnet live neu; Freeform als eigenes Element mit Node Workflow in ihrer Datei.
- **Umfang (auch):** [Vorschau-Fenster](../Documentation/node-flow/node-flow-README.md#vorschau) in der Node View: in eine der 4 Ecken snappbar, frei vergrößerbar, 2D/3D umschaltbar, einfach schattiert; Fokus und Ebenen darüber (fest oder „folgt automatisch“), Rest ausgeblendet; ausgewählter Node wird hervorgehoben.
- **Kernel anpassen:** Typ `freeform` mit Node-Graph in der Datei; `genericObject` mit `kind: primitive` entfernen (Fixture und Tests).
- **Fertig, wenn:** Ein Supplementary Node an einer Wand ändert ihre Geometrie live, und eine Freeform aus Basic Nodes wird gespeichert und nach Neustart neu berechnet. Die Vorschau zeigt beim Fenster mit 1 Ebene darüber Fenster und Wand ohne den Rest des Modells, und ein ausgewählter Node ist darin hervorgehoben.
- **Doku:** [Node-Flow](../Documentation/node-flow/node-flow-README.md), [Freiform](../Documentation/zeichenwerkzeuge/freiform.md)

### M12 – Dach und Objekt

- **Ziel:** Die übrigen 3D-Werkzeuge der Priorität 2 (die Freiform kommt schon mit M11). Stütze, Balken und Geländer sind seit 13.10.2026 nicht im MVP.
- **Umfang:** Einzeldachfläche mit Neigung in Grad, Ortgang senkrecht, Traufwinkel einstellbar; verknüpfte Dachflächen (Standard: Traufen fest, pro Verknüpfung umstellbar); Assistent Sattel-/Walm-/Pultdach aus Umriss; Ausschnitte in Dachflächen; Verschneidungswerkzeug (Wand an Dachunterseite abschneiden); Mehrflächendach **experimentell**. Objekt-Werkzeug zum Platzieren und Skalieren von Bibliotheksobjekten.
- **Kernel anpassen:** Typ für das Dach eintragen (ein heutiger CLI-Test nutzt ausgerechnet `roof` als ungültigen Typ); „Dicke oder Aufbau“ auch für das Dach; column und beam aus der Typliste nehmen.
- **Hinweis:** Groß genug für zwei Specs (Dach / Objekt), falls `/to-tickets` zu viele Tickets erzeugt.
- **Fertig, wenn:** Ein Satteldach aus dem Assistenten; die Neigung einer Seite ändern, der First wandert und die andere Seite passt sich an; eine Giebelwand wird am Dach abgeschnitten; ein Objekt wird platziert und skaliert; alles ist im Einstellungsdialog änderbar und erscheint in Grundriss und 3D.
- **Doku:** [Dach](../Documentation/zeichenwerkzeuge/dach.md), [Objekt](../Documentation/zeichenwerkzeuge/objekt.md), [Wand: Verschneidungswerkzeug](../Documentation/zeichenwerkzeuge/wand.md), [Zurückgestellte Werkzeuge](../Documentation/zeichenwerkzeuge/zurueckgestellt.md)

### M13 – 2D-Werkzeuge

- **Ziel:** Linie, Polylinie, Kreis, Schraffur, Bemaßung (Maß und Kote), Text, 2D-Freeform als Annotation Objects einer View.
- **Kernel anpassen:** Bemaßungen beim Ändern ihres Bauteils als stale markieren (heute liest der Kernel stale nur aus dem `status` der Datei; orphaned erkennt er schon selbst).
- **Fertig, wenn:** Jedes Werkzeug legt ein Annotation Object an, das sich mit der Mechanik aus M2 auswählen, verschieben und löschen lässt.
- **Doku:** [2D-Annotationen](../Documentation/zeichenwerkzeuge/2d-annotationen.md)

### M14 – Pläne: Views, Layouts, Plansets

- **Ziel:** Views (Grundriss, Schnitt, Ansicht, 3D), Saved Views, Layouts A4–A0 mit Title Block, Plansets, Layout Revision als Model Commit mit Git-Tag.
- **Kernel anpassen:** `saved-views/`, `layouts/` (mit eigenen `annotations/`) und `plansets/` als Project Records erkennen (heute nur auf gültiges JSON geprüft); die Darstellung (`display.style`, Filter) wandert von der View in die Saved View; View Overrides nur für die Darstellung zulassen.
- **Fertig, wenn:** Ein Layout A3 mit Grundriss und Schnitt als Saved Views und ausgefülltem Title Block; „Neuer Index“ erzeugt Tag `layout-01/A`, und die Historie lässt sich auf Index-Commits filtern.
- **Doku:** [Views, Layouts und Plansets](../Documentation/plaene/plaene-README.md)

### M15 – Export

- **Ziel:** Layout als PDF, DWG, DXF; Planset als einzelne oder zusammengefasste PDFs; Modell als IFC und OBJ.
- **Vorher entscheiden:** Lizenz der Open Design Alliance für DWG.
- **Fertig, wenn:** Das Layout aus M14 als PDF und DXF exportiert und in einem fremden Programm geöffnet; das Modell als IFC in einem IFC-Viewer geöffnet.
- **Doku:** [Drei Ebenen für den Export](../Documentation/software-architektur/rendering-export.md#drei-ebenen-für-den-export), [Export (Pläne)](../Documentation/plaene/plaene-README.md#export)

### M16 – Import

- **Ziel:** DWG, DXF, IFC und OBJ werden ins Textformat umgewandelt und, wo möglich, in Formwerk-Bauteile parametrisiert.
- **Fertig, wenn:** Die IFC-Datei aus M15 wird wieder importiert, Wände kommen als Wand-Bauteile zurück, Unbekanntes als Freeform oder Objekt.
- **Doku:** [Import](../Documentation/text-basiertes-speichern/text-basiertes-speichern-README.md#import), [Import-Dialog](../Documentation/ui/ui-README.md#import-dialog)

### M17 – Formwerk-Konto

- **Ziel:** Eigenes Konto mit Anmeldung über E-Mail oder Google, um Einstellungen abzugleichen, die Lizenz zu prüfen und Web und iPad vorzubereiten.
- **Wann:** Als Letztes, nach den übrigen Meilensteinen, spätestens im Feinschliff vor dem User Testing.
- **Vorher entscheiden:** welcher gehostete Dienst (z. B. Supabase, Firebase, Clerk).
- **Umfang:** `AccountService`; Anmelden und Konto erstellen auf der Startseite; *Einstellungen › Konten*; Abgleich von Arbeitsumgebung und Werkzeug-Voreinstellungen; Lizenzprüfung; Formwerk läuft ohne Internet weiter.
- **Fertig, wenn:** Auf Rechner A anmelden und eine Werkzeug-Voreinstellung ändern, auf Rechner B mit demselben Konto anmelden, die Voreinstellung ist da; ohne Internet startet Formwerk und das Projekt lässt sich bearbeiten.
- **Doku:** [Formwerk-Konto](../Documentation/software-architektur/konto.md)
