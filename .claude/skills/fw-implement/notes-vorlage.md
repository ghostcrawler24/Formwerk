# <Meilenstein> (<Titel>) – Notizen für Implementer

- **Spec:** GitHub-Issue #<spec> (maßgeblich ist das Issue). Tickets #<n>–#<m> (`gh issue view <n> --json title,body,comments`). Fachbegriffe `GLOSSARY.md`; Seams `docs/adr/0001-teststrategie.md`; Workflow `docs/agents/workflow.md`; Autopilot `docs/agents/autopilot.md`.
- **Code-Karte:** `~/fwt-tools/lane-<x>/codemap.md` (Strang) bzw. `~/fwt-tools/lane-<x>/<meilenstein>/codemap.md` – zuerst den Abschnitt deines Tickets, „Überraschungen“ und „Konfliktzonen“ lesen, dann gezielt suchen.
- **Integrations-Branch:** `<branch>` auf `origin`, Basis `<main | blocker-branch @ sha>`. Dein Worktree und Branch stehen im Auftrag; prüfen mit `git log -1 --oneline`.
- **Bauen und Testen:** `.claude/skills/fw-implement/build.md` lesen (cargo nur über `tools/autopilot/occtcargo.sh`, nur gezielte Tests, vitest aus PowerShell, erzeugte Dateien nur über die Update-Variablen, Haupt-Checkout nie ändern). Mehrere Implementer laufen gleichzeitig – Rechner schonen.
- **Skill `tdd`:** test-first, jeder neue Test vorher rot gesehen.

## Grundsätze dieses Meilensteins

<Seams, Regeln und Entscheidungen aus dem Spec, die jedes Ticket betreffen>

## Abschluss eines Tickets

- Genau ein Commit auf deinem Branch: `<type>: <Ticket-Titel> (#<n>)`, Text mit Beschreibung und `Closes #<n>`, `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Vor dem Fertigmelden `git fetch origin && git merge origin/<integrations-branch>` (Konflikte lösen, beide Seiten erhalten; bei Konflikt in deinen Dateien betroffene Tests erneut; Bindings neu erzeugen).
- Nicht auf den Integrations-Branch pushen, Tickets nicht schließen, `docs/plan.md` und den Spec nicht anfassen.
- **Bericht** (≤ 12 Zeilen): Branch und Commit, was gebaut, Tests (rot → grün, Dateien), geänderte bestehende Tests oder Goldens, was ein späteres Ticket wissen muss, offene Punkte.

## Was fertige Tickets hinterlassen

(Lane ergänzt nach jedem Merge – vor dem Start lesen)
