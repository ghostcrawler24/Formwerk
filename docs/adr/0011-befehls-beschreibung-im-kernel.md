# Jeder Befehl des Kernels hat eine Beschreibung

Jede Änderung des Project Kernel (`ProjectChange`) beschreibt sich selbst: `ProjectChange::describe()` (`crates/project-kernel/src/change_description.rs`) gibt eine `ChangeDescription` mit dem **Titel** ihres Befehls, der zugleich der Name ihres Undo Step ist („Wand anlegen“), dem **Fehlertext**, mit dem die Meldung beginnt, wenn sie blockiert ist („Die Wand wurde nicht angelegt“), ihrer **Prüfung** (auf einem Projektstand die neuen IDs und die geänderten Records, oder ungültig), der Regel, **welche Validation Errors sie blockieren** (jeder, oder bei „CAD-Attribute ergänzen“ und „Records ersetzen“ nur ein neuer), und ob die **Sperren** (gesperrter Layer #171, AI Access #225) sie in Ruhe lassen. Hängt der Titel an den Daten der Änderung, entscheidet die Beschreibung: „Auf Geschoss verschieben“ oder „… kopieren“, „Drehen“, „Spiegeln“, „Erhöhen“, „Verschieben“ oder mit Kopien „Kopieren“, „Für KI sperren“ oder „… freigeben“.

Diese eine Stelle lesen alle, die bisher je eine eigene Liste führten: „Änderung prüfen“ (`check_change`) ruft die Prüfung und die Blockier-Regel, die Layer-Sperre (`layer_lock.rs`) und die Sperre für die KI (`ai_access.rs`) fragen `exempt_from_locks`, `Orchestrator::apply(&change)` nimmt Titel und Fehlertext, und der Eintrag eines AI Change Set heißt nach dem Titel für Vorschläge (`proposal_title`) der Änderung, die der Kernel für den Vorschlag bekommt: dem Titel des Befehls, nur „Transformieren“ ohne Kopien heißt dort wie vor M3.6 „Transformieren“ (`.proposed_as(…)` im Arm). Die öffentliche Mutation des Kernels bleibt gleich (`apply_change`, `apply_change_from`, `check_change`, `ChangeOutcome`); die Prüfung der Beschreibung ist crate-intern.

Gewählt, weil ein neuer Befehl vorher an fünf Stellen auftauchen musste, die der Compiler nicht verband: der `match` in `check_change`, die Ausnahmen der Sperren (`matches!` ohne Vollständigkeit), die Sonderregel „nur neue Fehler“, Titel und Fehlertext im Orchestrator und noch einmal der Titel in `ProposedChange::title()`. Jetzt ist ein neuer Befehl **ein Arm** in `describe()`, und weil der `match` dort keinen Platzhalter hat, verlangt der Compiler ihn. Beschlossen in der Spec von M3.6 ([#237](https://github.com/ghostcrawler24/Formwerk/issues/237), User Story 43), gebaut im Ticket [#264](https://github.com/ghostcrawler24/Formwerk/issues/264).

## Was im Orchestrator bleibt

- **Befehle mit eigenem Namen** über einer Änderung des Kernels: „Spritze“ (Einstellungen ändern), „Multiplizieren“ (Transformieren mit Kopien) und die benannten Schritte von „Attribute ändern“ (#174, z. B. „Layer ausblenden“) gehen über `Orchestrator::apply_as(&change, Schrittname, Fehlertext)`. Der Kernel kennt sie nicht als eigene Befehle; die benannten Attribut-Schritte nehmen den Fehlertext der Beschreibung.
- **Rückgängig und Wiederholen** benennen ihre Meldung nach der Richtung („Rückgängig ist nicht möglich“), nicht nach der Beschreibung von „Wiederherstellen“.
- **Die Umwandlung der Wire-Typen** in die Typen des Kernels bleibt, wo sie ist ([#265](https://github.com/ghostcrawler24/Formwerk/issues/265) fasst sie zusammen).

## Considered Options

- **Eine Tabelle von Funktionszeigern je Variante** (`fn(&ProjectSnapshot, &ProjectChange)`): Jede Prüfung müsste ihre Variante erneut auspacken; die Beschreibung hält stattdessen eine Closure über die Daten der Variante.
- **Ein Trait je Befehl mit eigenem Typ**: Die Varianten von `ProjectChange` würden zu Typen, und jede Signatur, die `ProjectChange` annimmt, änderte sich; für einen reinen Umbau (M3.6) zu viel.
- **Titel nur im Orchestrator lassen** und den KI-Vorschlag dort nachschlagen: Die Ausnahmen der Sperren und die Blockier-Regel blieben verstreut, und die Liste der Titel bliebe von der Liste der Änderungen getrennt.

## Consequences

- Ein neuer Befehl: Variante in `ProjectChange`, Arm in `describe()` mit Titel, Fehlertext und Prüfung (`ChangeDescription::new`), bei Bedarf `.exempt()` oder `.blocked_by_new_errors()`; im Orchestrator eine Operation, die die Änderung baut und `self.apply(&change)` ruft. Der Test `crates/project-kernel/tests/change_description.rs` nummeriert die Varianten ohne Platzhalter und verlangt für jede Titel und Fehlertext.
- Der Eintrag im AI Change Set für „Transformieren“ ohne Kopien heißt weiter „Transformieren“ (im Chat, im Ergebnis für die KI und im Provenance Log), sein Undo Step bei der Anwendung durch den Nutzer dagegen „Drehen“, „Spiegeln“, „Erhöhen“ oder „Verschieben“. Beide Namen stehen im selben Arm von `describe()`.
- Das Modul pro Bauteilart steht in [ADR 0010](0010-modul-pro-bauteilart.md); beide ergänzen sich: die Beschreibung gilt je Befehl, das Modul je Bauteilart.
