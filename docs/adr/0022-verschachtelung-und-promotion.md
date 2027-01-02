# Verschachtelung und Promotion

Jedes Bauteil darf **Host** sein, auch ein Subblock, beliebig tief. Allein `references.hostRef` legt die Kette fest; alle Dateien einer Kette liegen **flach im Ordner ihres obersten Blocks**. Ein Detail von Fenster oder Tür wird auf Wunsch **gefördert** (Promotion): Es wird ein Subblock der neuen Art `part` mit eigener ID und Datei, und seine Werte **ziehen dorthin um**. Vorgeschlagen im Spec von M7 ([#572](https://github.com/ghostcrawler24/Formwerk/issues/572)), freigegeben vom Nutzer am 29.12.2026 (CP1), Einzelheiten beim Schneiden der Tickets am 30.12.2026 festgelegt.

Mit [#637](https://github.com/ghostcrawler24/Formwerk/issues/637) gebaut sind die Regeln unter *Host-Kette*, *Ablage* (die Prüfung) und das Löschen über alle Ebenen, mit [#639](https://github.com/ghostcrawler24/Formwerk/issues/639) unter *Ablage* auch Umhängen, Teilen, Spiegeln, Kopien und der Ordner nach einem Merge, mit [#640](https://github.com/ghostcrawler24/Formwerk/issues/640) Cache-Key, Geschoss und Kriterien über die Kette, mit [#642](https://github.com/ghostcrawler24/Formwerk/issues/642) „In Block aufnehmen“ und „Aus Block lösen“, mit [#643](https://github.com/ghostcrawler24/Formwerk/issues/643) die Art `part` mit *Detail fördern* und *Detail zurücknehmen* im Kernel, mit [#644](https://github.com/ghostcrawler24/Formwerk/issues/644) Typen, Löschen, Spiegeln und Kopien mit gefördertem Detail, mit [#645](https://github.com/ghostcrawler24/Formwerk/issues/645) die Regeln unter *Merge*, mit [#649](https://github.com/ghostcrawler24/Formwerk/issues/649) die Host-Kette und beide Aktionen für die KI, mit [#646](https://github.com/ghostcrawler24/Formwerk/issues/646) das `part` in den Szenen (`SceneMesh.parts`): in 3D für sich wählbar, hervorgehoben und gefärbt, mit [#647](https://github.com/ghostcrawler24/Formwerk/issues/647) „Detail fördern“ und „Detail zurücknehmen“ in der App (Befehle, Topbar, Pet Palette, Kontextmenüs), mit [#650](https://github.com/ghostcrawler24/Formwerk/issues/650) beide Aktionen für die KI und das Kriterium `part`. Mit [#648](https://github.com/ghostcrawler24/Formwerk/issues/648) kamen Infobox und Einstellungsdialog eines `part` dazu. Damit ist alles gebaut, was hier entschieden ist.

## Regeln

### Host-Kette

- **Rolle:** Wand und Decke sind immer Block, Fenster und Tür immer Subblock. Freiform (`freeform`) und Objekt (`genericObject`) dürfen beides; welche Rolle ein Bauteil hat, sagt sein Feld `role`, nicht seine Art. `part` ist immer Subblock.
- **Host:** jedes Bauteil, Block oder Subblock. Eine Art darf mehr verlangen: Der Host von Fenster und Tür ist weiter eine Wand, der eines `part` das Bauteil, aus dem es gefördert wurde.
- **Schleife:** Führt `hostRef` von einem Bauteil über seine Hosts zu ihm zurück, ist das ein **Validation Error** (Code `hostCycle`) an jedem Bauteil der Schleife, gleich welcher Rolle; die Meldung nennt den Weg. Was nur an der Schleife hängt, bekommt keinen eigenen Fehler. Eine Schleife bringt keine andere Prüfung zum Stehen, und die Übersicht der KI zeigt auch ihre Bauteile, mit dem Fehler.
- **Ein Weg:** Den Weg zum obersten Block und den zu allem, was in einem Bauteil sitzt, geht im Kernel nur `host_chain.rs`, auch für den Orchestrator (`HostChain`). Ausnahme ist der Merge: Solange er entscheidet, gibt es noch keinen `ProjectSnapshot` des Ergebnisses, nur die Records beider Seiten; dort gehen `ancestors` und `descendants` in `merge/items.rs` dieselben Wege.
- **Freiform und Objekt im Block:** Als Subblock haben sie kein `baseStorey`; ihr Geschoss ist das des obersten Blocks, und beim Herauslösen bekommen sie es als eigenes. Den Layer behalten sie immer: Jedes 3D Object nennt seinen (`layerRef`), auch Fenster und Tür.
- **„In Block aufnehmen“ und „Aus Block lösen“** ändern Rolle, `hostRef`, Geschoss und Ordner in einem Schritt (`MoveIntoBlock`, im Kernel nur `block_move.rs`); was darin sitzt, geht mit. Der Host darf nicht das Bauteil selbst oder etwas in ihm sein. Ein Host auf einem gesperrten Layer nimmt nichts auf, und die KI setzt nichts in einen, der für sie gesperrt ist, obwohl sich seine Datei nicht ändert. Ebenso löst sie nichts aus einem heraus, der für sie gesperrt ist: Der Host verliert dabei Inhalt. Fehlt der oberste Block, lässt sich ein Bauteil nur in ein anderes aufnehmen, nicht herauslösen.
- **Block mit Host:** `role` `block` und `references.hostRef` widersprechen sich. Das ist ein **Validation Error** (Code `blockWithHost`); beide Aktionen beheben ihn.
- **Vom Host geerbt**, nie im `part` gespeichert: Layer, Geschoss, Umbau-Status, Sichtbarkeit. Ein AI-Lock des Hosts gilt auch für seine Details, weil sie ihn verändern.

### Ablage

- Die Datei eines Subblocks liegt auf jeder Ebene in `objects/<oberster Block>/<ID>.json`, nicht im Ordner seines direkten Hosts; die eines Blocks heißt `object.json` in seinem eigenen Ordner. Liegt sie woanders, ist das ein **Validation Error** (Code `subblockOutsideBlockFolder`), dessen Meldung den richtigen Pfad nennt.
- **Umhängen, Teilen, Spiegeln** nehmen die ganze Kette mit, in den Ordner des neuen Blocks. **Kopien** (Kopieren, Multiplizieren, Einfügen) nehmen sie mit neuen IDs mit. Beim Teilen einer Wand bleiben Subblocks ohne Lage beim Teil mit der alten ID. Den Ordner wechselt eine Kette im Kernel nur über `RecordEdits::move_into_folder_of` und `move_into_own_folder`, neue IDs bekommt sie nur über `copy_round`.
- **Merge und „Aus Branch übernehmen“:** Hat eine Seite das Fenster umgehängt und die andere etwas hineingesetzt, liegt danach alles im Ordner des neuen Blocks, gleich in welchem es auf seiner Seite lag. Hat eine Seite ein Bauteil aufgenommen oder gelöst, heißt seine Datei danach, wie es seine neue Rolle verlangt.
- **Cache-Key:** Der Schlüssel eines Subblocks enthält alle Hosts bis zum Block, der eines Hosts seine Nachfahren, soweit sie seine Form ändern. Ohne Verschachtelung bleibt jeder Schlüssel, wie er war. Ob eine Art die Form ihres Hosts ändert, sagt ihr Modul (`shapes_host`, [#640](https://github.com/ghostcrawler24/Formwerk/issues/640)).
- **Geschoss und Kriterien** ([#640](https://github.com/ghostcrawler24/Formwerk/issues/640)): Ein Subblock steht auf jeder Ebene auf dem Geschoss seines obersten Blocks (`HostChain::base_storey`). Das Kriterium `host` ist der direkte Host, `block` der oberste Block; ein Block ist sein eigener, `block is wall-001` trifft also die Wand und alles in ihr. Das Kriterium `part` ([#650](https://github.com/ghostcrawler24/Formwerk/issues/650)) ist der Name des geförderten Details, `part is frame` trifft alle geförderten Rahmen.

### Gefördertes Detail: `part`

- **Format:** `type` `part`, `role` `subblock`, `references.hostRef` auf das Fenster oder die Tür, `parameters.part` mit dem Namen des Details. Seine Werte stehen unter **demselben Pfad wie vorher im Host** (`parameters.frame.width`), so bleiben Feldtabelle, Prüfung, Baustoffe und Merge dieselben.
- **Was gefördert werden kann:**

| Detail (`parameters.part`) | Host | Feld unter `parameters` | Mesh-Gruppen |
| --- | --- | --- | --- |
| `frame` | Fenster | `frame` | `frame` (auch Eckpfosten), `mullion`, `transom`, `sash` |
| `glazing` | Fenster | `glazing` | `glass` |
| `sill-interior` | Fenster | `sillInterior` | `sill-interior` |
| `sill-exterior` | Fenster | `sillExterior` | `sill-exterior` |
| `door-frame` | Tür | `doorFrame` | `door-frame` |
| `leaf` | Tür | `leaf` | `leaf`, `leaf-glass` |

  Der Griff bleibt bei der Tür. Wandschichten folgen mit M11.
- **Werte:** Nur die eigenen Überschreibungen des Fensters ziehen um; ein Detail ohne eigene Werte hat ein leeres Objekt am Pfad. Danach gilt **Wert im `part` vor Wert im Typ des Hosts vor Standardwert** ([ADR 0015](0015-typen-mit-ueberschreibung.md)). Das Bauteil sieht vor und nach dem Fördern gleich aus.
- **Parameter:** Ein `part` hat nur die Parameter seines Details (`object_parameter_list` nach der ID); die Liste der Art hat die aller Details. Einstellungen am Fenster und am `part` ändern dieselben Werte, mit denselben Bedingungen.
- **Stelle im Host** ([#643](https://github.com/ghostcrawler24/Formwerk/issues/643)): Neben dem Wert steht `parameters.hostPosition`, die Stelle, an der das Feld unter den Parametern des Hosts stand. So hat die Datei des Fensters nach dem Zurücknehmen dieselbe Reihenfolge wie vorher. Ändert eine Änderung am Fenster die Reihenfolge seiner Parameter, etwa weil ein anderes Detail auf den Typ zurückgeht, zieht die Stelle mit. Fehlt sie, hatte das Fenster keinen eigenen Wert; das leere Objekt verschwindet dann mit dem `part`, außer das Fenster verlöre damit seine Fensterbank.
- **Nur an einer Stelle:** Hat das Fenster das Feld eines geförderten Details noch selbst, ist das ein **Validation Error** (Code `detailInHost`); es gilt der Wert im `part`. Auch `layerRef`, `renovationStatus`, `baseStorey`, `topStorey` und `typeRef` in einem `part` sind Fehler.
- **Typ:** *Typ zuweisen*, *In Typ übernehmen*, *Auf Typ zurücksetzen* und *Als Typ speichern* gelten für das Fenster samt den Werten seiner `part`; das `part` selbst bleibt. Mit der ID eines `part` ([#644](https://github.com/ghostcrawler24/Formwerk/issues/644)) gelten *In Typ übernehmen* und *Auf Typ zurücksetzen* für sein Fenster, aber nur für Werte seines Details: Dort sieht man sie, auch ob sie den Typ überschreiben. *Typ zuweisen* und *Als Typ speichern* sind abgelehnt, denn ein Typ beschreibt das ganze Fenster, und niemand erwartet, dass er sich vom Rahmen aus ändert.
- **Nicht ausschalten:** Ein gefördertes Detail lässt sich nicht wegnehmen (Fensterbank aus, leere Öffnung, Typ ohne das Detail). Das ist ein Fehler, der auf „Detail zurücknehmen“ verweist.
- **Nur einmal:** Zwei `part` desselben Details am selben Host sind ein **Validation Error** (Code `duplicatePart`).
- **Sichtbarkeit in Views** ([ADR 0023](0023-darstellung-in-der-saved-view.md)): Blenden Umbau-Filter, Override-Regel oder View Override ein Bauteil aus oder ein, geht alles mit, was auf irgendeiner Ebene in ihm sitzt, auch Freiform und Objekt. Einen eigenen Umbau-Status, den der Filter ausblenden könnte, hat ein `part` nicht. Nach dem Layer geht ein `part` mit seinem Fenster, Freiform und Objekt nach ihrem eigenen.
- **Farbe in Views:** Der Grundriss zeichnet eine Öffnung als Ganzes, und in 3D färben Override-Regeln und View Overrides nichts. Trifft eine Regel nur ein `part` (Kriterium `part`, oder `host` mit dem Fenster), ändert sich an der Zeichnung nichts, auch das Fenster bekommt die Farbe nicht. Blendet sie das `part` aus, ist es im Grundriss nicht mehr wählbar; das Fenster bleibt gezeichnet, wie es ist.
- **Auswahl:** Ein Klick auf das geförderte Detail wählt das `part`. Das Fenster wählt man über seine übrigen Teile, den Grundriss, die Bauteil-Liste oder „Host auswählen“ in der Infobox des `part`.

### Löschen und Zurücknehmen

- **Löschen** nimmt alles mit, was im Bauteil sitzt, auf jeder Ebene. Jede ID wird stillgelegt ([ADR 0019](0019-id-system-branch-id-und-main-id.md)), und *Rückgängig* stellt alle Dateien wieder her.
- **Detail zurücknehmen** geht nur ohne eigene Subblocks: Die Werte wandern in den Host zurück, die Datei und die View Overrides des `part` verschwinden, die ID bleibt stillgelegt.
- **Löschen eines `part`** nimmt es ebenso zurück und löscht seine Subblocks. Ein Detail ist nie weg, solange sein Host lebt; wird der Host mitgelöscht, wird nichts zurückgeschrieben. Alles zusammen ist ein Undo Step.
- **Working Changes** zeigen je gelöschter Ebene einen Eintrag, eingerückt unter seinem Host. Zusammengefasst sind sie nur in der Kurzform der Change Summary (`ChangeSummary::folded`), für einen vorgeschlagenen Titel des Model Commit; heute nutzt sie `cad-agent-kernel summarize`, das Titelfeld ist noch leer.

### Merge

- Der Merge bleibt pro Bauteil ([ADR 0016](0016-merge-pro-bauteil-in-zwei-schritten.md)). Fördert nur eine Seite ein Detail, vergleicht er dessen Werte am `part`; die Werte der anderen Seite gelten als dort geschrieben. So geht keine Änderung am Rahmen still verloren.
- Fördern beide Seiten dasselbe Detail, ist es dasselbe `part`: Das hereinkommende geht im vorhandenen auf, und seine Subblocks hängen um.
- **Welche ID bleibt** ([#645](https://github.com/ghostcrawler24/Formwerk/issues/645)): eine Main ID vor einer Branch ID, sonst eine neue vor der des gemeinsamen Stands, sonst die des Ziels; in `main` hinein (auch beim Pull) die hereinkommende, denn deren Nummer ist schon vergeben. Ging eine Branch ID so in einer anderen auf, steht das in `mainIds`, und alte Verweise finden das `part` weiter.
- **Widerspruch am einzelnen Wert:** Ändern beide Seiten dieselbe Rahmenbreite, fragt der Merge nach `parameters.frame.width`, nicht nach dem ganzen Rahmen, gleich wo die Werte auf jeder Seite stehen.
- **Zurückgenommen gegen geändert oder gefüllt:** Nahm eine Seite das Detail zurück und änderte die andere das `part` oder setzte etwas hinein, ist das eine Frage (`del:part-…` oder `res:part-…`). Bleibt das `part`, bleibt alles darin; geht es zurück, stehen seine Werte im Fenster. Ebenso fragt der Merge, wenn eine Seite die Fensterbank förderte und die andere sie ausschaltete.
- **Weglassen** eines `part` im Ergebnis nimmt das Detail zurück; seine Werte bleiben im Fenster. Nötig wird das, wenn die andere Seite das Fenster zur leeren Öffnung machte.
- **Vor dem Löschen herausgenommen:** Was eine Seite aus einem Bauteil löste, bevor sie es löschte oder zurücknahm, bleibt im Projekt, auf jeder Ebene.
- **Ein Ort, eine Entscheidung:** Hat ein Bauteil nach beiden Seiten je einen anderen Host, fragt der Merge einmal nach `references.hostRef`. Rolle, Geschoss und Koordinatenbezug kommen von der Seite, deren Host gilt; einzeln gemischt entstünde ein Block mit Host.
- **„Aus Branch übernehmen“** eines Fensters schreibt dessen Werte in das `part`, das der aktuelle Branch hat; dessen ID und Subblocks bleiben. Nahm der andere Branch das Detail zurück, geht es mit zurück, außer im `part` sitzt noch etwas.

## Considered Options

- **Ordner je Ebene** (`objects/wall-001/window-001/part-001.json`): Der Pfad sagte dasselbe wie `hostRef` und könnte ihm widersprechen; jedes Umhängen verschöbe Ordnerbäume.
- **Datei im Ordner des direkten Hosts:** Ein Fenster bekäme einen eigenen Ordner, sobald etwas darin sitzt. Flach beim obersten Block bleibt der Ordner einer Wand die ganze Wand.
- **Eine feste Rolle je Art:** Freiform und Objekt bräuchten je eine zweite Art, nur um in einem Bauteil zu sitzen.
- **Schleife nur beim Schreiben verhindern:** Dateien ändern sich auch durch Git und fremde Werkzeuge; die Prüfung muss die Schleife melden und jede andere Stelle sie aushalten.
- **Je Detail eine eigene Art** (`windowFrame`, `doorLeaf` …): viele Arten ohne eigenes Werkzeug, je mit denselben Methoden.
- **Werte bleiben im Fenster, das `part` verweist darauf:** Die Datei des geförderten Rahmens sagte nichts über ihn, und wer ihn bearbeitet, änderte ein anderes Bauteil.
- **Beim Fördern alle aufgelösten Werte schreiben:** Der Typ wirkte danach nicht mehr auf das Detail.
- **Löschen entfernt das Detail aus dem Bauteil:** ein Fenster ohne Rahmen widerspricht seiner Art.

## Consequences

- Die Validierung kennt „Host ist kein Block“ nicht mehr. Ein Projekt mit einer Datei im falschen Ordner, das bisher gültig war, hat jetzt einen Fehler.
- Wer im Kernel nach der Rolle fragt, liest sie aus dem Record; wer Löcher in der Wand meint, fragt nach Öffnungen (`ComponentKind::is_opening`), nicht nach Subblocks.
- M11 (Node *Objekt*, Freiform in Bauteilen) und M22 bauen auf der Host-Kette auf.
- [ADR 0018](0018-subblock-darf-herausragen-muss-beruehren.md) gilt weiter für alles, was mit einer Lage in seinem Host sitzt, heute Fenster und Tür. Freiform und Objekt haben noch keine Lage im Host; ob sie ihn berühren, wird erst geprüft, wenn sie eine haben.
