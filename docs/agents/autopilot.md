# Autopilot: Leitstand und Lanes

Wie mehrere Meilensteine gleichzeitig laufen, ohne dass jemand `/to-spec`, `/to-tickets` oder `/implement-spec` eintippt. Für Pascal erklärt und mit Reihenfolge, Checkpoints, Varianten und den Regeln **R1–R10**: [`docs/plan-woche.md`](../plan-woche.md). Diese Seite ist die verbindliche Anleitung für die Agents: wer was tut, wo der Zustand steht und in welcher Form die Agents sich melden.

## Rollen und Skills

| Rolle | Start (einmal, durch Pascal) | Skills, die sie selbst aufruft |
| --- | --- | --- |
| **Leitstand** | Thread „Leitstand“ im Desktop-Projekt oder `/loop /leitstand` | `fw-spec` (Specs im Abschnitt vor dem Bau), Checkpoints, Merges nach `main` |
| **Lane `<x>`** (a–d) | Thread „Lane `<x>`“ im Desktop-Projekt oder `/loop /lane <x>` | `fw-tickets`, dann `fw-implement` für den zugeteilten Meilenstein |
| **Implementer, Merger** | von der Lane gestartete Subagents | `tdd` |

`fw-spec`, `fw-tickets` und `fw-implement` sind die Skills von Matt Pocock (`/to-spec`, `/to-tickets`, `/implement-spec`) als Kopie im Repo, angepasst an den Autopilot: ohne Rückfragen zwischen den Checkpoints, mit Ankern, Bereichs-Meldungen und Berichten.

## Zwei Arten zu starten

| | **Projektmodus** (Desktop-App, Projekt „Formwerk“) | **Fenster-Modus** (je Rolle ein eigenes Fenster) |
| --- | --- | --- |
| Wer startet | Der **Project Coordinator** startet je Rolle einen **lokalen Thread**; Pascal schickt ihm dazu **eine Nachricht je Thread** (pro Nachricht startet er nur einen) | Pascal öffnet je Rolle ein Fenster im Repo-Ordner |
| Auftrag | Thread „Leitstand“: Skill `leitstand` im Loop; Thread „Lane a“ usw.: Skill `lane` mit Argument `a` im Loop | `/loop /leitstand`, `/loop /lane a` … |
| Mit wem spricht Pascal | mit dem Coordinator; er reicht Antworten und „Halt“/„weiter“ als Nachricht an den Thread „Leitstand“ weiter | mit dem Fenster „Leitstand“ |
| Aufwachen | Threads planen ihren nächsten Durchgang selbst (`ScheduleWakeup`); jede Antwort eines Threads weckt den Coordinator | `/loop` plant den nächsten Durchgang |

**Im Projektmodus** endet jeder Durchgang eines Threads mit einer **kurzen Antwort an den Coordinator** (2–4 Zeilen): Rolle, Stand, und was Pascal wissen oder entscheiden muss. Bei Checkpoints, „Entscheidung nötig“ ohne Antwort aus Doku und ADRs, roten Suiten, die die Lane nicht beheben kann, und Ausfällen beginnt die Antwort mit **„Für Pascal:“**; dann benachrichtigt der Coordinator Pascal. Sonst reicht „läuft“. Verbindlich bleibt das Lagebild: Was zwischen den Rollen gilt, steht im Issue „Leitstand“, nicht in den Antworten an den Coordinator. Nachrichten, die der Coordinator im Auftrag von Pascal weiterreicht, gelten wie Kommentare von Pascal.

**Zustand ohne Gedächtnis:** Jeder Durchgang von Leitstand und Lane beginnt damit, den Zustand aus dem Lagebild, den Issues und den Branches zu lesen. Was nur im Kontext der Session steht, gilt nicht; eine Session kann jederzeit neu starten oder zusammengefasst werden.

## Lagebild: das Issue „Leitstand“

Ein offenes, angeheftetes Issue mit dem Label `leitstand`. Finden: `gh issue list --label leitstand --state open --json number --jq '.[0].number'`.

| Teil | Wer schreibt | Inhalt |
| --- | --- | --- |
| **Text des Issues** | nur der Leitstand | Variante, Rechner, aktueller Abschnitt, `Status:` (`läuft` · `Checkpoint CP<n>` · `Halt`), Tabelle **Zuteilung** (Lane → Meilenstein, Spec, Basis-Branch), Merges nach `main` |
| **Stand-Kommentar je Lane** | nur diese Lane, wird bearbeitet | Format unten |
| **Alle übrigen Kommentare** | Agents und Pascal, werden nie bearbeitet | Berichte, Meldungen, Checkpoints, Antworten |

Jeder Kommentar eines Agents beginnt mit einer Markierung in der ersten Zeile: `<!-- fw-autopilot:<art> -->`. **Ein Kommentar ohne Markierung ist von Pascal** (Einwand, Antwort am Checkpoint, „Halt“, „weiter“); alle Sessions laufen unter demselben GitHub-Konto, die Markierung ist die einzige Unterscheidung.

### Befehle

```bash
# Text lesen / schreiben (schreiben nur der Leitstand)
gh issue view <N> --json body --jq .body
gh issue edit <N> --body-file <datei>
# Neuer Kommentar (Bericht, Meldung …)
gh issue comment <N> --body-file <datei>
# Kommentare mit ID lesen, nur neue seit dem Lesezeichen
gh api "repos/{owner}/{repo}/issues/<N>/comments" --paginate \
  --jq '.[] | select(.id > <lesezeichen>) | {id, created_at, body}'
# Eigenen Stand-Kommentar bearbeiten (ID aus der Liste; erste Zeile <!-- fw-autopilot:stand lane-<x> -->)
gh api -X PATCH "repos/{owner}/{repo}/issues/comments/<id>" -F body=@<datei>
```

Kommentar-IDs wachsen; das **Lesezeichen** einer Lane ist die höchste ID, die sie gelesen hat. Dateien für Texte liegen im Arbeitsordner der Lane (`~/fwt-tools/lane-<x>/`), nie im Repo.

## Kommentararten

| Art (`fw-autopilot:<art>`) | Wer | Wann | Wer reagiert |
| --- | --- | --- | --- |
| `stand lane-<x>` | Lane | laufend, bearbeitet | Leitstand |
| `probe <rechner>` | Lane | nach der Rechner-Probe | Leitstand |
| `bereiche M<x>` | Lane | nach `fw-tickets` | Leitstand |
| `ankuendigung M<x>` | Lane | bevor ein Ticket eine Schnittstelle in einer Konfliktzone ändert | Lanes in derselben Zone |
| `anker M<x>` | Lane | wenn ein Anker-Ticket auf dem Integrations-Branch gemergt ist | wartende Lanes, Leitstand |
| `entscheidung M<x>` | Lane | Entscheidung außerhalb des Specs, schwer umkehrbar | Leitstand |
| `bericht M<x>` | Lane | wenn der PR des Meilensteins bereit ist | alle |
| `main-zug M<x>` | Leitstand | nach jedem Merge nach `main` | alle Lanes: `main` am nächsten Ticket-Ende nachziehen |
| `zuteilung` | Leitstand | wenn sich die Zuteilung ändert | betroffene Lane |
| `checkpoint CP<n>` | Leitstand | am Ende eines Abschnitts | Pascal |

**Konfliktzonen** (Ankündigung Pflicht vor Änderungen an Bestehendem): `BackendClient.ts` und Mock, Tauri-`commands.rs`, `pub use` im Orchestrator, `ComponentKind` und Tool Registry, `icons.tsx`/`contract.ts`, Viewports und `SceneMesh`, Zustand im Frontend. Erzeugte Dateien (`bindings.ts`, `AGENTS.md`, Paritäts-Goldens) werden nach jedem Merge neu erzeugt, nie von Hand zusammengeführt.

## Vorlagen

**Stand der Lane:**

```text
<!-- fw-autopilot:stand lane-c -->
## Lane C · Rechner: laptop-spark (arm64, 4 Plätze) · gelesen bis: 1234567
Meilenstein: M13 + M13.1 · Spec #… · Branch m13-2d · Basis m24-views @ abc1234
Phase: Tickets | Bauen | Abschluss | PR bereit | wartet | Halt
Anker erfüllt: M24 #… ✓
Tickets: 6/14 gemergt · Frontier #…, #… · in Arbeit #… (Rechner, Worktree)
Wartet auf: –
Liefert Anker für: M25 (#…), M19 (#…)
Probe dieses Rechners: grün (Kommentar …)
```

**Bereichs-Meldung:**

```text
<!-- fw-autopilot:bereiche M24 -->
## Bereiche M24 · Lane C · Tickets #…–#…
Crates/Ordner: project-kernel (views/, saved-views/), application-orchestrator (views.rs), app/src/views/
Konfliktzonen: BackendClient.ts + Mock (neue Methoden), commands.rs, icons.tsx (+3)
Anker für spätere Meilensteine: #… View als Record (M11, M13)
```

**Ankündigung:**

```text
<!-- fw-autopilot:ankuendigung M27 -->
## Ankündigung M27 · Lane B · Ticket #… · Konfliktzone Viewports
Ändert: SceneMesh (positions/normals/indices → meshKey). Merge geplant in ~3 h.
Wer SceneMesh oder ModelViewport anfasst: nach diesem Merge darauf aufsetzen.
```

**Meilenstein-Bericht:**

```text
<!-- fw-autopilot:bericht M24 -->
## Bericht M24 – Views-Grundlage · PR #… · Lane C
Geänderte Schnittstellen: …
Neue Records und Ordner, ID-Präfixe: …
Berührte Konfliktzonen: …
Gelieferte Anker: #… (für M11, M13)
Für andere Lanes zu tun: …
Entscheidungen im Meilenstein (für den Checkpoint): …
Offen / Nachträge: …
Volle Suiten: Rust ✓ · clippy ✓ · npm ✓ · E2E demo-m24 ✓
```

**Entscheidung nötig:**

```text
<!-- fw-autopilot:entscheidung M11 -->
## Entscheidung nötig M11 · Lane A · Ticket #…
Frage: …
Optionen: A … / B … · Vorschlag: …, weil …
Bis zur Antwort wartet: #… (übrige Tickets laufen weiter)
```

## Rechner-Datei

Jeder Rechner hat `~/fwt-tools/rechner.env` (Vorlage: [`tools/autopilot/rechner.env.example`](../../tools/autopilot/rechner.env.example)). cargo läuft **nur** über `bash tools/autopilot/occtcargo.sh <cargo-args>` aus dem Worktree: Das Skript liest die Rechner-Datei, setzt OpenCascade und begrenzt die gleichzeitigen Läufe auf `FWT_CARGO_SLOTS`. App-Läufe (E2E) über `bash tools/autopilot/fwlock.sh app <befehl>`.

Arbeitsordner außerhalb des Repos: `~/fwt-tools/lane-<x>/` (Lane: Texte, Logs, Notizen je Meilenstein unter `<meilenstein>/`), `~/fwt-tools/leitstand/` (Leitstand). Logs tragen die Ticketnummer im Namen.
