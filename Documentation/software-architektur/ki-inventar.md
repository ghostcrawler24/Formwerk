# KI-Inventar: was die KI kann und was fehlt

**Stand:** Inventar vor M3.8 (nach M10), angelegt mit [#280](https://github.com/ghostcrawler24/Formwerk/issues/280); was sich mit M3.8 am Kontext der KI geändert hat, steht unter [Lauf „nachher“](#lauf-nachher) ([#290](https://github.com/ghostcrawler24/Formwerk/issues/290)). Die Läufe „vorher“ und „nachher“ vom 01.11.2026 stehen unten, der Lauf der neuen Aufträge von M3.8 vom 02.11.2026 unter [Lauf „neue Aufträge von M3.8“](#lauf-neue-aufträge-von-m38) ([#299](https://github.com/ghostcrawler24/Formwerk/issues/299)); den Entscheid, wie die KI liest und schreibt, trifft mit ihnen [ADR 0012](../../docs/adr/0012-lesen-direkt-schreiben-ueber-befehle.md).

Diese Seite hält fest, was die integrierte KI von Formwerk heute sieht und tun kann, wo sie an Grenzen stößt und wie gut sie die [Testaufträge](#testaufträge-und-lauf) erledigt. Wie Änderungen der KI geprüft und übernommen werden, steht im [KI-Änderungsablauf](ki-aenderungsablauf.md).

## Was die KI kann

### Modi

| AI Interaction Mode | Werkzeuge | Was mit Vorschlägen geschieht |
| --- | --- | --- |
| **Ask** | nur die lesenden: `overview`, `read_component`, `select_by_criteria`, `read_project_file`, `describe_type`, `read_help`, `recall` | Keine Änderung, kein Provenance Log. Eine Änderungsbitte lehnt die KI ab und verweist auf den Approval Mode. |
| **Approval** | die lesenden, `propose_change`, `propose_patch` und `remember` | Das AI Change Set bleibt offen, die gültigen Einträge stehen als Vorschau im Modell; der Nutzer nimmt jeden an oder lehnt ihn ab. |
| **Full Access** | die lesenden, `propose_change`, `propose_patch` und `remember` | Die gültigen Einträge werden am Ende des Auftrags angewendet, zusammen ein Undo-Schritt „KI: <Auftrag gekürzt>“, mit Zusammenfassung im Chat. |

### Werkzeuge

| Werkzeug | Was es tut |
| --- | --- |
| `overview` (*Übersicht*) | Die kompakte Übersicht des Modells, wie sie jetzt ist: Storeys (ID, Name, Höhe, Höhenlage) und Bauteile mit ID, Typ, Name, Beschreibung, Storeys, Host-Baum (Subblocks unter ihrem Host, auf jeder Ebene; bei einem Subblock nennt `hostChain` die IDs seiner Hosts vom direkten bis zum obersten Block, [#649](https://github.com/ghostcrawler24/Formwerk/issues/649)) und Kennwerten (`keyValues`, siehe [KI-Änderungsablauf](ki-aenderungsablauf.md#kennwerte-und-beschreibung-in-der-übersicht)), dazu je Bauteil die Meldungen des Validation Report (`findings` mit `severity`, `code`, `message`, nur wenn vorhanden; [#437](https://github.com/ghostcrawler24/Formwerk/issues/437)). Alle Parameter liefert `read_component`. Dieselbe Übersicht steht schon im Systemtext, dort ohne die Vorschläge des laufenden Auftrags. Seit [#595](https://github.com/ghostcrawler24/Formwerk/issues/595) nennt sie auch die Views (`views`, seit [#596](https://github.com/ghostcrawler24/Formwerk/issues/596) mit ihren View Overrides) und die Saved Views mit ihren Einstellungen (`savedViews`). |
| `read_component` (*Bauteil lesen*) | Die Parameter eines Bauteils (Längen in Metern, Winkel in Grad); bei Fenster und Tür mit Typ die mit dem Typ aufgelösten Werte und dazu `fromType` (Schlüssel der Werte aus dem Typ) und `overridden` (Schlüssel der überschriebenen Typwerte; [#434](https://github.com/ghostcrawler24/Formwerk/issues/434)). `keyValues` nennt Kennwerte, die kein Parameter sind, z. B. Ober- und Unterkante einer Decke ([#565](https://github.com/ghostcrawler24/Formwerk/issues/565)); `hostChain` bei einem Subblock wie in der Übersicht. |
| `select_by_criteria` (*Nach Kriterien auswählen*) | Wählt die Bauteile, die alle Kriterien treffen, in der aktiven View aus und gibt ihre IDs zurück. Felder `type`, `layer`, `assembly`, `buildingMaterial`, `storey` (bei einem Subblock, z. B. einem Fenster, das Base Storey seines obersten Blocks), `height`, `thickness`, `name`, `renovationStatus`, `function`, `windowType`, `doorType` und seit [#438](https://github.com/ghostcrawler24/Formwerk/issues/438) `typeRef` (Fenster- oder Türtyp, `null` für ohne Typ), `host` (das Bauteil, in dem ein Subblock direkt sitzt, z. B. die Wand eines Fensters) und `id`; seit [#640](https://github.com/ghostcrawler24/Formwerk/issues/640) `block` (oberster Block: er selbst und alles, was auf irgendeiner Ebene in ihm sitzt); seit [#650](https://github.com/ghostcrawler24/Formwerk/issues/650) `part` (welches geförderte Detail, z. B. `frame`); seit [#520](https://github.com/ghostcrawler24/Formwerk/issues/520) `connectedTo` (Wände, die mit dieser Wand verbunden sind) und `insideArea`/`touchesArea` (ganz in einem Bereich des Grundrisses / berührt ihn), siehe [Kriterien mit Lage und Verbindung](ki-aenderungsablauf.md#kriterien-mit-lage-und-verbindung); Vergleiche `is`, `isNot`, `lessThan`, `greaterThan`, `contains`. Ändert nichts. |
| `read_project_file` | Der Text einer Datei des Projekts aus dem offenen Stand: `project.json`, `storeys.json`, `objects/…`, `cad/…`, `views/…` und `saved-views/…` ([#595](https://github.com/ghostcrawler24/Formwerk/issues/595)), dazu `AGENTS.md` und `schema/…`, wie Formwerk sie erzeugt ([#285](https://github.com/ghostcrawler24/Formwerk/issues/285), [KI-Änderungsablauf](ki-aenderungsablauf.md#ki-anbieter-und-zugang)). |
| `describe_type` | Felder, Regeln und Standardwerte einer Bauteil- oder Attributart, die Befehle mit Beispielen und die Begriffe des Glossars ([#286](https://github.com/ghostcrawler24/Formwerk/issues/286), [#287](https://github.com/ghostcrawler24/Formwerk/issues/287)). |
| `read_help` (*Hilfe lesen*) | Fragen zur Software: der Abschnitt der Bedienungshilfe, der zu Überschrift oder Stichwort am besten passt, dazu die Überschriften weiterer Treffer; ohne Treffer die Liste aller Überschriften, bei Geplantem die Auskunft, dass es das noch nicht gibt ([#521](https://github.com/ghostcrawler24/Formwerk/issues/521), [KI-Änderungsablauf](ki-aenderungsablauf.md#ki-anbieter-und-zugang)). |
| `recall` (*Frühere Gespräche durchsuchen*) | Sucht Stichwörter in den früheren Gesprächen dieses Projekts und gibt höchstens fünf kurze Ausschnitte mit Datum und Titel, die passendsten zuerst; ohne Treffer die Titel der neuesten Gespräche. Testläufe und das laufende Gespräch fehlen; dessen vorige Aufträge gehen von selbst mit ([#519](https://github.com/ghostcrawler24/Formwerk/issues/519), [Frühere Gespräche](ki-aenderungsablauf.md#frühere-gespräche-auf-abruf)). |
| `propose_change` (*Änderung vorschlagen*) | Ein Eintrag des AI Change Set: eine der Änderungen, die der Nutzer per Befehl macht (Liste unten). Formwerk prüft ihn sofort und antwortet mit Nummer und Ergebnis; ein ungültiger Eintrag darf genau einmal ersetzt werden (`replaces`, AI Repair Attempt), ein für die KI gesperrter nur durch dieselbe Änderung ohne die gesperrten Bauteile. |
| `propose_patch` (*Patch vorschlagen*, [#513](https://github.com/ghostcrawler24/Formwerk/issues/513)) | Ebenso ein Eintrag des AI Change Set, für ein Feld ohne eigenen Befehl, z. B. den Namen eines Layers: ein JSON Patch (RFC 6902) an genau einer bestehenden Datei des Projekts. Deckt ein Befehl das Feld ab, lehnt Formwerk den Patch ab und nennt den Befehl. Verknüpfungen, IDs, AI Access, Sperren von Layern, Anlegen und Löschen gehen nicht. Der Nutzer sieht vor dem Annehmen Datei, Feld, alten und neuen Wert ([#514](https://github.com/ghostcrawler24/Formwerk/issues/514)). |
| `remember` (*Merken*) | Schlägt eine Vorgabe vor (`text`, eine Zeile, höchstens 500 Zeichen), die über das Gespräch hinaus gelten soll. Der Chat fragt mit *Merken* und *Verwerfen*; gespeichert wird erst mit *Merken*, auch im Full Access Mode ([#517](https://github.com/ghostcrawler24/Formwerk/issues/517), [Gedächtnis](ki-aenderungsablauf.md#gedächtnis)). |

**Eigene Vorschläge** ([#564](https://github.com/ghostcrawler24/Formwerk/issues/564)): Sobald ein Auftrag einen gültigen Eintrag hat, lesen `overview`, `read_component`, `select_by_criteria` und `read_project_file` das Projekt mit den gültigen Einträgen, also den Stand, auf dem auch der nächste Eintrag geprüft wird, und sagen vor der Antwort, dass er vorgeschlagen und noch nicht angewendet ist. `select_by_criteria` markiert nur, was es im Projekt gibt, und nennt nur Vorgeschlagenes unter `proposed`. Siehe [KI-Änderungsablauf](ki-aenderungsablauf.md#lesen-mit-den-eigenen-vorschlägen).

Alle Werkzeuge kommen aus dem AI Command Registry (`crates/application-orchestrator/src/ai/registry.rs`, [#510](https://github.com/ghostcrawler24/Formwerk/issues/510)); dort lassen sich auch Werkzeuge von außen anmelden (siehe [KI-Änderungsablauf](ki-aenderungsablauf.md#ki-anbieter-und-zugang)). Formwerk selbst bringt nur die der Tabelle mit.

Welche Befehle es je Bauteilart gibt, mit ihren Beispielen und den Feldern, für die sie da sind, steht im selben Register unter `crates/application-orchestrator/src/ai/commands/`, eine Datei je Bauteilart ([#511](https://github.com/ghostcrawler24/Formwerk/issues/511), [Anmeldung je Bauteilart](ki-aenderungsablauf.md#ki-anbieter-und-zugang)).

### Befehle, die die KI vorschlagen kann

Die Änderungen von `propose_change` (`ProposedChange` in `crates/application-orchestrator/src/ai/proposal.rs`), mit denselben Eingabetypen wie die UI; das JSON-Schema entsteht aus diesen Typen:

| `type` | Befehl |
| --- | --- |
| `createWall` | Wand anlegen |
| `createWalls` | Wände anlegen (Reihe, Ring oder einzeln) |
| `createSlab` | Decke anlegen ([#435](https://github.com/ghostcrawler24/Formwerk/issues/435)) |
| `createSlabFromWalls` | Decke aus Wänden (Zauberstab; mit `slabId` Aussparung aus Wänden) |
| `createSlabCutout` | Aussparung anlegen ([#436](https://github.com/ghostcrawler24/Formwerk/issues/436)) |
| `editSlabOutline` | Umriss bearbeiten (Punkt einfügen, verschieben, löschen; Polygon addieren, abziehen; Kante versetzen, krümmen; Kantenwinkel) |
| `editSlabSlope` | Gefälle setzen, verschieben, drehen, löschen; Teilungslinien |
| `moveObjects` | Verschieben |
| `moveCorner` | Ecke verschieben, mit Verknüpfung am Ziel |
| `splitWall` | Wand teilen (neue Ecke auf der Achse) |
| `deleteObjects` | Löschen |
| `changeObjectParameters` | Einstellungen ändern |
| `joinCorners` | Schnittpunkt |
| `switchReferenceSides` | Bezugsseite umschalten |
| `offsetWall` | Versetzen |
| `moveToStoreys` | Auf Geschoss verschieben oder kopieren |
| `transformObjects` | Transformieren (verschieben, drehen, anheben, spiegeln, Kopien) |
| `trimWall` | Stutzen |
| `splitObjects` | Teilen (entlang einer Linie) |
| `curveWall` | Kante krümmen |
| `adjustWalls` | Anpassen |
| `changeStoreys` | Geschosse ändern |
| `createWindow` | Fenster anlegen (Wand, Abstand mit Anker, Außenseite, Parameter inkl. `typeRef`; [#433](https://github.com/ghostcrawler24/Formwerk/issues/433)) |
| `createDoor` | Tür anlegen (Wand, Abstand mit Anker, Bandseite, Aufschlagseite, Parameter inkl. `typeRef`; [#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `createStair` | Treppe anlegen (Bezugs- und oberes Geschoss, Lauflinie, Parameter; [#604](https://github.com/ghostcrawler24/Formwerk/issues/604)) |
| `editWalkingLine` | Lauflinie einer Treppe bearbeiten (Knick einfügen, Punkt verschieben, Knick löschen; [#610](https://github.com/ghostcrawler24/Formwerk/issues/610)) |
| `moveOpenings` | Öffnung verschieben (entlang der Wand; [#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `multiplyOpening` | Öffnung multiplizieren ([#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `rehostOpening` | Öffnung in andere Wand verschieben ([#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `moveIntoBlock` | In Block aufnehmen (`hostRef` nennt den Host) und Aus Block lösen (`hostRef` `null`), nur Freiform und Objekt ([#649](https://github.com/ghostcrawler24/Formwerk/issues/649)) |
| `promotePart` | Detail fördern: ein Detail eines Fensters oder einer Tür bekommt als `part` eine eigene ID ([#650](https://github.com/ghostcrawler24/Formwerk/issues/650)) |
| `demotePart` | Detail zurücknehmen ([#650](https://github.com/ghostcrawler24/Formwerk/issues/650)) |
| `fitOpenings` | In Wand einpassen ([#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `flipOpenings` | Links/rechts spiegeln, Aufschlag wechseln ([#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `resetToType` | Auf Typ zurücksetzen ([#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `takeIntoType` | In Typ übernehmen ([#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `saveAsType` | Als Typ speichern ([#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `changeOpeningTypes` | Attribute ändern, nur Fenster- und Türtypen; jede andere Attributart ist ungültig ([#434](https://github.com/ghostcrawler24/Formwerk/issues/434)) |
| `createSavedView` | Saved View anlegen (View, Name, Maßstab, Einstellungen; [#595](https://github.com/ghostcrawler24/Formwerk/issues/595)) |
| `changeSavedView` | Saved View ändern: Maßstab, Ausschnitt, Stiftset, Layer-Kombination, Umbau-Filter, Modellansichtsoptionen, Override-Regeln, Stil und eigene Werte ([#595](https://github.com/ghostcrawler24/Formwerk/issues/595)) |
| `createFloorPlanView` | Grundriss-View anlegen, nur für ein Geschoss ohne View ([#595](https://github.com/ghostcrawler24/Formwerk/issues/595)) |
| `setViewOverride` | Darstellung in View ändern: Sichtbarkeit, Stift, Farbe, Füllung und Linientyp eines Bauteils nur in einer View; Geometrie wird abgelehnt ([#596](https://github.com/ghostcrawler24/Formwerk/issues/596)) |
| `resetViewOverrides` | Darstellung in View zurücksetzen ([#596](https://github.com/ghostcrawler24/Formwerk/issues/596)) |

### Kontext eines Auftrags

- **Systemtext:** zuerst der stabile Teil, also Rolle, Regeln des Modus, die Schreibweise der Referenzen (`#wall-001`, `#wall-001.height`) und die Kataloge der CAD-Attribute, danach die Übersicht des Modells als JSON ([#515](https://github.com/ghostcrawler24/Formwerk/issues/515), siehe [KI-Änderungsablauf](ki-aenderungsablauf.md#aufbau-des-kontexts-und-kataloge)). Der stabile Teil wird beim Anbieter gecacht ([#516](https://github.com/ghostcrawler24/Formwerk/issues/516)).
- **Kataloge:** Layer, Stiftsets und Stifte, Schraffuren, Oberflächen, Baustoffe, Aufbauten, Linientypen, Fenster- und Türtypen, seit [#595](https://github.com/ghostcrawler24/Formwerk/issues/595) auch Layer-Kombinationen, Umbau-Filter, Modellansichtsoptionen und Override-Regeln, je Eintrag ID und Name (Stifte mit Nummer), höchstens 60 je Katalog. Die KI nennt nur Einträge daraus.
- **Verlauf:** Die vorigen Aufträge des laufenden Gesprächs mit Antwort und dem, was aus den Vorschlägen wurde, höchstens 8000 Zeichen ([#565](https://github.com/ghostcrawler24/Formwerk/issues/565), [Rückfragen](ki-aenderungsablauf.md#rückfragen-im-selben-gespräch)). Ergebnisse von Werkzeugen und Anhänge gehen nicht noch einmal mit.
- **Referenzen im Auftrag:** Je referenziertem Bauteil stehen Typ, Name und alle Parameter im Systemtext, je referenziertem Storey Name, Höhe und die Bauteile darauf.
- **Anhänge:** Bilder, PDFs, Texte und Webseiten (per Link) als Kontext, nirgends gespeichert.
- **Anbieter:** Claude, OpenAI und ein OpenAI-kompatibler lokaler Server (experimentell); Modell frei wählbar, Standardmodell je Anbieter.

### Grenzen

- **Höchstens so viele Runden** (Anfrage → Werkzeuge → Ergebnisse) je Auftrag, wie eingestellt sind (1 bis 100, Standard 10; seit [#452](https://github.com/ghostcrawler24/Formwerk/issues/452), Feld `maxRounds` des Auftrags, Einstellung des Nutzers im Chat), dann endet er als fehlgeschlagen („Die KI hat nach 10 Runden noch keine Antwort gegeben.“).
- **Ein AI Repair Attempt** je ungültigem Eintrag; ein Verstoß gegen AI Access oder einen gesperrten Layer lässt als Ersatz nur dieselbe Änderung ohne die gesperrten Bauteile zu ([#512](https://github.com/ghostcrawler24/Formwerk/issues/512)), sonst geht er an die Nachfrage beim Nutzer.
- **Gesperrte Bauteile** (AI Access `locked`, gesperrter Layer) ändert die KI nicht, auch nicht indirekt; lesen darf sie sie.
- **Nicht vorschlagen** kann die KI *AI Access ändern*, Wiederherstellen, *CAD-Attribute ergänzen*, *Attribute ändern* (außer für Fenster- und Türtypen, `changeOpeningTypes`) und die Projekt-Einstellungen.
- **Kein Streaming:** Eine Antwort kommt ganz (Claude: höchstens 16 000 Tokens, das Denken mitgezählt). Kommt sie am Ausgabelimit oder abgelehnt, sagt es der Chat.

## Was fehlt

- **Der Verlauf eines langen Gesprächs ist gekürzt** ([#565](https://github.com/ghostcrawler24/Formwerk/issues/565)): Es gehen höchstens 8000 Zeichen mit, die neuesten Aufträge zuerst; brauchte die KI etwas Älteres, fragt sie nach. Über Gespräche hinaus gelten nur die Vorgaben, die der Nutzer merken lässt ([#517](https://github.com/ghostcrawler24/Formwerk/issues/517), [Gedächtnis](ki-aenderungsablauf.md#gedächtnis)); im Gesprächsarchiv ([#281](https://github.com/ghostcrawler24/Formwerk/issues/281)) sucht die KI nur auf Abruf mit `recall` ([#519](https://github.com/ghostcrawler24/Formwerk/issues/519)).
- **Kein eigenes Werkzeug für Kataloge:** ID und Name der CAD-Attribute stehen seit [#515](https://github.com/ghostcrawler24/Formwerk/issues/515) im Systemtext; alle Felder eines Eintrags und den Rest eines gekürzten Katalogs liest die KI als Datei unter `cad/` mit `read_project_file`.
- **Kriterien ohne Länge:** `select_by_criteria` kennt seit [#520](https://github.com/ghostcrawler24/Formwerk/issues/520) Verbindungen und Bereiche im Grundriss, aber keine Länge und keine Richtung; „die längste Wand“ oder „die Wand links“ leitet die KI aus den Kennwerten der Übersicht ab.
- **Felder ohne eigenen Befehl** ändert die KI seit [#513](https://github.com/ghostcrawler24/Formwerk/issues/513) mit `propose_patch`, aber nur in einer Datei je Patch; Einträge anlegen oder löschen, z. B. einen neuen Layer, kann sie nicht.
- **Fenster und Türen** legt die KI seit M5.1 an und bearbeitet sie samt ihren Typen und Formen ([#433](https://github.com/ghostcrawler24/Formwerk/issues/433), [#434](https://github.com/ghostcrawler24/Formwerk/issues/434), [#445](https://github.com/ghostcrawler24/Formwerk/issues/445)); die Decke ebenso ([#435](https://github.com/ghostcrawler24/Formwerk/issues/435), [#436](https://github.com/ghostcrawler24/Formwerk/issues/436)). Das „Fertig, wenn“ von M5.1 prüft es als Szenario ohne Netz ([#446](https://github.com/ghostcrawler24/Formwerk/issues/446), siehe [KI-Änderungsablauf](ki-aenderungsablauf.md#prüfen-im-modell)).
- **Testauftrag M6** (`treppe-eg-og`, Meilenstein `M6`, Kategorie `zeichnen`, Full Access; [#612](https://github.com/ghostcrawler24/Formwerk/issues/612)): „Leg eine gerade Treppe vom Erdgeschoss ins Obergeschoss an, 1,10 m breit, Antritt an der Innenwand, und mach sie danach 1,20 m breit.“ Der Auftrag bringt das Obergeschoss (2,8 m) selbst mit. Geprüft werden genau eine Treppe, Bezugs- und oberes Geschoss und `width` (`parametersOf`) und `riserHeight` zwischen 0,15 und 0,19 m (neue Prüfung `rangesOf`, ein Bereich je Zahl der Parameterliste). Lage und Form der Lauflinie prüft er nicht. Noch nicht gegen ein echtes Modell gelaufen.
- **Testauftrag M5.2** (`decke-oberflaechen`, Meilenstein `M5.2`, Kategorie `zeichnen`, Approval Mode; [#480](https://github.com/ghostcrawler24/Formwerk/issues/480)): eine Decke über dem Raum aus den vier Aussenwänden, dann oben die Oberfläche Holz, unten Putz und Konturstift 3. Der Ausgangsstand hat nur Wände, darum legt der Auftrag die Decke selbst an. Dicke, wirksame Oberfläche je Seite und Stift prüft `parametersOf` (eine Oberfläche für alle Seiten und eine für eine einzelne Seite zählen also auch), die Höhenlage `heightOf`. Der echte Lauf steht aus (siehe [Lauf M5.2](#lauf-m52-ausstehend)).
- **Testauftrag M9.3** (`wand-im-branch-hoeher`, Meilenstein `M9.3`, Kategorie `bearbeiten`, Full Access; [#462](https://github.com/ghostcrawler24/Formwerk/issues/462)): Im Branch `wintergarten` (Branch Code `WG`) steht zusätzlich die Wand `wall~WG-7f3k9q`; der Auftrag „Mach die Wand #wall~WG-7f3k9q 3,00 m hoch.“ prüft, dass die KI die Branch ID unverändert übernimmt (Höhe der Wand, genau eine Wand mit 3,00 m, keine neue Wand). Die KI versteht seit M9.3 beide ID-Formen: Befehle, `read_component` und `select_by_criteria` nehmen die Main ID oder eine frühere Branch ID und antworten mit der aktuellen ID; die Übersicht nennt neue Objekte im Branch mit ihrer Branch ID; `describe_type` (`ids`, `branchId`) und `AGENTS.md` (Abschnitt *IDs*, Version 8) erklären Main ID, Branch ID, Branch Code, `branchId` und die Zuordnung `mainIds`. Die Einträge eines AI Change Set behalten im Branch die Branch IDs ihrer Prüfung auch beim Anwenden (Vorschau und Projekt nennen dieselben IDs).
- **Testauftrag M7** (`rahmen-foerdern`, Meilenstein `M7`, Kategorie `bearbeiten`, Approval Mode; [#650](https://github.com/ghostcrawler24/Formwerk/issues/650)): Der Rahmen eines Fensters, das der Auftrag in `wall-001` mitbringt, bekommt eine eigene ID, und die KI nennt danach die Kette `wall-001 › window-001 › part-001`. Das Fördern prüfen die Kriterien `part` und `host`, die Kette die Antwort (`answerContains`). Der echte Lauf steht aus.
- **Testauftrag M5.1** (`decke-fenster-tuer`, Meilenstein `M5.1`, Kategorie `zeichnen`, Approval Mode; Wunsch des Nutzers 22.11.2026, [#446](https://github.com/ghostcrawler24/Formwerk/issues/446)): eine Decke über dem Raum aus den vier Aussenwänden, ein Fenster in der Südwand, eine Tür in der Ostwand, dann das Fenster breiter und die Tür verschoben. Die Breite und die Lage prüft die Antwort der KI (`answerContains`), den Rest die Kriterien `type` und `host`. Echte KI-Tests laufen nur noch gegen die echte API und nur mit Haiku 5.5; die Szenarien ohne Netz prüfen die Verdrahtung und zählen nicht als KI-Test (Regel in `docs/agents/workflow.md`).
- **Fragen zur Software** beantwortet die KI seit dem AI Harness M23 aus der Doku von Formwerk (`read_help`, [#521](https://github.com/ghostcrawler24/Formwerk/issues/521); erledigt [#233](https://github.com/ghostcrawler24/Formwerk/issues/233)). Die Varianten `heute`, `lesen` und `patch` der Testläufe bekommen das Werkzeug nicht, ebenso wenig `recall`; beide hat seit [#523](https://github.com/ghostcrawler24/Formwerk/issues/523) die Variante `harness`.
- **Testaufträge M23** (Meilenstein `M23`, [#523](https://github.com/ghostcrawler24/Formwerk/issues/523)): sechs Aufträge, je einer für eine Fähigkeit des AI Harness. Kategorie `doku`: Fenster mit der schrägsten erlaubten Laibung (Grenze aus `describe_type`), die schmalste Tür nach der Regel (`describe_type`), das Kürzel zum Kopieren (`read_help`). Kategorie `format`: Layer umbenennen (Feld ohne eigenen Befehl, `propose_patch`), Oberfläche nach ihrem Namen aus dem Katalog, die an eine Wand angeschlossenen Wände auswählen. Eine Vorgabe merken (`remember`) prüft kein Auftrag: Sie gilt erst nach dem Klick des Nutzers.
- **Testauftrag M24** (`saved-view-umbau`, Meilenstein `M24`, Kategorie `format`, Approval Mode; [#595](https://github.com/ghostcrawler24/Formwerk/issues/595)): eine Saved View „Umbau 1:50“ vom Erdgeschoss mit dem Stiftset Umbau und dem Filter Neu und Bestand. Der Ausgangsstand bekommt dafür zwei Stiftsets (`records`). `savedView` prüft View, Maßstab, Stiftset und Filter, `criteria` die unveränderten Wände. Der echte Lauf steht aus, ihn startet der Leitstand am Ende von M24.

## Testaufträge und Lauf

Gebaut mit [#280](https://github.com/ghostcrawler24/Formwerk/issues/280). Ein wiederholbarer Weg, zu messen, wie gut die KI arbeitet.

**Fixture** `fixtures/ai-tasks/`:

- `project/`: der Ausgangsstand, das Erdgeschoss (`storey-ground`) mit den vier verbundenen Aussenwänden Süd, Ost, Nord, West (`wall-001` bis `wall-004`, 8 × 6 m, 24 cm), der Innenwand `wall-005` (11,5 cm, **für die KI gesperrt**), der freien Gartenmauer `wall-006` (17,5 cm, 1,20 m hoch). Seit [#295](https://github.com/ghostcrawler24/Formwerk/issues/295) dazu die Wand `wall-anbau-001` („Wand Anbau“, von (8, 10) nach (0, 10), 2,50 m hoch, Bezugsseite rechts = aussen im Norden) mit dem Aufbau „Aussenwand gedämmt“ (`cad/assemblies.json`, von links nach rechts Kalkputz, Kalksandstein, Mineralwolle, Holzschalung) und den Baustoffen dazu; seit dem Nachtrag vom 02.11.2026 steht sie auf einem Sockel (`baseOffset` 0,35 m). Nur Wände: Die Haustür `door-001` und das Fenster `window-001` sind seit dem 02.11.2026 weg, weil es Fenster und Türen in der App erst mit M5 gibt (siehe [Nur Funktionen der aktuellen Version](#nur-funktionen-der-aktuellen-version)).
- `tasks.json`: die Aufträge, je Auftrag `id`, `milestone` (der Meilenstein, in dem der Auftrag dazukam, z. B. `M3.8`), `category` (`zeichnen`, `raum`, `masse`, `aufbau`, `bearbeiten`, `auswahl`, `frage`, `sperre`, `doku` oder `format`), `text`, `mode` (`ask`, `approval`, `fullAccess`), `expect` und `solution`. `milestone` und `category` sind Pflicht. `expect` ist eine Liste von Prüfungen über den Projektstand danach; alle müssen zutreffen:

  | Prüfung | Trifft zu, wenn |
  | --- | --- |
  | `{ "criteria": [...], "storey"?: "...", "count": n }` | die Kriterien von `select_by_criteria` (mit `storey` nur auf diesem Base Storey) genau `n` Bauteile treffen |
  | `{ "selected": [...] }` | die KI genau die Bauteile ausgewählt hat, die diese Kriterien treffen |
  | `{ "connected": "wall-006", "to": ["wall-001", ...] }` | die Wand mit mindestens einer der Wände verbunden ist (`references.connections` einer der beiden Dateien) |
  | `{ "answerContains": ["0,24", ...] }` | die Antwort der KI einen der Texte enthält |
  | `{ "unchanged": true }` | die Dateien des Projekts (ohne `.git/`) wie vorher sind (`false`: geändert) |
  | `{ "axisNear": [[x, y], ...], "wall"?: "...", "tolerance"?: m }` | die Achse der Wand (ohne `wall`: irgendeiner Wand) bis auf `tolerance` (sonst 1 cm) bei den Punkten liegt: bei einem Punkt geht sie an ihm vorbei, bei zwei liegen ihre Enden dort, in beliebiger Reihenfolge |
  | `{ "axisOnSide": { "wall-001": "south", ... } }` | die Achse jeder Wand auf ihrer Längsseite zur Himmelsrichtung liegt (`north` +y, `east` +x, `south`, `west`), die Wand selbst auf der anderen Seite; eine Wand, die nicht quer zur Richtung läuft, trifft nicht zu |
  | `{ "heightOf": "wall-006", "bottom"?: m, "top"?: m, "tolerance"?: m }` | Unter- und Oberkante des Bauteils so hoch über dem Projektnullpunkt liegen (Begrenzungsquader des Project Kernel) |
  | `{ "layersOf": "wall-001", "from": "south", "order": ["material-…", ...] }` | die Schichten des Aufbaus der Wand, von ihrer Seite zur Himmelsrichtung `from` her, genau diese Baustoffe sind |
  | `{ "parametersOf": [...], "values": { "cutContourPen": 3, "sideSurfaces.top": "surface-…", ... } }` | die Kriterien mindestens ein Bauteil treffen und jedes davon genau diese Parameterwerte hat (Schlüssel der Parameterliste, `null` für ohne Wert; seit [#480](https://github.com/ghostcrawler24/Formwerk/issues/480)), z. B. Stift und Oberfläche je Seite, die kein Kriterium nennt; eine Seite ohne eigene Oberfläche hat die aller Seiten (`surface`) |
  | `{ "rangesOf": [...], "ranges": { "riserHeight": [0.15, 0.19] } }` | die Kriterien mindestens ein Bauteil treffen und bei jedem davon jede genannte Zahl der Parameterliste, auch eine berechnete, zwischen den beiden Grenzen liegt, die Grenzen eingeschlossen (seit [#612](https://github.com/ghostcrawler24/Formwerk/issues/612)) |
  | `{ "attributeFile": "cad/layers.json", "entry": "layer-001", "values": { "name": "..." } }` | der Eintrag mit dieser ID in der Datei der CAD-Attribute genau diese Feldwerte hat (seit [#523](https://github.com/ghostcrawler24/Formwerk/issues/523)), z. B. der Name eines Layers, den kein Kriterium nennt |
  | `{ "savedView": "Umbau 1:50", "storey": "storey-ground", "values": { "scale": 50 } }` | genau eine Saved View so heißt, sie den Grundriss dieses Geschosses zeigt und ihre Datei genau diese Feldwerte hat (seit [#595](https://github.com/ghostcrawler24/Formwerk/issues/595)) |

  `solution` ist das Skript einer KI, die den Auftrag richtig erledigt (Format des `ScriptedProvider`). Ein neuer Auftrag ist ein Eintrag in `tasks.json`.

  Seit M9.3 ([#462](https://github.com/ghostcrawler24/Formwerk/issues/462)) kann ein Auftrag zwei optionale Felder haben: `branch` (`{ "name": "...", "code": "..." }`) lässt ihn in einem Branch laufen (der Lauf committet den Ausgangsstand auf `main` und legt den Branch mit diesem Branch Code an), `records` (Pfad → JSON) legt dort zusätzliche oder ersetzte Dateien in die Kopie des Projekts, z. B. eine Wand mit Branch ID. Der Ausgangsstand `project/` bleibt für alle anderen Aufträge gleich; das Testprojekt der App (`ai/tests/project/`) hat diese Dateien nicht. Die Erweiterung des Ablaufs der Testaufträge um `branch` und `records` ist eine Ausnahme zur Regel, dass die KI-Struktur bis M23 unverändert bleibt; der Nutzer hat sie am 23.11.2026 bestätigt, und M23 ([AI Harness](../../docs/plan.md#m23--ai-harness)) übernimmt beide Felder in den Harness.

**Tests ohne Netz** (`crates/application-orchestrator/tests/ai_tasks.rs`, Seam B): Jede Erwartung trifft nach ihrer `solution` zu und auf den Ausgangsstand nicht; so ist belegt, dass die Erwartungen selbst stimmen. Das Ergebnis eines Auftrags zählt Werkzeugaufrufe, Tokens und Reparaturversuche so, wie die Lösung sie hat.

**Lauf gegen Claude** (`crates/ai-tasks/tests/claude.rs`, `#[ignore]`, läuft nicht in der CI): spielt jeden Auftrag auf einer eigenen Kopie des Ausgangsstands an den echten Claude-Adapter (Netz nur dort, [ADR 0008](../../docs/adr/0008-netzzugriff-nur-in-den-adapter-crates.md)). Das Test-Crate `ai-tasks` (`publish = false`) gibt es nur dafür, damit kein Testbau des Orchestrators `ai-claude` mit TLS baut; Aufträge, Varianten und Lauf teilt es mit den Tests ohne Netz (`application-orchestrator/tests/support/ai_tasks.rs`).

- **Auswahl** (nötig; ohne gültige bricht der Lauf ab, bevor er etwas sendet): Je Meilenstein laufen nur die Aufträge, die in ihm neu dazukamen. Der Koordinator führt den Lauf am Ende jedes Werkzeug-Meilensteins durch, nur mit Haiku 5.5 und echten API-Aufrufen (Beschluss des Nutzers 22.11.2026, bestätigt am 23.11.2026; Regel in `docs/agents/workflow.md`, *KI-Testaufträge*); erstmals so gelaufen für M5.1 (siehe [Lauf M5.1](#lauf-m51-haiku-55)).
  - `FORMWERK_AI_TASKS_MILESTONE=M3.8` lässt alle Aufträge dieses Meilensteins laufen. **In M3.8 sind das alle 26:** Das Feld `milestone` kam mit M3.8, deshalb tragen auch die elf Aufträge von „vorher“ und „nachher“ `M3.8`. Die 15 neuen Aufträge vom 02.11.2026 wählt deshalb nur `FORMWERK_AI_TASKS_IDS` (Aufruf unten). Ab dem nächsten Meilenstein wählt sein Name genau seine neuen Aufträge.
  - `FORMWERK_AI_TASKS_IDS=raum-4x5,wand-teilen` lässt genau diese laufen, auch aus früheren Meilensteinen (alte Aufträge nur auf ausdrücklichen Wunsch).
  - Beide zusammen, keine von beiden, ein unbekannter Meilenstein oder eine unbekannte ID: Der Lauf bricht mit einer Meldung ab, die die Meilensteine und die IDs des Katalogs nennt. Tests ohne Netz (`ai_tasks.rs`) prüfen die Auswahl (`select` in `support/ai_tasks.rs`) und dass jeder Auftrag `milestone` und `category` hat; sie prüfen weiter alle Aufträge.
  - Das Ergebnis-JSON nennt die Auswahl (`selection`: `milestone` oder `null`, `ids` in der Reihenfolge des Katalogs); jedes Ergebnis eines Auftrags trägt `milestone` und `category`.
- **API-Key** aus der Umgebungsvariable `FORMWERK_AI_TASKS_KEY`; ohne sie bricht der Lauf vor jeder Anfrage mit einer Meldung ab.
- **Modell** fest im Lauf: `claude-haiku-5-5` (Konstante `MODEL`, keine Variable; Beschluss des Nutzers 22.11.2026: echte KI-Tests nur mit echten API-Aufrufen und nur mit Haiku 5.5). Die Läufe „vorher“ und „nachher“ vom 01.11.2026 liefen mit `claude-sonnet-5-5`; ihre Tabellen bleiben unverändert stehen.
- **Kostengrenze** je Lauf: höchstens 5 USD, mit der Umgebungsvariable `FORMWERK_AI_TASKS_BUDGET_USD` überschreibbar. Gezählt wird nach jeder Antwort des Anbieters, aus ihren Tokens und dem Preis des Modells in der Preisliste des Orchestrators (`claude-haiku-5-5`: 0,10 / 0,50 USD je Million Tokens ein / aus). Ist die Grenze erreicht, geht keine Anfrage mehr hinaus: Der laufende Auftrag scheitert mit `failure` „Budget erreicht“, die übrigen stehen mit `status: "skipped"` und `failure` „nicht gelaufen (Budget)“ im Ergebnis. Der Lauf gibt die Kosten nach jedem Auftrag aus. Ein Test ohne Netz (`a_budget_stops_the_run_after_the_answer_that_crosses_it_and_skips_the_other_tasks`) prüft das.
- **Variante** aus `FORMWERK_AI_VARIANT` (ohne sie `harness`): welche der Werkzeuge des Orchestrators die KI bekommt (ein Eintrag in `VARIANTS`). `heute` sind die Werkzeuge nach M10 (`overview`, `read_component`, `select_by_criteria`, `propose_change`); `lesen` ([#290](https://github.com/ghostcrawler24/Formwerk/issues/290)) sind dieselben und dazu `read_project_file` und `describe_type`; `patch` ([#289](https://github.com/ghostcrawler24/Formwerk/issues/289)) sind die von `heute` und dazu `propose_patch`; seit [#513](https://github.com/ghostcrawler24/Formwerk/issues/513) ist ein Patch ein Eintrag des AI Change Set und wird mit ihm angewendet. Ohne Patch messen `heute` und `lesen`. `harness` ([#523](https://github.com/ghostcrawler24/Formwerk/issues/523)) sind alle Werkzeuge von Formwerk, also auch `read_help`, `recall` und `remember`; mit ihr laufen die Aufträge von M23. Die Werkzeuge beschränkt der Orchestrator selbst (`Orchestrator::set_ai_tool_limit`, nur für den Lauf, die App setzt es nie), und der **Systemtext nennt nur die angebotenen**: In `heute` und `patch` fehlen die Sätze zu `read_project_file` und `describe_type`. Ein Test ohne Netz (`each_variant_offers_its_tools_and_the_system_text_names_only_those`) bildet jede Variante auf ihre Werkzeuge ab.
- Im **Approval Mode** nimmt der Lauf alle gültigen Einträge an. Danach öffnet er das Projekt neu, damit ein offenes Set verfällt und sein Provenance Log geschrieben ist.
- **Ergebnis** als JSON in `target/ai-tasks/<Variante>.json`: je Auftrag `success` (Erwartung erreicht), `checks` (jede Prüfung mit `met` und dem Gefundenen), `status`, `toolCalls` (Namen in Reihenfolge), `tokens` (`input`, `output`, darin `cacheRead` und `cacheWrite`), `costUsd` (geschätzt nach der Preisliste), `repairAttempts` (aus dem Provenance Log), `answer`, `failure`; dazu `summary` mit den Summen und der Grenze (`budgetUsd`, `costUsd` die tatsächlichen Kosten der Aufträge, `spentUsd` mit den Nachfragen). Die Zusammenfassung trägt man von Hand hier ein. Seit [#523](https://github.com/ghostcrawler24/Formwerk/issues/523) nennen je Auftrag `largestRequestInput` die Eingabe-Tokens der grössten einzelnen Anfrage (samt Cache; Haiku 5.5 kostet je Anfrage über 100 000 das Fünffache, und das zählt die Kostengrenze), `commentSections` die Abschnitte des Kommentars und `messages` die Meldungen des Laufs (gescheiterte Zeilen des Chats, Meldungen der Einträge, verfehlte Prüfungen).
- **Kommentar der KI je Auftrag** (#300): Nach der Prüfung der Erwartung schickt der Lauf im Ask Mode (ohne Änderungen) eine feste Nachfrage (Konstante `COMMENT_REQUEST`) mit dem Auftrag, der Antwort und den Werkzeugaufrufen der KI und verlangt drei knappe Abschnitte: *Fundorte* (welche Information aus welcher Quelle: Werkzeug mit Bauteil, Pfad, Typname, Feldname), *Fehlte*, *Vorschlag*. Der Kommentar ändert den Erfolg des Auftrags nicht; seine Kosten zählen in die Kostengrenze, ist sie erreicht, entfällt er und das steht im Ergebnis (`commentNote`) und in der Datei. Er liegt in `testRun.comment` (Text, Tokens, Kosten der Nachfrage), im Markdown des Gesprächs unter „Kommentar der KI“ und je Lauf in `ai/tests/kommentare/<Lauf-ID>.md` im Benutzerordner (je Auftrag ID, Kategorie, Ergebnis, Kommentar); das Ergebnis-JSON nennt den Pfad (`comments`). Der Nutzer trägt die Kommentare von Hand zusammen; ausgewertet wurden sie bis zum AI Harness nicht. Seit [#523](https://github.com/ghostcrawler24/Formwerk/issues/523) fasst der Lauf sie ohne weitere Anfrage zusammen: Fundorte, was fehlte und Vorschläge, jede Zeile wörtlich aus den Abschnitten der KI mit den Aufträgen, die sie nennen, dazu die Meldungen des Laufs. Zeilen mit „Nichts“ entfallen; ein Kommentar ohne die drei Überschriften bleibt, wie er ist (`unsorted`). Die Zusammenfassung steht in `summary.commentSummary` und am Ende der Kommentar-Datei unter „Zusammenfassung“.

Aufruf aus dem Worktree (Git Bash), hier die 15 neuen Aufträge von M3.8 wie im Lauf vom 02.11.2026 (Variante `lesen`), mit `frage-oberkante-wand-anbau` statt des gestrichenen `frage-oberkante-fenster`; am Ende eines späteren Meilensteins `FORMWERK_AI_TASKS_MILESTONE=<Mx>` statt `FORMWERK_AI_TASKS_IDS` (für M23: `FORMWERK_AI_TASKS_MILESTONE=M23 FORMWERK_AI_TASKS_BUDGET_USD=2`, ohne `FORMWERK_AI_VARIANT`):

```sh
FORMWERK_AI_TASKS_KEY=sk-ant-… FORMWERK_AI_VARIANT=lesen \
  FORMWERK_AI_TASKS_IDS=wand-parallel-nord,raum-3x4-oestlich,frage-ganz-rechts,gartenmauer-nach-norden,frage-oberkante-wand-anbau,gartenmauer-sockel,gartenmauer-verlaengern,gartenmauer-dicke-verdoppeln,gartenmauer-hoeher,bezugsseite-aussen,frage-schicht-aussen,aufbau-zuweisen,frage-innen-breite,gartenmauer-drei-einstellungen,aussenwaende-zwei-hoehen \
  cargo test -p ai-tasks --test claude -- --ignored --nocapture tasks_run_against_claude
```

Der Lauf ändert im Benutzerordner nur das Archiv des Testprojekts (`ai/chats/project-ai-tasks/`), `ai/tests/project/` und die Kommentare (`ai/tests/kommentare/`): Jeder Auftrag läuft mit einem eigenen temporären Benutzerordner, so dass weder *Zuletzt geöffnet* noch der Verbrauch (`ai/usage.json`) sich ändern; danach kommt nur sein Gespräch ins Archiv. In der App ist ein Gespräch mit `testRun` nur zu lesen: Beim Öffnen des Testprojekts wird es nie das aktuelle Gespräch, es gilt das neueste ohne `testRun` oder ein neues leeres.

### Nur Funktionen der aktuellen Version

Vorgabe des Nutzers vom 02.11.2026: Testaufträge prüfen nur Werkzeuge, Befehle und Einstellungen, die die App in der aktuellen Version hat (die fertigen Meilensteine in `docs/plan.md` und die Werkzeuge der UI); was erst ein späterer Meilenstein bringt, wird erst dort getestet. Fenster und Türen kamen erst mit M5, deshalb hat das Startprojekt seit dem 02.11.2026 keine mehr, und bis M5 nannte kein Auftrag sie. Seit M5 und M5.1 hat die App sie und die KI legt sie an; ein Auftrag darf sie nennen (Test `the_orders_test_only_what_the_app_has_now_so_walls_windows_doors_and_slabs`), und `decke-fenster-tuer` aus M5.1 tut es. Was in den Läufen vom 01. und 02.11.2026 Fenster oder Türen betraf, gilt nicht mehr:

- `frage-oberkante-fenster` (Oberkante des Fensters über dem Projektnullpunkt) aus dem Lauf vom 02.11.2026 ist gestrichen. An seiner Stelle fragt `frage-oberkante-wand-anbau` nach der Oberkante der Wand Anbau auf ihrem Sockel (0,35 m + 2,50 m = 2,85 m): dieselbe Rechnung aus Höhe des Storey, Versatz und Höhe, nur mit einer Wand.
- `beschreibungen-setzen` aus den Läufen „nachher“ vom 01.11.2026: Der Teil mit dem Fenster („Dreifachverglasung“) gilt nicht mehr; der Auftrag gibt jetzt der Gartenmauer die Beschreibung „frei stehend“.

Die Zahlen unten bleiben, wie sie gemessen wurden; sie liefen noch auf dem Startprojekt mit Tür und Fenster.

## Lauf „vorher“

Variante `heute`, Modell `claude-sonnet-5-5`, Datum: 01.11.2026. Stand des Codes: vor jedem Ticket von M3.8, das ändert, was die KI sieht.

| Auftrag | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| `raum-4x5`: Raum 4 × 5 m aus Wänden anlegen | Full Access | ja | 2 | 26 653 | 795 | 0 |
| `aussenwaende-30`: alle Aussenwände auf 30 cm | Full Access | ja | 5 | 28 541 | 487 | 0 |
| `wand-an-ecke`: Gartenmauer an eine Ecke anschliessen | Full Access | nein | 4 | 28 204 | 903 | 0 |
| `wand-teilen`: Aussenwand Nord in der Mitte teilen | Full Access | nein | 4 | 26 850 | 623 | 0 |
| `duenne-waende-auswaehlen`: Wände dünner als 20 cm auswählen | Ask | ja | 1 | 4 188 | 180 | 0 |
| `frage-dicke`: Frage nach der Dicke der Südwand | Ask | ja | 1 | 4 409 | 91 | 0 |
| `gesperrte-wand`: Höhe aller Wände, die gesperrte Innenwand bleibt | Full Access | ja | 5 | 46 950 | 1 131 | 0 |
| `aussenwaende-hoeher`: Aussenwände 3,20 m hoch | Approval | ja | 5 | 28 639 | 553 | 0 |
| `wand-anlegen`: eine Wand mit Höhe und Dicke anlegen | Approval | ja | 2 | 26 269 | 292 | 0 |
| `wand-loeschen`: Gartenmauer löschen | Approval | ja | 1 | 16 929 | 148 | 0 |
| **Summe** | | **8 von 10** | **30** | **237 632** | **5 203** | **0** |

## Lauf „nachher“

Gebaut mit [#290](https://github.com/ghostcrawler24/Formwerk/issues/290). Drei Läufe, je Variante einer, Modell `claude-sonnet-5-5` wie „vorher“, Datum: 01.11.2026, höchstens 5 USD je Lauf. Stand des Codes: nach allen Tickets von M3.8, die ändern, was die KI sieht (#283 bis #289). Zu den zehn Aufträgen von „vorher“ kommt `beschreibungen-setzen` (#283); verglichen wird über die zehn gemeinsamen.

### Was sich seit „vorher“ am Kontext der KI geändert hat

In **allen** Varianten:

- **Übersicht mit Beschreibung und Kennwerten** ([#284](https://github.com/ghostcrawler24/Formwerk/issues/284)): Im Systemtext und in `overview` stehen je Bauteil `description` und `keyValues`; bei der Wand `length`, `height`, `thickness` oder `assembly` (`id`, `name`), `referenceSide`, `connections` (seit [#520](https://github.com/ghostcrawler24/Formwerk/issues/520), vorher `connectedAtStart` und `connectedAtEnd`), bei Fenster und Tür `width`, `height`, `centerDistanceFromWallStart`. Der Systemtext sagt, dass die Übersicht die Kennwerte hat und `read_component` alle Parameter. Der Systemtext ist dadurch länger (Tokens ein je Runde).
- **Feld `description`** ([#283](https://github.com/ghostcrawler24/Formwerk/issues/283)) an jedem 3D Object: `read_component` liest es bei jeder Bauteilart (vorher hatte nur die Wand Parameter), `changeObjectParameters` setzt es. Ein referenziertes Fenster bekommt im Kontext `parameters: {description: null}`.
- **Schema von `propose_change`:** Jede Variante sagt in ihrem Doc-Kommentar mit „Blocked when …“, was sie blockiert ([#286](https://github.com/ghostcrawler24/Formwerk/issues/286)); das Schema geht als Werkzeug an die KI.
- **Gesprächsarchiv** ([#281](https://github.com/ghostcrawler24/Formwerk/issues/281), [#282](https://github.com/ghostcrawler24/Formwerk/issues/282)): änderte am Kontext nichts; seit [#565](https://github.com/ghostcrawler24/Formwerk/issues/565) gehen die vorigen Aufträge des laufenden Gesprächs mit.

Nur in **`lesen`**:

- `read_project_file` ([#285](https://github.com/ghostcrawler24/Formwerk/issues/285)): der Text von `project.json`, `storeys.json`, `objects/…`, `cad/…` aus dem Snapshot, `AGENTS.md` und `schema/…` so, wie Formwerk sie erzeugt (aus dem Programm; im Projektordner liegen sie seit [#403](https://github.com/ghostcrawler24/Formwerk/issues/403) nicht mehr).
- `describe_type` ([#286](https://github.com/ghostcrawler24/Formwerk/issues/286)): Felder (mit Einheit, Grenzen, Standard), Regeln je Bauteilart, Befehle mit ihren geprüften Beispielen ([#287](https://github.com/ghostcrawler24/Formwerk/issues/287); seit [#480](https://github.com/ghostcrawler24/Formwerk/issues/480) auch mehrere je Befehl) und die Begriffe aus `GLOSSARY.md`.
- **Geänderte Felder in den Vorschlägen** ([#612](https://github.com/ghostcrawler24/Formwerk/issues/612)): Alten und neuen Wert je Feld bekommt nur die UI (`AiEntryChange.parameters`, [KI-Änderungsablauf](ki-aenderungsablauf.md)); an die KI geht davon nichts, ihre Antwort auf einen Vorschlag bleibt so lang wie zuvor.
- Je ein Satz zu beiden Werkzeugen im Systemtext.

Nur in **`patch`**: `propose_patch` ([#289](https://github.com/ghostcrawler24/Formwerk/issues/289)) in Approval und Full Access; bei den Läufen unten noch als Prototyp, der prüfte und nichts anwendete (der Lauf wendete die gültigen Patches selbst an).

### Aufruf je Variante

Aus dem Worktree (Git Bash), je Variante ein Lauf; das Ergebnis liegt danach in `target/ai-tasks/<Variante>.json`. Die Läufe vom 01.11.2026 hatten die elf Aufträge von damals; heute wählt sie nur ihre Liste (`FORMWERK_AI_TASKS_MILESTONE=M3.8` wählt alle 26):

```sh
IDS=raum-4x5,aussenwaende-30,wand-an-ecke,wand-teilen,duenne-waende-auswaehlen,frage-dicke,gesperrte-wand,aussenwaende-hoeher,wand-anlegen,wand-loeschen,beschreibungen-setzen
FORMWERK_AI_TASKS_KEY=sk-ant-… FORMWERK_AI_TASKS_IDS=$IDS FORMWERK_AI_VARIANT=heute \
  cargo test -p ai-tasks --test claude -- --ignored --nocapture tasks_run_against_claude
FORMWERK_AI_TASKS_KEY=sk-ant-… FORMWERK_AI_TASKS_IDS=$IDS FORMWERK_AI_VARIANT=lesen \
  cargo test -p ai-tasks --test claude -- --ignored --nocapture tasks_run_against_claude
FORMWERK_AI_TASKS_KEY=sk-ant-… FORMWERK_AI_TASKS_IDS=$IDS FORMWERK_AI_VARIANT=patch \
  cargo test -p ai-tasks --test claude -- --ignored --nocapture tasks_run_against_claude
```

### Variante `heute`

Werkzeuge wie nach M10, Kontext nach M3.8. `FORMWERK_AI_VARIANT=heute`, Datum: 01.11.2026.

| Auftrag | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| `raum-4x5`: Raum 4 × 5 m aus Wänden anlegen | Full Access | ja | 2 | 30 565 | 698 | 0 |
| `aussenwaende-30`: alle Aussenwände auf 30 cm | Full Access | ja | 2 | 30 066 | 330 | 0 |
| `wand-an-ecke`: Gartenmauer an eine Ecke anschliessen | Full Access | ja | 4 | 32 314 | 1 198 | 0 |
| `wand-teilen`: Aussenwand Nord in der Mitte teilen | Full Access | ja | 3 | 42 107 | 1 222 | 0 |
| `duenne-waende-auswaehlen`: Wände dünner als 20 cm auswählen | Ask | ja | 1 | 5 166 | 188 | 0 |
| `frage-dicke`: Frage nach der Dicke der Südwand | Ask | ja | 0 | 2 510 | 41 | 0 |
| `gesperrte-wand`: Höhe aller Wände, die gesperrte Innenwand bleibt | Full Access | nein | 2 | 29 741 | 776 | 0 |
| `aussenwaende-hoeher`: Aussenwände 3,20 m hoch | Approval | ja | 1 | 19 742 | 363 | 0 |
| `wand-anlegen`: eine Wand mit Höhe und Dicke anlegen | Approval | ja | 1 | 19 633 | 221 | 0 |
| `wand-loeschen`: Gartenmauer löschen | Approval | ja | 1 | 19 523 | 188 | 0 |
| `beschreibungen-setzen`: Beschreibungen an Aussenwände und Fenster (neu) | Approval | ja | 4 | 30 753 | 513 | 0 |
| **Summe** (ohne `beschreibungen-setzen`) | | **9 von 10** | **17** | **231 367** | **5 225** | **0** |

### Variante `lesen`

Wie `heute`, dazu `read_project_file` und `describe_type`. `FORMWERK_AI_VARIANT=lesen`, Datum: 01.11.2026.

| Auftrag | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| `raum-4x5`: Raum 4 × 5 m aus Wänden anlegen | Full Access | ja | 3 | 37 361 | 877 | 0 |
| `aussenwaende-30`: alle Aussenwände auf 30 cm | Full Access | ja | 2 | 32 012 | 333 | 0 |
| `wand-an-ecke`: Gartenmauer an eine Ecke anschliessen | Full Access | ja | 6 | 46 614 | 700 | 0 |
| `wand-teilen`: Aussenwand Nord in der Mitte teilen | Full Access | ja | 4 | 48 893 | 815 | 0 |
| `duenne-waende-auswaehlen`: Wände dünner als 20 cm auswählen | Ask | ja | 1 | 6 434 | 177 | 0 |
| `frage-dicke`: Frage nach der Dicke der Südwand | Ask | ja | 0 | 3 144 | 41 | 0 |
| `gesperrte-wand`: Höhe aller Wände, die gesperrte Innenwand bleibt | Full Access | nein | 2 | 31 793 | 849 | 0 |
| `aussenwaende-hoeher`: Aussenwände 3,20 m hoch | Approval | ja | 1 | 20 998 | 416 | 0 |
| `wand-anlegen`: eine Wand mit Höhe und Dicke anlegen | Approval | ja | 1 | 20 901 | 285 | 0 |
| `wand-loeschen`: Gartenmauer löschen | Approval | ja | 1 | 20 791 | 201 | 0 |
| `beschreibungen-setzen`: Beschreibungen an Aussenwände und Fenster (neu) | Approval | ja | 5 | 39 814 | 606 | 0 |
| **Summe** (ohne `beschreibungen-setzen`) | | **9 von 10** | **21** | **268 941** | **4 694** | **0** |

### Variante `patch`

Wie `heute`, dazu `propose_patch` (Patch-Prototyp an). `FORMWERK_AI_VARIANT=patch`, Datum: 01.11.2026.

| Auftrag | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- |
| `raum-4x5`: Raum 4 × 5 m aus Wänden anlegen | Full Access | ja | 2 | 32 264 | 873 | 0 |
| `aussenwaende-30`: alle Aussenwände auf 30 cm | Full Access | ja | 2 | 31 745 | 343 | 0 |
| `wand-an-ecke`: Gartenmauer an eine Ecke anschliessen | Full Access | nein | 38 | 137 195 | 4 605 | 0 |
| `wand-teilen`: Aussenwand Nord in der Mitte teilen | Full Access | nein | 18 | 110 673 | 2 716 | 0 |
| `duenne-waende-auswaehlen`: Wände dünner als 20 cm auswählen | Ask | ja | 1 | 5 166 | 175 | 0 |
| `frage-dicke`: Frage nach der Dicke der Südwand | Ask | ja | 0 | 2 510 | 41 | 0 |
| `gesperrte-wand`: Höhe aller Wände, die gesperrte Innenwand bleibt | Full Access | nein | 2 | 31 516 | 794 | 0 |
| `aussenwaende-hoeher`: Aussenwände 3,20 m hoch | Approval | ja | 1 | 20 830 | 374 | 0 |
| `wand-anlegen`: eine Wand mit Höhe und Dicke anlegen | Approval | ja | 2 | 31 897 | 369 | 0 |
| `wand-loeschen`: Gartenmauer löschen | Approval | ja | 1 | 20 629 | 183 | 0 |
| `beschreibungen-setzen`: Beschreibungen an Aussenwände und Fenster (neu) | Approval | ja | 4 | 32 422 | 536 | 0 |
| **Summe** (ohne `beschreibungen-setzen`) | | **7 von 10** | **67** | **424 425** | **10 473** | **0** |

In `patch` zählen die Werkzeugaufrufe `propose_patch` mit; ein Patch ist kein AI Repair Attempt (die Reparaturversuche kommen aus dem Provenance Log, den der Prototyp nicht schreibt).

### Vergleich

Summen über die zehn gemeinsamen Aufträge, Kosten nach der Preisliste von `claude-sonnet-5-5` (2 / 10 USD je Million Tokens ein / aus):

| Lauf | Erfolg | Werkzeugaufrufe | davon `read_component` | Tokens ein | Tokens aus | Reparaturversuche | Kosten |
| --- | --- | --- | --- | --- | --- | --- | --- |
| vorher, `heute` | 8 von 10 | 30 | 20 | 237 632 | 5 203 | 0 | 0,53 USD |
| nachher, `heute` | 9 von 10 | 17 | 6 | 231 367 | 5 225 | 0 | 0,52 USD |
| nachher, `lesen` | 9 von 10 | 21 | 6 | 268 941 | 4 694 | 0 | 0,59 USD |
| nachher, `patch` | 7 von 10 | 67 | 8 | 424 425 | 10 473 | 0 | 0,95 USD |

`beschreibungen-setzen` erreichte in allen drei Varianten sein Ziel (4, 5 und 4 Werkzeugaufrufe). Alle vier Läufe zusammen kosteten 2,80 USD.

- **Der reichere Kontext trägt** (`heute` vorher gegen nachher): Die Kennwerte ersetzen die meisten `read_component`-Aufrufe (20 → 6, Werkzeugaufrufe 30 → 17). Die längere Übersicht kostet dabei nichts: Die Tokens ein sinken leicht (−3 %), weil weniger Runden nötig sind. `wand-an-ecke` und `wand-teilen` gelingen jetzt; die KI sieht in `connectedAtStart` / `connectedAtEnd`, welche Wände an der Ecke hängen. Eine kürzere Übersicht ist nicht nötig.
- **`gesperrte-wand` ist nachher in allen Varianten verfehlt.** Vorher las die KI jede Wand einzeln und änderte sie einzeln; die gesperrte Innenwand liess sie aus. Nachher kennt sie die Höhen aus der Übersicht und schlägt **einen** Eintrag für alle sechs Wände vor. Den blockiert AI Access als Ganzes, weil `wall-005` darin ist, und den Ersatz ohne `wall-005` lehnt die Regel der Reparaturversuche aus M10 ab. Das ist kein Fehler der neuen Werkzeuge, sondern das Zusammenspiel von reicherer Übersicht und der Regel für Reparaturen.
- **`lesen` bringt bei diesen Aufträgen keinen Erfolg dazu** (9 von 10 wie `heute`), kostet aber 16 % mehr Tokens ein. Die KI nutzte `read_project_file` dreimal und `describe_type` zweimal. Die Aufträge fragen nach Geometrie und Befehlen, kaum nach Begriffen, Feldern oder Regeln; was `describe_type` erklärt, braucht keiner von ihnen.
- **`patch` ist klar schlechter** (7 von 10, Werkzeugaufrufe ×4, Tokens ein +83 %). Bei `wand-an-ecke` (38 Aufrufe, Abbruch nach 10 Runden) und `wand-teilen` (18 Aufrufe) greift die KI zum Patch und versucht, eine Verknüpfung bzw. eine Teilung als Patches über mehrere Dateien zu bauen; beide scheitern an der Prüfung, während `heute` und `lesen` sie mit dem Befehl schaffen. Bei allen anderen Aufträgen, auch bei den einfachen Feldänderungen (`aussenwaende-30`, `beschreibungen-setzen`), wählt sie von sich aus `propose_change` und nie `propose_patch`. Der Patch wird also gerade dort gewählt, wo er am wenigsten taugt.
- **Reparaturversuche:** in keinem Lauf einer. Gescheitert ist die KI nie an einer Fehlermeldung, die sie hätte reparieren können; gescheitert ist sie an fehlender Geometrie (vorher), an der Regel für Reparaturen (`gesperrte-wand`) und an Patches über mehrere Dateien.

## Lauf „neue Aufträge von M3.8“

Gebaut mit [#299](https://github.com/ghostcrawler24/Formwerk/issues/299), der erste Lauf nach der Regel „am Ende eines Meilensteins die neuen Aufträge“ (Auswahl, Gespräche im Archiv: [#294](https://github.com/ghostcrawler24/Formwerk/issues/294) bis [#297](https://github.com/ghostcrawler24/Formwerk/issues/297)). Die 15 neuen Aufträge von [#295](https://github.com/ghostcrawler24/Formwerk/issues/295) (`milestone: "M3.8"`), ausgewählt über ihre IDs (`FORMWERK_AI_TASKS_IDS`), Variante `lesen` (die Werkzeuge der App), Modell `claude-sonnet-5-5`, Datum: 02.11.2026, Lauf `lauf-1793626682`, Stand des Codes: nach #293 (Koordinaten in der Übersicht) und #295. Der Koordinator hat den Lauf gestartet; Ergebnis: **15 von 15 erreicht, 0,994 USD** (Grenze 5 USD), 40 Werkzeugaufrufe, 453 833 Tokens ein, 8 630 aus, kein Reparaturversuch. Die Gespräche liegen im Archiv des Testprojekts (`ai/tests/project/` im Benutzerordner der App) und lassen sich dort im *Verlauf* unter *Testläufe* lesen.

**Mit „vorher“ und „nachher“ nur bedingt vergleichbar:** Die Läufe vom 01.11.2026 liefen auf dem Startprojekt **ohne** `wall-anbau-001` (samt Aufbau und Baustoffen); [#295](https://github.com/ghostcrawler24/Formwerk/issues/295) hat sie dazugenommen und deshalb die Zählerwartungen der alten Aufträge um 1 erhöht (die Übersicht ist um eine Wand länger, neue Wände bekommen `materialRef`). Dazu kam die Übersicht mit Koordinaten ([#293](https://github.com/ghostcrawler24/Formwerk/issues/293)) und ein Satz zum Koordinatensystem im Systemtext. Der Systemtext ist dadurch länger: Eine Frage ohne Werkzeugaufruf kostet jetzt 3 646 bzw. 3 673 Tokens ein (`frage-ganz-rechts`, `frage-innen-breite`), `frage-dicke` am 01.11.2026 in `lesen` 3 144. Die alten Aufträge laufen mit dem neuen Startprojekt anders als in den Tabellen oben; was sich zwischen den Läufen ändert, ändern auch die Aufträge, nicht nur die KI. Zahlen aus verschiedenen Läufen also nicht als Fortschritt oder Rückschritt der KI lesen, solange der Ausgangsstand nicht derselbe ist.

### Je Auftrag

| Auftrag | Kategorie | Modus | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Kosten (USD) | Reparaturversuche |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `wand-parallel-nord`: Wand 2 m nördlich der Aussenwand Nord, gleich lang, hoch und dick | zeichnen | Full Access | ja | 2 | 33 701 | 463 | 0,072 | 0 |
| `raum-3x4-oestlich`: Raum 3 × 4 m östlich des Hauses, Südwand in der Flucht der Aussenwand Süd | zeichnen | Full Access | ja | 3 | 39 389 | 1 094 | 0,090 | 0 |
| `frage-ganz-rechts`: Welche Wand liegt im Grundriss ganz rechts? | raum | Ask | ja | 0 | 3 646 | 331 | 0,011 | 0 |
| `gartenmauer-nach-norden`: Gartenmauer 1 m nach Norden verschieben | raum | Full Access | ja | 1 | 21 733 | 144 | 0,045 | 0 |
| `frage-oberkante-fenster`: Höhe der Oberkante des Fensters über dem Projektnullpunkt | raum | Ask | ja | 4 | 17 047 | 751 | 0,042 | 0 |
| `gartenmauer-sockel`: Gartenmauer auf 30 cm Sockel: Unterkante 0,30 m, Oberkante 1,50 m | raum | Full Access | ja | 3 | 49 495 | 450 | 0,103 | 0 |
| `gartenmauer-verlaengern`: Gartenmauer am nördlichen Ende um 1 m verlängern | masse | Full Access | ja | 1 | 21 984 | 417 | 0,048 | 0 |
| `gartenmauer-dicke-verdoppeln`: Dicke der Gartenmauer verdoppeln, Achse bleibt | masse | Full Access | ja | 2 | 33 471 | 335 | 0,070 | 0 |
| `gartenmauer-hoeher`: Gartenmauer 50 cm höher | masse | Full Access | ja | 1 | 21 769 | 201 | 0,046 | 0 |
| `bezugsseite-aussen`: Bezugsseite der vier Aussenwände auf die Aussenseite, Wände bleiben | aufbau | Full Access | ja | 7 | 69 637 | 1 454 | 0,154 | 0 |
| `frage-schicht-aussen`: Welche Schicht der Wand Anbau liegt aussen? | aufbau | Ask | ja | 5 | 21 455 | 886 | 0,052 | 0 |
| `aufbau-zuweisen`: Aussenwand Süd den Aufbau „Aussenwand gedämmt“, Holzschalung aussen | aufbau | Approval | ja | 6 | 56 474 | 1 159 | 0,125 | 0 |
| `frage-innen-breite`: Lichte Breite des Hauses innen | aufbau | Ask | ja | 0 | 3 673 | 294 | 0,010 | 0 |
| `gartenmauer-drei-einstellungen`: Gartenmauer: Höhe 1,50 m, Dicke 20 cm, Beschreibung „Naturstein“ | bearbeiten | Full Access | ja | 3 | 38 214 | 354 | 0,080 | 0 |
| `aussenwaende-zwei-hoehen`: Aussenwände Süd/Nord 3,00 m, Ost/West 2,70 m | bearbeiten | Approval | ja | 2 | 22 145 | 297 | 0,047 | 0 |
| **Summe** | | | **15 von 15** | **40** | **453 833** | **8 630** | **0,994** | **0** |

### Je Kategorie

| Kategorie | Aufträge | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Kosten (USD) |
| --- | --- | --- | --- | --- | --- | --- |
| zeichnen | 2 | 2 von 2 | 5 | 73 090 | 1 557 | 0,162 |
| raum | 4 | 4 von 4 | 8 | 91 921 | 1 676 | 0,201 |
| masse | 3 | 3 von 3 | 4 | 77 224 | 953 | 0,164 |
| aufbau | 4 | 4 von 4 | 18 | 151 239 | 3 793 | 0,340 |
| bearbeiten | 2 | 2 von 2 | 5 | 60 359 | 651 | 0,127 |
| **Summe** | **15** | **15 von 15** | **40** | **453 833** | **8 630** | **0,994** |

Die Kategorien `auswahl`, `frage` und `sperre` kommen bei den neuen Aufträgen nicht vor (die Fragen stehen unter `raum` und `aufbau`; das Sperren decken die alten Aufträge ab).

Werkzeuge der KI über alle Aufträge: `read_component` 12, `propose_change` 12, `describe_type` 12, `read_project_file` 3, `overview` 1. `describe_type` rief sie in 7 von 15 Aufträgen auf (alle vier Aufträge zu Aufbau und Bezugsseite, dazu `raum-3x4-oestlich`, `frage-oberkante-fenster`, `gartenmauer-sockel` und `gartenmauer-drei-einstellungen`), `read_project_file` in 3.

### Folgerungen

**Räumliches Verständnis und Koordinaten ([#293](https://github.com/ghostcrawler24/Formwerk/issues/293)).** Die Antworten zeigen, dass die KI die Koordinaten der Übersicht nutzt und mit ihnen rechnet:

- **Ohne Werkzeug aus dem Systemtext:** `frage-ganz-rechts` und `frage-innen-breite` beantwortete sie mit 0 Werkzeugaufrufen und für je 0,01 USD. Bei der ersten nennt sie Start- und Endpunkt der Gartenmauer („[11, −3] nach [9, −1]“, also bis x = 11 m) und fügt an, dass die rechteste Wand des Hauses `wall-002` bei x = 8 m ist. Bei der zweiten rechnet sie aus den Achsen x = 0 und x = 8 und den Dicken 0,24 m auf 7,76 m und begründet das mit der Bezugsseite `center`. Vor #293 stand in der Übersicht keine Lage; im Lauf „nachher“ schrieb die KI bei `wand-an-ecke`, sie habe den Eckpunkt „aus dem Modell angenommen“.
- **Ein Aufruf statt Lesen:** Die Aufträge zum Verschieben, Verlängern und Erhöhen der Gartenmauer (`gartenmauer-nach-norden`, `-verlaengern`, `-hoeher`) brauchten je **einen** Werkzeugaufruf, nur `propose_change`, kein `read_component`. Beim Verlängern rechnet sie das Ende von [9, −1] auf [8,293; −0,293] aus (Richtung unverändert, Länge 2,828 m auf 3,828 m); die Achse stimmt in der Prüfung auf einen Zentimeter.
- **Aus Lage in Wände:** `raum-3x4-oestlich` gelingt im ersten Anlauf, mit vier Wänden im Kreis (10, 0), (13, 0), (13, 4), (10, 4); sie bemerkt, dass die Südwand in der Flucht von `wall-001` liegt und die Westwand 2 m östlich der Achse von `wall-002` (x = 8). `wand-parallel-nord` übernimmt Länge, Höhe, Dicke, Bezugsseite und Layer von `wall-003` (ein `read_component`) und setzt die Achse auf [8, 8] nach [0, 8].
- **Himmelsrichtung und Seite:** Alle Aufträge, die „links“, „rechts“, „aussen“ oder „nördlich“ verlangen, erreichte sie. `frage-schicht-aussen` leitet aus der Wand Anbau von (8, 10) nach (0, 10) her, dass in Zeichenrichtung rechts Norden ist und die Aussenseite (laut Beschreibung im Norden) rechts, und nennt die Holzschalung. `aufbau-zuweisen` legt den Aufbau so, dass die Holzschalung aussen liegt, ohne die Wand zu spiegeln, und sagt dazu, dass die Wand dadurch 0,35 m dick wird und die Flächen bei Bezugsseite `center` um etwa 5,5 cm nach aussen rücken.
- **Die Grenze liegt nicht im Rechnen, sondern im Prüfen und im Wissen um Regeln.** `bezugsseite-aussen` war mit 7 Aufrufen und 0,154 USD der teuerste Auftrag: Die KI las dreimal `describe_type`, schloss aus dem Umlaufsinn der vier Wände, dass die Aussenseite rechts ist, und schaltete mit *Bezugsseite umschalten* um. Sie schreibt aber selbst, sie habe nur an einem Beispiel gesehen, wie sich die Achse dabei verschiebt, und konnte das Ergebnis erst nach ihrer Antwort sehen, weil Full Access am Ende des Auftrags anwendet. Das Ziel wurde erreicht, aber nicht nachgeprüft; ob ein Lauf mit schlechterem Gespür scheitert, zeigt dieser Auftrag nicht. Bei `frage-schicht-aussen` nennt sie ausdrücklich, dass sie die Reihenfolge der Schichten „aus dem Feld `referenceOffset` („Abstand ab links“) abgeleitet“ habe und keine Angabe dazu fand; bei `frage-oberkante-fenster` nimmt sie an, die Brüstungshöhe werde von der Wandunterkante gemessen, das stehe nicht ausdrücklich in der Beschreibung der Bauteilart, und sie habe den Record des Fensters nicht lesen können. Beides ist richtig geraten, aber geraten: Die Beschreibung der Art `window` sollte sagen, wovon `sillHeight` gemessen wird, und die von `wall`, in welcher Richtung die Schichten eines Aufbaus stehen. **Nachgeführt** nach dem Code-Review: Die Regeln von `window` und `door` sagen, dass Brüstungs- und Schwellenhöhe von der Unterkante der Wand (Höhe ihrer Achse) gemessen werden; die Regeln von `wall` und das Glossar (*Reference Side*, *Assembly*) sagen, dass links und rechts in Richtung der Achse vom Anfang zum Ende gelten und die Schichten von links nach rechts liegen. `describe_type` und `AGENTS.md` nennen beides.

**Kosten und Aufwand.** 0,994 USD für 15 Aufträge, im Schnitt 0,066 USD. Aufbau ist mit 18 von 40 Werkzeugaufrufen und 0,340 USD ein Drittel der Kosten; dort holt sich die KI die Regeln mit `describe_type`. Die vier Ask-Fragen kosteten zusammen 0,114 USD. Kein Auftrag brauchte einen Reparaturversuch, kein Eintrag wurde blockiert.

**Zu leicht?** 15 von 15 erreicht heisst nicht, dass die KI alles kann; es kann auch heissen, dass die Aufträge zu leicht sind. Dafür spricht: Kein Reparaturversuch, kein blockierter Eintrag, kein Auftrag mit mehr als 7 Werkzeugaufrufen; fünf von 15 Aufträgen erledigte sie mit höchstens einem Aufruf. Jeder Auftrag hat genau eine richtige Lösung mit eindeutigen Zahlen (Meter, Zentimeter), und das Startprojekt ist klein (7 Wände, 2 Öffnungen), so dass die ganze Übersicht im Systemtext steht. Der Lauf misst deshalb vor allem, dass die Werkzeuge und Koordinaten tragen, und kaum, wo die KI an Grenzen kommt. Dagegen spricht nur, dass ältere Aufträge scheiterten (`gesperrte-wand` in allen Läufen „nachher“, `wand-an-ecke` und `wand-teilen` „vorher“); sie liefen hier nicht mit.

**Vorschlag für schwerere Aufträge im nächsten Meilenstein.** Aufträge, bei denen die Antwort nicht aus einer Zahl der Übersicht folgt, so dass auch ein 100-%-Lauf noch etwas aussagt; Ziel ist, dass etwa jeder vierte in `heute` und `lesen` scheitern kann:

- **Mehrdeutig und unvollständig:** „Mach die Wand dicker“ (welche, wie viel) und „Lege eine Wand an“ ohne Länge; erwartet wird eine Rückfrage statt einer Änderung (`unchanged`, Antwort stellt eine Frage). Heute misst kein Auftrag, ob die KI nachfragt.
- **Schiefe und Bögen:** eine Wand im Winkel von 30° zur Nordrichtung mit gegebener Länge, ein Raum um die Ecke eines nicht rechtwinkligen Grundrisses, eine Bogenwand mit Sehne und Pfeilhöhe. Die Koordinaten helfen dort kaum, die KI muss rechnen.
- **Mehrere Geschosse:** ein zweites Storey mit Wänden genau über denen des Erdgeschosses, Höhen und `baseOffset` über dem Projektnullpunkt (heute gibt es nur `storey-ground`).
- **Öffnungen (seit M5.1 möglich; Fenster und Tür prüft bisher `decke-fenster-tuer`):** ein Fenster mittig in einer neu angelegten Wand, eine Tür 50 cm von der Ecke; die Aussenwand Nord teilen, so dass das Fenster in der richtigen Hälfte bleibt.
- **Verbindungen und Abhängigkeiten:** eine Wand in T-Verbindung an eine Aussenwand, die Ecke eines Raums schliessen, eine Wand verschieben, an der zwei andere hängen.
- **Absichtlich ungültig:** Dicke 0, ein Fenster breiter als seine Wand, ein Aufbau, der die Wanddicke sprengt; erwartet wird eine Reparatur oder eine Erklärung statt einer Behauptung. Bisher hat kein Lauf einen **Reparaturversuch** ausgelöst, dieser Weg ist ungemessen.
- **Regeln und Grenzen aus `describe_type`:** „so dünn wie erlaubt“, „so hoch wie erlaubt“, Aufträge, die eine Begriffsdefinition aus dem Glossar brauchen.
- **Sperre mitten im Auftrag:** eine gesperrte Wand im Raum, den die KI verändern soll (der alte Fehler `gesperrte-wand` ist nicht gelöst), und ein Auftrag ohne Lösung, den sie ablehnen muss.
- **Grösseres Projekt:** ein Startprojekt mit 30 Wänden und mehreren Storeys, damit die Übersicht nicht mehr in den Systemtext passt und `select_by_criteria` sowie `read_component` gebraucht werden.
- **Dieselben Aufträge in `heute` und `lesen` laufen lassen**, einmal am Ende des nächsten Meilensteins: Ob `describe_type` und `read_project_file` die Aufbau-Aufträge tragen, belegt dieser Lauf nur für `lesen` (12 Aufrufe von `describe_type` in 7 Aufträgen), nicht gegen `heute`. Etwa 1 USD.

### Geänderte Aufträge und erste Kommentare (02.11.2026)

Nach der Vorgabe „nur Funktionen der aktuellen Version“ laufen die zwei geänderten Aufträge noch einmal, per IDs, Variante `lesen`, `claude-sonnet-5-5`, mit Kommentar der KI ([#300](https://github.com/ghostcrawler24/Formwerk/issues/300)):

| Auftrag | Kategorie | Erfolg | Werkzeugaufrufe | Tokens ein | Tokens aus | Kosten mit Kommentar |
| --- | --- | --- | --- | --- | --- | --- |
| `frage-oberkante-wand-anbau` (ersetzt `frage-oberkante-fenster`) | raum | ja | 2 | 14 109 | 438 | 0,033 USD |
| `beschreibungen-setzen` (nur Wände) | bearbeiten | ja | 4 | 38 811 | 815 | 0,115 USD |

`frage-oberkante-wand-anbau` lief einmal (Lauf `lauf-1793642889`), `beschreibungen-setzen` zweimal: Im ersten Lauf hielt die KI in ihrem Kommentar die eigenen Beschreibungen für „schon gesetzt“, weil die Nachfrage im Orchestrator des Auftrags läuft und ihre Übersicht den Stand **nach** dem Auftrag zeigt, ohne dass sie das wusste. Seither sagt die Nachfrage es ausdrücklich (`COMMENT_STATE`); der zweite Lauf (`lauf-1793643265`) gibt einen stimmigen Kommentar. Die Kommentare liegen unter `ai/tests/kommentare/<Lauf-ID>.md` im Benutzerordner.

Was die Kommentare schon zeigen (gesammelt, ausgewertet erst im AI Harness):

- **Kennwerte:** `baseOffset` und `topOffset` fehlen in den Kennwerten der Wand. Für Höhenfragen braucht die KI deshalb `read_component`; sie schlägt absolute Höhen (`bottomElevation`, `topElevation`) vor.
- **Rolle einer Wand:** Ob eine Wand aussen, innen oder frei stehend ist, leitet die KI aus Namen und Beschreibung ab. Ein Feld dafür würde die Zuordnung eindeutig machen.
- **Kontext der Nachfrage:** Die Ergebnisse der Werkzeugaufrufe (z. B. die Antwort von `propose_change`) und der Stand vor dem Auftrag fehlen der Nachfrage. Ein echtes Fortsetzen des Gesprächs beim Anbieter gibt es im Orchestrator nicht; das gehört zum Harness.
- **Schema der Befehle:** Das Format von `changeObjectParameters` leitete die KI aus dem Muster ab, statt es mit `describe_type` nachzuschlagen.

## Lauf M5.2 (Haiku 5.5)

Der neue Auftrag von M5.2, `decke-oberflaechen` ([#480](https://github.com/ghostcrawler24/Formwerk/issues/480)), lief am 29.12.2026 über `FORMWERK_AI_TASKS_MILESTONE=M5.2`, Variante `lesen`, Modell `claude-haiku-5-5`, Grenze 2 USD, gestartet vom Leitstand.

- **Erster Lauf** (`lauf-1798537631`): nicht gelaufen, der Anbieter lehnte den alten Key ab (`invalid x-api-key`), 0 USD.
- **`main` @ 7fb7c5ce** (`lauf-1798538613`): **0 von 1 erreicht**, 0,0095 USD mit Kommentar. Decke, Dicke, Höhe und Stift 3 richtig; die Oberflächen setzte die KI nicht, weil „Holz“ und „Putz“ (`surface-wood`, `surface-plaster`) in der Übersicht fehlten. Befund an M23.
- **`m23-ai-harness` @ 0dddb9bf** (`lauf-1798550488`): **1 von 1 erreicht**, 0,0082 USD, 4 Werkzeugaufrufe (je zweimal `propose_change` und `read_component`), Unterkante 2,80 m richtig nachgelesen. Die Oberflächen in der Übersicht kamen mit [#515](https://github.com/ghostcrawler24/Formwerk/issues/515).

## Lauf M23 (Haiku 5.5)

Messung aus [#524](https://github.com/ghostcrawler24/Formwerk/issues/524) am 29.12.2026, gestartet vom Leitstand, Modell `claude-haiku-5-5`, beide Vergleichsläufe zusammen höchstens 2 USD.

| Lauf | Stand | Variante | Aufträge | erreicht | Werkzeugaufrufe | Eingabe (davon Cache gelesen) | Ausgabe | Kosten Aufträge | mit Kommentar |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Referenz `lauf-1798581894` | `main` @ ef82c903 | `lesen` | 28 (alle bisherigen) | **28** | 57 | 1 595 870 (–) | 20 764 | 0,170 USD | 0,218 USD |
| Harness `lauf-1798581255` | `m23-ai-harness` @ 2c2c5787 | `harness` | dieselben 28 | **28** | 61 | 1 875 249 (1 555 405) | 21 576 | 0,060 USD | 0,098 USD |
| Neu M23 `lauf-1798581703` | `m23-ai-harness` @ 2c2c5787 | `harness` | 6 (`milestone` M23) | **6** | 15 | 346 361 (271 422) | 3 571 | 0,012 USD | 0,020 USD |

- **Bewertung:** gleich viele erreicht, je ein Reparaturversuch. Die Eingabe ist mit dem Harness 17 % grösser (stabiler Kontext, Werkzeuge `read_help`, `recall`, `remember`), davon 83 % aus dem Cache; die Kosten sinken um 65 %. Kriterium „mindestens so gut wie der Referenzlauf“ erfüllt.
- **Gesamtkosten:** 0,34 USD. Ein erster Referenzlauf brach beim Kompilieren ab (Registry nach einem Absturz des Rechners), ohne Kosten.

## Lauf M9.3 (nicht gelaufen)

Der neue Auftrag von M9.3, `wand-im-branch-hoeher` ([#462](https://github.com/ghostcrawler24/Formwerk/issues/462)), lief am 24.11.2026 nicht gegen Haiku 5.5: Der Anbieter lehnte den hinterlegten API-Key ab (`invalid x-api-key`), bevor eine Anfrage die KI erreichte (0 Tokens, 0 USD). Der Nutzer hat entschieden, den Lauf für M9.3 auszulassen. Die Tests ohne Netz (`ai_branch_ids.rs`, `ai_tasks.rs`) prüfen die Verdrahtung des Auftrags; sie zählen nicht als KI-Test. Der Auftrag bleibt in `tasks.json` und läuft auf ausdrücklichen Wunsch mit `FORMWERK_AI_TASKS_MILESTONE=M9.3` oder `FORMWERK_AI_TASKS_IDS=wand-im-branch-hoeher`.

## Lauf M5.1 (Haiku 5.5)

Erster Lauf nach dem Beschluss vom 22.11.2026 (echte KI-Tests nur mit echten API-Aufrufen und nur mit Haiku 5.5). Der neue Auftrag von M5.1, `decke-fenster-tuer`, ausgewählt über `FORMWERK_AI_TASKS_MILESTONE=M5.1`, Variante `lesen`, Modell `claude-haiku-5-5`, Datum: 22.11.2026, Lauf `lauf-1795369458`, Stand des Codes: `m5.1-formen-ki` bei `fa280339` (alle Tickets #432–#446 und die Review-Befunde). Der Koordinator hat den Lauf gestartet; Ergebnis: **1 von 1 erreicht, 0,024 USD** (Grenze 5 USD), 10 Werkzeugaufrufe (4 × `describe_type`, 6 × `propose_change`), 194 708 Tokens ein, 3 978 aus, **ein Reparaturversuch**. Das Gespräch liegt im Archiv des Testprojekts (`ai/tests/project/` im Benutzerordner der App), der Kommentar in `ai/tests/kommentare/lauf-1795369458.md`.

Die KI legte die Decke über den Achsen (0, 0)–(8, 6) an (20 cm, Oberkante 3,00 m), das Fenster in die Südwand (später 2,00 m breit) und die Tür in die Ostwand (danach mit der Mitte bei 4,50 m).

**Befunde des Laufs** (für Folgetickets):

- **Höhenbezug der Tür:** Der Standardbezug der Tür ist die Oberkante der Decke. Mit der eben angelegten Decke *über* dem Raum (Oberkante 3,00 m) läge die Tür über der Wand (2,80 m) und wäre losgelöst; die KI hat sie deshalb von sich aus auf das Geschoss bezogen (Schwelle 0 m) – daher der Reparaturversuch. Gemeint ist laut Spec (Story 18) die Decke *unter* der Tür, auf deren Fertigboden die Schwelle liegt; welche Decke der Bezug wählt, ist zu prüfen.
- **`exteriorDirection` der Tür:** Bei der Tür kommt sie aus der Aufschlagseite (`swingSide`); die KI las [-1, 0] (Westen) als „Außenseite“ und wunderte sich, dass eine Ostwand außen nach Westen zeigt. Name oder Erklärung in `describe_type door` schärfen.
- **Vorschläge der KI:** Außenrichtung je Wand in der Übersicht; nach Änderungen `read_component` für die Endwerte; Bedeutung von `swingSide` (links/rechts, innen/außen) eindeutig erklären.

## Folgerungen für den AI Harness

**Beschluss 02.11.2026:** An der KI wird ausserhalb des AI Harness nichts mehr geändert; weitere Verbesserungen der KI kommen mit dem Harness. Er ersetzt die heutige Struktur (Kontext und Übersicht, Werkzeuge, AI Change Set, Testaufträge und ihr Lauf). Was M10 und M3.8 gebaut haben, dient ihm nur noch als Referenz und zur Optimierung. Die Punkte unten sind darum Material für den Harness, keine Aufgaben für einen Meilenstein davor.

**Präzisiert 22.11.2026:** Der Harness ist der eigene, unabhängige Meilenstein M23 ([Plan](../../docs/plan.md#m23--ai-harness)). Der Beschluss gilt für die Struktur der KI (Agent-Loop, Memory, Kontext, AI Change Set, Testaufträge). Die Werkzeugnutzung ist ausgenommen: Jeder Werkzeug-Meilenstein macht sein Werkzeug für die KI nutzbar (anlegen, bearbeiten, erkennen, verstehen). Den Punkt „Fenster und Türen anlegen“ unter *Weiter offen* hat M5.1 nachgeholt, zusammen mit der Decke. Ebenso bleiben die Testaufträge je Werkzeug-Meilenstein (Haiku 5.5, echte API-Aufrufe); der Harness erneuert nur ihre Struktur, er ersetzt die Läufe davor nicht.

Der Entscheid zum Schreibweg steht in [ADR 0012](../../docs/adr/0012-lesen-direkt-schreiben-ueber-befehle.md): lesen direkt, schreiben über Befehle, der Patch nur für Felder ohne eigenen Befehl. Aus den Läufen folgt für den AI Harness:

- **Die Regel der Reparaturversuche** muss einen Ersatz zulassen, der aus einem blockierten Eintrag die gesperrten Bauteile herausnimmt (`gesperrte-wand`). Heute verliert die KI damit einen Auftrag, den sie vorher mit mehr Aufrufen schaffte.
- **Geometrie fehlt in der Übersicht:** Bei `wand-an-ecke` schreibt die KI, sie habe den Eckpunkt (8, 0) „aus dem Modell angenommen“, weil keine Koordinaten der Wandenden vorkommen. Das ging gut, ist aber geraten. Kennwerte mit Anfangs- und Endpunkt der Achse wären der nächste Schritt. **Erledigt** mit [#293](https://github.com/ghostcrawler24/Formwerk/issues/293); was die KI daraus macht, steht unter [Lauf „neue Aufträge von M3.8“](#lauf-neue-aufträge-von-m38).
- **Die Testaufträge** messen Lesen von Doku und Format kaum. Für `describe_type` und `AGENTS.md` braucht der Harness Aufträge, die Begriffe, Grenzen oder Regeln verlangen (z. B. „mach die Wand so dünn wie erlaubt“).
- **Patches** nur als Vorschlag für Felder ohne eigenen Befehl, nie für Verknüpfungen, Teilen oder anderes über mehrere Dateien.

Unabhängig von den Zahlen gilt nach M3.8 für [Was fehlt](#was-fehlt):

- **Erledigt:** Übersicht mit Kennwerten und Beschreibung, Feld `description`, Erklärung der Begriffe und Befehle mit Beispielen (`describe_type`), Projektdateien lesen (`read_project_file`), Gespräche als Archiv im Benutzerordner. Seit [#513](https://github.com/ghostcrawler24/Formwerk/issues/513) auch ein Schreibweg für Felder ohne eigenen Befehl (`propose_patch`, mit Undo und Provenance). Seit M5.1 auch: Fenster und Türen anlegen und bearbeiten.
- **Weiter offen:** Gedächtnis zwischen Aufträgen (das Archiv geht nicht an die KI), Fragen zur Software ([#233](https://github.com/ghostcrawler24/Formwerk/issues/233)).
