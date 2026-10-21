# UI

Grundlage ist das UI-Template [`Refernez/formwerk-ui.html`](../Refernez/formwerk-ui.html). Es enthält **nur** Markup, Styles und minimale UI-Logik (Tabs, Flow-Schalter, aktive Zustände, verschiebbare Palette, Dialog). Es gibt keine 3D-Engine, kein Datenmodell und keinen KI-Aufruf.

In der [Zielarchitektur](../software-architektur/software-architektur-README.md) ist die Oberfläche die **UI Shell** (React + TypeScript in Tauri). Sie zeigt die CAD-Oberfläche und schickt grobe Absichten („Wand verschieben“) an den Rust-Kern. Prüfen, Speichern, Geometrie, Provenance und Git-Zustand gehören **nicht** in die UI.

**Stand:** Gebaut in M1 als React-Umsetzung in der Tauri-App ([`app/`](../../app/README.md)): die [Startseite](#startseite), eine feste [Grundanordnung](#grundanordnung) über den [Layout-Vertrag](#layout-vertrag), der Grundriss mit dem Wandwerkzeug, das Panel [Prüfung](#prüfung) und der Dialog *Model Commit*; in M2 dazu das [Auswählen](#bearbeiten-auswählen-verschieben-löschen-undoredo) per Klick. Das Template (reines HTML/CSS/JS, ohne Anbindung) bleibt die Vorlage für das Aussehen. Alles Weitere auf dieser Seite ist beschlossen, aber nicht gebaut, wo der Abschnitt nichts anderes sagt.

## Umfang im MVP

**Stand:** Beschlossen am 12.10.2026, präzisiert am 13.10.2026

- **Das Konzept des Templates bleibt.** Es braucht aber **mehr Präzision**: genaue Maße, Zustände und Abläufe für jede Oberfläche (siehe [Abgleich mit dem Projektmodell](#abgleich-mit-dem-projektmodell)).
- **Feste Grundanordnung, frei umstellbar** (beschlossen am 12.10.2026, präzisiert am 13.10.2026): Die [Grundanordnung](#grundanordnung) ist der Standard. Wer will, kann alles neu anordnen, mit einem **einfachen, intuitiven Snapping** (Panel ziehen, Andock-Zonen werden angezeigt). Der modulare Aufbau soll sich **ergänzend** anfühlen und das Arbeiten nie komplizierter machen. Zusätzliche Funktionen lassen sich als eigene Panels anhängen.
  - Jedes Panel ist dafür eine **abgeschlossene Komponente**, wie der [Viewport](../software-architektur/rendering-export.md#viewport-als-abgeschlossene-komponente). Es kennt seinen Platz im Layout nicht; angemeldet wird es über den [Layout-Vertrag](#layout-vertrag).
  - Die Anordnung wird **pro Nutzer lokal** gespeichert, nicht im Projekt, wie bei VS Code. So landet sie nicht in Git und jeder im Team behält seine eigene Anordnung.
  - Zur Grundanordnung kann man jederzeit zurückkehren.
- **Node-Ansicht** wird parallel zu den Werkzeugen entwickelt (siehe [Node-Flow](../node-flow/node-flow-README.md#umfang-im-mvp)).

## Gestaltung: was vermeiden

**Stand:** Beschlossen am 13.10.2026

Formwerk ist ein Arbeitswerkzeug und soll nicht nach austauschbarer Web-App aussehen. Diese Muster sind ausgeschlossen:

| Vermeiden | Gemeint ist |
| --- | --- |
| **Lila-blaue Verläufe** | Farbverläufe von Lila nach Blau, z. B. in Buttons, Hintergründen oder Logos |
| **Zu stark gerundete Ecken** | Große Radien an Panels, Karten und Feldern. Erlaubt sind die [Eckradien](#eckradien) unten. |
| **Inter als Schrift** | Die Schriftart Inter |
| **Pillenförmige Buttons** | Buttons mit voll gerundeten Enden |
| **Glow-Effekte** | Leuchtende Ränder, Schein um Elemente oder Text |
| **Bento-Grid-Layout** | Kachel-Raster aus verschieden großen, abgerundeten Karten |
| **Milchglas-Effekte** | Halbtransparente, unscharfe Flächen (Frosted Glass, `backdrop-filter: blur`) |
| **Übergroße, fette Überschriften** | Headlines, die mehr Platz einnehmen als der Inhalt braucht |
| **Zu viele Schatten** | Schatten als Standard für jede Fläche statt nur dort, wo etwas wirklich über anderem liegt |
| **Generische Farbpaletten** | Standardfarben aus Frameworks oder Betriebssystemen ohne eigenen Charakter. Die eigene Palette wird **erst am Ende** festgelegt, bis dahin bleiben die Farben des Templates. |

### Eckradien

**Stand:** Beschlossen am 13.10.2026

Ecken sind fast so gerundet wie in VS Code, aber **20–50 % weniger**. Grundlage sind die Radius-Tokens von VS Code (`cornerRadius.*` in [`baseSizes.ts`](https://github.com/microsoft/vscode/blob/main/src/vs/platform/theme/common/sizes/baseSizes.ts), Stand 13.10.2026). Formwerk nimmt pro Stufe einen ganzen Pixelwert aus dem erlaubten Bereich.

| Stufe | VS Code | Erlaubt (−20 bis −50 %) | **Formwerk** | Verwendung (wie in VS Code) |
| --- | --- | --- | --- | --- |
| `xs` | 2 px | 1–1,6 px | **1 px** | Checkboxen, Toggles, kleine Markierungen |
| `s` | 4 px | 2–3,2 px | **3 px** | Buttons, Eingabefelder, Toasts |
| `m` | 6 px | 3–4,8 px | **4 px** | Basiswert, z. B. Listeneinträge, Tooltips |
| `l` | 8 px | 4–6,4 px | **6 px** | Menüs, Kontextmenüs |
| `xl` | 12 px | 6–9,6 px | **8 px** | Dialoge, Befehlspalette |

- **Größer als 8 px wird nichts gerundet.**
- **Voll rund** (`50 %`) nur für Elemente, die wirklich rund sind, z. B. Statuspunkte. Nie für Buttons oder Felder (keine [Pillen-Buttons](#gestaltung-was-vermeiden)). Den Wert `cornerRadius.circle` von VS Code übernimmt Formwerk deshalb nicht.
- Panels, View und Leisten, die am Fensterrand oder aneinander anliegen, haben **keine** Rundung.

## Startseite

**Stand:** Beschlossen am 16.10.2026, gebaut in M1 ([#27](https://github.com/ghostcrawler24/Formwerk/issues/27), [#28](https://github.com/ghostcrawler24/Formwerk/issues/28)) bis auf das Anmelden (M17). Ein neues Projekt entsteht in M1 in einem leeren Ordner, den man im Ordner-Dialog wählt, und heißt wie der Ordner.

Beim Start zeigt Formwerk eine **Startseite** statt eines leeren Projekts. Dort kann man:

- **Anmelden** mit dem [Formwerk-Konto](../software-architektur/konto.md) (E-Mail oder Google) oder ein Konto erstellen. Kommt als letzter Schritt des MVP (M17).
- **Neues Projekt anlegen:** Formwerk legt einen Projektordner mit der [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md) an.
- **Projekt öffnen:** einen vorhandenen Projektordner auswählen.
- **Zuletzt verwendet:** eines der kürzlich geöffneten Projekte direkt wieder öffnen.

Die Liste der zuletzt verwendeten Projekte wird **pro Nutzer lokal** gespeichert, nicht im Projekt, wie die Anordnung der Panels.

## Grundanordnung

**Stand:** Beschlossen am 13.10.2026. Gebaut in M1 nur als feste Anordnung ([#29](https://github.com/ghostcrawler24/Formwerk/issues/29), Shell des [Layout-Vertrags](#layout-vertrag)): Topbar, Mitte mit Tabs, rechtes Panel und Statusleiste; das linke Panel gibt es als Platz, in M1 steht dort noch nichts. Ein- und Ausblenden der Panels, Werkzeugleiste und Infobox kommen mit M4L, Split-Views und Umstellen per Snapping mit M4. Weicht vom Template ab (siehe [Layout im Template](#layout-im-template)).

```text
┌──────────────────────────────────────────────────────────────────────┐
│ Topbar (minimal, wie VS Code)                              [◧]  [◨]  │
├───────────────┬──────────────────────────────────────┬───────────────┤
│ Linkes Panel  │ Tabs: Grundriss EG │ Schnitt A │ …    │ Rechtes Panel │
│ [Navigator]   │ ┌──────────────────┬───────────────┐ │               │
│ [Git]         │ │                  │               │ │ KI-Chat       │
│               │ │     View 1       │    View 2     │ │               │
│ ───────────── │ │                  │               │ │ ───────────── │
│ Einstellungen │ └──────────────────┴───────────────┘ │ Bauteil-Liste │
│ des Eintrags  │  Werkzeugleiste: an jeder der 4 Seiten │ (ein/aus)     │
├───────────────┴──────────────────────────────────────┴───────────────┤
│ Statusleiste                                                         │
└──────────────────────────────────────────────────────────────────────┘
```

| Bereich | Inhalt |
| --- | --- |
| **Topbar** | Minimal wie in VS Code. Oben rechts blendet man das **linke und das rechte Panel ein und aus**. Enthält die Menüs *Projekt*, *Attribute* und *Einstellungen* (siehe [Einstellungen](#einstellungen)), darin die [Storey-Verwaltung](#storey-verwaltung), und, wenn der Nutzer sie dort haben will, die [Infobox](#infobox). Der Umschalter 3D / Grundriss des Templates entfällt: Views öffnet man über den Navigator als Tabs. |
| **Linkes Panel** | **Navigator** und **Git**, umschaltbar. Unter dem Navigator die Einstellungen des gewählten Eintrags (siehe [Linkes Panel](#linkes-panel-navigator-und-git)) |
| **Mitte** | Die geöffneten Views und Layouts als **Tabs**, in **1 bis 4 Split-Views** aufteilbar (siehe [Mitte](#mitte-tabs-und-split-views)) |
| **Werkzeugleiste** | An **jeder der 4 Seiten** der Mitte andockbar |
| **Rechtes Panel** | [KI-Chat](#ki-chat), darüber oder darunter die zuschaltbare [Bauteil-Liste](#bauteil-liste) |
| **Statusleiste** | Koordinaten x/y, Hinweistext, Zähler „n Blöcke · m Sub-Blöcke“ und „n Fehler · m Warnungen“ (siehe [Prüfung](#prüfung)); wahlweise die [Infobox](#infobox) |

Beide Seitenpanels lassen sich ausblenden, ganz entfernen oder per Snapping an einen anderen Platz ziehen.

### Prüfung

**Stand:** Beschlossen am 17.10.2026 in der Spec von M1 ([#15](https://github.com/ghostcrawler24/Formwerk/issues/15)), gebaut in M1

Das Panel **Prüfung** listet die [Validation Errors und Warnings](../software-architektur/software-architektur-README.md#fehler-und-warnungen) des Projekts mit Stufe (*Fehler* oder *Warnung*), Bauteil-ID und Meldung, danach die **Geometrie-Hinweise** mit der Stufe *Geometrie-Hinweis*: Wände, die der Kernel annimmt, die `GeometryEngine` aber nicht bauen kann. Ohne Einträge sagt es das. Die Meldungen stehen in M1 im Wortlaut von Kernel bzw. Engine (englisch). Nach jeder Änderung zeigt es den neuen Stand des Projekts. Die Statusleiste zählt dazu „n Fehler · m Warnungen“; Geometrie-Hinweise zählen nicht mit. In M1 meldet sich die Prüfung für das rechte Panel an.

### Layout-Vertrag

**Stand:** Beschlossen am 17.10.2026 in der Spec von M1 ([#15](https://github.com/ghostcrawler24/Formwerk/issues/15)), gebaut in M1 mit einer festen Anordnung

Der *Layout Contract* (Layout-Vertrag) trennt die Komponenten der Oberfläche von ihrer Anordnung. So kann M4 die vereinfachte Anordnung aus M4L ersetzen, ohne eine Komponente anzufassen.

- **Plätze:** Topbar, linkes Panel, Mitte (Tabs), rechtes Panel, Statusleiste, dazu der modale Dialog über allem.
- **Anmeldung:** Jede Komponente meldet sich mit eindeutiger id, Titel und **bevorzugtem** Platz an; eine doppelte id ist ein Fehler. Wo sie wirklich steht, entscheidet die Shell, und die Komponente erfährt es nie.
- **Was eine Komponente darf**, an jedem Platz gleich: Dialoge per id öffnen und schließen, Tabs per id öffnen, Aktionen anbieten (z. B. ein Werkzeug, als Knopf in der Topbar) und in die Statusleiste schreiben (Koordinaten, Hinweistext, Zähler).
- **Menüs** (seit M3, [#73](https://github.com/ghostcrawler24/Formwerk/issues/73)): Eine Aktion kann ein Menü nennen, *Projekt*, *Attribute* oder *Einstellungen*. Die Topbar zeigt diese Aktionen als Einträge des Menüs, die übrigen weiter als Knopf. Ein Menü erscheint, sobald es einen Eintrag hat, in dieser festen Reihenfolge vor den Knöpfen. Wo ihre Aktion landet, weiß die Komponente nicht; M4L und M4 übernehmen die Menüs, ohne eine Komponente anzufassen.
- **Shell in M4L** (ersetzt die feste Shell aus M1): jede Komponente an ihrem bevorzugten Platz; mehrere an einem Seitenplatz stehen untereinander, jede in der Mitte ist ein Tab, höchstens ein Dialog ist offen. Zwei Schalter oben rechts in der Topbar (wie VS Code) blenden das linke und das rechte Panel aus und wieder ein; gedrückt heißt sichtbar (`aria-pressed`). Ein ausgeblendetes Panel nimmt keinen Platz ein, seine Komponenten bleiben eingehängt und behalten ihren Zustand. Ein Seitenpanel ohne Anmeldung nimmt keinen Platz ein, sein Schalter ist ausgegraut. Der Zustand lebt nur im Speicher; Speichern pro Nutzer kommt mit M4. Eine Aktion sagt, ob sie Werkzeug oder Befehl ist (`group`) und welches Symbol sie hat (`icon`, ein Schlüssel aus dem Symbolsatz der Shell); wo sie steht, entscheidet die Shell: Werkzeuge in der Werkzeugleiste links in der Mitte, Befehle und Menüs in der Topbar (seit [#89](https://github.com/ghostcrawler24/Formwerk/issues/89)).

Für Entwickler beschreibt [`app/README.md`](../../app/README.md#layout-vertrag) die Schnittstelle im Code.

### Mitte: Tabs und Split-Views

- **Tabs wie in VS Code:** Mehrere Views und Layouts sind gleichzeitig offen. Jeder Tab hat ein **×** („… schließen“), auch *3D*; gebaut mit [#88](https://github.com/ghostcrawler24/Formwerk/issues/88). Schließt man den aktiven Tab, wird der rechts daneben aktiv, ohne ihn der links; ohne offene Tabs steht in der Mitte „Keine View geöffnet.“. Wieder geöffnet wird ein Tab über `openTab` des [Layout-Vertrags](#layout-vertrag): *3D* über die Aktion *3D* oder die Taste Tab, ein Grundriss mit Tab aus *3D* (der zuletzt angezeigte) oder über ein neues Geschoss, dessen Tab offen dazukommt. Geschlossene Tabs merkt sich die Shell nur im Speicher, solange ihre Anmeldung besteht. Jeden geschlossenen Grundriss öffnet außerdem der Storey-Wechsler oben links am Grundriss wieder (gebaut mit [#94](https://github.com/ghostcrawler24/Formwerk/issues/94): das höchste Geschoss oben, das eigene markiert, ein Klick macht den Grundriss des Geschosses aktiv); sind alle Tabs zu, bleibt die Aktion *3D*.
- **Split-Views:** Die Mitte zeigt **eine** View oder teilt sich in **bis zu 4** Felder. Man wechselt einfach zwischen den Aufteilungen, wie bei den Editor-Gruppen in VS Code.
- **Zweiter Bildschirm:** Eine View lässt sich **ganz lösen** und als eigenes Fenster auf einen zweiten Bildschirm ziehen.

### Linkes Panel: Navigator und Git

- **Navigator:** zeigt die Ordnerstruktur mit Views, Saved Views, Layouts und Plansets (siehe [Views, Layouts und Plansets](../plaene/plaene-README.md)). Ein Klick öffnet den Eintrag als Tab.
- **Darunter**, wie in ArchiCAD: die Einstellungen des gewählten Eintrags (z. B. Format und Plankopf eines Layouts) und Befehle wie **Neues Layout**.
- **Git:** Working Changes, Historie, Branches (siehe [Git-Struktur](../git-struktur/git-struktur-README.md#umfang-im-mvp)).
- **Ebenen** (beschlossen am 21.10.2026, EB5): Panel mit allen Layern in ihren Ordnern und ihrem Status (sichtbar, gesperrt, Drahtmodell, Verschneidungsgruppe), umschaltbar per Klick, dazu die Layer-Kombinationen. Meldet sich über den [Layout-Vertrag](#layout-vertrag) an, Standardplatz links (siehe [Layer](../zeichenwerkzeuge/cad-attribute.md#layer)).

### KI-Chat

Im rechten Panel. Im Template war er ein Tab neben „Bauteile“.

- Nachrichten: Nutzer rechts, KI links, System-Log mit ✓/✗-Zeilen.
- **`#n`** in der Nachricht verweist auf ein Bauteil, **`@`** öffnet eine Auswahlliste der Bauteile.
- **📎** hängt Bilder oder Skizzen an (Vorschau als Thumbnails).
- **Im MVP dazu** (beschlossen am 12.10.2026): Referenzen auf Storeys und einzelne Parameter, nicht nur auf Bauteile, und als Anhänge auch PDFs, sonstige Dateien und Webseiten per Link (siehe [Kontext: Referenzen und Anhänge](../software-architektur/ki-aenderungsablauf.md#kontext-referenzen-und-anhänge)).
  - Schreibweise mit lesbaren IDs statt `#n`: `#storey-ground`, `#wall-001`, `#wall-001.height`. `@` sucht über alle drei Arten.
  - Was ausgewählt ist, lässt sich **wie in VS Code direkt im Chat referenzieren**: Elemente aus jeder Ansicht, Parameter aus der Node-Ansicht.
- Aufklappbar: Verbindungsstatus (Punkt + Text) und Feld für den API-Schlüssel.
- **Modellwahl** (beschlossen am 16.10.2026): Anbieter und Modell sind im Chat frei wählbar, unabhängig vom AI Interaction Mode. Ein neuer Chat startet mit dem Standardmodell des Anbieters (siehe [KI-Anbieter und Zugang](../software-architektur/ki-aenderungsablauf.md#ki-anbieter-und-zugang)).
- **Enter** sendet, **Shift+Enter** macht einen Zeilenumbruch.

### Bauteil-Liste

**Stand:** Beschlossen am 13.10.2026

- Im rechten Panel **ein- und ausschaltbar**, angezeigt **über oder unter dem Chatfenster**.
- Zeigt **nur Namen und Subblöcke**, keine Parameter. Subblöcke stehen eingerückt unter ihrem Host.
- **Ohne Auswahl** nach Geschoss geordnet.
- **Mit Auswahl** rückt das gewählte Bauteil **ganz nach oben**, mit seinen Subblöcken direkt darunter. So sieht man sofort, was alles in diesem Bauteil enthalten ist. Bei Mehrfachauswahl stehen alle gewählten Bauteile oben.
- **Schloss** pro Zeile (beschlossen am 12.10.2026): Es sperrt das Bauteil **nur für die KI** (AI Access `locked`), der Nutzer kann es weiter bearbeiten (siehe [Sperre für die KI](../software-architektur/ki-aenderungsablauf.md#sperre-für-die-ki)).

### Einstellungsdialog

**Stand:** Beschlossen am 13.10.2026

Parameter eines Bauteils bearbeitet man wie in ArchiCAD im **Einstellungsdialog**, geöffnet per **Doppelklick** oder **Tastenkürzel**. Er zeigt die Werkzeug-Einstellungen, also den [Haupt-Node](../node-flow/node-flow-README.md#node-arten). Das Eigenschaften-Formular des Templates entfällt.

**Präzisiert am 16.10.2026:**

- **Doppelklick aufs Werkzeug** (ohne Auswahl) öffnet die [Werkzeug-Voreinstellung](#einstellungen), **Doppelklick aufs Bauteil** die Einstellungen dieses Bauteils, wie in ArchiCAD.
- **Modal im MVP:** Man schließt den Dialog mit **OK** oder **Abbrechen**, bevor man weiterarbeitet. Alles, was mit OK bestätigt wird, ist **eine** Änderung über den Project Kernel und damit ein Undo-Schritt. Später lässt sich umstellen, dass man daneben weiterzeichnen kann.
- **Zuerst pragmatisch (M3, M4L):** Der Dialog wird **automatisch aus den Parametern des Haupt-Nodes erzeugt**, als einfache Parameterliste mit Gruppen, ohne visuelle Darstellung. So hat jedes Werkzeug sofort einen Dialog ohne eigenen UI-Code.
- **Danach visuell (M4):** Auf derselben Parameterliste baut das **visuelle Popup** auf, wie in ArchiCAD, aber moderner und nicht verschachtelt:
  - Oben eine **Vorschau in 2D und 3D**, z. B. bei der Wand der Schnitt mit Schichten, Bezugslinie und Höhen sowie das Bauteil in 3D.
  - Darunter **eine Seite mit wenigen Abschnitten** (z. B. Geometrie, Aufbau, Darstellung), keine Reiter und keine Unterseiten. Es werden nur die wichtigsten Parameter angezeigt.
  - **Optionale Teile** (z. B. Sockel, Laibung, Attika) stehen als Schalter da. Ihr Abschnitt erscheint erst, wenn man sie einschaltet.
  - **Ergänzungs-Nodes** erscheinen erst, wenn welche hinzugefügt wurden, mit Verweis in die [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils).

**Gebaut in M3 ([#65](https://github.com/ghostcrawler24/Formwerk/issues/65)):**

- **Öffnen:** Doppelklick auf eine Wand im Grundriss oder in 3D, oder **Strg+T** mit Auswahl. Liegt die Wand in der Auswahl, zeigt der Dialog die ganze Auswahl, sonst wählt der Doppelklick die Wand allein aus. Die beiden Klicks des Doppelklicks starten keine Aktion auf der Auswahl (Verschieben o. ä.). Strg+T ohne Auswahl öffnet die [Werkzeug-Voreinstellungen](#einstellungen) des aktiven Werkzeugs; in M3 hat nur die Wand welche, mit *Auswahl* und in 3D (dort gibt es nur die Auswahl) tut Strg+T ohne Auswahl nichts ([#76](https://github.com/ghostcrawler24/Formwerk/issues/76)).
- **Parameterliste:** Der Kernel beschreibt die Parameter des Haupt-Nodes als Daten (`parameter_list(tool)`): Schlüssel, Beschriftung, Gruppe (Geometrie, Geschosse, Aufbau, Darstellung), Art (Länge, Winkel, Zahl, ganze Zahl, Auswahl, Verweis auf eine CAD-Attribut-Art, Storey, Schalter), Grenzen, ob das Feld leer sein darf, und die Bedingung, wann es gilt (z. B. *Dicke* nur bei *Dicke oder Aufbau* = Dicke). Der Orchestrator gibt die Einträge der CAD-Attribut-Art und die Storeys des Projekts als Auswahl dazu. Der UI-Baustein **Parameterliste** (`ParameterList.tsx`) baut daraus das Formular ohne Code je Werkzeug: eine Gruppe je Fieldset, Längen als Textfeld in der Längeneinheit der [Projekt-Einstellungen](#einstellungen) mit deren Nachkommastellen (Komma oder Punkt), Winkel in Grad, Texte als Textfeld, Auswahl und Verweise als Liste, Schalter als Checkbox. Ein Wert, den das Feld gerundet zeigt (0,365 m als „0.37“), geht nur an den Kernel, wenn man ihn ändert. Ein Feld, dessen Bedingung mit den eingegebenen Werten nicht gilt, ist ausgeblendet.
- **Mehrere Bauteile:** Werte, die sich unterscheiden, sind „verschieden“ (`object_parameters`): das Feld bleibt leer mit dem Platzhalter „verschieden“. Übernommen wird nur, was geändert wurde; ein leeres Feld „verschieden“ bleibt, wie es ist.
- **OK** schickt nur die geänderten Felder, die gelten, als eine Änderung `ChangeObjectParameters` (Undo-Schritt „Einstellungen ändern“); ohne Änderung schließt OK nur. Solange ein geltendes Feld keinen gültigen Wert hat (keine Zahl, außerhalb der Grenzen, nichts gewählt), ist es markiert und OK ausgegraut. **Blockiert** der Kernel, bleibt der Dialog offen und zeigt „Die Einstellungen wurden nicht geändert: …“. **Abbrechen** und **Escape** ändern nichts. Solange ein Dialog offen ist, greift kein Tastenkürzel.
- **Bearbeitbar bei der Wand:** Höhe, Bezugsseite (links, Mitte, rechts), Versatz, Oberes Geschoss (Auswahl der Storeys oder „keines“), Versatz oben, *Dicke oder Aufbau*, Dicke, Baustoff, Aufbau, Layer. Mit einem oberen Geschoss verschwindet das Feld Höhe, und Versatz oben erscheint ([#67](https://github.com/ghostcrawler24/Formwerk/issues/67)). Die übrigen Parameter aus M3 (Schicht- und freie Bezugsseite, Bogen, Neigung) kommen mit ihren Tickets in dieselbe Liste.

### Infobox

**Stand:** Beschlossen am 16.10.2026, nicht gebaut

Wie in ArchiCAD eine **schmale Leiste** mit den wichtigsten Parametern des aktiven Werkzeugs bzw. des ausgewählten Bauteils (bei der Wand z. B. Höhe, Dicke oder Aufbau, Bezugsseite), direkt änderbar ohne Popup. Sie sitzt wahlweise **in der Topbar oder in der Statusleiste**; die Wahl gilt pro Nutzer. Welche Parameter sie zeigt, legt jedes Werkzeug fest; sie kommen aus derselben Parameterliste wie der Einstellungsdialog.

### Storey-Verwaltung

**Stand:** Beschlossen am 16.10.2026, präzisiert in der Spec von M2 ([#36](https://github.com/ghostcrawler24/Formwerk/issues/36)). Gebaut in M2: das Popup mit der Liste und Storey darüber oder darunter einfügen ([#44](https://github.com/ghostcrawler24/Formwerk/issues/44)), Umbenennen, Höhenlage eingeben und Löschen ([#45](https://github.com/ghostcrawler24/Formwerk/issues/45)); im Nachtrag die Geschosshöhe ([#48](https://github.com/ghostcrawler24/Formwerk/issues/48)).

Storeys werden **wie in ArchiCAD** verwaltet. Der Eintrag **Geschosse** im Menü **Projekt** der Topbar öffnet ein modales **Popup-Fenster** mit den Storey-Einstellungen: der Liste der Storeys mit Name, Höhenlage und Geschosshöhe, Storey darüber oder darunter einfügen, Storey löschen. Das Fenster lässt sich wieder schließen; Änderungen gehen wie jede Änderung über den Project Kernel. Jede Zeile hat die Felder **Name**, **Höhenlage** und **Geschosshöhe**. Die Geschosshöhe eines Storeys ist wie in ArchiCAD der Abstand zum nächsten darüber, nur beim obersten ist sie frei; das Popup hält das bei jeder Änderung ein.

- **Anmeldung:** als Dialog über den [Layout-Vertrag](#layout-vertrag); die Aktion *Geschosse* gehört zum Projekt, nicht zum Tab, und steht seit [#73](https://github.com/ghostcrawler24/Formwerk/issues/73) im Menü *Projekt*. Höhenlage und Geschosshöhe zeigt und nimmt das Popup in der Längeneinheit des Projekts; an den Kern gehen sie in Metern, auf Millimeter gerundet.
- **Liste:** eine Zeile pro Storey, das höchste oben, mit Eingabefeldern für Name, Höhenlage und Geschosshöhe. Eine Zeile ist markiert, anfangs die oberste; ein Klick oder der Fokus in einem ihrer Felder markiert eine andere.
- **Name, Höhenlage und Geschosshöhe** ändert man direkt in der Liste. Höhenlage und Geschosshöhe stehen in Metern mit drei Nachkommastellen und werden auf Millimeter gerundet übernommen; verlässt man das Feld, zeigt es den gerundeten Wert (aus 3.2456 wird 3.246). Ist eine Höhenlage keine Zahl (geschrieben mit Punkt oder Komma, z. B. 3, -3.5, 3.25 oder 3,25) oder eine Geschosshöhe keine Zahl größer 0, wird das Feld in `--danger` umrandet, und OK, *Darüber einfügen* und *Darunter einfügen* sind ausgegraut, bis es wieder stimmt. Alles Weitere prüft der Kern mit OK, z. B. einen leeren Namen oder zwei Storeys auf derselben Höhenlage.
- **Geschosshöhe ändern:** Alle Storeys darüber rücken um den Unterschied, schon während man tippt; die Bauteile rücken mit OK im Kern mit. Die Geschosshöhe des obersten ändert nichts sonst. Beispiel: Erdgeschoss 0.00 mit 3.20, Obergeschoss 3.20 mit 2.80, Dachgeschoss 6.00; die Geschosshöhe des Erdgeschosses auf 3.00 gesetzt, liegt das Obergeschoss auf 3.00 und das Dachgeschoss auf 5.80.
- **Höhenlage ändern:** Die Geschosshöhe des Storeys darunter passt sich an, die Storeys darüber behalten ihre Geschosshöhen und rücken mit (wie in ArchiCAD). Im Beispiel oben das Obergeschoss auf 3.50 gesetzt: Erdgeschoss 3.50 hoch, Dachgeschoss auf 6.30.
- **Darüber einfügen:** Eine neue Zeile „Neues Geschoss“ entsteht direkt über der markierten, auf deren Höhenlage plus deren Geschosshöhe h, und bekommt die Geschosshöhe h. Alle Storeys darüber rücken um h nach oben, auf Millimeter gerundet. Beispiel: Über dem Erdgeschoss (0.00, 3.00 hoch) eingefügt, während das Obergeschoss auf 3.00 liegt, kommt das neue auf 3.00 und das Obergeschoss auf 6.00.
- **Darunter einfügen:** spiegelbildlich nach unten: Die neue Zeile bekommt die Geschosshöhe h des Storeys darunter, ohne einen 3.00 m, und liegt auf der Höhenlage der markierten minus h; alle Storeys darunter rücken um h nach unten. In beiden Fällen wird die neue Zeile markiert, ihr Name hat den Fokus und ist ausgewählt, sodass man ihn sofort überschreibt; die verschobenen Höhenlagen sind schon vor OK zu sehen. Die Bauteile der verschobenen Storeys rücken erst mit OK mit, im Kern.
- **Löschen** entfernt die markierte Zeile; danach ist die Zeile darunter markiert, bei der untersten die darüber. Die anderen Storeys bleiben liegen, der darunter bekommt den Abstand zum darüber als Geschosshöhe. Ist nur noch ein Storey übrig, ist *Löschen* ausgegraut. Steht auf einem gelöschten Storey noch ein Bauteil, blockiert der Kern das OK („Die Geschosse wurden nicht geändert: baseStorey references missing Storey …“), und mitgelöscht wird nichts.
- **OK:** Unterscheidet sich nichts vom Stand beim Öffnen, schließt das Popup nur. Sonst geht die Liste von unten nach oben als eine Änderung „Geschosse ändern“ an den Kern, ein Undo-Schritt. Angenommen, schließt das Popup, jeder neue Storey hat sofort seinen Grundriss-Tab, und der Tab eines gelöschten verschwindet; der Tab, der zu sehen war, bleibt zu sehen, auch wenn darunter ein Storey dazukommt; blockiert oder bei einem Fehler bleibt es offen und zeigt die Meldung („Die Geschosse wurden nicht geändert: …“). Enter in einem Feld wirkt wie OK.
- **Abbrechen** und Escape schließen das Popup ohne Änderung.
- **Tastenkürzel** des Grundrisses greifen im Popup nicht (siehe [Tastenkürzel](#tastenkürzel)): Entf und Backspace in einem Feld löschen Zeichen, kein Bauteil, und Strg+Z ist das Rückgängig des Feldes, nicht das des Projekts.

### Bearbeiten: Auswählen, Verschieben, Löschen, Undo/Redo

**Stand:** Beschlossen am 16.10.2026, präzisiert in der Spec von M2 ([#36](https://github.com/ghostcrawler24/Formwerk/issues/36)). Gebaut in M2 im Grundriss: Auswählen per Klick ([#38](https://github.com/ghostcrawler24/Formwerk/issues/38)), Mehrfachauswahl mit Shift+Klick und Rechteck ([#43](https://github.com/ghostcrawler24/Formwerk/issues/43)), Rückgängig und Wiederholen ([#40](https://github.com/ghostcrawler24/Formwerk/issues/40)), Verschieben ([#42](https://github.com/ghostcrawler24/Formwerk/issues/42), seit dem Nachtrag vom 19.10.2026 über die Pet Palette statt mit G, [#50](https://github.com/ghostcrawler24/Formwerk/issues/50)), Löschen mit Entf ([#41](https://github.com/ghostcrawler24/Formwerk/issues/41)); im Nachtrag Ecke verschieben ([#52](https://github.com/ghostcrawler24/Formwerk/issues/52), verknüpfte Ecken wandern mit und das Ziel rastet ein: [#54](https://github.com/ghostcrawler24/Formwerk/issues/54)), Kante versetzen ([#53](https://github.com/ghostcrawler24/Formwerk/issues/53)), Ecken zusammenfügen ([#55](https://github.com/ghostcrawler24/Formwerk/issues/55)), Bezugslinie anzeigen und *Bezugsseite* umschalten ([#56](https://github.com/ghostcrawler24/Formwerk/issues/56)); im Nachtrag 2 (M2.1) direkt anfassen statt Pet Palette, ohne *Kante versetzen* ([#58](https://github.com/ghostcrawler24/Formwerk/issues/58)), und *Wand teilen* an der Bezugslinie ([#59](https://github.com/ghostcrawler24/Formwerk/issues/59)).

Auswählen, Verschieben, Löschen sowie Rückgängig und Wiederholen funktionieren mit **derselben Mechanik wie in ArchiCAD**, in jeder View. Jede dieser Aktionen außer dem Auswählen geht als Änderung über den Project Kernel; Rückgängig und Wiederholen machen eine solche Änderung zurück bzw. erneut. Tastenkürzel: siehe [Tastenkürzel](#tastenkürzel).

- **Werkzeuge:** Im Grundriss ist **Auswahl** (Q) das Standardwerkzeug, daneben **Wand** (W); immer ist genau eins aktiv. Beide sind Aktionen über den [Layout-Vertrag](#layout-vertrag), in M2 Knöpfe in der Topbar; ein zweiter Klick auf *Wand* führt zurück zu *Auswahl*.
- **Auswählen per Klick:** Ein Klick auf ein Bauteil wählt genau dieses aus, ein Klick ins Leere oder Escape hebt die Auswahl auf. Ein Klick auf ein schon ausgewähltes Bauteil startet stattdessen direkt eine Aktion (siehe [Direkt anfassen](#direkt-anfassen)). Ausgewählte Bauteile sind hervorgehoben, in `--accent-dim` gefüllt und in `--accent` umrandet; bei einer ausgewählten Wand zeigt der Grundriss zusätzlich ihre Bezugslinie (die Achse) und deren beide Endpunkte als anfassbare Punkte (Quadrate von 7 px) in `--accent`. Der Hinweistext der Statusleiste zeigt die ID des ausgewählten Bauteils, bei mehreren „n Bauteile ausgewählt“; Hinweise eines laufenden Werkzeugs (z. B. der Wand) gehen vor.
- **Shift+Klick** nimmt ein Bauteil zur Auswahl dazu oder wieder heraus; Shift+Klick ins Leere ändert nichts.
- **Rechteck:** Mit gedrückter linker Maustaste zieht man ein Rechteck auf, das beim Ziehen in `--accent` umrandet zu sehen ist. Beim Loslassen ist jedes Bauteil ausgewählt, das das Rechteck im Grundriss berührt, auch nur zum Teil; die bisherige Auswahl wird ersetzt, mit Shift beim Loslassen kommen die Bauteile dazu. Ein Rechteck, das nichts berührt, hebt die Auswahl auf.
- **Klick bleibt Klick:** Erst wenn sich der Zeiger bei gedrückter Taste um mehr als 4 px bewegt, ist es ein Rechteck; eine kleinere Bewegung zählt noch als Klick.
- **Was die Auswahl ist:** Sie gehört zum Grundriss des aktiven Tabs und ist kein Teil des Projekts. Auswählen ruft das Backend nicht auf und ist kein Undo-Schritt. Ein Tabwechsel und das Aktivieren der Wand heben sie auf; ändert sich das Projekt, bleiben nur IDs ausgewählt, die es danach noch gibt.
- <a id="direkt-anfassen"></a>**Direkt anfassen** ([#58](https://github.com/ghostcrawler24/Formwerk/issues/58)): Eine Pet Palette gibt es nicht. Wie in ArchiCAD startet ein Klick (ohne Ziehen, ohne Shift) auf ein **ausgewähltes** Bauteil die Aktion der Stelle, die er trifft, direkt; der nächste Klick ist das Ziel, dazwischen zeigt die Vorschau, was geschieht. Der **Körper** ist Verschieben (Bezugspunkt ist der Klick), ein **Endpunkt** der Bezugslinie ist *Ecke verschieben*, die **Bezugslinie** zwischen ihren Enden setzt einen neuen Punkt (*Wand teilen*, [#59](https://github.com/ghostcrawler24/Formwerk/issues/59)). Die Bezugslinie trifft ein Klick nur in einem schmalen Streifen von ±3 px um die angezeigte Linie, bei Bezugsseite links und rechts auf der Kante, bei Mitte im Körper; daneben ist der Körper. Eine andere Längskante ist keine eigene Stelle, ein Klick dort zählt als Körper, auch bis 3 px außerhalb der gezeichneten Kante. Die **Dicke** ändert man nicht im Grundriss, sondern später über die Einstellungen oder Nodes (M3). Endpunkte trifft ein Klick bis 6 px daneben, vor der Bezugslinie und dem Körper. Ein Klick auf ein nicht ausgewähltes Bauteil wählt es aus wie bisher, auch bis 6 px neben dem Endpunkt einer ausgewählten Wand (etwa an einer L-Ecke): Endpunkte zählen außerhalb ihres Körpers nur, wo der Klick keinen anderen Körper trifft; wo sich beide Körper überlappen, gewinnt die ausgewählte Wand. Shift+Klick und Rechteck bleiben, wie sie sind. Escape, Q, W, die Aktion *Auswahl*, Entf, Rückgängig, Wiederholen und ein Tabwechsel brechen eine begonnene Aktion ab; die Auswahl bleibt. **Später** (nicht in M2) bietet wie in ArchiCAD eine kleine Werkzeugauswahl direkt neben dem Zeiger die anderen Aktionen einer Stelle an; die Zuordnung Stelle → Aktion steht dafür schon als eine Tabelle an einer Stelle (`HotspotActions`, siehe `app/README.md`).
- **Verschieben:** Ein Klick auf den Körper der Auswahl setzt sie um, wie *Ziehen* in ArchiCAD: Bezugspunkt ist dieser Klick, der nächste Klick der Zielpunkt („Zielpunkt klicken, Escape bricht ab.“). Beide Punkte setzt seit [#107](https://github.com/ghostcrawler24/Formwerk/issues/107) die Zeichenhilfe wie beim Zeichnen: Sie fangen auf Wandenden, Mitten, Schnittpunkten und Bezugslinien (ein Wandende lässt sich genau auf ein anderes schieben), der Weg vom Bezugspunkt rastet mit Shift ein (siehe [Eingabehilfen nach Archicad](#eingabehilfen-nach-archicad)), sonst sind sie auf Millimeter gerundet; ihr Unterschied, auf Millimeter gerundet, ist der Versatz. Bis zum Zielpunkt zeigt die Vorschau in `--accent` eine Linie vom Bezugspunkt zum Zeiger und die Umrisse der Auswahl am Versatz. Während des Verschiebens wählen Klicks und Rechtecke nichts aus. Escape, Q, W, die Aktion *Auswahl*, Entf, Rückgängig, Wiederholen und ein Tabwechsel brechen es ab; die Auswahl bleibt dabei und auch nach dem Verschieben. Ein Zielpunkt auf dem Bezugspunkt verschiebt nichts. Die Wand bleibt auf ihrem Storey, Fenster und Türen wandern mit ([Wand verschieben](../zeichenwerkzeuge/wand.md#wand-verschieben)). Blockiert und Fehler erscheinen als Toast. Eine Taste und einen Knopf *Verschieben* gibt es seit [#50](https://github.com/ghostcrawler24/Formwerk/issues/50) nicht mehr (vorher **G**), die Pet Palette davor seit [#58](https://github.com/ghostcrawler24/Formwerk/issues/58) auch nicht.
- **Kante versetzen** gibt es seit [#58](https://github.com/ghostcrawler24/Formwerk/issues/58) in der UI nicht mehr (vorher [#53](https://github.com/ghostcrawler24/Formwerk/issues/53) über die Pet Palette): Ein Klick auf eine Längskante verschiebt wie der Körper. Die Dicke ändert man im [Einstellungsdialog](#einstellungsdialog) (siehe [Wand](../zeichenwerkzeuge/wand.md#einstellungen-ändern)).
- **Ecke verschieben** ([#52](https://github.com/ghostcrawler24/Formwerk/issues/52)): Ein Klick auf einen Endpunkt der Achse einer ausgewählten Wand (bis 6 px daneben) streckt oder kürzt sie wie *Strecken* in ArchiCAD: Der nächste Klick ist das neue Ende („Neues Ende klicken, Escape bricht ab.“), auf Millimeter gerundet; der andere Endpunkt und die Höhe bleiben. Bis dahin zeigt die Vorschau in `--accent` den Grundriss der Wand mit dem neuen Ende, mit ihrer Dicke und Bezugsseite. Ist die Ecke verknüpft, wandern die verknüpften Wandenden mit, die Vorschau zeigt alle betroffenen Wände, und die Verknüpfung bleibt ([#54](https://github.com/ghostcrawler24/Formwerk/issues/54)). Das neue Ende setzt seit [#107](https://github.com/ghostcrawler24/Formwerk/issues/107) die Zeichenhilfe wie beim Zeichnen einer Wand: Sie fängt innerhalb von 10 px auf Wandenden, Mitten, Schnittpunkte und Bezugslinien, mit Fangmarkierung; ein Wandende verknüpft die Ecke mit diesem Ende ([Ecke verschieben](../zeichenwerkzeuge/wand.md#ecke-verschieben)). Vom festen Ende aus rastet die Richtung mit Shift ein (*Winkel-Einrasten*, Alt hebt den Punktfang auf), Länge und Winkel stehen in der Live-Anzeige, und eine getippte Länge öffnet das Eingabefeld am Zeiger. Ein Klick auf das Ende selbst ändert nichts. Abbrechen wie beim Verschieben; die Auswahl bleibt. Undo-Schritt „Ecke verschieben“; blockiert (z. B. Länge null, ein Fenster passt nicht mehr) und Fehler erscheinen als Toast.
- **Wand teilen** ([#59](https://github.com/ghostcrawler24/Formwerk/issues/59)): Ein Klick auf die Bezugslinie einer ausgewählten Wand zwischen ihren Enden (±3 px) setzt dort einen neuen Punkt, auf die Linie projiziert und auf Millimeter gerundet. Der nächste Klick ist seine neue Lage („Neue Lage des Punkts klicken, Escape bricht ab.“), auf Millimeter gerundet und wie bei *Ecke verschieben* von der Zeichenhilfe gesetzt (Fang auf Wandenden, Mitten, Schnittpunkte und Bezugslinien; mit Shift rastet die Richtung von der Stelle ein, an der der neue Punkt auf der Bezugslinie gesetzt wurde, seit [#116](https://github.com/ghostcrawler24/Formwerk/issues/116)); bis dahin zeigt die Vorschau in `--accent` die beiden geknickten Hälften mit Dicke und Bezugsseite. Erst wenn so eine neue Ecke entsteht, wird die Wand in zwei verknüpfte Wände geteilt: die alte bis zum neuen Punkt, eine neue mit denselben Parametern bis zum alten Ende ([Wand teilen](../zeichenwerkzeuge/wand.md#wand-teilen)). Ein Ziel auf der Geraden der alten Linie (im Streifen von ±3 px um sie, auch jenseits der Enden), Escape und jeder andere Abbruch ändern nichts und legen keinen Undo-Schritt an; die Auswahl bleibt. Undo-Schritt „Wand teilen“; blockiert (z. B. ein Fenster passt nicht mehr in seine Hälfte) und Fehler erscheinen als Toast.
- **Löschen:** **Entf**, **Backspace** oder die Aktion *Löschen* (vom aktiven Grundriss, ohne Auswahl ausgegraut) löschen die Auswahl ohne Rückfrage wie in ArchiCAD, in einer Änderung und einem Undo-Schritt „Löschen“; Strg+Z bringt alle Bauteile mit ihren IDs zurück. Mit einem Bauteil löscht der Kern alles, was über `hostRef` darin sitzt (Fenster und Türen einer Wand, über alle Ebenen); Bemaßungen und View Overrides darauf bleiben und werden als orphaned gewarnt (siehe [Wand löschen](../zeichenwerkzeuge/wand.md#wand-löschen)). Ein begonnenes Verschieben bricht dabei ab, und danach ist die Auswahl leer. Ergäbe das Löschen einen Validation Error, lehnt der Kern es ab, und die Meldung „Die Bauteile wurden nicht gelöscht: …“ erscheint als Toast, ebenso ein Fehler; die Auswahl bleibt dann, weil nichts gelöscht ist.
- **Ecken zusammenfügen** ([#55](https://github.com/ghostcrawler24/Formwerk/issues/55)): Die Aktion *Ecken zusammenfügen* (vom aktiven Grundriss, Knopf in der Topbar) ist nur aktiv, wenn genau zwei Wände ausgewählt sind, deren Achsen nicht parallel sind; sonst ist sie ausgegraut. Sie verlängert oder kürzt beide Wände bis zum Schnittpunkt ihrer Achsen, jeweils am näheren Ende, und verknüpft sie dort, in einer Änderung und einem Undo-Schritt „Ecken zusammenfügen“ (siehe [Wand](../zeichenwerkzeuge/wand.md), *Ecken und Anschlüsse*). Ein begonnenes Verschieben, Ecke verschieben oder Wand teilen bricht dabei ab, die Auswahl bleibt. Blockiert („Die Ecken wurden nicht zusammengefügt: …“, etwa wenn ein Fenster nicht mehr in die gekürzte Wand passt) und Fehler erscheinen als Toast.
- **Bezugsseite:** Die Aktion *Bezugsseite* (vom aktiven Grundriss, ausgegraut, solange keine Wand ausgewählt ist) wechselt bei jeder ausgewählten Wand die [Bezugsseite](../zeichenwerkzeuge/wand.md) links → Mitte → rechts → links, in einer Änderung und einem Undo-Schritt „Bezugsseite ändern“. Andere ausgewählte Bauteile bleiben außen vor. Der Wandkörper bleibt liegen, die Bezugslinie springt auf die neue Seite; die Auswahl bleibt. Ein begonnenes Verschieben oder Ecke verschieben bricht dabei ab. Blockiert („Die Bezugsseite wurde nicht geändert: …“) und Fehler erscheinen als Toast.
- **Logik außerhalb des Viewports:** Werkzeuge und Auswahl liegen in der UI, nicht im Viewport; er zeichnet nur, welche IDs hervorgehoben sind (bei Wänden mit Bezugslinie) und was die Vorschau zeigt (Linie, Rechteck, verschobene Umrisse), und meldet, welche Bauteile ein Rechteck berührt. So kann die 3D-View aus M3 sie übernehmen.
- **Rückgängig und Wiederholen:** **Strg+Z** nimmt die letzte Änderung zurück, **Strg+Shift+Z** wendet sie wieder an, mehrere Schritte nacheinander in umgekehrter Reihenfolge. Jede angenommene Änderung, die eine Datei ändert, ist genau ein Undo-Schritt, benannt nach der Aktion („Wand anlegen“, „Verschieben“, „Ecke verschieben“, „Wand teilen“, „Dicke ändern“, „Löschen“, „Ecken zusammenfügen“, „Geschosse ändern“, „Bezugsseite ändern“, „Einstellungen ändern“, „Projekt-Einstellungen ändern“, „Attribute ändern“); eine angenommene Änderung ohne geänderte Datei ist keiner und lässt Wiederholen stehen ([ADR 0005](../../docs/adr/0005-rueckgaengig-stellt-project-records-wieder-her.md)). Die Aktionen *Rückgängig* und *Wiederholen* gehören zum Projekt, nicht zum Tab, und wirken in jedem Grundriss, auch auf eine Änderung in einem anderen Storey. Ohne Schritt sind sie ausgegraut; ihr Titel nennt den Schritt, z. B. „Rückgängig: Wand anlegen (Strg+Z)“. Eine begonnene Eingabe im Grundriss (erster Punkt einer Wand, Verschieben, Ecke verschieben, Wand teilen) wird dabei abgebrochen. Eine blockierte Änderung ist kein Schritt, und eine neue Änderung verwirft Wiederholen.
- **Was Rückgängig tut:** Der Kern stellt die Dateien wieder her, die die Änderung geändert hat, byte-genau und sofort auf der Platte, und prüft das Ergebnis wie jede Änderung ([ADR 0005](../../docs/adr/0005-rueckgaengig-stellt-project-records-wieder-her.md)). `id-counters.json` bleibt, eine ID kommt also nie wieder. Wurde eine betroffene Datei außerhalb von Formwerk geändert, schreibt er nichts, die Meldung nennt die Datei („Rückgängig ist nicht möglich: … wurde außerhalb von Formwerk geändert.“), und Rückgängig und Wiederholen sind danach leer. Blockiert, Konflikt und Fehler erscheinen als Toast.
- **Wie lange der Verlauf hält:** höchstens 100 Schritte, nur im Speicher. Anlegen, Öffnen und Schließen eines Projekts und das Beenden von Formwerk beenden ihn; ein Model Commit nicht.

### Einstellungen

**Stand:** Beschlossen am 16.10.2026. Gebaut sind die Menüs der Topbar und die Projekt-Einstellungen ([#73](https://github.com/ghostcrawler24/Formwerk/issues/73)) und der Attribut-Editor für Layer ([#74](https://github.com/ghostcrawler24/Formwerk/issues/74)) und die Werkzeug-Voreinstellungen der Wand ([#76](https://github.com/ghostcrawler24/Formwerk/issues/76)), seit M3.2 die Arbeitsumgebung mit Fangradius und Winkel-Liste ([#117](https://github.com/ghostcrawler24/Formwerk/issues/117)); die übrigen Attribut-Editoren kommen mit ihren Tickets.

Einstellungen sind wie in ArchiCAD danach getrennt, **für wen sie gelten und wo sie gespeichert sind**:

| Ebene | Gilt für | Gespeichert | ArchiCAD-Vorbild | Im MVP |
| --- | --- | --- | --- | --- |
| **Projekt-Einstellungen** | alle im Team | im Projekt (Git) | Projektvoreinstellungen | [Einheiten](../zeichenwerkzeuge/cad-attribute.md#einheiten), Projektinfo (Name, Adresse, Bauherr; für den Plankopf), Bezugshöhe ±0.00 |
| **Attribute** | alle im Team | `cad/` (Git) | Attribute | Layer, Layer-Kombinationen, Linientypen, Stifte und Stiftsets, Schraffur-Muster, Baustoffe, Oberflächen, Aufbauten, Profile, Zonenkategorien (siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)); seit 21.10.2026 auch Kriterien-Sets, Modellansichtsoptionen, Override-Regeln, Eigenschaften und Klassifizierungen |
| **Geschosse** | alle im Team | im Projekt (Git) | Geschoss-Einstellungen | [Storey-Verwaltung](#storey-verwaltung) |
| **Werkzeug-Voreinstellungen** | nur mich | lokal pro Nutzer | Doppelklick aufs Werkzeug | Mit welchen Werten ein neues Bauteil startet, z. B. Höhe und Aufbau einer neuen Wand |
| **Arbeitsumgebung** | nur mich | lokal pro Nutzer, über das [Formwerk-Konto](../software-architektur/konto.md) abgeglichen | Arbeitsumgebung | Fang, seit 21.10.2026 auch Fangradius, Winkel-Liste, Konstruktionsraster, Benutzerursprung, aktive Ebene (siehe [Eingabehilfen nach Archicad](#eingabehilfen-nach-archicad)), Hinweise ein/aus, **Konten** (Formwerk-Konto, KI-Zugänge mit Standardmodell, Verbrauch und Kosten, GitHub-Konto), Anordnung der Panels, Platz der [Infobox](#infobox), hell/dunkel |
| **Darstellung pro Saved View** | eine Saved View | im Projekt (Git) | Ansichtseinstellungen | Maßstab, Stiftset, Layer-Kombination, Bemaßungseinheit (siehe [Saved Views](../plaene/plaene-README.md#saved-views)); seit 21.10.2026 auch Modellansichtsoptionen, Override-Regeln und Umbau-Filter (siehe [Darstellung nach Archicad](../plaene/plaene-README.md#darstellung-nach-archicad)) |

- **Werkzeug-Voreinstellungen pro Nutzer** (beschlossen am 16.10.2026): Sie landen nicht in Git. Jeder im Team zeichnet mit seinen eigenen Startwerten; das fertige Bauteil speichert seine Werte wie immer selbst.
- **Alle Einstellungen als Popup** wie in ArchiCAD, modal, mit einfachem und übersichtlichem Layout. Die Attribut-Editoren sind gleich aufgebaut: **links die Liste** (Suche, Neu, Duplizieren, Löschen), **rechts die Einstellungen** des gewählten Eintrags, unten **OK / Abbrechen**. Was mit OK bestätigt wird, ist eine Änderung über den Project Kernel und ein Undo-Schritt.
- **Später:** Favoriten (gespeicherte Werkzeug-Einstellungen, z. B. „Außenwand 36.5 verputzt“), Editoren für Linienarten, Profile und Grafik-Overrides, Tastenkürzel selbst belegen (im MVP nur anzeigen).
- **Zugang über das Menü in der Topbar** (beschlossen am 16.10.2026), wie *Optionen* in ArchiCAD:
  - **Projekt:** Projektinfo, Einheiten, Bezugshöhe, Geschosse
  - **Attribute:** Layer, Layer-Kombinationen, Stifte und Stiftsets, Schraffur-Muster, Baustoffe, Oberflächen, Aufbauten
  - **Einstellungen:** Arbeitsumgebung und Werkzeug-Voreinstellungen

  Eine Befehlspalette und ein Knopf direkt am Feld im Dialog sind nicht vorgesehen.

**Werkzeug-Voreinstellungen, gebaut in M3 ([#76](https://github.com/ghostcrawler24/Formwerk/issues/76)):**

- **Öffnen:** Doppelklick auf den Knopf *Wand* (schaltet das Wandwerkzeug ein), *Einstellungen › Werkzeug-Voreinstellungen* oder **Strg+T** ohne Auswahl, solange das Wandwerkzeug aktiv ist. Alle drei öffnen denselben Dialog wie die Einstellungen eines Bauteils, die [Parameterliste](#einstellungsdialog) des Haupt-Nodes, mit den Voreinstellungen als Werten. In M3 hat nur die Wand Voreinstellungen.
- **Gespeichert** in `tool-presets.json` im nutzerlokalen Ordner neben „Zuletzt verwendet“ (unter Windows `%APPDATA%\de.formwerk.desktop`), ein Objekt je Werkzeug mit den Schlüsseln der Parameterliste, `null` für keinen Wert, z. B. `{ "wall": { "height": 3.1, "structure": "assembly", "assemblyRef": "assembly-001" } }`. Sie überdauern einen Neustart und kommen nicht in Git. Was fehlt, hat den Standardwert: Höhe 2,80 m, Dicke 0,24 m ohne Baustoff, Bezugsseite Mitte, gerade, Layer „Wand“ des Projekts (sonst der erste).
- **OK** speichert nur die geänderten, geltenden Felder (`save_tool_presets`); das ist keine Änderung am Projekt und kein Undo-Schritt. Ein Verweis, den das offene Projekt nicht hat, steht im Dialog leer und muss neu gewählt werden.
- **Neue Wand:** Das Wandwerkzeug lädt die Voreinstellungen beim Einschalten und nach dem Speichern und schickt sie mit „Wand anlegen“. Fehlt ein Verweis im Projekt, blockiert das die Wand nicht: Der Orchestrator ersetzt einen Layer durch den ersten Layer, einen Aufbau durch die Dicke 0,24 m ohne Baustoff, einen Baustoff durch keinen, und die UI zeigt den Hinweis als kurze Meldung, z. B. „Den Aufbau „assembly-099“ der Voreinstellung gibt es im Projekt nicht; die Wand hat die Dicke 0,24 m ohne Baustoff.“

**Projekt-Einstellungen, gebaut in M3 ([#73](https://github.com/ghostcrawler24/Formwerk/issues/73)):**

- **Öffnen:** *Projekt › Projekt-Einstellungen*. Der modale Dialog nutzt den Baustein **Parameterliste** wie der [Einstellungsdialog](#einstellungsdialog), mit drei Gruppen:
  - **Projektinfo:** Projektname (Pflicht), Adresse, Bauherr (leer erlaubt);
  - **Einheiten:** Länge (m, cm, mm), Fläche (m²), Volumen (m³), Winkel (Grad), je mit Nachkommastellen (0–6);
  - **Höhenbezug:** Bezugshöhe ±0.00 über Meer, eine Länge.
- **Gespeichert** in `project.json`: der Name in `name`, der Rest unter `settings` (`units`, `projectInfo`, `referenceElevation`, siehe [Ordnerstruktur](../text-basiertes-speichern/ordnerstruktur.md)). Fehlt ein Feld, gilt der Standard (m mit 2 Stellen, m² und m³ mit 2, Grad mit 1, Bezugshöhe 0); ein unbekannter Wert ist ein Validation Error.
- **OK** schickt nur die geänderten Felder als eine Änderung `ChangeProjectSettings`, ein Undo-Schritt „Projekt-Einstellungen ändern“. Blockiert der Kernel (z. B. 9 Nachkommastellen), bleibt der Dialog offen und zeigt „Die Projekt-Einstellungen wurden nicht geändert: …“.
- **Einheiten wirken** auf Längen und Winkel in allen Dialogen (Einstellungsdialog, Geschosse, Projekt-Einstellungen) und auf die Koordinaten in der Statusleiste. Gespeichert wird weiter in m; ein Wechsel der Einheit ändert nur `project.json`, keine Bauteil-Datei.

**Arbeitsumgebung, gebaut in M3.2 ([#117](https://github.com/ghostcrawler24/Formwerk/issues/117), Raster mit [#124](https://github.com/ghostcrawler24/Formwerk/issues/124)):**

- **Öffnen:** *Einstellungen › Arbeitsumgebung* (Aktion `work-environment` in `ProjectActions`). Der modale Dialog (`WorkEnvironmentDialog.tsx`) hat die Gruppe **Fang** mit dem Feld **Fangradius (px)**, die Gruppe **Raster** mit den Feldern **Hauptabstand (m)**, **Nebenabstand (m)** (Längen in der Einheit des Projekts, die Beschriftung trägt deren Symbol) und **Drehwinkel (°)**, und die Gruppe **Winkel-Liste**, die die Winkel nur anzeigt (0°, 30°, 45° … 330°).
- **Felder** (`WorkEnvironment` in `app/src/workspace/WorkEnvironment.ts`): `angles` (Winkel-Liste in Grad, auf die Shift einrastet), `snapPixels` (Fangradius in Pixeln auf dem Bildschirm) und `grid` (Konstruktionsraster, `ConstructionGrid`: `major` Hauptabstand und `minor` Nebenabstand in Metern, `angle` Drehwinkel in Grad um den Projekt-Nullpunkt, `visible` sichtbar, `snap` Rasterfang). Die **Vorgaben** stehen als Daten in `app/src/workspace/work-environment.json` (`snapPixels` 10, `angles` alle Vielfachen von 30° und 45°, `grid` `{ major: 1, minor: 0.1, angle: 0, visible: true, snap: false }`), im Code als `DEFAULT_WORK_ENVIRONMENT`.
- **Zustand:** Feld `environment` des gebündelten Zustands der Eingabehilfen (`InputAids`), den `Workspace` für die Sitzung und alle Tabs hält; die Zeichenhilfe rechnet den Fangradius aller Werkzeuge (Wand, Verschieben, Ecke verschieben, Wand teilen, Messen) aus `aids.environment.snapPixels` und dem Maßstab um. Nichts davon geht ans Backend oder ins Projekt; gespeichert wird noch nicht (nutzerlokal mit M4).
- **OK** übernimmt die Werte, **Abbrechen** und **Escape** ändern nichts. Ein Fangradius oder Rasterabstand ≤ 0 oder ohne Zahl (auch ein Drehwinkel ohne Zahl) ist markiert, OK ist dann ausgegraut; Rechnen im Feld gilt („2*10“).
- **Schalter „Raster“** (Topbar-Aktion `grid` in `ProjectActions`, mit Zustand `pressed`, direkt hinter „Fang“): blendet das Konstruktionsraster ein und aus (`environment.grid.visible`), zu Beginn an, für die Sitzung und alle Tabs. Dahinter der Schalter **„Rasterfang“** (id `grid-snap`, `environment.grid.snap`, Standard aus), gebaut mit [#125](https://github.com/ghostcrawler24/Formwerk/issues/125), siehe [Eingabehilfen nach Archicad](#eingabehilfen-nach-archicad).
- **Zeichnen:** Der Grundriss reicht das Raster an den Viewport (`ViewportView` Prop `grid`, `Viewport.setGrid({ major, minor, angle } | null)`). Der Viewport zeichnet es unter allem anderen (eigene Gruppe, `renderOrder` −1/−2), Hauptlinien in der Rahmenfarbe, Nebenlinien blasser und ohne die auf einer Hauptlinie, nur im sichtbaren Bereich und neu bei jedem Verschieben und Zoomen. Eine Linienschar erscheint erst ab **4 px** Abstand auf dem Bildschirm (`GRID_MIN_PIXELS` in `app/src/viewport/PlanGeometry.ts`): beim Herauszoomen verschwinden erst die Neben-, dann die Hauptlinien. Für Tests liefert `viewportContent(...).grid` die gezeichneten Linien (`{ major, minor }` als Punktpaare, `null` ohne Raster).

**Attribut-Editor, gebaut in M3 für Layer ([#74](https://github.com/ghostcrawler24/Formwerk/issues/74)):**

- **Öffnen:** *Attribute › Layer*. Ein Baustein (`AttributeEditor.tsx`) für alle sechs Arten; jede Art braucht nur ihren Eintrag in `ATTRIBUTE_EDITORS` und ihre Parameterliste im Kernel (`cad_attribute_parameter_list`).
- **Links die Liste** der Einträge mit **Suchen**, **Neu**, **Duplizieren** und **Löschen**. Neben jedem Eintrag steht, wie viele Bauteile oder andere Attribute ihn verwenden (z. B. Wände auf dem Layer, Aufbauten mit dem Baustoff). Solange der gewählte Eintrag verwendet wird, ist **Löschen** ausgegraut. *Neu* legt einen Eintrag mit den Startwerten des Kernels an („Neuer Layer“, sichtbar), *Duplizieren* eine Kopie des gewählten mit „Kopie“ im Namen.
- **Rechts die Parameterliste** des gewählten Eintrags; beim Layer *Name* und *Sichtbar* (Gruppe *Allgemein*).
- **OK** schickt alle neuen, geänderten und gelöschten Einträge als **eine** Änderung `ChangeCadAttributes`, ein Undo-Schritt „Attribute ändern“; ohne Änderung schließt OK nur. Neue Einträge bekommen ihre ID vom Kernel (`id-counters.json`). Solange ein Feld keinen gültigen Wert hat (z. B. ein leerer Name), ist OK ausgegraut. **Blockiert** der Kernel, bleibt der Editor offen und zeigt „Die Attribute wurden nicht geändert: …“. **Abbrechen** und **Escape** verwerfen alles.
- **Ausgeblendeter Layer:** Bauteile auf einem Layer mit *Sichtbar* aus fehlen in der Szene, im Grundriss wie in 3D, und lassen sich dort nicht auswählen. Sie bleiben im Projekt und in der Prüfung.

### Import-Dialog

Wahl zwischen **ZIP-/.cadagent-Datei** und **entpacktem Git-Ordner** (siehe [Drei Formen](../text-basiertes-speichern/text-basiertes-speichern-README.md#drei-formen)).

### Layout im Template

So ist das [Template](../Refernez/formwerk-ui.html) heute aufgebaut. Maßgeblich für das MVP ist die [Grundanordnung](#grundanordnung).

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
| **Seitenpanel** | 300 px breit, rechts | Zwei Tabs: **Bauteile** (Liste und Eigenschaften-Formular) und **KI-Chat** |
| **Statusleiste** | 26 px hoch | Koordinaten x/y, Hinweistext, Zähler „n Blöcke · m Sub-Blöcke“ |

## Flow Mode

Ein **vereinfachtes Dashboard**, eingeschaltet über den Schalter „Flow“ in der Topbar. Panels, Werkzeugleiste und Statusleiste verschwinden, die View füllt den ganzen Bildschirm.

**Neu am 13.10.2026:** Der Flow Mode bleibt, sein **Design wird noch überarbeitet**. Fest steht:

| Element | Position | Inhalt |
| --- | --- | --- |
| Topbar | oben, schmaler Balken | Minimalistisch wie in VS Code, mit dem Schalter zum Verlassen des Flow Mode |
| Chat | unten, schmaler Balken | Chat-Eingabe und Antworten, **keine Infos zu ausgewählten Elementen** |
| Werkzeugpalette | frei verschiebbar oder an **jeder der 4 Seiten** andockbar, wie im Normalmodus | Dieselben Werkzeuge wie die Werkzeugleiste, dazu **Fang** (Raster + Endpunkte), **Grundriss ↔ 3D** und **Rückgängig** |

Im Template liegen statt der beiden Balken Glas-Overlays: oben rechts Logo und Ausstieg, unten mittig ein Karten-Stapel (Nutzer, KI-Antwort, Änderungs-Log mit ✓, System-Hinweis, „denkt …“) mit Eingabezeile und 📎. Diese Overlays **müssen angepasst werden**: Sie nutzen Milchglas, das zu den [No-Gos](#gestaltung-was-vermeiden) gehört.

**iPad:** Der Flow Mode wird für Finger und Apple Pencil vereinfacht. Formwerk übernimmt dort im Hintergrund automatisch Schritte für den Nutzer; was genau, ist offen (siehe [Plattformen](../software-architektur/plattformen.md#ipad-eingabe-und-flow-mode)).

> Der Flow Mode ist **kein** Node-Editor. Der [Node-Flow](../node-flow/node-flow-README.md) (Operations-Graphen) hat im Template noch keine Oberfläche.

## Tastenkürzel

Tastenkürzel greifen nicht, solange der Fokus in einem Eingabefeld oder einem Dialog liegt. Buchstaben und Entf/Backspace gelten nur ohne Strg, Alt und Meta; Strg+Z und Strg+Shift+Z sind eigene Kürzel.

**Stand:** Gebaut in M1 **W** und **Escape**, in M2 **Q** und die Reihenfolge von Escape ([#38](https://github.com/ghostcrawler24/Formwerk/issues/38)) sowie **Strg+Z** und **Strg+Shift+Z** ([#40](https://github.com/ghostcrawler24/Formwerk/issues/40)) und **Entf**/**Backspace** ([#41](https://github.com/ghostcrawler24/Formwerk/issues/41)), in M3 **Tab** ([#77](https://github.com/ghostcrawler24/Formwerk/issues/77)), in M4L **Pos1** und die **Leertaste** ([#86](https://github.com/ghostcrawler24/Formwerk/issues/86)), alle über einen gemeinsamen Baustein in der UI (die gehaltene Leertaste verfolgt der Viewport selbst, mit derselben Regel für Eingabefelder, auch das Eingabefeld am Zeiger, und Dialoge). Eine Taste, die ein Kürzel auslöst, tut sonst nichts; Tab bewegt dann also nicht den Fokus. In einem Eingabefeld bleibt Strg+Z das Rückgängig des Feldes. Die übrigen Kürzel sind beschlossen, aber nicht gebaut. **G** für Verschieben ([#42](https://github.com/ghostcrawler24/Formwerk/issues/42)) ist mit dem Nachtrag vom 19.10.2026 entfallen; Verschieben geht über die [Pet Palette](#pet-palette) ([#50](https://github.com/ghostcrawler24/Formwerk/issues/50)).

| Taste | Aktion | Objekttyp |
| --- | --- | --- |
| **Q** | Auswahl | – |
| **W** | [Wand](../zeichenwerkzeuge/wand.md) | `wall` |
| **Escape** | Einen Schritt zurück, in dieser Reihenfolge: ein begonnenes Verschieben, Ecke verschieben oder Wand teilen abbrechen (die Auswahl bleibt); sonst den ersten Punkt einer Wand verwerfen; sonst von *Wand* zurück zu *Auswahl*; sonst die Auswahl aufheben | – |
| **F** | [Decke](../zeichenwerkzeuge/decke.md) | `slab` |
| **N** | [Fenster](../zeichenwerkzeuge/fenster-tuer.md) | `window` |
| **D** | [Tür](../zeichenwerkzeuge/fenster-tuer.md) | `door` |
| **M** | Messen | – |
| **Tab** | Wechselt zwischen dem Tab *3D* und dem zuletzt angezeigten Grundriss (öffnet *3D* auch, wenn es noch nicht angezeigt war) | – |
| **Strg+Z** | Rückgängig | – |
| **Strg+Shift+Z** | Wiederholen | – |
| **Entf** / **Backspace** | Auswahl löschen | – |
| **Pos1** | *Alles zeigen*: die ganze Szene mittig, wie der Knopf am Grundriss | – |
| **Leertaste** (halten) + Ziehen mit der linken Maustaste | Ansicht verschieben; der Zeiger ist die Hand, nichts wird ausgewählt und keine Aktion startet. Über dem Grundriss drückt die Leertaste keinen Knopf mit Fokus | – |
| **Strg+Mausrad** / Pinch am Trackpad | Zoomen um den Zeiger, wie das Mausrad | – |

Tastenkürzel für Treppe, Dach, Objekt, Freiform und die 2D-Werkzeuge werden beim Bauen festgelegt. Die Stütze (bisher **C**) ist nicht im MVP.

**Seit 21.10.2026 beschlossen** (siehe [Bedienung nach Archicad](#bedienung-nach-archicad)), nicht gebaut: **Strg+E** Drehen, **Strg+M** Spiegeln, **Strg+U** Multiplizieren, **Strg+K** Größe ändern, **Strg+G** / **Strg+Shift+G** Gruppieren / auflösen, **Strg** während einer Aktion = Kopie, **Shift** gedrückt = Winkel einrasten, **Alt** gedrückt = ohne Punktfang, **Alt+Klick** Pipette, **Strg+Alt+Klick** Spritze. Offen sind die Tasten für Zauberstab und das Durchschalten überlagerter Elemente (Tab ist belegt) sowie für Zone und Öffnung. **Strg+K** kollidiert mit der möglichen Befehlsleiste aus M4; entschieden wird mit M4.

## Verbesserungen nach M2

**Stand:** Vorgeschlagen am 20.10.2026 aus dem Durchgang durch den Grundriss nach M2, noch nicht beschlossen im Einzelnen und nicht gebaut. Jeder Punkt ist einem Meilenstein im [Plan](../../docs/plan.md) zugeordnet; dort steht er in der Zeile *Umfang*. Wo ein Punkt einem Beschluss weiter oben widerspricht, ist das vermerkt.

### M3.1: Zeichnen mit Rückmeldung

- **Live-Anzeige beim Zeichnen:** Während man eine Wand zieht, zeigen Zeiger oder Statusleiste **Länge und Winkel** der Wand (heute nur x/y). Dazu ein **Feld zum Eintippen** von Länge (und Winkel); Enter übernimmt den Wert. **Gebaut** mit [#103](https://github.com/ghostcrawler24/Formwerk/issues/103) (Anzeige): Länge und Winkel stehen am Zeiger als Etikett rechts über dem gesetzten Punkt (Vorschauform `{ kind: "label", point, text }`) und in der Statusleiste in einem eigenen Feld direkt rechts neben den Koordinaten, beide als „3.50 m · 90.0°“: Länge vom ersten Punkt zum gefangenen Punkt, Winkel gegen den Uhrzeigersinn ab +x in [0°, 360°), in Längeneinheit und Nachkommastellen des Projekts (Dezimalpunkt wie die Koordinaten). Ohne ersten Punkt ist das Feld leer. **Gebaut** mit [#104](https://github.com/ghostcrawler24/Formwerk/issues/104) (Eingabefeld am Zeiger): Ist der erste Punkt gesetzt, öffnet eine Ziffer, `-`/`−` oder `(` außerhalb jedes Eingabefelds (ohne Strg/Alt/Meta) über dem Grundriss links unter dem Zeiger zwei Felder **„Länge“** (in der Längeneinheit des Projekts, mit der Taste als Anfang) und **„Winkel“** (Grad gegen den Uhrzeigersinn ab +x); Tab wechselt zwischen beiden. Ein leerer Winkel folgt der Richtung des (gefangenen bzw. eingerasteten) Zeigers. Vorschau, Etikett und Statusleiste zeigen sofort den Endpunkt aus den Werten. Der Endpunkt fängt nur, was innerhalb von **1 mm** liegt (Wandende, Mitte, Bezugslinie, Schnittpunkt; ohne Winkel-Einrasten), damit die getippten Werte exakt bleiben, und verknüpft dann wie ein Klick. Enter legt die Wand an; ist ein Wert keine Zahl oder die Länge 0, wird das Feld markiert (`aria-invalid`) und nichts angelegt, bis es geändert wird. Escape schließt nur das Feld, die Wand hängt weiter am Zeiger; ein Klick in den Plan legt die Wand wie bisher am Zeiger an und schließt das Feld. Der Hinweistext lautet dabei „… Enter legt die Wand an, Tab wechselt zum Winkel, Escape schließt das Feld.“ **Gebaut** mit [#107](https://github.com/ghostcrawler24/Formwerk/issues/107) auch für [Verschieben](#bearbeiten-auswählen-verschieben-löschen-undoredo) und *Ecke verschieben*: Etikett und Statusleiste zeigen Länge und Winkel des Wegs vom Bezugspunkt bzw. der Wand vom festen Ende aus. Das Eingabefeld öffnet sich ebenso; die Länge ist dort der Abstand vom Bezugspunkt bzw. vom festen Ende, ein leerer Winkel folgt der Richtung des (gefangenen bzw. eingerasteten) Zeigers, und Enter setzt den Zielpunkt bzw. das neue Ende wie ein Klick. Die Hinweistexte lauten dann „Enter verschiebt, Tab wechselt zum Winkel, Escape schließt das Feld.“ bzw. „Enter setzt das neue Ende, Tab wechselt zum Winkel, Escape schließt das Feld.“
- **Rechnen im Feld:** Zahlenfelder nehmen einfache Ausdrücke an („3,2 + 0,3“), im Eingabefeld beim Zeichnen ebenso wie im [Einstellungsdialog](#einstellungsdialog), in den Werkzeug-Voreinstellungen, im Storey-Popup und in den Projekt-Einstellungen. Das Ergebnis einer Länge wird wie bisher auf Millimeter gerundet („1/3“ m wird 0,333 m), Winkel und andere Zahlen nicht.
  - **Gebaut** mit [#99](https://github.com/ghostcrawler24/Formwerk/issues/99): `+ − × ÷` (auch `- * /`), Klammern und Vorzeichen, Punkt vor Strich, Dezimalpunkt oder -komma. Ein Ausdruck gilt in der Längeneinheit des Projekts („2400 + 100“ in mm sind 2,5 m). Text, ein unvollständiger Ausdruck oder eine Division durch 0 markieren das Feld wie ein falscher Wert.
- **Sichtbarer Fang:** Der Fang auf Wandenden (10 px) bekommt eine **Markierung am Zeiger** mit Symbol und Hinweistext („Endpunkt“, „Mitte“, „Schnittpunkt“). Ein **Schalter in der Leiste** schaltet den Fang ein und aus (Arbeitsumgebung, siehe [Einstellungen](#einstellungen)); festgelegt mit [#101](https://github.com/ghostcrawler24/Formwerk/issues/101): die Topbar-Aktion **„Fang“** (id `snapping`, mit Zustand `pressed`), zu Beginn an, gilt für die Sitzung und alle Tabs und wird noch nicht gespeichert (nutzerlokal mit M4). Der Knopf steht in der Topbar hinter den Aktionen des Projekts (*Rückgängig*, *Wiederholen*, *Model Commit*, *3D*) und vor den Werkzeugen des Grundrisses, an deren Ende *Dünne Linien* steht (bis M4). Passen nicht alle Knöpfe in die Topbar, lässt sich ihre Reihe seitlich scrollen, statt unter *Projekt schließen* zu laufen (mit [#112](https://github.com/ghostcrawler24/Formwerk/issues/112)). Aus rastet nichts ein: Der Punkt ist der Zeiger auf Millimeter gerundet, ohne Verknüpfung und ohne Fangmarkierung. **Fangarten** (festgelegt mit [#100](https://github.com/ghostcrawler24/Formwerk/issues/100), Modul *Zeichenhilfe* `app/src/workspace/DrawingAid.ts`): `endpoint` mit Hinweistext „Endpunkt“ und einem Quadrat als Symbol, `referenceLine` mit „Auf Bezugslinie“ und einem Kreuz; mit [#102](https://github.com/ghostcrawler24/Formwerk/issues/102) `midpoint` mit „Mitte“ und einem Dreieck (Mitte der Wandachse, bei gebogenen Wänden des Bogens; liegt auf der Bezugslinie und verknüpft eine dort endende Wand als T) und `intersection` mit „Schnittpunkt“ und einer Raute (Schnittpunkt der über ihre Enden verlängerten Bezugslinien zweier gerader Wände, auch wo sie sich nicht berühren; verknüpft nichts). Vorrang: Endpunkt vor Mitte vor Schnittpunkt vor Bezugslinie, alle im selben Radius von 10 px. Die Markierung ist im Viewport die Vorschauform `{ kind: "snapMarker", snap, point, text }`.
- **Winkel-Einrasten:** Beim Zeichnen, [Verschieben](#bearbeiten-auswählen-verschieben-löschen-undoredo) und Ecke verschieben rastet die Richtung auf 0°, 90°, 180° und 270° ein, wenn der Zeiger innerhalb von etwa 5° liegt. Zieht man weiter weg, löst sich der Fang, und die Wand folgt frei dem Zeiger. Solange er aktiv ist, erscheinen eine **Hilfslinie** und ein Hinweis („90°“). Der Winkel bezieht sich auf die Achsen des Plans **und auf vorhandene Wände**, eine neue Wand rastet also auch parallel oder rechtwinklig zu einer bestehenden ein. **Alt gedrückt halten** hebt den Fang zeitweise auf. **Festgelegt** mit [#105](https://github.com/ghostcrawler24/Formwerk/issues/105) für die Planachsen: Alt hebt nur das Winkel-Einrasten auf, nicht den Fang an Punkten; der Schalter „Fang“ schaltet es mit ab; ein Fangpunkt hat Vorrang vor dem Winkel. Der Hinweis nennt den Winkel der eingerasteten Richtung gegen den Uhrzeigersinn ab +x: „0°“, „90°“, „180°“ oder „270°“. Die Hilfslinie ist im Viewport die Vorschauform `{ kind: "guideLine", point, direction, text }`: eine Gerade über die ganze Ansicht durch den gesetzten Punkt, blasser als die Vorschau der Wand, mit dem Hinweis als Text daneben wie bei der Fangmarkierung. Mit [#106](https://github.com/ghostcrawler24/Formwerk/issues/106) für vorhandene Wände: Jede gerade Wand des Storeys gibt ihre Richtung und deren Senkrechte vor, beide in beide Richtungen; gebogene Wände geben keine. Von allen Richtungen innerhalb von 5° gewinnt die mit der kleinsten Abweichung, bei Gleichstand die Planachse. Der Hinweis nennt dann den Bezug: „parallel zu wall-003“ bzw. „rechtwinklig zu wall-003“. Mit [#107](https://github.com/ghostcrawler24/Formwerk/issues/107) beim Verschieben (Richtung vom Bezugspunkt zum Zeiger) und beim Ecke verschieben (Richtung der bewegten Wand vom festen Ende aus), mit denselben Richtungen, auch denen der bewegten Wände selbst. **Ersetzt** mit [#116](https://github.com/ghostcrawler24/Formwerk/issues/116) (M3.2): Das Einrasten ohne Shift mit 5° Toleranz und „Alt hebt das Winkel-Einrasten auf“ entfallen; die Richtung rastet nur noch mit Shift ein, auf die Winkel-Liste, und Alt hebt den Punktfang auf (siehe [Eingabehilfen nach Archicad](#eingabehilfen-nach-archicad)).
- **Linienstärken umschalten:** Ein Schalter wechselt im Grundriss zwischen **dünn** (einheitliche dünne Linien, übersichtlich beim Zeichnen) und **echter Stärke** (Wanddicke und Stifte, siehe [CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md)), wie in ArchiCAD. Gehört zur Darstellung der View, nicht zum Bauteil. **Gebaut** mit [#108](https://github.com/ghostcrawler24/Formwerk/issues/108): Der Schalter heißt **„Dünne Linien“** und steht in der Topbar als Knopf mit Zustand (gedrückt = dünn) hinter den Werkzeugen des Grundrisses (bis M4, siehe unten), angeboten über den Layout-Vertrag nur, solange ein Grundriss-Tab angezeigt wird. „Dünn“ zeichnet alle Umrisse mit 1 px; Hintergründe, Füllungen und Schraffuren bleiben. Der Zustand gehört zum einzelnen Grundriss-Tab (jedes Geschoss für sich), überdauert den Wechsel zu einem anderen Tab, lebt nur in der Sitzung und ändert keine Datei, kein Undo-Schritt. **Umgezogen** mit [#131](https://github.com/ghostcrawler24/Formwerk/issues/131) (M4L): Der Schalter steht nicht mehr in der Topbar, sondern als Symbolschalter (eine dünne über einer breiten Linie, Tooltip „Dünne Linien: alle Linien 1 px statt der Stiftbreite“, `aria-pressed`) in der Leiste am Grundriss oben rechts neben *Alles zeigen* (`FloorPlan`, `.floor-plan-navigation`); keine Aktion `thin-lines` im Layout-Vertrag mehr. Verhalten pro Tab unverändert.
- **Im 3D arbeiten** ist **nicht** Teil von M3. Die 3D-View zeigt nur an. Zeichnen und Auswählen im 3D braucht Mausposition auf eine Zeichenebene projiziert, 3D-Fangpunkte, Treffer auf Flächen, Kanten und Ecken sowie Hilfsebenen für Verschieben und Ecke ziehen; das ist ein eigenes Vorhaben. Als erster Schritt danach: Wände auf der Grundebene des aktiven Storeys zeichnen und auswählen.

### M3.1: Messen

**Messen** (Taste **M**) ist ein Werkzeug für die Anzeige und kein Annotation Object. Es kommt mit M3, weil Dicke, Höhe und Fläche der Wand erst dort vollständig sind.

- **Messpunkte:** Man klickt zwei beliebige Punkte und bekommt **Abstand, Winkel sowie die Differenz in x und y**. Die Punkte rasten auf Wandenden, Kanten, Bezugslinien, Mitten und Schnittpunkten ein.
- **Bezug wählbar:** gemessen wird an der Bezugslinie, der Innen- oder Außenkante oder der Mitte (bei Wänden gibt es dafür schon die Bezugsseite links, Mitte, rechts). Der Plan zeigt, an welchem Bezug der Wert hängt.
- **Direkt am Bauteil:** Ein Klick auf eine Wand zeigt Länge, Dicke, Höhe, Fläche und Lage; ein Klick auf zwei Wände Abstand und Winkel zwischen ihnen.
- **Anzeige:** Das Maß erscheint als **temporäre Maßlinie** mit Wert im Plan und in der Statusleiste. Es gehört nicht zum Projekt, wird nicht gespeichert und ist **kein Undo-Schritt**. Ein Klick auf den Wert kopiert ihn.
- **Mehrere Messungen** bleiben stehen, bis Escape sie verwirft. Ein Schalter überführt eine Messung in eine echte, gespeicherte **Bemaßung** ([2D-Annotationen](../zeichenwerkzeuge/2d-annotationen.md)); erst diese Bemaßung gehört zu M13, die Messung selbst nicht.
- **Gebaut** mit [#109](https://github.com/ghostcrawler24/Formwerk/issues/109) (Messen zwischen zwei Punkten): Werkzeug *Messen* als Knopf in der Topbar hinter *Wand* (Titel „Messen (M)“, bis M4). Die Maßlinie ist die Vorschauform `{ kind: "dimension", start, end, text }` mit dem Text „Abstand · Winkel · Δx … · Δy …“, z. B. „5.00 m · 53.1° · Δx 3.00 · Δy 4.00“ (Zahlen wie alle Anzeigen mit Dezimalpunkt, Abstand mit Einheitszeichen). Die Statusleiste zeigt dieselben Werte in einem eigenen Feld hinter den Koordinaten; ein Klick auf einen Wert kopiert nur die Zahl („5.00“), damit sie sich in ein Zahlenfeld einfügen lässt. Escape: begonnene Messung, dann alle, dann *Messen* zurück zu *Auswahl*. Hinweistexte: „Messen: Anfangspunkt klicken.“, „Messen: Endpunkt klicken, Escape bricht ab.“, mit stehenden Messungen „Messen: Anfangspunkt klicken, Escape verwirft die Messungen.“ Das Kürzel des Bezugs siehe [#111](https://github.com/ghostcrawler24/Formwerk/issues/111) unten.
- **Gebaut** mit [#110](https://github.com/ghostcrawler24/Formwerk/issues/110) (Messen an einer Wand): Ein Klick mit *Messen* auf einen Wandkörper, der auf keinen Fangpunkt fällt, misst die Wand. Die Maßlinie läuft entlang der Achse (bei gebogenen Wänden als Sehne) mit dem Text „Länge 4.00 m · Dicke 0.24 m · Höhe 2.80 m · Fläche 11.20 m² · Anfang 0.00, 0.00 · Ende 4.00, 0.00“; Länge bei gebogenen Wänden entlang des Bogens, Fläche = Länge × Höhe (ohne Öffnungen bis M5), Lage = Anfangs- und Endpunkt der Achse. Die Höhe ist die aufgelöste Höhe aus der Szene (`SceneWall.height`, bei einer Oberkante am Storey die abgeleitete). Fällt der Klick auf einen Fangpunkt (z. B. Wandende oder Bezugslinie), beginnt wie bisher eine Messung zwischen zwei Punkten.
- **Gebaut** mit [#111](https://github.com/ghostcrawler24/Formwerk/issues/111) (Messen mit Bezug und zwischen zwei Wänden): Der **Bezug** steht in der Leiste als Knopf „Bezug: Bezugslinie“ hinter *Messen*, nur bei *Messen* aktiv; jeder Klick schaltet weiter: Bezugslinie → Innenkante → Außenkante → Mitte. Er gilt für Klicks auf Wände und bleibt, solange der Grundriss offen ist; Zwei-Punkt-Messungen messen genau zwischen den gefangenen Punkten und tragen kein Kürzel. **Kürzel** an der Maßlinie, vor dem Text: **BL** (Bezugslinie), **IK** (Innenkante), **AK** (Außenkante), **WM** (Wandmitte), z. B. „IK · Abstand 3.76 m · Winkel 0.0°“; die Vorschauform trägt es als `reference`. Eine Wand allein misst entlang der Linie des Bezugs (Innenkante = linke Längsfläche in Zeichenrichtung, Außenkante = rechte), Länge und Fläche an dieser Seite. Ein Klick auf eine zweite Wand direkt nach einer ersten zeigt **Abstand und Winkel zwischen beiden** (gebogene Wände über die Sehne): parallel „Abstand 4.00 m · Winkel 0.0°“, der senkrechte Abstand der gewählten Bezüge, Innenkanten sind die einander zugewandten Flächen (lichtes Maß), Außenkanten die abgewandten; sonst nur der Schnittwinkel in [0°, 90°], „Winkel 90.0°“, am Schnittpunkt der Achsen. Beim Messen fängt die Zeichenhilfe zusätzlich auf **Kanten** (Fangart `edge`, Hinweistext „Kante“, Symbol zwei parallele Striche), nach der Bezugslinie, nur von außerhalb des Körpers, damit ein Klick in den Körper weiter die Wand misst.

### M4L: Bedienung des Grundrisses

Seit dem Nachtrag vom 21.10.2026 wieder in **M4L** (siehe [Plan](../../docs/plan.md#m4l--minimal-shell)): Der Partner hat diese Punkte im Branch `m4l-minimal-shell` gebaut; sie werden auf den Stand nach M3.2 portiert, das Backend bleibt dabei unverändert. M4 übernimmt sie später über den Layout-Vertrag.

- **Panels ein- und ausblenden zuerst:** Das linke Panel ist in M1 leer und nimmt 240 px weg. Der Schalter für beide Seitenpanels (oben rechts, wie in VS Code, siehe [Grundanordnung](#grundanordnung)) ist das **erste Ticket** von M4.
- **Werkzeugleiste mit Symbolen:** Auswahl, Wand und die folgenden Werkzeuge stehen in einer eigenen Leiste mit **Symbolen und Tooltips**, die den Kurzbefehl nennen („Wand (W)“), statt als Textknöpfe in der Topbar. Aktionen wie Löschen, Bezugsseite und Ecken zusammenfügen bleiben Aktionen der Topbar oder wandern ins Kontextmenü. **Gebaut** mit [#89](https://github.com/ghostcrawler24/Formwerk/issues/89): Werkzeugleiste „Werkzeuge“ senkrecht links in der Mitte mit *Auswahl*, *Wand* und *Messen* (Symbole `select`, `wall`, `measure`; Tooltip „Messen (M)“, Doppelklick auf *Wand* öffnet weiter die Werkzeug-Voreinstellungen). Die Befehle und Menüs setzt seitdem die Shell in die Topbar; die Topbar bricht bei zu wenig Breite in eine zweite Zeile um. „Bezug: …“ von *Messen* und die Eingabehilfen (Fang, Raster, Rasterfang, Sonderfang, Benutzerursprung) stehen bis [#128](https://github.com/ghostcrawler24/Formwerk/issues/128) bzw. [#129](https://github.com/ghostcrawler24/Formwerk/issues/129) weiter in der Topbar.
- **Infobox:** Dicke, Höhe und Bezugsseite des ausgewählten Bauteils stehen in der [Infobox](#infobox) und sind dort änderbar (heute zeigt die Statusleiste nur die ID).
- **Rechtsklick-Menü am Bauteil:** *Löschen*, *Bezugsseite* und *Eigenschaften* (öffnet den Einstellungsdialog). Dieselben Aktionen wie in der Topbar, nur an der Stelle, wo man arbeitet. Gebaut mit [#84](https://github.com/ghostcrawler24/Formwerk/issues/84): Der Viewport meldet den Rechtsklick als `onContextPick`, das Menü (`ContextMenu`) gehört zum Grundriss; *Eigenschaften* ist bis [#96](https://github.com/ghostcrawler24/Formwerk/issues/96) ausgegraut. Ein Rechtsklick bricht eine begonnene Aktion ab wie Escape (auch Messen, Benutzerursprung setzen, gemerkte Punkte der Spur), ohne Menü.
- **Rückgängig-Verlauf als Liste:** Ein kleines Ausklappmenü am Rückgängig-Knopf zeigt die bis zu 100 benannten Schritte (siehe [Wie lange der Verlauf hält](#bearbeiten-auswählen-verschieben-löschen-undoredo)) und springt zu einem davon. Der Verlauf bleibt **rein lokal** im Speicher und hat mit Git nichts zu tun.
- **Storey-Wechsler im Plan:** Eine kleine Liste am Rand des Grundrisses wechselt das Geschoss, zusätzlich zu den Tabs. Das **Geschoss darunter** erscheint in blasser Farbe („Durchscheinen“), damit man nicht blind über dem Erdgeschoss zeichnet.
- **Navigation:** *Alles zeigen* als Knopf und Taste (heute nur beim Öffnen). Verschieben der Ansicht zusätzlich mit **Leertaste + Ziehen** und per Trackpad (heute nur mittlere Maustaste). Dazu eine **Maßstabs- oder Zoom-Anzeige** und ein **Raster, das mitzoomt** (ist [M3.2](#eingabehilfen-nach-archicad) schon fertig, ist das dessen Konstruktionsraster). **Maßstab gebaut** mit [#87](https://github.com/ghostcrawler24/Formwerk/issues/87): Statusfeld `scale` im Layout-Vertrag, die Statusleiste zeigt es hinter den Koordinaten (`.statusbar-scale`); der Grundriss schreibt „1:n“ bei 96 CSS-Pixeln pro Zoll (`formatScale` in `FloorPlan.tsx`) beim Einhängen und nach jedem Zoomen (`ViewportOptions.onScale`) und gibt das Feld beim Aushängen zurück. Das Raster, das mitzoomt, ist das Konstruktionsraster aus M3.2 ([#124](https://github.com/ghostcrawler24/Formwerk/issues/124)); ein eigenes Dekaden-Raster wie im Abzweig M4L gibt es nicht.
- **Zeiger** (seit 21.10.2026): normaler Mauszeiger statt Fadenkreuz, in der Gegenfarbe zum Hintergrund.

### M4: Gestaltung und Befehlsleiste

- **Reduziertes Farbkonzept:** Weiß und tiefes Schwarzgrau als Basis, Orange nur als Akzent für Auswahl und Aktives. Das ersetzt die Regel, die Palette erst am Ende festzulegen (siehe [Gestaltung](#gestaltung-was-vermeiden)), sobald es beschlossen ist.
- **Linien statt Kästen:** eine einzige Linienstärke von 1 px und weniger Flächenfarben; Trennung durch Linien statt durch graue Kästen.
- **Schrift und Raster:** eine eigene, klare Schrift statt Segoe UI (nicht Inter) und gleichmäßige Abstände auf einem festen 4-px-Raster.
- **Icons:** kleine, einheitliche Linien-Icons für die Werkzeugleiste.
- **Befehlsleiste (Strg+K) zum Finden von Werkzeugen und Aktionen:** **offene Entscheidung.** Die Seite [Einstellungen](#einstellungen) schließt eine Befehlspalette bisher aus. Wird die Topbar mit jedem Werkzeug voller, wäre sie der Ersatz für lange Knopfreihen. Wird sie gebaut, ändert sich dort der Satz „Eine Befehlspalette … nicht vorgesehen“.

## Bedienung nach Archicad

**Stand:** Beschlossen am 21.10.2026 (Bereiche C, D, E der [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut. Wo ein Punkt Gebautes aus M2 oder M3.1 ändert, ist das vermerkt. Für alle Punkte gelten die [Leitplanken](../archicad-funktionen.md#leitplanken): Jede Aktion ist eine Änderung über den Project Kernel; was nur die Bedienung betrifft, bleibt lokal beim Nutzer.

### Bearbeiten nach Archicad

- **Pet Palette** (C1, anders als Archicad): Ein Klick auf ein ausgewähltes Bauteil startet wie seit M2.1 **sofort** die Aktion seines Hotspots (Körper: Verschieben, Ende: Ecke verschieben, Bezugslinie: neuer Punkt). Zugleich erscheint **daneben am Zeiger** die Pet Palette mit allen Aktionen, die an diesem Hotspot möglich sind; ein Klick darauf oder ihre Taste wechselt zur anderen Aktion, ohne neu anzusetzen. Die Palette ist eine UI-Komponente; der Viewport meldet nur den Hotspot.
- **Konstruktionsmethoden beim Zeichnen** (C1b, B11): Beim Zeichnen zeigt dieselbe Art Palette am Zeiger die Geometriemethoden des Werkzeugs (z. B. Wand: einzeln, Polywand, Rechteck, gedrehtes Rechteck, drei Bogenarten); die gewählte steht auch in der [Infobox](#infobox). Siehe [Geometriemethoden](../zeichenwerkzeuge/zeichenwerkzeuge-README.md#geometriemethoden-und-gravitation).
- **Befehle** (C2–C10), alle wie in Archicad, je ein Undo-Schritt; bei mehreren Bauteilen ist jedes ein eigener Change Entry:

| Befehl | Kürzel / Weg | Ablauf |
| --- | --- | --- |
| **Drehen** | Strg+E, Pet Palette | Drehzentrum, Startrichtung, Zielrichtung; Winkel mit Shift (D1) oder getippt (D6) |
| **Spiegeln** | Strg+M, Pet Palette | Achse aus zwei Klicks |
| **Kopie** | Strg während Verschieben, Drehen, Spiegeln | einmal Strg = eine Kopie; Strg+Alt = mehrere Kopien nacheinander |
| **Multiplizieren** | Strg+U | Dialog: Verschieben, Drehen, Spiegeln oder Erhöhen; Anzahl; Methode Abstand, Verteilen (zwischen zwei Punkten) oder Füllen. Jede Kopie wird ein eigenes Bauteil mit eigener ID. |
| **Versetzen** | Pet Palette | Wand: parallel versetzen. Decke, Dach, Polylinie, Schraffur: Kante versetzen, alle Kanten versetzen. Die **Dicke** einer Wand ändert man weiter nur im Einstellungsdialog (Entscheid vom 19.10.2026). |
| **Kante krümmen** | Pet Palette | macht aus einer geraden Kante einen Bogen (Wand, Decke, Dach, Polylinie) |
| **Stutzen** | Strg+Klick auf den überstehenden Teil | schneidet ab bis zur nächsten Kante |
| **Anpassen** | Pet Palette / Menü | verlängert oder kürzt die Auswahl bis an ein Ziel-Element |
| **Schnittpunkt** | Pet Palette / Menü | führt zwei Wände oder Linien bis zu ihrem Schnittpunkt und verknüpft sie (ersetzt bei Wänden *Ecken zusammenfügen*) |
| **Teilen** | Pet Palette / Menü | teilt die Auswahl an einer Linie oder einem Punkt; *Wand teilen* an der Bezugslinie bleibt |
| **Erhöhen** | Pet Palette | verschiebt in der Höhe (ändert den Versatz zum Geschoss) |
| **Größe ändern** | Strg+K | Faktor oder zwei Strecken per Klick; für 2D-Elemente, Objekte und Freiformen |
| **Gruppieren** | Strg+G, Strg+Shift+G (auflösen), Schalter „Gruppen aussetzen“ | siehe [Gruppen und Module](../text-basiertes-speichern/text-basiertes-speichern-README.md#gruppen-und-module) |
| **Pipette / Spritze** | Alt+Klick / Strg+Alt+Klick, nur ohne laufende Aktion | Pipette übernimmt die Einstellungen eines Bauteils in die Werkzeug-Voreinstellung; Spritze überträgt sie auf ein anderes Bauteil gleicher Art (ohne Lage und Geometrie). AI Access und gesperrte Layer gelten. |
| **Auf Geschoss** | Menü *Bearbeiten* | Auswahl auf ein oder mehrere Geschosse verschieben oder kopieren |

- **Verknüpfte Ecke beim Verschieben** (C11, wie gebaut): Wird nur eine Wand einer verknüpften Ecke verschoben, löst sich die Verknüpfung; sind beide ausgewählt, bleibt sie.
- **Später:** Ausrichten und Verteilen (C8).

### Eingabehilfen nach Archicad

Ändert das gebaute Verhalten aus [M3.1](#m31-zeichnen-mit-rückmeldung) an zwei Stellen: Winkel rasten nur noch mit **Shift** ein, und **Alt** hebt den Punktfang auf statt das Winkel-Einrasten.

- **Punktfang immer, Winkel mit Shift** (D1): Punkte (Endpunkt, Mitte, Schnittpunkt, Bezugslinie, Kante …) fangen immer, solange der Schalter **„Fang“** an ist; er schaltet nur noch den Punktfang, mit Spurlinien und Sonderfang. Der Rasterfang hängt nur an seinem eigenen Schalter „Rasterfang“ (und Alt). Die **Richtung rastet nur ein, solange Shift gedrückt ist**, dann aber immer auf die nächste Richtung der Winkel-Liste.
- **Winkel-Liste** (D1b): alle Vielfachen von 30° und 45°: 0, 30, 45, 60, 90, 120, 135, 150, 180, 210, 225, 240, 270, 300, 315, 330°; 0° ist waagerecht nach rechts, gegen den Uhrzeigersinn. Die Liste ist eine Einstellung der Arbeitsumgebung (Daten, kein Code).
- **Bezug** (D1c): mit Shift zur Planachse **und** parallel/rechtwinklig zu vorhandenen Wänden, wie heute.
- **Alt** (D9): hebt den Punktfang auf, solange gedrückt; der Punkt ist dann der Zeiger auf Millimeter gerundet.
- **Gebaut** mit [#116](https://github.com/ghostcrawler24/Formwerk/issues/116) (D1, D1b, D1c, D9): Ohne Shift folgt die Richtung frei dem Zeiger, es erscheint keine Hilfslinie. Mit Shift und Ausgangspunkt rastet sie **ohne Toleranz** auf die nächste Richtung der Winkel-Liste oder einer geraden Wand (Richtung und Senkrechte, beide in beide Richtungen; gebogene Wände geben keine), bei Gleichstand gewinnt die Winkel-Liste. Die Hilfslinie (`guideLine`) geht durch den gesetzten Punkt, ihr Hinweis ist „30°“ bzw. „parallel zu wall-003“ / „rechtwinklig zu wall-003“. Der Zeiger wird auf die Richtung projiziert, der Abstand auf Millimeter gerundet. Ein Fangpunkt gilt dann nur, wenn er innerhalb des Fangradius auf der eingerasteten Richtung liegt (Endpunkt, Benutzerursprung, Mitte, Zentrum, Sonderfang, Schnittpunkt, Lot, Tangente, Schnitt zweier Spurlinien in derselben Reihenfolge wie ohne Shift; „auf der Richtung“ heißt höchstens 1e-6 m daneben); sonst wird der Zeiger auf die Richtung projiziert. Ein Wandende 5 px neben der Richtung fängt also nicht; Linien fangen dort, wo sie die Richtung schneiden: Bezugslinie (`referenceLine`, gerade und gebogen, verknüpft als T wie „Auf Bezugslinie“) und beim Messen die Kante (`edge`). Fangmarkierung und Hilfslinie stehen dann beide in der Vorschau. **Alt** (auch Shift+Alt) schaltet jeden Punktfang ab; mit Shift bleibt die Richtung eingerastet. Shift wirkt unabhängig vom Schalter „Fang“; Shift ohne Ausgangspunkt (erster Klick) rastet nichts ein, und in der Auswahl erweitert Shift+Klick weiter die Auswahl. Ausgangspunkt ist bei *Wand* der erste Punkt, bei *Verschieben* der Bezugspunkt, bei *Ecke verschieben* das feste Ende, bei *Wand teilen* die Stelle auf der Bezugslinie, an der der neue Punkt gesetzt wurde, und bei *Messen* der erste Messpunkt. Ein getippter Punkt im Eingabefeld behält seine Richtung. Die Topbar-Aktion bleibt **„Fang“** (id `snapping`), ihr Titel lautet „Punktfang: Punkte rasten an Wandenden, Mitten, Schnittpunkten und Bezugslinien ein. Shift rastet die Richtung ein, Alt hebt den Punktfang auf.“ Die Winkel-Liste steht mit dem Fangradius in `app/src/workspace/work-environment.json` (Felder `angles` in Grad, `snapPixels`), Typ `WorkEnvironment` in `WorkEnvironment.ts`, im Zustand der Eingabehilfen als `InputAids.environment`.
- **Hilfslinien** (D2): **Temporäre** Spurlinien erscheinen, wenn man über einen Punkt oder eine Kante fährt (Verlängerung, Senkrechte, Winkel aus der Liste), und fangen wie Linien; sie sind nicht gespeichert. **Dauerhafte** Hilfslinien setzt man mit einem Werkzeug; sie sind Annotationen der View, werden nicht gedruckt (siehe [2D-Annotationen](../zeichenwerkzeuge/2d-annotationen.md#werkzeuge)). **Temporäre Hilfslinien gebaut** mit [#123](https://github.com/ghostcrawler24/Formwerk/issues/123): Verweilt der Zeiger 500 ms im Fangradius eines Fangpunkts (Endpunkt, Mitte, Schnittpunkt usw., nicht auf Linien), wird der Punkt **gemerkt**, höchstens zwei, der älteste weicht (Baustein „Spur“, `app/src/workspace/Track.ts`, gehalten von den Werkzeugen des Tabs in `useTools`, an die Zeichenhilfe als `InputAids.track`). Von jedem gemerkten Punkt und vom gesetzten Benutzerursprung geht je Richtung der Winkel-Liste eine unendliche **Spurlinie** aus (Richtung und Gegenrichtung sind eine; der erste Winkel der Liste benennt sie), Hinweistext „0° von Endpunkt“, „45° von Benutzerursprung“ usw. Von der zuletzt überfahrenen geraden Wand (Zeiger im Körper oder im Fangradius daneben, zwischen den Enden) kommen ihre **„Verlängerung“** der Bezugslinie und die **„Senkrecht“**-Linien an beiden Enden dazu, auch ohne Merken. Eine Spurlinie fängt im Fangradius (Fangart `guideLine`, „Spurlinie“; Punkt = Zeiger auf die Linie projiziert, Abstand vom Ausgangspunkt der Linie auf Millimeter) und erscheint dann als Hilfslinie (`guideLine`) durch den gesetzten Punkt mit ihrem Hinweistext, ohne Fangmarkierung. Der Schnitt zweier Spurlinien verschiedener Herkunft fängt vorher (Fangart `guideCrossing`, Hinweistext „Schnitt zweier Spurlinien“, Symbol Achteck mit Kreuz); dann zeigt die Vorschau die Fangmarkierung und beide Hilfslinien mit ihrem Text am jeweiligen Ausgangspunkt. Vorrang: nach Kante, vor Rasterpunkt. Mit Shift fangen die Schnitte der eingerasteten Richtung mit den Spurlinien. Verknüpft nichts. **Escape** leert die gemerkten Punkte als ersten Schritt (nur ein laufendes „Benutzerursprung setzen“ wird davor abgebrochen), danach gilt die bisherige Reihenfolge; ebenso leeren der Abschluss eines Werkzeugs (eine Änderung am Projekt durch Wand, Verschieben, Ecke verschieben, Wand teilen, oder eine fertige Messung) und jeder Werkzeugwechsel die Spur; ein Tabwechsel beginnt ohne. **Alt** und „Fang“ aus schalten Spurlinien und Merken ab. Nichts davon ist gespeichert oder ein Undo-Schritt.
- **Konstruktionsraster** (D3): Haupt- und Nebenlinien mit einstellbaren Abständen, drehbar; **Rasterfang** per Schalter, Standard aus. Ersetzt das reine Anzeige-Raster aus M4; Einstellung lokal. Anzeige, Dialogfelder und Schalter „Raster“ gebaut mit [#124](https://github.com/ghostcrawler24/Formwerk/issues/124), siehe [Arbeitsumgebung](#einstellungen). **Rasterfang gebaut** mit [#125](https://github.com/ghostcrawler24/Formwerk/issues/125): Topbar-Schalter **„Rasterfang“** (id `grid-snap`, mit Zustand `pressed`, direkt hinter „Raster“; Feld `environment.grid.snap`, zu Beginn aus, für die Sitzung und alle Tabs; Titel „Rasterfang: Punkte rasten an Kreuzungen und Linien des Konstruktionsrasters ein, nach allen Fangpunkten an Bauteilen. Alt hebt ihn auf.“). Ist er an, fangen Punkte nach allen Fängen an Bauteilen auf einer **Kreuzung** des Rasters (Fangart `gridPoint`, Hinweistext „Rasterpunkt“, Symbol ein kleines aufrechtes Kreuz), sonst auf einer **Rasterlinie** (Fangart `gridLine`, „Rasterlinie“, Symbol ein Strich mit Querstrich, Punkt = Lot auf die Linie). Gefangen wird auf der feinsten Schar, die der Grundriss gerade zeichnet (Nebenlinien ab 4 px, sonst Hauptlinien, sonst gar nicht), auch bei ausgeblendetem Raster; das gedrehte Raster fängt auf seinen gedrehten Kreuzungen. Mit **Shift** fängt der Schnitt der eingerasteten Richtung mit den Rasterlinien (liegt der Schnitt auf einer Kreuzung, als „Rasterpunkt“); Kreuzungen neben der Richtung fangen nicht. Er verknüpft nichts; Alt hebt ihn mit auf, der Schalter „Fang“ nicht: Der Rasterfang hängt nur an seinem eigenen Schalter. Ein getippter Punkt fängt nicht am Raster. Rechnung in `app/src/workspace/GridSnap.ts`.
- **Weitere Fangpunkte** (D4): **Teilung** (Linie oder Wand in *n* gleiche Teile, *n* tippbar), **Abstand von einem Punkt** (getippter Abstand von einem Ende), **Lot** (senkrecht auf eine Linie vom gesetzten Punkt), **Tangente** und **Zentrum** (Bögen, Kreise). Jeder mit eigener Fangmarkierung und Hinweistext.
  - **Sonderfang Teilung und Abstand gebaut** mit [#122](https://github.com/ghostcrawler24/Formwerk/issues/122): Topbar-Knopf **„Sonderfang“** (id `special-snap`, `pressed`, solange einer gewählt ist; Titel „Sonderfang: Teilung 3“ bzw. „Sonderfang: Teilung oder Abstand auf der Bezugslinie wählen“) öffnet den Dialog **„Sonderfang“** mit den Optionen (Radio) **„Kein Sonderfang“**, **„Teilung“** mit dem Feld **„Anzahl der Teile“** und **„Abstand“** mit dem Feld **„Abstand (m)“** (Längeneinheit des Projekts). Tippen in ein Feld wählt dessen Option; die Felder rechnen. *n* muss ganz und ≥ 2 sein, der Abstand > 0, sonst ist das Feld markiert (`aria-invalid`) und OK gesperrt. Höchstens einer ist gewählt (`InputAids.specialSnap`, `{ kind: "division", parts }` oder `{ kind: "distance", metres }`), für die Sitzung und alle Tabs, bis man „Kein Sonderfang“ wählt; nicht im Projekt, nicht ans Backend. Dann fangen auf der Bezugslinie jeder Wand (im Fangradius) die Teilungspunkte (Fangart `division`, Hinweistext „Teilung 1/3“, „Teilung 2/3“ …) bzw. die Punkte im Abstand von beiden Enden, nur strikt zwischen den Enden (Fangart `distance`, Hinweistext „Abstand 1.20 m“ in der Längeneinheit des Projekts); bei gebogener Wand entlang der Bogenlänge. Verknüpft als T wie „Auf Bezugslinie“. Vorrang nach Mitte (und Zentrum), vor Schnittpunkt. Symbole: Teilung ein Kreuz mit zwei Querstrichen, Abstand ein Strich mit Pfeilspitze an einem Querstrich. Alt hebt ihn wie jeden Punktfang auf.
  - **Gebaut** mit [#120](https://github.com/ghostcrawler24/Formwerk/issues/120) (Lot): Fangart `perpendicular`, Hinweistext „Lot“, Symbol ⊥. Nur mit Ausgangspunkt (siehe oben): der Fußpunkt vom Ausgangspunkt auf die Bezugslinie einer geraden Wand bzw. auf den Bogen einer gebogenen Wand (dort auf der Geraden durch Bogenmittelpunkt und Ausgangspunkt), nur strikt zwischen den Enden der Wand und im Fangradius um den Zeiger (mit Shift nur, wenn er im Fangradius auf der eingerasteten Richtung liegt). Ein Fußpunkt auf dem Ausgangspunkt selbst zählt nicht. Verknüpft wie „Auf Bezugslinie“ (T). Vorrang nach Schnittpunkt, vor Bezugslinie; Alt und „Fang“ aus heben ihn auf.
  - **Zentrum und Tangente gebaut** mit [#121](https://github.com/ghostcrawler24/Formwerk/issues/121): Fangart `center`, Hinweistext „Zentrum“, Symbol ein Kreis mit kleinem Kreuz: der Mittelpunkt des Bogens der Bezugslinie einer gebogenen Wand, sobald der Zeiger im Fangradius um ihn liegt; Vorrang nach der Mitte. Fangart `tangent`, Hinweistext „Tangente“, Symbol ein Kreis auf einem Strich: nur mit Ausgangspunkt außerhalb des Kreises der Berührpunkt einer Tangente von dort an den Bogen, der dem Zeiger nähere der beiden und nur, wenn er strikt zwischen den Enden des Bogens liegt; Vorrang nach dem Lot, vor der Bezugslinie. Beide verknüpfen nichts, gerade Wände geben keins von beiden, Alt und der Schalter „Fang“ heben beide auf; mit Shift gelten sie wie die anderen Fangpunkte nur, wenn sie im Fangradius auf der eingerasteten Richtung liegen. Nicht gebaut ist der Fang des Zentrums, „sobald der Zeiger auf der Wand liegt“: Er würde jeden Punkt auf der Bezugslinie einer gebogenen Wand (T-Anschluss) und den Klick von *Messen* in ihren Körper verdrängen.
- **Benutzerursprung** (D5): Ein Klick setzt einen vorübergehenden Nullpunkt, z. B. an eine Hausecke; Koordinaten, Tracker und Eingaben beziehen sich darauf. „Zurücksetzen“ führt zum Projekt-Nullpunkt. Lokal, nicht im Projekt. **Gebaut** mit [#118](https://github.com/ghostcrawler24/Formwerk/issues/118): zwei Topbar-Aktionen des Grundrisses (bis M4L), **„Benutzerursprung setzen“** (id `set-user-origin`, mit Zustand `pressed`, solange der nächste Klick den Ursprung setzt; Hinweistext „Benutzerursprung klicken, Escape bricht ab.“) und **„Benutzerursprung zurücksetzen“** (id `reset-user-origin`, ohne gesetzten Ursprung `disabled`). Der Klick setzt den Punkt mit allen Fangarten, setzt sonst nichts (kein Wandpunkt, keine Auswahl); Escape bricht vor jedem anderen Schritt ab, ebenso ein Werkzeugwechsel, Rückgängig und Wiederholen. Der Ursprung gilt für die Sitzung und alle Grundriss-Tabs, ohne Drehung (Feld `userOrigin` im Zustand der Eingabehilfen `InputAids`, gehalten vom Workspace), geht nicht ans Backend und ist kein Undo-Schritt. Die Koordinaten der Statusleiste beziehen sich auf ihn. Im Viewport ist er die Vorschauform `{ kind: "userOrigin", point }` (zwei Pfeile von 24 px nach +x und +y, in jeder Werkzeug-Vorschau). Er ist selbst ein Fangpunkt: Fangart `userOrigin`, Hinweistext „Benutzerursprung“, Symbol ein Quadrat mit aufrechtem Kreuz, Vorrang direkt nach dem Endpunkt, verknüpft nichts.
- **Tracker** (D6): Das Eingabefeld am Zeiger aus M3.1 bekommt alle Felder wie in Archicad: **Länge, Winkel, Δx, Δy, X, Y**. Tab wechselt, jeder Wert ist tippbar und rechnet („3,2 + 0,3“). **Gebaut** mit [#119](https://github.com/ghostcrawler24/Formwerk/issues/119): Das Eingabefeld am Zeiger hat sechs Felder in drei Gruppen, je eine Zeile: polar **„Länge“**, **„Winkel“** (vom Ausgangspunkt), relativ **„Δx“**, **„Δy“** (vom Ausgangspunkt) und absolut **„X“**, **„Y“** (vom Benutzerursprung, ohne ihn vom Projekt-Nullpunkt); die Namen sind die `aria-label` der Felder (`.pointer-input input`). Es öffnet sich wie bisher mit Ziffer, `-`/`−` oder `(`, mit Ausgangspunkt in „Länge“, ohne (erster Punkt einer Wand) nur mit „X“ und „Y“ und der Taste in „X“; Enter setzt dann den Anfangspunkt („… Enter setzt den Anfangspunkt, Tab wechselt das Feld, Escape schließt das Feld.“). Tab und Shift+Tab gehen reihum durch die angebotenen Felder. Getippte Felder halten ihren Wert (`value`); nicht getippte sind leer und zeigen den Wert am gesetzten Punkt bzw. am Zeiger als Platzhalter (`placeholder`, z. B. „0.00“ am Benutzerursprung). Nicht getippte Werte kommen vom (gefangenen) Zeiger: nur Δx getippt → x aus dem Feld, y vom Zeiger; nur ein Winkel → Abstand vom Zeiger. Tippen in einer Gruppe leert die getippten Felder der anderen Gruppen. Jedes Feld rechnet; ist ein Wert keine Zahl („3 / 0“) oder die Länge 0, markiert Enter das Feld (`aria-invalid`) und setzt nichts, ohne getippten Wert das Feld mit dem Fokus. Escape schließt nur das Feld. Die Hinweistexte lauten jetzt „… Tab wechselt das Feld …“ statt „Tab wechselt zum Winkel“. Die Werte liefert die Zeichenhilfe (`DrawingAid.tracker`: `length`, `angle`, `dx`, `dy`, `x`, `y`).
- **Zauberstab** (D7): Mit einer Taste + Klick auf eine vorhandene Kontur (Linie, Polylinie, Bogen, Wandkante, Schraffur, Raum aus Wänden) erzeugt das aktive Werkzeug daraus ein Element, z. B. Wände entlang einer Polylinie oder eine Decke in einem Raum aus Wänden. Die **Leertaste** bleibt für *Ansicht verschieben* (M4); welche Taste es wird, ist offen.
- **Fangradius** (D8): in der Arbeitsumgebung einstellbar, Standard 10 px; gebaut mit [#117](https://github.com/ghostcrawler24/Formwerk/issues/117), siehe [Arbeitsumgebung](#einstellungen).
- **Gravitation** (B12): siehe [Geometriemethoden und Gravitation](../zeichenwerkzeuge/zeichenwerkzeuge-README.md#geometriemethoden-und-gravitation).

### Auswahl nach Archicad

- **Arbeiten im 3D** (E1, vorher „eigenes Vorhaben“ ohne Termin, siehe [M3.1](#m31-zeichnen-mit-rückmeldung)): Auswählen, Zeichnen und Bearbeiten **auch in der 3D-View**, wie in Archicad: Mausposition auf eine Arbeitsebene projiziert, 3D-Fangpunkte, Treffer auf Flächen, Kanten und Ecken, Hilfsebenen. Der Viewport meldet Treffer mit dem **Namen der Seite** (`left`, `top` …, siehe [Leitplanken](../archicad-funktionen.md#text-basiertes-speichern)); die UI entscheidet, was folgt. Voraussetzung für Oberflächen-Maler, Textur ausrichten und Push/Pull.
- **Auswahlrechteck** (E2): wie in Archicad wählt es **vollständig enthaltene** oder **auch berührte** Elemente; die Methode steht in der Infobox.
- **Markierungsbereich** (E3): ein Rechteck oder Polygon, das den Inhalt **für das Bearbeiten begrenzt** (verschieben, kopieren, ausschneiden nur darin) und im 3D **als Ausschnitt** dient; *einfach* gilt für das aktuelle Geschoss, *alle Geschosse* für alle. Lokal, nicht im Projekt.
- **Suchen & Auswählen** (E4): ein Panel, das nach **Kriterien** auswählt (Typ, Layer, Baustoff, Aufbau, Geschoss, Umbau-Status, Eigenschaft, Klassifizierung …), auch hinzufügen und abziehen. Kriterien lassen sich als **Kriterien-Set** im Projekt speichern (`cad/criteria.json`); dieselben Sets nutzen Override-Regeln und Listen. Ausgewertet wird im Project Kernel, nicht in der UI.
- **Alle gleichen auswählen** (E4): Rechtsklick am Bauteil, gleicher Typ, gleicher Aufbau oder gleicher Layer.
- **Überlagerte Elemente durchschalten** (E4): wie in Archicad wählt eine Taste bei übereinanderliegenden Elementen das nächste. In Archicad ist das Tab, das in Formwerk seit M3 zwischen Grundriss und *3D* wechselt; die Taste ist offen.
- **KI-Auswahl** (E4, zusätzlich zu Archicad): Im Chat „wähle alle Außenwände im EG“; die KI übersetzt das in Kriterien, der Kernel wertet sie aus, das Ergebnis ist eine normale Auswahl (kein Eintrag im Provenance Log, weil sich nichts ändert).

## Schnittstelle zum Backend

Das Template ist **nur für das Aussehen** maßgeblich. Die Schnittstelle zwischen UI und Kern ist `BackendClient` (siehe [Modularität](../software-architektur/software-architektur-README.md#modularität)), gebaut in M1 ([#27](https://github.com/ghostcrawler24/Formwerk/issues/27); im Code: [`app/README.md`](../../app/README.md#backendclient)). Die folgenden Objekte beschreiben nur, wie das Template selbst verdrahtet ist.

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
- **Fehlende Werkzeuge:** [Treppe](../zeichenwerkzeuge/treppe.md), [Dach](../zeichenwerkzeuge/dach.md), [Freiform](../zeichenwerkzeuge/freiform.md), [Objekt](../zeichenwerkzeuge/objekt.md) (`genericObject`) und alle [2D-Werkzeuge](../zeichenwerkzeuge/2d-annotationen.md). Alle gehören ins MVP. Umgekehrt hat das Template eine **Stütze** (`column`, Taste C), die seit 13.10.2026 nicht mehr im MVP ist (siehe [Stütze und Balken](../zeichenwerkzeuge/stuetze-balken.md)).
- **Fehlende Ansichten:** Nur 3D und Grundriss; Schnitt und Ansicht fehlen.
- **Gestaltung:** Das Template verstößt gegen einige [No-Gos](#gestaltung-was-vermeiden): Milchglas in den Flow-Overlays (`backdrop-filter: blur`), Radien bis 24 px (erlaubt sind höchstens 8 px, siehe [Eckradien](#eckradien)), mehrere weiche Schatten und mit `#0a84ff` das Standard-Blau von Apple als Akzent. Die Flow-Overlays werden angepasst (siehe [Flow Mode](#flow-mode)). Die Farben werden erst am Ende verbessert.
- **Anordnung:** Das Template hat ein rechtes Seitenpanel mit den Tabs Bauteile und KI-Chat, eine feste Werkzeugleiste links und einen einzigen Viewport. Die [Grundanordnung](#grundanordnung) vom 13.10.2026 hat dazu ein linkes Panel (Navigator, Git), Tabs und Split-Views in der Mitte, eine an 4 Seiten andockbare Werkzeugleiste und den Einstellungsdialog statt des Eigenschaften-Formulars.
- **Fehlende Oberflächen**, die Zielarchitektur und ADRs voraussetzen:
  - Working Changes, Git-Historie als Grafik, Branch-Vergleich, Merge mit Konfliktlösung, Push/Pull, GitHub Issues ([Git-Struktur](../git-struktur/git-struktur-README.md#umfang-im-mvp))
  - Hinweise und ihre Einstellung (einmal bestätigen oder ganz ausschalten, siehe [Fenster und Tür](../zeichenwerkzeuge/fenster-tuer.md))
  - Wahl des AI Interaction Mode und Prüfung von AI Change Sets: Hervorhebung im Viewport, **Alle annehmen** oder pro Eintrag ([Prüfen im Modell](../software-architektur/ki-aenderungsablauf.md#prüfen-im-modell))
  - Provenance
  - Navigator mit Views, Saved Views, Layouts und Plansets, Plan-Editor für Layouts mit Plankopf, „Neuer Index“, Export als PDF/DWG/DXF ([Views, Layouts und Plansets](../plaene/plaene-README.md))
  - Node-Editor und Node-Ansicht eines Bauteils ([Node-Flow](../node-flow/node-flow-README.md))
  - Layer, Baustoffe, Oberflächen, Schraffur-Muster, Aufbauten ([CAD-Attribute](../zeichenwerkzeuge/cad-attribute.md))
  - Einheiten pro Projekt und die Bemaßungseinheit pro View ([Einheiten](../zeichenwerkzeuge/cad-attribute.md#einheiten))
  - Import-Dialog für DWG, DXF, IFC und OBJ mit dem Vorschlag Freiform oder Objekt, den der Nutzer ändern kann ([Import](../text-basiertes-speichern/text-basiertes-speichern-README.md#import)), und ein Export-Dialog für dieselben Formate ([Rendering und Export](../software-architektur/rendering-export.md#drei-ebenen-für-den-export))
  - Nach dem MVP: Routinen-Editor ([Routinen](../routinen/routinen-README.md))
- **Technik:** Das Template ist reines HTML/JS; Ziel ist React + TypeScript in Tauri. Die Funktionsreferenz `formwerk-flow.html`, auf die das Template verweist, liegt nicht in diesem Repo.

Quellen: [`Refernez/formwerk-ui.html`](../Refernez/formwerk-ui.html) · Frontend-Oberflächen laut Zielarchitektur: [`target-application-architecture-proposal.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/software-architecture/target-application-architecture-proposal.md)
