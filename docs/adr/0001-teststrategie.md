# Teststrategie: Project Kernel als oberste Seam

Fachlogik wird **über den Project Kernel mit Fixture-Projekten** getestet (Seam A: Projekt laden, Änderung anwenden, `ValidationReport` und geschriebene Dateien prüfen), weil der Kernel die einzige Stelle ist, die festlegt, was gültig ist; die UI wird gegen einen **gemockten `BackendClient`** getestet (Seam C), und End-to-End-Tests der laufenden Tauri-App gibt es nur für die „Fertig, wenn“-Demos der Meilensteine in `docs/plan.md` (Seam D). Jedes Issue bringt mindestens einen eigenen kleinen Test an einer dieser Seams mit (siehe `docs/agents/workflow.md`); ein Issue, das nur die CI oder nur die Dokumentation ändert, belegt sich stattdessen durch den grünen CI-Lauf auf dem PR bzw. durch das Dokument selbst.

## Seam G: `geometry-occt`, nur für die Prüfungen vor OpenCascade

Unter dem Kernel gibt es eine Seam für die Geometrie, aber nur für das, was die Engine selbst entscheidet: die **Prüfungen vor OpenCascade** (Mindest- und Höchstmaße, waagerechte Achse), ohne die eine Ausnahme von OpenCascade den Prozess beendet ([ADR 0002](0002-opencascade-binding-und-build.md#triangulierung-und-ausnahmen)). Die Tests in `crates/geometry-occt/tests/` laden ein Fixture-Projekt über den Kernel, bauen die Wände mit `OpenCascadeEngine` und vergleichen sie mit dem, was der Kernel für dieselbe Wand ableitet; jede Prüfung vor OpenCascade hat einen Test mit ungültiger Eingabe. Was gültig ist, legt weiter der Kernel fest. Beschlossen am 17.10.2026 in der Spec von M1 ([#15](https://github.com/ghostcrawler24/Formwerk/issues/15)), mit der Aufteilung der Geometrie nach [ADR 0003](0003-trait-und-umsetzung-in-getrennten-crates.md).

Dazu kommen **Vertragstests** in `geometry` (`geometry::contract`), die jede Engine bestehen muss: Bauteil-ID am Mesh, Indizes im Bereich, Normalen mit Länge 1, Hüllquader und Volumen passend zur Wand. `geometry` führt sie mit einer Test-Engine ohne OpenCascade aus, `geometry-occt` mit `OpenCascadeEngine`, eine spätere Engine in ihrem eigenen Crate mit sich selbst.

## Consequences

Tests hängen am Dateiformat, an `BackendClient` und an der Schnittstelle von `geometry`, nicht an internen Modulen; ein Umbau innerhalb eines Crates bricht keine Tests, solange Format und Schnittstelle gleich bleiben. Eine neue Engine braucht keine neue Seam: Sie besteht die Vertragstests und belegt nur ihre eigenen Prüfungen vor einer nativen Bibliothek wie Seam G.
