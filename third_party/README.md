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

**Lizenz:** LGPL-2.1, Text in [`LICENSE-opencascade-rs`](LICENSE-opencascade-rs). Die Änderungen sind der Patch oben. Was das für ein weitergegebenes Formwerk bedeutet, hält [ADR 0002](../docs/adr/0002-opencascade-binding-und-build.md) fest.

**Zurück zu crates.io:** Sobald ein Release von opencascade-rs den Patch enthält, die beiden Ordner und die Einträge in `[patch.crates-io]` löschen und die Version in `crates/geometry-occt` anheben.
