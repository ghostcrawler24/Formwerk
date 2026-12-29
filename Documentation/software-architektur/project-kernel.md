# Project Kernel – der Code als Flowchart

Der lauffähige Code ist ein Rust-Workspace. Den Project Kernel bilden zwei Teile davon:

- [`crates/project-kernel`](../../crates/project-kernel/src/): die Bibliothek, ca. 4.000 Zeilen. Abhängigkeiten sind nur `serde` und `serde_json`.
- [`crates/cad-agent-kernel`](../../crates/cad-agent-kernel/src/main.rs): ein kleines Kommandozeilen-Programm (CLI) mit 182 Zeilen.

Dazu kommen 121 Tests und 15 Testprojekte (Stand M1).

Seit P1 gehört die Geometrie zum Workspace, seit M1 als zwei Crates ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md)): [`crates/geometry`](../../crates/geometry/) ist die Schnittstelle ohne OpenCascade; es nimmt die typisierten Wandparameter, die der Project Kernel für ein geladenes Projekt anbietet ([ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md)), und gibt jede gerade Wand an eine austauschbare Engine. [`crates/geometry-occt`](../../crates/geometry-occt/) macht daraus über OpenCascade ein Anzeige-Mesh ([Rendering und Export](rendering-export.md#womit-gerendert-wird), [ADR 0002](../../docs/adr/0002-opencascade-binding-und-build.md)). Seit M1 gehören außerdem der Application Orchestrator ([`crates/application-orchestrator`](../../crates/application-orchestrator/)), die Git Integration ([`crates/version-control`](../../crates/version-control/), [`crates/version-control-git`](../../crates/version-control-git/)) und die Desktop-App ([`app/src-tauri`](../../app/README.md)) dazu. Der Kernel hängt von keinem dieser Crates ab; sie nutzen ihn.

## Überblick: Wer ruft was auf

```mermaid
flowchart TD
    subgraph cli["CLI – cad-agent-kernel/src/main.rs"]
        cmdV["Befehl: validate PROJEKTORDNER"]
        cmdS["Befehl: summarize VORHER NACHHER"]
    end

    subgraph orch["Application Orchestrator – application-orchestrator/src"]
        opNew["Projekt anlegen"]
        opOpen["Projekt öffnen"]
        opWall["Wand anlegen"]
        opCommit["Model Commit"]
    end

    subgraph lib["Bibliothek – project-kernel/src"]
        create["create_project<br/>creation.rs"]
        apply["apply_change<br/>change_application.rs"]
        load["load_project<br/>representation.rs"]
        snap[("ProjectSnapshot<br/>alle Dateien + ProjectIndex")]
        val["validate_project<br/>validation.rs"]
        sum["summarize_project_change<br/>change_summary.rs"]
        der["derive_project_outputs<br/>derivation.rs"]
        wall["derive_wall_parameters<br/>derivation.rs"]
    end

    report["ValidationReport<br/>Fehler + Warnungen"]
    changes["ChangeSummary<br/>Liste der Change Entries"]
    outs["DerivedProjectOutputs<br/>Hüllquader, Mengen, View-Infos"]
    walls["WallParameters<br/>je Wand, mit Cache-Key"]
    outV["Konsole: Validation succeeded / failed<br/>Exit-Code 0 = ok, 1 = ungültig, 2 = Fehler"]
    outS["Konsole: Change Summary"]

    cmdV --> load
    cmdS -->|"zweimal: vorher + nachher"| load
    opNew --> create
    create -->|"schreibt project.json, storeys.json"| load
    opOpen --> load
    opWall --> apply
    apply -->|"prüft den neuen Stand,<br/>schreibt nur ohne Fehler"| val
    opWall -->|"lädt einmal vor der Änderung"| load
    apply -->|"Stand danach, schon geprüft"| snap
    opCommit -->|"vergleicht den Ordner,<br/>lädt nur nach Handänderung"| load
    load --> snap
    snap --> val
    val --> report
    report --> outV
    snap --> sum
    sum -->|"prüft beide Stände"| val
    sum --> changes
    changes --> outS
    snap -.->|"nur von Tests genutzt"| der
    der --> outs
    snap --> wall
    wall -->|"für die Szene je Storey"| walls
```

*Als Datei: [SVG](diagramme/svg/project-kernel-uebersicht.svg) · [PNG](diagramme/png/project-kernel-uebersicht.png)*

## Innenleben: Laden und Prüfen

```mermaid
flowchart LR
    subgraph L["load_project – Laden"]
        direction TB
        l1["Ist es ein Ordner?"] --> l2["alle Dateien einsammeln,<br/>ohne .cache/ und .git/,<br/>und nach Pfad sortieren"]
        l2 --> l3["nach Art einlesen:<br/>project, storeys, assets, objects,<br/>views, annotations, overrides, provenance"]
        l3 --> l4["ProjectIndex bauen:<br/>IDs, Pfade, Verweise,<br/>Hosting, Geschosse, View-Bezüge"]
    end

    subgraph V["validate_project – Prüfen"]
        direction TB
        v1["Pflichtdateien da?<br/>project.json, storeys.json"] --> v2["JSON lesbar?<br/>Schema-Version gültig?"]
        v2 --> v3["Projekt (Typ formwerkProject);<br/>Geschosse: mindestens eins, mit Name<br/>und Höhenlage, streng steigend;<br/>Geschosshöhe = Abstand zum nächsten;<br/>Assets"]
        v3 --> v4["Bauteile: Typ, Rolle, Geschossbezug,<br/>Host, Öffnung passt in Wand,<br/>Dicke ODER Aufbau"]
        v4 --> vw["Wände: Achse aus zwei Punkten,<br/>mit Länge im Grundriss, waagerecht;<br/>Höhe größer null; Bezugsseite<br/>left, right, center oder keine"]
        vw --> v5["Views, Annotationen, Overrides"]
        v5 --> v6["Warnungen: veraltete<br/>oder verwaiste Doku"]
        v6 --> v7["doppelte IDs?"]
    end

    subgraph W["derive_wall_parameters – typisierte Wandparameter"]
        direction TB
        w1["jede Wand mit lesbaren Werten,<br/>auch mit Validation Error"] --> w2["ID, Base Storey, Achse, Höhe,<br/>Schichten und Gesamtdicke<br/>(Aufbau oder direkte Dicke),<br/>Bezugsseite (ohne: center)"]
        w2 --> w3["Cache-Key: ID + Hash des Project Record<br/>und der Einträge von Aufbau,<br/>Baustoffen, Oberflächen,<br/>auch der verknüpften Wände"]
    end

    l4 --> snap[("ProjectSnapshot")]
    snap --> v1
    snap --> w1
```

*Als Datei: [SVG](diagramme/svg/project-kernel-laden-pruefen.svg) · [PNG](diagramme/png/project-kernel-laden-pruefen.png)*

## Der Stand nach einer Änderung

Vor jeder Änderung wird der Projektordner einmal geladen, so kommen auch Änderungen von Hand in den Zustand. `apply_change_to` prüft die Änderung auf diesem Stand, schreibt sie und gibt mit `ChangeCheck::into_parts()` das Ergebnis und den Snapshot danach zurück, im Speicher gebaut wie frisch geladen. Der Application Orchestrator übernimmt ihn samt `ValidationReport` als offenes Projekt, ohne den Ordner noch einmal zu lesen oder zu prüfen ([#499](https://github.com/ghostcrawler24/Formwerk/issues/499), [Performance 3.5](performance.md#35-doppeltes-laden-und-validieren-streichen)). Neu geladen wird nur nach einem Schreibfehler und dort, wo nicht der Kernel geschrieben hat (Branch-Wechsel, Merge, Pull, Migration der IDs, Kürzel eines Branches). Ob der Ordner noch die Records dieses Stands enthält oder jemand von Hand etwas geändert hat, sagt `RecordFiles::hold(&snapshot)` ohne Laden; darauf stützen sich die Working Changes und der Model Commit ([#500](https://github.com/ghostcrawler24/Formwerk/issues/500)). `write_ai_provenance_to` hält es mit dem Provenance Log der KI ebenso.

## Die Dateien

| Datei | Zeilen | Aufgabe |
| --- | --- | --- |
| [`lib.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/lib.rs) | 45 | Öffentliche Schnittstelle: legt fest, was von außen nutzbar ist |
| [`representation.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/representation.rs) | 1.162 | Projektordner laden → `ProjectSnapshot` + `ProjectIndex` |
| [`validation.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/validation.rs) | 1.060 | Alle Prüfregeln → `ValidationReport` mit Fehlern und Warnungen |
| [`derivation.rs`](../../crates/project-kernel/src/derivation.rs) | 913 | Hüllquader, Mengen, View-Infos, typisierte Wandparameter (samt Verknüpfungen), Cache-Schlüssel; `ReferenceSide` (auch `Layer` und `Free`) mit `key` und der Lage der Bezugslinie ab der linken Fläche (`offset_from_left_face`, `reference_offset`) |
| [`derived_model.rs`](../../crates/project-kernel/src/derived_model.rs) | 128 | `DerivedModel` ([#496](https://github.com/ghostcrawler24/Formwerk/issues/496)): typisierte Parameter aller Wände, Decken und Öffnungen eines Stands, einmal abgeleitet und von den Quellen der Szene, `geometry` und der Bauteil-Liste geteilt; `wall(id)`, `slab(id)` und `opening(id)` finden ein Bauteil über eine Map, `join_bodies()` nennt je Bauteil seine Verschneidungspartner ([#497](https://github.com/ghostcrawler24/Formwerk/issues/497)) |
| [`change_summary.rs`](../../crates/project-kernel/src/change_summary.rs) | 475 | Zwei Stände vergleichen → Change Entries pro Bauteil mit ihren Parameteränderungen, Host und (in `summarize_project_change`) den mitgelöschten Subblöcken eines gelöschten Host in einem Entry ([#357](https://github.com/ghostcrawler24/Formwerk/issues/357)); `summarize_checked_change` nimmt schon vorhandene Prüfungen beider Stände ([#500](https://github.com/ghostcrawler24/Formwerk/issues/500)); Grundlage der Working Changes |
| [`record_diff.rs`](../../crates/project-kernel/src/record_diff.rs) | 109 | Zwei Records nach Bedeutung vergleichen ([#357](https://github.com/ghostcrawler24/Formwerk/issues/357)): `ParameterChange` (Pfad unter dem Record, vorher, nachher) mit `ParameterState` (`Missing` ≠ `Set(null)`, ADR 0015); Objekte pro Schlüssel, Zahlen, Texte und Listen als ein Wert, Zahlen über ihren Wert; für Change Summary und später den Merge |
| [`numerical_interpretation.rs`](../../crates/project-kernel/src/numerical_interpretation.rs) | 67 | Gemeinsame Zahlenauswertung; Koordinaten, die der Kernel selbst ausrechnet, auf 1e-9 m runden; Zahl als JSON (`json_number`, nicht endlich: `null`) |
| [`creation.rs`](../../crates/project-kernel/src/creation.rs) | 133 | Neues Projekt in einem leeren Ordner anlegen |
| [`writing.rs`](../../crates/project-kernel/src/writing.rs) | 177 | Format geschriebener Project Records, neue Datei schreiben, Dateien einer Änderung ganz oder gar nicht schreiben |
| [`change_application.rs`](../../crates/project-kernel/src/change_application.rs) | 357 | Änderung anwenden: neuen Stand im Speicher prüfen, nur ohne Fehler schreiben, geänderte Dateien mit Inhalt vorher und nachher melden, Rückgängig und Wiederholen mitliefern |
| [`change_description.rs`](../../crates/project-kernel/src/change_description.rs) | 330 | Befehls-Beschreibung ([#264](https://github.com/ghostcrawler24/Formwerk/issues/264), [ADR 0011](../../docs/adr/0011-befehls-beschreibung-im-kernel.md)): je Änderung Titel, Fehlertext, Prüfung, Blockier-Regel und Ausnahme von den Sperren; ein Arm je Variante von `ProjectChange` |
| [`restoration.rs`](../../crates/project-kernel/src/restoration.rs) | 95 | Wiederherstellen: Einträge prüfen, mit der Platte vergleichen, Rückgängig und Wiederholen aus den geänderten Dateien bilden |
| [`id_counters.rs`](../../crates/project-kernel/src/id_counters.rs) | 164 | IDs ohne Wiederverwendung vergeben, Zähler gelöschter IDs nachziehen, `id-counters.json` anlegen oder umschreiben |
| [`moving.rs`](../../crates/project-kernel/src/moving.rs) | 80 | Verschieben: Eingabe prüfen, die Achse der Wände um den Versatz verschieben, Subblocks mitwandern lassen, Verknüpfungen zu nicht mitverschobenen Wänden lösen |
| [`corner_move.rs`](../../crates/project-kernel/src/corner_move.rs) | 176 | Ecke verschieben: Eingabe prüfen, einen Achspunkt einer Wand und die mit ihm verknüpften Wandenden auf den Zielpunkt setzen (außer denen der liegenbleibenden Wände, deren Verknüpfung zum T wird oder sich löst), dort mit den angegebenen Wandenden verknüpfen |
| [`wall_split.rs`](../../crates/project-kernel/src/wall_split.rs) | 209 | Wand teilen: Eingabe prüfen (Teilungspunkt zwischen den Enden, Ziel neben der Geraden der Achse), neue Wand als Kopie mit neuer ID, beide am Ziel verknüpfen, Verknüpfungen des alten Endes übergeben, Öffnungen hinter dem Teilungspunkt mit allem, was in ihnen sitzt, in die neue Wand umziehen |
| [`deletion.rs`](../../crates/project-kernel/src/deletion.rs) | 75 | Löschen: Eingabe prüfen, alles mitlöschen, was über `hostRef` darin sitzt, Verknüpfungen beim Partner entfernen |
| [`connection.rs`](../../crates/project-kernel/src/connection.rs) | 395 | Verknüpfung von Wänden: Typen `WallEnd`, `WallEndRef`, `WallConnections`, `references.connections` lesen und schreiben; `RecordEdits` sammelt die Records einer Änderung, liest und setzt Achspunkte im Grundriss (`plan_axis`, `set_plan_point`) und verknüpft oder löst Wandenden in beiden Wänden (`connect`, `disconnect`, `dissolve_connections` nach einer Regel, `remove_connections_to` beim Löschen, `transfer_connections` beim Teilen) |
| [`corner_join.rs`](../../crates/project-kernel/src/corner_join.rs) | 98 | Schnittpunkt (bis M3.3 „Ecken zusammenfügen“, Änderung `JoinCorners`): Eingabe prüfen, Schnittpunkt der Achsen, je das nähere Ende dorthin setzen, Verknüpfungen weggezogener Enden lösen und beide Wände verknüpfen |
| [`component_list.rs`](../../crates/project-kernel/src/component_list.rs) | 46 | Die Bauteile einer Änderung mit einer Liste von 3D Objects (Verschieben, Transformieren, Auf Geschoss): jede ID einmal, mit EINER Subblock-Regel (ein 3D Object mit Host, `references.hostRef`, fällt mit seinem Host heraus, ohne ihn ist die Änderung ungültig) |
| [`component_copies.rs`](../../crates/project-kernel/src/component_copies.rs) | 126 | Kopien mit neuen IDs für Transformieren und Auf Geschoss kopieren: jede Kopie samt ihren Subblocks, Verknüpfungen auf die Kopien derselben Runde umgeschrieben |
| [`transform.rs`](../../crates/project-kernel/src/transform.rs) | 428 | Transformieren (`TransformObjects`, [#144](https://github.com/ghostcrawler24/Formwerk/issues/144)–[#148](https://github.com/ghostcrawler24/Formwerk/issues/148)): Verschieben, Drehen, Spiegeln, Erhöhen der Achsen, mit `copies` Kopien (Kopieren, Multiplizieren) |
| [`wall_offset.rs`](../../crates/project-kernel/src/wall_offset.rs) | 165 | Versetzen (`OffsetWall`, [#149](https://github.com/ghostcrawler24/Formwerk/issues/149)): die Wand quer zu ihrer Achse, gerade parallel, gebogen konzentrisch, gerade Nachbarn an den Ecken nachgeführt |
| [`wall_curve.rs`](../../crates/project-kernel/src/wall_curve.rs) | 95 | Kante krümmen (`CurveWall`, [#150](https://github.com/ghostcrawler24/Formwerk/issues/150)): Bogenwinkel aus Anfang, Punkt und Ende, abgelöste T-Anschlüsse lösen |
| [`wall_adjust.rs`](../../crates/project-kernel/src/wall_adjust.rs) | 124 | Anpassen (`AdjustWalls`, [#152](https://github.com/ghostcrawler24/Formwerk/issues/152)): gerade Wände bis an die Gerade einer Ziel-Wand verlängern oder kürzen, dort als T oder Ecke verknüpfen |
| [`wall_trim.rs`](../../crates/project-kernel/src/wall_trim.rs) | 310 | Stutzen (`TrimWall`, [#153](https://github.com/ghostcrawler24/Formwerk/issues/153)): Überstand oder Mittelstück einer geraden Wand bis zu den nächsten kreuzenden Bezugslinien abschneiden |
| [`split_objects.rs`](../../crates/project-kernel/src/split_objects.rs) | 299 | Teilen (`SplitObjects`, [#154](https://github.com/ghostcrawler24/Formwerk/issues/154)): jede genannte Wand an jedem Schnitt mit einer Geraden, gebogene mit ihrem Anteil am Bogenwinkel |
| [`storey_move.rs`](../../crates/project-kernel/src/storey_move.rs) | 296 | Auf Geschoss verschieben und kopieren (`MoveToStoreys`, [#140](https://github.com/ghostcrawler24/Formwerk/issues/140)): Base Storey und Top Storey, z der Achse folgt der Höhenlage |
| [`clipboard.rs`](../../crates/project-kernel/src/clipboard.rs) | 94 | Kopieren und Einfügen (`Clipboard`, `Paste`, [#325](https://github.com/ghostcrawler24/Formwerk/issues/325)): die Zwischenablage hält die Records der kopierten Bauteile samt Subblocks als eigenen Projektzustand; Einfügen legt Kopien wie *Auf Geschoss kopieren* auf ein Geschoss, auch auf das eigene (deckungsgleich) |
| [`record_files.rs`](../../crates/project-kernel/src/record_files.rs) | 126 | `RecordFiles` ([#500](https://github.com/ghostcrawler24/Formwerk/issues/500)): ob der Projektordner noch genau die Project Records eines Stands im Speicher enthält, ohne ihn zu laden; merkt sich je gelesener Datei Größe, Änderungszeit und Hash und liest nur neue oder gerade erst geänderte. Den Stand eines Commits ohne Ordner baut `ProjectSnapshot::as_loaded_from` in `representation.rs` aus einem Stand im Speicher und den Texten, die anders sind; `is_project_record` sagt am Pfad, was `load_project` lesen würde ([Performance 3.5](performance.md#35-doppeltes-laden-und-validieren-streichen)) |
| [`record_folder.rs`](../../crates/project-kernel/src/record_folder.rs) | 114 | Project Records ohne Host ([#383](https://github.com/ghostcrawler24/Formwerk/issues/383)): eine Art je `RecordFolder` (Ordner, `type`, ID-Präfix und Zähler, Bezeichnung), Pfad `<ordner>/<id>.json`, gemeinsame Prüfung (Schema-Version, `type`, `id` mit Präfix gleich Dateiname); die Comment Threads (`COMMENT_THREADS`) und die Notizen (`NOTES`) |
| [`comment_thread.rs`](../../crates/project-kernel/src/comment_thread.rs) | 270 | Comment Threads (`comments/comment-001.json`, [#383](https://github.com/ghostcrawler24/Formwerk/issues/383)): Projektion `CommentThread` mit `CommentEntry` nach Zeit, eigene Prüfung (`objectRefs`, `resolved`, `entries`), *Kommentar anlegen* (`CreateComment` mit `NewComment`/`NewCommentEntry`, Schlüssel Zeit plus Kurz-ID), *Antworten* (`ReplyToComment` mit `CommentReply`, [#387](https://github.com/ghostcrawler24/Formwerk/issues/387)) und *Erledigt*/*Wieder öffnen* (`ResolveComment` mit `CommentResolution`); Index-Art `EntityKind::CommentThread` |
| [`note.rs`](../../crates/project-kernel/src/note.rs) | 206 | Notizen (`notes/note-001.json`, [#384](https://github.com/ghostcrawler24/Formwerk/issues/384)): Projektion `Note`, eigene Prüfung (`title`, `text`, `author`, `created`), *Notiz anlegen*, *Notiz ändern* und *Notiz löschen* (`CreateNote` mit `NewNote`, `ChangeNote` mit `NoteEdit`, `DeleteNote`); Index-Art `EntityKind::Note`, Ordner `NOTES` in `record_folder.rs` |
| [`wall_creation.rs`](../../crates/project-kernel/src/wall_creation.rs) | 163 | Wände anlegen (`CreateWalls`, [#141](https://github.com/ghostcrawler24/Formwerk/issues/141)): mehrere Wände in einer Änderung, offen, geschlossen oder einzeln verknüpft |
| [`criteria.rs`](../../crates/project-kernel/src/criteria.rs) | 366 | Nach Kriterien auswählen ([#142](https://github.com/ghostcrawler24/Formwerk/issues/142)): Kriterien im Format von `cad/criteria.json` prüfen und auswerten, ohne Änderung; Prüfung der Kriterien-Sets ([#161](https://github.com/ghostcrawler24/Formwerk/issues/161)) |
| [`reference_side_switch.rs`](../../crates/project-kernel/src/reference_side_switch.rs) | 129 | Bezugsseite umschalten: Eingabe prüfen, nächste Bezugsseite schreiben, Achse quer auf die neue Bezugslinie setzen (Körper bleibt), verknüpfte Enden entlang ihrer Achsen auf den neuen Schnittpunkt der Bezugslinien nachführen, sonst Verknüpfungen lösen, deren Enden nicht mehr zusammenfallen |
| [`storey_change.rs`](../../crates/project-kernel/src/storey_change.rs) | 159 | Geschosse ändern: neue Liste der Storeys mit Geschosshöhen, neue IDs, `storeys.json` nach Höhenlage sortiert, z der Bauteile folgt dem Storey |
| [`object_parameters.rs`](../../crates/project-kernel/src/object_parameters.rs) | 491 | Parameterliste des Haupt-Nodes (Wand), Werte eines Bauteils lesen, Einstellungen ändern: Eingabe gegen die Liste prüfen, nur die genannten Parameter umschreiben |
| [`component/`](../../crates/project-kernel/src/component/mod.rs) | – | Modul pro Bauteilart ([ADR 0010](../../docs/adr/0010-modul-pro-bauteilart.md)): Schnittstelle `ComponentModule` (Parameterliste, Werte lesen und schreiben, Prüfung, Hüllquader, Mengen) und Registry `component_module`; Wand in `wall/` (Felder als Tabelle in `fields.rs`, #263), Fenster und Tür über `opening.rs` („Öffnung passt in die Wand“), Decke, Stütze, Unterzug, Freeform je eine Datei |
| [`main.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/cad-agent-kernel/src/main.rs) | 183 | CLI: Argumente lesen, Kernel aufrufen, Ergebnis ausgeben |
| [`tests/support/project_fixture.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/tests/support/project_fixture.rs) | 66 | Test-Hilfe: baut temporäre Projektordner |

## Was der Code noch nicht kann

- **Ändern nur durch neue Wände, Verschieben, Ecke verschieben, Wand teilen, Einstellungen ändern, Projekt-Einstellungen ändern, Attribute ändern, CAD-Attribute ergänzen, Löschen, Schnittpunkt, Geschosse ändern, Bezugsseite umschalten, den Befehlen von M3.3 und Wiederherstellen:** Ein vorhandenes Projekt ändert der Kernel nur über „Änderung anwenden“ (`apply_change`), und die Änderungsarten sind „Wand anlegen“ (siehe [Neue Wand](../zeichenwerkzeuge/wand.md#neue-wand)), „Verschieben“ (`MoveObjects`, siehe [Wand verschieben](../zeichenwerkzeuge/wand.md#wand-verschieben)), „Ecke verschieben“ (`MoveCorner`, siehe [Ecke verschieben](../zeichenwerkzeuge/wand.md#ecke-verschieben)), „Wand teilen“ (`SplitWall`, siehe [Wand teilen](../zeichenwerkzeuge/wand.md#wand-teilen), [#59](https://github.com/ghostcrawler24/Formwerk/issues/59)), „Einstellungen ändern“ (`ChangeObjectParameters`, setzt nur die genannten Parameter nach der Parameterliste des Haupt-Nodes, siehe [Einstellungen ändern](../zeichenwerkzeuge/wand.md#einstellungen-ändern), [#65](https://github.com/ghostcrawler24/Formwerk/issues/65); „Dicke ändern“ geht darin auf), „Projekt-Einstellungen ändern“ (`ChangeProjectSettings`, schreibt nur `settings` und den Namen in `project.json`, keine Bauteil-Datei, siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)), „Attribute ändern“ (`ChangeCadAttributes`, Anlegen, Ändern und Löschen von Einträgen über mehrere Dateien unter `cad/` in einer Änderung, vergibt die IDs, siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)), „CAD-Attribute ergänzen“ (`CompleteCadAttributes`, für Projekte aus M1 und M2; blockiert nur, wenn es einen neuen Validation Error hinzufügen würde, nicht wegen Fehlern, die das Projekt schon hat; beim Öffnen über `complete_loaded_project` auf dem geladenen Stand, das nur prüft und schreibt, wenn etwas fehlt, [#498](https://github.com/ghostcrawler24/Formwerk/issues/498)), „Löschen“ (`DeleteObjects`, siehe [Wand löschen](../zeichenwerkzeuge/wand.md#wand-löschen)), „Schnittpunkt“ (`JoinCorners`, bis M3.3 „Ecken zusammenfügen“, zwei Wand-IDs, siehe [Wand](../zeichenwerkzeuge/wand.md), *Ecken und Anschlüsse*, [#55](https://github.com/ghostcrawler24/Formwerk/issues/55), [#151](https://github.com/ghostcrawler24/Formwerk/issues/151)), „Geschosse ändern“ (`ChangeStoreys`, siehe [Geschosse ändern](../text-basiertes-speichern/ordnerstruktur.md#geschosse-ändern)), „Bezugsseite umschalten“ (`SwitchReferenceSides`, Wand-IDs, siehe [Wand](../zeichenwerkzeuge/wand.md), *Bezugsseite umschalten*; [#56](https://github.com/ghostcrawler24/Formwerk/issues/56)), seit M3.3 ([#136](https://github.com/ghostcrawler24/Formwerk/issues/136)) „Wände anlegen“ (`CreateWalls`), „Transformieren“ (`TransformObjects`: Verschieben, Drehen, Spiegeln, Erhöhen, mit Kopien auch Kopieren und Multiplizieren), „Versetzen“ (`OffsetWall`), „Kante krümmen“ (`CurveWall`), „Stutzen“ (`TrimWall`), „Anpassen“ (`AdjustWalls`), „Teilen“ (`SplitObjects`) und „Auf Geschoss“ (`MoveToStoreys`), siehe [Wand](../zeichenwerkzeuge/wand.md), und „Wiederherstellen“ (`RestoreRecords`) für Rückgängig und Wiederholen ([ADR 0005](../../docs/adr/0005-rueckgaengig-stellt-project-records-wieder-her.md)). Ohne Änderung wertet „nach Kriterien auswählen“ (`select_by_criteria`, [#142](https://github.com/ghostcrawler24/Formwerk/issues/142)) Kriterien im Format von `cad/criteria.json` aus; ungültige sind der Fehler `InvalidCriteria` mit dem Grund. Jede angenommene Änderung meldet ihre Change Entries je Bauteil (`ChangeOutcome::entries`, [#137](https://github.com/ghostcrawler24/Formwerk/issues/137)). „Prüfen ohne Anwenden“ (`check_change`, [#221](https://github.com/ghostcrawler24/Formwerk/issues/221)) prüft eine Änderung auf einem Stand im Speicher (`ProjectSnapshot`) genau wie „Änderung anwenden“ und liefert dasselbe `ChangeOutcome` samt dem neuen Stand im Speicher (`ChangeCheck::after`, bei einer blockierten Änderung keiner), ohne zu schreiben; die nächste Änderung lässt sich auf diesem Stand weiter prüfen. „Änderung anwenden“ ist seitdem Prüfen und danach Schreiben. Beide nehmen eine Herkunft der Änderung (`ChangeSource`): `User` oder `Ai { allowed_once }` mit den einmalig erlaubten Bauteilen; `apply_change` ist die Herkunft Nutzer, `apply_change_from` nimmt sie ausdrücklich. Die Herkunft wirkt noch nicht (AI Access kommt mit [#225](https://github.com/ghostcrawler24/Formwerk/issues/225)). Er baut den neuen Stand im Speicher, prüft ihn und schreibt nur, wenn er keinen Validation Error hat; sonst ist die Änderung blockiert, und keine Datei ändert sich. Seit M2 schreibt „Wand anlegen“ die Wand und `id-counters.json` ([Wie IDs vergeben werden](../text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden)), dazu die Wände, mit denen die neue verknüpft wird ([#51](https://github.com/ghostcrawler24/Formwerk/issues/51)), ebenso „Wand teilen“ für die neue zweite Wand; die Öffnungen, die dabei in die neue Wand kommen, ziehen in ihren Ordner um (neue Datei dort, die alte gelöscht), und das Ergebnis (`ChangeOutcome`) nennt jede geänderte Datei mit Pfad, Inhalt vorher und Inhalt nachher (bei einer neuen Datei fehlt „vorher“). Die Dateien einer Änderung kommen ganz oder gar nicht an: Der Kernel schreibt jeden neuen Inhalt zuerst in eine temporäre Datei `<Dateiname>.tmp` neben dem Ziel, die das Laden nicht als Record liest, und benennt sie dann um; gelöscht wird zuletzt, samt einem danach leeren Ordner `objects/<id>/`. Scheitert ein Schritt, stellt er die schon geänderten Dateien wieder her und meldet den Fehler mit dem Pfad. Einen vorhandenen Record schreibt er um, indem er nur die betroffenen Werte ändert; Felder, die er nicht kennt, und ihre Reihenfolge bleiben (`serde_json` mit `preserve_order`, das über den Workspace für jede `serde_json::Value`-Map gilt). Koordinaten, die er selbst ausrechnet oder übernimmt, beim Verschieben, beim Ziel von Ecke verschieben und Wand teilen (dort auch den neuen Abstand einer Öffnung), beim Umschalten der Bezugsseite und beim Nachführen der Höhenlage, rundet er auf 1e-9 m, damit Reste der Fließkommarechnung wie `0.30000000000000004` nicht in die Datei kommen. Zu jeder angenommenen Änderung liefert das `ChangeOutcome` Rückgängig und Wiederholen als fertige `RestoreRecords` mit, über alle geänderten Dateien außer `id-counters.json`, sodass ein Zähler nie sinkt. Vor dem Wiederherstellen vergleicht der Kernel jeden erwarteten Inhalt byte-genau mit der Datei; weicht einer ab, ist das der Fehler `RestoreConflict` mit dem Pfad, und nichts wird geschrieben. Ein Eintrag für `id-counters.json` oder für einen Pfad außerhalb des Projektordners ist eine ungültige Änderung (`InvalidChange`, mit dem Grund im Text), ebenfalls ohne zu schreiben; dieselbe Fehlerart bekommen die weiteren Änderungsarten für eine unbekannte ID, Verschieben auch für eine leere Liste, einen Subblock ohne seinen Host und ein Bauteil ohne Achse, Ecke verschieben für ein Bauteil, das keine Wand ist, Einstellungen ändern für ein Bauteil ohne Parameterliste, einen unbekannten Schlüssel, einen Wert der falschen Art und ein Feld, dessen Bedingung nicht gilt, Löschen für eine leere Liste und eine ID, die kein 3D Object ist, Schnittpunkt für mehr oder weniger als zwei Wände, eine ID, die keine Wand ist, und parallele Achsen, Wand teilen für eine ID, die keine Wand ist, einen Teilungspunkt, der nicht zwischen den Enden liegt, und ein Ziel auf der Geraden der Achse (keine neue Ecke), Bezugsseite umschalten für eine leere Liste, eine ID, die keine Wand ist, eine Wand ohne lesbare Parameter und eine Achse der Länge null. „Löschen“ ([#41](https://github.com/ghostcrawler24/Formwerk/issues/41)) löscht die Records der genannten 3D Objects und von allem, was über `hostRef` darin sitzt, über alle Ebenen; liegt ein Zähler in `id-counters.json` unter der Nummer einer gelöschten ID, hebt es ihn darauf, ebenso „Geschosse ändern“ für einen gelöschten Storey. **Verknüpfungen** von Wänden (`references.connections`, siehe [Wand](../zeichenwerkzeuge/wand.md), *Ecken und Anschlüsse*) stehen immer in beiden Wänden: „Wand anlegen“ schreibt sie in beide, „Verschieben“ löst sie zu jeder Wand, die nicht mitverschoben wird, „Ecke verschieben“ lässt die verknüpften Enden mitwandern, sodass sie bleiben, und verknüpft am Ziel die angegebenen Wandenden, „Löschen“ entfernt sie beim Partner, „Schnittpunkt“ verknüpft die beiden Wände im Schnittpunkt ihrer Achsen und löst die Verknüpfungen der Enden, die es dorthin zieht, „Bezugsseite umschalten“ und „Einstellungen ändern“ mit neuer Bezugsseite lassen L-Ecken und T-Anschlüsse bestehen und führen die verknüpften Enden entlang ihrer Achsen auf den neuen Schnittpunkt der Bezugslinien nach (nur bei Wänden in einer Flucht und bei Bogenwänden lösen sie Verknüpfungen, deren Enden nicht mehr zusammenfallen), „Wand teilen“ verknüpft beide Hälften am neuen Punkt und gibt die Verknüpfungen des alten Endes an die neue Wand weiter, auch beim Partner, jeweils in derselben Änderung; die Prüfung meldet einen Verweis auf eine fehlende Wand, eine einseitige Verknüpfung und Enden, die im Grundriss nicht zusammenfallen (1e-9 m). Eine neue Änderungsart, die Wandenden verknüpft oder löst, nimmt dafür `RecordEdits` aus `connection.rs`, eine ungültige Eingabe meldet sie mit `ProjectKernelError::invalid_change`. **Bezugsseite an mehreren Stellen:** Was `parameters.referenceSide` bedeutet, steht einmal im Kernel (`ReferenceSide` in `derivation.rs`: Werte lesen und schreiben, Lage der Längsseiten zur Achse); Hüllquader, „Bezugsseite umschalten“ und „Wand anlegen“ nehmen es von dort. Eigene Typen dafür haben, nach [ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md) und [ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md) gewollt, `geometry::ReferenceSide` (ohne Typen des Kernels; `WallBody::faces_across_axis` rechnet über den Kernel), `ReferenceSide` der Szene im Application Orchestrator (`scene.rs`, für die UI über tauri-specta) und in der UI `ReferenceSide` mit `facesAcrossAxis` in `app/src/plan/WallPlan.ts`, das Viewport, Vorschauen und Mock nutzen. Eine neue Bezugsseite (Schicht und frei in M3) ändert alle vier Stellen. Sonst schreibt der Kernel nur beim Anlegen eines neuen Projekts in einem leeren Ordner (`create_project`, siehe [Neues Projekt](../text-basiertes-speichern/ordnerstruktur.md#neues-projekt)).
- **Keine echte Geometrie im Kernel:** nur Hüllquader, keine Körper und keine Planlinien. Den Volumenkörper der geraden Wand rechnet seit P1 OpenCascade, seit M1 im Crate `geometry-occt`.
- **Nicht ausgewertet** werden CAD-Attribute (`cad/`), Workflows und der Inhalt des Provenance Log.

## Ausführen

Rust muss installiert sein. `cargo test --workspace` baut auch `geometry-occt` und braucht dafür CMake und Ninja im PATH; der erste Build kompiliert OpenCascade und dauert rund 45 Minuten ([Vor dem Start](../../docs/plan.md#vor-dem-start)). Zum Workspace gehört auch die Desktop-App, die das gebaute Frontend einbettet: Vorher einmal in `app/` `npm ci` und `npm run build` ausführen ([Frontend und Desktop-App](../../app/README.md)). Nur den Kernel testet `cargo test -p project-kernel -p cad-agent-kernel`; mit `-p geometry` kommt die Schnittstelle der Geometrie dazu, weiter ohne OpenCascade.

```sh
cargo test --workspace
cargo run -p cad-agent-kernel -- validate fixtures/minimal-valid-project
cargo run -p cad-agent-kernel -- summarize fixtures/minimal-valid-project fixtures/valid-wall-hosted-opening
```

Quellen: [`README.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/README.md) · [`project-kernel-prototype.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/project-kernel-prototype.md) · Schwächen: [`next-phase-repository-assessment.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/next-phase-repository-assessment.md) · Lernmaterial zum Kernel: [`docs/teaching/`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/docs/teaching/)
