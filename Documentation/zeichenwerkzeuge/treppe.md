# Treppe (`stair`)

**Rolle:** Block · **Priorität:** 1 · **Stand:** Beschlossen am 12.10.2026 für das MVP, Parameter beschlossen am 15.10.2026; als Bauteilart gebaut mit [#603](https://github.com/ghostcrawler24/Formwerk/issues/603) (Felder, Steigungen, Prüfung, Mengen), Körper der massiven Treppe mit [#605](https://github.com/ghostcrawler24/Formwerk/issues/605), Grundriss mit [#606](https://github.com/ghostcrawler24/Formwerk/issues/606), Wangentreppe mit [#607](https://github.com/ghostcrawler24/Formwerk/issues/607); anlegen und bearbeiten mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604); Werkzeug und Handlauf folgen mit M6

Die Treppe gehört ins MVP. Bisher war sie zurückgestellt und sollte durch ein importiertes Objekt oder einen Grundkörper ersetzt werden (ADR [0102](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0102-mvp-defers-dedicated-stair-object-type.md)). Der ADR wird angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).

- **Formen:** gerade, L und U mit Podest. **Gewendelte Stufen und Spindeltreppe** sind **experimentell** im MVP.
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

<!-- read_help geplant: Wendeltreppe, Spindeltreppe -->

## Bedienung

### Treppe anlegen
<!-- Stichwörter: Stiege, zeichnen, setzen, Lauflinie, Podest, Steigung, Auftritt, Laufbreite, neue Treppe -->
Ein Zeichenwerkzeug für die Treppe gibt es noch nicht; im Tab **KI** legt die KI sie an (Modus *Approval* oder *Full Access*).
1. Geschoss unten und oben, den Verlauf der Lauflinie vom Antritt zum Austritt und die Laufbreite nennen.
2. An jedem Knick der Lauflinie entsteht ein Podest. Anzahl Steigungen und Auftritt berechnet Formwerk aus der Höhe zwischen den Geschossen.
3. Breite, Dicken, Baustoffe und die übrigen Werte ändert die KI ebenso.
Die 3D-Ansicht zeigt die Treppe mit ihren Stufen, der Grundriss erst ihren Umriss. Den Ausschnitt in der Decke darüber zeichnet man als Aussparung der Decke.

## Normprüfung

- **Beim Zeichnen gibt es keine Warnungen** zu Normen.
- **Später** (nach dem MVP) kommt eine eigene Funktion **Normprüfer**. Sie markiert Elemente visuell: **rot** = verstößt gegen die Norm, **gelb** = nahe an der Grenze. Geprüft würden z. B. Steigung, Auftritt, Schrittmaß, Laufbreite und Kopfhöhe, mit Grenzwerten in den Einstellungen und Standardwerten für die Schweiz.

## Datei und Felder

Gebaut mit [#603](https://github.com/ghostcrawler24/Formwerk/issues/603). Eine Treppe ist ein Block in `objects/stair-001/object.json` mit `type` `stair`; Beispiel: [`fixtures/valid-stair`](../../fixtures/valid-stair/objects/stair-001/object.json). Gespeichert ist nur, was man eingibt. Höhe, Steigungen, Auftritt, Läufe und Podeste berechnet der Kernel und speichert sie nie, auch keine Höhenlage `z`.

Die **Lauflinie** ist kein Parameter, sondern die Lage: `placement.walkingLine`, eine Liste von Punkten `[x, y]` in Metern vom Antritt unten zum Austritt oben, mit `placement.coordinateFrame` `project`.

Fehlt ein Feld, gilt der Standardwert der Tabelle. Er ist zugleich der Wert einer neuen Treppe. Wo der Spec die Zahl offen ließ, steht ein in der Schweiz für Treppen in Wohnungen üblicher Wert.

| Feld im Record | Bedeutung | Standard |
| --- | --- | --- |
| `parameters.form` | `landing` (Podest an jedem Knick), `winder` (gewendelt), `spiral` (Spindel); die letzten zwei sind experimentell und bis [#611](https://github.com/ghostcrawler24/Formwerk/issues/611) ein Validation Error | `landing` |
| `parameters.walkingLineSide` | Lage der Lauflinie im Lauf, aufwärts gesehen: `center`, `left` (an der linken Kante) oder `right` | `center` |
| `parameters.width` | Laufbreite, größer als 0; das Außenmaß, auch mit Wangen | 1.00 m |
| `references.baseStorey`, `parameters.baseOffset` | Bezugsgeschoss mit Versatz | –, 0 |
| `references.topStorey`, `parameters.topOffset` | Oberes Geschoss mit Versatz, Pflicht; es liegt höher als das Bezugsgeschoss | –, 0 |
| `parameters.riserMode` | `targetRiser` (Zielsteigung) oder `stepRule` (Schrittmaßregel) | `targetRiser` |
| `parameters.targetRiser` | Zielsteigung, nur bei `targetRiser` | 0.175 m |
| `parameters.stepRule` | Schrittmaß 2 Steigungen + 1 Auftritt, nur bei `stepRule` | 0.63 m |
| `parameters.riserCountOverride` | Anzahl Steigungen überschreiben, ganze Zahl ab 2 | keiner |
| `parameters.goingOverride` | Auftritt überschreiben, größer als 0 | keiner |
| `parameters.construction` | `solid` (massiv mit Laufplatte) oder `stringer` (Wangentreppe) | `solid` |
| `parameters.waist.thickness`, `.materialRef` | Laufplatte quer zur Neigung, nur bei `solid` | 0.18 m |
| `parameters.stringer.side`, `.height`, `.thickness`, `.materialRef` | Wange, nur bei `stringer`; Seite `both`, `left` oder `right`, Höhe quer zur Neigung, Dicke quer zum Lauf ([Wangen](#wangen)) | `both`, 0.30 m, 0.05 m |
| `parameters.tread.thickness`, `.nosing`, `.materialRef` | Trittstufe; die Unterschneidung darf 0 sein | 0.04 m, 0.03 m |
| `parameters.riser.closed`, `.thickness` | Setzstufe geschlossen oder offen; Dicke nur, wenn geschlossen | `true`, 0.02 m |
| `parameters.landing.length` | Podestlänge an der Außenkante | Laufbreite |
| `parameters.landing.thickness`, `.materialRef` | Podest | 0.20 m |
| `parameters.handrail.enabled` | Handlauf; die übrigen Felder gelten nur mit `true` | `false` |
| `parameters.handrail.side`, `.height`, `.wallOffset`, `.materialRef` | Seite, Höhe über der Vorderkante der Stufen, Abstand zur Wand, Baustoff | `both`, 0.90 m, 0.05 m |
| `parameters.handrail.profileRef` | Profil; Projekte haben noch keine Profile (M11.2), darum ist jeder Wert ein Validation Error | keiner (Standardprofil) |
| `parameters.plan.numbers` | Stufennummern im Grundriss | `false` |
| `layerRef`, Schnittkontur | wie bei jedem Bauteil | – |

Eine neue Treppe bekommt als Baustoff jedes Teils den Baustoff „Allgemein“; ohne `materialRef` hat das Teil keinen. Werte eines Teils, das gerade nicht gilt (z. B. `waist` bei einer Wangentreppe), bleiben im Record stehen und wirken nicht.

**Nur lesbar**, berechnet: `totalHeight` (Gesamthöhe), `riserCount` (Anzahl Steigungen), `riserHeight` (Steigungshöhe), `going` (Auftritt), `runLength` (Lauflänge ohne Podeste).

## Aufteilung der Lauflinie

Läufe, Podeste und Stufen berechnet eine einzige Stelle, [`stair/layout.rs`](../../crates/project-kernel/src/component/stair/layout.rs) (`StairLayout`). Körper, Grundriss, Mengen und Prüfung lesen sie von dort.

- **Anzahl Steigungen:** Gesamthöhe ÷ Zielsteigung, aufgerundet, so dass keine Steigung höher ist. Bei der Schrittmaßregel die Anzahl, bei der 2 Steigungen + 1 Auftritt am nächsten beim Schrittmaß liegen. Eine überschriebene Anzahl gewinnt. Höchstens 500.
- **Stufen:** Die letzte Steigung führt auf das obere Geschoss. Eine Treppe hat darum eine Trittstufe weniger als Steigungen, und jedes Podest ersetzt eine weitere.
- **Auftritt:** für alle Stufen gleich: Lauflänge ohne Podeste ÷ Anzahl Trittstufen. Ein überschriebener Auftritt gewinnt; der letzte Lauf endet dann, wo seine Stufen enden, vor oder nach dem gezeichneten Austritt.
- **Podest:** an jedem Knick. Es ist an seiner Außenkante `landing.length` lang und reicht mindestens bis zur Innenecke. Ein Lauf zwischen zwei Podesten braucht mindestens drei Steigungen; ist dafür kein Platz, werden beide zu einem Podest (Halbpodest der U-Treppe).
- **Verteilung:** Die Trittstufen gehen einzeln an den Lauf mit dem meisten Platz für eine weitere; bei Gleichstand an den längeren, dann an den unteren. Der Auftritt ist der größte, der in alle Läufe passt; was in einem Lauf übrig bleibt, verlängert das Podest daneben.
- Ändert sich die Geschosshöhe, ergeben sich neue Steigungen und ein neuer Cache Key.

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
- **Pfosten:** Ist am Podest auf einer Seite dafür kein Platz, meist an der Innenecke, steht dort ein Pfosten so dick wie die Wange. Er reicht von der Unterkante der ankommenden bis zur Oberkante der weiterführenden Wange, die eine Steigung höher liegt.
- **An den Geschossen** ist sie abgeschnitten: Sie reicht nie unter den Boden, auf dem die Treppe beginnt, und nie über die Höhe des Austritts; dort endet sie senkrecht.

Wie ein Teil an einer Seite der Treppe über Läufe und Podeste läuft, steht nur in [`stair/band.rs`](../../crates/project-kernel/src/component/stair/band.rs). Der Handlauf hat noch keinen Körper ([#608](https://github.com/ghostcrawler24/Formwerk/issues/608)).

## Grundriss

Gebaut mit [#606](https://github.com/ghostcrawler24/Formwerk/issues/606) ([`scene/stair_plan.rs`](../../crates/application-orchestrator/src/scene/stair_plan.rs)), auf dem Bezugsgeschoss. Alle Linien haben den Konturstift der Treppe.

- **Bruchlinie:** quer über den Lauf, wo die Treppe die Schnitthöhe erreicht: 1,1 m über dem Bezugsgeschoss, bis M25 die Schnitthöhe der View bringt. Gerechnet wird mit der gleichmäßigen Steigung von Vorderkante zu Vorderkante. Liegt die Schnitthöhe zwischen einem Podest und der Stufe danach, liegt die Bruchlinie auf dem Podest, so weit auf seinem Weg, wie die Schnitthöhe zwischen beiden liegt. Endet die Treppe auf oder unter der Schnitthöhe, fehlt sie.
- **Bis zur Bruchlinie:** Seiten der Läufe und Podeste und alle Stufenkanten im Linientyp der Treppe (ohne einen durchgezogen).
- **Darüber:** dieselben Linien und die Lauflinie gestrichelt, immer mit denselben Strichen (auf Papier 1 mm Strich, 0,5 mm Lücke), auch wenn die Treppe einen eigenen Linientyp hat. Beginnt eine Treppe erst auf oder über der Schnitthöhe, ist sie ganz gestrichelt und hat keine Bruchlinie.
- **Lauflinie:** vom Punkt am Antritt über die Podeste bis zum Pfeil am Austritt.
- **Stufennummern** mit `plan.numbers`: jede Trittstufe und jedes Podest mit der Nummer der Steigung, die darauf führt, waagrecht im Plan neben der Lauflinie, höchstens 2 mm hoch auf Papier (1:100) und kleiner, wo der Auftritt es verlangt. Die letzte Steigung führt auf das obere Geschoss und hat keine Nummer.
- **Auswahl:** Ein Klick trifft die Treppe auf der ganzen Fläche ihrer Läufe und Podeste, auch über der Bruchlinie.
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

## Prüfung

Validation Errors sind: weniger als zwei Punkte, zwei gleiche Punkte hintereinander oder eine Lauflinie, die auf sich selbst zurückläuft; Laufbreite oder andere Maße nicht größer als 0; ein oberes Geschoss, das fehlt oder nicht höher liegt; eine Gesamthöhe nicht größer als 0; eine ungültige Überschreibung (Anzahl unter 2 oder keine ganze Zahl, zu wenige Steigungen für die Läufe, Auftritt nicht größer als 0 oder nicht kleiner als das Schrittmaß); kein Platz für Podeste oder Stufen; ein Podest kürzer, als seine Ecke braucht; eine Trittstufe so dick wie die Steigungshöhe oder dicker; eine geschlossene Setzstufe so dick wie der Auftritt oder dicker; Wangen, die zusammen so dick sind wie die Laufbreite oder dicker; ein Baustoff, den es nicht gibt. Normwerte werden nicht geprüft.

## Mengen

`riserCount`, `runLength` (ohne Podeste), `treadArea` (Auftritt × Breite aller Trittstufen, ohne Unterschneidung; die Breite ist die Laufbreite, bei einer Wangentreppe ohne die Wangen), `landingArea` (ebenso zwischen den Wangen), `height` und `volume`, das Volumen des [Körpers](#körper) aus Stufen, Podesten und Laufplatte oder Wangen in m³.

## Anlegen

Gebaut mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604) als Befehl `createStair` (Kernel `ProjectChange::CreateStair`, [`stair_creation.rs`](../../crates/project-kernel/src/stair_creation.rs)); das Zeichenwerkzeug folgt mit [#609](https://github.com/ghostcrawler24/Formwerk/issues/609). Ein Undo-Schritt „Treppe anlegen“.

- **Eingabe:** `baseStorey`, `topStorey` (beide Pflicht, sie gewinnen über die Parameter), `walkingLine` vom Antritt zum Austritt und `parameters` mit den Schlüsseln der Parameterliste.
- **Startwerte:** die Standardwerte der Tabelle, darüber die Parameter. Alle Werte stehen im Record, auch die eines Teils, das es gerade nicht gibt, damit es beim Einschalten seinen Baustoff hat. Ohne `layerRef` liegt die Treppe auf dem Layer „Wand“, sonst auf dem ersten.
- **Voreinstellung:** Werkzeug `stair`. Fehlt ein Eintrag im Projekt, fällt er mit Hinweis zurück: der Layer auf den ersten, ein Baustoff auf keinen („…; die Treppe hat keinen „Baustoff Stufe“.“). Zu einem Teil, das die Treppe nicht hat, gibt es keinen Hinweis.
- **Ungültig** ist ein unbekannter oder berechneter Wert und einer, der nicht gilt (z. B. `waist.thickness` bei einer Wangentreppe). Eine Lauflinie ohne Platz und falsche Geschosse blockieren mit „Die Treppe wurde nicht angelegt: …“.

## Bearbeiten

Gebaut mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604) im Kern, für UI und KI; im Grundriss anfassen kann man sie erst mit dem Werkzeug.

- **Verschieben, Drehen, Spiegeln** (auch als Kopie und beim Multiplizieren) bewegen die Lauflinie. Spiegeln tauscht links und rechts bei der Lage der Lauflinie, der Wange und dem Handlauf; der Antritt bleibt der Antritt.
- **Erhöhen** ändert nur den Versatz unten (`baseOffset`), wie bei der [Wand](wand.md) mit oberem Geschoss: Das obere Ende bleibt an seinem Geschoss.
- **Auf Geschoss** verschieben und kopieren sowie *Einfügen* nehmen das obere Geschoss um gleich viele Geschosse mit; gibt es dort keines, ist der Befehl ungültig.
- **Einstellungen ändern:** Ein neues Bezugsgeschoss nimmt das obere mit, außer derselbe Schritt setzt es.
- **Löschen:** Die ID wird nie wieder vergeben.

## KI

Gebaut mit [#603](https://github.com/ghostcrawler24/Formwerk/issues/603), mit [#604](https://github.com/ghostcrawler24/Formwerk/issues/604) auch zum Anlegen.

- **Anlegen:** `createStair` mit derselben Eingabe wie oben; Beispiel [`fixtures/ai-examples/createStair/`](../../fixtures/ai-examples/createStair/input.json).
- **Ändern:** `changeObjectParameters` ändert alle Felder der Tabelle; `moveObjects`, `transformObjects`, `moveToStoreys` und `deleteObjects` wirken wie unter [Bearbeiten](#bearbeiten).
- **Erkennen:** Die Übersicht nennt Geschosse mit Versatz, Lauflinie, Lage, Form, Konstruktionsart, Laufbreite, Gesamthöhe, Steigungsverhältnis (`riserCount`, `riserHeight`, `going`), Lauflänge und Anzahl Podeste. `select_by_criteria` findet Treppen mit `type` `stair`, auch nach `height` (Gesamthöhe), `buildingMaterial` (Baustoffe der Teile, die sie hat) und der Lage im Grundriss (`insideArea`, `touchesArea`: ihre Läufe mit Unterschneidung und ihre Podeste, das Treppenauge zählt nicht).
- **Verständnis:** `describe_type stair` und der Agent Guide nennen Felder und Regeln.
- **Im Panel:** *Suchen & Auswählen* bietet beim Kriterium *Typ* auch „Treppe“ an.
