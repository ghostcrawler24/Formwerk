# Wand (`wall`)

**Rolle:** Block · **Priorität:** 1 · **Stand:** Gerade Wand gebaut in M1 (Wandwerkzeug im Grundriss, siehe [Neue Wand](#neue-wand)); Bezugsseite links, rechts, Mitte gebaut in M2 ([#49](https://github.com/ghostcrawler24/Formwerk/issues/49)), Bezugslinie anzeigen und Bezugsseite umschalten ([#56](https://github.com/ghostcrawler24/Formwerk/issues/56)); gebogene Wand gebaut in M3 ([#68](https://github.com/ghostcrawler24/Formwerk/issues/68), siehe [Gebogene Wand](#gebogene-wand)); Bezugsseite Schicht und frei, Aufbau, schräge Wände beschlossen, nicht gebaut

- **Achse:** zwei Punkte, gerade dazwischen oder seit M3 auf einem Kreisbogen (`placement.arcAngle`, siehe [Gebogene Wand](#gebogene-wand)). Eine Polylinien-Wand (Polywand) besteht aus mehreren Wänden, die direkt miteinander verknüpft sind.
  - **Gebogene Wände** sind im MVP (beschlossen am 13.10.2026, bisher „später“). ADR [0064](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0064-mvp-walls-use-straight-segment-axes.md) (nur gerade Achsen) wird angepasst.
  - **Schräge Wände** sind im MVP (beschlossen am 13.10.2026), wie in ArchiCAD.
- **Höhe** und **Dicke**. Die Dicke kommt entweder direkt aus `thickness` (einfache Wand, optional mit einem [Baustoff](cad-attribute.md#baustoff) über `materialRef`) oder aus `assemblyRef` (mehrschichtiger Aufbau) – genau eins von beiden, das prüft der Kernel.
- **Prüfung im Kernel** (seit M1, damit Kernel und Geometry Engine dieselben Wände annehmen): `placement.axis` besteht aus genau zwei Punkten mit je drei endlichen Zahlen, hat im Grundriss eine Länge größer null, und beide Endpunkte liegen exakt gleich hoch; `parameters.height` ist vorhanden und größer null. Sonst ist die Wand ein Validation Error. Die Achse bleibt auch beim Bogen genau zwei Punkte; seit M3 ist `placement.arcAngle`, falls vorhanden, eine Zahl mit Betrag kleiner 360 („wall wall-001 placement.arcAngle must be a number of degrees greater than -360 and less than 360“). Die Einschränkung auf gleich hohe Endpunkte bleibt, auch mit der Neigung. Mindest- und Höchstmaße prüft nur die Engine.
- **Bezugsseite** `parameters.referenceSide`: Sie legt fest, wohin die Dicke von der Achse aus wächst, gesehen vom Anfangs- zum Endpunkt der Achse. Die Achse ist die Bezugslinie.
  - `left` / `right` / `center`: Achse an der linken Kante (die Wand liegt rechts der Achse), an der rechten Kante (die Wand liegt links) oder in der Mitte (je die halbe Dicke zu beiden Seiten). Fehlt `referenceSide`, gilt `center`. Die Mitte heißt bei Wand und Decke einheitlich `center` (beschlossen am 12.10.2026); ADR 0068 schreibt noch `centered`.
  - **Stand (seit M2, [#49](https://github.com/ghostcrawler24/Formwerk/issues/49)):** Der Kernel prüft den Wert: Jeder andere, auch das alte `centered`, ist ein Validation Error („wall wall-001 parameters.referenceSide must be left, right or center“). Eine Wand mit einem solchen Wert bekommt keine typisierten Wandparameter und erscheint nicht in der Szene, wie jede Wand ohne lesbare Werte: Der Kernel legt eine Wand nur auf eine Weise aus und rät keine Bezugsseite ([ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md#typisierte-wandparameter)); der Validation Error steht im Panel *Prüfung*. Die typisierten Wandparameter tragen die Bezugsseite ([ADR 0004](../../docs/adr/0004-typisierte-wandparameter-vom-kernel.md)), die Geometry Engine zeichnet den Körper auf die richtige Seite, Hüllquader von Wand, Fenster und Tür folgen ihr. Ändert sich nur die Bezugsseite, ändert sich der Cache-Key, und die Wand geht neu an die Engine.
  - **Bezugslinie anzeigen** (seit M2, [#56](https://github.com/ghostcrawler24/Formwerk/issues/56)): Bei ausgewählten Wänden zeigt der Grundriss die Bezugslinie (die Achse) und ihre beiden Endpunkte als anfassbare Punkte in `--accent` (siehe [Viewport](../software-architektur/rendering-export.md#viewport-als-abgeschlossene-komponente)).
  - **Bezugsseite umschalten** (seit M2, [#56](https://github.com/ghostcrawler24/Formwerk/issues/56)): Die Aktion *Bezugsseite* des aktiven Grundrisses (nur mit ausgewählten Wänden, sonst ausgegraut, siehe [Bearbeiten](../ui/ui-README.md#bearbeiten)) gibt jeder ausgewählten Wand die nächste Bezugsseite: `left` → `center` → `right` → `left`. Der Wandkörper bleibt liegen: Die Achse springt quer zu sich auf die neue Bezugslinie, um die halbe Dicke (von und nach `center`) oder die ganze (zwischen `left` und `right`), auf 1e-9 m gerundet; z und alle anderen Felder bleiben. Gehostete Fenster und Türen liegen entlang der Achse und bleiben ohne Änderung ihrer Dateien an ihrer Stelle im Körper. Eine Verknüpfung einer umgeschalteten Wand bleibt nur, wenn die verknüpften Enden danach weiter zusammenfallen (z. B. zwei Wände in einer Flucht, die zusammen umgeschaltet werden); sonst löst sie sich in derselben Änderung in beiden Wänden. Kernel: Änderungsart `SwitchReferenceSides(Wand-IDs)`; keine ID, eine unbekannte, eine, die keine Wand ist, eine Wand ohne lesbare Parameter oder mit Achse der Länge null ist eine ungültige Änderung. Orchestrator: ein Undo-Schritt „Bezugsseite ändern“ für alle; blockiert: „Die Bezugsseite wurde nicht geändert: …“.
  - **Schicht** (neu, 12.10.2026): Die Achse liegt am **Übergang zwischen zwei Schichten** des Aufbaus, z. B. zwischen Tragwerk und Dämmung.
  - **Frei** (neu, 12.10.2026): Die Achse liegt an einer **frei eingegebenen Stelle innerhalb der Gesamtdicke** der Wand, als Zahlenwert, z. B. 0.10 m von der linken Kante.
  - ADR [0068](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0068-mvp-walls-require-reference-side.md) und der Prototyp kennen nur die drei Werte oben; der ADR wird angepasst.
- **Geschoss:** `baseStorey` ist Pflicht, `topStorey` optional, jeweils mit Versatz. Mit `topStorey` wächst die Wand mit, wenn sich die Geschosshöhe ändert.
- **Ecken und Anschlüsse** (beschlossen am 14.10.2026): Wände werden **nicht automatisch** verknüpft, sondern nach der [Verknüpfung](zeichenwerkzeuge-README.md#verknüpfung), die für alle Werkzeuge gilt: Eine Polywand ist direkt verknüpft, eine einzeln gezeichnete Wand wird verknüpft, wenn man nahe an die Ecke kommt, Wegziehen oder Verkürzen löst die Verknüpfung. Dazu gibt es einen Knopf **„Ecken zusammenfügen“**.
  - Verknüpfte Ecken (L, T, X) werden sauber verschnitten. Bei mehrschichtigen Wänden entscheidet die **Verschneidungspriorität der Baustoffe**, welche Schicht durchläuft (siehe [Baustoff](cad-attribute.md#baustoff)).
  - ADR [0065](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0065-mvp-wall-joins-are-derived-from-geometry.md) (Anschlüsse nur aus der Geometrie abgeleitet) wird angepasst: Gespeichert wird jetzt, **welche** Wände verknüpft sind. Die Form der Ecke wird weiterhin berechnet.
  - **Stand:** Gespeicherte Verknüpfung, Prüfung, Einrasten beim Zeichnen, Lösen beim Verschieben und Pflege beim Löschen gebaut in M2 ([#51](https://github.com/ghostcrawler24/Formwerk/issues/51)), „Ecken zusammenfügen“ ebenfalls ([#55](https://github.com/ghostcrawler24/Formwerk/issues/55)); bei [Ecke verschieben](#ecke-verschieben) ([#52](https://github.com/ghostcrawler24/Formwerk/issues/52)) wandern die verknüpften Enden mit, die Verknüpfung bleibt, und das Ziel rastet an einem Wandende ein und verknüpft sich dort ([#54](https://github.com/ghostcrawler24/Formwerk/issues/54)). Die saubere Verschneidung kommt mit M3. Bis dahin überlappen sich die Körper verknüpfter Wände an der Ecke wie zuvor.
  - **„Ecken zusammenfügen“** (Änderung `JoinCorners`, Eingabe: genau zwei Wand-IDs): Der Kernel schneidet die Achsen beider Wände im Grundriss (als Geraden, also auch über ihre Enden hinaus) und setzt bei jeder Wand das Ende, das dem Schnittpunkt näher liegt (bei gleichem Abstand das Ende `end`), auf den Schnittpunkt, auf 1e-9 m gerundet; die Wand wird so verlängert oder gekürzt, x und y ändern sich nur an diesem Ende, z und alle anderen Felder bleiben. Dort verknüpft er beide Enden (in beiden Dateien). War ein verschobenes Ende schon mit einer anderen Wand verknüpft, löst sich diese Verknüpfung in beiden Dateien, denn das Ende ist weggezogen; ein Ende, das schon im Schnittpunkt liegt, behält seine Verknüpfungen. Das Ergebnis nennt die beiden Wände in der Reihenfolge der Eingabe, dann die Partner, deren Verknüpfung sich löst; eine Datei, die gleich bliebe, fehlt, sodass zwei schon zusammengefügte Wände keine Datei ändern und kein Undo-Schritt sind. Mehr oder weniger als zwei IDs, zweimal dieselbe, eine ID, die keine Wand mit Achse ist, und parallele Achsen (Sinus des Winkels höchstens 1e-9) sind eine ungültige Änderung („invalid change: the axes of wall-001 and wall-002 are parallel and have no corner“), und nichts wird geschrieben. Ergibt sich eine Wand ohne Länge oder ein Fenster bzw. eine Tür, die nicht mehr in die gekürzte Wand passt (`centerDistanceAlongHost` zählt weiter vom Anfangspunkt), blockiert die Prüfung, und keine Datei ändert sich. Rückgängig stellt beide Dateien (und die der Partner) byte-genau her. Im Orchestrator heißt der Undo-Schritt „Ecken zusammenfügen“, blockiert lautet die Meldung „Die Ecken wurden nicht zusammengefügt: …“. In der App: siehe [Bearbeiten](../ui/ui-README.md#bearbeiten-auswählen-verschieben-löschen-undoredo).
  - **Feldnamen:** Die Wand speichert ihre Verknüpfungen in `references.connections`, je Ende ihrer Achse (`start`, `end`) eine Liste der Wandenden, mit denen es verknüpft ist, jedes als `wallRef` (ID der Wand) und `end` (`start` oder `end`). Jede Verknüpfung steht in beiden Wänden. Ein Ende ohne Verknüpfung hat keine Liste, eine Wand ohne Verknüpfung kein `connections`; neue Einträge kommen ans Ende der Liste. Eine Ecke aus drei Wänden hat drei Verknüpfungen, je eine zwischen zwei Enden.

    ```json
    "references": {
      "baseStorey": "storey-ground",
      "connections": {
        "end": [{ "wallRef": "wall-002", "end": "start" }]
      }
    }
    ```

  - **Prüfung im Kernel** (je ein Validation Error, in dieser Reihenfolge je Eintrag): `connections` ist kein Objekt aus den Listen `start` und `end` mit Einträgen aus `wallRef` und `end` („… references.connections must list, under start and end, wall ends with a wallRef and an end of start or end“); ein Ende ist mit sich selbst verknüpft; `wallRef` nennt keine Wand des Projekts („wall wall-001 is connected at its start to missing wall wall-009“); die Partnerwand hat die Verknüpfung nicht zurück („… which is not connected back“); die verknüpften Enden fallen im Grundriss nicht zusammen, mit einer Toleranz von 1e-9 m („… but they do not meet in plan“, nur einmal gemeldet, von der Wand, deren Ende nach ID und Ende zuerst kommt). z zählt dabei nicht.
- **Verschneidungswerkzeug** (beschlossen am 13.10.2026): Wie in ArchiCAD lassen sich Wände an Elementen abschneiden, z. B. eine Giebelwand an der Unterseite einer [Dachfläche](dach.md).
- **Node-Ansicht:** Soll eine einzelne Schicht, z. B. die Fassade, geometrisch oder optisch ganz anders aussehen, ergänzt man sie in der [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils) dieser Wand statt in den Werkzeug-Einstellungen. Alle Parameter: [Nodes der Werkzeuge](../node-flow/werkzeug-nodes.md#wand).
- **Nicht gespeichert, sondern berechnet:** die Form der Ecken und Anschlüsse sowie die Löcher für Fenster und Türen.

```json
{
  "id": "wall-001", "recordSchemaVersion": 1,
  "type": "wall", "role": "block", "name": "Reference Wall",
  "references": { "baseStorey": "storey-ground" },
  "placement": { "coordinateFrame": "project", "axis": [[0, 0, 0], [4, 0, 0]] },
  "parameters": { "height": 2.8, "thickness": 0.24 }
}
```

## Neue Wand

Seit M1 legt der Project Kernel eine Wand mit der Änderung **„Wand anlegen“** an (`apply_change`, siehe [Project Kernel](../software-architektur/project-kernel.md#was-der-code-noch-nicht-kann)). Eingabe sind Base Storey (ID), Start- und Endpunkt im Grundriss (x, y in m), Dicke und Höhe, seit M2 ([#51](https://github.com/ghostcrawler24/Formwerk/issues/51)) optional je Ende die Wandenden, mit denen die neue Wand verknüpft wird (`connections`, siehe *Ecken und Anschlüsse* oben). Der Kernel

- vergibt die ID `wall-NNN` (mindestens dreistellig): eins mehr als das Maximum aus dem Zähler `wall` in `id-counters.json` und der höchsten vorhandenen Nummer. Lücken füllt er nicht, und die ID einer gelöschten Wand kommt nie wieder: Gibt es `wall-007`, kommt `wall-008`, auch wenn `wall-002` fehlt; steht der Zähler auf 9, kommt `wall-010` (siehe [Wie IDs vergeben werden](../text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden));
- setzt z beider Achspunkte auf die Höhenlage (`elevation`) des Base Storey; was ein Versatz bedeutet, legt M3 fest;
- schreibt `objects/wall-NNN/object.json` mit `id`, `recordSchemaVersion` 1, `type` `wall`, `role` `block`, `name` „Wand“, seit M3 `layerRef` (der Layer „Wand“, sonst der erste Layer, [#63](https://github.com/ghostcrawler24/Formwerk/issues/63)), `references.baseStorey`, `placement` (`coordinateFrame` `project`, `axis`) und `parameters` (`height`, `thickness`, seit M2 `referenceSide` `center`). Das Format ist dasselbe wie bei einem [neuen Projekt](../text-basiertes-speichern/ordnerstruktur.md#neues-projekt);
- schreibt jede Verknüpfung in `references.connections` der neuen Wand und in derselben Änderung in die Partnerwand (Format wie beim Verschieben: Felder und ihre Reihenfolge bleiben). Fällt ein Ende der neuen Wand nicht mit seinem Partner zusammen oder ist der Partner keine Wand, ist die Wand blockiert (Validation Error, siehe Prüfung oben), und keine Datei ändert sich. Blockiert, nicht ungültig, wie es Ticket [#51](https://github.com/ghostcrawler24/Formwerk/issues/51) noch vorsah: Seit dem Nachtrag zu M2 ([#36](https://github.com/ghostcrawler24/Formwerk/issues/36)) ist jede Verknüpfung, deren Enden nicht zusammenfallen, ein Validation Error, gleich durch welche Änderung, und „Wand anlegen“ macht keine Ausnahme;
- schreibt seit M2 in derselben Änderung `id-counters.json` mit dem Zähler `wall` auf NNN; fehlt die Datei, legt er sie an. Alle Dateien kommen ganz oder gar nicht an: Lässt sich eine nicht schreiben, fehlen danach auch die anderen, und der Fehler nennt den Pfad. Das Ergebnis der Änderung nennt die Dateien mit ihrem Inhalt vorher (bei einer neuen Datei keiner) und nachher: die neue Wand, die Partnerwände, `id-counters.json`;
- prüft vorher das Projekt mit der neuen Wand im Speicher. Ergibt das einen Validation Error, etwa bei einer Wand ohne Länge oder auf einem unbekannten Storey, ist die Änderung **blockiert**, und keine Datei ändert sich. Ein Projekt, das schon einen Fehler hat, nimmt deshalb erst eine Wand an, wenn der Fehler behoben ist. Warnungen blockieren nicht.

Eine 4 m lange Wand auf dem Erdgeschoss eines neuen Projekts, Dicke 0.24 m, Höhe 2.80 m:

```json
{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        4.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "referenceSide": "center"
  }
}
```

Im offenen Projekt legt der Application Orchestrator die Wand an (`create_wall`, [#24](https://github.com/ghostcrawler24/Formwerk/issues/24)): Er gibt die Eingabe an „Änderung anwenden“ weiter, lädt das Projekt danach über den Kernel neu und gibt den neuen Projektzustand zurück (Name, Storeys, Diagnosen, Geometrie-Hinweise und die Szene jedes Storeys). Die neue Wand steht darin in der Szene ihres Base Storey; nur sie geht an die Geometrie-Engine, die übrigen Meshes hält der Orchestrator im Speicher ([#26](https://github.com/ghostcrawler24/Formwerk/issues/26)). Eine blockierte Wand ist ein Ergebnis „blockiert“, kein Fehler: Es enthält den Prüfbericht und eine Meldung für die UI mit den Validation Errors des Kernels, etwa „Die Wand wurde nicht angelegt: wall wall-001 placement.axis must have a length greater than zero in plan.“, und der Projektzustand bleibt unverändert. Ohne offenes Projekt meldet der Orchestrator „Es ist kein Projekt geöffnet.“

In der App zeichnet man die Wand mit dem **Wandwerkzeug** im Grundriss ([#31](https://github.com/ghostcrawler24/Formwerk/issues/31)): Knopf „Wand“ in der Topbar oder Taste **W**, dann zwei Klicks für Anfangs- und Endpunkt, auf Millimeter gerundet; dazwischen zeigt eine Vorschaulinie die Achse, **Escape** bricht ab. Liegt ein Klick oder der Zeiger höchstens 10 px (auf dem Bildschirm) neben einem Wandende des Storeys, rastet der Punkt genau auf dieses Ende ein (Fangen, seit [#51](https://github.com/ghostcrawler24/Formwerk/issues/51)); die Vorschaulinie beginnt oder endet dann dort, und „Wand anlegen“ verknüpft die neue Wand mit diesem Ende und mit den Enden, die schon mit ihm verknüpft sind. Von mehreren Enden im Fangradius gewinnt das nächste. Dicke 0.24 m und Höhe 2.80 m sind in M1 fest; M3 nimmt sie aus den Werkzeug-Voreinstellungen. Eine blockierte Wand erscheint als kurze Meldung mit dem Text des Kernels. Im Code: *Viewport* in [`app/README.md`](../../app/README.md#viewport).

## Wand verschieben

Seit M2 verschiebt der Project Kernel Wände mit der Änderung **„Verschieben“** (`MoveObjects`, [#42](https://github.com/ghostcrawler24/Formwerk/issues/42)). Eingabe sind die IDs von 3D Objects (mindestens eine) und ein Versatz `[dx, dy]` in Metern im Grundriss. Der Kernel

- addiert den Versatz auf x und y jedes Achspunkts; z bleibt, die Wand bleibt also auf ihrem Storey. Das Ergebnis rundet er auf 1e-9 m, damit Reste der Fließkommarechnung wie `0.30000000000000004` nicht in die Datei kommen: 0.1 um 0.2 verschoben steht als `0.3` da;
- schreibt nur die `object.json` der verschobenen Wände um. Felder, die er nicht kennt, und die Reihenfolge der Felder bleiben; das Format ist danach seines, wie bei einer neuen Wand. Er vergibt keine ID, `id-counters.json` bleibt;
- lässt gehostete Fenster und Türen mitwandern, ohne ihre Datei zu ändern: Sie liegen im Bezugssystem ihrer Wand (`coordinateFrame` `host`). Steht ein Fenster mit seiner Wand in der Liste, fällt es heraus;
- verschiebt nur Bauteile mit `coordinateFrame` `project` und `axis`, in M2 also Wände. Ein Fenster oder eine Tür allein (einzeln verschieben kommt mit M5), ein Bauteil ohne Achse (Decke, `genericObject`), eine unbekannte ID und eine leere Liste sind eine ungültige Änderung: ein Fehler, der die ID nennt, etwa „invalid change: wall-009 is no 3D Object of the project“, und nichts wird geschrieben;
- löst die Verknüpfung einer verschobenen Wand mit jeder Wand, die nicht mitverschoben wird, in beiden Dateien und in derselben Änderung ([#51](https://github.com/ghostcrawler24/Formwerk/issues/51)); die Datei des Partners schreibt er dafür mit um. Werden beide verknüpften Wände verschoben, bleibt die Verknüpfung. Das Ergebnis nennt erst die verschobenen Wände, dann die Partner;
- prüft wie beim Anlegen vorher den neuen Stand im Speicher; ergibt er einen Validation Error, ist die Änderung blockiert, und keine Datei ändert sich.

Im offenen Projekt verschiebt der Application Orchestrator (`move_objects`) auf demselben Weg wie „Wand anlegen“: Eine angenommene Verschiebung ist der Undo-Schritt „Verschieben“, danach lädt er neu, und nur die verschobenen Wände gehen neu an die Geometrie-Engine. Eine blockierte meldet „Die Bauteile wurden nicht verschoben: …“ mit den Validation Errors des Kernels.

In der App wählt man die Wände aus und klickt auf den Körper einer von ihnen (eine Längskante zählt als Körper): Wie in ArchiCAD beginnt damit direkt das Verschieben, eine Pet Palette gibt es seit [#58](https://github.com/ghostcrawler24/Formwerk/issues/58) nicht mehr, und seit [#50](https://github.com/ghostcrawler24/Formwerk/issues/50) weder die Taste **G** noch einen Knopf in der Topbar. Wie *Ziehen* in ArchiCAD ist dieser Klick der Bezugspunkt und der nächste Klick der Zielpunkt, beide auf Millimeter gerundet; dazwischen zeigt die Vorschau eine Linie vom Bezugspunkt zum Zeiger und die Umrisse der Auswahl am Versatz. Ein Zielpunkt auf dem Bezugspunkt verschiebt nichts und ist kein Undo-Schritt. **Escape**, Rückgängig und ein Tabwechsel brechen ab; die Auswahl bleibt, auch nach dem Verschieben. Blockiert und Fehler erscheinen als kurze Meldung. Siehe [Bearbeiten](../ui/ui-README.md#bearbeiten-auswählen-verschieben-löschen-undoredo).

## Ecke verschieben

**Stand:** Gebaut in M2 ([#52](https://github.com/ghostcrawler24/Formwerk/issues/52)); verknüpfte Ecken wandern mit, und das Ziel rastet ein, seit [#54](https://github.com/ghostcrawler24/Formwerk/issues/54).

Wie *Strecken* in ArchiCAD bewegt die Änderung **„Ecke verschieben“** (`MoveCorner`) ein Ende der Achse einer Wand. Eingabe sind das Wandende (`corner`: `wallId` und `end`, `start` oder `end`, wie in einer Verknüpfung), der Zielpunkt `target` `[x, y]` in Metern im Grundriss und optional die Wandenden am Ziel, mit denen die Ecke verknüpft wird (`connections`, eine Liste wie in einer Verknüpfung, `{ wallId, end }`; fehlt sie, keine). Der Kernel

- setzt x und y des gewählten Achspunkts auf den Zielpunkt, auf 1e-9 m gerundet; z und der andere Achspunkt bleiben. Er schreibt nur die `object.json` der Wand (und der Wände, die mitwandern oder am Ziel verknüpft werden) um, Felder, die er nicht kennt, und ihre Reihenfolge bleiben, wie beim Verschieben. Er vergibt keine ID;
- lässt gehostete Fenster und Türen unverändert: Sie liegen im Bezugssystem der Wand und behalten ihren Abstand ab dem Anfangspunkt der Achse. Wandert also der Anfangspunkt, wandern sie mit, wandert der Endpunkt, bleiben sie liegen;
- prüft den neuen Stand wie bei jeder Änderung: Eine Wand mit Länge null im Grundriss und eine Öffnung, die nicht mehr in die Wand passt („window opening window-001 extends beyond host wall length …“), sind Validation Errors, die Änderung ist blockiert, und keine Datei ändert sich;
- lässt die verknüpften Enden mitwandern ([#54](https://github.com/ghostcrawler24/Formwerk/issues/54)): Jedes Wandende, das mit dem bewegten Ende verknüpft ist, direkt oder über ein anderes verknüpftes Ende, geht in derselben Änderung auf denselben Zielpunkt, mit denselben Regeln (nur x und y dieses Achspunkts, Öffnungen behalten ihren Abstand ab Wandanfang, Länge null und eine Öffnung, die nicht mehr passt, blockieren). Die Verknüpfung bleibt, weil die Enden weiter zusammenfallen. Das Ergebnis nennt erst die Wand, dann die mitwandernden Wände. Die Verknüpfungen der anderen Enden bleiben;
- verknüpft am Ziel jedes bewegte Ende (das gewählte und die mitwandernden) mit jedem Wandende aus `connections`, in beiden Wänden und in derselben Änderung; ein Ende, das selbst mitwandert, wird übergangen, und eine schon bestehende Verknüpfung bleibt einfach. Liegt ein Ende aus `connections` nicht auf dem Zielpunkt (1e-9 m), blockiert die Prüfung („wall wall-001 is connected at its end to the start of wall wall-002, but they do not meet in plan“), wie bei „Wand anlegen“. Die UI schickt das Ende, auf das der Zeiger eingerastet ist, und die Enden, die schon mit ihm verknüpft sind;
- ändert keine Datei, wenn der Zielpunkt genau auf dem alten Ende liegt und keine neue Verknüpfung dazukommt; dann bleibt alles, wie es ist, und es gibt keinen Undo-Schritt;
- macht aus einer unbekannten ID oder einem Bauteil, das keine Wand ist, eine ungültige Änderung, etwa „invalid change: window-001 is no wall of the project“.

Rückgängig bringt jede geänderte Datei byte-genau zurück, auch die der mitgewanderten und der am Ziel verknüpften Wände. Im offenen Projekt verschiebt der Application Orchestrator (`move_corner`) auf demselben Weg wie „Verschieben“: Eine angenommene Änderung ist der Undo-Schritt „Ecke verschieben“, nur die geänderten Wände gehen neu an die Geometrie-Engine, eine blockierte meldet „Die Ecke wurde nicht verschoben: …“.

In der App wählt man die Wand aus und klickt auf ein Ende ihrer Achse (Fangradius 6 px): Das startet *Ecke verschieben* direkt, ohne Pet Palette ([#58](https://github.com/ghostcrawler24/Formwerk/issues/58)). Der nächste Klick ist das neue Ende, auf Millimeter gerundet; dazwischen zeigt die Vorschau den Grundriss der Wand mit dem neuen Ende, mit ihrer Dicke und Bezugsseite, und ebenso jede verknüpfte Wand, deren Ende mitwandert. Wie beim Zeichnen rastet der Zeiger innerhalb von 10 px genau auf das nächste Wandende ein (Fangradius des Wandwerkzeugs, siehe [Neue Wand](#neue-wand)); die Ecke wird dann dort mit diesem Ende und den schon mit ihm verknüpften verknüpft, ihre bisherigen Partner wandern mit und bleiben verknüpft. Ein Klick auf das Ende selbst ändert nichts. **Escape**, Rückgängig und ein Tabwechsel brechen ab; die Auswahl bleibt.

## Wand teilen

**Stand:** Gebaut in M2 ([#59](https://github.com/ghostcrawler24/Formwerk/issues/59), Nachtrag 2 der Spec, [#36](https://github.com/ghostcrawler24/Formwerk/issues/36)).

Wie in ArchiCAD entsteht beim Anfassen der Bezugslinie (der Achse) ein neuer Punkt, und mit einer neuen Ecke dort wird aus der Wand zwei Wände. Die Änderung **„Wand teilen“** (`SplitWall`) bekommt die ID der Wand (`wallId`), den Teilungspunkt auf der Achse als Abstand vom Anfangspunkt im Grundriss (`distance`, in Metern), den Zielpunkt `target` `[x, y]`, an den der neue Punkt geht, und optional die Wandenden am Ziel, mit denen er verknüpft wird (`connections`, wie bei *Ecke verschieben*; fehlt sie, keine). Der Kernel

- lässt die Wand ihre ID behalten: Sie läuft vom Anfangspunkt zum Zielpunkt, nur x und y ihres Endpunkts ändern sich, auf 1e-9 m gerundet;
- legt eine neue Wand `wall-NNN` an (nächste Nummer über `id-counters.json`, wie bei *Wand anlegen*), die vom Zielpunkt zum alten Endpunkt läuft. Ihr Datensatz ist eine Kopie der Wand mit allen Feldern in ihrer Reihenfolge (Höhe, Dicke, Bezugsseite, Base Storey, `name`, Felder, die er nicht kennt), nur `id`, die Achse und die Verknüpfungen sind ihre eigenen; z bleibt das der Wand;
- verknüpft beide am neuen Punkt (Ende der Wand mit dem Anfang der neuen) und gibt die Verknüpfungen des alten Endes an das Ende der neuen Wand weiter, auch in den Dateien der Partner, die die neue Wand an derselben Stelle ihrer Liste nennen; die Partner selbst bleiben liegen. Die Verknüpfungen des Anfangs bleiben bei der Wand. Rastet das Ziel an einem Wandende ein, verknüpft er beide Wände auch mit diesem Ende und den schon mit ihm verknüpften (eine Verknüpfung, deren Enden nicht zusammenfallen, blockiert wie bei *Ecke verschieben*);
- legt gehostete Fenster und Türen in die Hälfte, in der ihre Mitte liegt: Liegt `centerDistanceAlongHost` vor dem Teilungspunkt, bleibt die Öffnung unverändert in der Wand; liegt sie auf ihm oder dahinter, nennt `references.hostRef` die neue Wand, `centerDistanceAlongHost` zählt ab dem neuen Punkt (alter Abstand minus `distance`, auf 1e-9 m gerundet), und die Datei zieht unter demselben Namen in den Ordner der neuen Wand (`objects/wall-NNN/`), alle anderen Felder bleiben. Was in einer solchen Öffnung sitzt (über `references.hostRef`, in jeder Tiefe, etwa ein Flügel im Fenster), zieht unverändert mit in diesen Ordner, denn alle Subblöcke eines Blocks liegen flach in seinem Ordner. Passt eine Öffnung danach nicht mehr in ihre Hälfte (etwa ein Fenster über dem Teilungspunkt), blockiert die Prüfung („window opening window-001 extends beyond host wall length …“), und keine Datei ändert sich;
- macht aus einer unbekannten ID oder einem Bauteil, das keine Wand ist („invalid change: wall-009 is no wall of the project“), einem Teilungspunkt, der nicht echt zwischen den Enden liegt („… the split point of wall-001 must lie between the ends of its axis, more than 0 and less than 4 from its start, not 4.5“), und einem Ziel auf der Geraden durch die Achse, auch jenseits der Enden, mit 1e-9 m Toleranz (`COLLINEAR_TOLERANCE`) („… the target (2.5, 0) lies on the line of the axis of wall-001, so splitting it makes no new corner“) eine ungültige Änderung, und nichts wird geschrieben.

Das Ergebnis nennt die Wand, die neue Wand, die Partner, deren Verknüpfung übergeht oder die am Ziel verknüpft werden, die verschobenen Öffnungen am neuen Ort, ihre alten Dateien (gelöscht) und `id-counters.json`. Rückgängig stellt alle Dateien byte-genau her, die Öffnungen wieder im Ordner der Wand; nur der Zähler bleibt, sodass die neue ID nicht wiederkommt. Im offenen Projekt (`split_wall`) ist eine angenommene Teilung der Undo-Schritt „Wand teilen“, nur die beiden Wände gehen (neu) an die Geometrie-Engine, und blockiert meldet sie „Die Wand wurde nicht geteilt: …“.

In der App wählt man die Wand aus und klickt auf ihre Bezugslinie zwischen den Enden, in einem schmalen Streifen von ±3 px um die angezeigte Linie: bei Bezugsseite links und rechts liegt sie auf der Kante, bei Mitte im Körper; daneben ist der Körper, und ein Klick dort verschiebt (siehe [Wand verschieben](#wand-verschieben)), an den Enden (6 px) beginnt *Ecke verschieben*. Der Klick setzt dort den neuen Punkt, auf die Linie projiziert und auf Millimeter ab dem Anfangspunkt gerundet. Der nächste Klick ist seine neue Lage, auf Millimeter gerundet und wie bei *Ecke verschieben* innerhalb von 10 px auf ein Wandende eingerastet; dazwischen zeigt die Vorschau die beiden geknickten Hälften mit Dicke und Bezugsseite. Erst wenn der Ablauf vollständig ist und dabei eine neue Ecke entsteht, wird geteilt: Ein Ziel auf der Geraden der alten Linie, also im Streifen von ±3 px um sie auf dem Bildschirm, auch jenseits der Enden (etwa ein Klick zurück auf den neuen Punkt, dessen Millimeter bei einer schrägen Wand knapp neben der Linie liegen), **Escape**, Rückgängig und ein Tabwechsel ändern nichts und legen keinen Undo-Schritt an; die Auswahl bleibt.

## Einstellungen ändern

**Stand:** seit M3 ([#65](https://github.com/ghostcrawler24/Formwerk/issues/65)); „Dicke ändern“ (`ChangeThickness`, M2, [#53](https://github.com/ghostcrawler24/Formwerk/issues/53)) geht darin auf. *Kante versetzen* im Grundriss entfällt seit [#58](https://github.com/ghostcrawler24/Formwerk/issues/58): Ein Klick auf eine Längskante einer ausgewählten Wand verschiebt sie wie ein Klick auf ihren Körper (siehe [Wand verschieben](#wand-verschieben)). Die Dicke ändert man im [Einstellungsdialog](../ui/ui-README.md#einstellungsdialog).

**Parameterliste der Wand** (`parameter_list("wall")`, in dieser Reihenfolge; Längen in m):

| Schlüssel | Beschriftung | Gruppe | Art | Grenzen, Bedingung | im Record |
| --- | --- | --- | --- | --- | --- |
| `height` | Höhe | Geometrie | Länge | > 0 | `parameters.height` |
| `referenceSide` | Bezugsseite | Geometrie | Auswahl `left` (Links), `center` (Mitte), `right` (Rechts) | | `parameters.referenceSide`, fehlt = `center` |
| `arcAngle` | Bogenwinkel | Geometrie | Winkel | > −360 und < 360 | `placement.arcAngle`, fehlt = 0; 0 entfernt das Feld |
| `structure` | Dicke oder Aufbau | Aufbau | Auswahl `thickness` (Dicke), `assembly` (Aufbau) | | kein Feld: `assembly`, wenn `parameters.assemblyRef` da ist |
| `thickness` | Dicke | Aufbau | Länge | > 0; nur bei `structure` = `thickness` | `parameters.thickness` |
| `materialRef` | Baustoff | Aufbau | Verweis auf einen Baustoff, darf leer sein | nur bei `structure` = `thickness` | `parameters.materialRef` |
| `assemblyRef` | Aufbau | Aufbau | Verweis auf einen Aufbau | nur bei `structure` = `assembly` | `parameters.assemblyRef` |
| `layerRef` | Layer | Darstellung | Verweis auf einen Layer | | `layerRef` (oben im Record) |

Die Gruppe Geschosse ist in diesem Ticket noch leer; Schicht- und freie Bezugsseite, Versatz, Top Storey und Neigung kommen mit ihren Tickets dazu, der Bogen kam mit [#68](https://github.com/ghostcrawler24/Formwerk/issues/68). `object_parameters(id)` liest die Werte einer Wand nach derselben Liste (fehlt ein Feld, ist der Wert leer).

Die Änderung **„Einstellungen ändern“** (`ChangeObjectParameters`) nimmt die IDs von Bauteilen (mindestens eins) und Paare aus Schlüssel und Wert (`null` = leer). Der Kernel setzt nur die genannten Parameter bei allen genannten Bauteilen; unbekannte Felder und ihre Reihenfolge bleiben, die Dateien gehosteter Fenster und Türen auch.

- **Bezugsseite:** Der Körper bleibt liegen; die Achse rückt quer auf die neue Bezugslinie, gerechnet mit der Dicke vor der Änderung, wie bei *Bezugsseite umschalten*, und Verknüpfungen, deren Enden danach nicht mehr zusammenfallen, lösen sich. Eine neue Dicke dagegen lässt die Achse liegen.
- **Dicke oder Aufbau:** `thickness` oder `structure` = `thickness` entfernt `parameters.assemblyRef`; `assemblyRef` oder `structure` = `assembly` entfernt `parameters.thickness` und `parameters.materialRef`. `structure` allein ohne die passende Dicke bzw. den Aufbau blockiert über die Prüfung „genau eins von `thickness` und `assemblyRef`“.
- **Blockiert** (Validation Error, keine Datei ändert sich): was die Liste erlaubt, das Projekt aber nicht, etwa eine Dicke oder Höhe ≤ 0 („wall wall-001 parameters.thickness must be greater than zero“) oder ein Layer, Baustoff oder Aufbau, den es nicht gibt.
- **Ungültige Änderung** (`InvalidChange`, nichts wird geprüft oder geschrieben): keine ID, eine unbekannte ID, ein Bauteil ohne Parameterliste, ein unbekannter Schlüssel („colour is no parameter of a wall“), ein Wert der falschen Art („height takes a number“), eine Auswahl außerhalb der Optionen („referenceSide takes one of left, center, right“), ein leerer Wert für ein Pflichtfeld („layerRef cannot be empty“) und ein Parameter, dessen Bedingung danach nicht gilt („materialRef does not apply to wall-002 with structure assembly“).

Rückgängig stellt alle Dateien byte-genau her. Im offenen Projekt (`change_object_parameters`) ist die Änderung ein Undo-Schritt „Einstellungen ändern“, nur die geänderten Wände gehen neu an die Geometrie-Engine, und blockiert meldet sie „Die Einstellungen wurden nicht geändert: …“.

## Gebogene Wand

Seit M3 ([#68](https://github.com/ghostcrawler24/Formwerk/issues/68)) kann eine Wand gebogen zwischen ihren beiden Endpunkten verlaufen. Gezeichnet wird sie gerade mit zwei Klicks; den Bogen stellt man im Einstellungsdialog ein (Feld *Bogenwinkel (°)* in der Gruppe Geometrie, siehe [Einstellungen ändern](#einstellungen-ändern)).

- **Feld:** `placement.arcAngle`, der Mittelpunktswinkel des Bogens in Grad, vorzeichenbehaftet: positiv wölbt sich der Bogen nach links, negativ nach rechts, gesehen vom Anfangs- zum Endpunkt der Achse. Fehlt das Feld oder ist es 0, ist die Wand gerade; der Betrag ist kleiner als 360, sonst ist die Wand ein Validation Error. Die Achse bleibt genau zwei Punkte, die Sehne des Bogens: Radius = Sehnenlänge / (2 · sin(|Winkel| / 2)), 180 ist ein Halbkreis, über 180 ein Bogen, der weiter als ein Halbkreis ausholt.
- **Bezugslinie** ist der Bogen selbst. Die Längsflächen und Schichtgrenzen sind konzentrische Bögen im Abstand, den die Bezugsseite vorgibt (außen in der Krümmung größerer Radius), die Wandenden radiale Strecken. Die Rechnung steht einmal im Kernel (`AxisArc` in `crates/project-kernel/src/axis_arc.rs`); `geometry` und die UI (`app/src/plan/WallPlan.ts`) rechnen gleich.
- **Kernel:** Die typisierten Wandparameter tragen `arc_angle`. Hüllquader und Mengen folgen dem Bogen: `length` ist die Bogenlänge der Achse, `grossSideArea` Bogenlänge × Höhe, `volume` die Fläche des Kreisringausschnitts × Höhe. Der Hüllquader umfasst die Endpunkte beider Längsflächen und die Stellen, an denen ein Bogen parallel zu x oder y läuft; ebenso der eines gehosteten Fensters oder einer Tür auf ihrem Stück des Bogens.
- **„Öffnung passt in die Wand“** misst `centerDistanceAlongHost` und die Breite entlang der Bezugslinie, beim Bogen auf der Bogenlänge. Ist die Länge nicht bestimmbar (Achse oder Bogenwinkel nicht lesbar), hat die Wand selbst einen Validation Error; die Prüfung wird also nie still übersprungen.
- **Geometrie:** Jede Schicht ist eine Extrusion eines Profils aus zwei exakten Bögen und zwei radialen Strecken; erst die Engine trianguliert (ADR 0006). Der Grundriss-Schnitt zerlegt die Bögen in Sehnen mit höchstens 1 mm Abstand.
- **Grundriss:** Szene (`SceneWall.arcAngle`), Hotspots und angezeigte Bezugslinie folgen dem Bogen: Ein Klick bis 3 px neben dem Bogen trifft die Bezugslinie, der Punkt liegt auf dem Bogen; ein Klick in die Sehne der Krümmung trifft die Wand nicht.
- **Bearbeiten:** *Verschieben* und *Ecke verschieben* ändern nur die Achspunkte und behalten `arcAngle`. *Bezugsseite umschalten* und eine neue Bezugsseite im Dialog rücken jedes Ende radial auf die neue Bezugslinie; der Winkel bleibt, die Wand liegt danach auf dem konzentrischen Bogen. *Wand teilen* und *Ecken zusammenfügen* mit einer gebogenen Wand sind in M3 eine ungültige Änderung („invalid change: splitting wall-001 comes later for arc walls“, „… joining the corner of wall-001 comes later for arc walls“).

## Wand löschen

Seit M2 löscht der Project Kernel Bauteile mit der Änderung **„Löschen“** (`DeleteObjects`, [#41](https://github.com/ghostcrawler24/Formwerk/issues/41)). Eingabe sind die IDs von 3D Objects, mindestens eine. Der Kernel

- löscht die genannten Bauteile und jedes 3D Object, dessen `references.hostRef` auf ein gelöschtes zeigt, wiederholt, bis nichts mehr dazukommt: mit der Wand also ihre Fenster und Türen, auch über mehrere Ebenen (siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung));
- löscht ihre Project Records. Der Ordner `objects/wall-NNN/` verschwindet, wenn er danach leer ist; liegen andere Dateien darin, bleiben sie samt Ordner;
- lässt Bemaßungen und View Overrides stehen, die sich auf eine gelöschte Wand beziehen; sie werden wie bisher als orphaned gewarnt;
- entfernt bei jeder Wand, die mit einer gelöschten verknüpft war, diese Verknüpfung, in derselben Änderung ([#51](https://github.com/ghostcrawler24/Formwerk/issues/51)); das Ergebnis nennt diese Dateien nach den gelöschten;
- hebt in derselben Änderung den Zähler eines Präfixes in `id-counters.json` auf die Nummer einer gelöschten ID, wenn er darunter liegt, etwa in einem Projekt aus M1 ohne die Datei; so kommt die ID nie wieder (siehe [Wie IDs vergeben werden](../text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden));
- prüft vorher den Stand ohne die Bauteile im Speicher. Ergibt er einen Validation Error, ist das Löschen **blockiert**, und keine Datei ändert sich. Eine unbekannte ID, eine leere Liste oder eine ID, die kein 3D Object ist, ist eine ungültige Änderung (`InvalidChange`, der Text nennt die ID); geschrieben wird nichts.

Rückgängig bringt jede gelöschte Datei byte-genau zurück, samt Ordner und mit ihrer alten ID; Wiederholen löscht sie wieder. Im offenen Projekt löscht der Application Orchestrator (`delete_objects`) auf demselben Weg wie „Wand anlegen“: Eine angenommene Löschung ist der Undo-Schritt „Löschen“, bei „blockiert“ lautet die Meldung „Die Bauteile wurden nicht gelöscht: …“. In der App löschen **Entf**, **Backspace** und die Aktion *Löschen* die Auswahl im Grundriss ohne Rückfrage (siehe [Bearbeiten](../ui/ui-README.md#bearbeiten-auswählen-verschieben-löschen-undoredo)).

## z folgt dem Storey

**Stand:** Gebaut in M2 ([#44](https://github.com/ghostcrawler24/Formwerk/issues/44))

Die Wand steht auf ihrem Base Storey (Storey Reference). Ändert sich dessen Höhenlage mit „Geschosse ändern“ um Δ, etwa weil darunter ein Storey eingefügt wurde, verschiebt der Project Kernel in derselben Änderung z beider Achspunkte um Δ, auf 1e-9 m gerundet; x, y und alle anderen Felder bleiben. Nur diese Wände gehen danach neu an die Geometrie-Engine. Rückgängig bringt `storeys.json` und jede verschobene Wand byte-genau zurück. Was eine Top Storey Reference und eine Höhe, die dem Storey folgt, bedeuten, legt M3 fest. Einen Storey, auf dem noch eine Wand steht, kann man nicht löschen (siehe [Geschosse ändern](../text-basiertes-speichern/ordnerstruktur.md#geschosse-ändern)).

## Offen

- **Beim Bauen festzulegen:** Werte für Bezugsseite Schicht und frei (M3), Neigung der Achse und Versatz. Der Bogen heißt seit #68 `placement.arcAngle` (siehe [Gebogene Wand](#gebogene-wand)). Die gespeicherte Verknüpfung heißt seit #51 `references.connections` (siehe *Ecken und Anschlüsse* oben); ob sie sich, wie beschlossen, als Option abschalten lässt und was pro Verknüpfung fest bleibt, ist noch offen.

Quellen: ADR [0062](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0062-mvp-walls-store-authoring-parameters-not-explicit-solids.md), [0064](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0064-mvp-walls-use-straight-segment-axes.md), [0065](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0065-mvp-wall-joins-are-derived-from-geometry.md), [0066](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0066-mvp-walls-support-direct-thickness-and-assembly-reference.md), [0067](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0067-direct-thickness-walls-can-reference-a-material.md), [0068](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0068-mvp-walls-require-reference-side.md), [0072](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0072-wall-opening-voids-are-derived-from-hosted-subblocks.md) · Beispiel: [`fixtures/minimal-valid-project`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/fixtures/minimal-valid-project/objects/wall-001/object.json)
