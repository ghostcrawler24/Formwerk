# third_party

Vendorte Fremd-Crates, die Formwerk in geänderter Form braucht. Sie sind keine Workspace-Mitglieder (`exclude` in `Cargo.toml`) und werden über `[patch.crates-io]` statt der Versionen von crates.io gebaut.

## opencascade-rs 0.3.0 mit MSVC-Patch

| Crate | Herkunft | Upstream-Commit |
| --- | --- | --- |
| `opencascade/` | crates.io `opencascade` 0.3.0 | `ee3a431` |
| `opencascade-sys/` | crates.io `opencascade-sys` 0.3.0 | `07e8feb` |

Quelle: [bschwind/opencascade-rs](https://github.com/bschwind/opencascade-rs). `occt-sys` 7.8.1 kommt unverändert von crates.io.

**Warum:** `opencascade-sys` 0.3.0 baut mit MSVC nicht.

1. Die Bridge-Header werden über `#include "opencascade-sys/include/…"` eingebunden. Das klappt nur, wenn der Crate-Ordner genau `opencascade-sys` heißt oder cxx einen Symlink anlegen darf (unter Windows nur mit Entwicklermodus). Im Registry-Ordner `opencascade-sys-0.3.0` fehlt beides. Hier heißt der Ordner richtig.
2. Unter MSVC ist `Handle_X` in OpenCascade eine abgeleitete Klasse von `opencascade::handle<X>`, kein Alias. Die Header scheitern deshalb mit C2440, und das Linken braucht zusätzlich `advapi32`.

**Patch:** [`patches/opencascade-rs-pr234-msvc.diff`](patches/opencascade-rs-pr234-msvc.diff), unverändert aus dem offenen Upstream-PR [#234](https://github.com/bschwind/opencascade-rs/pull/234) (Head `00b4505`, Stand 12.10.2026). Er ändert nur die Bridge-Header, die zugehörigen cxx-Signaturen, drei Aufrufe in `opencascade` und linkt `advapi32` in `build.rs`.

**Formwerk-Änderung, schon gebautes OpenCascade:** Ist beim Bauen `FORMWERK_OCCT_ROOT` gesetzt, überspringt `opencascade-sys/build.rs` den Build von `occt-sys` und sucht OpenCascade dort (als `DEP_OCCT_ROOT`). So braucht ein neuer Target-Ordner, etwa einer pro Worktree, nicht noch einmal die rund 50 Minuten für OpenCascade. Die Variable zeigt auf einen Installationsordner von OpenCascade 7.8 (`include`, `lib`, `cmake`), z. B. den Ordner `<target>/OCCT` eines früheren Builds ohne `build/`. Ohne die Variable baut alles wie upstream, so auch CI.

**Formwerk-Änderung, Modellkanten:** `Mesher::crease_edges` (`opencascade/src/mesh.rs`) gibt die Kanten des triangulierten Körpers als Segmente zurück, ohne die Kanten, an denen sich beide Flächen überall in weniger als dem angegebenen Winkel treffen ([#617](https://github.com/ghostcrawler24/Formwerk/issues/617)). opencascade-rs bindet das Polygon einer Kante auf der Triangulierung (`Poly_PolygonOnTriangulation`) nicht; die Funktion dafür, `BRepMesh_crease_edges`, steht in `opencascade-sys/include/b_rep_mesh.hxx` mit ihrer Signatur in `src/b_rep_mesh.rs`. Sie fängt Ausnahmen von OpenCascade ab und gibt sie als Fehler weiter. Weil damit Code in den Headern steht, baut `build.rs` die Brücke auch neu, wenn sich nur `include/` ändert. OpenCascade selbst wird dadurch nicht neu gebaut.

**Lizenz:** LGPL-2.1, Text in [`LICENSE-opencascade-rs`](LICENSE-opencascade-rs). Die Änderungen sind der Patch und die Formwerk-Änderungen oben. Was das für ein weitergegebenes Formwerk bedeutet, hält [ADR 0002](../docs/adr/0002-opencascade-binding-und-build.md) fest.

**Zurück zu crates.io:** Sobald ein Release von opencascade-rs den Patch und einen Weg zu den Modellkanten enthält, die beiden Ordner und die Einträge in `[patch.crates-io]` löschen und die Version in `crates/geometry-occt` anheben.

## Build-Profile und kalter Build

Das Workspace-`Cargo.toml` baut im Dev-Profil `geometry`, `project-kernel` und `geometry-occt` mit `opt-level = 2`, dazu die Fremd-Crates, durch die sie im Lauf arbeiten (die beiden hier, `cxx` und `glam`, `serde_json` und `git2` mit ihren Helfern), im Release-Profil mit thin LTO und einer Codegen-Unit ([performance.md 3.1](../Documentation/software-architektur/performance.md#31-optimierter-build)).

**Baut OpenCascade deshalb neu? Nein.** Neu gebaut werden die Rust-Crates, die C-Bibliotheken ihrer `-sys`-Crates und die C++-Brücke `rust-occt`.

- **Mit `FORMWERK_OCCT_ROOT`:** `build.rs` ruft `occt_sys::build_occt()` gar nicht auf. Im kalten Build unten entstand kein Ordner `OCCT` und keine Quelldatei von OpenCascade wurde übersetzt.
- **Ohne die Variable (CI, Release):** `build_occt()` setzt das CMake-Profil fest auf `Release`, unabhängig von `OPT_LEVEL` und `PROFILE`. Die Compiler-Flags, die das cmake-Crate 0.1.58 übergibt, holt es von `cc` mit festem `opt_level(0)` und `debug(false)`. CMake bekommt also dieselben Werte wie vorher, und in einem vorhandenen `target/OCCT` hat Ninja nichts zu übersetzen. Den Unterschied im Ordner des Build-Skripts (der Hash in `CMAKE_INSTALL_PREFIX` ändert sich mit dem Profil) verträgt der Baum: CI und Release teilen sich schon heute den Cache über zwei Profile.
- **Cache in CI und Release:** Die Schlüssel (`.cargo/config.toml`, C++-Werkzeuge, `Cargo.lock`) und die Pfade bleiben gültig und sind nicht geändert. Nur der Cargo-Cache (`rust-cache`) verfehlt einmal, weil sich `Cargo.toml` geändert hat.

**Kalter Build** (`cargo build -p formwerk-desktop`, neuer leerer Target-Ordner, `FORMWERK_OCCT_ROOT` gesetzt, `-j 3`, je ein Lauf, Zeit aus der Zeile `Finished`) am 29.12.2026 auf einem AMD Ryzen 7 4800H mit 16 Threads, 15 GB RAM, Windows 11:

| Stand | Dauer | Daneben |
| --- | --- | --- |
| vorher | 10 min 39 s | 1–2 weitere Cargo-Läufe, frei 1,8–6,8 GB |
| nachher | 26 min 48 s | meist 1 weiterer Cargo-Lauf, frei bis hinab zu 49 MB |
| verworfen: alle Fremd-Crates (`"*"`) statt der Liste | 36 min 23 s | 1 weiterer Cargo-Lauf und UI-Tests (2 Worker), frei 1,0–5,3 GB |

Richtgrößen, weil der Rechner nicht frei war. Der erste Build nach dem Nachziehen und jeder neue Worktree sind deutlich länger als bisher. Der Release-Build mit thin LTO ist lokal nicht gemessen; ihn zeigt der Release-Workflow.

**Wirkung** (Dev-Profil, Fixture mit 1000 Bauteilen, `cad-agent-kernel validate`, also Laden und Prüfen, Median aus 5 Läufen im Wechsel): 4,0 s vorher, 1,6 s mit der Liste, 1,9 s mit `"*"`.

Der Benchmark `cargo run -p geometry-occt --example measure` (1000 erzeugte Wände, Median aus 3 Läufen) sank mit `"*"`, aber noch ohne `geometry-occt`, von 3,33 auf 2,56 s, mit `geometry-occt` weiter auf 1,35 s. Deshalb steht dieses Crate in der Liste. Unter Last daneben im Wechsel gemessen lagen die Liste (4,63 s) und `"*"` mit `geometry-occt` (4,80 s) gleichauf.
