---
name: fw-implement
description: Tickets eines freigegebenen Formwerk-Specs im Autopilot auf dem Integrations-Branch der Lane bauen, parallel nach Frontier, mit Merger, Anker-Meldungen und Meilenstein-Bericht (Kopie von /implement-spec). Nutzen, wenn eine Lane nach fw-tickets baut oder einen laufenden Meilenstein fortsetzt.
---

# fw-implement

Baut alle Tickets eines Specs auf dem **Integrations-Branch** der Lane. Wie `/implement-spec` von Matt Pocock (Tickets als Graph mit **Frontier**, Implementer in eigenen Worktrees, Merger je fertigem Ticket, am Ende Review), dazu die Absprachen des Autopilots: Berichte lesen, Anker melden, Konfliktzonen ankündigen, Meilenstein-Bericht schreiben.

**Wiederaufnahme:** Der Skill wird bei jedem Durchgang der Lane neu aufgerufen. Er rekonstruiert den Stand aus GitHub (offene und geschlossene Tickets, Assignees), den Ticket-Branches auf `origin`, den Worktrees (`git worktree list`) und `~/fwt-tools/lane-<x>/<meilenstein>/notes.md` und macht dort weiter. Laufende Subagents melden sich selbst; nicht doppelt starten.

Eingabe: Spec-Nummer, Lane, Integrations-Branch, Basis (siehe Lane). Protokoll: [`docs/agents/autopilot.md`](../../../docs/agents/autopilot.md). Bauen und Testen: [`build.md`](build.md). Mergen: [`merger.md`](merger.md).

## Einmal je Meilenstein

1. **Notizen anlegen:** `~/fwt-tools/lane-<x>/<meilenstein>/notes.md` aus [`notes-vorlage.md`](notes-vorlage.md): Spec, Tickets, Integrations-Branch, Basis, Seams, Regeln. Für einen neuen Bereich einen Explore-Subagent eine Code-Karte schreiben lassen (`codemap.md` daneben, Abschnitt je Ticket, „Überraschungen“, „Konfliktzonen“); die Code-Karte des Strangs aus früheren Meilensteinen der Lane weiterverwenden und ergänzen.
2. **Merge-Worktree** der Lane bereitstellen (`merger.md`).
3. **Draft-PR** nach dem ersten gemergten Ticket: `gh pr create --draft --base main --head <integrations-branch>`, Text mit „Closes #<spec>“ und allen Tickets.

## Schleife (bis alle Tickets gemergt sind)

1. **Berichte lesen** (Lagebild, neue Kommentare seit dem Lesezeichen). Bei `main-zug`: dem nächsten Merger-Auftrag „`origin/main` nachziehen“ mitgeben. Bei `ankuendigung` in einer Zone, die ein offenes Ticket berührt: dieses Ticket erst nach dem angekündigten Merge starten oder den Implementer darauf hinweisen. Bei `entscheidung`-Antworten: betroffene Tickets freigeben.
2. **Frontier** bestimmen (`docs/agents/workflow.md` › *Frontier*): offene Tickets ohne offenen Blocker und ohne Assignee. Ein Ticket mit offener Entscheidung bleibt liegen.
3. **Implementer starten**, so viele wie die Lane Plätze hat minus einen für den Merger (Rechner-Datei, `FWT_CARGO_SLOTS` und Zahl der Lanes auf dem Rechner). Je Ticket: claimen (`gh issue edit <n> --add-assignee @me`), Worktree anlegen oder einen fertigen weiterverwenden (`build.md` › *Worktrees*), Subagent `general-purpose` im Hintergrund, Modell Sonnet, bei schweren Tickets (Geometrie, OpenCascade, Merge-Logik, Datenformat) Opus. Auftrag knapp, mit Zeigern: Ticketnummer, Worktree-Pfad, Branch, Basis, `notes.md`, `build.md`, Skill `tdd`. Folgeticket einer Kette darf auf dem lokalen Branch des fertigen, noch nicht gemergten Blockers starten (dann dem Merger sagen: nur eigene Commits per `cherry-pick -n`).
4. **Ankündigung** posten, bevor ein Ticket startet, das eine Schnittstelle in einer Konfliktzone ändert (bestehende Methode, Typ, Feld; Anhängen neuer Einträge braucht keine).
5. **Fertig gemeldetes Ticket mergen** mit einem Merger-Subagent (Sonnet, `merger.md`); es läuft immer nur ein Merger je Lane. Danach in `notes.md` unter „Was fertige Tickets hinterlassen“ eintragen, was spätere Tickets wissen müssen (Schnittstellen, Hilfen, offene Punkte).
6. **Anker-Meldung** posten, sobald ein Ticket mit „Anker für M<y>“ gemergt ist (Commit, Branch, was geliefert ist).
7. **Stand-Kommentar** der Lane aktualisieren (Tickets x/y, Frontier, in Arbeit, Lesezeichen).
8. Warten, bis ein Subagent sich meldet; dann von vorn.

## Abschluss

1. **Review:** Skill `code-review` auf dem Integrations-Branch gegen `origin/main` (bzw. die Basis); alle Funde in **einem** Implementer beheben und mergen.
2. **Volle Suiten** einmal im Merge-Worktree: `bash tools/autopilot/occtcargo.sh test --workspace -j <FWT_CARGO_JOBS>`, `… clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, in `app/` `npm run typecheck` und `npm test`; dann die **E2E-Demo** des Meilensteins über `bash tools/autopilot/fwlock.sh app …` (`app/README.md` › *End-to-End-Test*). Rot → beheben (Skill `diagnosing-bugs`, wenn der Grund nicht offensichtlich ist).
3. **PR bereit:** `gh pr ready`, Text nach Skill `pr`, mit „Closes #<spec>“ und allen Tickets. Nur Tickets schließen, wenn der Tracker sie nicht über den PR schließt.
4. **Meilenstein-Bericht** im Lagebild (Vorlage in `autopilot.md`) und Stand „PR bereit“. Mergen nach `main`, KI-Testlauf und `plan.md` macht der Leitstand.
5. **Aufräumen:** Ticket-Worktrees entfernen, die die Lane nicht für den nächsten Meilenstein warm halten will (`git worktree remove`, ohne `--force`).

Fertig, wenn der PR bereit ist, CI läuft oder grün ist und der Bericht im Lagebild steht.
