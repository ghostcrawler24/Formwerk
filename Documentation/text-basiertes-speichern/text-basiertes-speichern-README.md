# Text-basiertes Speichern

## Grundidee

Ein Projekt ist ein **Ordner aus kleinen JSON-Dateien** (Herkunftsprotokoll als JSON Lines) – eine einzige Quelle der Wahrheit. Daraus folgt:

- **Git** kann jedes Bauteil einzeln versionieren und vergleichen (siehe [Git-Struktur](../git-struktur/git-struktur-README.md)).
- Die **KI** kann das Projekt lesen und gezielt ändern.
- **Diffs** zeigen „Wand geändert“ statt „Binärdatei geändert“.

| Thema | Details |
| --- | --- |
| Welche Datei liegt wo? | [ordnerstruktur.md](ordnerstruktur.md) |
| Welche Felder hat jede Bauteil-Datei? | [bauteil-datei.md](bauteil-datei.md) |

## Drei Formen

Das ursprüngliche Speichermodell kennt **drei Formen**:

| Form | Zweck | Stand |
| --- | --- | --- |
| **Entpackt** – Git-Ordner | Arbeiten, Versionierung, Team | Beschlossen |
| **Gepackt** – `.cadagent`-Datei | Mailen, Archivieren | Später (beschlossen am 12.10.2026). Im MVP läuft der Austausch über GitHub. |
| **Export** – DWG / DXF / IFC / OBJ | Austausch, verlustbehaftet, nie ein zweites Speichern | Im MVP (beschlossen am 12.10.2026, ADR [0129](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0129-mvp-defers-first-class-ifc-exchange.md) wird angepasst) |

## Regeln

- **Ein Bauteil = eine Datei.** Das hält Git-Diffs und das Zusammenführen sauber.
- **Ordner = Ordnung, nicht Wahrheit.** Dass ein Fenster in der Wand sitzt, steht im JSON (`hostRef`). Der Ordner macht es nur sichtbar.
- **Geschosse sind Verweise, keine Ordner.** Ein Bauteil gehört keinem Geschoss, es bezieht sich darauf.
- **Detailtiefe ist nicht begrenzt** (siehe [Verschachtelung](#verschachtelung)).
- **Beziehungen stehen beim abhängigen Element** (beschlossen am 21.10.2026): `hostRef` beim Subblock, eine [Verschneidung](../zeichenwerkzeuge/verschneidung.md) beim Ziel (seit 23.11.2026 als Nodes in seinem Graphen, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)), die Mitglieder einer Gruppe in der Gruppe. Eine neue Beziehung ändert so nur eine Datei.
- **Nur lokal, nie im Projekt** (beschlossen am 21.10.2026): was nur die Bedienung betrifft, z. B. Auswahl, Benutzerursprung, temporäre Hilfslinien, Fangradius (siehe [Leitplanken](../archicad-funktionen.md#text-basiertes-speichern)).
- **Was nie gespeichert wird:** 3D-Körper, Wandschichten, Öffnungslöcher, Meshes, Planlinien, Mengen und Weltkoordinaten; seit 21.10.2026 auch Flächen von Zonen, Ergebnisse von Verschneidungen, Werte aus Formeln und Inhalte von Listen. Alles das wird aus den Parametern **berechnet, nie gespeichert** (bestätigt am 23.11.2026, [ADR 0020](../../docs/adr/0020-grundsaetze-des-node-graphen.md)); was Formwerk dabei zwischenhält, liegt außerhalb von Git und lässt sich jederzeit neu berechnen. Der Cache-Schlüssel ist die ID plus ein Hash der Eingaben, bei einem Element-Verweis auch der Eingaben des verwiesenen Elements. Einzige Ausnahme: Ein Detail wie eine Wandschicht, das man erweitert, bekommt über die *Promotion* eine eigene Datei (siehe [Verschachtelung](#verschachtelung)). Gespeichert sind auch dann nur Parameter und Nodes, nie der berechnete Körper.

## Verschachtelung

**Stand:** Beschlossen am 12.10.2026 für das MVP. Gebaut mit M7 ([ADR 0022](../../docs/adr/0022-verschachtelung-und-promotion.md)): Jedes Bauteil darf Host sein, beliebig tief; Freiform und Objekt setzt *In Block aufnehmen* in ein anderes Bauteil; Rahmen, Verglasung, Fensterbänke, Zarge und Türblatt werden mit *Detail fördern* zu eigenen Bauteilen ([Gefördertes Detail](../zeichenwerkzeuge/detail.md)). Eine Schleife der Hosts ist der Validation Error `hostCycle`, eine Datei außerhalb des Ordners des obersten Blocks `subblockOutsideBlockFolder`, ein Block mit `hostRef` `blockWithHost`. Flügel, Beschlag und Wandschichten in den Beispielen unten zeigen die Idee und sind noch keine eigenen Bauteile.

Die Textstruktur begrenzt **nicht**, wie tief Elemente voneinander abhängen. Ein Element, das schon Teil eines anderen ist, kann selbst noch detaillierter dargestellt werden und eigene Subblöcke bekommen, die von ihm abhängen. Beispiel: Wand → Fenster → Fensterflügel → Beschlag.

```mermaid
flowchart LR
    wall["Wand<br/>Block"] --> win["Fenster<br/>Subblock"]
    win --> sash["Flügel<br/>Subblock vom Fenster"]
    sash --> hw["Beschlag<br/>Subblock vom Flügel"]
```

*Als Datei: [SVG](diagramme/svg/verschachtelung.svg) · [PNG](diagramme/png/verschachtelung.png)*

- Jede Ebene verweist mit `hostRef` auf die Ebene darüber. **Nur `hostRef` legt die Verschachtelung fest.**
- **Flache Ablage** (beschlossen am 12.10.2026): Alle Subblöcke eines Blocks liegen, egal wie tief, **flach im Ordner dieses Blocks**, z. B. `objects/wall-001/sash-001.json` mit `hostRef: window-001` (siehe [Ordnerstruktur](ordnerstruktur.md)). Gründe:
  - Die Information steht nur an einer Stelle. Ordner und `hostRef` können sich nicht widersprechen.
  - Ein Element umzuhängen ändert nur ein Feld. Git-Diffs und AI Change Sets bleiben klein und leicht zu prüfen.
  - Die KI arbeitet mit IDs, nicht mit Pfaden. Den Baum bekommt sie vom Project Kernel aus den `hostRef`-Verweisen (siehe [KI-Änderungsablauf](../software-architektur/ki-aenderungsablauf.md)). In der App zeigt die Bauteil-Liste ihn eingerückt.
- **Promotion bei Bedarf** (beschlossen am 12.10.2026): Innere Details wie Wandschichten oder Rahmen sind *Object Components* ohne eigene ID und werden nur berechnet. Erst wenn man ein Detail erweitert, z. B. Nodes an die Fassadenschicht hängt oder einem Rahmen eigene Subblöcke gibt, bekommt es eine **eigene ID** und wird ein eigenes Element (*Promotion*, siehe [Glossar](../../GLOSSARY.md#projekt-und-speicherung)). Alles, was nur berechnet wird, bleibt ohne ID, z. B. die Paneele eines Raster-Nodes (siehe [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#gespeichert-wird-die-zusammensetzung)).
  Gebaut ist das für die Details von Fenster und Tür (`type` `part`, z. B. `objects/wall-001/part-001.json` mit `hostRef: window-001`): siehe [Gefördertes Detail](../zeichenwerkzeuge/detail.md).
- **Geänderte ADRs:** Laut ADR war ein Subblock nur in einem Block erlaubt und Promotion erst nach dem MVP vorgesehen. Beides wird angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).
- **Löschen** (beschlossen am 12.10.2026): Wird ein Host gelöscht, werden **alle Elemente, die von ihm abhängen, mit gelöscht**, über alle Ebenen. Wand löschen löscht also Fenster, Flügel und Beschlag. Jedes gelöschte Element erscheint als eigener Change Entry, damit man in den Working Changes und im AI Change Set sieht, was alles wegfällt.
  - Das gilt nur für Elemente, die über `hostRef` darin sitzen. **Annotationen** wie Bemaßungen, die sich nur auf ein Bauteil beziehen, werden nicht gelöscht, sondern wie bisher als „orphaned“ markiert (siehe [2D-Annotationen](../zeichenwerkzeuge/2d-annotationen.md#annotationen)).
- **Ändern:** Passt ein abhängiges Element nach einer Änderung am Host nicht mehr, gibt es eine Warnung statt einer Sperre (siehe [Fenster und Tür](../zeichenwerkzeuge/fenster-tuer.md)). Das Element bleibt, wie es ist, und wird markiert (siehe [Fehler und Warnungen](../software-architektur/software-architektur-README.md#fehler-und-warnungen)).

## Gruppen und Module

**Stand:** Beschlossen am 21.10.2026 (C8, J2, [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut

Beide fassen Bauteile zusammen, aber verschieden stark:

| | **Gruppe** | **Modul** |
| --- | --- | --- |
| Was | Mehrere Bauteile werden gemeinsam ausgewählt und bearbeitet (Strg+G) | Ein Original (z. B. Wohnungstyp, Treppenhaus), das mehrfach als **verknüpfte Instanz** platziert wird |
| Beziehung | *Organizing Relationship*: nur einsortiert | Die Instanz zeigt das Original; eine Änderung am Original ändert alle Instanzen |
| Gespeichert | `groups/<group-id>.json` mit der Liste der Mitglieder; die Bauteile selbst bleiben unverändert | `modules/<module-id>/` mit `module.json` und den Bauteilen des Originals wie unter `objects/`; jede Instanz ist ein Block mit Verweis auf das Modul, Lage und Drehung |
| Bauteile der Instanz | – | nicht gespeichert, sondern aus dem Original berechnet; sie haben keine eigene ID und werden als `<instanz-id>/<id im Modul>` angesprochen (z. B. in Listen, Issues, KI) |
| Auflösen | Gruppe löschen, die Bauteile bleiben | Instanz auflösen: ihre Bauteile werden einzelne Bauteile unter `objects/` mit neuen IDs |

- **Git:** Eine Änderung am Original ist eine Änderung an dessen Dateien, nicht an jeder Instanz. Ein Merge bleibt pro Bauteil des Originals.
- **Verschachtelt:** Gruppen in Gruppen sind erlaubt; Module in Modulen auch, Zyklen sind ein Validation Error.
- **Overrides an einzelnen Instanzen** (z. B. eine Wohnung gespiegelt mit anderem Bodenbelag) kommen später; gespiegelt und gedreht werden darf eine Instanz schon im MVP.
- **Module aus anderen Projekten** (Hotlinks) kommen später, voraussichtlich über Git-Submodule.
- **Anders als Archicad:** keine Reservierung von Elementen (Teamwork); parallel gearbeitet wird über Model Branches (J1, siehe [Git-Struktur](../git-struktur/git-struktur-README.md#merge-und-konflikte)).

## Import

**Stand:** Beschlossen am 12.10.2026 für das MVP, nicht gebaut

Importierte 2D- und 3D-Elemente werden **in das Grundformat (Text) umgewandelt** und, wo möglich, **über den Node-Flow parametrisiert**. Was sich keinem Werkzeug zuordnen lässt, wird eine [Freiform](../zeichenwerkzeuge/freiform.md). Die Originaldatei bleibt als Asset im Projekt (siehe [Rendering und Export](../software-architektur/rendering-export.md#import)).

| Format | Art | Wird zu |
| --- | --- | --- |
| **DWG**, **DXF** | 2D | 2D-Elementen einer View (Linie, Polylinie, Kreis, Schraffur, Text …) |
| **IFC** | 3D mit Bedeutung | Werkzeug-Bauteilen (`IfcWall` → Wand …), sonst Freiform |
| **OBJ** | 3D, nur Meshes | Objekt (nicht parametrisierbar) |

- **DWG** ist proprietär. Sauber lesen lässt es sich nur mit der kostenpflichtigen Bibliothek der Open Design Alliance (wie beim Export, siehe [Rendering und Export](../software-architektur/rendering-export.md#drei-ebenen-für-den-export)).
- **Parametrisierbar** (beschlossen am 12.10.2026) ist ein Import nur, wenn die Datei selbst parametrische Angaben enthält: IFC mit Extrusionen und Achsen, DWG/DXF mit Linien, Bögen und Schraffuren. **Reine Meshes** (OBJ, Mesh-Geometrie in IFC) werden im MVP **nicht parametrisiert**, sondern als Objekt übernommen. Formen in Meshes zu erkennen, eventuell mit KI, kommt später.
- **Freiform oder Objekt:** Formwerk schlägt es nach dieser Regel vor, der Nutzer kann es im Import-Dialog ändern (siehe [Freiform](../zeichenwerkzeuge/freiform.md)).

Quellen: [`dokumentation/cadagent/git/spechermodell.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/spechermodell.md) · ADR [0007](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0007-project-entity-identity-is-decoupled-from-project-record-shape.md)–[0011](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0011-mvp-stores-cad-attributes-in-grouped-project-records.md), [0063](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0063-geometry-cache-keys-include-object-id-and-input-hash.md), [0087](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0087-mvp-imported-assets-are-committed-project-data.md)–[0092](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0092-mvp-imported-asset-conversions-are-derived-caches.md), [0127](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0127-mvp-quantities-are-derived-not-stored-on-objects.md)
