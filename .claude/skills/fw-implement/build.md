# Bauen und Testen (für Implementer und Merger)

Gilt auf jedem Rechner. Die Werte des Rechners (Plätze, `-j`, Architektur, OpenCascade) stehen in `~/fwt-tools/rechner.env`.

## Werkzeuge

- **cargo nur über** `bash tools/autopilot/occtcargo.sh <cargo-args>` aus dem eigenen Worktree: eigenes `target/`, fertiges OpenCascade, höchstens `FWT_CARGO_SLOTS` Läufe gleichzeitig auf dem Rechner (das Skript wartet selbst auf einen freien Platz). `-j` = `FWT_CARGO_JOBS`. Erster Lauf in einem Worktree 5–10 min, danach inkrementell. Lange Läufe mit `run_in_background`; der Harness meldet das Ende selbst, also nie mit `until`/`sleep` auf Ausgaben warten.
- **App-Läufe (E2E)** nur über `tools/autopilot/fwlock.sh app` und nur, wenn der Auftrag es verlangt. Jede Lane hat ihre Ports: `FORMWERK_E2E_DRIVER_PORT` = `FWT_E2E_PORT_BASE` + 2 × Lane-Index (a=0, b=1, c=2, d=3), gesperrt wird je Port (`app-<port>`). Aufruf, hier für Lane b: `set -a; . ~/fwt-tools/rechner.env; set +a; FORMWERK_E2E_DRIVER_PORT=$((${FWT_E2E_PORT_BASE:-4444} + 2 * 1)) bash tools/autopilot/fwlock.sh app <befehl>`. Ein Branch ohne #506 kennt die Variable nicht und läuft immer auf 4444: dort ohne sie aufrufen.
- Aus PowerShell die Skripte über `"C:\Program Files\Git\bin\bash.exe"` aufrufen (nacktes `bash` ist dort WSL). **vitest aus PowerShell** starten; aus dem Git-Bash-Werkzeug hängt es oft mit Worker-Timeouts.
- `formwerk-desktop.exe` kann durch eine laufende App gesperrt sein (nicht beenden): dann `--exclude formwerk-desktop` und melden.

## Worktrees

- Selbst anlegen: `git worktree add -b <branch> .claude/worktrees/<lane>-<n> <basis>`; Subagents **ohne** `isolation`, mit absolutem Worktree-Pfad im Auftrag. Jeder Shell-Befehl mit `cd "<pfad>" && …`; vor einem Worktree-Agent das Arbeitsverzeichnis mit großem Laufwerksbuchstaben setzen (`cd "C:/…"`), weil die Sitzung auf kleinem `c:` startet.
- **Weiterverwenden** (warmes `target/`): vorher `git status --porcelain` leer (ignorierte `target/`, `node_modules/` zählen nicht), `git branch --show-current` = Branch des Auftrags, `git log -1` = genannte Basis. Stimmt etwas nicht: abbrechen und melden, nichts von Hand aufräumen.
- Im Haupt-Checkout nie etwas ändern. Halb angelegte Worktrees: `git worktree unlock` + `git worktree remove` (ohne `--force`).

## Testumfang

- **Implementer:** nur die eigene neue Testdatei und die Testdateien, die das Ticket nennt oder deren Verhalten es ändert (Rust `-p <crate> --test <datei> --test <datei>`, nie den Workspace oder alle Testprogramme eines Crates; UI einzelne Dateien mit `--maxWorkers=2`, auf Rechnern ≥ 64 GB `=4`), `npm run typecheck` nur bei Änderungen in `app/`. Jeder neue Test vorher rot gesehen (Skill `tdd`). Rust nur formatieren: `rustfmt --edition 2024 <geänderte Dateien>` (`cargo fmt --all` scheitert in `.claude/worktrees` an langen Pfaden). Clippy macht der Merger.
- **Merger:** betroffene Bereiche (`merger.md`). **Volle Suiten** genau einmal am Ende des Meilensteins, dazu die CI.
- `npm ci` in `app/` nur, wenn das Ticket `app/` anfasst oder Bindings erzeugt (einmal je Worktree, keine Junction auf fremde `node_modules`). `npm run build` nur vor einem Build von `formwerk-desktop`.

## Erzeugte Dateien

- **Bindings** (`app/src/backend/bindings.ts`): bei geänderten Orchestrator- oder Kernel-Typen `FORMWERK_UPDATE_BINDINGS=1 bash tools/autopilot/occtcargo.sh test -p formwerk-desktop --test bindings`. Nie von Hand.
- **Paritäts-Goldens** (`app/tests/parity/`, Spieler `crates/application-orchestrator/tests/parity.rs` und `app/tests/parity.test.ts`) und **`fixtures/agent-guide/AGENTS.md`**: nur neu erzeugen, wenn ihr Test rot ist oder ein Konflikt darin liegt (`FORMWERK_UPDATE_PARITY=1`, `FORMWERK_UPDATE_AGENT_GUIDE=1`; Crate und Test vorher mit `grep -rn FORMWERK_UPDATE_ crates` prüfen), nie blind.
- **Architektur (R8):** Nur ein Rechner mit `FWT_ARCH=x64` erzeugt diese Dateien neu. Auf `arm64` nur prüfen; ist ein Golden dort rot, im Bericht melden und den Merger auf einem x64-Rechner oder die CI entscheiden lassen. Gibt es in der Variante keinen x64-Rechner, auf `arm64` erzeugen und im Commit „auf ARM64 erzeugt“ vermerken.

## Regeln im Code

- Test-first an den Seams aus [ADR 0001](../../../docs/adr/0001-teststrategie.md); Zufall in Tests aus einer festen Folge. Bestehende Tests nur ändern, wo das Ticket genau das ändert; im Bericht nennen.
- `MockBackendClient` folgt dem Kernel (Parität). Neue Methoden am `BackendClient` brauchen eine Umsetzung im Mock **und** in jedem Fake, den Tests benutzen. Alle UI-Tests rendern `<App backend={…} />`: neue Pflicht-Props oder Kontexte ohne Standard reißen alles ein. Neue Felder in Bindings-Typen optional, wenn sie nicht immer da sind.
- UI: neue Knöpfe als `SymbolButton`, Symbole in `contract.ts` und `icons.tsx`, Radien nur `var(--radius-*)`, Stylesheet neben der Komponente (ADR 0009), jedes Popup mit Klasse `popup`. Meldungen deutsch.
- Neue Werkzeuge und Bauteilarten: Checkliste `docs/agents/neues-werkzeug.md` (ab M5.3), Regeln *Werkzeug-Muster* und *KI-Werkzeuge je Werkzeug* in `docs/plan.md`. Nie `--ignored` gegen echte KI-Anbieter.
- Doku: festgelegte Feldnamen in die Seite zurückschreiben, die sie offenlässt. `docs/plan.md` und den Spec nicht anfassen.

## Bekannte Stolperstellen

- Merge-Konflikte: „beide Seiten behalten“ hat an Hunk-Grenzen Zeilen verschluckt (`commands.rs`, `BackendClient.ts`, Mock, Listen und Registries). Nach jedem Konflikt Listen und Interfaces vollständig prüfen.
- Neue Dateien im Projektordner brechen exakte Dateilisten in `model_commit.rs`/`projects.rs`.
- `origin/*` bewegt sich zwischen zwei Befehlen: nach dem Start nie blind `reset` auf `origin/…`.
- Bekannte Flakes unter Last (einzeln grün, einmal wiederholen): `snap-switch.test.tsx`, `adjust.test.tsx`, `floor-plan.test.tsx` („1:26“), Temp-Ordner `os error 1450`.
- Parallel auf derselben Basis gebaute Tickets lassen Querschnitts-Verdrahtung liegen; sie ausdrücklich einem Folgeticket oder dem Merger zuweisen.
