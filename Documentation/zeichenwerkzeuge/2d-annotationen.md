# 2D-Werkzeuge (Annotationen) und Views

## Annotationen

- 2D gehört **nicht zum 3D-Modell**, sondern immer zu **genau einer Ansicht (View)**. Die Dateien liegen in `views/<view-id>/annotations/`.
  - Die View ist das **Original**, z. B. der Grundriss EG. Eine Annotation erscheint in **allen Saved Views** dieser View und wird dort **über Layer** ein- und ausgeblendet (beschlossen am 13.10.2026, wie in ArchiCAD, siehe [Views, Layouts und Plansets](../plaene/plaene-README.md)).
  - Ausnahme: 2D-Elemente, die man **direkt auf ein Layout** zeichnet, gehören zum Layout und liegen in `layouts/<layout-id>/annotations/`.
- Beschlossen ist ein **schmales Set**, kein vollständiges 2D-CAD.
- Von Hand gezeichnete und per [Routine](../routinen/routinen-README.md) erzeugte Annotationen haben **dasselbe Format**.
- Ändert sich ein Bauteil, wird die zugehörige Annotation als **„stale“** (veraltet) oder **„orphaned“** (verwaist) markiert, nicht gelöscht. Das ergibt eine Warnung, blockiert aber keinen Commit.

- Hinter jedem 2D-Element steht ein **Graph aus Nodes**, einfacher als bei 3D-Bauteilen. 2D-Flows hängen an genau einer View (siehe [Node-Flow](../node-flow/node-flow-README.md#regeln)).
- Der Kernel liest Annotationen nur allgemein (`annotationType` ist frei) und prüft die Bezüge, nicht den Inhalt.

### Werkzeuge

**Stand:** Beschlossen, alle im MVP (bestätigt am 13.10.2026); Verhalten der einzelnen Werkzeuge beschlossen am 12.10.2026

| Werkzeug | Verhalten |
| --- | --- |
| **Linie** | Hat einen Anfangs- und einen Endpunkt. Ein zusätzlicher Punkt teilt die Linie in mehrere Linien. Wird eine Linie gekrümmt, wird sie zu einem Kreis(bogen). |
| **Polylinie** | Zusammenhängende Linien mit Zwischenpunkten, die **nicht** in einzelne Linien zerfallen. Ein gekrümmter Abschnitt bleibt Teil der Polylinie und wird nicht zum Kreis. |
| **Kreis** | Vollkreise und Teilkreise (Bögen). Neu im MVP, ADR 0107 nannte ihn nicht. |
| **Schraffur** | 2D-Fläche mit Umriss (auch Bögen und Löcher), die ein gespeichertes [Schraffur-Muster](cad-attribute.md#schraffur-muster) darstellt, wie in ArchiCAD: Vollfläche, Muster oder Mischschraffur in %, mit Vorder- und Hintergrundstift, Ausrichtung und optionaler Konturlinie (beschlossen am 13.10.2026) |
| **Bemaßung** | Zwei Formen: **normale Maße** und **Koten** (Höhenangaben). Beide gibt es einzeln oder als Kette. |
| **Text** | Einfacher Text, der in der View sichtbar ist |
| **Freiform (2D)** | Freie 2D-Form ohne Werkzeug, aus einfachen Nodes aufgebaut. Ihr Haupt-Node enthält nur die View (siehe [Freiform](freiform.md)). Beschlossen am 12.10.2026. |
| Raumstempel | Später (braucht Räume) |

**Bögen werden wie in DXF gespeichert** (beschlossen am 12.10.2026): Kreise und Kreisbögen als Mittelpunkt, Radius, Start- und Endwinkel; gekrümmte Polylinien-Abschnitte als *Bulge*, ein Wert pro Abschnitt. So gehen [Import](../text-basiertes-speichern/text-basiertes-speichern-README.md#import) und Export von DXF/DWG ohne Umrechnung.

## Ansichten (Views)

Views sind selbst Dateien: `views/<view-id>/view.json` mit Typ, Geschossen, sichtbaren Objekten und Darstellungsstil. Die **Planlinien werden immer aus dem 3D-Modell berechnet** und nicht gespeichert.

**Seit 13.10.2026:** Im MVP gibt es **Grundriss, Schnitt, Ansicht und 3D**. Schnitte und Ansichten entstehen über eine Linie, die man im Grundriss zeichnet. Die Darstellung (Ausschnitt, Maßstab, Layer, Stiftset) wandert aus der View in die **Saved Views** (siehe [Views, Layouts und Plansets](../plaene/plaene-README.md#saved-views)).

| Art | Views | Was ein 3D-Bauteil zeigt |
| --- | --- | --- |
| **2D** | Grundriss, Schnitt, Ansicht | Schnittschraffuren (aus den Baustoffen), Schnitt- und Umrisslinien mit Stiften. Diese Einstellungen gehören zum 3D-Bauteil, werden aber nur in 2D dargestellt. Dazu kommen die Annotationen der View. |
| **3D** | Perspektive, Isometrie, Kamera | Volumen, Oberfläche und Textur |

Jede Saved View legt ihr **Stiftset** fest (siehe [CAD-Attribute](cad-attribute.md#layer-stifte-schraffuren-und-baustoffe-nach-archicad-art)). Beschlossen am 08.10.2026 für die View, seit 13.10.2026 bei der Saved View.

## View Overrides

**View Overrides** ändern die Darstellung in einer View: Stift, Farbe, Füllung, Linienart, Sichtbarkeit.

**Im MVP nur Darstellung** (beschlossen am 12.10.2026): Geometrische Overrides, die in einer View die Geometrie ändern, kommen später. So zeigt ein Plan immer das echte Modell. Das entspricht ADR [0006](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0006-generated-view-geometry-is-not-directly-editable.md); ADR [0114](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0114-mvp-view-overrides-support-graphical-and-limited-geometric-overrides.md), der eingeschränkte geometrische Overrides erlaubte, wird angepasst.

## Später

Bauteillisten und geometrische View Overrides. Pläne/Layouts und PDF-Export sind seit 13.10.2026 **im MVP** (siehe [Views, Layouts und Plansets](../plaene/plaene-README.md)).

Quellen: ADR [0106](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0106-annotations-and-dimensions-are-separate-from-3d-objects.md)–[0126](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0126-mvp-defers-schedule-and-quantity-table-records.md) · Beispiel: [`fixtures/valid-view-documentation`](https://github.com/ghostcrawler24/CAD-Agent/tree/4471135/fixtures/valid-view-documentation/views/view-ground-plan/)
