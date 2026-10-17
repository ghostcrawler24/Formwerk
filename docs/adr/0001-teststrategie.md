# Teststrategie: Project Kernel als oberste Seam

Fachlogik wird **über den Project Kernel mit Fixture-Projekten** getestet (Projekt laden, Änderung anwenden, `ValidationReport` und geschriebene Dateien prüfen), weil der Kernel die einzige Stelle ist, die festlegt, was gültig ist; die UI wird gegen einen **gemockten `BackendClient`** getestet, und End-to-End-Tests der laufenden Tauri-App gibt es nur für die „Fertig, wenn“-Demos der Meilensteine in `docs/plan.md`. Jedes Issue bringt mindestens einen eigenen kleinen Test an einer dieser Seams mit (siehe `docs/agents/workflow.md`); ein Issue, das nur die CI oder nur die Dokumentation ändert, belegt sich stattdessen durch den grünen CI-Lauf auf dem PR bzw. durch das Dokument selbst.

## Consequences

Tests hängen am Dateiformat und an `BackendClient`, nicht an internen Modulen; ein Umbau innerhalb eines Crates bricht keine Tests, solange Format und Schnittstelle gleich bleiben.
