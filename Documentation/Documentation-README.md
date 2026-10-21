# Formwerk – Dokumentation

**Formwerk** (bisher *CAD Agent*) ist eine CAD/BIM-App für Architektur: zuerst als lokale Desktop-App, später auch als Web- und iPad-Version (siehe [Plattformen](software-architektur/plattformen.md)). Sie verbindet ArchiCAD-Präzision, SketchUp-Einfachheit und Grasshopper-Workflows mit einer KI, die mitzeichnet. Ein Projekt ist ein **Git-Ordner aus kleinen Textdateien** statt einer Binärdatei.

**Gebaut ist bisher der Walking Skeleton aus M1:** die Desktop-App (Tauri 2, React) mit Startseite, fester Anordnung der Oberfläche, Grundriss mit Wandwerkzeug, Panel *Prüfung* und Model Commit. Darunter liegen der Project Kernel (Rust-Bibliothek mit CLI: Projekt anlegen, lesen und prüfen, Wand anlegen, zwei Stände vergleichen), der Application Orchestrator, die Geometrie der geraden Wand über OpenCascade und lokales Git. Alles andere ist beschlossen, aber nicht umgesetzt; was genau gebaut ist, sagt der Stand auf jeder Seite.

> **Stand:** 18. Oktober 2026 · **Grundlage:** [`Refernez/Projekt.md`](Refernez/Projekt.md) und [`Refernez/formwerk-ui.html`](Refernez/formwerk-ui.html)
> Quellenlinks zeigen auf das alte Repo [`ghostcrawler24/CAD-Agent`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135), Commit `4471135`.
> Die Diagramme sind **Mermaid**-Flowcharts. GitHub zeigt sie direkt an; in VS Code braucht die Markdown-Vorschau die Erweiterung *Markdown Preview Mermaid Support*. Unter jedem Diagramm liegt es zusätzlich als **SVG** (zum Hineinzoomen) und **PNG** (für Word oder PDF) im Ordner `diagramme/` des Bereichs. Die Quelle ist immer der Mermaid-Code; nach einer Änderung werden SVG und PNG neu erzeugt.

## Bereiche

| Bereich | Inhalt |
| --- | --- |
| [MVP / Version 1.0](mvp.md) | Was die erste Version (Abgabe BMA) enthält und was sich gegenüber den ADRs ändert |
| [Archicad-Kernfunktionen](archicad-funktionen.md) | Welche Funktionen von Archicad übernommen werden, was anders ist, und die Leitplanken für Textformat, Git, Node-Flow und Modularität |
| [BIM-Daten](bim-daten/bim-daten-README.md) | Eigenschaften, Klassifizierung (IFC, eBKP-H), Nummerierung, Listen |
| [Zeichenwerkzeuge](zeichenwerkzeuge/zeichenwerkzeuge-README.md) | 3D-Werkzeuge (Wand, Decke, Fenster, Tür, Treppe, Freiform, Dach, Objekt), Verknüpfung, 2D-Annotationen, CAD-Attribute (Baustoffe, Schraffur-Muster, Oberflächen) |
| [Text-basiertes Speichern](text-basiertes-speichern/text-basiertes-speichern-README.md) | Projekt als Ordner aus JSON-Dateien: Ordnerstruktur, Aufbau einer Bauteil-Datei, Regeln |
| [Git-Struktur](git-struktur/git-struktur-README.md) | Projekt = Git-Repo: Save, Working Changes, Model Commit und Model Branch, Provenance |
| [Node-Flow](node-flow/node-flow-README.md) | Nodes für Geometrie und Parametrik: Haupt-Node und einfache Nodes, Node-Ansicht eines Bauteils, freie Grasshopper-Graphen, Nodes der Werkzeuge |
| [Routinen](routinen/routinen-README.md) | Organisation, Dokumentation, Berechnungen: Bemaßen, Beschriften, Mengen (bisher *Technical Workflow*). Kommen nach dem MVP |
| [Software-Architektur](software-architektur/software-architektur-README.md) | Zielarchitektur und Modularität, KI-Änderungsablauf, Plattformen (Desktop/Web/iPad), Rendering und Export, Project Kernel (der vorhandene Code) |
| [Views, Layouts und Plansets](plaene/plaene-README.md) | Pläne: Views, Saved Views, Layouts mit Plankopf, Plansets, Planindex, Export als PDF/DWG/DXF |
| [UI](ui/ui-README.md) | Oberfläche: Gestaltung (No-Gos), Grundanordnung, Bauteil-Liste, Einstellungsdialog, Flow Mode, Tastenkürzel, Schnittstelle zum Backend |
| [Glossar](../GLOSSARY.md) | Feste englische Fachbegriffe, gelten für alle Bereiche |

## Stand-Begriffe

Alle Bereiche markieren den Umsetzungsstand mit denselben Begriffen:

- **Gebaut:** In der App bzw. im Code umgesetzt, meist mit Angabe des Meilensteins („gebaut in M1“). Was davon noch fehlt, steht dabei.
- **Prototyp:** Der Kernel kann es lesen und prüfen.
- **Beschlossen:** Für das MVP festgelegt, aber noch nicht gebaut.
- **Später:** Bewusst aus dem MVP gestrichen.
- **Offen:** Nirgends entschieden.

⚠ markiert einen Widerspruch zwischen Quellen. Wo ein neuer Beschluss einen ADR ersetzt, steht „wird angepasst“ (Liste: [Geänderte ADRs](mvp.md#geänderte-adrs)).

## Übernahme aus dem alten Repo

| Was | Aktion |
| --- | --- |
| `CONTEXT.md`, `crates/`, `tests/support/`, `fixtures/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | **1:1 übernehmen** |
| `Projekt.md` | Ist in diesen Ordner aufgeteilt. Das Original liegt unverändert unter [`Refernez/`](Refernez/Projekt.md). |
| ADRs, deutsche Ursprungsdokumente, Architektur-Doku | **Nicht kopieren.** Bei Bedarf über die Quellenlinks nachlesen und verdichtet neu schreiben. |
| `.agents/skills/`, `skills-lock.json`, `docs/c4-architecture/`, `.github/workflows/`, `docs/agents/` | **Im alten Repo lassen** (Prozess-Tooling) |
