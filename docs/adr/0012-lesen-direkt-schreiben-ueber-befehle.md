# Die KI liest direkt und schreibt über Befehle

**Status:** Vorgeschlagen – Zahlen ausstehend. Der Entscheid unten ist der erwartete; er gilt erst, wenn die Läufe „nachher“ ([#290](https://github.com/ghostcrawler24/Formwerk/issues/290)) gelaufen und ihre Zahlen unter [Zahlen](#zahlen) und im [KI-Inventar](../../Documentation/software-architektur/ki-inventar.md#lauf-nachher) eingetragen sind. Sprechen die Zahlen dagegen, entscheidet dieses ADR mit Grund anders.

Die integrierte KI von Formwerk **liest direkt**: die Übersicht im Systemtext, die Bauteile mit `read_component`, die Dateien des Projekts mit `read_project_file` und die Typen, Befehle und Begriffe mit `describe_type`. Sie **schreibt über Befehle**: jede Änderung ist ein Eintrag von `propose_change`, eine Variante von `ProposedChange` mit denselben Eingabetypen wie die UI, geprüft vom Kernel ([ADR 0011](0011-befehls-beschreibung-im-kernel.md)), mit Vorschau, Annehmen und Ablehnen im Approval Mode, Undo Step und Provenance Log. Ein **Patch** an einer JSON-Datei (`propose_patch`, [#289](https://github.com/ghostcrawler24/Formwerk/issues/289)) bleibt ein **Vorschlag für Felder ohne eigenen Befehl** und wird kein zweiter allgemeiner Schreibweg. Gewählt, weil ein Befehl die Absicht trägt (eine Wand teilen ändert zwei Wände, ihre Verknüpfungen, die Öffnungen und `id-counters.json` in einem Schritt), weil der Kernel ihn vollständig prüft und weil Approval, Undo und Provenance an Befehlen hängen; ein Patch beschreibt dagegen nur Bytes einer Datei, und alles, was mit der Absicht zusammenhängt, müsste die KI selbst richtig machen. Beschlossen in der Spec von M3.8 ([#279](https://github.com/ghostcrawler24/Formwerk/issues/279), User Story 54), gemessen mit den Testaufträgen ([#280](https://github.com/ghostcrawler24/Formwerk/issues/280), [#290](https://github.com/ghostcrawler24/Formwerk/issues/290)).

## Die Frage

Wie liest die KI das Projekt, und auf welchem Weg schreibt sie? Zur Wahl stehen beim Lesen die Werkzeuge nach M10 (`overview`, `read_component`, `select_by_criteria`) oder dazu die Dateien und die Doku direkt (`read_project_file`, `describe_type`); beim Schreiben die Befehle von `propose_change` oder Patches an den Dateien („Schreiben wie Code“, so wie ein Agent ausserhalb von Formwerk mit `AGENTS.md` arbeitet). Die Antwort legt fest, worauf der AI Harness aufbaut.

## Varianten des Laufs

Die Testaufträge (`fixtures/ai-tasks/`, Lauf gegen Claude in `crates/ai-tasks/tests/claude.rs`, Tests ohne Netz in `crates/application-orchestrator/tests/ai_tasks.rs`) laufen mit demselben Modell (`claude-sonnet-5-5`, höchstens 5 USD je Lauf, überschreibbar mit `FORMWERK_AI_TASKS_BUDGET_USD`) in drei Varianten. Nach M3.8 gelten in allen dreien die reichere Übersicht (Beschreibung und Kennwerte je Bauteil, [#284](https://github.com/ghostcrawler24/Formwerk/issues/284)) und das Feld `description` ([#283](https://github.com/ghostcrawler24/Formwerk/issues/283)); der Systemtext nennt nur die Werkzeuge, die die Variante anbietet.

**Die Beschränkung der Werkzeuge ist Teil der Messung.** Der Orchestrator selbst bietet in einer Variante nur deren Werkzeuge an (`Orchestrator::set_ai_tool_limit`), und sein Systemtext nennt die Lese-Werkzeuge von M3.8 (`read_project_file`, `describe_type`) nur, wenn sie angeboten sind ([#290](https://github.com/ghostcrawler24/Formwerk/issues/290)). Ein Filter nur im Lauf hätte der KI in `heute` und `patch` Sätze zu Werkzeugen gezeigt, die sie nicht hat, und `heute` wäre nicht mehr mit dem Lauf „vorher“ vergleichbar. Die Beschränkung gibt es nur für diesen Lauf: Die App setzt sie nie, dort bekommt die KI in jedem Modus alle Werkzeuge des Modus, und der Systemtext nennt alle. Ein Test ohne Netz (`each_variant_offers_its_tools_and_the_system_text_names_only_those`) hält jede Variante bei ihren Werkzeugen und ihrem Systemtext.

| Variante | Werkzeuge | Misst |
| --- | --- | --- |
| `heute` | `overview`, `read_component`, `select_by_criteria`, `propose_change` | was der reichere Kontext allein bringt, im Vergleich mit dem Lauf „vorher“ |
| `lesen` | wie `heute`, dazu `read_project_file` und `describe_type` | ob direktes Lesen von Dateien, Feldern, Regeln und Beispielen Fehler und Reparaturversuche spart |
| `patch` | wie `heute`, dazu `propose_patch` (Patch-Prototyp an) | ob die KI mit Patches öfter, billiger oder sicherer ans Ziel kommt als mit Befehlen |

## Zahlen

Ausstehend. Die Tabellen je Auftrag und Variante stehen im [KI-Inventar](../../Documentation/software-architektur/ki-inventar.md#lauf-nachher); hier kommt die Summe je Lauf hin (aus `summary` in `target/ai-tasks/<Variante>.json`), sobald der Nutzer gelaufen ist. Der Lauf „vorher“ hat die zehn Aufträge von #280, die Läufe „nachher“ dazu `beschreibungen-setzen` (#283); verglichen wird über die zehn gemeinsamen, `beschreibungen-setzen` steht für sich.

| Lauf | Datum | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| vorher, `heute` | ausstehend | ausstehend | ausstehend | ausstehend | ausstehend | ausstehend |
| nachher, `heute` | ausstehend | ausstehend | ausstehend | ausstehend | ausstehend | ausstehend |
| nachher, `lesen` | ausstehend | ausstehend | ausstehend | ausstehend | ausstehend | ausstehend |
| nachher, `patch` | ausstehend | ausstehend | ausstehend | ausstehend | ausstehend | ausstehend |

Danach steht hier die Begründung mit den Zahlen: was `lesen` gegenüber `heute` gewinnt, wo `patch` besser oder schlechter ist (vor allem bei `beschreibungen-setzen` und `gesperrte-wand`), und ob die Tokens ein durch die Kennwerte so gestiegen sind, dass die eingesparten `read_component`-Aufrufe es nicht ausgleichen. Ist das so, hält dieses ADR eine kürzere Übersicht fest (z. B. Kennwerte nur für Wände oder nur auf Nachfrage über `overview`).

## Considered Options

- **Nur über Befehle lesen und schreiben** (Stand nach M10): Die KI sieht Felder nur, wie `read_component` sie gibt, und Regeln, Begriffe und Beispiele gar nicht; was sie über Formwerk weiss, steht nur knapp im Schema von `propose_change`. Das ist der Lauf „vorher“.
- **Schreiben über Patches als allgemeiner Weg:** Die KI schreibt wie ein Agent am Code die Dateien selbst. Ein Befehl wie *Wand teilen* oder *Ecke verschieben* wird zu mehreren Patches über mehrere Dateien, deren Zusammenhang (Verknüpfungen in beiden Wänden, Öffnungen, die umziehen, Zähler, die nie sinken) die KI selbst wahren muss; Vorschau, Undo und Provenance gibt es im Prototyp nicht, und eine Datei anlegen oder löschen kann er nicht.
- **Für jedes Feld einen eigenen Befehl:** Felder ohne Befehl (heute gilt das z. B. für Felder einer Bauteilart ohne eigene Parameterliste) bekämen je einen Befehl. Das ist der saubere Weg auf Dauer, aber für Felder, die selten geändert werden, zu viel; bis dahin deckt der Patch als Vorschlag sie ab.

## Consequences

- `read_project_file` und `describe_type` bleiben in jedem Modus; `propose_change` bleibt der Schreibweg in Approval und Full Access, mit allem, was daran hängt (Vorschau, Annehmen und Ablehnen, AI Repair Attempt, Undo Step, Provenance Log).
- `propose_patch` bleibt hinter dem Schalter (`Orchestrator::set_ai_patch_prototype`, nur im Debug-Build). Wird er ein Weg für Felder ohne eigenen Befehl, braucht er, was der Prototyp ausliess: Vorschau im Approval Mode, Anwenden, Undo Step und Provenance-Eintrag ([#279](https://github.com/ghostcrawler24/Formwerk/issues/279), *Out of Scope*). Das ist Sache des AI Harness.
- Ein neuer Befehl des Kernels braucht weiterhin eine Variante von `ProposedChange` mit Beispiel ([#287](https://github.com/ghostcrawler24/Formwerk/issues/287)), damit die KI ihn hat.
- Die Folgerungen für den AI Harness stehen im [KI-Inventar](../../Documentation/software-architektur/ki-inventar.md#folgerungen-für-den-ai-harness).
