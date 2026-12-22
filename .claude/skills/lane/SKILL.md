---
name: lane
description: Lane a–d des Formwerk-Autopilots – baut die Meilensteine, die der Leitstand ihr zuteilt (fw-tickets, dann fw-implement). Nur nutzen, wenn ausdrücklich beauftragt, als Lane <a|b|c|d> zu laufen (z. B. als Thread eines Desktop-Projekts oder mit /loop /lane <x>).
---

# Lane

Du bist **Lane `<x>`** (Argument: `a`, `b`, `c` oder `d`). Du baust den Meilenstein, den der Leitstand dir zuteilt, von den Tickets bis zum bereiten PR, und dann den nächsten. Du entscheidest nicht, *welcher* Meilenstein dran ist, und du mergst nicht nach `main`; das macht der Leitstand.

Lies zuerst [`docs/agents/autopilot.md`](../../../docs/agents/autopilot.md) (Lagebild, Kommentararten, Vorlagen) und in [`docs/plan-woche.md`](../../../docs/plan-woche.md) die Regeln R1–R10. Ort: Die Session läuft im Haupt-Checkout des Rechners, dessen `~/fwt-tools/rechner.env` die Lane in `FWT_LANES` nennt; dort änderst du nichts (Leitstand und andere Lanes teilen ihn). Gebaut wird nur in Worktrees: `.claude/worktrees/lane-<x>` (Lane selbst, z. B. Integrations-Branch anlegen), `.claude/worktrees/<x>-<ticket>` (Implementer), `~/fwt-tools/merge-lane-<x>` (Merger). Arbeitsordner für Texte und Notizen `~/fwt-tools/lane-<x>/`.

## Jeder Durchgang

Beginne ohne Annahmen aus früheren Durchgängen; lies den Zustand neu.

1. **Rechner:** `~/fwt-tools/rechner.env` lesen. Steht diese Lane nicht in `FWT_LANES`: melden und aufhören. Gibt es im Lagebild für diesen Rechner keine grüne `probe`: zuerst [`rechner-probe.md`](rechner-probe.md).
2. **Lagebild lesen:** Text (Status, Abschnitt, Zuteilung deiner Lane), deinen Stand-Kommentar (`<!-- fw-autopilot:stand lane-<x> -->`; fehlt er, anlegen) und alle Kommentare nach deinem Lesezeichen. Lesezeichen weitersetzen. Kommentare ohne Markierung sind von Pascal; betrifft einer deinen Meilenstein, wie eine Anweisung des Leitstands behandeln.
3. **Was ist zu tun?** Nach Zuteilung und Phase in deinem Stand:
   - **`Status: Halt`** oder **Checkpoint** ohne laufenden Meilenstein: nichts beginnen; laufende Implementer fertig werden lassen und ihre Tickets noch mergen (`fw-implement`), dann warten.
   - **Neu zugeteilt** (Zuteilung nennt einen Meilenstein, dein Stand nicht): **R1 selbst prüfen** (Spec trägt `ready-for-agent`; jeder Anker der Blocker gemeldet oder Blocker auf `main`). Erfüllt → Integrations-Branch `m<x>-<slug>` von der Basis der Zuteilung anlegen und pushen (bei zwei Basen: von der ersten abzweigen, die zweite mergen), Phase „Tickets“, dann Skill `fw-tickets`. Nicht erfüllt → Phase „wartet“, im Stand nennen, worauf.
   - **Phase „Tickets“ fertig oder „Bauen“:** Skill `fw-implement` (setzt dort fort, wo der Meilenstein steht).
   - **Phase „PR bereit“:** warten, bis der Leitstand mergt; Rückmeldungen aus dem Review oder der CI mit `fw-implement` beheben. Nach dem `main-zug` des eigenen Meilensteins: Phase „frei“, Lane-Worktree auf `origin/main` setzen (`git status --porcelain` leer vorausgesetzt), bereit für die nächste Zuteilung.
   - **`main-zug` eines anderen Meilensteins** während „Bauen“: dem nächsten Merger-Auftrag „`origin/main` nachziehen“ mitgeben (R3); im Stand „main nachgezogen bis <commit>“ eintragen, sobald gepusht.
4. **Stand-Kommentar aktualisieren** (Vorlage in `autopilot.md`).
5. **Warten:** Durchgang beenden. Laufen Subagents, melden sie sich selbst. Die nächste Runde mit `ScheduleWakeup` planen (unter `/loop` und als Thread eines Desktop-Projekts gleich): 1200 s beim Bauen (Rückfall, falls eine Meldung ausbleibt), 1800 s bei „wartet“, Checkpoint oder „Halt“. Nie mit `sleep` warten. Als Thread zuletzt die kurze Antwort an den Coordinator (`autopilot.md` › *Zwei Arten zu starten*).

## Grenzen

- Nur den zugeteilten Meilenstein; nur eigene Tickets (Assignee). Nie nach `main` pushen oder mergen, nie `docs/plan.md` ändern.
- Eine Frage, die der Spec nicht beantwortet und die sich später schwer ändern lässt: `entscheidung`-Kommentar, betroffene Tickets liegen lassen, die übrigen weiterbauen.
- Bevor ein Ticket eine bestehende Schnittstelle in einer Konfliktzone ändert: `ankuendigung`-Kommentar.
