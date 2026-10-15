# Plan: Formwerk MVP

**Stand:** Entwurf vom 15.10.2026

Dieser Plan teilt das [MVP](../Documentation/mvp.md) in **Meilensteine**. Jeder Meilenstein wird mit `/to-spec` zu genau einem **Spec-Issue** und mit `/to-tickets` zu Tickets mit Blocking-Kanten. Der Plan legt nur Reihenfolge, Umfang und Abhängigkeiten fest. **Was** gebaut wird, steht in [`Documentation/`](../Documentation/Documentation-README.md); bei Widersprüchen gilt die Dokumentation.

## Ablauf pro Meilenstein

1. Neues Kontextfenster: `/to-spec Meilenstein <Mx> aus docs/plan.md`. Der Spec liest die verlinkten Dokumentationsseiten und legt die dort als „Beim Bauen festzulegen“ markierten Feldnamen fest.
2. Im selben Fenster: `/to-tickets` für den Spec.
3. Spec-Issue unten in die Tabelle eintragen, dann `/clear`.
4. Tickets mit `/implement` abarbeiten, eines pro Kontextfenster.

**Tickets nur für die nächsten ein bis zwei Meilensteine erstellen.** Specs dürfen früher entstehen; Tickets späterer Meilensteine würden sich auf Module beziehen, die es noch nicht gibt.

**Aufteilen:** Pro Meilenstein ein GitHub Milestone `Mx`. Meilensteine ohne gegenseitige Abhängigkeit (siehe Diagramm) laufen parallel; innerhalb eines Meilensteins zeigen die Blocking-Kanten, welches Ticket frei ist.

## Übersicht

| ID | Meilenstein | Abhängig von | Spec-Issue |
| --- | --- | --- | --- |
| M0 | Übernahme aus dem alten Repo | – | (kein Spec, Aufgabe) |
| P1 | Prototyp: OpenCascade aus Rust | M0 | (Prototyp) |
| M1 | Walking Skeleton | M0, P1 | |
| M2 | Wand vollständig und CAD-Attribute | M1 | |
| M3 | UI-Grundanordnung | M1 | |
| M4 | Decke, Fenster, Tür | M2 | |
| M5 | Blöcke und Verschachtelung | M4 | |
| M6 | Treppe | M4 | |
| P2 | Prototyp: Merge pro Bauteil | M1 | (Prototyp) |
| M7 | Git lokal: Branch, Verlauf, Merge | M1, P2 | |
| M8 | GitHub: Push/Pull, Issues | M7 | |
| M9 | KI: Ask, Approval, Full Access | M2, M3 | |
| M10 | Node-Ansicht und Freiform | M2, M3 | |
| M11 | Werkzeuge Priorität 2 | M4, M10 | |
| M12 | 2D-Werkzeuge | M2 | |
| M13 | Pläne: Views, Layouts, Plansets | M12, M7 | |
| M14 | Export | M13 | |
| M15 | Import | M5, M11 | |

```mermaid
flowchart LR
    M0 --> P1 --> M1
    M0 --> M1
    M1 --> M2 & M3 & P2
    M2 --> M4 --> M5 & M6
    P2 --> M7 --> M8
    M1 --> M7
    M2 & M3 --> M9 & M10
    M4 & M10 --> M11
    M2 --> M12
    M12 & M7 --> M13 --> M14
    M5 & M11 --> M15
```

Nach M1 gibt es vier unabhängige Stränge: **Werkzeuge** (M2, M4, M6), **UI** (M3), **Git** (P2, M7, M8) und ab M2 **2D/Pläne** (M12).

## Meilensteine

### M0 – Übernahme aus dem alten Repo

- **Ziel:** Der vorhandene Project Kernel baut und testet im neuen Repo.
- **Umfang:** `crates/`, `tests/support/`, `fixtures/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` 1:1 übernehmen. Die alte `CONTEXT.md` **nicht** als Datei übernehmen: fehlende Begriffe und ihre `_Avoid_`-Synonyme in [`GLOSSARY.md`](../GLOSSARY.md) nachtragen.
- **Doku:** [Übernahme aus dem alten Repo](../Documentation/Documentation-README.md#übernahme-aus-dem-alten-repo), [Project Kernel](../Documentation/software-architektur/project-kernel.md)

### P1 – Prototyp: OpenCascade aus Rust

- **Frage:** Lässt sich OpenCascade aus Rust hinter `trait GeometryEngine` anbinden und unter Windows bauen, und wie schnell entsteht daraus Anzeige-Geometrie für three.js?
- **Ergebnis:** Entscheidung über Binding und Build, festgehalten als ADR. Fließt in M1.
- **Doku:** [Rendering und Export](../Documentation/software-architektur/rendering-export.md#womit-gerendert-wird)

### M1 – Walking Skeleton

- **Ziel:** Ein dünner Pfad durch die ganze Architektur: App starten → Projektordner öffnen → gerade Wand im Grundriss zeichnen → über den Project Kernel gespeichert → Model Commit.
- **Umfang:** Tauri-App mit React-Shell; `BackendClient` mit aus Rust erzeugten TypeScript-Typen; Application Orchestrator; Viewport als abgeschlossene Komponente; `GeometryEngine` mit dem Ergebnis aus P1; Wand nur mit Achse, Dicke und Höhe; Fehler und Warnungen des Kernels sichtbar; lokaler Model Commit.
- **Nicht drin:** Einstellungsdialog, Schichten, 3D-Ansicht, Branches.
- **Doku:** [Software-Architektur](../Documentation/software-architektur/software-architektur-README.md), [Fehler und Warnungen](../Documentation/software-architektur/software-architektur-README.md#fehler-und-warnungen), [Schnittstelle zum Backend](../Documentation/ui/ui-README.md#schnittstelle-zum-backend), [Viewport](../Documentation/software-architektur/rendering-export.md#viewport-als-abgeschlossene-komponente), [Git-Ablauf](../Documentation/git-struktur/git-struktur-README.md#ablauf)

### M2 – Wand vollständig und CAD-Attribute

- **Ziel:** Die Wand ist so einstellbar wie in ArchiCAD und erscheint korrekt in Grundriss und 3D.
- **Umfang:** Alle Wand-Parameter (Bezugsseite inkl. Schicht und frei, Bogen, Neigung, Versatz, Verknüpfung, Anschlüsse); Einstellungsdialog als Haupt-Node; Baustoffe, Aufbau, Schraffur-Muster, Stifte, Layer, Oberflächen; Einheiten; 3D-View.
- **Doku:** [Wand](../Documentation/zeichenwerkzeuge/wand.md), [Verknüpfung](../Documentation/zeichenwerkzeuge/zeichenwerkzeuge-README.md#verknüpfung), [CAD-Attribute](../Documentation/zeichenwerkzeuge/cad-attribute.md), [Einstellungsdialog](../Documentation/ui/ui-README.md#einstellungsdialog), [Bauteil-Datei](../Documentation/text-basiertes-speichern/bauteil-datei.md)

### M3 – UI-Grundanordnung

- **Ziel:** Die Oberfläche hat ihre feste Grundanordnung und lässt sich per Snapping umstellen.
- **Umfang:** Linkes Panel (Navigator, Git-Platzhalter), Tabs mit bis zu 4 Split-Views, rechtes Panel (KI-Chat-Platzhalter, Bauteil-Liste); Panels als abgeschlossene Komponenten; Snapping und Andock-Zonen; Anordnung lokal pro Nutzer; Tastenkürzel; Gestaltungsregeln.
- **Nicht drin:** Flow Mode und Topbar (Design wird überarbeitet).
- **Doku:** [UI](../Documentation/ui/ui-README.md), [`Refernez/formwerk-ui.html`](../Refernez/formwerk-ui.html)

### M4 – Decke, Fenster, Tür

- **Ziel:** Die übrigen Werkzeuge der Priorität 1 außer der Treppe.
- **Umfang:** Decke/Boden mit Bezugsseite, Gefälle und Aussparungen durch Darüberzeichnen; Fenster und Tür als Subblöcke der Wand mit Rahmen, Verglasung, Flügel, Aufschlag, Fensterbank, Türblatt, Zarge; ungültig machende Wandänderung erlaubt, mit Warnung.
- **Doku:** [Decke](../Documentation/zeichenwerkzeuge/decke.md), [Fenster und Tür](../Documentation/zeichenwerkzeuge/fenster-tuer.md), [Nodes der Werkzeuge](../Documentation/node-flow/werkzeug-nodes.md)

### M5 – Blöcke und Verschachtelung

- **Ziel:** Blöcke und Subblöcke beliebig tief, flach im Ordner des Blocks abgelegt, mit Promotion bei Bedarf.
- **Doku:** [Verschachtelung](../Documentation/text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung), [Ordnerstruktur](../Documentation/text-basiertes-speichern/ordnerstruktur.md)

### M6 – Treppe

- **Doku:** [Treppe](../Documentation/zeichenwerkzeuge/treppe.md), [Nodes der Werkzeuge](../Documentation/node-flow/werkzeug-nodes.md)

### P2 – Prototyp: Merge pro Bauteil

- **Frage:** Wie sieht Konfliktlösung pro Bauteil auf dem Textformat aus, inkl. Umnummerierung von IDs und Abhängigkeitsreihenfolge (Fenster nach Wand)?
- **Ergebnis:** Zustandsmodell des Merges als ADR. Fließt in M7.
- **Doku:** [Merge und Konflikte](../Documentation/git-struktur/git-struktur-README.md#merge-und-konflikte)

### M7 – Git lokal: Branch, Verlauf, Merge

- **Ziel:** Branches anlegen, wechseln, vergleichen und mit Konfliktlösung mergen; Verlauf als Grafik.
- **Doku:** [Git-Struktur](../Documentation/git-struktur/git-struktur-README.md), [Linkes Panel](../Documentation/ui/ui-README.md#linkes-panel-navigator-und-git)

### M8 – GitHub: Push/Pull, Issues

- **Ziel:** Ein Projekt zwischen zwei Computern über GitHub austauschen; Issues in Formwerk anzeigen und erstellen.
- **Umfang:** OAuth im Browser, Zugang im Schlüsselbund; Push/Pull; verständliche Meldung bei abgelehntem Push; Issues mit `#id`-Links auf Bauteile.
- **Doku:** [Umfang im MVP (Git)](../Documentation/git-struktur/git-struktur-README.md#umfang-im-mvp)

### M9 – KI: Ask, Approval, Full Access

- **Ziel:** Die KI zeichnet über den Project Kernel mit, in den drei AI Interaction Modes.
- **Umfang:** `AiProvider`; Ask, Approval (Hervorhebung bis alles angenommen oder abgelehnt ist), Full Access; AI Repair Attempt bei Fehlern; Sperre free/locked pro Element; Referenzen auf Storeys, Elemente, Parameter; Anhänge; Provenance.
- **Doku:** [KI-Änderungsablauf](../Documentation/software-architektur/ki-aenderungsablauf.md), [KI-Chat](../Documentation/ui/ui-README.md#ki-chat)

### M10 – Node-Ansicht und Freiform

- **Ziel:** Der Node-Tree eines Bauteils ist sichtbar und bearbeitbar und rechnet live neu; Freiform als eigenes Element mit Nodes in seiner Datei.
- **Doku:** [Node-Flow](../Documentation/node-flow/node-flow-README.md), [Freiform](../Documentation/zeichenwerkzeuge/freiform.md)

### M11 – Werkzeuge Priorität 2

- **Ziel:** Dach, Stütze, Balken, Geländer, Objekt.
- **Hinweis:** Groß genug für zwei Specs (Dach und Geländer / Stütze, Balken, Objekt), falls `/to-tickets` zu viele Tickets erzeugt.
- **Doku:** [Dach](../Documentation/zeichenwerkzeuge/dach.md), [Stütze und Balken](../Documentation/zeichenwerkzeuge/stuetze-balken.md), [Objekt](../Documentation/zeichenwerkzeuge/objekt.md), [Zurückgestellt → jetzt im MVP](../Documentation/zeichenwerkzeuge/zurueckgestellt.md#jetzt-im-mvp)

### M12 – 2D-Werkzeuge

- **Ziel:** Linie, Polylinie, Kreis, Schraffur, Bemaßung (Maß und Kote), Text, Freiform (2D).
- **Doku:** [2D-Annotationen](../Documentation/zeichenwerkzeuge/2d-annotationen.md)

### M13 – Pläne: Views, Layouts, Plansets

- **Ziel:** Views (Grundriss, Schnitt, Ansicht, 3D), Saved Views, Layouts A4–A0 mit Plankopf, Plansets, Planindex als Commit mit Git-Tag.
- **Doku:** [Views, Layouts und Plansets](../Documentation/plaene/plaene-README.md)

### M14 – Export

- **Ziel:** Layout als PDF, DWG, DXF; Planset als einzelne oder zusammengefasste PDFs; Modell als IFC und OBJ.
- **Vorher entscheiden:** Lizenz der Open Design Alliance für DWG.
- **Doku:** [Drei Ebenen für den Export](../Documentation/software-architektur/rendering-export.md#drei-ebenen-für-den-export), [Export (Pläne)](../Documentation/plaene/plaene-README.md#export)

### M15 – Import

- **Ziel:** DWG, DXF, IFC und OBJ werden ins Textformat umgewandelt und, wo möglich, in Formwerk-Bauteile parametrisiert.
- **Doku:** [Import](../Documentation/text-basiertes-speichern/text-basiertes-speichern-README.md#import), [Import-Dialog](../Documentation/ui/ui-README.md#import-dialog)
