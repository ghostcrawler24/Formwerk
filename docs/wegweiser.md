# Wegweiser: Bauen mit Claude Code

Wie ein Meilenstein aus [`plan.md`](plan.md) zu Code auf `main` wird und welcher Skill dabei wann dran ist. Die Regeln für Branches, Commits und Tests stehen in [`agents/workflow.md`](agents/workflow.md); Claude hält sich automatisch daran.

## Der Ablauf pro Meilenstein

```text
/to-spec  →  /to-tickets  →  /implement-spec  →  PR nach main  →  /clear
 Spec-Issue    Tickets mit      baut alle Tickets
               Blocking-Kanten  (intern: /tdd, /code-review)
```

**Schritt 1–2 in einem Kontextfenster, dann `/clear`.** Spec und Tickets bauen aufeinander auf; das Bauen startet frisch.

| Schritt | Eingeben | Was passiert | Was du tust |
| --- | --- | --- | --- |
| **1. Spec** | `/to-spec Meilenstein M3 aus docs/plan.md` | Claude liest die verlinkte Doku und das Glossar, schlägt die Test-Seams vor und legt ein **Spec-Issue** auf GitHub an. Kein Interview, nur Zusammenfassung. | Seams bestätigen; Spec-Nummer in `plan.md` eintragen |
| **2. Tickets** | `/to-tickets` | Claude teilt den Spec in **Tracer-Bullet-Tickets**: jedes ein dünner, durchgehender Pfad mit eigenem Test, jedes mit seinen Blockern. | Aufteilung prüfen: zu grob, zu fein, Blocker richtig? Dann veröffentlicht Claude sie als Child-Issues. |
| **3. Bauen** | `/clear`, dann `/implement-spec #<Spec-Nummer>` | Claude legt den Meilenstein-Branch `m<x>-<slug>` an und baut die freien Tickets **parallel** in Subagents, jedes mit `/tdd` (Test zuerst, dann Code). Jedes Ticket landet als **ein Commit** auf dem Branch. Ist eines fertig, starten die Tickets, die darauf gewartet haben. Am Ende prüft `/code-review` den ganzen Branch gegen Spec und Standards. | Nichts, bis Claude fertig meldet; Rückfragen beantworten |
| **4. Abschluss** | „PR erstellen“ | PR vom Meilenstein-Branch nach `main`; nach grüner CI mergen. | Demo aus „Fertig, wenn“ in `plan.md` selbst durchklicken |

**Bringt der Meilenstein ein Werkzeug oder eine Bauteilart**, gelten zusätzlich die Regeln *Werkzeug-Muster*, *KI-Werkzeuge je Werkzeug* und *Testaufträge je Werkzeug-Meilenstein* aus [`plan.md`](plan.md#regeln): Die Tickets folgen der Checkliste in `agents/neues-werkzeug.md` (entsteht in M5.3), und am Ende von Schritt 3 führt Claude nur die neuen KI-Testaufträge gegen die echte API aus (nur Haiku 5.5, höchstens 5 USD, siehe [KI-Testaufträge](agents/workflow.md#ki-testaufträge)).

**Was als Nächstes dran ist,** steht in der Reihenfolge oben in [`plan.md`](plan.md#termine) (neu geplant am 23.11.2026, M9.3 zuerst).

## Autopilot: mehrere Meilensteine ohne Eintippen

Statt Schritt 1–4 für jeden Meilenstein von Hand: einmal `/loop /leitstand` und je Lane `/loop /lane <a…d>` starten. Der Leitstand schreibt die Specs (`fw-spec`), die Lanes schneiden und bauen die Tickets (`fw-tickets`, `fw-implement`), und an jedem **Checkpoint** hält der Lauf an, damit du den Stand testest und die Specs des nächsten Abschnitts freigibst. Für dich erklärt, mit Reihenfolge, Checkpoints und Varianten für einen oder mehrere Rechner: [`plan-woche.md`](plan-woche.md). Anleitung für die Agents: [`agents/autopilot.md`](agents/autopilot.md).

Der Handbetrieb unten bleibt für einzelne Meilensteine, Nacharbeit und Fixes.

## Die Skills im Einzelnen

| Skill | Wann | Wofür |
| --- | --- | --- |
| **`/to-spec`** | Am Anfang jedes Meilensteins | Macht aus Plan und Doku ein Spec-Issue: User Stories, Entscheidungen, Test-Seams, was nicht dazugehört |
| **`/to-tickets`** | Direkt nach `/to-spec`, im selben Fenster | Schneidet den Spec in Tickets mit Blocking-Kanten; daraus ergibt sich, was parallel geht |
| **`/implement-spec`** | Für einen ganzen Meilenstein | Baut alle Tickets eines Specs auf dem Meilenstein-Branch, parallel wo die Blocker es erlauben. **Der Normalfall.** |
| **`/implement`** | Für ein einzelnes Ticket | Baut nur `#<n>` im aktuellen Fenster. Für Nacharbeit, einzelne Fixes oder wenn ihr zu zweit an einem Meilenstein arbeitet und jeder sein Ticket nimmt |
| **`/tdd`** | Läuft in `/implement` und `/implement-spec` mit | Rot-Grün in kleinen Schritten: erst ein Test, der fehlschlägt, dann der Code, der ihn grün macht. Einzeln nutzen, wenn du ohne Ticket schnell ein Verhalten test-first bauen willst |
| **`/code-review`** | Läuft am Ende mit | Prüft den Branch auf zwei Achsen: Standards des Repos und das, was Spec und Tickets verlangen. Einzeln: `/code-review` mit Branch oder Commit als Startpunkt |
| **`/prototype`** | Bei P1 und P2 statt `/to-spec` | Wegwerf-Code, der **eine** Frage beantwortet (Lässt sich OpenCascade anbinden? Wie löst man Konflikte pro Bauteil?). Ergebnis ist ein ADR, der Code bleibt auf einem `prototype/`-Branch liegen |
| **`/diagnosing-bugs`** | Wenn etwas kaputt ist und der erste Blick nicht reicht | Baut erst einen Befehl, der auf genau diesem Fehler rot wird, dann der Fix mit Regressionstest |

## Zu zweit arbeiten

- **„Was ist als Nächstes dran?“** fragen. Claude zeigt die **Frontier**: welche Tickets und Meilensteine jetzt frei sind, welche **parallel** gehen und welche **warten**, und worauf.
- Ein Ticket gehört dem, dem es auf GitHub **zugewiesen** ist. Claude weist es beim Start automatisch zu und nimmt keine Tickets, die jemand anders hat.
- Zwei Meilensteine gleichzeitig: pro Meilenstein **eine eigene Session in einem eigenen Worktree**, damit sich die Branches nicht in die Quere kommen.
- Beim Wechsel auf einen anderen Meilenstein wechselt Claude selbst auf dessen Branch und legt offene Änderungen vorher beiseite.

## Kontext

- Zwischen Meilensteinen immer `/clear`. Alles Nötige steht in Spec, Tickets, Plan und Commits.
- Wird ein Fenster während Spec oder Tickets sehr lang, `/compact` statt `/clear`.
