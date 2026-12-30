# Die KI liest direkt und schreibt über Befehle

> **Hinweis ([ADR 0017](0017-agent-doku-nicht-im-projektordner.md), [#403](https://github.com/ghostcrawler24/Formwerk/issues/403)):** `AGENTS.md` und `schema/` liegen nicht mehr im Projektordner; externe Agents bekommen sie nicht mehr aus dem Projekt. Die KI in Formwerk liest sie weiter mit `read_project_file` aus dem Programm.

> **Hinweis ([ADR 0021](0021-eigener-agent-loop-und-gedaechtnis-im-benutzerordner.md), [#488](https://github.com/ghostcrawler24/Formwerk/issues/488)):** Mit dem AI Harness (M23) wird der Patch vom Prototyp zum Schreibweg für Felder ohne eigenen Befehl, mit Vorschau, Undo Step und Provenance-Eintrag. Für alles andere bleibt es beim Schreiben über Befehle.

> **Stand ([#513](https://github.com/ghostcrawler24/Formwerk/issues/513)):** `propose_patch` ist in Approval und Full Access immer angeboten, der Debug-Schalter ist weg. Ein Patch ist ein Eintrag im AI Change Set neben den Befehlen; ein Feld, das ein Befehl abdeckt, lehnt Formwerk mit dem Namen des Befehls ab. Was unten zum Prototyp steht, beschreibt den Stand der Messung.

Die integrierte KI von Formwerk **liest direkt**: die Übersicht im Systemtext, die Bauteile mit `read_component`, die Dateien des Projekts mit `read_project_file` und die Typen, Befehle und Begriffe mit `describe_type`. Sie **schreibt über Befehle**: jede Änderung ist ein Eintrag von `propose_change`, eine Variante von `ProposedChange` mit denselben Eingabetypen wie die UI, geprüft vom Kernel ([ADR 0011](0011-befehls-beschreibung-im-kernel.md)), mit Vorschau, Annehmen und Ablehnen im Approval Mode, Undo Step und Provenance Log. Ein **Patch** an einer JSON-Datei (`propose_patch`, [#289](https://github.com/ghostcrawler24/Formwerk/issues/289)) bleibt ein **Vorschlag für Felder ohne eigenen Befehl** und wird kein zweiter allgemeiner Schreibweg. Gewählt, weil ein Befehl die Absicht trägt (eine Wand teilen ändert zwei Wände, ihre Verknüpfungen, die Öffnungen und `id-counters.json` in einem Schritt), weil der Kernel ihn vollständig prüft und weil Approval, Undo und Provenance an Befehlen hängen; ein Patch beschreibt dagegen nur Bytes einer Datei, und alles, was mit der Absicht zusammenhängt, müsste die KI selbst richtig machen. Die Zahlen bestätigen das: Mit Patches erreichte die KI 7 statt 9 von 10 Aufträgen, bei viermal so vielen Werkzeugaufrufen. Gefragt in der Spec von M3.8 ([#279](https://github.com/ghostcrawler24/Formwerk/issues/279), User Story 54), entschieden am 01.11.2026 mit den Läufen der Testaufträge ([#280](https://github.com/ghostcrawler24/Formwerk/issues/280), [#290](https://github.com/ghostcrawler24/Formwerk/issues/290)).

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

Gelaufen am 01.11.2026 mit `claude-sonnet-5-5`. Die Tabellen je Auftrag stehen im [KI-Inventar](../../Documentation/software-architektur/ki-inventar.md#lauf-nachher). Summe über die zehn gemeinsamen Aufträge; `beschreibungen-setzen` (#283) erreichte in allen drei Läufen „nachher“ sein Ziel.

| Lauf | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche | Kosten |
| --- | --- | --- | --- | --- | --- | --- |
| vorher, `heute` | 8 von 10 | 30 | 237 632 | 5 203 | 0 | 0,53 USD |
| nachher, `heute` | 9 von 10 | 17 | 231 367 | 5 225 | 0 | 0,52 USD |
| nachher, `lesen` | 9 von 10 | 21 | 268 941 | 4 694 | 0 | 0,59 USD |
| nachher, `patch` | 7 von 10 | 67 | 424 425 | 10 473 | 0 | 0,95 USD |

- **Lesen über die Übersicht trägt.** Die Kennwerte ersetzen die meisten `read_component`-Aufrufe (20 → 6). Die Tokens ein sinken trotz längerer Übersicht leicht, weil weniger Runden nötig sind. Eine kürzere Übersicht ist darum nicht nötig.
- **`read_project_file` und `describe_type` bleiben**, auch ohne messbaren Gewinn bei diesen Aufträgen (9 von 10 wie `heute`, 16 % mehr Tokens ein). Die Aufträge verlangen kaum Begriffe, Grenzen oder Regeln. Die Werkzeuge sind die einzige Quelle für die Doku, die auch `AGENTS.md` für externe Agents liefert.
- **Schreiben über Befehle.** Mit `propose_patch` griff die KI genau bei `wand-an-ecke` und `wand-teilen` zum Patch, scheiterte an beiden (38 bzw. 18 Werkzeugaufrufe) und brauchte 83 % mehr Tokens ein. Mit dem Befehl gelingen beide. Bei allen anderen Aufträgen wählte sie von sich aus `propose_change`.
- **`gesperrte-wand` ist nachher in allen Varianten verfehlt.** Mit den Höhen aus der Übersicht schlägt die KI einen Eintrag für alle Wände vor. AI Access blockiert ihn als Ganzes, und den Ersatz ohne die gesperrte Wand lehnt die Regel der Reparaturversuche ab. Die Regel anzupassen ist Sache des AI Harness. Den Schreibweg betrifft der Befund nicht.

## Considered Options

- **Nur über Befehle lesen und schreiben** (Stand nach M10): Die KI sieht Felder nur, wie `read_component` sie gibt, und Regeln, Begriffe und Beispiele gar nicht; was sie über Formwerk weiss, steht nur knapp im Schema von `propose_change`. Das ist der Lauf „vorher“.
- **Schreiben über Patches als allgemeiner Weg:** Die KI schreibt wie ein Agent am Code die Dateien selbst. Ein Befehl wie *Wand teilen* oder *Ecke verschieben* wird zu mehreren Patches über mehrere Dateien, deren Zusammenhang (Verknüpfungen in beiden Wänden, Öffnungen, die umziehen, Zähler, die nie sinken) die KI selbst wahren muss; Vorschau, Undo und Provenance gibt es im Prototyp nicht, und eine Datei anlegen oder löschen kann er nicht.
- **Für jedes Feld einen eigenen Befehl:** Felder ohne Befehl (heute gilt das z. B. für Felder einer Bauteilart ohne eigene Parameterliste) bekämen je einen Befehl. Das ist der saubere Weg auf Dauer, aber für Felder, die selten geändert werden, zu viel; bis dahin deckt der Patch als Vorschlag sie ab.

## Consequences

- `read_project_file` und `describe_type` bleiben in jedem Modus; `propose_change` bleibt der Schreibweg in Approval und Full Access, mit allem, was daran hängt (Vorschau, Annehmen und Ablehnen, AI Repair Attempt, Undo Step, Provenance Log).
- `propose_patch` blieb nach der Messung hinter einem Schalter im Debug-Build. Seit [#513](https://github.com/ghostcrawler24/Formwerk/issues/513) (AI Harness) ist es der Weg für Felder ohne eigenen Befehl, mit dem, was der Prototyp ausliess: Anwenden, Undo Step und Provenance-Eintrag; die Vorschau im Approval Mode mit altem und neuem Wert folgt mit [#514](https://github.com/ghostcrawler24/Formwerk/issues/514).
- Ein neuer Befehl des Kernels braucht weiterhin eine Variante von `ProposedChange` mit Beispiel ([#287](https://github.com/ghostcrawler24/Formwerk/issues/287)), damit die KI ihn hat.
- **Beschluss 02.11.2026:** An der KI wird ausserhalb des AI Harness nichts mehr geändert; weitere Verbesserungen der KI kommen mit dem Harness. Er ersetzt die heutige Struktur (Kontext und Übersicht, Werkzeuge, AI Change Set, Testaufträge und ihr Lauf). Was M10 und M3.8 gebaut haben, dient ihm nur noch als Referenz und zur Optimierung. Dieses ADR hält fest, was die Messung von M3.8 ergab, und ist für den Harness Referenz, keine Vorgabe.
- Die Folgerungen für den AI Harness stehen im [KI-Inventar](../../Documentation/software-architektur/ki-inventar.md#folgerungen-für-den-ai-harness).

## Ausnahmen in M5

Zwei Folgen von M5 gelten nicht als Änderung an der KI im Sinn des Beschlusses vom 02.11.2026, bestätigt vom Nutzer am 03.11.2026 ([#301](https://github.com/ghostcrawler24/Formwerk/issues/301)):

- **Generierte Doku folgt den Parameterlisten.** `ai/docs.rs` und das Golden `fixtures/agent-guide/AGENTS.md` beschreiben die Bauteilarten aus ihren Parameterlisten; kommt dort ein Feld dazu (z. B. der Umbau-Status, #319, oder die Felder der Decke), ändert sich die Doku mit, ohne dass jemand die KI anfasst. `AGENT_GUIDE_VERSION` bleibt in M5 bei 2.
- **Kennwerte einer Bauteilart sind Daten.** Was `key_values` eines Moduls liefert (bei der Decke Fläche netto und Volumen netto aus den Mengen, #318), steht in der Übersicht, weil das Modul es so ableitet; es ist kein neues Werkzeug, kein Systemtext und kein Testauftrag.

Neue Befehle des Kernels aus M5 (Decke anlegen, Umriss bearbeiten, Gefälle …) kommen dagegen nicht in `ProposedChange`; das bleibt Sache des AI Harness.

## Nachtrag M5.3 (29.12.2026): überholte Stellen zu M5

- **Befehle aus M5 stehen in `ProposedChange`.** Der letzte Satz von *Ausnahmen in M5* gilt nicht mehr. Seit der Regel *KI-Werkzeuge je Werkzeug* vom 22.11.2026 ([`plan.md`](../plan.md#regeln)) macht jeder Meilenstein sein Werkzeug auch für die KI nutzbar. M5.1 hat die Befehle nachgezogen: Decke anlegen, auch aus Wänden, mit Aussparung, Umriss und Gefälle ([#435](https://github.com/ghostcrawler24/Formwerk/issues/435), [#436](https://github.com/ghostcrawler24/Formwerk/issues/436)), Fenster und Tür anlegen und bearbeiten, Typen.
- **Was beim AI Harness (M23) bleibt**, ist die **Struktur** der KI: Schleife des Agents, Kontext und Übersicht, AI Change Set, Lauf der Testaufträge. Ein neuer Befehl, Kennwerte, Regeln und ein Testauftrag eines Werkzeugs gehören nicht dazu.
- **`AGENT_GUIDE_VERSION`** steht nicht mehr bei 2. Sie steigt mit jeder Änderung an dem, was `AGENTS.md` oder `schema/` sagen; `crates/application-orchestrator/tests/agent_guide.rs` hält den Text als Golden fest.
- **Entscheidung unverändert:** Die KI liest direkt und schreibt über Befehle.
