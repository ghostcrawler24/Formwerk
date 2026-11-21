# Agent-Doku nicht im Projektordner

Formwerk schreibt den **Agent Guide** (`AGENTS.md` und die JSON-Schemas unter `schema/`) **in keinen Projektordner** mehr, weder beim Anlegen noch beim Öffnen. Was eine frühere Version dort geschrieben hat, entfernt Formwerk beim Öffnen und beim Neuladen nach einem Branch-Wechsel: `AGENTS.md`, wenn sie mit dem Kopf „Erzeugt von Formwerk“ beginnt, und die Dateien direkt unter `schema/`, deren Name auf `.schema.json` endet und deren `title` mit „Formwerk: “ beginnt; den Ordner `schema/`, wenn er danach leer ist. Fremde Dateien bleiben. Die KI in Formwerk liest den Agent Guide weiter aus dem Programm (`read_project_file`, `agent_guide::generated_file`), nicht von der Festplatte. Beschlossen vom Nutzer am 20.11.2026, gebaut mit [#403](https://github.com/ghostcrawler24/Formwerk/issues/403).

## Kontext

Seit M3.8 ([#288](https://github.com/ghostcrawler24/Formwerk/issues/288)) lag der Agent Guide in jedem Projekt, damit Agents ausserhalb von Formwerk (Claude Code, Codex …) die Dateien verstehen. Er beschreibt die Bauteilarten, ihre Regeln und die Befehle ausführlich und ist damit Teil der Software, die proprietär bleiben soll; mit jedem Projekt, das jemand weitergibt, ginge er mit. Ausserdem schrieb Formwerk ihn beim Öffnen neu, wenn seine Version stieg: Das gab Änderungen im Projektordner, die das Panel *Git* nicht zeigt und die einen Branch-Wechsel sperrten ([#402](https://github.com/ghostcrawler24/Formwerk/issues/402)).

## Considered Options

- **Weiter schreiben, nur seltener:** löst das Problem mit dem Panel *Git* teilweise, gibt die Doku aber weiter mit jedem Projekt heraus.
- **Nur nicht mehr schreiben, Bestehendes liegen lassen:** Alte Projekte behielten eine veraltete `AGENTS.md`, die niemand mehr nachführt und die einem externen Agent Falsches sagt.
- **Alles unter `schema/` und jede `AGENTS.md` löschen:** träfe auch Dateien des Nutzers. Darum entscheidet der Kopf bzw. der `title`, den Formwerk in jeder Version geschrieben hat; der Name allein reicht nicht.

## Consequences

- Die Löschung ist kein Undo Step. Sie erscheint als Working Change und geht mit dem nächsten Model Commit ins Projekt; allein sperrt sie weder Wechsel noch Merge (Regel aus #402: Dateien, die Formwerk selbst schreibt, gehen vorher auf den letzten Commit zurück).
- Ältere Commits enthalten die Dateien weiter; die Git-Historie wird nicht umgeschrieben. Der Project Kernel überspringt `AGENTS.md` und `schema/` darum weiter beim Laden und im Merge.
- Scheitert das Entfernen, öffnet das Projekt trotzdem; eine Validation Warning zu `AGENTS.md` nennt den Grund.
- Das Golden `fixtures/agent-guide/AGENTS.md` und `AGENT_GUIDE_VERSION` bleiben: Sie halten fest, was die KI über `read_project_file` liest. Ein externer Agent bekommt den Agent Guide nicht mehr aus dem Projekt.
