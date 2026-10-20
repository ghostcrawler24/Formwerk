# Trait und Umsetzung in getrennten Crates

Braucht die Umsetzung eines Backend-Traits eine **native Bibliothek** oder ist sie an eine **Plattform gebunden**, liegen Trait und Umsetzung in **getrennten Crates**: Ein Crate enthält nur den Trait und seine neutralen Typen und hängt von keiner Umsetzung ab; jede Umsetzung ist ein eigenes Crate, das den Trait umsetzt. Der Application Orchestrator trägt nur die Trait-Crates ein. Welche Umsetzung läuft, entscheidet allein die App beim Start: Die Tauri-App trägt die Umsetzungen für den Desktop ein, erzeugt sie und übergibt sie dem Orchestrator. Gewählt, weil sonst jeder, der einen Trait nutzt, die Umsetzung samt ihrer nativen Bibliothek mitbaut und mitlinkt, eine Umsetzung für eine andere Plattform (Web, iPad) den Orchestrator nicht bauen könnte und dass der Orchestrator nur die Traits kennt ([Modularität](../../Documentation/software-architektur/software-architektur-README.md#modularität)), nur Konvention wäre. Mit getrennten Crates setzt Cargo es durch. Beschlossen am 17.10.2026 in der Spec von M1 ([#15](https://github.com/ghostcrawler24/Formwerk/issues/15)); in M1 gilt es für `GeometryEngine` und `VersionControl`.

## `GeometryEngine`: `geometry` und `geometry-occt`

Auslöser der Regel: In P1 liegen `trait GeometryEngine` und `OpenCascadeEngine` im selben Crate. Wer den Trait nutzt, baut OpenCascade mit (kalt rund 45 Minuten, statisch gelinkt), und OpenCascade lässt sich nicht ohne Weiteres für den Browser bauen. M1 verschiebt die Umsetzung in ein eigenes Crate.

| Crate | Inhalt | Trägt ein |
| --- | --- | --- |
| `geometry` | `trait GeometryEngine`, `StraightWall`, `DisplayMesh` mit Umwandlung in three.js-JSON, `GeometryError`, `WallDimension` (seit ADR 0006 `Solid` und `SolidDefect`); die Zuordnung der Wand des Project Kernel zu `StraightWall`; Vertragstests, die jede Engine bestehen muss | `project-kernel`, `serde_json`; **kein** OpenCascade |
| `geometry-occt` | `OpenCascadeEngine` mit der Prüfung jeder Eingabe vor OpenCascade, Grundriss, Extrusion, Triangulierung und Umwandlung in flache Listen; Zeitmessung und Messbefehl; Tests mit OpenCascade | `geometry`, `opencascade`, `glam`; zum Testen `project-kernel` |

Abhängigkeiten zeigen nur in eine Richtung: `geometry-occt` → `geometry` → `project-kernel`. `wall_record.rs` braucht kein OpenCascade und bleibt in `geometry`, bis es durch die typisierten Wandparameter des Kernels entfällt (#15). Was [ADR 0002](0002-opencascade-binding-und-build.md) über Binding, Build, Ausnahmen und LGPL festhält, gilt für `geometry-occt`.

## `VersionControl`: `version-control` und `version-control-git`

Die Git Integration entsteht in M1 neu, deshalb wird nichts verschoben. Auf dem Desktop läuft lokales Git über `git2` mit libgit2, einer C-Bibliothek. Im Web und auf dem iPad gibt es kein lokales Repository; Git läuft dort nur über einen Anbieter wie GitHub ([Plattformen](../../Documentation/software-architektur/plattformen.md)). Die zweite Umsetzung ist also schon geplant, und libgit2 lässt sich nicht für den Browser bauen.

| Crate | Inhalt | Trägt ein |
| --- | --- | --- |
| `version-control` | `trait VersionControl` mit den Operationen von M1 (Repository sicherstellen, gibt es Working Changes, Model Commit) und neutralen Typen für Ergebnisse und Fehler | nichts mit nativem Code |
| `version-control-git` | lokales Git über `git2`: Repository mit Standard-Branch `main` und `.gitignore` anlegen, Model Commit mit Autor aus der Git-Konfiguration; ab M9 auch Push und Pull | `version-control`, `git2` |

Später kommt z. B. `version-control-github` für Web und iPad dazu (GitHub-API, kein lokales Repository). Für die Build-Zeit spielt die Trennung hier kaum eine Rolle (libgit2 kompiliert in ein bis zwei Minuten); der Grund ist die Plattform.

## Später

Die Regel trifft voraussichtlich auch `AiProvider` (M10), `Exporter` (M15, z. B. DWG über eine native Bibliothek), `AccountService` (M17) und `ProjectStore`, sobald es eingeführt wird. Namen und Zuschnitt der Crates legt der Spec des jeweiligen Meilensteins fest.

## Considered Options

- **Trait und Umsetzung in einem Crate** (wie in P1): der einfachste Aufbau. Aber jedes Crate, das den Trait nutzt, baut die native Bibliothek mit, eine Umsetzung für eine andere Plattform erfordert erst einen Umbau, und die Trennung zwischen Orchestrator und Umsetzung hängt an Review.
- **Cargo-Feature im Trait-Crate** (z. B. `occt`, das `opencascade` zuschaltet): ein Crate weniger. Cargo vereinigt aber die Features eines Crates über alle Crates, die zusammen gebaut werden: Schaltet die Tauri-App das Feature ein, hat es bei `cargo test --workspace` auch der Orchestrator. Ob die native Bibliothek dabei ist, hinge an der Build-Konfiguration statt am Abhängigkeitsbaum, und der Orchestrator könnte das Feature selbst einschalten.
- **Traits im Orchestrator:** Die Umsetzungen hingen dann vom Orchestrator ab, und die neutralen Typen eines Bausteins lägen in dem Baustein, der nur koordiniert. Falsche Richtung.
- **Regel für jeden Trait, auch ohne native Bibliothek:** einheitlicher, aber für einen Trait mit nur einer reinen Rust-Umsetzung ein Crate ohne Nutzen. Die Bedingung „native Bibliothek oder Plattform“ trifft bei allen bekannten Traits ohnehin zu.

## Consequences

- **Umsetzung wechseln** heißt: ein neues Crate, das den Trait umsetzt, und eine Zeile in der App, die beim Start eine andere Umsetzung übergibt. Kernel, Orchestrator und UI bleiben unverändert. Mehrere Umsetzungen können nebeneinander bestehen, z. B. OpenCascade auf dem Desktop und eine leichtere Engine im Web. Projekte sind nicht betroffen, weil sie nur Parameter speichern; Meshes werden immer neu berechnet.
- **Ein Test pro Trait-Crate** stellt sicher, dass es keine Umsetzung im Abhängigkeitsbaum hat: `cargo tree -p geometry -e normal` ohne `opencascade`, `cargo tree -p version-control -e normal` ohne `git2`.
- **Vertragstests** in `geometry` prüfen jede Engine auf dieselben Eigenschaften (Bauteil-ID am Mesh, Indizes im Bereich, Normalen mit Länge 1, Hüllquader und Volumen passend zur Wand; seit [ADR 0006](0006-geometry-engine-mit-allgemeinen-operationen.md) passend zu jeder Operation). `geometry-occt` ruft sie mit `OpenCascadeEngine` auf, eine spätere Engine mit sich selbst.
- **Test-Seams:** Die Seam für die Prüfungen vor OpenCascade aus ADR 0002 liegt in `geometry-occt`. Tests des Orchestrators bekommen die echten Umsetzungen über Test-Abhängigkeiten (`geometry-occt`, `version-control-git`); Testprogramme mit Fake-Umsetzungen linken weder OpenCascade noch libgit2.
- **Build und CI:** OpenCascade wird beim Umzug nicht neu gebaut, weil `target/OCCT` an `opencascade-sys` hängt und nicht am Crate, das es nutzt. Weil sich `Cargo.lock` ändert, bekommt der Cache von OpenCascade in der CI einen neuen Schlüssel; der Fallback lädt den alten Stand, Ninja hat nichts zu kompilieren, und danach wird unter dem neuen Schlüssel gespeichert.
- **Wie viel eine neue Engine leisten muss** (entschieden in [ADR 0006](0006-geometry-engine-mit-allgemeinen-operationen.md): allgemeine Operationen). Das entscheidet der Aufbau des Traits, nicht die Aufteilung der Crates. Heute hat `GeometryEngine` eine Methode pro Bauteil (`wall_mesh`); jede Engine müsste jedes Bauteil nachbauen, auch wie aus Achse und Dicke ein Grundriss wird. Die Alternative sind allgemeine Operationen (Extrusion, Boolean, Triangulierung …) mit der Bauteil-Logik in neutralem Code davor; dann muss eine neue Engine nur diese Operationen können. Entscheiden, bevor der Trait wächst: im Spec von M3 ([`docs/plan.md`](../plan.md)). Ebenso offen war, wie exakte Geometrie (B-Rep) für IFC und STEP neutral aus der Engine kommt; ein Exporter, der Typen von OpenCascade braucht, hinge sonst selbst an `geometry-occt`.
