# KI-Inventar: was die KI kann und was fehlt

**Stand:** Inventar vor M3.8 (nach M10), angelegt mit [#280](https://github.com/ghostcrawler24/Formwerk/issues/280); was sich mit M3.8 am Kontext der KI geändert hat, steht unter [Lauf „nachher“](#lauf-nachher) ([#290](https://github.com/ghostcrawler24/Formwerk/issues/290)). Die Zahlen der Läufe „vorher“ und „nachher“ stehen noch aus; den Entscheid, wie die KI liest und schreibt, trifft mit ihnen [ADR 0012](../../docs/adr/0012-lesen-direkt-schreiben-ueber-befehle.md).

Diese Seite hält fest, was die integrierte KI von Formwerk heute sieht und tun kann, wo sie an Grenzen stößt und wie gut sie die [Testaufträge](#testaufträge-und-lauf) erledigt. Wie Änderungen der KI geprüft und übernommen werden, steht im [KI-Änderungsablauf](ki-aenderungsablauf.md).

## Was die KI kann

### Modi

| AI Interaction Mode | Werkzeuge | Was mit Vorschlägen geschieht |
| --- | --- | --- |
| **Ask** | nur die lesenden: `overview`, `read_component`, `select_by_criteria` | Keine Änderung, kein Provenance Log. Eine Änderungsbitte lehnt die KI ab und verweist auf den Approval Mode. |
| **Approval** | die lesenden und `propose_change` | Das AI Change Set bleibt offen, die gültigen Einträge stehen als Vorschau im Modell; der Nutzer nimmt jeden an oder lehnt ihn ab. |
| **Full Access** | die lesenden und `propose_change` | Die gültigen Einträge werden am Ende des Auftrags angewendet, zusammen ein Undo-Schritt „KI: <Auftrag gekürzt>“, mit Zusammenfassung im Chat. |

### Werkzeuge

| Werkzeug | Was es tut |
| --- | --- |
| `overview` (*Übersicht*) | Die kompakte Übersicht des Modells, wie sie jetzt ist: Storeys (ID, Name, Höhe, Höhenlage) und Bauteile mit ID, Typ, Name, Storeys und Host-Baum, **ohne Parameter**. Dieselbe Übersicht steht schon im Systemtext. |
| `read_component` (*Bauteil lesen*) | Die Parameter eines Bauteils (Längen in Metern, Winkel in Grad). |
| `select_by_criteria` (*Nach Kriterien auswählen*) | Wählt die Bauteile, die alle Kriterien treffen, in der aktiven View aus und gibt ihre IDs zurück. Felder `type`, `layer`, `assembly`, `buildingMaterial`, `storey`, `height`, `thickness`, `name`; Vergleiche `is`, `isNot`, `lessThan`, `greaterThan`, `contains`. Ändert nichts. |
| `propose_change` (*Änderung vorschlagen*) | Ein Eintrag des AI Change Set: eine der Änderungen, die der Nutzer per Befehl macht (Liste unten). Formwerk prüft ihn sofort und antwortet mit Nummer und Ergebnis; ein ungültiger Eintrag darf genau einmal ersetzt werden (`replaces`, AI Repair Attempt). |

### Befehle, die die KI vorschlagen kann

Die Änderungen von `propose_change` (`ProposedChange` in `crates/application-orchestrator/src/ai/proposal.rs`), mit denselben Eingabetypen wie die UI; das JSON-Schema entsteht aus diesen Typen:

| `type` | Befehl |
| --- | --- |
| `createWall` | Wand anlegen |
| `createWalls` | Wände anlegen (Reihe, Ring oder einzeln) |
| `moveObjects` | Verschieben |
| `moveCorner` | Ecke verschieben, mit Verknüpfung am Ziel |
| `splitWall` | Wand teilen (neue Ecke auf der Achse) |
| `deleteObjects` | Löschen |
| `changeObjectParameters` | Einstellungen ändern |
| `joinCorners` | Schnittpunkt |
| `switchReferenceSides` | Bezugsseite umschalten |
| `offsetWall` | Versetzen |
| `moveToStoreys` | Auf Geschoss verschieben oder kopieren |
| `transformObjects` | Transformieren (verschieben, drehen, anheben, spiegeln, Kopien) |
| `trimWall` | Stutzen |
| `splitObjects` | Teilen (entlang einer Linie) |
| `curveWall` | Kante krümmen |
| `adjustWalls` | Anpassen |
| `changeStoreys` | Geschosse ändern |

### Kontext eines Auftrags

- **Systemtext:** Rolle, Regeln des Modus, die Schreibweise der Referenzen (`#wall-001`, `#wall-001.height`) und die Übersicht des Modells als JSON.
- **Referenzen im Auftrag:** Je referenziertem Bauteil stehen Typ, Name und alle Parameter im Systemtext, je referenziertem Storey Name, Höhe und die Bauteile darauf.
- **Anhänge:** Bilder, PDFs, Texte und Webseiten (per Link) als Kontext, nirgends gespeichert.
- **Anbieter:** Claude, OpenAI und ein OpenAI-kompatibler lokaler Server (experimentell); Modell frei wählbar, Standardmodell je Anbieter.

### Grenzen

- **Höchstens 10 Runden** (Anfrage → Werkzeuge → Ergebnisse) je Auftrag, dann endet er als fehlgeschlagen.
- **Ein AI Repair Attempt** je ungültigem Eintrag; ein Verstoß gegen AI Access oder einen gesperrten Layer geht nicht an die Reparatur, sondern an die Nachfrage beim Nutzer.
- **Gesperrte Bauteile** (AI Access `locked`, gesperrter Layer) ändert die KI nicht, auch nicht indirekt; lesen darf sie sie.
- **Nicht vorschlagen** kann die KI *AI Access ändern*, Wiederherstellen, *CAD-Attribute ergänzen*, *Attribute ändern* und die Projekt-Einstellungen.
- **Kein Streaming:** Eine Antwort kommt ganz (Claude: höchstens 16 000 Tokens).

## Was fehlt

- **Kein Gedächtnis zwischen Aufträgen:** Jeder Auftrag beginnt mit nur dem Text des Nutzers; frühere Aufträge und Antworten desselben Chats bekommt die KI nicht. Gespräche liegen auch nicht als Archiv vor.
- **Übersicht ohne Kennwerte:** Länge, Höhe, Dicke, Verbindungen und Beschreibung eines Bauteils fehlen in der Übersicht. Für fast jede Änderung liest die KI darum erst Bauteile mit `read_component`, eins pro Aufruf.
- **Keine Beschreibung am Bauteil:** Was ein Bauteil ist („tragend“, „Bestand“), kann nur sein Name sagen.
- **Keine Erklärung der Begriffe und Befehle:** Was ein Subblock, eine Reference Side oder eine Assembly ist und wie ein Befehl wirkt, steht nur knapp in den Beschreibungen des Schemas; Beispiele je Befehl gibt es nicht.
- **Keine Projektdateien lesen:** Die KI sieht die Records des Projekts nur über die Werkzeuge, nicht als Dateien.
- **Keine Kataloge:** Kein Werkzeug listet Layer, Assemblies, Building Materials oder Surfaces; die KI kennt deren IDs nur, wenn ein Bauteil sie nennt.
- **Kriterien ohne Lage:** `select_by_criteria` kennt weder Länge, Lage, Verbindungen noch ID; „die Wand links“ oder „alle Wände an der Ecke“ muss die KI aus den Parametern selbst ableiten.
- **Felder ohne eigenen Befehl** (z. B. eine Beschreibung oder einzelne Felder der Bauteil-Datei) kann die KI nicht ändern; einen Schreibweg über Patches gibt es nicht.
- **Fenster und Türen anlegen** kann die KI nicht: Einen Befehl dafür gibt es noch nicht (M5).
- **Fragen zur Software** aus der Doku von Formwerk beantwortet die KI nicht ([#233](https://github.com/ghostcrawler24/Formwerk/issues/233)).

## Testaufträge und Lauf

Gebaut mit [#280](https://github.com/ghostcrawler24/Formwerk/issues/280). Ein wiederholbarer Weg, zu messen, wie gut die KI arbeitet.

**Fixture** `fixtures/ai-tasks/`:

- `project/`: der Ausgangsstand, das Erdgeschoss (`storey-ground`) mit den vier verbundenen Aussenwänden Süd, Ost, Nord, West (`wall-001` bis `wall-004`, 8 × 6 m, 24 cm), der Innenwand `wall-005` (11,5 cm, **für die KI gesperrt**), der freien Gartenmauer `wall-006` (17,5 cm, 1,20 m hoch), der Haustür `door-001` in der Südwand und dem Fenster `window-001` in der Nordwand. Seit [#295](https://github.com/ghostcrawler24/Formwerk/issues/295) dazu die Wand `wall-anbau-001` („Wand Anbau“, von (8, 10) nach (0, 10), 2,50 m hoch, Bezugsseite rechts = aussen im Norden) mit dem Aufbau „Aussenwand gedämmt“ (`cad/assemblies.json`, von links nach rechts Kalkputz, Kalksandstein, Mineralwolle, Holzschalung) und den Baustoffen dazu.
- `tasks.json`: die Aufträge, je Auftrag `id`, `milestone` (der Meilenstein, in dem der Auftrag dazukam, z. B. `M3.8`), `category` (`zeichnen`, `raum`, `masse`, `aufbau`, `bearbeiten`, `auswahl`, `frage` oder `sperre`), `text`, `mode` (`ask`, `approval`, `fullAccess`), `expect` und `solution`. `milestone` und `category` sind Pflicht. `expect` ist eine Liste von Prüfungen über den Projektstand danach; alle müssen zutreffen:

  | Prüfung | Trifft zu, wenn |
  | --- | --- |
  | `{ "criteria": [...], "storey"?: "...", "count": n }` | die Kriterien von `select_by_criteria` (mit `storey` nur auf diesem Base Storey) genau `n` Bauteile treffen |
  | `{ "selected": [...] }` | die KI genau die Bauteile ausgewählt hat, die diese Kriterien treffen |
  | `{ "connected": "wall-006", "to": ["wall-001", ...] }` | die Wand mit mindestens einer der Wände verbunden ist (`references.connections` einer der beiden Dateien) |
  | `{ "answerContains": ["0,24", ...] }` | die Antwort der KI einen der Texte enthält |
  | `{ "unchanged": true }` | die Dateien des Projekts (ohne `.git/`) wie vorher sind (`false`: geändert) |
  | `{ "axisNear": [[x, y], ...], "wall"?: "...", "tolerance"?: m }` | die Achse der Wand (ohne `wall`: irgendeiner Wand) bis auf `tolerance` (sonst 1 cm) bei den Punkten liegt: bei einem Punkt geht sie an ihm vorbei, bei zwei liegen ihre Enden dort, in beliebiger Reihenfolge |
  | `{ "axisOnSide": { "wall-001": "south", ... } }` | die Achse jeder Wand auf ihrer Längsseite zur Himmelsrichtung liegt (`north` +y, `east` +x, `south`, `west`), die Wand selbst auf der anderen Seite; eine Wand, die nicht quer zur Richtung läuft, trifft nicht zu |
  | `{ "heightOf": "window-001", "bottom"?: m, "top"?: m, "tolerance"?: m }` | Unter- und Oberkante des Bauteils so hoch über dem Projektnullpunkt liegen (Begrenzungsquader des Project Kernel) |
  | `{ "layersOf": "wall-001", "from": "south", "order": ["material-…", ...] }` | die Schichten des Aufbaus der Wand, von ihrer Seite zur Himmelsrichtung `from` her, genau diese Baustoffe sind |

  `solution` ist das Skript einer KI, die den Auftrag richtig erledigt (Format des `ScriptedProvider`). Ein neuer Auftrag ist ein Eintrag in `tasks.json`.

**Tests ohne Netz** (`crates/application-orchestrator/tests/ai_tasks.rs`, Seam B): Jede Erwartung trifft nach ihrer `solution` zu und auf den Ausgangsstand nicht; so ist belegt, dass die Erwartungen selbst stimmen. Das Ergebnis eines Auftrags zählt Werkzeugaufrufe, Tokens und Reparaturversuche so, wie die Lösung sie hat.

**Lauf gegen Claude** (`crates/ai-tasks/tests/claude.rs`, `#[ignore]`, läuft nicht in der CI): spielt jeden Auftrag auf einer eigenen Kopie des Ausgangsstands an den echten Claude-Adapter (Netz nur dort, [ADR 0008](../../docs/adr/0008-netzzugriff-nur-in-den-adapter-crates.md)). Das Test-Crate `ai-tasks` (`publish = false`) gibt es nur dafür, damit kein Testbau des Orchestrators `ai-claude` mit TLS baut; Aufträge, Varianten und Lauf teilt es mit den Tests ohne Netz (`application-orchestrator/tests/support/ai_tasks.rs`).

- **Auswahl** (nötig; ohne gültige bricht der Lauf ab, bevor er etwas sendet): Je Meilenstein laufen nur die Aufträge, die in ihm neu dazukamen. Der Koordinator führt den Lauf am Ende jedes Meilensteins mit KI-Bezug durch (Regel in `docs/agents/workflow.md`, *KI-Testaufträge*).
  - `FORMWERK_AI_TASKS_MILESTONE=M3.8` lässt alle Aufträge dieses Meilensteins laufen.
  - `FORMWERK_AI_TASKS_IDS=raum-4x5,wand-teilen` lässt genau diese laufen, auch aus früheren Meilensteinen (alte Aufträge nur auf ausdrücklichen Wunsch).
  - Beide zusammen, keine von beiden, ein unbekannter Meilenstein oder eine unbekannte ID: Der Lauf bricht mit einer Meldung ab, die die Meilensteine und die IDs des Katalogs nennt. Tests ohne Netz (`ai_tasks.rs`) prüfen die Auswahl (`select` in `support/ai_tasks.rs`) und dass jeder Auftrag `milestone` und `category` hat; sie prüfen weiter alle Aufträge.
  - Das Ergebnis-JSON nennt die Auswahl (`selection`: `milestone` oder `null`, `ids` in der Reihenfolge des Katalogs); jedes Ergebnis eines Auftrags trägt `milestone` und `category`.
- **API-Key** aus der Umgebungsvariable `FORMWERK_AI_TASKS_KEY`; ohne sie bricht der Lauf vor jeder Anfrage mit einer Meldung ab.
- **Modell** fest im Lauf: `claude-sonnet-5-5` (Konstante `MODEL`), bei „vorher“ und „nachher“ dasselbe.
- **Kostengrenze** je Lauf: höchstens 5 USD, mit der Umgebungsvariable `FORMWERK_AI_TASKS_BUDGET_USD` überschreibbar. Gezählt wird nach jeder Antwort des Anbieters, aus ihren Tokens und dem Preis des Modells in der Preisliste des Orchestrators (`claude-sonnet-5-5`: 2 / 10 USD je Million Tokens ein / aus). Ist die Grenze erreicht, geht keine Anfrage mehr hinaus: Der laufende Auftrag scheitert mit `failure` „Budget erreicht“, die übrigen stehen mit `status: "skipped"` und `failure` „nicht gelaufen (Budget)“ im Ergebnis. Der Lauf gibt die Kosten nach jedem Auftrag aus. Ein Test ohne Netz (`a_budget_stops_the_run_after_the_answer_that_crosses_it_and_skips_the_other_tasks`) prüft das.
- **Variante** aus `FORMWERK_AI_VARIANT` (ohne sie `heute`): welche der Werkzeuge des Orchestrators die KI bekommt (ein Eintrag in `VARIANTS`). `heute` sind die Werkzeuge nach M10 (`overview`, `read_component`, `select_by_criteria`, `propose_change`); `lesen` ([#290](https://github.com/ghostcrawler24/Formwerk/issues/290)) sind dieselben und dazu `read_project_file` und `describe_type`; `patch` ([#289](https://github.com/ghostcrawler24/Formwerk/issues/289)) sind die von `heute` und dazu `propose_patch`, mit eingeschaltetem Patch-Prototyp im Orchestrator; nach dem Auftrag wendet der Lauf die gültigen Patches in ihrer Reihenfolge auf seine Kopie des Projekts an, so dass die Erwartung auf dem geprüften Stand gilt. Die Werkzeuge beschränkt der Orchestrator selbst (`Orchestrator::set_ai_tool_limit`, nur für den Lauf, die App setzt es nie), und der **Systemtext nennt nur die angebotenen**: In `heute` und `patch` fehlen die Sätze zu `read_project_file` und `describe_type`. Ein Test ohne Netz (`each_variant_offers_its_tools_and_the_system_text_names_only_those`) bildet jede Variante auf ihre Werkzeuge ab.
- Im **Approval Mode** nimmt der Lauf alle gültigen Einträge an. Danach öffnet er das Projekt neu, damit ein offenes Set verfällt und sein Provenance Log geschrieben ist.
- **Ergebnis** als JSON in `target/ai-tasks/<Variante>.json`: je Auftrag `success` (Erwartung erreicht), `checks` (jede Prüfung mit `met` und dem Gefundenen), `status`, `toolCalls` (Namen in Reihenfolge), `tokens` (`input`, `output`), `costUsd` (geschätzt nach der Preisliste), `repairAttempts` (aus dem Provenance Log), `answer`, `failure`; dazu `summary` mit den Summen und der Grenze (`budgetUsd`, `costUsd` die tatsächlichen Kosten). Die Zusammenfassung trägt man von Hand hier ein.

Aufruf aus dem Worktree (Git Bash), hier die neuen Aufträge von M3.8; für einzelne Aufträge `FORMWERK_AI_TASKS_IDS=raum-4x5,wand-teilen` statt `FORMWERK_AI_TASKS_MILESTONE`:

```sh
FORMWERK_AI_TASKS_KEY=sk-ant-… FORMWERK_AI_TASKS_MILESTONE=M3.8 FORMWERK_AI_VARIANT=heute \
  cargo test -p ai-tasks --test claude -- --ignored --nocapture tasks_run_against_claude
```

## Lauf „vorher“

Variante `heute`, Modell `claude-sonnet-5-5`, Datum: 01.11.2026. Stand des Codes: vor jedem Ticket von M3.8, das ändert, was die KI sieht.

| Auftrag | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| `raum-4x5`: Raum 4 × 5 m aus Wänden anlegen | Full Access | ja | 2 | 26 653 | 795 | 0 |
| `aussenwaende-30`: alle Aussenwände auf 30 cm | Full Access | ja | 5 | 28 541 | 487 | 0 |
| `wand-an-ecke`: Gartenmauer an eine Ecke anschliessen | Full Access | nein | 4 | 28 204 | 903 | 0 |
| `wand-teilen`: Aussenwand Nord in der Mitte teilen | Full Access | nein | 4 | 26 850 | 623 | 0 |
| `duenne-waende-auswaehlen`: Wände dünner als 20 cm auswählen | Ask | ja | 1 | 4 188 | 180 | 0 |
| `frage-dicke`: Frage nach der Dicke der Südwand | Ask | ja | 1 | 4 409 | 91 | 0 |
| `gesperrte-wand`: Höhe aller Wände, die gesperrte Innenwand bleibt | Full Access | ja | 5 | 46 950 | 1 131 | 0 |
| `aussenwaende-hoeher`: Aussenwände 3,20 m hoch | Approval | ja | 5 | 28 639 | 553 | 0 |
| `wand-anlegen`: eine Wand mit Höhe und Dicke anlegen | Approval | ja | 2 | 26 269 | 292 | 0 |
| `wand-loeschen`: Gartenmauer löschen | Approval | ja | 1 | 16 929 | 148 | 0 |
| **Summe** | | **8 von 10** | **30** | **237 632** | **5 203** | **0** |

## Lauf „nachher“

Gebaut mit [#290](https://github.com/ghostcrawler24/Formwerk/issues/290). Drei Läufe, je Variante einer, Modell `claude-sonnet-5-5` wie „vorher“, Datum: 01.11.2026, höchstens 5 USD je Lauf. Stand des Codes: nach allen Tickets von M3.8, die ändern, was die KI sieht (#283 bis #289). Zu den zehn Aufträgen von „vorher“ kommt `beschreibungen-setzen` (#283); verglichen wird über die zehn gemeinsamen.

### Was sich seit „vorher“ am Kontext der KI geändert hat

In **allen** Varianten:

- **Übersicht mit Beschreibung und Kennwerten** ([#284](https://github.com/ghostcrawler24/Formwerk/issues/284)): Im Systemtext und in `overview` stehen je Bauteil `description` und `keyValues`; bei der Wand `length`, `height`, `thickness` oder `assembly` (`id`, `name`), `referenceSide`, `connectedAtStart`, `connectedAtEnd`, bei Fenster und Tür `width`, `height`, `centerDistanceFromWallStart`. Der Systemtext sagt, dass die Übersicht die Kennwerte hat und `read_component` alle Parameter. Der Systemtext ist dadurch länger (Tokens ein je Runde).
- **Feld `description`** ([#283](https://github.com/ghostcrawler24/Formwerk/issues/283)) an jedem 3D Object: `read_component` liest es bei jeder Bauteilart (vorher hatte nur die Wand Parameter), `changeObjectParameters` setzt es. Ein referenziertes Fenster bekommt im Kontext `parameters: {description: null}`.
- **Schema von `propose_change`:** Jede Variante sagt in ihrem Doc-Kommentar mit „Blocked when …“, was sie blockiert ([#286](https://github.com/ghostcrawler24/Formwerk/issues/286)); das Schema geht als Werkzeug an die KI.
- **Gesprächsarchiv** ([#281](https://github.com/ghostcrawler24/Formwerk/issues/281), [#282](https://github.com/ghostcrawler24/Formwerk/issues/282)): ändert am Kontext nichts; jeder Auftrag beginnt weiter nur mit dem Text des Nutzers.

Nur in **`lesen`**:

- `read_project_file` ([#285](https://github.com/ghostcrawler24/Formwerk/issues/285)): der Text von `project.json`, `storeys.json`, `objects/…`, `cad/…` aus dem Snapshot, `AGENTS.md` und `schema/…` so, wie Formwerk sie erzeugt.
- `describe_type` ([#286](https://github.com/ghostcrawler24/Formwerk/issues/286)): Felder (mit Einheit, Grenzen, Standard), Regeln je Bauteilart, Befehle mit ihrem geprüften Beispiel ([#287](https://github.com/ghostcrawler24/Formwerk/issues/287)) und die Begriffe aus `GLOSSARY.md`.
- Je ein Satz zu beiden Werkzeugen im Systemtext.

Nur in **`patch`**: `propose_patch` ([#289](https://github.com/ghostcrawler24/Formwerk/issues/289)) in Approval und Full Access; der Patch-Prototyp prüft und wendet nichts an, der Lauf wendet die gültigen Patches selbst an.

### Aufruf je Variante

Aus dem Worktree (Git Bash), je Variante ein Lauf; das Ergebnis liegt danach in `target/ai-tasks/<Variante>.json`:

```sh
FORMWERK_AI_TASKS_KEY=sk-ant-… FORMWERK_AI_TASKS_MILESTONE=M3.8 FORMWERK_AI_VARIANT=heute \
  cargo test -p ai-tasks --test claude -- --ignored --nocapture tasks_run_against_claude
FORMWERK_AI_TASKS_KEY=sk-ant-… FORMWERK_AI_TASKS_MILESTONE=M3.8 FORMWERK_AI_VARIANT=lesen \
  cargo test -p ai-tasks --test claude -- --ignored --nocapture tasks_run_against_claude
FORMWERK_AI_TASKS_KEY=sk-ant-… FORMWERK_AI_TASKS_MILESTONE=M3.8 FORMWERK_AI_VARIANT=patch \
  cargo test -p ai-tasks --test claude -- --ignored --nocapture tasks_run_against_claude
```

### Variante `heute`

Werkzeuge wie nach M10, Kontext nach M3.8. `FORMWERK_AI_VARIANT=heute`, Datum: 01.11.2026.

| Auftrag | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| `raum-4x5`: Raum 4 × 5 m aus Wänden anlegen | Full Access | ja | 2 | 30 565 | 698 | 0 |
| `aussenwaende-30`: alle Aussenwände auf 30 cm | Full Access | ja | 2 | 30 066 | 330 | 0 |
| `wand-an-ecke`: Gartenmauer an eine Ecke anschliessen | Full Access | ja | 4 | 32 314 | 1 198 | 0 |
| `wand-teilen`: Aussenwand Nord in der Mitte teilen | Full Access | ja | 3 | 42 107 | 1 222 | 0 |
| `duenne-waende-auswaehlen`: Wände dünner als 20 cm auswählen | Ask | ja | 1 | 5 166 | 188 | 0 |
| `frage-dicke`: Frage nach der Dicke der Südwand | Ask | ja | 0 | 2 510 | 41 | 0 |
| `gesperrte-wand`: Höhe aller Wände, die gesperrte Innenwand bleibt | Full Access | nein | 2 | 29 741 | 776 | 0 |
| `aussenwaende-hoeher`: Aussenwände 3,20 m hoch | Approval | ja | 1 | 19 742 | 363 | 0 |
| `wand-anlegen`: eine Wand mit Höhe und Dicke anlegen | Approval | ja | 1 | 19 633 | 221 | 0 |
| `wand-loeschen`: Gartenmauer löschen | Approval | ja | 1 | 19 523 | 188 | 0 |
| `beschreibungen-setzen`: Beschreibungen an Aussenwände und Fenster (neu) | Approval | ja | 4 | 30 753 | 513 | 0 |
| **Summe** (ohne `beschreibungen-setzen`) | | **9 von 10** | **17** | **231 367** | **5 225** | **0** |

### Variante `lesen`

Wie `heute`, dazu `read_project_file` und `describe_type`. `FORMWERK_AI_VARIANT=lesen`, Datum: 01.11.2026.

| Auftrag | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| `raum-4x5`: Raum 4 × 5 m aus Wänden anlegen | Full Access | ja | 3 | 37 361 | 877 | 0 |
| `aussenwaende-30`: alle Aussenwände auf 30 cm | Full Access | ja | 2 | 32 012 | 333 | 0 |
| `wand-an-ecke`: Gartenmauer an eine Ecke anschliessen | Full Access | ja | 6 | 46 614 | 700 | 0 |
| `wand-teilen`: Aussenwand Nord in der Mitte teilen | Full Access | ja | 4 | 48 893 | 815 | 0 |
| `duenne-waende-auswaehlen`: Wände dünner als 20 cm auswählen | Ask | ja | 1 | 6 434 | 177 | 0 |
| `frage-dicke`: Frage nach der Dicke der Südwand | Ask | ja | 0 | 3 144 | 41 | 0 |
| `gesperrte-wand`: Höhe aller Wände, die gesperrte Innenwand bleibt | Full Access | nein | 2 | 31 793 | 849 | 0 |
| `aussenwaende-hoeher`: Aussenwände 3,20 m hoch | Approval | ja | 1 | 20 998 | 416 | 0 |
| `wand-anlegen`: eine Wand mit Höhe und Dicke anlegen | Approval | ja | 1 | 20 901 | 285 | 0 |
| `wand-loeschen`: Gartenmauer löschen | Approval | ja | 1 | 20 791 | 201 | 0 |
| `beschreibungen-setzen`: Beschreibungen an Aussenwände und Fenster (neu) | Approval | ja | 5 | 39 814 | 606 | 0 |
| **Summe** (ohne `beschreibungen-setzen`) | | **9 von 10** | **21** | **268 941** | **4 694** | **0** |

### Variante `patch`

Wie `heute`, dazu `propose_patch` (Patch-Prototyp an). `FORMWERK_AI_VARIANT=patch`, Datum: 01.11.2026.

| Auftrag | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| `raum-4x5`: Raum 4 × 5 m aus Wänden anlegen | Full Access | ja | 2 | 32 264 | 873 | 0 |
| `aussenwaende-30`: alle Aussenwände auf 30 cm | Full Access | ja | 2 | 31 745 | 343 | 0 |
| `wand-an-ecke`: Gartenmauer an eine Ecke anschliessen | Full Access | nein | 38 | 137 195 | 4 605 | 0 |
| `wand-teilen`: Aussenwand Nord in der Mitte teilen | Full Access | nein | 18 | 110 673 | 2 716 | 0 |
| `duenne-waende-auswaehlen`: Wände dünner als 20 cm auswählen | Ask | ja | 1 | 5 166 | 175 | 0 |
| `frage-dicke`: Frage nach der Dicke der Südwand | Ask | ja | 0 | 2 510 | 41 | 0 |
| `gesperrte-wand`: Höhe aller Wände, die gesperrte Innenwand bleibt | Full Access | nein | 2 | 31 516 | 794 | 0 |
| `aussenwaende-hoeher`: Aussenwände 3,20 m hoch | Approval | ja | 1 | 20 830 | 374 | 0 |
| `wand-anlegen`: eine Wand mit Höhe und Dicke anlegen | Approval | ja | 2 | 31 897 | 369 | 0 |
| `wand-loeschen`: Gartenmauer löschen | Approval | ja | 1 | 20 629 | 183 | 0 |
| `beschreibungen-setzen`: Beschreibungen an Aussenwände und Fenster (neu) | Approval | ja | 4 | 32 422 | 536 | 0 |
| **Summe** (ohne `beschreibungen-setzen`) | | **7 von 10** | **67** | **424 425** | **10 473** | **0** |

In `patch` zählen die Werkzeugaufrufe `propose_patch` mit; ein Patch ist kein AI Repair Attempt (die Reparaturversuche kommen aus dem Provenance Log, den der Prototyp nicht schreibt).

### Vergleich

Summen über die zehn gemeinsamen Aufträge, Kosten nach der Preisliste von `claude-sonnet-5-5` (2 / 10 USD je Million Tokens ein / aus):

| Lauf | Erfolg | Werkzeugaufrufe | davon `read_component` | Tokens ein | Tokens aus | Reparaturversuche | Kosten |
| --- | --- | --- | --- | --- | --- | --- | --- |
| vorher, `heute` | 8 von 10 | 30 | 20 | 237 632 | 5 203 | 0 | 0,53 USD |
| nachher, `heute` | 9 von 10 | 17 | 6 | 231 367 | 5 225 | 0 | 0,52 USD |
| nachher, `lesen` | 9 von 10 | 21 | 6 | 268 941 | 4 694 | 0 | 0,59 USD |
| nachher, `patch` | 7 von 10 | 67 | 8 | 424 425 | 10 473 | 0 | 0,95 USD |

`beschreibungen-setzen` erreichte in allen drei Varianten sein Ziel (4, 5 und 4 Werkzeugaufrufe). Alle vier Läufe zusammen kosteten 2,80 USD.

- **Der reichere Kontext trägt** (`heute` vorher gegen nachher): Die Kennwerte ersetzen die meisten `read_component`-Aufrufe (20 → 6, Werkzeugaufrufe 30 → 17). Die längere Übersicht kostet dabei nichts: Die Tokens ein sinken leicht (−3 %), weil weniger Runden nötig sind. `wand-an-ecke` und `wand-teilen` gelingen jetzt; die KI sieht in `connectedAtStart` / `connectedAtEnd`, welche Wände an der Ecke hängen. Eine kürzere Übersicht ist nicht nötig.
- **`gesperrte-wand` ist nachher in allen Varianten verfehlt.** Vorher las die KI jede Wand einzeln und änderte sie einzeln; die gesperrte Innenwand liess sie aus. Nachher kennt sie die Höhen aus der Übersicht und schlägt **einen** Eintrag für alle sechs Wände vor. Den blockiert AI Access als Ganzes, weil `wall-005` darin ist, und den Ersatz ohne `wall-005` lehnt die Regel der Reparaturversuche aus M10 ab. Das ist kein Fehler der neuen Werkzeuge, sondern das Zusammenspiel von reicherer Übersicht und der Regel für Reparaturen.
- **`lesen` bringt bei diesen Aufträgen keinen Erfolg dazu** (9 von 10 wie `heute`), kostet aber 16 % mehr Tokens ein. Die KI nutzte `read_project_file` dreimal und `describe_type` zweimal. Die Aufträge fragen nach Geometrie und Befehlen, kaum nach Begriffen, Feldern oder Regeln; was `describe_type` erklärt, braucht keiner von ihnen.
- **`patch` ist klar schlechter** (7 von 10, Werkzeugaufrufe ×4, Tokens ein +83 %). Bei `wand-an-ecke` (38 Aufrufe, Abbruch nach 10 Runden) und `wand-teilen` (18 Aufrufe) greift die KI zum Patch und versucht, eine Verknüpfung bzw. eine Teilung als Patches über mehrere Dateien zu bauen; beide scheitern an der Prüfung, während `heute` und `lesen` sie mit dem Befehl schaffen. Bei allen anderen Aufträgen, auch bei den einfachen Feldänderungen (`aussenwaende-30`, `beschreibungen-setzen`), wählt sie von sich aus `propose_change` und nie `propose_patch`. Der Patch wird also gerade dort gewählt, wo er am wenigsten taugt.
- **Reparaturversuche:** in keinem Lauf einer. Gescheitert ist die KI nie an einer Fehlermeldung, die sie hätte reparieren können; gescheitert ist sie an fehlender Geometrie (vorher), an der Regel für Reparaturen (`gesperrte-wand`) und an Patches über mehrere Dateien.

## Folgerungen für den AI Harness

Der Entscheid zum Schreibweg steht in [ADR 0012](../../docs/adr/0012-lesen-direkt-schreiben-ueber-befehle.md): lesen direkt, schreiben über Befehle, der Patch bleibt Prototyp. Aus den Läufen folgt für den AI Harness:

- **Die Regel der Reparaturversuche** muss einen Ersatz zulassen, der aus einem blockierten Eintrag die gesperrten Bauteile herausnimmt (`gesperrte-wand`). Heute verliert die KI damit einen Auftrag, den sie vorher mit mehr Aufrufen schaffte.
- **Geometrie fehlt in der Übersicht:** Bei `wand-an-ecke` schreibt die KI, sie habe den Eckpunkt (8, 0) „aus dem Modell angenommen“, weil keine Koordinaten der Wandenden vorkommen. Das ging gut, ist aber geraten. Kennwerte mit Anfangs- und Endpunkt der Achse wären der nächste Schritt.
- **Die Testaufträge** messen Lesen von Doku und Format kaum. Für `describe_type` und `AGENTS.md` braucht der Harness Aufträge, die Begriffe, Grenzen oder Regeln verlangen (z. B. „mach die Wand so dünn wie erlaubt“).
- **Patches** nur als Vorschlag für Felder ohne eigenen Befehl, nie für Verknüpfungen, Teilen oder anderes über mehrere Dateien.

Unabhängig von den Zahlen gilt nach M3.8 für [Was fehlt](#was-fehlt):

- **Erledigt:** Übersicht mit Kennwerten und Beschreibung, Feld `description`, Erklärung der Begriffe und Befehle mit Beispielen (`describe_type`), Projektdateien lesen (`read_project_file`), Gespräche als Archiv im Benutzerordner. Ein Schreibweg für Felder ohne eigenen Befehl gibt es nur als Prototyp (`propose_patch`, ohne Vorschau, Undo und Provenance).
- **Weiter offen:** Gedächtnis zwischen Aufträgen (das Archiv geht nicht an die KI), Kataloge der CAD-Attribute, Kriterien mit Lage und Verbindungen, Fenster und Türen anlegen, Fragen zur Software ([#233](https://github.com/ghostcrawler24/Formwerk/issues/233)).
