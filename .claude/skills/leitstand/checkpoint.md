# Checkpoint

Wann: der letzte Meilenstein eines Abschnitts ist auf `main` (Tabelle *Checkpoints* in `docs/plan-woche.md`), oder Stufe 0 ist fertig (CP0).

## Checkpoint ausrufen

1. **Anhalten:** Im Text `Status: Checkpoint CP<n>`; keiner Lane einen Meilenstein des nächsten Abschnitts zuteilen. Was noch läuft und zum freigegebenen Paket gehört, läuft weiter.
2. **Tag:** `git fetch origin && git tag -a checkpoint-<n> origin/main -m "Checkpoint CP<n>: <Name>" && git push origin checkpoint-<n>`. Ab M17 zusätzlich den Installer des Tags bauen lassen (Release-Workflow) und verlinken.
3. **Docs-Commit auf `main`** (nur du): in `docs/plan.md` die Zeilen der Meilensteine des Abschnitts in der Übersicht (Status, Spec-Issue, PR), die Klasse im Diagramm (`done`), den Stand oben; im KI-Inventar die Testläufe des Abschnitts. Commit `docs: Stand nach Checkpoint CP<n>` im Worktree `~/fwt-tools/leitstand/wt` auf einem kurzen Branch `docs/checkpoint-<n>` von `origin/main`, PR, nach grüner CI mergen.
4. **Paket schreiben** als Kommentar `<!-- fw-autopilot:checkpoint CP<n> -->` nach der Vorlage unten. Inhalt aus den Berichten, Specs und Messungen; die Klickliste aus den „Fertig, wenn“ der Meilensteine des Abschnitts, in der Reihenfolge, in der Pascal sie in der App durchgehen kann.
5. **Pascal benachrichtigen** (Push-Benachrichtigung, falls verfügbar; sonst in deiner Antwort im Chat), mit Link auf den Kommentar.
6. Warten (Durchgang beenden, `ScheduleWakeup` 1800 s).

## Vorlage

```markdown
<!-- fw-autopilot:checkpoint CP<n> -->
# Checkpoint CP<n>: <Name>

**Testen:** Tag `checkpoint-<n>` (`git switch --detach checkpoint-<n>`, App bauen und starten) · Installer: <Link oder –>

## Fertig in diesem Abschnitt
| Meilenstein | PR | Bericht |
| --- | --- | --- |

## Entscheidungen, die gebaut wurden
- <Entscheidung> (M<x>, Spec #…, ADR …) – <warum>

## Klickliste
1. …

## Messung und KI-Testläufe
<Zahlen aus der Performance-Seite; Ergebnis und Kosten der Testläufe>

## Offen und bekannt
- …

## Zur Freigabe: Spec-Paket für Abschnitt <n+1>
- [ ] #<spec> M<x> <Titel> – Seams: …; Entscheidungen: … (Details im Spec unter „Zur Prüfung am CP<n>“)

## Deine Antwort
Je Punkt: **weiter** · **erst beheben: …** · **zurück: …** – und je Spec: **frei** oder **frei mit: …**.
```

## Antwort verarbeiten

1. **„erst beheben: …“** → Zwischenmeilenstein `M<x>.<n>` nach der Workflow-Regel für neue Verbesserungen (`docs/agents/workflow.md`): Zeile und Abschnitt in `docs/plan.md` (Docs-PR), Kante im Diagramm, GitHub-Milestone, Spec mit `fw-spec` (sofort freigegeben, weil Pascal ihn bestellt hat). Er gehört zum nächsten Abschnitt und wird **vor** den Meilensteinen zugeteilt, die davon abhängen.
2. **„zurück: …“** → die Meilensteine nennen, die auf der Entscheidung aufbauen (aus `plan.md` und den Ankern), und Pascal vor jeder Änderung bestätigen lassen. Dann wie 1, als Zwischenmeilenstein, der die Entscheidung ändert.
3. **„weiter“ mit Anmerkungen** → Nachträge nach der Workflow-Regel in den passenden offenen Meilenstein (Umfang in `plan.md`; hat er schon einen Spec, dort als datierter Nachtrag).
4. **Specs:** je Spec die Kästchen setzen, Änderungen übernehmen, Status `Freigabe: CP<n> am <Datum>`, Label `ready-for-human` → `ready-for-agent`. Ein Spec ohne Antwort bleibt gesperrt; die Lane, die ihn bräuchte, bekommt solange etwas anderes aus dem freigegebenen Teil oder wartet.
5. **Entscheidungen aus Stufe 0** (nur CP0): in `docs/plan-woche.md` eintragen (Docs-PR) und in den betroffenen Specs übernehmen.
6. **Freigeben:** Text `Status: läuft`, `Abschnitt: <n+1>`, `Freigegeben bis: CP<n+1>`; `zuteilung`-Kommentar „Abschnitt <n+1> frei“. Die Lanes laufen bei ihrem nächsten Durchgang an.

Fehlt eine Antwort auf einen Punkt, nachfragen statt annehmen. „weiter“ ohne weitere Angaben gilt für alle Punkte und alle Specs.
