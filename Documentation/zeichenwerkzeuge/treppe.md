# Treppe (`stair`)

**Rolle:** Block · **Priorität:** 1 · **Stand:** **Gebaut** mit M6 (Spec [#574](https://github.com/ghostcrawler24/Formwerk/issues/574), [Demo](#demo)). Beschlossen am 12.10.2026 für das MVP, Parameter beschlossen am 15.10.2026; als Bauteilart gebaut mit [#603](https://github.com/ghostcrawler24/Formwerk/issues/603) (Felder, Steigungen, Prüfung, Mengen), Körper der massiven Treppe mit [#605](https://github.com/ghostcrawler24/Formwerk/issues/605), Grundriss mit [#606](https://github.com/ghostcrawler24/Formwerk/issues/606), Wangentreppe mit [#607](https://github.com/ghostcrawler24/Formwerk/issues/607); anlegen und bearbeiten mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604); Zeichenwerkzeug und Infobox mit [#609](https://github.com/ghostcrawler24/Formwerk/issues/609); Lauflinie, Knicke und Laufbreite in der Pet Palette mit [#610](https://github.com/ghostcrawler24/Formwerk/issues/610); Handlauf mit [#608](https://github.com/ghostcrawler24/Formwerk/issues/608); gewendelte Stufen und Spindeltreppe (experimentell) mit [#611](https://github.com/ghostcrawler24/Formwerk/issues/611)

Die Treppe gehört ins MVP. Bisher war sie zurückgestellt und sollte durch ein importiertes Objekt oder einen Grundkörper ersetzt werden (ADR [0102](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0102-mvp-defers-dedicated-stair-object-type.md)). Der [Nachtrag zu ADR 0102](../mvp.md#nachtrag-zu-adr-0102-treppe) ersetzt diesen Beschluss: Die Treppe ist eine eigene Bauteilart.

- **Formen:** gerade, L und U mit Podest. **Gewendelte Stufen und Spindeltreppe** sind **experimentell** im MVP ([Gewendelte Stufen](#gewendelte-stufen), [Spindeltreppe](#spindeltreppe)).
- **Zeichnen** wie in ArchiCAD über die **Lauflinie** als Polylinie. Die Treppenform ergibt sich aus ihr. Die Lauflinie liegt in der Mitte, links oder rechts des Laufs.
- **Laufbreite.**
- **Geschosskopplung:** Die Treppe reicht vom Bezugsgeschoss bis zum oberen Geschoss, jeweils mit Versatz. Ändert sich die Geschosshöhe, werden die Steigungen neu berechnet, wie die Wand mit `topStorey`.
- **Steigung und Auftritt:** wahlweise über eine **Zielsteigung** oder über die **Schrittmaßregel** (2 Steigungen + 1 Auftritt). Die Anzahl Steigungen wird berechnet; alles lässt sich überschreiben.
- **Konstruktionsart:** massiv (Laufplatte) oder Wangentreppe. Holmtreppen kommen später.
- **Stufen:** Trittstufendicke, Unterschneidung, Setzstufe offen oder geschlossen (mit Dicke), Baustoff.
- **Podeste:** automatisch an jedem Knick der Lauflinie. Standardlänge = Laufbreite, einstellbar.
- **Handlauf:** einfacher Handlauf als optionaler Node (Seite, Höhe, Profil, Abstand zur Wand, Baustoff). Das **Geländer** kommt später (siehe [Zurückgestellte Werkzeuge](zurueckgestellt.md)).
- **Deckenausschnitt** (beschlossen am 23.11.2026, ersetzt den Knopf „Deckenausschnitt erzeugen“): Die Treppe schreibt nie in die Datei der Decke, und kein Node der Treppe ändert sie. In M6 zeichnet man den Ausschnitt **von Hand** als [Aussparung](decke.md#aussparungen-deckenausschnitt) der Decke, ohne Verknüpfung mit der Treppe. Mit M20 kommt er als [Durchbruch](oeffnung.md) **bei der Decke** mit einem *Element-Verweis* auf die Treppe und passt sich ihr dann an.
- **Darstellung im Grundriss:** Bruchlinie auf Schnitthöhe der View, Lauflinie mit Pfeil und Punkt am Antritt, Teil oberhalb der Schnitthöhe gestrichelt, Stufennummern wählbar (siehe [Grundriss](#grundriss)).
- **Verknüpfung** mit anderen Elementen wie bei allen Werkzeugen (siehe [Verknüpfung](zeichenwerkzeuge-README.md#verknüpfung)); mit der Decke darüber nicht in M6 (siehe *Deckenausschnitt*).
- **Nodes:** alle Parameter unter [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#treppe).

## Bedienung

### Treppe anlegen
<!-- Stichwörter: Stiege, zeichnen, setzen, Lauflinie, Podest, Steigung, Auftritt, Laufbreite, Rechteck, neue Treppe -->
1. Werkzeug **Treppe** (Taste T) einschalten. Die Treppe führt vom aktiven Geschoss zum nächsten darüber; ein anderes wählt das Feld *Oberes Geschoss* der Infobox. Gibt es keines darüber, zuerst unter *Geschosse* eines anlegen.
2. Methode in der Infobox wählen: *Einzeln* oder *Rechteck*.
3. *Einzeln*: die Lauflinie Punkt für Punkt vom Antritt zum Austritt klicken; jeder Knick ergibt ein Podest, so entstehen L- und U-Treppen. Doppelklick oder Enter beendet, Backspace nimmt den letzten Punkt zurück. *Rechteck*: zwei gegenüberliegende Ecken ergeben eine gerade Treppe entlang der längeren Seite.
Anzahl Steigungen und Auftritt berechnet Formwerk aus der Höhe zwischen den Geschossen; der Hinweis nennt sie beim Zeichnen oder den Grund, warum dort keine Treppe möglich ist.
Der Grundriss zeigt die Treppe bis zur Bruchlinie durchgezogen und darüber gestrichelt, die 3D-Ansicht ihre Stufen. Den Ausschnitt in der Decke darüber zeichnet man als Aussparung der Decke. Auch die KI legt Treppen an (Tab **KI**, Modus *Approval* oder *Full Access*).

### Treppe einstellen und bearbeiten
<!-- Stichwörter: Breite, Konstruktion, massiv, Wangentreppe, Wange, Setzstufe, Unterschneidung, Handlauf, Stufennummern, überschreiben -->
Lage der Lauflinie, Laufbreite, Geschosse, Steigung und Konstruktionsart (massiv oder Wangentreppe) der ausgewählten Treppe stehen in der Infobox, alle Werte im Einstellungsdialog (Strg+T): auch Stufen, Podest, Wangen, Handlauf (Seite, Höhe, Abstand zur Wand), Baustoffe und Stufennummern. Dort überschreiben zwei Felder die berechneten Steigungen und den Auftritt; ein leeres Feld setzt sie zurück. Verschieben, Drehen, Spiegeln, Erhöhen und Multiplizieren wirken wie bei der Wand.

Im Grundriss zeigt eine ausgewählte Treppe Hotspots an den Punkten ihrer Lauflinie. Klicke einen Punkt an und dann seine neue Lage, oder wähle in der Pet Palette *Knick löschen*. Ein Klick auf die Lauflinie dazwischen fügt einen Knick mit Podest ein. Ein Klick auf eine Laufkante ändert die Breite, auch getippt; die Lauflinie bleibt dabei liegen. Der Hinweis unten nennt Steigungen und Auftritt oder sagt, warum dort keine Treppe möglich ist.

Im Tab **KI** geht das auch auf Zuruf, z. B. „mach sie 1,20 m breit“, „Steigung höchstens 17 cm“ oder „mach eine L-Treppe daraus“. In *Approval* zeigt die Vorschau die neue Treppe, bis du annimmst; *Rückgängig* nimmt alles in einem Schritt zurück. Die KI findet Treppen auch und nennt Steigung und Auftritt, in *Ask* ohne etwas zu ändern. Eine für die KI gesperrte Treppe ändert sie nur mit deiner Erlaubnis.

### Wendeltreppe, gewendelte Stufen und Spindeltreppe
<!-- Stichwörter: Wendelstufen, Keilstufen, Spindel, Säule, Drehsinn, Drehwinkel, rund, Form -->
Beide Formen sind experimentell. Wähle sie im Feld *Form* der Infobox oder des Einstellungsdialogs (Strg+T), vor dem Zeichnen oder an der ausgewählten Treppe.
*Gewendelt*: wie eine Treppe mit Podest zeichnen; an jedem Knick liegen dann Keilstufen statt des Podests.
*Spindel*: zwei Klicks, zuerst der **Antritt**, dann die **Mitte** der Säule. Ihr Abstand ist der Radius der Lauflinie; er muss für die halbe Laufbreite und die Säule reichen. *Drehsinn* und *Drehwinkel* stehen in der Infobox. Eine Treppe mit Knicken lässt sich erst umstellen, wenn die Knicke gelöscht sind.

## Normprüfung

- **Beim Zeichnen gibt es keine Warnungen** zu Normen.
- **Später** (nach dem MVP) kommt eine eigene Funktion **Normprüfer**. Sie markiert Elemente visuell: **rot** = verstößt gegen die Norm, **gelb** = nahe an der Grenze. Geprüft würden z. B. Steigung, Auftritt, Schrittmaß, Laufbreite und Kopfhöhe, mit Grenzwerten in den Einstellungen und Standardwerten für die Schweiz.

## Datei und Felder

Gebaut mit [#603](https://github.com/ghostcrawler24/Formwerk/issues/603). Eine Treppe ist ein Block in `objects/stair-001/object.json` mit `type` `stair`; Beispiel: [`fixtures/valid-stair`](../../fixtures/valid-stair/objects/stair-001/object.json). Gespeichert ist nur, was man eingibt. Höhe, Steigungen, Auftritt, Läufe und Podeste berechnet der Kernel und speichert sie nie, auch keine Höhenlage `z`.

Die **Lauflinie** ist kein Parameter, sondern die Lage: `placement.walkingLine`, eine Liste von Punkten `[x, y]` in Metern vom Antritt unten zum Austritt oben, mit `placement.coordinateFrame` `project`. Bei einer [Spindeltreppe](#spindeltreppe) sind es genau zwei Punkte: der **Antritt** und die **Mitte** der Säule.

## Feldtabelle

Die Parameterliste der Treppe (`parameter_list("stair")`), Längen in m. Fehlt ein Feld, gilt der Standardwert der Tabelle. Er ist zugleich der Wert einer neuen Treppe. Wo der Spec die Zahl offen ließ, steht ein in der Schweiz für Treppen in Wohnungen üblicher Wert.

| Schlüssel | Beschriftung | Gruppe | Art, Grenzen, Bedingung | Standard (neue Treppe) | im Record |
| --- | --- | --- | --- | --- | --- |
| `form` | Form | Geometrie | Auswahl `landing` (Mit Podest), `winder` (Gewendelt), `spiral` (Spindel); die letzten zwei experimentell ([#611](https://github.com/ghostcrawler24/Formwerk/issues/611)) | `landing` | `parameters.form` |
| `walkingLineSide` | Lage der Lauflinie | Geometrie | Auswahl `center` (Mitte), `left` (Links, an der linken Kante), `right` (Rechts), aufwärts gesehen | `center` | `parameters.walkingLineSide` |
| `width` | Laufbreite | Geometrie | Länge > 0; das Außenmaß, auch mit Wangen | 1.00 m | `parameters.width` |
| `spiral.turn` | Drehsinn | Geometrie | Auswahl `left` (Links herum, die Säule liegt links), `right` (Rechts herum), aufwärts gesehen; nur bei `form` = `spiral` | `left` | `parameters.spiral.turn` |
| `spiral.angle` | Drehwinkel | Geometrie | Winkel > 0 in Grad, vom Antritt bis zum Austritt; nur bei `form` = `spiral` | 360° | `parameters.spiral.angle` |
| `baseStorey` | Bezugsgeschoss | Geschosse | Verweis auf einen Storey; nicht in den Werkzeug-Voreinstellungen | das Geschoss, auf dem gezeichnet wird | `references.baseStorey` |
| `baseOffset` | Versatz | Geschosse | Länge | 0 | `parameters.baseOffset` |
| `topStorey` | Oberes Geschoss | Geschosse | Verweis auf einen Storey, Pflicht; höher als das Bezugsgeschoss; ohne Wert in den Werkzeug-Voreinstellungen | das nächste über dem Bezugsgeschoss (Werkzeug) | `references.topStorey` |
| `topOffset` | Versatz oben | Geschosse | Länge | 0 | `parameters.topOffset` |
| `riserMode` | Steigung nach | Steigung | Auswahl `targetRiser` (Zielsteigung), `stepRule` (Schrittmaßregel) | `targetRiser` | `parameters.riserMode` |
| `targetRiser` | Zielsteigung | Steigung | Länge > 0; nur bei `riserMode` = `targetRiser` | 0.175 m | `parameters.targetRiser` |
| `stepRule` | Schrittmaß | Steigung | Länge > 0, 2 Steigungen + 1 Auftritt; nur bei `riserMode` = `stepRule` | 0.63 m | `parameters.stepRule` |
| `riserCountOverride` | Steigungen überschreiben | Steigung | ganze Zahl ab 2, darf leer sein | – (berechnet) | `parameters.riserCountOverride` |
| `goingOverride` | Auftritt überschreiben | Steigung | Länge > 0, darf leer sein | – (berechnet) | `parameters.goingOverride` |
| `totalHeight`, `riserCount`, `riserHeight`, `going`, `runLength` | Gesamthöhe, Anzahl Steigungen, Steigungshöhe, Auftritt, Lauflänge (ohne Podeste) | Steigung | berechnet, nur lesbar; nicht in den Werkzeug-Voreinstellungen | – | nie gespeichert |
| `construction` | Konstruktionsart | Konstruktion | Auswahl `solid` (Massiv, mit Laufplatte), `stringer` (Wangentreppe) | `solid` | `parameters.construction` |
| `waist.thickness`, `waist.materialRef` | Dicke, Baustoff Laufplatte | Konstruktion | Länge > 0, quer zur Neigung; Baustoff; nur bei `construction` = `solid` | 0.18 m, „Allgemein“ | `parameters.waist` |
| `stringer.side`, `stringer.height`, `stringer.thickness`, `stringer.materialRef` | Seite, Höhe, Dicke, Baustoff Wange | Konstruktion | Auswahl `both`, `left`, `right`; Längen > 0, die Höhe quer zur Neigung, die Dicke quer zum Lauf ([Wangen](#wangen)); Baustoff; nur bei `construction` = `stringer` | `both`, 0.30 m, 0.05 m, „Allgemein“ | `parameters.stringer` |
| `tread.thickness`, `tread.nosing`, `tread.materialRef` | Dicke Trittstufe, Unterschneidung, Baustoff Stufe | Stufen | Länge > 0; Länge ≥ 0; Baustoff | 0.04 m, 0.03 m, „Allgemein“ | `parameters.tread` |
| `riser.closed`, `riser.thickness` | Setzstufe geschlossen, Dicke Setzstufe | Stufen | ja/nein; Länge > 0, nur wenn geschlossen | ja, 0.02 m | `parameters.riser` |
| `landing.length` | Podestlänge | Podest | Länge > 0 an der Außenkante, darf leer sein | – (Laufbreite) | `parameters.landing.length` |
| `landing.thickness`, `landing.materialRef` | Dicke, Baustoff Podest | Podest | Länge > 0; Baustoff | 0.20 m, „Allgemein“ | `parameters.landing` |
| `handrail.enabled` | Handlauf | Handlauf | ja/nein; die übrigen Felder des Handlaufs gelten nur mit ja | nein | `parameters.handrail.enabled` |
| `handrail.side`, `handrail.height`, `handrail.wallOffset`, `handrail.materialRef` | Seite, Höhe, Abstand zur Wand, Baustoff Handlauf | Handlauf | Auswahl `both`, `left`, `right`; Höhe > 0 der Oberkante über der Vorderkante der Stufen; lichter Abstand ≥ 0 zur Kante der Treppe ([Handlauf](#handlauf)); Baustoff | `both`, 0.90 m, 0.05 m, „Allgemein“ | `parameters.handrail` |
| `handrail.profileRef` | Profil Handlauf | Handlauf | Projekte haben noch keine Profile (M11.2), darum ist jeder Wert ein Validation Error | – (Standardprofil: Rundrohr 42 mm) | `parameters.handrail.profileRef` |
| `plan.numbers` | Stufennummern | Darstellung | ja/nein, im Grundriss | nein | `parameters.plan.numbers` |
| `layerRef`, Schnittkontur, Umbau-Status | wie bei jedem Bauteil | Darstellung | | Layer „Wand“, sonst der erste | wie bei jedem Bauteil |

Eine neue Treppe bekommt als Baustoff jedes Teils den Baustoff „Allgemein“; ohne `materialRef` hat das Teil keinen. Werte eines Teils, das gerade nicht gilt (z. B. `waist` bei einer Wangentreppe), bleiben im Record stehen und wirken nicht.

## Aufteilung der Lauflinie

Läufe, Podeste und Stufen berechnet eine einzige Stelle, [`stair/layout.rs`](../../crates/project-kernel/src/component/stair/layout.rs) (`StairLayout`). Körper, Grundriss, Mengen und Prüfung lesen sie von dort.

- **Anzahl Steigungen:** Gesamthöhe ÷ Zielsteigung, aufgerundet, so dass keine Steigung höher ist. Bei der Schrittmaßregel die Anzahl, bei der 2 Steigungen + 1 Auftritt am nächsten beim Schrittmaß liegen. Eine überschriebene Anzahl gewinnt. Höchstens 500.
- **Stufen:** Die letzte Steigung führt auf das obere Geschoss. Eine Treppe hat darum eine Trittstufe weniger als Steigungen, und jedes Podest ersetzt eine weitere.
- **Auftritt:** für alle Stufen gleich: Lauflänge ohne Podeste ÷ Anzahl Trittstufen. Ein überschriebener Auftritt gewinnt; der letzte Lauf endet dann, wo seine Stufen enden, vor oder nach dem gezeichneten Austritt.
- **Podest:** an jedem Knick. Es ist an seiner Außenkante `landing.length` lang und reicht mindestens bis zur Innenecke. Ein Lauf zwischen zwei Podesten braucht mindestens drei Steigungen; ist dafür kein Platz, werden beide zu einem Podest (Halbpodest der U-Treppe).
- **Verteilung:** Die Trittstufen gehen einzeln an den Lauf mit dem meisten Platz für eine weitere; bei Gleichstand an den längeren, dann an den unteren. Der Auftritt ist der größte, der in alle Läufe passt; was in einem Lauf übrig bleibt, verlängert das Podest daneben.
- Ändert sich die Geschosshöhe, ergeben sich neue Steigungen und ein neuer Cache Key.

### Gewendelte Stufen

Gebaut mit [#611](https://github.com/ghostcrawler24/Formwerk/issues/611), **experimentell** ([`stair/flight.rs`](../../crates/project-kernel/src/component/stair/flight.rs)). Mit `form` `winder` liegen am Knick Keilstufen statt des Podests. Die Treppe ist dann ein einziger Lauf ohne Podest, `landing` wirkt nicht. Ohne Knick ist sie dieselbe gerade Treppe.

- **Auftritt:** Länge der ganzen Lauflinie ÷ Anzahl Trittstufen, auf der Lauflinie gemessen, auch über den Knick hinweg.
- **Schmale Seite:** Jede Keilstufe behält an der Innenkante mindestens **0,1 m**. Das ist eine Festlegung von Formwerk und **kein Normnachweis**: Ohne Mindestmaß träfen sich die Stufen in der Innenecke in einem Punkt, dort fände kein Fuß Halt, und Setzstufe, Laufplatte und Wange hätten keinen Platz. 0,1 m ist das kleinste Maß, bei dem noch eine Fußbreite aufliegt, und braucht so wenig Lauflänge, dass auch kurze Schenkel gehen.
- **Verziehen:** Dafür fächern sich so viele Stufen vor und nach dem Knick auf wie nötig, die Keilstufen teilen die Innenkante gleichmäßig. Überschneiden sich die Fächer zweier Knicke nach derselben Seite, werden sie zu einem, z. B. bei der U-Treppe.
- **Kein Platz:** Reicht ein Stück der Lauflinie für den Fächer nicht, nennt der Fehler die nötige Länge. Ein Auftritt bis 0,1 m ist ebenfalls ein Fehler.

### Spindeltreppe

Gebaut mit [#611](https://github.com/ghostcrawler24/Formwerk/issues/611), **experimentell** ([`stair/spiral.rs`](../../crates/project-kernel/src/component/stair/spiral.rs)). **Festgelegt am 30.12.2026** (Pascal):

- **Lage:** `placement.walkingLine` hat genau zwei Punkte, **Antritt** und **Mitte**. Ihr Abstand ist der Radius der Lauflinie. Mit mehr Punkten ist die Treppe ein Fehler; wer eine L- oder U-Treppe umstellt, löscht zuerst ihre Knicke.
- **Drehung:** `spiral.turn` ist der Drehsinn aufwärts gesehen, `spiral.angle` der Winkel vom Antritt bis zum Austritt. Ein überschriebener Auftritt gewinnt gegen den Winkel.
- **Säule:** Sie füllt, was die Laufbreite innen übrig lässt, und hat mindestens 0,05 m Radius (ein schlankes Stahlrohr). Liegt die Lauflinie in der Mitte, ist der Radius der Lauflinie also mindestens die halbe Laufbreite + 0,05 m. Sie reicht von der unteren bis zur oberen Höhe und hat den Baustoff der Laufplatte, bei einer Wangentreppe den der Wange.
- **Rund als 24-Eck:** Lauflinie, Seiten und Säule haben alle 15° eine Ecke, vom Antritt aus gezählt, auf denselben Strahlen aus der Mitte. So liegen die Stufen überall bündig an der Säule.
- **Stufen:** Die Steigungen zeigen zur Mitte und haben gleiche Winkel. Der Auftritt ist die Bogenlänge auf der Lauflinie. An der Säule bleiben jeder Stufe mindestens 5 mm, und keine dreht um 180° oder mehr.
- **Mehr als eine Drehung** geht, wenn die Höhe je Umdrehung für Laufplatte oder Wange, Stufe und Handlauf reicht. Die Kopfhöhe prüft Formwerk nicht.

## Körper

Gebaut mit [#605](https://github.com/ghostcrawler24/Formwerk/issues/605) für die massive Treppe und mit [#607](https://github.com/ghostcrawler24/Formwerk/issues/607) für die Wangentreppe. Der Kernel zerlegt die Treppe aus ihrer Aufteilung in Teile, die sich berühren und nie überlappen ([`stair/parts.rs`](../../crates/project-kernel/src/component/stair/parts.rs)); `StairBody` ([`stair_body.rs`](../../crates/geometry/src/stair_body.rs)) macht daraus einen geschlossenen Körper, die Mengen zählen ihr Volumen zusammen.

- **Setzstufe:** Ihre Vorderseite liegt auf der Linie der Steigung, das Brett dahinter. Offen hat sie kein Brett; zwischen den Trittstufen ist dann der Rohbau der Laufplatte zu sehen, bei einer Wangentreppe nichts. Nach einem Podest reicht das erste Brett einer Wangentreppe hinter dessen Kante hinab, wie die übrigen hinter ihrer Trittstufe.
- **Trittstufe:** von der Unterschneidung vor ihrer Steigung bis unter die nächste Setzstufe. Die Unterschneidung ändert den Auftritt nicht; Podeste haben keine.
- **Letzte Steigung:** Am oberen Geschoss steht die Setzstufe auf der letzten Trittstufe vor dem Ende des Laufs, weil dahinter die Decke liegt; sie endet auf der Höhe des Austritts. Bei offenen Setzstufen ist der Rand der Decke die letzte Steigung. An einem Podest ist es dessen Kante.
- **Laufplatte:** Ihre Dicke misst quer zur Neigung von der Unterseite bis zu den inneren Ecken der Rohstufen (unter den Trittstufen, hinter den Setzstufen). Unten endet sie eben auf dem Boden oder auf der Höhe der Podestunterseite, am oberen Geschoss senkrecht am Austritt. Unter einem Podest läuft sie weiter, bis sie dessen Unterseite trifft, höchstens bis zu seinem Rand.
- **Podest:** eine Platte unter seiner Oberfläche; sie reicht nie unter den Boden, auf dem die Treppe beginnt.

### Wangen

Die Wangen liegen **innerhalb der Laufbreite**, wie bei einer Wangentreppe üblich: Die Laufbreite bleibt das Außenmaß, und dieselbe Treppe braucht massiv wie mit Wangen gleich viel Platz. Trittstufen, Setzstufen und Podeste liegen zwischen den Wangen und stoßen an sie.

- **Höhe:** quer zur Neigung gemessen, auf dem Podest senkrecht. Die Stufen liegen in der Mitte dieser Höhe: Über den Vorderkanten der Trittstufen steht gleich viel vor wie unter ihren tiefsten Ecken.
- **Am Lauf** ist die Wange geneigt wie die Stufen. Sie beginnt am Antritt mit der Vorderkante der ersten Trittstufe.
- **Am Podest** läuft sie waagrecht und an den Knicken lückenlos auf Gehrung um die Ecke, ihre Oberkante so hoch über dem Podest wie über den Stufen. Einen Auftritt vor der ersten Steigung des nächsten Laufs steigt sie wieder an.
- **Pfosten:** Ist am Podest auf einer Seite dafür kein Platz, meist an der Innenecke, steht dort ein Pfosten so dick wie die Wange. Er reicht von der Unterkante der ankommenden bis zur Oberkante der weiterführenden Wange, die eine Steigung höher liegt. Ist die Wange so niedrig, dass sie danach erst über dem Podest beginnt, steht sie mit einem Fuß so lang wie ihre Dicke auf dem Podest.
- **An den Geschossen** ist sie abgeschnitten: Sie reicht nie unter den Boden, auf dem die Treppe beginnt, und nie über die Höhe des Austritts; dort endet sie senkrecht.

Wie ein Teil an einer Seite der Treppe über Läufe und Podeste läuft, steht nur in [`stair/band.rs`](../../crates/project-kernel/src/component/stair/band.rs).

### Handlauf

Gebaut mit [#608](https://github.com/ghostcrawler24/Formwerk/issues/608) ([`stair/handrail.rs`](../../crates/project-kernel/src/component/stair/handrail.rs), Körper [`stair_handrail.rs`](../../crates/geometry/src/stair_handrail.rs)). Er ist ein **Rundrohr von 42 mm Durchmesser**, massiv gerechnet. Projekte haben noch keine Profile (M11.2), darum gilt immer dieses Standardprofil. Rund passt er an jedem Knick auf Gehrung zusammen, auch wo Richtung und Neigung zugleich wechseln; ein eckiges Profil hätte dort einen Versatz.

- **Lage:** innerhalb der Laufbreite, links, rechts oder beidseitig. Der Abstand zur Wand ist der lichte Abstand von der Kante der Treppe bis zum Rohr, auch bei einer Wangentreppe.
- **Höhe:** senkrecht von der Vorderkante der Stufen (mit Unterschneidung) bis zur Oberkante des Rohrs, auf dem Podest von dessen Oberfläche.
- **Am Lauf** ist er geneigt wie die Stufen, **am Podest** waagrecht und an den Knicken auf Gehrung. Einen Auftritt vor der ersten Stufenvorderkante des nächsten Laufs steigt er wieder an.
- **Innenecke:** Ist am Podest auf einer Seite dafür kein Platz, steigt er am letzten Knick senkrecht bis auf die Höhe des nächsten Laufs. So bleibt er ohne Lücke.
- **Enden:** Er beginnt an der Vorderkante der ersten Trittstufe und endet am Austritt, beide Male senkrecht geschnitten. Anders als die Wange ist er oben nicht auf der Höhe des Austritts abgeschnitten.
- **Kurze Stücke:** Ist ein Stück kürzer, als seine beiden Gehrungen brauchen (z. B. ein Versatz der Lauflinie von 1 cm), wird es zu einem einzigen Knick in seiner Mitte.

### Gewendelte Stufen und Spindel

Die Teile eines gewendelten Laufs stehen in [`stair/flight_parts.rs`](../../crates/project-kernel/src/component/stair/flight_parts.rs), Stufe für Stufe, weil keine zwei gleich sind.

- **Stufen:** wie am geraden Lauf. Auf der schmalen Seite nehmen Setzstufe und Unterschneidung höchstens die halbe Stufe ein.
- **Laufplatte:** Ihre Unterseite besteht aus ebenen Dreiecken. Entlang der Lauflinie ist sie so dick wie eingestellt; auf der schmalen Seite, wo die Treppe steiler ist, ist sie senkrecht gemessen gleich hoch.
- **Wange:** überall senkrecht gleich hoch wie an der Lauflinie; am Knick läuft sie ein kurzes Stück waagrecht um die Ecke. An der Säule einer Spindel gibt es keine Wange, weil die Säule die Stufen dort trägt; nur die äußere Seite von `stringer.side` wirkt.
- **Handlauf:** folgt den Stufenvorderkanten seiner Seite. An der Säule braucht er mindestens 0,01 m Abstand.

## Grundriss

Gebaut mit [#606](https://github.com/ghostcrawler24/Formwerk/issues/606) ([`scene/stair_plan.rs`](../../crates/application-orchestrator/src/scene/stair_plan.rs)), auf dem Bezugsgeschoss. Alle Linien haben den Konturstift der Treppe.

- **Bruchlinie:** quer über den Lauf, wo die Treppe die Schnitthöhe erreicht: 1,1 m über dem Bezugsgeschoss, bis M25 die Schnitthöhe der View bringt. Gerechnet wird mit der gleichmäßigen Steigung von Vorderkante zu Vorderkante. Liegt die Schnitthöhe zwischen einem Podest und der Stufe danach, liegt die Bruchlinie auf dem Podest, so weit auf seinem Weg, wie die Schnitthöhe zwischen beiden liegt. Endet die Treppe auf oder unter der Schnitthöhe, fehlt sie.
- **Bis zur Bruchlinie:** Seiten der Läufe und Podeste, alle Stufenkanten und die Achse des Handlaufs im Linientyp der Treppe (ohne einen durchgezogen).
- **Darüber:** dieselben Linien und die Lauflinie gestrichelt, immer mit denselben Strichen (auf Papier 1 mm Strich, 0,5 mm Lücke), auch wenn die Treppe einen eigenen Linientyp hat. Beginnt eine Treppe erst auf oder über der Schnitthöhe, ist sie ganz gestrichelt und hat keine Bruchlinie.
- **Lauflinie:** vom Punkt am Antritt über die Podeste bis zum Pfeil am Austritt; bei einer Spindel rund um die Säule.
- **Gewendelt und Spindel:** Jede Steigung ist eine Linie quer über den Lauf, die Bruchlinie liegt auf der Stufe, die die Schnitthöhe erreicht. Die Säule ist ein geschlossener Umriss, durchgezogen, solange die Treppe unter der Schnitthöhe beginnt.
- **Stufennummern** mit `plan.numbers`: jede Trittstufe und jedes Podest mit der Nummer der Steigung, die darauf führt, waagrecht im Plan neben der Lauflinie, höchstens 2 mm hoch auf Papier (1:100) und kleiner, wo der Auftritt es verlangt. Die letzte Steigung führt auf das obere Geschoss und hat keine Nummer.
- **Auswahl:** Ein Klick trifft die Treppe auf der ganzen Fläche ihrer Läufe, Podeste und gewendelten Stufen und auf der Säule, auch über der Bruchlinie.
- **Darstellung je View** (M24): Stift, Farbe und Sichtbarkeit aus [Umbau-Filter](cad-attribute.md#umbau-filter), [Override-Regel](cad-attribute.md#override-regeln) und [View Override](2d-annotationen.md#view-overrides) gelten für die ganze Treppe. Ein Linientyp daraus gilt für die Linien bis zur Bruchlinie; was darüber liegt, Bruchlinie, Lauflinie, Pfeil und Stufennummern behalten ihre Linien.
- **Vereinfacht:** Mit `stair.display` `simplified` in den [Modellansichtsoptionen](cad-attribute.md#modellansichtsoptionen), z. B. „Übersicht“, fehlen Handlauf und Stufennummern. Ohne Schraffuren bleibt der Punkt am Antritt; im Stil „Nur Linien“ fehlt er wie jede Füllung.
- **Compare Mode, Working Changes und Merge** zeigen die Treppe als ein Bauteil; ihr alter Stand erscheint als Umriss der Läufe und Podeste.

Den gestrichelten Linientyp und die Füllung des Punkts bringt die Szene selbst mit (`builtin:hidden`, `builtin:solid` in [`scene/plan.rs`](../../crates/application-orchestrator/src/scene/plan.rs)); ein Projekt braucht dafür keine CAD-Attribute.

## Flächennamen

Die Namen nach [ADR 0007](../../docs/adr/0007-flaechen-tragen-namen.md). Jede Fläche zeigt die Oberfläche ihres Baustoffs.

| Name | Fläche | Baustoff |
| --- | --- | --- |
| `tread` | alle Flächen der Trittstufen, die Seiten der Setzstufen | `tread.materialRef` |
| `riser` | Vorderseite der Steigungen, auch die Podestkante über der letzten Trittstufe eines Laufs | geschlossen `tread.materialRef`, offen `waist.materialRef`, bei einer Wangentreppe `landing.materialRef` |
| `landing-top`, `landing-bottom` | Ober- und Unterseite der Podeste | `landing.materialRef` |
| `landing-edge` | die übrigen Kanten der Podeste | `landing.materialRef` |
| `soffit` | Unterseite der Laufplatte | `waist.materialRef` |
| `waist` | Seiten und Enden der Laufplatte mit den Rohstufen | `waist.materialRef` |
| `stringer-left`, `stringer-right` | alle Flächen der linken und der rechten Wange, aufwärts gesehen, mit ihren Pfosten | `stringer.materialRef` |
| `handrail` | alle Flächen des Handlaufs, auch seine Enden | `handrail.materialRef` |
| `column` | alle Flächen der Säule einer Spindeltreppe | `waist.materialRef`, bei einer Wangentreppe `stringer.materialRef` |

## Prüfung

Validation Errors sind: weniger als zwei Punkte, zwei gleiche Punkte hintereinander oder eine Lauflinie, die auf sich selbst zurückläuft; Laufbreite oder andere Maße nicht größer als 0; ein oberes Geschoss, das fehlt oder nicht höher liegt; eine Gesamthöhe nicht größer als 0; eine ungültige Überschreibung (Anzahl unter 2 oder keine ganze Zahl, zu wenige Steigungen für die Läufe, Auftritt nicht größer als 0 oder nicht kleiner als das Schrittmaß); kein Platz für Podeste oder Stufen; ein Podest kürzer, als seine Ecke braucht; eine Trittstufe so dick wie die Steigungshöhe oder dicker; eine geschlossene Setzstufe so dick wie der Auftritt oder dicker; Wangen, die zusammen so dick sind wie die Laufbreite oder dicker; ein Handlauf, der mit seinem Abstand zur Wand in der Laufbreite (beidseitig in der halben) keinen Platz hat oder so niedrig liegt, dass er die Stufen oder die Wange unter ihm berührt; ein Baustoff, den es nicht gibt. Gewendelt dazu: ein Stück der Lauflinie ohne Platz für die Keilstufen; ein Auftritt bis 0,1 m. Spindel dazu: nicht genau zwei Punkte; ein Radius zu klein für Laufbreite und Säule; ein Drehwinkel nicht größer als 0 oder so klein, dass die Stufen an der Säule keinen Auftritt haben; eine Stufe von 180° oder mehr; ein Handlauf an der Säule mit weniger als 0,01 m Abstand; mehr als eine Drehung ohne genug Höhe je Umdrehung. Normwerte werden nicht geprüft.

## Mengen

Die Bauteil-Liste zeigt je Treppe in der Zeile Steigungen und Volumen, aufgeklappt alle Mengen ([#613](https://github.com/ghostcrawler24/Formwerk/issues/613)):

`riserCount`, `runLength` (ohne Podeste), `treadArea` (Auftritt × Breite aller Trittstufen, ohne Unterschneidung; die Breite ist die Laufbreite, bei einer Wangentreppe ohne die Wangen; gewendelt und bei der Spindel die wahre Fläche der Stufen), `landingArea` (ebenso zwischen den Wangen), `height` und `volume`, das Volumen des [Körpers](#körper) aus Stufen, Podesten, Laufplatte oder Wangen, Säule und Handlauf in m³. Die Höhe `height` ist die Gesamthöhe ohne den Handlauf.

## Anlegen

Gebaut mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604) als Befehl `createStair` (Kernel `ProjectChange::CreateStair`, [`stair_creation.rs`](../../crates/project-kernel/src/stair_creation.rs)); aus der UI ruft ihn das [Werkzeug](#zeichnen) auf. Ein Undo-Schritt „Treppe anlegen“.

- **Eingabe:** `baseStorey`, `topStorey` (beide Pflicht, sie gewinnen über die Parameter), `walkingLine` vom Antritt zum Austritt und `parameters` mit den Schlüsseln der Parameterliste.
- **Startwerte:** die Standardwerte der Tabelle, darüber die Parameter. Alle Werte stehen im Record, auch die eines Teils, das es gerade nicht gibt, damit es beim Einschalten seinen Baustoff hat. Ohne `layerRef` liegt die Treppe auf dem Layer „Wand“, sonst auf dem ersten.
- **Voreinstellung:** Werkzeug `stair`. Fehlt ein Eintrag im Projekt, fällt er mit Hinweis zurück: der Layer auf den ersten, ein Baustoff auf keinen („…; die Treppe hat keinen „Baustoff Stufe“.“). Zu einem Teil, das die Treppe nicht hat, gibt es keinen Hinweis.
- **Ungültig** ist ein unbekannter oder berechneter Wert und einer, der nicht gilt (z. B. `waist.thickness` bei einer Wangentreppe). Eine Lauflinie ohne Platz und falsche Geschosse blockieren mit „Die Treppe wurde nicht angelegt: …“.

## Zeichnen

Gebaut mit [#609](https://github.com/ghostcrawler24/Formwerk/issues/609) (`workspace/StairTool.ts`): Werkzeug *Treppe* in der Werkzeugleiste, Taste **T**. Es fängt wie die Wand; Ziffern öffnen das Eingabefeld am Zeiger.

- **Methode *Einzeln*:** die Lauflinie Punkt für Punkt vom Antritt zum Austritt. Jeder Knick ergibt ein Podest, so entstehen L- und U-Treppen. Doppelklick oder Enter beendet am letzten Punkt, Backspace nimmt einen Punkt zurück, Escape bricht ab.
- **Methode *Rechteck*:** zwei gegenüberliegende Ecken ergeben eine gerade Treppe. Sie läuft entlang der längeren Seite von der ersten Ecke weg; die kürzere Seite ist die Laufbreite, statt der aus der Voreinstellung. Bei gleich langen Seiten läuft sie waagrecht.
- **Gewendelt** ([#611](https://github.com/ghostcrawler24/Formwerk/issues/611)): wie *Einzeln*, ein Knick ergibt Keilstufen.
- **Spindel** ([#611](https://github.com/ghostcrawler24/Formwerk/issues/611)): zwei Klicks mit jeder Methode, zuerst der **Antritt**, dann die **Mitte**; der Hinweis nennt sie. Drehsinn und Drehwinkel stehen in der Infobox.
- **Lage der Lauflinie** steht vor dem Zeichnen in der Infobox des Werkzeugs und danach in der der gewählten Treppe. Nach dem Zeichnen bleibt die Lauflinie liegen, und der Lauf rückt.
- **Oberes Geschoss:** das nächste über dem aktiven. Die Infobox bietet alle darüber an; die Wahl gilt je Geschoss für die Sitzung. Gibt es keines, sagt es der Hinweis, und Klicks tun nichts.
- **Vorschau:** Läufe, Stufenkanten, Podeste und die Lauflinie mit Pfeil, aus derselben Aufteilung wie im Kern (`plan/StairLayout.ts`). Der Hinweis nennt Steigungen und Auftritt, z. B. „18 × 0.167 m, Auftritt 0.235 m“.
- **Keine Treppe möglich:** Die Vorschau zeigt nur die Lauflinie, und der Hinweis nennt den Grund (z. B. „Ein Stück der Lauflinie ist zu kurz für das Podest in Laufbreite“). Beenden legt dann nichts an; die Linie bleibt stehen und lässt sich weiterzeichnen.

## Infobox

Gebaut mit [#609](https://github.com/ghostcrawler24/Formwerk/issues/609) (`workspace/StairInfobox.ts`), für das aktive Werkzeug und für genau eine gewählte Treppe: Form, Lage der Lauflinie, Laufbreite, bei einer Spindel Drehsinn und Drehwinkel, Geschosse mit Versatz, *Steigung nach* mit Zielsteigung oder Schrittmaß, Konstruktionsart, Konturstift, Layer und Umbau-Status. Bei einer gewählten Treppe stehen dazu die berechneten Werte nur lesbar: Steigungen (Anzahl × Höhe), Auftritt, Gesamthöhe und Lauflänge.

Alle Parameter hat der [Einstellungsdialog](../ui/ui-README.md#einstellungsdialog) (Strg+T). Dort überschreiben *Steigungen überschreiben* und *Auftritt überschreiben* die berechneten Werte; ein leeres Feld setzt sie zurück. Die Infobox zeigt einen überschriebenen Wert mit „(überschrieben)“.

## Voreinstellung

- **Gespeichert** in `tool-presets.json` im nutzerlokalen Ordner (nie in Git), Werkzeug `stair`, mit den Schlüsseln der [Feldtabelle](#feldtabelle). Nicht darin: `baseStorey` und die berechneten Werte. `topStorey` bleibt leer, weil das Werkzeug das obere Geschoss bestimmt; der Dialog der Voreinstellungen zeigt das Feld nicht.
- **Anfangswerte** ohne gespeicherte Werte: die Spalte *Standard* der Feldtabelle.
- **Rückfälle** beim Anlegen, je mit Hinweis: siehe [Anlegen](#anlegen).
- **Nicht darin** (gilt für die Sitzung): die Methode und das obere Geschoss.
- **Bedienung:** Doppelklick auf das Werkzeug *Treppe*, *Einstellungen › Werkzeug-Voreinstellungen: Treppe* oder Strg+T ohne Auswahl öffnen den Dialog; die Infobox des Werkzeugs ändert die Werte direkt. Pipette und Spritze lesen bzw. übertragen sie wie bei der Wand.

## Bearbeiten

Gebaut mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604) im Kern, für UI und KI; im Grundriss seit [#609](https://github.com/ghostcrawler24/Formwerk/issues/609) über Pet Palette, Tastenkürzel und Kontextmenü wie bei der Wand. Ein Klick auf eine gewählte Treppe startet *Verschieben*.

- **Verschieben, Drehen, Spiegeln** (auch als Kopie und beim Multiplizieren) bewegen die Lauflinie. Spiegeln tauscht links und rechts bei der Lage der Lauflinie, der Wange und dem Handlauf und den Drehsinn einer Spindel; der Antritt bleibt der Antritt.
- **Erhöhen** ändert nur den Versatz unten (`baseOffset`), wie bei der [Wand](wand.md) mit oberem Geschoss: Das obere Ende bleibt an seinem Geschoss.
- **Lauflinie bearbeiten** ([#610](https://github.com/ghostcrawler24/Formwerk/issues/610)): Befehl `editWalkingLine` (Kernel `ProjectChange::EditWalkingLine`, [`walking_line_edit.rs`](../../crates/project-kernel/src/walking_line_edit.rs)) mit `insertPoint`, `movePoint` oder `deletePoint`; Punkte und Strecken zählen ab 0 vom Antritt. Je ein Undo-Schritt „Knick einfügen“, „Punkt der Lauflinie verschieben“, „Knick löschen“. Die letzten zwei Punkte bleiben. Eine Spindel hat keinen Knick: Ihre zwei Hotspots sind Antritt und Mitte, und die Pet Palette bietet *Knick einfügen* nicht an.
- **Laufbreite an der Kante** ([#610](https://github.com/ghostcrawler24/Formwerk/issues/610)): ändert `width` über *Einstellungen ändern*, die Lauflinie bleibt liegen. Liegt sie in der Mitte, wächst der Lauf nach beiden Seiten, sonst nur zur Seite der Kante; die Kante auf der Lauflinie selbst lässt sich nicht ziehen.
- **Auf Geschoss** verschieben und kopieren sowie *Einfügen* nehmen das obere Geschoss um gleich viele Geschosse mit; gibt es dort keines, ist der Befehl ungültig.
- **Einstellungen ändern:** Ein neues Bezugsgeschoss nimmt das obere mit, außer derselbe Schritt setzt es.
- **Löschen:** Die ID wird nie wieder vergeben.
- **Host:** Eine Treppe nimmt wie jedes Bauteil Freiformen und Objekte auf ([ADR 0022](../../docs/adr/0022-verschachtelung-und-promotion.md)). Was in ihr sitzt, geht beim Verschieben, Kopieren und Löschen mit; selbst in ein Bauteil aufnehmen lässt sie sich nicht.

## KI

Gebaut mit [#603](https://github.com/ghostcrawler24/Formwerk/issues/603), mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604) auch zum Anlegen und mit [#612](https://github.com/ghostcrawler24/Formwerk/issues/612) mit Testauftrag.

- **Anlegen:** `createStair` mit derselben Eingabe wie oben; Beispiel [`fixtures/ai-examples/createStair/`](../../fixtures/ai-examples/createStair/input.json).
- **Ändern:** `changeObjectParameters` ändert alle Felder der Tabelle, `editWalkingLine` die Lauflinie (Beispiel [`fixtures/ai-examples/editWalkingLine/`](../../fixtures/ai-examples/editWalkingLine/input.json)); `moveObjects`, `transformObjects`, `moveToStoreys` und `deleteObjects` wirken wie unter [Bearbeiten](#bearbeiten).
- **Auf Zuruf:** „Mach sie 1,20 m breit“ ist `changeObjectParameters` mit `width`; die Steigung ändern dort `targetRiser`, `stepRule`, `riserCountOverride` oder `goingOverride`. Eine gerade Treppe wird zur L-Treppe mit zwei Einträgen `editWalkingLine`: `insertPoint` setzt den Knick auf die Linie, `movePoint` führt den Austritt um die Ecke.
- **Vorschau und Rückgängig:** In *Approval* bleibt das Projekt bis zum Annehmen unverändert, Vorschau und `read_component` der KI zeigen die neue Treppe. Die Liste der Vorschläge nennt je Eintrag die Treppe und darunter die geänderten Felder mit altem und neuem Wert, z. B. „Laufbreite: 1.00 m → 1.20 m“ oder die Punkte der „Lauflinie“, ebenso die Zusammenfassung im Chat ([Vorschläge](../ui/ui-README.md)). Berechnete Werte wie die Steigungshöhe stehen dort nicht. Ein AI Change Set ist ein Undo-Schritt. AI Access und gesperrte Layer gelten wie bei jedem Bauteil.
- **Steigungsverhältnis:** `riserHeight` und `going` sind berechnet; die KI liest sie in der Übersicht und mit `read_component`, `describe_type Steigungsverhältnis` erklärt den Begriff.
- **Testauftrag** `treppe-eg-og` (Meilenstein `M6`, `fixtures/ai-tasks/tasks.json`): eine gerade Treppe EG → OG, 1,10 m breit, dann 1,20 m. Geprüft werden eine Treppe, ihre Geschosse, `width` 1.2 und `riserHeight` zwischen 0,15 und 0,19 m.
- **Erkennen:** Die Übersicht nennt Geschosse mit Versatz, Lauflinie, Lage, Form (bei einer Spindel mit Drehsinn und Drehwinkel), Konstruktionsart, Laufbreite, Gesamthöhe, Steigungsverhältnis (`riserCount`, `riserHeight`, `going`), Lauflänge und Anzahl Podeste. `select_by_criteria` findet Treppen mit `type` `stair`, auch nach `height` (Gesamthöhe), `buildingMaterial` (Baustoffe der Teile, die sie hat) und der Lage im Grundriss (`insideArea`, `touchesArea`: ihre Läufe mit Unterschneidung, ihre Podeste, gewendelten Stufen und die Säule, das Treppenauge zählt nicht).
- **Verständnis:** `describe_type stair` und der Agent Guide nennen Felder und Regeln.
- **Im Panel:** *Suchen & Auswählen* bietet beim Kriterium *Typ* auch „Treppe“ an.

## Demo

Gebaut mit [#613](https://github.com/ghostcrawler24/Formwerk/issues/613): `app/e2e/demo-m6.e2e.ts` (Seam D, Ablauf in `app/README.md` › *End-to-End-Test*) zeichnet im echten Fenster eine gerade, eine L- und eine U-Treppe, ändert die gerade im Einstellungsdialog, die L-Treppe in der Pet Palette, zeichnet den Deckenausschnitt von Hand und probiert gewendelte Treppe und Spindeltreppe aus.
