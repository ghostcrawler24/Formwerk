---
name: fw-tickets
description: Freigegebenen Formwerk-Spec im Autopilot in Tracer-Bullet-Tickets mit Blocking-Kanten, Ankern und Bereichen schneiden und auf GitHub veröffentlichen (Kopie von /to-tickets ohne Quiz). Nutzen, wenn eine Lane einen zugeteilten Meilenstein beginnt.
---

# fw-tickets

Schneidet einen **freigegebenen** Spec (Label `ready-for-agent`) in Tickets und veröffentlicht sie. Wie `/to-tickets` von Matt Pocock, mit drei Unterschieden: kein Quiz mit Pascal (der Schnitt gilt sofort, Einwände kommen über das Lagebild), **Anker** und **Bereiche** werden markiert, und der Schnitt wird gegen den Code geprüft, den es **jetzt** auf dem Integrations-Branch gibt.

Eingabe: Spec-Nummer und Integrations-Branch der Lane. Protokoll und Vorlagen: [`docs/agents/autopilot.md`](../../../docs/agents/autopilot.md).

## Schritte

1. **Lesen.** Spec mit Kommentaren (`gh issue view <spec> --json title,body,comments`), die Berichte der Blocker im Lagebild, den Code auf dem Integrations-Branch. Gelegenheiten zum Vorbereiten suchen: „erst die Änderung einfach machen, dann die einfache Änderung“.
2. **Schneiden** in **Tracer Bullets**:
   - Jedes Ticket ist ein schmaler, aber **vollständiger** Pfad durch alle Schichten (Kernel, Orchestrator, Tauri, UI, Tests), für sich prüfbar und in einem frischen Kontextfenster baubar. Vorbereitendes Umbauen zuerst.
   - Jedes Ticket nennt die Tickets, die es **blockieren**; ohne Blocker startet es sofort. Nur echte Abhängigkeiten, damit die Frontier breit bleibt.
   - **Breiter Umbau** (eine mechanische Änderung über viele Stellen) als *expand–contract*: erst die neue Form neben der alten, dann die Aufrufer in Paketen (je Crate oder Ordner, je ein Ticket), zuletzt die alte Form entfernen.
   - Tickets, die dieselbe Datei in einer Konfliktzone ändern, hängen aneinander statt parallel zu laufen.
   - Ein Ticket **„Fertig, wenn: Demo und volle Suiten“** am Ende, blockiert von allen anderen.
3. **Anker markieren.** Für jeden Anker aus dem Abschnitt *Anker › Liefert* des Specs das Ticket, das ihn liefert, mit der Zeile `Anker für M<y>: <was>`. Liegt ein Anker quer über mehrere Tickets, das letzte davon markieren. Anker-Tickets so früh wie möglich in die Frontier legen.
4. **Prüfen** gegen diese Liste, dann veröffentlichen: jede User Story und jede Zeile von „Fertig, wenn“ ist einem Ticket zugeordnet; jedes Ticket hat mindestens einen Test an einer Seam des Specs (Ausnahme nach `docs/agents/workflow.md`: reine CI- oder Doku-Tickets); bei Werkzeug-Meilensteinen deckt die Checkliste `docs/agents/neues-werkzeug.md` (ab M5.3) alle Teile ab, einschließlich Testauftrag in `fixtures/ai-tasks/tasks.json`.
5. **Veröffentlichen** in der Reihenfolge der Abhängigkeiten (Blocker zuerst), nach der Vorlage unten: `gh issue create --label ready-for-agent --milestone <ID>`, als Sub-Issue des Specs (`gh issue edit <spec> --add-sub-issue <n>`), Blocking als native Kante (`docs/agents/issue-tracker.md` › *Blocking*). Den Spec nicht schließen.
6. **Nachtragen.** Im Spec den Status ergänzen (Tabelle der Tickets mit Zustand, `Tickets: geschnitten am <Datum>`). Im Lagebild die **Bereichs-Meldung** posten (Crates und Ordner, berührte Konfliktzonen, Anker-Tickets). Fertig, wenn alle Tickets mit Kanten veröffentlicht sind und die Meldung steht.

## Vorlage

```markdown
## Parent

#<spec>

## What to build

<Verhalten aus Sicht des Nutzers, Ende zu Ende – keine Liste nach Schichten>

## Acceptance criteria

- [ ] …
- [ ] Test an Seam <…> geht ohne die Änderung rot, mit ihr grün

## Bereiche

<Crates/Ordner; Konfliktzonen, falls berührt>

Anker für M<y>: <was>          (nur bei Anker-Tickets)
```

Begriffe aus `GLOSSARY.md`; keine Dateipfade außer in *Bereiche*.
