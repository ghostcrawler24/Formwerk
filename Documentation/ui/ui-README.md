# UI

Grundlage ist das UI-Template [`Refernez/formwerk-ui.html`](../../Refernez/formwerk-ui.html). Es enthält **nur** Markup, Styles und minimale UI-Logik (Tabs, Flow-Schalter, aktive Zustände, verschiebbare Palette, Dialog). Es gibt keine 3D-Engine, kein Datenmodell und keinen KI-Aufruf.

In der [Zielarchitektur](../software-architektur/software-architektur-README.md) ist die Oberfläche die **UI Shell** (React + TypeScript in Tauri). Sie zeigt die CAD-Oberfläche und schickt grobe Absichten („Wand verschieben“) an den Rust-Kern. Prüfen, Speichern, Geometrie, Provenance und Git-Zustand gehören **nicht** in die UI.

**Stand:** Template vorhanden (reines HTML/CSS/JS, ohne Anbindung). Die React-Umsetzung ist beschlossen, aber nicht gebaut.

## Umfang im MVP

**Stand:** Beschlossen am 12.10.2026

- **Das Konzept des Templates bleibt.** Es braucht aber **mehr Präzision**: genaue Maße, Zustände und Abläufe für jede Oberfläche (siehe [Abgleich mit dem Projektmodell](#abgleich-mit-dem-projektmodell)).
- **Voll modularer Aufbau** (beschlossen am 12.10.2026 für das MVP): Funktionen und UI-Elemente lassen sich frei anordnen. Panels (Werkzeugleiste, Bauteile, KI-Chat, Eigenschaften, Git, Node-Ansicht …) können **angedockt, verschoben, in der Größe geändert und ausgeblendet** werden, die Anordnung wird gespeichert.
  - Jedes Panel ist dafür eine **abgeschlossene Komponente**, wie der [Viewport](../software-architektur/rendering-export.md#viewport-als-abgeschlossene-komponente). Es kennt seinen Platz im Layout nicht.
  - Die Anordnung wird **pro Nutzer lokal** gespeichert, nicht im Projekt, wie bei VS Code. So landet sie nicht in Git und jeder im Team behält sein eigenes Layout.
  - Das Layout des Templates ist die **Standard-Anordnung**, zu der man jederzeit zurückkehren kann.
- **Node-Ansicht** wird parallel zu den Werkzeugen entwickelt (siehe [Node-Flow](../node-flow/node-flow-README.md#umfang-im-mvp)).

## Layout (Normalmodus)

```text
┌────────────────────────────────────────────────────────────┐
│ Topbar                                                     │
├────────┬──────────────────────────────────┬────────────────┤
│ Werk-  │                                  │ Seitenpanel    │
│ zeug-  │            Viewport              │ [Bauteile]     │
│ leiste │    3D-Canvas oder Grundriss      │ [KI-Chat]      │
│        │                                  │                │
├────────┴──────────────────────────────────┴────────────────┤
│ Statusleiste                                               │
└────────────────────────────────────────────────────────────┘
```

| Bereich | Größe | Inhalt |
| --- | --- | --- |
| **Topbar** | 44 px hoch | Logo, Projektname (editierbar), Umschalter **3D / Grundriss**, Schalter **Flow**, Buttons **Neu**, **Import…**, **Git-Export (ZIP)** |
| **Werkzeugleiste** | 52 px breit, links | Auswahl, Wand, Decke, Stütze, Fenster, Tür · Trenner · Verschieben, Messen |
| **Viewport** | Rest | Platzhalter. Die Engine hängt ihr `<canvas>` in `#viewport` ein. Einblendungen (Toast) erscheinen unten. |
| **Seitenpanel** | 300 px breit, rechts | Zwei Tabs: **Bauteile** und **KI-Chat** (siehe unten) |
| **Statusleiste** | 26 px hoch | Koordinaten x/y, Hinweistext, Zähler „n Blöcke · m Sub-Blöcke“ |

### Tab „Bauteile“

- **Bauteil-Liste:** pro Zeile Nummer (`#1`), Name und Schloss zum Sperren. Subblöcke (Fenster, Tür) stehen eingerückt unter ihrem Host.
- **Eigenschaften:** Formular zum gewählten Bauteil, z. B. „Höhe [mm]“, dazu **Sperren** und **Löschen**. Ohne Auswahl: „Kein Bauteil ausgewählt.“
- **Schloss** (beschlossen am 12.10.2026): Es sperrt das Bauteil **nur für die KI** (AI Access `locked`), der Nutzer kann es weiter bearbeiten (siehe [Sperre für die KI](../software-architektur/ki-aenderungsablauf.md#sperre-für-die-ki)).

### Tab „KI-Chat“

- Nachrichten: Nutzer rechts, KI links, System-Log mit ✓/✗-Zeilen.
- **`#n`** in der Nachricht verweist auf ein Bauteil, **`@`** öffnet eine Auswahlliste der Bauteile.
- **📎** hängt Bilder oder Skizzen an (Vorschau als Thumbnails).
- **Im MVP dazu** (beschlossen am 12.10.2026): Referenzen auf Storeys und einzelne Parameter, nicht nur auf Bauteile, und als Anhänge auch PDFs, sonstige Dateien und Webseiten per Link (siehe [Kontext: Referenzen und Anhänge](../software-architektur/ki-aenderungsablauf.md#kontext-referenzen-und-anhänge)).
  - Schreibweise mit lesbaren IDs statt `#n`: `#storey-ground`, `#wall-001`, `#wall-001.height`. `@` sucht über alle drei Arten.
  - Was ausgewählt ist, lässt sich **wie in VS Code direkt im Chat referenzieren**: Elemente aus jeder Ansicht, Parameter aus der Node-Ansicht.
- Aufklappbar: Verbindungsstatus (Punkt + Text) und Feld für den API-Schlüssel.
- **Enter** sendet, **Shift+Enter** macht einen Zeilenumbruch.

### Import-Dialog

Wahl zwischen **ZIP-/.cadagent-Datei** und **entpacktem Git-Ordner** (siehe [Drei Formen](../text-basiertes-speichern/text-basiertes-speichern-README.md#drei-formen)).

## Flow Mode

Ein **vereinfachtes Dashboard**, eingeschaltet über den Schalter „Flow“ in der Topbar. Topbar, Werkzeugleiste, Seitenpanel und Statusleiste verschwinden, der Viewport füllt den ganzen Bildschirm. Darüber liegen drei Glas-Overlays:

| Overlay | Position | Inhalt |
| --- | --- | --- |
| Ausstieg | oben rechts | Logo und Schalter zum Verlassen des Flow Mode |
| Werkzeugpalette | links, am ⠿-Griff frei verschiebbar | Dieselben Werkzeuge wie die Werkzeugleiste, dazu **Fang** (Raster + Endpunkte), **Grundriss ↔ 3D** und **Rückgängig** |
| Chat | unten mittig | Karten-Stapel (Nutzer, KI-Antwort, Änderungs-Log mit ✓, System-Hinweis, „denkt …“) und eine Eingabezeile mit 📎: „Beschreibe, was gezeichnet werden soll …“ |

**iPad:** Der Flow Mode wird für Finger und Apple Pencil vereinfacht. Formwerk übernimmt dort im Hintergrund automatisch Schritte für den Nutzer; was genau, ist offen (siehe [Plattformen](../software-architektur/plattformen.md#ipad-eingabe-und-flow-mode)).

> Der Flow Mode ist **kein** Node-Editor. Der [Node-Flow](../node-flow/node-flow-README.md) (Operations-Graphen) hat im Template noch keine Oberfläche.

## Tastenkürzel

Tastenkürzel greifen nicht, solange der Fokus in einem Eingabefeld liegt.

| Taste | Aktion | Objekttyp |
| --- | --- | --- |
| **Q** | Auswahl | – |
| **W** | [Wand](../zeichenwerkzeuge/wand.md) | `wall` |
| **F** | [Decke](../zeichenwerkzeuge/decke.md) | `slab` |
| **C** | [Stütze](../zeichenwerkzeuge/stuetze-balken.md) | `column` |
| **N** | [Fenster](../zeichenwerkzeuge/fenster-tuer.md) | `window` |
| **D** | [Tür](../zeichenwerkzeuge/fenster-tuer.md) | `door` |
| **G** | Verschieben | – |
| **M** | Messen | – |
| **Tab** | 3D ↔ Grundriss | – |
| **Strg+Z** | Rückgängig | – |
| **Entf** / **Backspace** | Auswahl löschen | – |

## Schnittstelle zum Backend

Das Template ist **nur für das Aussehen** maßgeblich. Die Ziel-Schnittstelle zwischen UI und Kern ist `BackendClient` (siehe [Modularität](../software-architektur/software-architektur-README.md#modularität)). Die folgenden Objekte beschreiben nur, wie das Template selbst verdrahtet ist.

Das Template hängt über zwei globale Objekte am Backend. Alle Element-IDs sind identisch zur funktionalen Referenz `formwerk-flow.html`, damit sich die Logik 1:1 zurückverdrahten lässt.

**`window.FW_UI`:** Callbacks, die die UI auslöst und das Backend implementiert.

| Callback | Ausgelöst durch |
| --- | --- |
| `onToolSelect(id)` | Werkzeug gewählt: `select`, `wall`, `slab`, `column`, `window`, `door`, `move`, `measure` |
| `onViewChange(mode)` | Ansicht `3d` oder `plan` |
| `onFlowToggle(on)` / `onSnapToggle(on)` | Flow Mode bzw. Fang an/aus |
| `onUndo()` | Rückgängig |
| `onNew()` / `onExport()` / `onImport(kind)` | Topbar-Buttons; `kind` ist `zip` oder `folder` |
| `onProjectRename(name)` | Projektname geändert |
| `onChatSend(text, source)` | Chat-Nachricht; `source` ist `panel` oder `flow` |
| `onAttachClick(source)` | 📎 geklickt |
| `onApiKeyChange(key)` | API-Schlüssel geändert |
| `onElementSelect(uuid)` / `onElementLockToggle(uuid)` | Zeile in der Bauteil-Liste bzw. deren Schloss |
| `onPropChange(uuid, key, value)` | Eigenschafts-Feld geändert |
| `onDeleteSelected()` | Löschen |

**`window.FW_VIEW`:** Render-Helfer, die das Backend aufruft, um die UI zu füllen.

| Helfer | Wirkung |
| --- | --- |
| `setBauteile([{uuid, no, name, locked, sub}])` | Bauteil-Liste rendern |
| `setProps(html \| null)` | Eigenschaften-Panel füllen (`null` = leer) |
| `addChatMessage(kind, text, imgSrcList?)` | Chat-Nachricht; `kind` ist `user`, `ai` oder `sys` |
| `addFlowCard(kind, html)` | Flow-Karte; `kind` ist `fuser`, `fai`, `flog`, `fsys` oder `wait` |
| `setAttachThumbs([{src, name}])` | Anhang-Vorschau (Panel und Flow) |
| `setCoords(text)` / `setHint(text)` / `setCount(text)` | Statusleiste |
| `setConn(ok, text)` | Verbindungsstatus im Chat |
| `toast(text)` | Einblendung unten |
| `setFlow(on)` / `setView(mode)` / `setTool(id)` | UI-Zustand programmatisch setzen |

## Abgleich mit dem Projektmodell

Diese Punkte im Template passen noch nicht zu den Beschlüssen in den anderen Bereichen:

- **IDs:** Das Template arbeitet mit `uuid` und laufenden Nummern (`#3`). Es gelten die lesbaren, stabilen IDs des Projektformats wie `wall-001` (siehe [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md)); das Template ist nur für das Aussehen maßgeblich.
- **Einheiten:** Das Beispiel-Formular zeigt „Höhe [mm]“ mit `2700`, die Testprojekte speichern Meter (`"height": 2.8`). Seit 12.10.2026 geklärt: Die Anzeige ist frei einstellbar, gespeichert wird in Metern (siehe [Einheiten](../zeichenwerkzeuge/cad-attribute.md#einheiten)).
- **Export:** „Git-Export (ZIP)“ und der `.cadagent`-Import setzen die gepackte Form voraus. Die kommt später; im MVP fallen die beiden Buttons weg, der Austausch läuft über GitHub (siehe [Drei Formen](../text-basiertes-speichern/text-basiertes-speichern-README.md#drei-formen)).
- **Fehlende Werkzeuge:** [Treppe](../zeichenwerkzeuge/treppe.md), Dach, Geländer, [Balken](../zeichenwerkzeuge/stuetze-balken.md) (`beam`), [Freiform](../zeichenwerkzeuge/freiform.md), [Objekt](../zeichenwerkzeuge/objekt.md) (`genericObject`) und alle [2D-Werkzeuge](../zeichenwerkzeuge/2d-annotationen.md). Alle gehören ins MVP.
- **Fehlende Ansichten:** Nur 3D und Grundriss; Schnitt und Ansicht fehlen.
- **Fehlende Oberflächen**, die Zielarchitektur und ADRs voraussetzen:
  - Working Changes, Git-Historie als Grafik, Branch-Vergleich, Merge mit Konfliktlösung, Push/Pull, GitHub Issues ([Git-Struktur](../git-struktur/git-struktur-README.md#umfang-im-mvp))
  - Hinweise und ihre Einstellung (einmal bestätigen oder ganz ausschalten, siehe [Fenster und Tür](../zeichenwerkzeuge/fenster-tuer.md))
  - Wahl des AI Interaction Mode und Prüfung von AI Change Sets: Hervorhebung im Viewport, **Alle annehmen** oder pro Eintrag ([Prüfen im Modell](../software-architektur/ki-aenderungsablauf.md#prüfen-im-modell))
  - Provenance
  - Node-Editor und Node-Ansicht eines Bauteils ([Node-Flow](../node-flow/node-flow-README.md))
  - Layer, Materialien, Aufbauten ([CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md))
  - Einheiten pro Projekt und die Bemaßungseinheit pro View ([Einheiten](../zeichenwerkzeuge/cad-attribute.md#einheiten))
  - Import-Dialog für DWG, DXF, IFC und OBJ mit dem Vorschlag Freiform oder Objekt, den der Nutzer ändern kann ([Import](../text-basiertes-speichern/text-basiertes-speichern-README.md#import)), und ein Export-Dialog für dieselben Formate ([Rendering und Export](../software-architektur/rendering-export.md#drei-ebenen-für-den-export))
  - Nach dem MVP: Routinen-Editor ([Routinen](../routinen/routinen-README.md))
- **Technik:** Das Template ist reines HTML/JS; Ziel ist React + TypeScript in Tauri. Die Funktionsreferenz `formwerk-flow.html`, auf die das Template verweist, liegt nicht in diesem Repo.

Quellen: [`Refernez/formwerk-ui.html`](../../Refernez/formwerk-ui.html) · Frontend-Oberflächen laut Zielarchitektur: [`target-application-architecture-proposal.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/target-application-architecture-proposal.md)
