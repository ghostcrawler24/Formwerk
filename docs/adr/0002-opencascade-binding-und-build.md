# OpenCascade 7.8.1 über opencascade-rs, aus dem Quellcode gebaut und statisch gelinkt

Das Geometry-Crate (`crates/geometry`) bindet OpenCascade über **opencascade-rs 0.3.0** an (`opencascade`, darunter `opencascade-sys` mit Bindings über `cxx`) und nutzt **OpenCascade 7.8.1**, die Version, die `occt-sys` 7.8.1 mitbringt. Gebaut wird mit dem Standard-Feature **`builtin`**: Der erste Build kompiliert OpenCascade mit CMake und dem Generator **Ninja** aus dem Quellcode, und das Programm linkt es **statisch**. Gewählt, weil das ohne Installation von OpenCascade auf jedem Rechner und in der CI gleich läuft und P1 gezeigt hat, dass es unter Windows lokal und in der CI (Lauf TODO-RUN-KALT) baut; opencascade-rs ist das einzige gepflegte Binding, und seine höhere API deckt Grundriss, Extrusion und Triangulierung der Wand ab. Der Preis: rund 40 Minuten für den ersten Build, ein eigener CI-Cache für OpenCascade, eine Prüfung jeder Eingabe vor OpenCascade und LGPL-Pflichten für die Weitergabe.

## Build

- **Vendoring:** `opencascade-sys` 0.3.0 baut mit MSVC nicht. `opencascade` und `opencascade-sys` liegen deshalb mit dem Patch aus dem offenen Upstream-PR [#234](https://github.com/bschwind/opencascade-rs/pull/234) in `third_party/` und werden über `[patch.crates-io]` gebaut; `occt-sys` 7.8.1 kommt unverändert von crates.io. Herkunft und Gründe: [`third_party/README.md`](../../third_party/README.md).
- **CMake-Einstellungen** in `.cargo/config.toml`: `CMAKE_GENERATOR=Ninja`, weil das `cmake`-Crate mit dem Visual-Studio-Generator die Release-Flags ohne `/O2` setzt (OpenCascade liefe unoptimiert), bis zu Kerne × Kerne Compiler-Prozesse startet und an `MAX_PATH` stößt; `CMAKE_POLICY_VERSION_MINIMUM=3.5`, weil CMake 4.x (z. B. auf `windows-latest`) OpenCascade 7.8 sonst ablehnt. CMake und Ninja müssen im PATH sein ([`docs/plan.md`](../plan.md), *Vor dem Start*).
- **Ablage:** OpenCascade wird nach `target/OCCT` gebaut, immer im Profil Release, und von Debug und Release gemeinsam genutzt. Jeder Worktree mit eigenem `target/` und jedes `cargo clean` baut es neu.
- **CI:** `Swatinem/rust-cache` nimmt `target/OCCT` nicht mit (es gilt dort als Profil-Verzeichnis und wird vor dem Speichern geleert). Die CI hat deshalb einen eigenen Cache für `target/OCCT`, mit den Versionen von MSVC, CMake und Ninja, `.cargo/config.toml` und `Cargo.lock` im Schlüssel, gespeichert gleich nach Clippy, auch bei rotem Clippy. Der letzte Schritt belegt im Log, wie viele Quelldateien von OpenCascade der Lauf kompiliert hat (warm: 0). Begründung im Commit `TODO-SHA-12` (#12) und in `.github/workflows/ci.yml`.

## Messwerte

Lokal: Ryzen 7 4800H (8 Kerne/16 Threads), 16 GB RAM, Windows 11, MSVC 14.44, `-j 8`, Ninja, `/O2`. CI: `windows-latest`, Job `Rust (Windows)`; kalt ohne Cache, warm als Rerun mit Treffer im Cache von OpenCascade.

| Messung | Wert | Quelle |
| --- | --- | --- |
| Build kalt lokal, nur OpenCascade | 2.072 s (34,5 min, 5.409 Objektdateien) | c2843f8 (#9) |
| Build kalt lokal, gesamt | höchstens rund 40 min: 2.164 s bis zum Abbruch an der ungepatchten Bridge, dazu 213 s für den Rest nach dem Patch (Build-Skript von `opencascade-sys`, Bridge, `opencascade`, `geometry`) | c2843f8 (#9) |
| Build warm lokal (Änderung im Geometry-Crate, `cargo test --workspace --no-run`) | 8 s; Testlauf des Geometry-Crates samt Linken rund 10 s | c2843f8 (#9) |
| Erster `cargo build --release` bei fertigem OpenCascade | 324 s, davon 299 s Build-Skript von `opencascade-sys` (OpenCascade nur geprüft, Bridge neu kompiliert) | c2843f8 (#9) |
| Erster Release-Build des Messbefehls bei fertigem OpenCascade | 16,6 s | `TODO-SHA-11` (#11) |
| Build kalt CI | TODO-CI-KALT | Lauf TODO-RUN-KALT |
| Build warm CI | TODO-CI-WARM | Lauf TODO-RUN-WARM |
| Cache von `target/OCCT` in der CI | TODO-CACHE-GROESSE | Lauf TODO-RUN-KALT |
| `target/OCCT` lokal | 2,5 GB | c2843f8 (#9) |
| Release-Binary des Messbefehls (`measure.exe`, OpenCascade statisch gelinkt) | 6.869.504 Byte (6,6 MiB), dazu `measure.pdb` mit 21,9 MB, das nicht weitergegeben wird | `TODO-SHA-11` (#11) |

Zeiten des Messbefehls (`cargo run --release -p geometry --example measure`), Lauf mit der mittleren Summe aus 9 Läufen, Quelle `TODO-SHA-11` (#11). Volumenkörper = Prüfung, Grundriss, Extrusion; Triangulierung = `BRepMesh_IncrementalMesh`; Umwandlung = Auslesen aus OpenCascade und flache `f32`/`u32`-Folgen.

| | Volumenkörper | Triangulierung | Umwandlung | Summe |
| --- | --- | --- | --- | --- |
| 1 Wand (`wall-001`, erste im Prozess) | 0,96 ms | 2,83 ms | 0,06 ms | 3,85 ms |
| 1.000 Wände | 300 ms | 1.540 ms | 32 ms | 1.872 ms |
| je Wand | 0,30 ms | 1,54 ms | 0,03 ms | 1,87 ms |

Spannen über die 9 Läufe: 1 Wand 2,7 bis 6,4 ms, 1.000 Wände 1.320 bis 1.988 ms. Die Triangulierung macht rund 80 % der Zeit aus.

## Triangulierung und Ausnahmen

- **Toleranzen:** lineare Toleranz 0,001 m (`OpenCascadeEngine::LINEAR_DEFLECTION`), Winkeltoleranz 0,5 rad (in opencascade-rs fest, Standard von OpenCascade). Eine gerade Wand ergibt unabhängig davon 24 Eckpunkte und 12 Dreiecke. Die Normalen berechnet das Geometry-Crate aus der Wicklung der Dreiecke, weil `Mesh::normals` von opencascade-rs auf umgedrehten Flächen nach innen zeigt (c2843f8, #9).
- **Ausnahmen:** opencascade-rs fängt keine Ausnahme von OpenCascade ab. Eine Ausnahme, z. B. `StdFail_NotDone` bei zwei zusammenfallenden Ecken des Grundrisses, kommt durch den `noexcept`-Shim von `cxx` in Rust an, und die Rust-Laufzeit bricht den ganzen Prozess ab („Rust cannot catch foreign exceptions“, Exit-Code `0xC0000409`); `catch_unwind` hilft nicht. Andere ungültige Eingaben liefern einen Fehlerwert oder ein falsches Mesh (e03ddeb, #10).
- **Deshalb prüft `OpenCascadeEngine` jede Wand, bevor OpenCascade sie sieht:** Achslänge im Grundriss, Dicke und Höhe mindestens `MIN_DIMENSION` = 1e-6 m (das Zehnfache von `Precision::Confusion()`), Koordinaten, Dicke und Höhe endlich und höchstens `MAX_EXTENT` = 1e6 m (e03ddeb, #10). Dazu muss die Achse waagerecht sein: Die Höhen ihrer Endpunkte unterscheiden sich um weniger als `MIN_DIMENSION`. Eine geneigte Achse hätte die Engine senkrecht extrudiert, mit nur cos²θ des Volumens, das der Kernel ableitet, bei 3 m Anstieg auf 4 m also 64 % (f1c813b, #10). Eine ungültige Wand ergibt `GeometryError::InvalidWall` mit der ID ihres 3D Object und der Abmessung, die übrigen Wände werden weiter zu Meshes.

## Considered Options

- **Installierte, dynamisch gelinkte OpenCascade** (ohne `builtin`, `DEP_OCCT_ROOT` auf eine Installation z. B. aus vcpkg oder dem offiziellen Installer): spart die rund 35 Minuten für OpenCascade, und für OpenCascade gälte bei der Weitergabe §6 b) der LGPL (siehe unten). Dafür braucht jeder Rechner und die CI eine passende Installation, CMake bleibt nötig (das Build-Skript findet OpenCascade über ein CMake-Projekt), das Build-Skript nimmt nur 7.x ab 7.8 an, und der Installer muss die DLLs mitbringen. opencascade-rs bliebe trotzdem statisch in der Binary. Nach dem Spec nur auszuprobieren, wenn `builtin` unter Windows scheitert oder die CI-Zeiten nicht tragbar sind; beides trat nicht ein, die Variante ist **nicht ausprobiert**.
- **OpenCascade 8.0** (8.0.0 seit Mai 2026, 8.0.1 seit Juli 2026, mit Breaking Changes, z. B. bei der Ausnahmebehandlung): Das Build-Skript von `opencascade-sys` verlangt Hauptversion 7 und lehnt 8.x ab, `occt-sys` liefert 7.8.1. 8.0 hieße, opencascade-rs zu portieren oder eigene Bindings zu schreiben. Ob die geänderte Ausnahmebehandlung von 8.0 das Problem oben löst, ist nicht geprüft.
- **Eigene Bindings** (eigene `cxx`-Bridge mit C++-Shims): könnten `IsDone()` prüfen und `Standard_Failure` in C++ fangen, bevor es Rust erreicht. Dafür wäre jede Operation selbst zu schreiben und zu pflegen, samt Build von OpenCascade. opencascade-rs deckt alles ab, was P1 braucht; eigene Shims bleiben der Weg für einzelne Operationen, falls nötig (siehe offene Punkte).
- **Geometrie-Kerne in reinem Rust** (z. B. truck oder Fornjot): sparten den C++-Build, CMake und die LGPL-Folgen. Der Kern ist aber seit dem 12.10.2026 entschieden ([Rendering und Export](../../Documentation/software-architektur/rendering-export.md#womit-gerendert-wird)): OpenCascade wegen exakter Geometrie und robuster Operationen wie Boolean, Loft und Abrunden/Fase. P1 hat nur geprüft, wie sich dieser Kern aus Rust bauen lässt; Kerne in reinem Rust wurden nicht gemessen. Hinter `trait GeometryEngine` bleiben sie Kandidaten für die Engine im Web ([Plattformen](../../Documentation/software-architektur/plattformen.md#offen)).

## Consequences

- **Build:** Der erste Build eines frischen `target/` dauert lokal rund 40 Minuten und belegt 2,5 GB für OpenCascade; danach dauert ein Build nach einer Änderung im Geometry-Crate Sekunden. Jedes Testprogramm des Geometry-Crates linkt OpenCascade statisch (Doctests sind deshalb aus). Steigt die warme CI-Zeit deutlich über 15 Minuten, sind die Gegenmaßnahmen: weniger Testprogramme im Geometry-Crate, keine Debug-Infos für Abhängigkeiten, ein größerer Runner oder ein vorgebautes OpenCascade ohne `builtin`.
- **Programm:** Es braucht keine DLLs von OpenCascade. Laut `dumpbin /dependents` an `measure.exe` braucht es die Laufzeit von MSVC (`MSVCP140.dll`, `VCRUNTIME140.dll`, `VCRUNTIME140_1.dll`); der Installer muss sie mitbringen oder voraussetzen.
- **Jeder neue Aufruf von OpenCascade braucht eine Prüfung der Eingabe vorher**, sonst beendet kaputte Eingabe den Prozess. Ein Test mit ungültiger Eingabe an der Seam des Geometry-Crates belegt die Prüfung, wie bei der Wand.
- **Abweichung von GLOSSARY.md und ADR 0001, nur für P1:** Laut [GLOSSARY.md](../../GLOSSARY.md) ist der Project Kernel „die einzige Stelle, die Project Records liest, prüft und ändert“, laut [ADR 0001](0001-teststrategie.md) „die einzige Stelle, die festlegt, was gültig ist“. Das Geometry-Crate weicht davon zweifach ab; beides löst M1 auf (offener Punkt „Typisierte Wandparameter vom Project Kernel“ unten):
  - Es **liest Project Records selbst**: Achse, Dicke und Höhe der Wand (`crates/geometry/src/wall_record.rs`), samt einer Kopie der Standarddicke des Kernels. So entschieden in der Spec von P1 (#8), weil der Kernel die Wandparameter nicht typisiert anbietet und P1 nur die Anbindung von OpenCascade klären soll, nicht die Schnittstelle des Kernels.
  - Es **legt selbst fest, welche Wand es baut**: `MIN_DIMENSION`, `MAX_EXTENT` und die waagerechte Achse (siehe oben), mit einer eigenen Test-Seam neben denen aus ADR 0001, dem Geometry-Crate mit Fixture-Projekt (`crates/geometry/tests/display_mesh.rs`). Grund: Der Kernel prüft bei der Wand nur, dass die Dicke größer null ist, nicht Höhe, Achse oder Größenordnung. Ohne die Prüfung beendet z. B. eine Dicke von 1e-7 m oder eine Achse ohne Länge den Prozess, und eine geneigte Achse ergibt ein falsches Mesh. Eine andere Seam, an der sich das prüfen ließe, gibt es in P1 noch nicht.
- **API:** Die höhere API `opencascade` gibt ihre OpenCascade-Typen nicht heraus. Was sie nicht bietet (`IsDone()` prüfen, Normalen passend zur Orientierung der Fläche, Volumen), geht nur über `opencascade-sys` direkt, und dann für die ganze Operation.

### LGPL-2.1 bei der Weitergabe

Formwerk wird als Programm weitergegeben (Lizenzprüfung in M17). Unter LGPL-2.1 stehen zwei Teile; Lizenztext in [`third_party/LICENSE-opencascade-rs`](../../third_party/LICENSE-opencascade-rs), gleichlautend mit `OCCT/LICENSE_LGPL_21.txt` in `occt-sys` 7.8.1:

- **OpenCascade 7.8.1**, zusätzlich mit der *Open CASCADE exception 1.0* (`OCCT/OCCT_LGPL_EXCEPTION.txt` in `occt-sys` 7.8.1): Objektcode, der Material aus Header-Dateien von OpenCascade enthält, darf unter eigenen Bedingungen weitergegeben werden, wenn die Begleitdokumentation deutlich darauf hinweist, dass er OpenCascade nutzt. Die Ausnahme nennt nur Material aus Headern, nicht die gelinkten Bibliotheken.
- **opencascade-rs** (`opencascade` und `opencascade-sys`, je `license = "LGPL-2.1"`), ohne diese Ausnahme und in `third_party/` geändert. Es landet statisch in der Binary (Rust-Crates als rlib, die Bridge `rust-occt` über `rustc-link-lib=static`), und daran ändert eine OpenCascade als DLL nichts.

In beiden Fällen gilt laut Lizenztext:

- §5 Abs. 2 und §6 Abs. 1: Das gelinkte Programm fällt unter §6. Die Lizenzbedingungen von Formwerk müssen erlauben, es für den eigenen Gebrauch zu ändern und solche Änderungen per Reverse Engineering zu debuggen.
- §6 Abs. 2: deutlicher Hinweis in jeder Kopie, dass die Bibliotheken genutzt werden und unter der LGPL stehen, und eine Kopie des Lizenztexts. Zeigt Formwerk Copyright-Hinweise an, gehören die der Bibliotheken dazu, mit Verweis auf den Lizenztext. Dazu der Hinweis auf OpenCascade in der Begleitdokumentation (Ausnahme).
- §6 a) mit §2 b): Der weitergegebene Quellcode der geänderten Bibliothek muss die Änderungen samt Datum in den geänderten Dateien deutlich ausweisen. Heute stehen sie nur in `third_party/README.md` und im Patch, nicht in den Dateien.

**Statisch gelinkt (diese Entscheidung):** §6 b) scheidet aus, weil die Funktionen der Bibliotheken in die Binary kopiert sind. Formwerk muss deshalb nach §6 a) den vollständigen Quellcode von OpenCascade (`occt-sys` 7.8.1 samt `patch/`) und von opencascade-rs samt Patch mitliefern, dazu Formwerk selbst als Objektcode oder Quellcode, sodass der Nutzer die Bibliotheken ändern und neu linken kann, samt allem, was zum Erzeugen der Binary nötig ist (§6 Abs. 3). Statt beizulegen genügt ein schriftliches Angebot, mindestens drei Jahre gültig (§6 c), oder ein Download am selben Ort wie das Programm (§6 d). Wie sich neu linkbarer Objektcode für ein Rust-Programm praktisch liefern lässt, ist nicht geprüft; der Quellcode von Formwerk erfüllt es auf jeden Fall.

**Dynamisch gelinkt (Alternative):** Für OpenCascade genügt §6 b): eine DLL, die zur Laufzeit geladen wird und auch mit einer schnittstellengleichen, vom Nutzer geänderten Version funktioniert. Nach §6 b) (2) darf Formwerk ausgetauschte DLLs von OpenCascade also nicht ablehnen, auch nicht in der Lizenzprüfung (M17). Die mitgelieferten DLLs sind Weitergabe der Bibliothek in Objektform; nach §4 gehört der Quellcode von OpenCascade dazu, beigelegt oder am selben Ort angeboten. Für opencascade-rs bleibt alles wie beim statischen Linken. Ob DLLs, die der eigene Installer mitbringt, als „already present on the user's computer system“ (§6 b) (1)) gelten, beantwortet der Lizenztext nicht eindeutig.

**Nicht geprüft:** die juristische Auslegung, z. B. ab wann Code aus Headern oder generischer Rust-Code aus opencascade-rs Formwerk zu einem abgeleiteten Werk macht (§5 Abs. 3 nennt dafür selbst keine feste Schwelle). Das hier ist der Lizenztext, keine Rechtsberatung; vor der ersten Weitergabe in M17 prüfen lassen.

### Offene Punkte für M1

- **Typisierte Wandparameter vom Project Kernel:** Das Geometry-Crate liest Achse, Dicke und Höhe selbst aus dem Project Record, so wie der Kernel sie für Hüllquader und Mengen auslegt, samt einer Kopie seiner Standarddicke für Wände, die nur auf einen Aufbau verweisen. M1 entscheidet, ob der Kernel die Wandparameter typisiert anbietet, damit beide nicht auseinanderlaufen und der Kernel wieder die einzige Stelle ist, die Project Records liest. Ebenso entscheidet M1, welche Prüfungen der Engine der Kernel als Validation Error übernimmt (Höhe größer null, Achse mit Länge, bis M3 waagerecht), damit Kernel und Engine dieselben Wände annehmen; `MIN_DIMENSION` und `MAX_EXTENT` bleiben als Schutz vor Ausnahmen von OpenCascade in der Engine. Mit dem Anschluss von `GeometryEngine` an den Application Orchestrator klärt M1 auch, ob die Seam „Geometry-Crate mit Fixture-Projekt“ in ADR 0001 aufgenommen wird oder ihre Tests an eine Seam aus ADR 0001 wandern.
- **Geneigte Wandachse (M1, M3):** Die Engine lehnt eine Achse ab, deren Endpunkte unterschiedlich hoch liegen (`InvalidWall`, Abmessung `Axis`); der Kernel nimmt sie an und leitet Hüllquader und Mengen für sie ab. Ob der Kernel sie bis M3 ebenfalls als Validation Error meldet, entscheidet M1 (siehe oben). M3 legt mit der Neigung der Wand fest, was eine geneigte Achse bedeutet (die Feldnamen der Neigung sind laut [Wand](../../Documentation/zeichenwerkzeuge/wand.md#offen) noch offen) und wie die Engine sie baut; dann entfällt die Ablehnung.
- **Linken für die Weitergabe:** statisch wie heute oder OpenCascade als DLL, mit den LGPL-Pflichten oben und der Laufzeit von MSVC im Installer. Spätestens vor dem Installer und der Lizenzprüfung (M17) entscheiden.
- **Nur geänderte Wände neu rechnen:** Eine Wand kostet wenige Millisekunden, alle 1.000 Wände auf einem Thread 1,3 bis 2 Sekunden. Beim Bearbeiten deshalb nur die geänderten Wände neu rechnen; wo das sitzt (Application Orchestrator, `.cache/`), klärt M1.
- **Gepatchtes opencascade-rs in `third_party/`:** bleibt, bis ein Release von opencascade-rs den Patch aus PR #234 enthält. Dann die Ordner und `[patch.crates-io]` löschen und die Version im Geometry-Crate anheben ([`third_party/README.md`](../../third_party/README.md)). Bis dahin vor jeder Weitergabe die Änderungsvermerke nach §2 b) nachtragen.
- **Kalter CI-Build auf `main` nach dem Merge:** Caches eines PR-Laufs gelten nur für Reruns desselben PR. Der erste Lauf auf `main` nach dem Merge baut OpenCascade deshalb wieder kalt (rund TODO-CI-KALT); erst danach finden neue Branches den Cache von `main`. Ein Cache, der sieben Tage nicht genutzt wird, verfällt, und das Repo hat 10 GB für alle Caches (GitHub-Doku *Dependency caching*; Cache von OpenCascade: TODO-CACHE-GROESSE).
- **Ausnahmen bei Operationen, die sich nicht vorab prüfen lassen:** Für Boolean und Ausschnitte (ab M5) reicht eine Prüfung der Eingabe vielleicht nicht. Dann eigene C++-Shims, die `IsDone()` prüfen und `Standard_Failure` fangen.
- **Normalen gekrümmter Flächen:** Die Normalen aus der Wicklung stimmen nur für ebene Flächen. Für gekrümmte Flächen braucht es Normalen aus OpenCascade, umgedreht bei umgedrehten Flächen, über `opencascade-sys`.
