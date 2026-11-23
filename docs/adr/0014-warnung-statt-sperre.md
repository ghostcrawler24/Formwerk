# Warnung statt Sperre

> **Erneut geändert durch [ADR 0018](0018-subblock-darf-herausragen-muss-beruehren.md)** (beschlossen am 22.11.2026, umgesetzt in M5.1): Ein Fenster oder eine Tür, das aus seiner Wand ragt, ist **weder Fehler noch Warnung**, nur eine kleine Benachrichtigung im Einstellungsdialog; ein Fehler ist nur, wenn es die Wand nicht mehr berührt (`subblockDetached`). Der Abschnitt unten und die Notiz zu ADR 0016 sind in diesem Punkt überholt.
>
> **Geändert durch [ADR 0016](0016-merge-pro-bauteil-in-zwei-schritten.md)** (beschlossen am 18.11.2026, umgesetzt mit [#352](https://github.com/ghostcrawler24/Formwerk/issues/352) in M8): Eine Öffnung, die nicht in ihre Wand passt, ist ein **Validation Error** statt einer Warnung; eine Änderung, nach der sie nicht mehr passt, ist damit blockiert. Bis #352 gebaut ist, gilt der Stand unten.

Eine Änderung an einer Wand, nach der ein Fenster oder eine Tür nicht mehr in sie hineinpasst, wird **nicht blockiert**. Kürzen, Teilen, Stutzen, Anpassen, Versetzen, Schnittpunkt, Ecke verschieben, Kante krümmen und das Ändern der Einstellungen (etwa einer niedrigeren Höhe) gehen durch. Die Öffnung bleibt genau, wie sie ist: Formwerk verschiebt oder verkleinert nichts von selbst, ihre Datei ändert sich nicht. Sie trägt eine **Validation Warning** („passt nicht in die Wand“, Code `openingDoesNotFit`, bei zu großer Länge „… extends beyond host wall length 4“, bei zu großer Höhe „… height 2.8“), auch in der Bogenwand, wo die Länge die des Bogens ist. Die Warnung steht im Panel *Prüfung* und im Zähler der Statusleiste, der Model Commit nennt sie im Abschnitt `Warnungen:` seiner Beschreibung wie jede andere Warnung. Der Nutzer behebt sie später selbst.

Ein **Validation Error** bleibt, was die Öffnung unlesbar oder unsinnig macht: der Host ist keine Wand, Breite oder Höhe nicht größer als 0, ein Wert außerhalb seiner Grenzen, ein fehlendes Pflichtfeld. Neu ist die **Überschneidung**: Zwei Öffnungen derselben Wand, die eine gemeinsame Fläche in ihr bedecken (Länge entlang der Achse, bei der Bogenwand entlang des Bogens, und Höhe über der Wandunterkante), sind ein Error (Code `openingsOverlap`), die Meldung nennt beide („window opening window-002 overlaps door opening door-001“) und steht an der Öffnung mit der größeren ID. Berühren sich zwei Öffnungen nur oder liegen sie übereinander, ist das gültig. Eine Änderung, die eine Überschneidung erzeugt, ist wie jede mit einem neuen Error blockiert.

Es ist **eine** Prüfung im Modul der Öffnung (`crates/project-kernel/src/component/opening.rs`, [ADR 0010](0010-modul-pro-bauteilart.md)), keine Sonderregel je Wandbefehl: Die Befehle „blockieren“ nur durch den Validation Error des neuen Stands ([ADR 0011](0011-befehls-beschreibung-im-kernel.md)), und eine Warnung blockiert nie. Die Wandbefehle nehmen Öffnungen weiter mit wie bisher (Abstand ab dem Wandanfang, Teilen legt sie in die Hälfte mit ihrer Mitte). Ersetzt ADR [0022](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0022-host-edits-that-invalidate-subblocks-are-blocked.md) des alten Repos. Gebaut im Ticket [#330](https://github.com/ghostcrawler24/Formwerk/issues/330) aus der Spec [#302](https://github.com/ghostcrawler24/Formwerk/issues/302).

## Considered Options

- **Blockieren wie bisher:** Wer eine Wand kürzt, müsste erst jedes Fenster verschieben, in einer Reihenfolge, die der Nutzer nicht sieht. Eine Warnung zeigt dasselbe, ohne ihn zu hindern.
- **Die Öffnung mitschieben oder verkleinern:** Formwerk entschiede über das Bauteil, ohne dass der Nutzer es wollte, und die Änderung wäre nicht mehr nur der Befehl, den er gab. „In Wand einpassen“ kommt als eigener Befehl auf Wunsch (#347).
- **Überschneidung nur warnen:** Zwei Löcher an derselben Stelle haben keine eindeutige Geometrie; die Wand ließe sich nicht mehr eindeutig schneiden. Das ist ein Fehler der Eingabe, keine Frage des Platzes.

## Consequences

- Wer die Liste der Warnungen auswertet (Panel *Prüfung*, Hinweise der Arbeitsumgebung, #347), erkennt die beiden Fälle am `code` der Diagnose, nicht am Wortlaut.
- Ein Projekt mit solcher Warnung ist gültig und lässt sich committen; die Geometry Engine bekommt eine Öffnung, die über die Wand hinausragt, und schneidet nur, was in der Wand liegt (#331).
