# Typen mit Überschreibung

Fenster und Türen teilen ihre Werte über **Typen**: CAD-Attribute in `cad/window-types.json` (IDs `window-type-001` …) und `cad/door-types.json` (`door-type-001` …), je Eintrag `id`, `code` (Kürzel, `F01`, `T01` …), `name` und `values`. Ein Fenster nennt seinen Typ in `references.typeRef`. Der Project Kernel löst jeden Wert an **einer** Stelle auf: **Wert am Fenster vor Wert im Typ vor Standardwert der Feldtabelle.** „Überschrieben“ heißt, das Feld steht in der Datei des Fensters; was dort fehlt, kommt aus dem Typ, was auch dort fehlt, ist der Standardwert. Ein Fenster ohne Typ trägt alle Werte selbst, wie vor M5.

`values` spiegelt die Pfade unter `parameters` des Fensters (`values.frame.width` zu `parameters.frame.width`), und welche Felder ein Typ hat, folgt aus der **Feldtabelle** des Fensters bzw. der Tür (`component/window/fields.rs`, `component/door/fields.rs`): jedes Feld außer denen der Gruppen *Lage*, *Maße* und *Höhe*, den Seiten (`exteriorSide`, `hingeSide`, `swingSide`), den berechneten Werten, dem Layer und dem Typ selbst. Ein Feld, das ein späteres Ticket der Tabelle hinzufügt (Teilung, Laibung, Türblatt …), ist damit ohne weitere Zeile ein Wert des Typs, und Editor, Prüfung und Auflösung lesen es mit. Der aufgelöste Record (`component/types.rs::resolved`) ist, was Parameterliste, Prüfung und die typisierten Öffnungsparameter lesen; die Geometrie sieht keinen Typ ([ADR 0004](0004-typisierte-wandparameter-vom-kernel.md)).

Der Typ steht im **Cache-Key** jedes Fensters, das ihn nennt, und damit in dem seiner Wand. Eine Änderung am Typ ändert genau die Datei der Typen; alle Fenster, die den Wert nicht überschreiben, werden neu gebaut, und der Diff zeigt eine Zeile am Typ.

**Typ zuweisen** (das Feld *Typ* im Dialog, in der Infobox und in den Werkzeug-Voreinstellungen) setzt `typeRef` und nimmt dem Fenster alle Werte, die ein Typ hält: Es übernimmt dann Rahmen, Teilung, Verglasung, Fensterbank und Laibung des Typs. **Kein Typ** schreibt die aufgelösten Werte in die Datei des Fensters, es sieht danach aus wie vorher. Gebaut im Ticket [#344](https://github.com/ghostcrawler24/Formwerk/issues/344) aus der Spec [#302](https://github.com/ghostcrawler24/Formwerk/issues/302); *In Typ übernehmen*, *Auf Typ zurücksetzen* und *Als Typ speichern* gebaut mit [#345](https://github.com/ghostcrawler24/Formwerk/issues/345). Mit [#346](https://github.com/ghostcrawler24/Formwerk/issues/346): Wird ein benutzter Typ gelöscht, schreibt dieselbe Änderung seine Werte in jedes Fenster, das ihn nennt (so wie *Kein Typ*), und entfernt dessen `typeRef`; der Standardsatz F01–F03 und T01–T03 liegt als Daten im Kernel und kommt nur in neue Projekte.

**Mechanik wird allgemein ([ADR 0020](0020-grundsaetze-des-node-graphen.md), 23.11.2026):** Die Auflösung „Wert am Bauteil vor Wert im Typ vor Standardwert“ gilt künftig für jede Bauteilart (`component/types.rs` statt `component/opening/types.rs`, M5.3); ob eine Art Typen hat und welche Felder dazugehören, entscheidet ihr Spec.

## Considered Options

- **Kopie statt Verweis** (wie eine Node-Vorlage): Eine Änderung am Typ erreichte die Fenster nie, der Diff zeigte jedes Fenster. Typen sind gerade dafür da, dass eine Änderung überall wirkt.
- **Typ als eigene Feldtabelle**: Jedes neue Feld des Fensters bräuchte eine zweite Zeile im Typ, Grenzen und Bedingungen stünden doppelt. Die Tabelle des Fensters bleibt die eine Quelle.
- **Überschreibung als eigene Liste** (z. B. `overrides: ["frame.width"]`): Die Datei sagte dasselbe zweimal und könnte sich widersprechen. Dass ein Wert in der Datei steht, ist die Überschreibung.

## Consequences

- Die Felder einer Gruppe, die zum Typ gehört, liegen in der Datei des Fensters nur, wenn es sie überschreibt; ein neues Fenster mit Typ aus den Voreinstellungen hat nur Lage, Maße, Höhe, Seite und Layer.
- Ein Schalter, der in der Datei als Objekt steht (Fensterbank, Teilung), wird mit dem Typ eingeschaltet; ausgeschaltet überschreibt ihn das Fenster mit `null` in seiner Datei (#345).
- Ein Verweis auf einen fehlenden Typ ist ein Validation Error (`window window-001 references.typeRef references missing Window Type window-type-009`); ein Typ, den ein Fenster nennt, wird darum beim Löschen zuerst aus den Fenstern aufgelöst (#346).
- Das Kürzel ist die nächste Nummer nach dem höchsten Kürzel des Musters (`F{nn}`, `T{nn}`, Daten der Anmeldung im Modul der Art); Lücken werden nicht gefüllt. M21 ersetzt es durch seine Nummerierung.

## Nachtrag M5.3 (29.12.2026): Typen für alle Arten

- **Gebaut mit [#550](https://github.com/ghostcrawler24/Formwerk/issues/550):** Die Mechanik steht in `component/types.rs` und kennt keine Bauteilart. Zuweisen, Auflösen, Übernehmen, Zurücksetzen, Löschen und Standardsatz fragen die Anmeldung der Art.
- **Eine Art meldet ihre Typen an**, indem ihr Modul mit `ComponentModule::types` eine `ComponentTypes` liefert ([ADR 0010](0010-modul-pro-bauteilart.md)): die Bauteilart, die Art der CAD-Attribute mit den Einträgen, das Muster des Kürzels (`F{nn}`), den Zugang zur Feldtabelle, die Gruppen und Schlüssel, die am Bauteil bleiben, und den Standardsatz eines neuen Projekts. Eine zweite Liste der Typ-Felder gibt es nicht: Was nicht am Bauteil bleibt, hat der Typ.
- **Typen haben heute Fenster und Tür.** Wand, Decke, Freiform und Objekt haben keine. Ob eine neue Art welche bekommt, entscheidet ihr Spec.
- **Außerhalb des Moduls** braucht eine Art mit Typen ihre CAD-Attribut-Art mit Datei und Tabelle (`cad_attributes.rs`, `cad_attribute_table.rs`) und ihr Kriterium in `criteria.rs`.
