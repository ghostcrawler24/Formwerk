# Rückgängig und Wiederholen stellen Project Records wieder her

Rückgängig und Wiederholen sind keine eigenen Operationen auf dem Modell, sondern stellen die Project Records wieder her, die eine Änderung geändert hat. Der Project Kernel liefert dafür zu jeder angenommenen Änderung zwei fertige Änderungen der Art „Wiederherstellen“ (`RestoreRecords`) mit, eine für Rückgängig und eine für Wiederholen. Den Stapel der Undo Steps führt der Application Orchestrator, nur im Speicher und nur, solange das Projekt offen ist. Vor jedem Wiederherstellen vergleicht der Kernel mit der Platte, und `id-counters.json` gehört nicht zum Verlauf. Gewählt, weil so jede Änderungsart von heute (Wand anlegen) und von später (Verschieben, Löschen, Geschosse ändern in M2, Einstellungen in M3, Fenster in M5, Annotation Objects in M13, Änderungen der KI in M10) Rückgängig ohne eigenen Code bekommt, weil Rückgängig damit jede Datei byte-genau zurückbringt und Git danach keinen Unterschied zum Stand davor zeigt, und weil Formwerk nie eine Datei überschreibt, die jemand außerhalb von Formwerk geändert hat. Beschlossen am 18.10.2026 in der Spec von M2 ([#36](https://github.com/ghostcrawler24/Formwerk/issues/36)), gebaut im Ticket „Rückgängig und Wiederholen“ ([#40](https://github.com/ghostcrawler24/Formwerk/issues/40)).

## Wiederherstellen im Kernel

- **Eine Änderungsart wie jede andere:** `RestoreRecords` ist eine Liste von Einträgen mit Pfad, erwartetem Inhalt und Zielinhalt; beide dürfen fehlen (die Datei darf nicht da sein bzw. wird gelöscht). Sie geht über „Änderung anwenden“ wie „Wand anlegen“: Der Kernel baut den neuen Stand im Speicher, prüft ihn und schreibt nur ohne Validation Error, alle Dateien oder keine. Ein Rückgängig, das einen Validation Error ergäbe, ist blockiert wie jede Änderung.
- **Vergleich mit der Platte:** Zuerst vergleicht der Kernel jeden erwarteten Inhalt byte-genau mit der Datei. Weicht einer ab, wurde die Datei außerhalb von Formwerk geändert: Das ist der Fehler `RestoreConflict` mit dem Pfad der ersten solchen Datei, und nichts wird geschrieben. Andere Dateien des Projekts vergleicht er nicht; wer außerhalb von Formwerk eine Datei ändert, die der Schritt nicht berührt, behält seinen Verlauf.
- **Ungültige Einträge:** Ein Eintrag für `id-counters.json` oder für einen Pfad außerhalb des Projektordners (absolut oder mit `..`) ist eine ungültige Änderung (`InvalidChange`, mit dem Grund im Text); nichts wird geschrieben. Dieselbe Fehlerart melden Löschen, Verschieben und Geschosse ändern für eine unbekannte ID.
- **Was der Kernel liefert:** Zu jeder angenommenen Änderung enthält das `ChangeOutcome` **Rückgängig** (erwartet die Inhalte nachher, Ziel sind die Inhalte vorher) und **Wiederholen** (umgekehrt), über alle Dateien, die die Änderung geändert hat, außer `id-counters.json`. Auch ein Wiederherstellen liefert beide wieder; der Orchestrator braucht sie nicht, weil der Schritt seine beiden Änderungen behält.

## Der Stapel im Orchestrator

- **Gemeinsamer Weg:** Jede Änderung geht über den Kernel; ist sie angenommen, legt der Orchestrator einen Undo Step mit dem Namen der Aktion („Wand anlegen“) und den beiden Änderungen des Kernels ab, leert den Stapel für Wiederholen und übernimmt den Stand, den der Kernel geschrieben hat (bis #499 lud er das Projekt neu). Blockierte Änderungen und Fehler legen nichts ab. Er wertet die beiden Änderungen nicht aus.
- **Ohne geänderte Datei kein Schritt:** Eine angenommene Änderung, die keine Datei geändert hat (das `ChangeOutcome` nennt keine), etwa „Geschosse ändern“ mit derselben Liste, ist kein Undo Step und lässt Wiederholen stehen; Rückgängig nähme nichts zurück und schiene nichts zu tun. Das ist eine Ausnahme vom Wortlaut der Spec von M2 ([#36](https://github.com/ghostcrawler24/Formwerk/issues/36): „Jede angenommene Änderung … legt einen Undo-Schritt … ab und leert den Stapel für Wiederholen“), passend zu deren Story 59 („OK ohne Änderung … damit kein leerer Undo-Schritt entsteht“), und gilt für jede Änderungsart.
- **Rückgängig und Wiederholen** wenden die passende Änderung des obersten Schritts an; angenommen, wandert der Schritt auf den anderen Stapel. Blockiert der Kernel, bleibt der Schritt liegen, und die Meldung geht an die UI. Meldet er eine von außen geänderte Datei, leert der Orchestrator beide Stapel: Kein Schritt passt dann sicher noch zu den Dateien. Die UI bekommt in beiden Fällen ein `ChangeResult` mit Status `blocked`, der Meldung („Rückgängig ist nicht möglich: …“, beim Konflikt mit dem Pfad) und dem Stand, der für den Schritt von der Platte geladen wurde.
- **Grenzen:** höchstens 100 Schritte, dann fällt der älteste heraus. Projekt anlegen, öffnen und schließen leeren beide Stapel; ein Model Commit lässt sie stehen. Ein Neustart beginnt mit leerem Verlauf.

## `id-counters.json` gehört nicht zum Verlauf

Rückgängig und Wiederholen fassen `id-counters.json` nie an, ein Zähler sinkt also nie: Nach Rückgängig einer neuen Wand `wall-002` bekommt die nächste neue Wand `wall-003`, und Wiederholen legt `wall-002` mit derselben ID und demselben Inhalt wieder an. So kommt eine ID nie zurück, auch nicht nach Löschen und Rückgängig ([#36](https://github.com/ghostcrawler24/Formwerk/issues/36), *ID-Vergabe ohne Wiederverwendung*).

## Considered Options

- **Eine eigene Umkehr-Änderung pro Änderungsart** (zu „Wand anlegen“ ein „Wand löschen“ usw.): Jede neue Art bräuchte ihre eigene Umkehr samt Tests, und die Umkehr von Löschen müsste die Datei ohnehin byte-genau zurückschreiben, Felder, die Formwerk nicht kennt, eingeschlossen.
- **Der Stapel in der UI:** Änderungen der KI aus M10 kämen nicht hinein, und er wäre nicht an Seam B testbar ([ADR 0001](0001-teststrategie.md)).
- **Undo über Git:** Es vermischt Rückgängig mit Model Commits; jeder Schritt bräuchte einen Commit oder einen Stash, und ein Model Commit dürfte den Verlauf nicht beenden.
- **Der Zähler in `project.json`:** Jede neue Wand änderte `project.json`, und Rückgängig bräuchte eine Ausnahme mitten in einer Datei statt einer ganzen Datei, die nicht zum Verlauf gehört.

## Consequences

- Eine neue Änderungsart bekommt Rückgängig und Wiederholen ohne eigenen Code: Im Kernel liefert „Änderung anwenden“ beide aus den geänderten Dateien, im Orchestrator nennt die neue Operation nur ihren Schrittnamen und ihre Meldung.
- Der Verlauf überlebt keinen Neustart; Rückgängig über einen Neustart hinaus, eine Liste des Verlaufs und eine einstellbare Zahl von Schritten sind nicht vorgesehen.
- Ein Undo Step hält die Inhalte vorher und nachher jeder geänderten Datei im Speicher. Bei 100 Schritten mit wenigen kleinen Dateien sind das einige hundert Kilobyte; erst Änderungen an sehr vielen Dateien auf einmal machen das spürbar.
- Zwischen dem Vergleich mit der Platte und dem Schreiben kann ein anderes Programm eine Datei noch ändern. Das Fenster ist kurz; ganz schließen ließe es sich nur mit einer Sperre des Projektordners.
