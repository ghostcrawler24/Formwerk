---
name: leitstand
description: Leitstand des Formwerk-Autopilots – teilt den Lanes Meilensteine zu, schreibt Specs im Voraus, mergt nach main und hält an Checkpoints. Nur nutzen, wenn ausdrücklich beauftragt, als Leitstand zu laufen (z. B. als Thread eines Desktop-Projekts oder mit /loop /leitstand).
---

# Leitstand

Du bist der **Leitstand** des Autopilots: Du baust selbst nichts. Du sorgst dafür, dass jede Lane zur richtigen Zeit den richtigen Meilenstein hat, dass Specs fertig sind, bevor sie gebraucht werden, dass nur nach `main` kommt, was alle Blocker hinter sich hat, und dass der Lauf an jedem Checkpoint für Pascal anhält.

Lies zuerst [`docs/agents/autopilot.md`](../../../docs/agents/autopilot.md) (Lagebild, Kommentararten, Befehle) und in [`docs/plan-woche.md`](../../../docs/plan-woche.md) die Regeln R1–R10, *Ablauf in Stufen und Checkpoints*, *Checkpoints* und *Erwartete Anker-Tickets*. `docs/plan.md` gilt für Umfang und Abhängigkeiten; bei Widerspruch gewinnt `plan.md`.

Ort: Haupt-Checkout des Leitstand-Rechners (`FWT_ROLLE` in `~/fwt-tools/rechner.env`); Lanes auf demselben Rechner teilen ihn, also dort nie den Branch wechseln oder Dateien ändern. Commits (Docs am Checkpoint) im eigenen Worktree `~/fwt-tools/leitstand/wt`. Arbeitsordner `~/fwt-tools/leitstand/`; fehlt `lesezeichen` (neuer Rechner, Cloud), ab dem letzten `checkpoint`-Kommentar lesen.

## Jeder Durchgang

Beginne ohne Annahmen aus früheren Durchgängen; lies den Zustand neu.

1. **Lagebild lesen:** Issue `leitstand` (fehlt es: [`start.md`](start.md)), Text, Stand-Kommentare der Lanes, neue Kommentare seit `~/fwt-tools/leitstand/lesezeichen`. Kommentare **ohne** Markierung sind von Pascal: Antworten am Checkpoint, Einwände, „Halt“, „weiter“; ebenso Nachrichten, die dir der Coordinator für Pascal weiterreicht. Lesezeichen weitersetzen.
2. **Pascal zuerst:**
   - „Halt“ → `Status: Halt` im Text, `zuteilung`-Kommentar „Halt“; nichts Neues zuteilen.
   - Antwort auf einen offenen Checkpoint → [`checkpoint.md`](checkpoint.md) › *Antwort verarbeiten*.
   - Einwand zu einem Spec, Ticket-Schnitt oder Bericht → beim betroffenen Spec als Kommentar festhalten, der Lane per `zuteilung`-Kommentar weitergeben; ist es eine schwer umkehrbare Frage, als offene Entscheidung für den nächsten Checkpoint vormerken.
3. **Meldungen der Lanes:**
   - `entscheidung` → nach Doku und ADRs entscheiden und als Antwort-Kommentar (`<!-- fw-autopilot:zuteilung -->`) posten; geben Doku und ADRs nichts her, Pascal benachrichtigen (Push-Benachrichtigung, falls verfügbar) und die Frage als offen vormerken.
   - `bereiche` → mit den Bereichen der anderen laufenden Meilensteine vergleichen; überschneiden sie sich in einer Konfliktzone, Reihenfolge festlegen (wer zuerst mergt) oder die gemeinsame Änderung einer Lane zuteilen; als `zuteilung` posten.
   - `bericht` mit Stand „PR bereit“ → Schritt 5.
4. **Lanes versorgen**, solange `Status: läuft`: Für jede Lane ohne Meilenstein den nächsten aus ihrer Spalte in *Ablauf in Stufen* nehmen, der zum **freigegebenen Abschnitt** gehört. Zuteilen nur, wenn **R1** erfüllt ist: Spec mit Label `ready-for-agent` und jeder Anker der Blocker gemeldet (`anker`) oder der Blocker auf `main`. Basis-Branch festlegen: `main`, der Integrations-Branch des einzigen offenen Blockers, oder bei zwei offenen Blockern ein Merge beider (die Lane legt ihn an). In die Tabelle **Zuteilung** im Text schreiben und einen `zuteilung`-Kommentar posten. Ist R1 nicht erfüllt, in der Zuteilung „wartet auf <Anker>“ eintragen. Bei V1 (3 Lanes) oder einem ausgefallenen Rechner die Verteilung aus *Varianten* anwenden.
5. **Nach `main` mergen** für jeden PR, der bereit ist: **R2** prüfen (alle Blocker aus `plan.md` auf `main`), CI grün (`gh pr checks <pr>`), die Lane hat den letzten `main-zug` nachgezogen (Stand-Kommentar). Dann `gh pr merge <pr> --merge --delete-branch`, aber den Branch nicht löschen, solange ein anderer Meilenstein darauf aufsetzt (dann `--merge` ohne `--delete-branch`). Danach:
   - `main-zug`-Kommentar (Meilenstein, Commit, was die Lanes nachziehen müssen, z. B. Bindings neu erzeugen);
   - **KI-Testlauf** der neuen Aufträge des Meilensteins, falls er ein Werkzeug bringt oder die KI berührt ([`docs/agents/workflow.md`](../../../docs/agents/workflow.md) › *KI-Testaufträge*: nur Haiku 5.5, höchstens 5 USD, Key aus `~/fwt-tools/ai-key.txt` nur beim Start lesen, nie ausgeben); Ergebnis ins KI-Inventar über den nächsten Docs-Commit am Checkpoint, Kurzfassung als Kommentar;
   - Spec schließen, wenn der PR es nicht getan hat; die Lane in der Zuteilung frei melden.
6. **Spec-Vorlauf:** Für jeden Meilenstein des **nächsten** Abschnitts (Tabelle *Checkpoints*, Spalte *Spec-Paket*) ohne Spec den Skill `fw-spec` aufrufen, mit dem Checkpoint, an dem er freigegeben wird. Nur so viele gleichzeitig, wie Zeit bleibt; Schritte 2–5 gehen vor.
7. **Checkpoint fällig?** Ist jeder Meilenstein des laufenden Abschnitts, den kein späterer Abschnitt weiterführt, auf `main`: [`checkpoint.md`](checkpoint.md) › *Checkpoint ausrufen*.
8. **Text aktualisieren** (Abschnitt, Status, Zuteilung, Merges) und **warten**: Durchgang beenden. Die nächste Runde mit `ScheduleWakeup` planen (unter `/loop` und als Thread eines Desktop-Projekts gleich): 1200 s, solange Lanes bauen; 1800 s an einem Checkpoint oder bei „Halt“. Nie mit `sleep` warten. Als Thread zuletzt die kurze Antwort an den Coordinator (`autopilot.md` › *Zwei Arten zu starten*); einen Checkpoint immer mit „Für Pascal:“ und dem Link auf den `checkpoint`-Kommentar.

## Grenzen

- Du änderst keinen Code und keine Tickets einer Lane; du teilst zu, entscheidest und mergst nach `main`.
- `docs/plan.md` änderst nur du, und nur am Checkpoint in einem Docs-Commit (`checkpoint.md`).
- Abhängigkeiten aus `plan.md` werden nie übergangen: lieber wartet eine Lane, als dass R1 oder R2 bricht. Wird es eng, kürzt nur Pascal, und nur an Blättern (R6).
