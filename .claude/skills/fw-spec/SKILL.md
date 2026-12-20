---
name: fw-spec
description: Spec-Issue für einen Formwerk-Meilenstein im Autopilot schreiben (Kopie von /to-spec ohne Rückfrage; Seams und offene Entscheidungen gehen ins Spec-Paket des nächsten Checkpoints). Nutzen, wenn der Leitstand einen Spec für einen Meilenstein aus docs/plan.md braucht.
---

# fw-spec

Macht aus einem Meilenstein in [`docs/plan.md`](../../../docs/plan.md) ein **Spec-Issue** auf GitHub. Wie `/to-spec` von Matt Pocock, mit einem Unterschied: Seams und Entscheidungen werden nicht einzeln mit Pascal abgestimmt, sondern im Spec unter **„Zur Prüfung am CP<n>“** gesammelt; Pascal gibt sie am Checkpoint frei. Bis dahin trägt der Spec das Label `ready-for-human`, danach `ready-for-agent`.

Eingabe: Meilenstein-ID (z. B. `M24`) und Checkpoint (z. B. `CP1`), an dem der Spec freigegeben wird. Ablauf und Regeln des Autopilots: [`docs/agents/autopilot.md`](../../../docs/agents/autopilot.md); Reihenfolge, Anker und Checkpoints: [`docs/plan-woche.md`](../../../docs/plan-woche.md).

## Schritte

1. **Lesen.** Den Abschnitt des Meilensteins in `docs/plan.md` (Ziel, Umfang, Kernel anpassen, KI-Werkzeuge, Im Spec zu entscheiden, Nicht drin, Fertig, wenn, Doku), die verlinkte Doku unter `Documentation/`, `GLOSSARY.md`, die ADRs des Bereichs und die Regeln in `docs/plan.md` (*Werkzeug-Muster*, *KI-Werkzeuge je Werkzeug*, *Testaufträge je Werkzeug-Meilenstein*, Layout-Vertrag). Dann den Code des Bereichs auf dem neuesten Stand erkunden (`main` plus die Integrations-Branches der Blocker, falls sie noch nicht auf `main` sind); für breite Suchen ein Explore-Subagent. Fertig, wenn jede Zeile von „Fertig, wenn“ einer Stelle in Doku und Code zugeordnet ist.
2. **Seams.** Die Test-Seams nach [ADR 0001](../../../docs/adr/0001-teststrategie.md) wählen: bestehende vor neuen, die höchste mögliche, so wenige wie möglich. Jede Seam mit Vorbild-Test im Repo.
3. **Entscheidungen.** Alles, was `plan.md` unter „Im Spec zu entscheiden“ oder „Vorher entscheiden“ nennt, und jede weitere Wahl, die sich später schwer ändern lässt (Datenformat, Ordner- und Dateinamen, Feldnamen, Schnittstellen zu anderen Lanes): je Punkt Optionen, Vorschlag mit Begründung aus Doku und ADRs. Gibt Doku oder ADR die Antwort, ist es keine offene Entscheidung, sondern steht unter *Implementation Decisions*.
4. **Anker.** Aus der Tabelle *Erwartete Anker-Tickets* in `docs/plan-woche.md`: welche Anker dieser Meilenstein von seinen Blockern braucht (mit Ticketnummern, wenn es sie schon gibt) und welche er für spätere Meilensteine liefern muss.
5. **Schreiben und veröffentlichen** nach der Vorlage unten: `gh issue create` mit Label `ready-for-human`, GitHub-Milestone `<Meilenstein-ID>` (fehlt er: `gh api repos/{owner}/{repo}/milestones -f title=<ID>`). Fertig, wenn das Issue existiert und jede offene Entscheidung als Kästchen unter „Zur Prüfung“ steht.
6. **Melden.** Nummer und Titel an den Leitstand zurückgeben; er trägt den Spec ins Checkpoint-Paket ein. `docs/plan.md` ändert nur der Leitstand.

## Vorlage

```markdown
## Status

<Datum> · Freigabe: offen (CP<n>) · Tickets: noch nicht geschnitten

## Zur Prüfung am CP<n>

- [ ] Seams: <Seam> (Vorbild `<Test>`), …
- [ ] Entscheidung: <Frage> – Vorschlag <A>, weil <Grund>; Alternative <B>
- [ ] …

## Anker

- Braucht: M<x> #<n> <was> · …
- Liefert: <was> für M<y> (Ticket wird in fw-tickets markiert) · …

## Problem Statement
## Solution
## User Stories            (lang und nummeriert: „Als <Rolle> möchte ich <Funktion>, damit <Nutzen>“)
## Implementation Decisions (Module, Schnittstellen, Schema, Verträge – ohne Dateipfade und Code)
## Testing Decisions       (gute Tests prüfen äußeres Verhalten; welche Module; Vorbilder im Repo)
## Out of Scope            (aus „Nicht drin“ in plan.md)
## Further Notes           (Werkzeug-Muster, KI-Werkzeuge, Testaufträge, Demo `demo-m<x>` aus „Fertig, wenn“)
```

Begriffe aus `GLOSSARY.md`; Dateipfade und Code-Schnipsel nur, wenn ein Prototyp eine Entscheidung genauer festhält als Text.

## Freigabe am Checkpoint

Der Leitstand setzt nach der Antwort von Pascal die Kästchen, übernimmt Änderungen in den Spec, setzt `Freigabe: CP<n> am <Datum>` im Status und tauscht das Label auf `ready-for-agent`. Erst dann darf eine Lane den Meilenstein beginnen (R1).
