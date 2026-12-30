# 2D-Werkzeuge (Annotationen) und Views

<!-- read_help geplant: Bemaßung, Maßkette, Beschriftung, Textblock, Polylinie, Annotation, Schraffurfläche -->

## Annotationen

- 2D gehört **nicht zum 3D-Modell**, sondern immer zu **genau einer Ansicht (View)**. Die Dateien liegen in `views/<view-id>/annotations/`; Views sind seit M24 Project Records (`views/view-001/`), Annotationen haben wie jede Project Entity eine Main- oder Branch-ID ([ADR 0019](../../docs/adr/0019-id-system-branch-id-und-main-id.md)).
  - Die View ist das **Original**, z. B. der Grundriss EG. Eine Annotation erscheint in **allen Saved Views** dieser View und wird dort **über Layer** ein- und ausgeblendet (beschlossen am 13.10.2026, wie in ArchiCAD, siehe [Views, Layouts und Plansets](../plaene/plaene-README.md)).
  - Ausnahme: 2D-Elemente, die man **direkt auf ein Layout** zeichnet, gehören zum Layout und liegen in `layouts/<layout-id>/annotations/`.
- Beschlossen ist ein **schmales Set**, kein vollständiges 2D-CAD.
- Von Hand gezeichnete und per [Routine](../routinen/routinen-README.md) erzeugte Annotationen haben **dasselbe Format**.
- Ändert sich ein Bauteil, wird die zugehörige Annotation als **„stale“** (veraltet) oder **„orphaned“** (verwaist) markiert, nicht gelöscht. Das ergibt eine Warnung, blockiert aber keinen Commit.

- Hinter jedem 2D-Element steht ein **Graph aus Nodes**, einfacher als bei 3D-Bauteilen. 2D-Flows hängen an genau einer View (siehe [Node-Flow](../node-flow/node-flow-README.md#regeln)).
- Der Kernel liest Annotationen nur allgemein (`annotationType` ist frei) und prüft die Bezüge, nicht den Inhalt.

### Werkzeuge

**Stand:** Beschlossen, alle im MVP (bestätigt am 13.10.2026); Verhalten der einzelnen Werkzeuge beschlossen am 12.10.2026. Meilensteine nach dem Stand vom 23.11.2026 in der Spalte *Kommt mit*; alle setzen auf den Views als Project Records auf (gebaut mit M24).

| Werkzeug | Verhalten | Kommt mit |
| --- | --- | --- |
| **Linie** | Hat einen Anfangs- und einen Endpunkt. Ein zusätzlicher Punkt teilt die Linie in mehrere Linien. Wird eine Linie gekrümmt, wird sie zu einem Kreis(bogen). | M13 |
| **Polylinie** | Zusammenhängende Linien mit Zwischenpunkten, die **nicht** in einzelne Linien zerfallen. Ein gekrümmter Abschnitt bleibt Teil der Polylinie und wird nicht zum Kreis. | M13 |
| **Kreis** | Vollkreise und Teilkreise (Bögen). Neu im MVP, ADR 0107 nannte ihn nicht. | M13 |
| **Schraffur** | 2D-Fläche mit Umriss (auch Bögen und Löcher), die ein gespeichertes [Schraffur-Muster](cad-attribute.md#schraffur-muster) darstellt, wie in ArchiCAD: Vollfläche, Muster oder Mischschraffur in %, mit Vorder- und Hintergrundstift, Ausrichtung und optionaler Konturlinie (beschlossen am 13.10.2026) | M13 |
| **Bemaßung** | Zwei Formen: **normale Maße** und **Koten** (Höhenangaben). Beide gibt es einzeln oder als Kette. | M13 |
| **Text** | Einfacher Text, der in der View sichtbar ist | M13 |
| **Freiform (2D)** | Freie 2D-Form ohne Werkzeug, aus einfachen Nodes aufgebaut. Ihr Haupt-Node enthält nur die View (siehe [Freiform](freiform.md)). Beschlossen am 12.10.2026; seit 23.11.2026 mit der Freiform in M11 statt M13. | M11 |
| **Beschriftung (Label)** | Seit 21.10.2026 (G1): Text mit Pfeil, der auf ein Bauteil **verweist** und dessen Werte zeigt (Parameter, Eigenschaften, Nummer); ein **Aufbau-Label** zeigt alle Schichten mit Baustoff und Dicke. Ändert sich das Bauteil, ändert sich der Text; die Beschriftung wird stale wie eine Bemaßung, wenn sich der Bezug ändert, und orphaned, wenn das Bauteil fehlt. Gespeichert wird der Verweis und die Vorlage, nie der angezeigte Text. | M13.1 (Nummer im Label mit M21) |
| **Weitere Bemaßungen** | Seit 21.10.2026 (G2): **Radius/Durchmesser** (Bögen, Kreise), **Winkel** (zwischen zwei Linien oder Wänden), **Höhenkote im Grundriss** (liest die Höhe von Decke oder Boden, z. B. ±0.00, OK FB). Bogenlänge später. | M13.1 |
| **Automatische Bemaßung** | Seit 21.10.2026 (G3): Ein Befehl bemaßt die Außenwände (Ketten mit Öffnungen, Ecken und Gesamtmaß); Fenster und Türen bekommen ihre **Öffnungsmaße** (Brüstungs- bzw. Durchgangshöhe). Das Ergebnis sind normale Bemaßungen mit Bezug auf die Bauteile, keine besondere Art. | M13.1 |
| **Autotext** | Seit 21.10.2026 (G4): Platzhalter im Text, z. B. Projektname, Datum, Geschoss, Plannummer, Maßstab. Gespeichert wird der Platzhalter, berechnet der Wert; vor allem für [Plankopf und Masterlayout](../plaene/plaene-README.md#seit-21102026). | M14 |
| **Hilfslinie** | Seit 21.10.2026 (D2): dauerhafte Hilfslinie einer View, wird **nicht gedruckt** und nicht exportiert; Ein-/Ausblenden über den Layer. Temporäre Hilfslinien beim Zeichnen sind keine Annotation (siehe [UI](../ui/ui-README.md#eingabehilfen-nach-archicad)). | M13.1 |
| **Änderungswolke** | Seit 21.10.2026 (H4): markiert eine Änderung, mit Verweis auf den Index (siehe [Layouts](../plaene/plaene-README.md#seit-21102026)) | M14 |
| Raumstempel | Seit 21.10.2026 Teil der [Zone](zone.md), keine eigene Annotation | M19 |
| Spline, Figur (Bild/PDF) | Später (G4) | später |

**Bögen werden wie in DXF gespeichert** (beschlossen am 12.10.2026): Kreise und Kreisbögen als Mittelpunkt, Radius, Start- und Endwinkel; gekrümmte Polylinien-Abschnitte als *Bulge*, ein Wert pro Abschnitt. So gehen [Import](../text-basiertes-speichern/text-basiertes-speichern-README.md#import) und Export von DXF/DWG ohne Umrechnung.

## Ansichten (Views)

Views sind selbst Dateien: `views/<view-id>/view.json` mit Typ und Geschoss bzw. Schnittlinie, seit M24 Project Records. Gebaut ist die Grundriss-View (#577): `viewType` `floorPlan`, `name` und `storeyRef`. Jedes Geschoss hat genau eine; sie entsteht, heißt und verschwindet mit ihm, samt ihren Annotationen und Overrides. Views im alten Format (`viewType` `plan`, `dependencies.storeyRefs`, `display`) und Projekte ohne Views bleiben gültig; das Öffnen stellt sie um ([#579](https://github.com/ghostcrawler24/Formwerk/issues/579)). Die **Planlinien werden immer aus dem 3D-Modell berechnet** und nicht gespeichert.

**Seit 13.10.2026:** Im MVP gibt es **Grundriss, Schnitt, Ansicht und 3D**. Schnitte und Ansichten entstehen über eine Linie, die man im Grundriss zeichnet; sie kommen mit M25. Die Darstellung (Ausschnitt, Maßstab, Kombinationen, Stil) steht nicht in `view.json`, sondern in den **Saved Views** (gebaut mit M24, siehe [Views, Layouts und Plansets](../plaene/plaene-README.md#saved-views)).

| Art | Views | Was ein 3D-Bauteil zeigt |
| --- | --- | --- |
| **2D** | Grundriss, Schnitt, Ansicht | Schnittschraffuren (aus den Baustoffen), Schnitt- und Umrisslinien mit Stiften. Diese Einstellungen gehören zum 3D-Bauteil, werden aber nur in 2D dargestellt. Dazu kommen die Annotationen der View. |
| **3D** | Perspektive, Isometrie, Kamera | Volumen, Oberfläche und Textur |

Jede Saved View legt ihr **Stiftset** fest (`penSetRef`, siehe [CAD-Attribute](cad-attribute.md#layer-stifte-schraffuren-und-baustoffe-nach-archicad-art)). Beschlossen am 08.10.2026 für die View, seit 13.10.2026 bei der Saved View.

## View Overrides

**View Overrides** ändern nur die Darstellung eines Bauteils in einer View: Stift, Farbe, Füllung, Linientyp, Sichtbarkeit. Seit 21.10.2026 auch als **Override-Regeln** nach Kriterien (gebaut, siehe [Override-Regeln](cad-attribute.md#override-regeln)).

**Gebaut mit [#591](https://github.com/ghostcrawler24/Formwerk/issues/591) (M24).** Ein View Override ist ein Project Record neben seiner View, `views/<view-id>/overrides/<id>.json` (ID-Präfix und Zähler `override`):

```json
{ "id": "override-001", "recordSchemaVersion": 1, "type": "viewOverride", "overrideType": "graphical",
  "references": { "viewRef": "view-001", "targetObjectRef": "wall-001" },
  "parameters": { "color": "#ff0000", "visibility": "visible" } }
```

- **Felder** unter `parameters`, je nur wenn genannt: `visibility` (`visible`, `hidden`), `pen` (1–255), `color` und `fill` (`#rrggbb`), `lineTypeRef` (Linientyp). Sie zeichnen wie bei einer [Override-Regel](cad-attribute.md#override-regeln) und gelten Feld für Feld vor den Regeln, dem Umbau-Filter und dem Stiftset (siehe [Reihenfolge](cad-attribute.md#umbau-filter)).
- **Wirkung:** in allen Saved Views dieser View und in keiner anderen View, auch nicht, wo ihr Geschoss im Grundriss darüber durchscheint. 3D ändert sich nie.
- **Sichtbarkeit** gilt vor den Regeln und dem Umbau-Filter; was auf einem ausgeblendeten Layer liegt, bleibt verborgen. Fenster und Türen gehen mit ihrer Wand, auch gegen eine Regel, wenn sie keinen eigenen View Override mit `visibility` haben. Was der Grundriss nicht zeigt, trifft auch „nach Kriterien auswählen“ nicht.
- **Prüfung:** Ein anderer `overrideType` als `graphical` und jedes andere Feld, z. B. `offset`, ist ein Validation Error mit Grund und wird schon beim Setzen abgelehnt; geschrieben wird dann nichts. Ein Fehler sind auch ein falscher Wert, ein `lineTypeRef` ohne Linientyp und ein `viewRef` auf eine andere View als die des Ordners. Einen Linientyp, den ein View Override nennt, kann man nicht löschen.
- **Änderungen:** „Darstellung in View ändern“ (`SetViewOverride`) setzt die genannten Felder für ein oder mehrere Bauteile des Geschosses der View; ein leerer Wert nimmt das Feld weg, und ohne Feld verschwindet der View Override. „Darstellung in View zurücksetzen“ (`ResetViewOverrides`) entfernt ihn, nach der ID des Bauteils oder nach seiner eigenen. Beides ist je ein Undo-Schritt.
- **In der Oberfläche** ([#592](https://github.com/ghostcrawler24/Formwerk/issues/592)): *Darstellung in dieser View…* im Kontextmenü des Grundrisses setzt sie für die Auswahl, der Navigator listet die der gewählten View und setzt sie zurück (siehe [Views, Layouts und Plansets](../plaene/plaene-README.md#view-overrides-setzen-und-finden)).
- **KI** ([#596](https://github.com/ghostcrawler24/Formwerk/issues/596)): `setViewOverride` und `resetViewOverrides` (siehe [KI](../plaene/plaene-README.md#ki)).
- **Mit dem Bauteil:** Wird ein Bauteil gelöscht, gehen seine View Overrides und die seiner Fenster und Türen im selben Undo-Schritt mit, mit einem Geschoss die seiner View. Kopien eines Bauteils haben keinen. Kommt ein Bauteil auf ein anderes Geschoss, bleibt der View Override und zeichnet nichts, bis es zurück ist oder man ihn entfernt; eine Warnung sagt es.
- **Warnungen** gibt es auch für einen View Override ohne Bauteil oder mit einem fehlenden und für den zweiten desselben Bauteils in einer View. Zwei entstehen, wenn zwei Branches je einen anlegen: Beide zeichnen, der spätere nach Dateiname gewinnt Feld für Feld, und das nächste Ändern macht einen daraus.
- **Branches:** In den Working Changes und im Merge ist er eine eigene Zeile „View Override wall-001“ und wird Feld für Feld gemischt. Löscht der Merge das Bauteil, geht er mit. Compare Mode und Views auf andere Branches zeichnen jeden Stand mit seinen eigenen View Overrides; die Pläne eines Merge zeichnen ohne und zeigen alles.
- **Feldnamen:** `view_override.rs` im Kernel, `view_overrides.rs` im Orchestrator; Commands `view_override_parameters`, `set_view_override` und `reset_view_overrides`; im Projektzustand `viewOverrides` mit `id`, `viewId`, `entityId` und `values`.

**Im MVP nur Darstellung** (beschlossen am 12.10.2026): Geometrische Overrides, die in einer View die Geometrie ändern, kommen später. So zeigt ein Plan immer das echte Modell. Das entspricht ADR [0006](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0006-generated-view-geometry-is-not-directly-editable.md); ADR [0114](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0114-mvp-view-overrides-support-graphical-and-limited-geometric-overrides.md), der eingeschränkte geometrische Overrides erlaubte, wird angepasst.

## Später

Geometrische View Overrides. Bauteillisten sind seit 21.10.2026 im MVP (siehe [BIM-Daten](../bim-daten/bim-daten-README.md#listen)), Override-Regeln nach Kriterien ebenso (siehe [Darstellung nach Archicad](../plaene/plaene-README.md#darstellung-nach-archicad)). Pläne/Layouts und PDF-Export sind seit 13.10.2026 **im MVP** (siehe [Views, Layouts und Plansets](../plaene/plaene-README.md)).

Quellen: ADR [0106](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0106-annotations-and-dimensions-are-separate-from-3d-objects.md)–[0126](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0126-mvp-defers-schedule-and-quantity-table-records.md) · Beispiel: [`fixtures/valid-view-documentation`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-view-documentation/views/view-ground-plan/)
