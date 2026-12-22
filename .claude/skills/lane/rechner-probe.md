# Rechner-Probe

Einmal je Rechner, bevor eine Lane dort baut. Macht die erste Lane, die auf dem Rechner startet; die anderen Lanes desselben Rechners warten auf ihren `probe`-Kommentar.

1. **Voraussetzungen prüfen** (fehlt etwas: im `probe`-Kommentar als rot melden mit dem fehlenden Schritt aus `docs/plan-woche.md` › *Jeden Rechner einrichten* und aufhören): `git`, `gh auth status`, `node --version`, `rustup show active-toolchain`, `cmake --version`, `ninja --version`, `~/fwt-tools/rechner.env` mit `FORMWERK_OCCT_ROOT` auf einen vorhandenen Ordner, `MSEDGEDRIVER` gesetzt.
2. **Worktree** `.claude/worktrees/lane-<x>` auf `origin/main` anlegen (`build.md` › *Worktrees* in `fw-implement`).
3. **Suiten auf `main`**, alle mit `run_in_background`, Zeit messen:
   - `bash tools/autopilot/occtcargo.sh test --workspace --no-fail-fast -j <FWT_CARGO_JOBS>` (kalter Build)
   - `bash tools/autopilot/occtcargo.sh clippy --workspace --all-targets -j <FWT_CARGO_JOBS> -- -D warnings`
   - in `app/` (aus PowerShell): `npm ci`, `npm run typecheck`, `npm test -- --maxWorkers=2`
   - eine E2E-Demo, z. B. `demo-m9-3`, über `bash tools/autopilot/fwlock.sh app …` (`app/README.md` › *End-to-End-Test*)
   Goldens und Bindings nur prüfen, nie neu erzeugen. Danach muss `git status --porcelain` leer sein.
4. **Speicher:** Höchststand während des kalten Builds notieren (z. B. aus PowerShell `Get-Counter '\Memory\Committed Bytes'` vor und während des Laufs). Daraus `FWT_CARGO_SLOTS` nach der Formel in `docs/plan-woche.md` berichtigen und in `rechner.env` eintragen.
5. **Melden** als `<!-- fw-autopilot:probe <FWT_RECHNER> -->` mit: Architektur, Kerne, RAM, Dauer kalter Build und Suiten, Ergebnis je Suite (grün/rot), bei Rot die Tests einzeln mit Ausgabe, berichtigte Plätze. **Grün** heißt: alles grün und `git status` leer. Rot nur auf `arm64` → einzeln auflisten; der Leitstand entscheidet nach R8.
