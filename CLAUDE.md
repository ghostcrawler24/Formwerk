## Agent skills

### Issue tracker

Issues liegen in GitHub Issues (ghostcrawler24/Formwerk) und werden über die `gh` CLI bearbeitet. See `docs/agents/issue-tracker.md`.

### Triage labels

Die fünf Standard-Labels: needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: ein `GLOSSARY.md` und `docs/adr/` im Repo-Root. See `docs/agents/domain.md`.

### Issue workflow

Bevor du ein Ticket umsetzt, auf einen anderen Branch wechselst oder fragst, was als Nächstes dran ist: Blocker prüfen, Ticket claimen, auf den Branch des Meilensteins wechseln, ein Commit mit Test pro Ticket, danach die Frontier melden. See `docs/agents/workflow.md`. Meilensteine und Reihenfolge: `docs/plan.md`. Neues Werkzeug oder neue Bauteilart: Rezept `docs/agents/neues-werkzeug.md` Schritt für Schritt.

### Autopilot

Laufen Meilensteine parallel in Lanes (Skills `/leitstand`, `/lane`, `fw-spec`, `fw-tickets`, `fw-implement`), gelten Lagebild, Kommentarformate und Regeln aus `docs/agents/autopilot.md` und `docs/plan-woche.md`.
