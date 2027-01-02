# Subblock darf herausragen, muss seinen Host aber berühren

Ein Subblock (Fenster, Tür und jeder spätere Subblock einer Wand) darf **über seinen Host hinausragen**, über die Länge wie über die Höhe. Das ist **weder ein Validation Error noch eine Validation Warning**. Ein **Validation Error** ist nur noch, wenn der Subblock seinen Host **nicht mehr berührt**: Er hat keinen einzigen Punkt mehr mit ihm gemeinsam und schwebt in der Luft, und das gibt es physikalisch nicht. Beschlossen vom Nutzer am 22.11.2026; gilt ab jetzt und für alle weiteren Meilensteine. Ändert [ADR 0016](0016-merge-pro-bauteil-in-zwei-schritten.md) in der Regel „Ein Subblock, der nicht in seinen Host passt, ist ein Fehler“ und damit auch [ADR 0014](0014-warnung-statt-sperre.md). Umgesetzt in M5.1 ([#431](https://github.com/ghostcrawler24/Formwerk/issues/431)). Subblocks in Subblocks, die Host-Kette und ihre Fehler regelt [ADR 0022](0022-verschachtelung-und-promotion.md).

## Regeln

- **Herausragen ist erlaubt und wird erzeugt.** Jeder Befehl darf einen Subblock so setzen oder lassen, dass er aus dem Host ragt: Fenster oder Tür anlegen, verschieben, größer machen, die Wand kürzen, teilen, stutzen oder niedriger machen. Kein Befehl wird deshalb blockiert, auch keiner der KI. Beispiel: Ein Fenster sitzt in einer Brüstungswand von 1,20 m Höhe und ragt oben darüber hinaus.
- **Voll dargestellt.** Der Subblock wird in Grundriss und 3D ganz gebaut, mit Rahmen, Glas, Flügeln, Türblatt und Zarge, auch der Teil außerhalb des Hosts. Das Loch schneidet nur, was im Host liegt.
- **Nur eine kleine Benachrichtigung.** Ragt ein Subblock heraus, zeigt sein **Einstellungsdialog** eine kleine Benachrichtigung („ragt aus der Wand heraus“, mit der Richtung: oben, unten, Anfang, Ende). Sie ist ein abgeleiteter Wert des Subblocks, wie die Mengen, kein Prüfergebnis: Sie steht nicht im Panel *Prüfung*, nicht im Zähler der Statusleiste, nicht unter `Warnungen:` im Model Commit oder Merge-Commit, und es gibt kein Warnsymbol im Grundriss. *In Wand einpassen* bleibt als Befehl auf Wunsch (Pet Palette, Rechtsklick-Menü und neben der Benachrichtigung), ausgegraut, wo der Subblock nicht herausragt.
- **Berühren ist Pflicht.** Die Fläche des Subblocks in seinem Host (beim Fenster und bei der Tür: das Rohbaumaß, Länge entlang der Wandachse bzw. des Bogens und Höhe über der Wandunterkante) und die Fläche des Hosts (Länge mal Höhe der Wand) müssen mindestens einen Punkt gemeinsam haben; Berühren an einer Kante oder Ecke genügt. Sonst ist es ein **Validation Error** (Code `subblockDetached`, Meldung mit der ID des Subblocks und seines Hosts), der wie jeder Fehler die Änderung blockiert, den Model Commit sperrt und den Abschluss eines Merge sperrt (ADR 0011, ADR 0016).
- **Merge:** Herausragen erzeugt **keinen Widerspruch und keinen Fehler** im Ergebnis; „Einzeln passend, zusammen nicht“ ist kein Fall mehr. Die Nachbesserungen im Ergebnis (*Einpassen*, *Verschieben…*, *Weglassen*) gelten nur noch für Fehler: Überschneidung und `subblockDetached`.
- **Unverändert:** Zwei Öffnungen derselben Wand, die sich überschneiden, bleiben ein Validation Error (`openingsOverlap`). Formwerk verschiebt oder verkleinert einen Subblock nie von selbst.
- **Gilt für alle Teile eines Subblocks**, die in einem Host sitzen: beide Schenkel eines Eckfensters, die Wandtasche einer Schiebetür. Jeder Teil darf herausragen; der Subblock als Ganzes muss seinen Host berühren.
- **Die KI** sieht das Herausragen als Kennwert der Übersicht (`protrudes`, mit Richtung) und in den Regeln von `describe_type`; sie behandelt es nicht als Fehler und „repariert“ es nicht.

## Considered Options

- **Fehler wie in ADR 0016:** Ein Fenster, das über eine niedrige Brüstungswand hinausreicht, ist eine gewollte, häufige Bauweise; es zu sperren, zwingt zu Umwegen (Wand höher zeichnen, Fenster teilen).
- **Warnung wie in ADR 0014:** Markiert etwas als Problem, das keines ist, füllt das Panel *Prüfung* und den Model Commit mit Meldungen, die niemand beheben will, und erzeugt beim Merge unnötige Fragen.
- **Gar kein Hinweis:** Ein ungewollt herausragendes Fenster nach dem Kürzen einer Wand bliebe unbemerkt; die kleine Benachrichtigung im Einstellungsdialog zeigt es, ohne zu stören.
- **Herausragen ohne Grenze, auch losgelöst:** Ein Fenster ohne Berührung mit seiner Wand hat keinen Host im physikalischen Sinn und kein Loch; das ist ein kaputtes Modell.

## Consequences

- Der Code `openingDoesNotFit` als Validation Error entfällt; an seine Stelle treten der abgeleitete Wert „ragt heraus“ und der Fehler `subblockDetached`. Bestehende Tests, die den Fehler erwarten, werden umgestellt.
- Ein Projekt, das nach ADR 0016 wegen eines herausragenden Fensters nicht committet werden konnte, ist wieder committbar.
- `SceneOpening.warning` und das Warnsymbol im Grundriss für „passt nicht in die Wand“ entfallen; die UI liest die Benachrichtigung aus dem abgeleiteten Wert.
- Die Regeln von Fenster und Tür in `describe_type` und im Agent Guide nennen die neue Regel.
