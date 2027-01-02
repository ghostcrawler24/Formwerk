# Gefördertes Detail (`part`)

**Rolle:** Subblock (in Fenster oder Tür) · **Priorität:** 1 · **Stand:** Beschlossen am 29.12.2026 ([ADR 0022](../../docs/adr/0022-verschachtelung-und-promotion.md)), im Kernel gebaut mit M7 ([#643](https://github.com/ghostcrawler24/Formwerk/issues/643), [#644](https://github.com/ghostcrawler24/Formwerk/issues/644), [#645](https://github.com/ghostcrawler24/Formwerk/issues/645)), für die KI mit [#650](https://github.com/ghostcrawler24/Formwerk/issues/650), in der App bedienbar mit [#647](https://github.com/ghostcrawler24/Formwerk/issues/647), Infobox und Einstellungsdialog mit [#648](https://github.com/ghostcrawler24/Formwerk/issues/648)

Ein **gefördertes Detail** ist ein Detail von [Fenster oder Tür](fenster-tuer.md) mit eigener ID und Datei: *Detail fördern* macht z. B. den Rahmen von `window-001` zu `part-001`. Danach kann es selbst Host sein. Es ist kein Zeichenwerkzeug; angelegt wird es nur durch das Fördern.

| Detail (`parameters.part`) | Host | Feld | Anzeigename |
| --- | --- | --- | --- |
| `frame` | Fenster | `frame` | Rahmen |
| `glazing` | Fenster | `glazing` | Verglasung |
| `sill-interior` | Fenster | `sillInterior` | Fensterbank innen |
| `sill-exterior` | Fenster | `sillExterior` | Fensterbank außen |
| `door-frame` | Tür | `doorFrame` | Zarge |
| `leaf` | Tür | `leaf` | Türblatt |

- **Datei:** `objects/<oberster Block>/part-001.json` mit `role` `subblock`, `references.hostRef` und den Werten unter demselben Pfad wie vorher im Fenster. Beispiel: [`fixtures/valid-part`](../../fixtures/valid-part/objects/wall-001/part-001.json).
- **Werte:** Nur die eigenen Werte des Fensters ziehen um. Es gilt der Wert im `part` vor dem im Typ des Fensters vor dem Standardwert; das Fenster sieht vor und nach dem Fördern gleich aus. Einstellungen am Fenster und am Detail ändern dieselben Werte.
- **Vom Host:** Layer, Geschoss, Umbau-Status, Sichtbarkeit und AI-Lock. Eigene Mengen hat das Detail nicht, die zählt das Fenster; sein Hüllquader ist der des Fensters.
- **Fördern** geht nur mit einem Detail, das das Fenster hat (Fensterbank an, kein leeres Fenster), und nur einmal.
- **Nicht ausschalten:** Fensterbank aus, leeres Fenster und ein Typ ohne das Detail sind gesperrt; die Meldung verweist auf *Detail zurücknehmen*.
- **Typ:** *Typ zuweisen*, *Als Typ speichern*, *In Typ übernehmen* und *Auf Typ zurücksetzen* am Fenster rechnen die Werte seiner Details ein; die Details bleiben gefördert. *In Typ übernehmen* und *Auf Typ zurücksetzen* gehen für die Werte des Details auch am Detail selbst und wirken wie am Fenster. *Typ zuweisen* und *Als Typ speichern* sind am Detail gesperrt, weil ein Typ das ganze Fenster beschreibt; die Meldung nennt das Fenster.
- **Löschen** des Details nimmt es zurück und löscht alles, was in ihm sitzt, in einem Undo Step; seine Werte stehen danach wieder im Fenster. Ist das Fenster mit ausgewählt, wird es mit allen Details gelöscht.
- **Spiegeln und Kopien:** *Links/rechts spiegeln* am Fenster tauscht auch die Rahmenbreiten im geförderten Rahmen, ebenso *Spiegeln* der Wand ([#654](https://github.com/ghostcrawler24/Formwerk/issues/654)). Beim Kopieren, Multiplizieren, Einfügen und Kopieren auf andere Geschosse bekommt jede Kopie eigene Details mit eigenen Werten; beim Verschieben, Teilen und Spiegeln der Wand gehen die Details mit.
- **Merge** ([#645](https://github.com/ghostcrawler24/Formwerk/issues/645)): Die Werte eines Details vergleicht der Merge an einer Stelle, gleich ob sie auf einer Seite noch im Fenster stehen; ändern beide dieselbe Breite, fragt er nach dieser Breite. Fördern beide Seiten dasselbe Detail, bleibt ein `part`, und die Subblocks des anderen hängen um. Nahm eine Seite es zurück und änderte oder füllte die andere es, entscheidet der Nutzer. Pull und *Aus Branch übernehmen* halten es ebenso.
- **Zurücknehmen** geht nur ohne eigene Subblocks. Wurde nichts geändert, ist die Datei des Fensters danach Zeichen für Zeichen wie vorher; die ID bleibt stillgelegt.
- **Validation Errors:** zwei `part` desselben Details (`duplicatePart`), das Feld noch im Fenster (`detailInHost`), ein unbekanntes Detail, ein Host der falschen Art, ein Host ohne das Detail und Felder, die der Host bestimmt.

## Bedienung

Gebaut mit [#647](https://github.com/ghostcrawler24/Formwerk/issues/647), Code: `app/src/workspace/DetailActions.tsx`; Infobox und Einstellungsdialog mit [#648](https://github.com/ghostcrawler24/Formwerk/issues/648).

- **Detail fördern** steht bei einem gewählten Fenster oder einer Tür in der Topbar (Grundriss und 3D), in der Pet Palette am Körper und im Kontextmenü des Grundrisses. Ein Dialog nennt die Details, die das Bauteil hat und die nicht gefördert sind. Danach ist das neue Detail ausgewählt.
- **Direkt am Detail:** Ein Rechtsklick in 3D nennt die Details einzeln (*Rahmen fördern*), das getroffene zuerst. Ein Rechtsklick auf die Zeile in *Bauteile* nennt sie ebenso.
- **Mehrere Öffnungen:** Die Aktion ist gesperrt und sagt warum. Jede Öffnung hat eigene Details; was für mehrere gilt, gehört in ihren Typ.
- **Mit dem Host gewählt:** Ist auch das Fenster, die Tür oder die Wand gewählt, in der ein Detail sitzt, sperrt das Detail nichts: *Drehen*, *Spiegeln*, *Multiplizieren*, *Erhöhen* und die Aktionen der Öffnung gelten dem Host, und das Detail geht mit. Für eine Freiform oder ein Objekt in einem Bauteil gilt dasselbe, auch wenn ein Host weiter oben gewählt ist. Ohne seinen Host sind sie gesperrt; auch Strg+E, Strg+M und Strg+U nennen dann den Grund.
- **Im Grundriss** ist die Öffnung als Ganzes gezeichnet: Ist genau ein Detail gewählt, gelten ein Klick auf sein Fenster oder seine Tür (Pet Palette) und ein Rechtsklick darauf (Kontextmenü) dem Detail. Die Pet Palette bietet dann auch **Host auswählen**, das mit einem Klick zur Öffnung führt; ein Doppelklick öffnet wie immer die Einstellungen der Öffnung.
- **Detail zurücknehmen** steht bei einem gewählten Detail an denselben Stellen, danach ist sein Fenster ausgewählt. Sitzt noch etwas darin, ist die Aktion gesperrt und nennt es; im Kontextmenü steht der Grund unter dem Eintrag. Mehrere Details nimmt *Löschen* zurück, der Hinweis nennt sie.
- **Infobox** ([#648](https://github.com/ghostcrawler24/Formwerk/issues/648), `app/src/workspace/PartInfobox.ts`), im Grundriss und in 3D: Ein gewähltes Detail zeigt, welches es ist, seinen Host mit **Host auswählen**, den Typ des Hosts und nur seine eigenen Felder, mit den Bedingungen des Fensters oder der Tür. Es sind dieselben Werte wie in der Infobox des Fensters. Werte aus dem Typ sind gepunktet unterstrichen, der Tooltip nennt den Typ; überschriebene haben *In Typ übernehmen* und *Auf Typ zurücksetzen*. Passen die Felder nicht nebeneinander, bricht die Infobox in Zeilen um, statt seitwärts zu rollen.
- **Einstellungsdialog** ([#648](https://github.com/ghostcrawler24/Formwerk/issues/648), `PartSettings.ts`, `PartHostNote.tsx`; Strg+T oder *Eigenschaften*): dieselben Felder und die Beschreibung, darüber Host und Typ; Werte aus dem Typ tragen „aus dem Typ“. *Host auswählen* schließt den Dialog. Mehrere Details desselben Namens ändert man zusammen; bei verschiedenen Details bleibt die Beschreibung, zusammen mit Fenstern oder Türen bleiben die gemeinsamen Felder.
- **View auf Branch:** Infobox und Dialog zeigen die Werte des Branch, nur lesbar; in der 3D-View eines Branch nur die Infobox.

### Detail fördern
<!-- Stichwörter: Rahmen, Verglasung, Fensterbank, Zarge, Türblatt, eigenes Bauteil -->
Rahmen, Verglasung und Fensterbänke eines Fensters sowie Zarge und Türblatt einer Tür lassen sich zu eigenen Bauteilen machen. Fenster oder Tür wählen, dann **Detail fördern** in der Topbar (Grundriss und 3D), in der Pet Palette oder im Kontextmenü des Grundrisses; ein Dialog nennt die Details, die noch nicht gefördert sind. Ein Rechtsklick in 3D oder auf die Zeile im Panel *Bauteile* nennt sie einzeln, z. B. *Rahmen fördern*. Danach ist das Detail ausgewählt, und die Öffnung sieht aus wie vorher. Das geht nur mit einer Öffnung auf einmal; was für mehrere gilt, gehört in ihren Typ.

### Gefördertes Detail wählen und einstellen
<!-- Stichwörter: Infobox, Host auswählen, Einstellungen -->
In 3D wählt ein Klick auf den geförderten Rahmen das Detail; das Fenster wählt man über seine übrigen Teile, den Grundriss, die Bauteil-Liste oder **Host auswählen** in der Infobox. Ist das Detail gewählt, öffnet ein Klick auf das Fenster im Grundriss die Pet Palette des Details, auch sie mit **Host auswählen**. Infobox und Einstellungsdialog zeigen nur die Werte des Details; am Fenster ändert man dieselben. Werte aus dem Typ sind als solche erkennbar und lassen sich zurücksetzen. Layer, Geschoss und Umbau-Status hat das Detail vom Fenster. In das Detail kann man mit *In Block aufnehmen* weitere Bauteile setzen.

### Detail zurücknehmen
<!-- Stichwörter: Förderung aufheben -->
Das Detail wählen, dann **Detail zurücknehmen**: Seine Werte stehen wieder im Fenster bzw. in der Tür. Sitzt noch etwas darin, ist die Aktion gesperrt und nennt es. *Löschen* nimmt ein Detail ebenfalls zurück und löscht, was darin sitzt; so gehen auch mehrere auf einmal. Ein gefördertes Detail lässt sich nicht abschalten, z. B. die Fensterbank: erst zurücknehmen.

## KI

- **Anlegen und Bearbeiten:** `changeObjectParameters` ändert die Werte des Details, am Detail und am Fenster. `promotePart` (`entityId` des Fensters oder der Tür, `part` mit dem Namen des Details) fördert, `demotePart` (`entityId` des Details) nimmt zurück ([#650](https://github.com/ghostcrawler24/Formwerk/issues/650)). Die Antwort nennt die neue ID; spätere Einträge desselben Vorschlags dürfen sie benutzen, z. B. um das Detail zu ändern oder etwas hineinzusetzen, und hängen dann vom Fördern ab. Ebenso hängt das erneute Fördern vom Zurücknehmen ab, und das Zurücknehmen vom Eintrag, der das Detail geleert hat. Ein AI Patch auf die Werte verweist auf `changeObjectParameters`, einer auf `parameters.part` auf `demotePart`; `hostPosition` ändert kein Patch.
- **Sperre:** Ist das Fenster für die KI gesperrt, gilt das auch für seine Details: Fördern, Zurücknehmen und Werte ändern fragen erst den Nutzer nach dem Fenster.
- **Erkennen:** Die Übersicht nennt das Detail als `part` mit seinem Host und den Kennwerten `part` und wenigen Maßen; `select_by_criteria` findet es mit `type` `part` oder `host`, seit [#650](https://github.com/ghostcrawler24/Formwerk/issues/650) auch mit dem Kriterium `part`: `part is frame` trifft alle geförderten Rahmen (Werte wie in der Tabelle oben, `is` und `isNot`). Das Kriterium gilt auch in Kriterien-Sets.
- **Verständnis:** `describe_type part` und der Agent Guide nennen Felder und Regeln, `describe_type window` und `door` die förderbaren Details, `describe_type Promotion` den Begriff.
- **Testauftrag:** `rahmen-foerdern` (Meilenstein `M7`): den Rahmen eines Fensters fördern und die Host-Kette nennen.
- **Im Panel:** *Suchen & Auswählen* bietet beim Kriterium *Typ* auch „Detail“ an, dazu das Feld *Detail* („Detail ist Rahmen“).

## Feldtabelle

Die Parameterliste eines `part` (`object_parameter_list` nach der ID): `part`, die Felder seines Details und `description`. Beschriftung, Gruppe, Art, Grenzen, Bedingungen innerhalb des Details und Standardwerte sind die der [Feldtabelle Fenster](fenster-tuer.md#feldtabelle-fenster) bzw. [Tür](fenster-tuer.md#feldtabelle-tür); die Werte stehen im Record unter demselben Pfad. `parameters.part` (*Detail*, Gruppe *Allgemein*) ist nur lesbar.

| `parameters.part` | Schlüssel des Details | Gruppe |
| --- | --- | --- |
| `frame` | `frame.sides`, `frame.width`, `frame.widths.top`, `.bottom`, `.left`, `.right`, `frame.depth`, `frame.materialRef` | Rahmen |
| `glazing` | `glazing.thickness`, `glazing.materialRef`, `glazing.panes` | Verglasung |
| `sill-interior` | `sillInterior.projection`, `.thickness`, `.sideOverhang`, `.materialRef` | Fensterbank |
| `sill-exterior` | `sillExterior.projection`, `.thickness`, `.sideOverhang`, `.materialRef` | Fensterbank |
| `door-frame` | `doorFrame.kind`, `.width`, `.depth`, `.materialRef` | Zarge |
| `leaf` | `leaf.kind`, `leaf.thickness`, `leaf.materialRef`, `leaf.cutout.x`, `.y`, `.width`, `.height`, `.glazing`, `leaf.panels.rows`, `.columns`, `.stileWidth`, `.depth` | Türblatt |

Die Schalter `sillInterior` und `sillExterior`, die Teilung (`division`), der Eckpfosten (`corner.post`) sowie Art, Bodenluft und Griff der Tür bleiben Felder des Fensters bzw. der Tür.

## Flächennamen

Ein `part` hat keinen eigenen Körper: Seine Flächen sind Gruppen im Mesh seines Fensters oder seiner Tür, mit unveränderten Namen ([ADR 0007](../../docs/adr/0007-flaechen-tragen-namen.md#nachtrag-m53-29122026-flächennamen-je-art)). Die Szene nennt sie je Detail in `SceneMesh.parts` (`entityId`, `groups`, `aiAccess`, `proposed`).

| `parameters.part` | Gruppen |
| --- | --- |
| `frame` | `frame` (auch der Eckpfosten), `mullion`, `transom`, `sash` |
| `glazing` | `glass` |
| `sill-interior`, `sill-exterior` | wie der Name des Details |
| `door-frame` | `door-frame` |
| `leaf` | `leaf`, `leaf-glass` |

## Mengen

Ein `part` hat keine eigenen Mengen; die des Fensters bzw. der Tür zählen es mit und ändern sich durch das Fördern nicht (siehe [Mengen](fenster-tuer.md#mengen)). Sein Hüllquader ist der des Fensters.

## Voreinstellung

Keine, es gibt kein Werkzeug.
