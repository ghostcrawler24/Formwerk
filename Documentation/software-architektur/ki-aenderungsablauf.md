# KI-Änderungsablauf

**Stand:** Beschlossen, nicht gebaut

Die KI ändert das Modell wie jeder andere Weg **nur über den Project Kernel** (siehe [Grundregel](software-architektur-README.md#bausteine)). Auch im Full Access Mode darf sie die Prüfung nicht umgehen; nur die Freigabe durch den Nutzer entfällt.

| AI Interaction Mode | Verhalten |
| --- | --- |
| **Ask** | Nur antworten, keine Änderung. Fragen zu allem, zur Software wie zum Projekt. Landet nicht im Provenance Log. |
| **Approval** | KI setzt den Auftrag als AI Change Set im Modell um, hervorgehoben, bis der Nutzer es ganz oder pro Eintrag freigibt (siehe [Prüfen im Modell](#prüfen-im-modell)). |
| **Full Access** | Gültige Änderungen werden direkt übernommen, mit einer prüfbaren Zusammenfassung. |

**Fehler und Warnungen** (beschlossen am 12.10.2026): Nur ein **Fehler** macht einen Eintrag ungültig und löst den AI Repair Attempt aus. Eine **Warnung**, z. B. ein Fenster, das nach dem Kürzen der Wand herausragt, repariert die KI nicht selbst. Sie zeigt sie im AI Change Set bzw. in der Zusammenfassung an, und der Nutzer entscheidet (siehe [Fehler und Warnungen](software-architektur-README.md#fehler-und-warnungen)).

```mermaid
flowchart TD
    cmd["Nutzer gibt KI-Auftrag"] --> mode{"AI Interaction Mode"}
    mode -->|Ask| answer["Nur Antwort,<br/>keine Änderung"]
    mode -->|"Approval / Full Access"| entries["KI liefert Change Entries"]
    entries --> v1["Project Kernel prüft"]
    v1 -->|ungültig| repair["1 AI Repair Attempt"]
    repair --> v2["Project Kernel prüft erneut"]
    v2 -->|ungültig| blocked["Eintrag bleibt blockiert"]
    v1 -->|gültig| which{"Modus"}
    v2 -->|gültig| which
    which -->|Approval| review["AI Change Set anzeigen"]
    review -->|angenommen| wc["Working Changes"]
    review -->|abgelehnt| drop["verworfen"]
    which -->|Full Access| wc
    wc --> log["Provenance Log"]
```

*Als Datei: [SVG](diagramme/svg/ki-aenderungsablauf.svg) · [PNG](diagramme/png/ki-aenderungsablauf.png)*

Was danach mit den Working Changes passiert: [Git-Struktur](../git-struktur/git-struktur-README.md).

## Prüfen im Modell

**Stand:** Beschlossen am 12.10.2026, nicht gebaut

- Liefert die KI im Approval Mode ein AI Change Set, sieht man die Änderungen **sofort im Modell, visuell hervorgehoben**. Sie sind noch keine Working Changes.
- Am Ende wählt der Nutzer **Alle annehmen** oder entscheidet **pro Eintrag**. Angenommene Einträge werden Working Changes, abgelehnte verschwinden wieder aus dem Modell.
- Die Hervorhebung bleibt, **bis über alle Einträge entschieden ist**.
- Wie bei Konflikten gilt die Abhängigkeitsreihenfolge: Ein Fenster kommt erst an die Reihe, wenn über seine Wand entschieden ist (siehe [Merge und Konflikte](../git-struktur/git-struktur-README.md#merge-und-konflikte)).

## Sperre für die KI

**Stand:** Beschlossen am 12.10.2026, für ganze Bauteile gebaut mit [#225](https://github.com/ghostcrawler24/Formwerk/issues/225)

Jedes Element hat eine von zwei Stufen für den **AI Access**:

| Stufe | Bedeutung |
| --- | --- |
| **free** | Die KI darf das Element ändern. Standard für neue Elemente. |
| **locked** | Die KI darf das Element **in keiner Weise** ändern: nicht verschieben, nicht ändern, nicht löschen, keine Nodes ergänzen. |

- **Feiner in der Node-Ansicht** (beschlossen am 13.10.2026): Dort lassen sich auch **einzelne Nodes oder Parameter** sperren, z. B. nur die Höhe einer Wand. Der Rest des Elements bleibt für die KI frei.
- **Nachfrage statt stillem Blockieren** (beschlossen am 13.10.2026): Würde ein Auftrag im Chat gegen eine Sperre verstoßen, fragt Formwerk den Nutzer um Erlaubnis: **einmalig erlauben** oder die **Sperre umschalten**. Ohne Erlaubnis bleibt es ein Fehler (siehe unten).
- **Gilt nur für die KI.** Der Nutzer bearbeitet ein gesperrtes Element weiter wie jedes andere. Das Schloss in der Bauteil-Liste ist diese Sperre (siehe [UI](../ui/ui-README.md#bauteil-liste)).
- **Gilt in jedem Modus**, auch im Full Access Mode. Lesen darf die KI ein gesperrtes Element weiterhin, z. B. für Fragen im Ask Mode oder als Bezug für andere Änderungen.
- **Prüfung im Project Kernel:** Ein Change Entry der KI, der ein gesperrtes Element, einen gesperrten Node oder Parameter ändern würde und nicht erlaubt wurde, ist ein **Fehler** und wird wie jeder Fehler behandelt (AI Repair Attempt, danach blockiert). Das gilt auch **indirekt**: Löscht die KI eine Wand, in der ein gesperrtes Fenster sitzt, würde das Fenster mitgelöscht (siehe [Löschen](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)); der Eintrag wird blockiert.
- **Warnungen** an einem gesperrten Element bleiben möglich. Kürzt die KI eine freie Wand, sodass ein gesperrtes Fenster herausragt, bleibt das Fenster unverändert und wird nur markiert (siehe [Fehler und Warnungen](software-architektur-README.md#fehler-und-warnungen)).
- **Ablage:** Die Stufe steht in der [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md), auch die für einzelne Nodes und Parameter. So wird sie mitcommittet und gilt für alle im Team.
- **Gesperrte Layer** (beschlossen am 21.10.2026, [Layer](../zeichenwerkzeuge/cad-attribute.md#layer)): Ein Element auf einem gesperrten Layer behandelt die KI wie ein Element mit AI Access `locked`, mit derselben Nachfrage. Anders als AI Access gilt die Layer-Sperre auch für den Nutzer in der UI.
- **Gebaut für ganze Bauteile mit [#225](https://github.com/ghostcrawler24/Formwerk/issues/225) (M10):** Das Feld heißt `aiAccess` am Rahmen der [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md) (`"locked"`; fehlt es, gilt `free`, und `free` wird nie geschrieben). Sperren und Freigeben ist die Änderung *AI Access ändern* des Project Kernels (`ProjectChange::ChangeAiAccess { entity_ids, access }`) für eine Liste von Bauteilen, ein Undo-Schritt „Für KI sperren“ bzw. „Für KI freigeben“ (Orchestrator `change_ai_access`, Tauri-Command `change_ai_access`, `BackendClient.changeAiAccess`); die Layer-Sperre blockiert sie nicht. Die Prüfung sitzt in *Änderung anwenden* und *Prüfen ohne Anwenden* und richtet sich nach der Herkunft (`ChangeSource`): Für die KI (`ChangeSource::Ai { allowed_once }`) ist jede Änderung blockiert, deren Change Entries ein Bauteil mit `aiAccess: "locked"` vorher oder nachher nennen, auch ein mitgelöschtes Fenster, mit der Meldung „Das Fenster window-002 ist für die KI gesperrt“; ein Bauteil auf einem gesperrten Layer ist für die KI genauso gesperrt, mit der Meldung des Layers. Eigene Fehlerart ist `ChangeOutcome::locked_for_ai()`: **alle** gesperrten Bauteile der Änderung, je mit `AiLock::AiAccess` oder `AiLock::Layer` (der Layer geht vor, wenn beides gilt), Grundlage der Nachfrage ([#226](https://github.com/ghostcrawler24/Formwerk/issues/226)). Was in `allowed_once` steht, ändert die KI trotz beider Sperren. Ausgenommen sind wie bei der Layer-Sperre Wiederherstellen, *CAD-Attribute ergänzen*, *Attribute ändern* und ein Bauteil, dessen Datei sich nur in `references.connections` ändert (die KI darf eine Wand löschen, die mit einer gesperrten verknüpft ist). Für den Nutzer ändert sich nichts. Die Bauteil-Liste und die Szene (`SceneWall`, `SceneMesh`) tragen `aiAccess` je Bauteil. **Abweichung:** Ein Fenster, das nach dem Kürzen der Wand herausragt, ist im Kernel heute noch ein Validation Error (Warnung erst mit M5, siehe [Wand](../zeichenwerkzeuge/wand.md)); gebaut und getestet ist, dass die KI eine freie Wand mit gesperrtem Fenster kürzen darf, solange das Fenster passt, und das Fenster dabei unverändert bleibt.
- **Befehle mit vielen Bauteilen** (seit 21.10.2026, z. B. Spritze, Neu nummerieren, Multiplizieren): Die KI schlägt sie als AI Change Set vor, mit einem Eintrag pro Bauteil; gesperrte Bauteile bleiben unverändert.
- **KI-Auswahl** (seit 21.10.2026): „wähle alle Außenwände im EG“ ändert nichts; die KI übersetzt den Auftrag in Kriterien, der Project Kernel wertet sie aus (siehe [Auswahl nach Archicad](../ui/ui-README.md#auswahl-nach-archicad)). Das gilt auch im Ask Mode.

**Gesperrte Layer gebaut mit [#171](https://github.com/ghostcrawler24/Formwerk/issues/171):** Die Sperre sitzt in „Änderung anwenden“ des Project Kernels und gilt damit für Nutzer und KI gleich: Jede Änderung, deren Change Entries ein Bauteil auf einem vorher oder nachher gesperrten Layer nennen, ist blockiert, auch indirekt (Meldung `Die Wand wall-002 liegt auf dem gesperrten Layer „Tragwerk“`); ausgenommen sind Rückgängig/Wiederholen, *CAD-Attribute ergänzen*, *Attribute ändern* und eine Änderung, die am gesperrten Bauteil nur `references.connections` löst (Regeln und Feldname `locked` in [Layer](../zeichenwerkzeuge/cad-attribute.md#layer)). „Nach Kriterien auswählen“, die Operation der KI-Auswahl, lässt Bauteile auf ausgeblendeten und gesperrten Layern aus. Eine blockierte Änderung legt keinen Undo-Schritt an. M10 baut darauf nur noch die Nachfrage „einmalig erlauben“; der AI Access einzelner Elemente ist noch nicht gebaut.

**Prüfen ohne Anwenden und Herkunft gebaut mit [#221](https://github.com/ghostcrawler24/Formwerk/issues/221):** Der Project Kernel prüft eine Änderung auf einem Stand im Speicher, ohne zu schreiben, und liefert dieselben Change Entries und denselben Bericht wie „Änderung anwenden“ sowie den neuen Stand im Speicher (`check_change`, siehe [Project Kernel](project-kernel.md#was-der-code-noch-nicht-kann)). So werden die Einträge eines AI Change Set der Reihe nach auf dem Stand nach den vorigen gültigen Einträgen geprüft; ein blockierter Eintrag ändert den Stand nicht. Prüfen und Anwenden tragen die Herkunft der Änderung: Nutzer oder KI mit der Liste der einmalig erlaubten Bauteile (`ChangeSource`). Die Liste wirkt noch nicht; für den Nutzer ändert sich nichts.

**Full Access Mode mit AI Repair Attempt gebaut mit [#222](https://github.com/ghostcrawler24/Formwerk/issues/222):** Im Modus `fullAccess` bekommt die KI zusätzlich das Werkzeug `propose_change` (*Änderung vorschlagen*, nur in Approval und Full Access). Seine Eingabe ist `{ change, replaces? }`; `change` ist eine der Änderungen, die der Nutzer per Befehl machen kann, mit `type` und denselben Eingabetypen wie die UI (`createWall`, `createWalls`, `moveObjects`, `moveCorner`, `splitWall`, `deleteObjects`, `changeObjectParameters`, `joinCorners`, `switchReferenceSides`, `offsetWall`, `moveToStoreys`, `transformObjects`, `trimWall`, `splitObjects`, `curveWall`, `adjustWalls`, `changeStoreys`; Orchestrator-Typ `ProposedChange`). Nicht vorschlagen kann die KI *AI Access ändern*, Wiederherstellen, *CAD-Attribute ergänzen*, *Attribute ändern* und die Projekt-Einstellungen. Das JSON-Schema des Werkzeugs entsteht aus denselben serde/specta-Typen (`ai/schema.rs` übersetzt die specta-Typinformation in JSON Schema mit `$defs`; die Doc-Kommentare werden zu `description`), es gibt also kein zweites, von Hand gepflegtes Schema. Jeder Aufruf ist ein Eintrag des **AI Change Set** (`ai/change_set.rs`): Formwerk prüft ihn sofort mit `check_change` und der Herkunft KI auf dem Stand nach den vorigen gültigen Einträgen und antwortet mit seiner Nummer und dem Ergebnis (gültig mit den Change Entries und neuen Warnungen; ungültig mit dem Bericht des Kernels). Ein Eintrag hält die vorgeschlagene Änderung, die Kernel-Änderung, das Prüfergebnis und seine Abhängigkeiten (frühere Einträge, die ein Bauteil anlegen, das er ändert oder in das er etwas setzt), damit Approval ([#223](https://github.com/ghostcrawler24/Formwerk/issues/223)) das Set nur noch halten und entscheiden lassen muss. **AI Repair Attempt:** Ist ein Eintrag ungültig (`Err` oder blockiert), darf die KI genau einmal einen Ersatz liefern (`replaces` = seine Nummer); das Set wird dann der Reihe nach neu geprüft. Ist auch der Ersatz ungültig, bleibt der Eintrag blockiert, ein weiterer Ersatz wird abgelehnt. **Warnungen** gehen nicht an die Reparatur, sie stehen im Ergebnis und in der Zusammenfassung (nur die, die der Eintrag neu bringt). Ein **Verstoß gegen AI Access** oder einen gesperrten Layer (`ChangeOutcome::locked_for_ai()`) geht ebenfalls nicht an die Reparatur, abweichend von der älteren Zeile unter [Sperre für die KI](#sperre-für-die-ki): Der Eintrag bleibt blockiert mit der Meldung des Kernels, bis [#226](https://github.com/ghostcrawler24/Formwerk/issues/226) die Nachfrage baut. Hat die KI geantwortet, wendet der Orchestrator die gültigen Einträge der Reihe nach mit `apply_change_from` (Herkunft KI) auf den Stand der Platte an; ein Eintrag, den der Kernel jetzt blockiert, wird blockiert. Die Rückgängig- und Wiederholen-Änderungen der Einträge werden je Datei zusammengelegt (Rückgängig erwartet den Text nach dem letzten Eintrag und stellt den vor dem ersten her), sodass alle angewendeten Einträge **ein** Undo-Schritt „KI: <Auftrag>“ sind (Auftrag auf einer Zeile, nach 40 Zeichen mit „…“ gekürzt). Ein abgebrochener oder fehlgeschlagener Auftrag wendet nichts an. Das Ende des Auftrags trägt `changed` und als letzte Zeile die Zusammenfassung `AiChatLine::ChangeSet { entries }` mit je Eintrag Titel (Name des Befehls, z. B. „Wand anlegen“), Status `accepted`/`blocked`, Change Entries benannt nach Bauteilen („Wand wall-004“, mit Namen „Wand „Nord“ (wall-004)“), Warnungen und der Meldung des Kernels bei blockierten Einträgen.

## Kontext: Referenzen und Anhänge

**Stand:** Beschlossen am 12.10.2026 für das MVP, nicht gebaut

- **Teile des Modells referenzieren:** Damit die KI möglichst wenig Tokens und Kontext braucht, kann der Nutzer gezielt einzelne Teile des Modells in den Auftrag geben: ein **Storey**, einzelne **Elemente** oder einzelne **Parameter** eines Elements.
- **Schreibweise** (beschlossen am 13.10.2026): `#` mit der ID, ein Punkt trennt den Parameter ab. Die `@`-Auswahlliste sucht über alle drei Arten und fügt die Referenz in dieser Form ein (siehe [UI](../ui/ui-README.md#ki-chat)).

  | Referenz auf | Beispiel |
  | --- | --- |
  | Storey | `#storey-ground` |
  | Element | `#wall-001` |
  | Parameter | `#wall-001.height` |

- **Auswahl direkt referenzieren** (beschlossen am 13.10.2026): Wie in VS Code lässt sich das, was der Nutzer gerade ausgewählt hat, **direkt im Chat referenzieren**, ohne es zu suchen. Für **Elemente** gilt das in **allen Ansichten** (3D, Grundriss, Schnitt, Ansicht, Bauteil-Liste), für **Parameter** in der [Node-Ansicht](../node-flow/node-flow-README.md#node-ansicht-eines-bauteils). Was nicht ausgewählt ist, findet man über `@` oder `#`.
- **Ohne Referenz** (beschlossen am 13.10.2026): Die KI bekommt immer eine **kompakte Übersicht** des Modells: Storeys und die Liste der Elemente mit ID, Typ, Name und Host-Baum, **ohne Parameter**. Braucht sie Details zu einem Element, holt sie sie beim Project Kernel ab. Referenzierte Teile bekommt sie samt Details direkt mit.
- **Gebaut mit [#228](https://github.com/ghostcrawler24/Formwerk/issues/228)** (Ask Mode): Die Referenzen stehen **nur im Text** des Auftrags (`AiOrder` hat kein eigenes Feld); der Orchestrator liest `#id` und `#id.parameter` in `ai/references.rs` aus dem Text, die UI schickt ihn so, wie der Nutzer ihn schrieb. Die ID besteht aus Buchstaben, Ziffern, `-` und `_`, der Parameter folgt nach einem Punkt und einem Buchstaben und darf selbst Teile haben (`#wall-001.sideSurfaces.left`); ein Punkt am Satzende gehört nicht dazu. Der Systemtext bekommt hinter der Übersicht den Abschnitt *Referenziert im Auftrag*: je referenziertem Storey Name, Höhe und die Bauteile darauf, je referenziertem Bauteil Typ, Name und **alle** seine Parameter (auch bei `#wall-001.height`); Bauteile ohne Referenz bleiben in der Übersicht ohne Parameter. Ein Bauteil ohne Parameterliste (heute alles außer der Wand) hat keine Parameter und keinen Parameter, auf den man verweisen kann. Was das Projekt nicht kennt (unbekannte ID, unbekannter Parameter, Parameter eines Storeys), steht als *Unbekannte Referenzen im Auftrag* im Kontext, der Auftrag läuft trotzdem.
- **Externe Anhänge:** PDFs, Fotos, sonstige Dateien und Webseiten (per Link) lassen sich an einen Auftrag hängen, z. B. ein Bestandsplan als PDF oder ein Produktdatenblatt. Sie sind **nur Kontext** für die KI: Sie werden nicht Teil des Modells und nicht ins Projekt kopiert.

## KI-Anbieter und Zugang

**Stand:** Beschlossen am 16.10.2026, nicht gebaut

Formwerk steuert die KI selbst über den AI Orchestrator: Er schickt den Auftrag, die KI ruft Werkzeuge auf, der Project Kernel prüft. Ein Anbieter muss deshalb **Tool Use** und für die Anhänge **Bilder und PDFs** können. Jeder Anbieter ist ein Adapter hinter `trait AiProvider` (siehe [Modularität](software-architektur-README.md#modularität)).

- **Anbieter im MVP:** **Claude und OpenAI**. Weitere (z. B. Gemini) sind später nur ein weiterer Adapter.
- **Lokale Modelle** (z. B. Ollama, LM Studio), **wenn es einfach geht:** Viele lokale Server sprechen dieselbe Schnittstelle wie OpenAI. Der OpenAI-Adapter bekommt deshalb eine einstellbare Adresse, dann lassen sich lokale Modelle ohne eigenen Adapter nutzen. **Experimentell**, weil lokale Modelle bei Tool Use und Bildern deutlich schwächer sind.
- **Zugang über API-Key** (Priorität): Der API-Key liegt im **Schlüsselbund** des Betriebssystems, pro Nutzer und nie im Projekt, wie der [GitHub-Zugang](../git-struktur/git-struktur-README.md#umfang-im-mvp). Eingetragen und verwaltet wird er unter *Einstellungen › Konten*. Ob sich OpenAI auch über das ChatGPT-Abo direkt einbinden lässt, prüft Pascal; Claude über das Abo ist für fremde Apps nicht erlaubt.
- **Modellwahl:** Anbieter und Modell sind **frei wählbar, unabhängig vom AI Interaction Mode**, direkt im [KI-Chat](../ui/ui-README.md#ki-chat). Pro Anbieter legt man unter *Einstellungen › Konten* ein **Standardmodell** fest, mit dem ein neuer Chat startet.
- **Kosten:** Formwerk zählt die Tokens jedes Auftrags selbst und rechnet sie mit einer Preisliste pro Modell in **geschätzte Kosten** um. *Einstellungen › Konten* zeigt Verbrauch und Kosten **pro Tag und pro Monat**, je Anbieter. Die Preisliste ist einstellbar, weil sich Preise ändern.
- **Formwerk als MCP-Server:** **später**. Dann kann ein eigener Claude- oder OpenAI-Client (z. B. Claude Code oder Claude Desktop) mit Formwerk arbeiten. Auch diese Änderungen laufen durch den Kernel, den Approval-Ablauf und die [Sperre für die KI](#sperre-für-die-ki).
- **Grundgerüst, gebaut mit [#217](https://github.com/ghostcrawler24/Formwerk/issues/217)** (nur Ask Mode, nur der Fake-Anbieter): Das Crate `crates/ai-provider` enthält `trait AiProvider` (eine Methode `send(&AiRequest) -> Result<AiResponse, AiError>`; Anfrage mit Modell, Systemtext, Verlauf aus `AiMessage::{User, Assistant, ToolResults}`, Anhängen `AiAttachment::{Image, Pdf, Text}` und Werkzeugen mit JSON-Schema; Antwort mit Text, Werkzeugaufrufen, Tokens ein/aus und `StopReason`), die Fehlerarten `AiErrorKind` (kein Key, Key ungültig, Limit, Netz, Anbieter-Fehler, Modell unbekannt, Anhang nicht unterstützt, abgebrochen) und den Fake `ScriptedProvider`, der eine Skriptdatei (JSON-Liste der Antworten mit `text`, `toolCalls`, `tokens`) abspielt; kein HTTP-Client, das prüft `crates/geometry/tests/dependency_tree.rs` (`HTTP_CLIENT`) auch für den Orchestrator. Der **AI Orchestrator** ist das Modul `ai` des Application Orchestrators: `run_ai_order(&Mutex<Orchestrator>, &AiOrder, &AiCancel)` sperrt den Orchestrator nur, um den Kontext zu bauen und je Werkzeugaufruf, **nie während des Anbieter-Aufrufs**; nach höchstens 10 Runden ist Schluss. Der Systemtext nennt Rolle, Modus, Regeln und die kompakte Übersicht (Storeys mit ID, Name, Höhe; Bauteile mit ID, Typ, Name, Storeys, Subblöcke unter ihrem Host; keine Parameter). Werkzeuge im Ask Mode: `overview` (*Übersicht*) und `read_component` (*Bauteil lesen*, Parameter eines Bauteils); ein Fehler (unbekanntes Bauteil) geht als Werkzeugergebnis an die KI zurück. Die App startet jeden Auftrag in einem eigenen Thread (`app/src-tauri/src/ai_commands.rs`), meldet das Ende als Ereignis `ai-order-ended` und bricht über ein Flag außerhalb des Locks ab; die Antwort eines schon gesendeten Aufrufs wird dann verworfen. Den Fake-Anbieter gibt es nur in einem Debug-Build mit der Umgebungsvariable `FORMWERK_E2E_AI_SCRIPT` (Pfad der Skriptdatei).
- **KI-Auswahl nach Kriterien, gebaut mit [#229](https://github.com/ghostcrawler24/Formwerk/issues/229):** Das Lese-Werkzeug `select_by_criteria` (`crates/application-orchestrator/src/ai/tools.rs`) gibt es in jedem Modus. Es nimmt `criteria` (Liste aus `field`, `operator`, `value`, wie [Nach Kriterien auswählen](../ui/ui-README.md)) und optional `storey` und ruft die Operation `Orchestrator::select_by_criteria` des Kernels auf: Bauteile auf ausgeblendeten oder gesperrten Layern fehlen, nichts wird geändert, es gibt keinen Undo-Schritt und keinen Eintrag im Provenance Log. Die KI bekommt `{ count, ids }` zurück (ungültige Kriterien als Fehler mit dem Grund des Kernels), der Chat die Zeile „n Bauteile ausgewählt“. Die IDs des letzten Aufrufs stehen als `select` im `AiOrderEnd`; die UI wählt sie beim Ende eines beantworteten Auftrags in der aktiven View aus. Der Systemtext des Ask Mode enthält die Regel, nichts zu ändern, eine Änderungsbitte abzulehnen und auf den Approval Mode zu verweisen (`ASK_RULES` in `ai/context.rs`).

## Offen

- **OpenAI über das ChatGPT-Abo:** prüft Pascal. Bis dahin gilt der API-Key.
- **Beim Bauen festzulegen:** Feldname für den AI Access einzelner Nodes und Parameter (für ganze Bauteile: `aiAccess`, gebaut mit [#225](https://github.com/ghostcrawler24/Formwerk/issues/225))

Quellen: ADR [0019](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0019-full-access-mode-applies-directly-with-reviewable-summary.md), [0023](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0023-all-model-change-paths-use-the-same-validation-rules.md)–[0027](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0027-ai-provenance-stores-structured-results-not-raw-responses.md)
