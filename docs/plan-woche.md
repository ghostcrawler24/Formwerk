# Wochenplan: alle offenen Meilensteine parallel, mit Checkpoints

**Stand:** 20.12.2026, **Entwurf**. Noch nicht freigegeben, nichts gestartet. Ergänzt [`plan.md`](plan.md): Dort stehen weiterhin Umfang, „Fertig, wenn“ und alle Abhängigkeiten. Diese Seite legt fest, **in welcher Reihenfolge** und **in welcher Lane** jeder Meilenstein läuft, wie die Agents die Skills **ohne Eingabe von Pascal** nacheinander ausführen, wo Pascal an **Checkpoints** prüft und wie sich die Agents über **Berichte** abstimmen, damit möglichst keine Konflikte entstehen. Ablauf und Einrichtung gelten für jeden Rechner; nur die **Variante** legt fest, welcher Rechner welche Lanes trägt.

## Kurz

- **„100x“ geht nicht, rund 4–6x schon.** Der kritische Pfad ist 8 Meilensteine tief (M5.2 → M5.3 → M24 → M13 → M25 → M14 → M15 → M16), und jeder davon muss gebaut, getestet und gemergt sein, bevor der nächste fertig werden kann. Darunter liegt eine Grenze von **rund 4 Tagen** reiner Laufzeit, egal wie viele Rechner mitlaufen.
- **Pascal tippt keine Skills mehr ein.** Er startet einmal `/loop /leitstand` und je Lane einmal `/loop /lane <x>`. Danach schreibt der Leitstand die Specs (`fw-spec`), die Lanes schneiden die Tickets (`fw-tickets`) und bauen sie (`fw-implement`), bis zum nächsten Checkpoint. Was Leitstand und Lane sind: [einfach erklärt](#leitstand-und-lane-einfach-erklärt).
- **6 Checkpoints (CP0–CP5).** Nach jedem Abschnitt hält der Lauf an. Pascal testet den Stand unter einem Git-Tag und gibt das Spec-Paket des nächsten Abschnitts frei. An jedem Checkpoint ist auch eine Pause möglich.
- **Berichte statt Zurufe:** Jeder fertige Meilenstein schreibt einen Meilenstein-Bericht (geänderte Schnittstellen, berührte Konfliktzonen, gelieferte Anker). Jede Lane liest neue Berichte, bevor sie ein Ticket startet oder mergt.
- **Dauer je Variante**, reine Laufzeit mit Dauerbetrieb zwischen den Checkpoints (Einzelheiten unter [Varianten](#varianten)):

  | Variante | Rechner | Laufzeit |
  | --- | --- | --- |
  | V1 | nur Hauptrechner | 8–10 Tage |
  | V2 | Hauptrechner + PC 32 GB | 5–6 Tage |
  | V3 | nur Spark-Laptop | 5–6 Tage, nur wenn die Rechner-Probe auf ARM grün ist |
  | V4 | Hauptrechner + Spark-Laptop | rund 5 Tage |
  | V5 | alle drei | rund 4,5 Tage |

  Dazu kommen rund **½ Tag Leerlauf** vor den Checkpoints (Lanes werden unterschiedlich früh fertig) und die **Zeit, die Pascal an den Checkpoints prüft** oder pausiert.
- **Keine Kante aus `plan.md` fällt weg.** Jede Kante wird nur feiner: Ein Meilenstein beginnt, sobald die Tickets seiner Blocker gemergt sind, die er wirklich braucht (*Anker-Tickets*), und er kommt erst nach `main`, wenn alle seine Blocker dort sind (Regeln R1–R10).

## Leitstand und Lane einfach erklärt

Stell dir eine **Baustelle mit mehreren Bautrupps** vor.

- Eine **Lane** ist ein **Bautrupp**. Er arbeitet immer an genau einem Meilenstein, zum Beispiel „Treppe“. Der Trupp hat einen Vorarbeiter (die Lane-Session, ein eigenes Claude-Fenster) und zwei bis drei Arbeiter (Implementer, die je ein Ticket bauen) und einen, der die fertigen Teile sauber einbaut (Merger). Ist der Meilenstein fertig, meldet der Trupp das und bekommt den nächsten. Es gibt bis zu vier Trupps: A, B, C und D. Jeder hat sein Fachgebiet (Strang), damit sie sich möglichst nicht in die Quere kommen.
- Der **Leitstand** ist die **Bauleitung**. Sie baut nichts selbst. Sie
  - entscheidet, welcher Trupp als Nächstes welchen Meilenstein bekommt, und achtet darauf, dass nur angefangen wird, was gebaut werden *kann* (das Fundament vor dem Dach: das sind die Abhängigkeiten);
  - schreibt die **Baupläne** für die nächsten Meilensteine im Voraus (die Specs), damit kein Trupp warten muss;
  - nimmt fertige Meilensteine ab und übernimmt sie in den gemeinsamen Stand (`main`);
  - ruft an den **Checkpoints** den Bauherrn.
- Du bist der **Bauherr**. An jedem Checkpoint ruht die Baustelle kurz. Du bekommst eine Nachricht, gehst durch das Fertige (eine Klickliste in der App), schaust dir die Pläne für den nächsten Abschnitt an und sagst „weiter“, „erst beheben“ oder „zurück“. Dazwischen musst du nichts tun. Willst du eine Pause, schreibst du „Halt“.
- Das **Lagebild** ist die **Info-Tafel im Baucontainer**: ein angeheftetes GitHub-Issue „Leitstand“. Dort steht, welcher Trupp woran arbeitet, und dort hängen alle Meldungen: „Treppe fertig, das hat sich geändert“ (Bericht), „Achtung, ich baue gleich an der Wasserleitung um“ (Ankündigung), „das Fundament für das Dach steht“ (Anker-Meldung). Jeder Trupp liest die Tafel, bevor er ein neues Teil anfängt oder einbaut. So weiß jeder rechtzeitig, was die anderen geändert haben, und es gibt kaum Konflikte.
- Ein **Anker** ist der Teil eines Meilensteins, auf den ein anderer wartet. Der Trupp für das Dach muss nicht warten, bis das ganze Haus fertig ist, nur bis die Mauern stehen, auf denen das Dach liegt. Darum geht es schneller, ohne dass eine Abhängigkeit verletzt wird.

**Was du konkret machst:**

1. Jeden Rechner einmal einrichten ([Stufe 0](#stufe-0-einrichtung-und-entscheidungen)).
2. **Im Desktop-Projekt „Formwerk“** dem Coordinator nacheinander **eine Nachricht je Thread** schicken: zuerst den Thread „Leitstand“, dann „Lane a“, „Lane b“ … (Vorlagen unter [Start im Desktop-Projekt](#start-im-desktop-projekt)). Pro Nachricht startet der Coordinator nur einen Thread.
   *Ohne Desktop-Projekt:* je Rolle ein Fenster im Repo-Ordner öffnen und `/loop /leitstand` bzw. `/loop /lane a` … eingeben.
3. Warten, bis die Nachricht zum Checkpoint kommt. Dann prüfen und dem Coordinator antworten (oder im Issue „Leitstand“).

Die Threads schauen von selbst immer wieder nach, ob es etwas zu tun gibt, auch nachts. Die Desktop-App muss dafür offen bleiben, und der Rechner darf nicht schlafen.

## Ausgangslage

| Was | Wert |
| --- | --- |
| Offene Meilensteine (Pascal) | 28, davon M28 und M30 nur, wenn die Messung nach M27 es verlangt; M4 baut der Partner |
| Bisheriges Tempo, eine Lane auf dem Hauptrechner | M9 9 h · M9.2 12 h · M5.1 22 h · M9.3 23 h · M8 A 27 h · M8 B 35 h · M5 12 Tage |
| Nacheinander geschätzt | 28–35 Tage |
| E2E | feste Ports 4444/4445 → heute nur ein E2E-Lauf zur Zeit je Rechner (mit I2 einer je Lane) |
| CI | rund 27 min je Lauf (`windows-latest` x64 + `ubuntu-latest`); **die CI ist die Referenz** für alle Tests und Goldens |
| Kritischer Pfad | M5.2 → M5.3 → M24 → M13 → M25 → M14 → M15 → M16 (8 Stufen) |
| Zweiter Pfad | M26 → M27 → M29 → M25 (muss fertig sein, wenn M13 fertig ist) |
| Blätter (nichts wartet auf sie) | M16, M17.1, M18, M20, M21, M22, M23, M11.1, M11.2, M28, M30 |

## Die Hebel

| # | Hebel | Was er spart | Warum die Abhängigkeiten bleiben |
| --- | --- | --- | --- |
| H1 | **Bis zu 4 Lanes nach Strang** (A Kern & Nodes, B Performance → Nodes-Ausbau, C 2D & Pläne, D nebenläufig) | Faktor 2–4 an Durchsatz, je nach Variante | Jede Lane nimmt nur Meilensteine, deren Blocker erfüllt sind (R1) |
| H2 | **Gestapelte Meilensteine:** Der Branch eines Meilensteins zweigt vom Integrations-Branch des Blockers ab, sobald dessen Anker-Tickets gemergt sind | rund ½ Stufe je Stufe des kritischen Pfads | Gebaut wird nur auf Code, den es schon gibt; nach `main` erst nach dem Blocker (R2) |
| H3 | **Spec-Paket je Checkpoint:** Der Leitstand schreibt die Specs eines Abschnitts im Abschnitt davor; Pascal gibt sie am Checkpoint gesammelt frei | 1–2 h je Meilenstein; keine Lane wartet auf ihren Spec oder auf eine einzelne Freigabe | Der Spec beschreibt nur das Verhalten, die Tickets werden direkt vor dem Bauen gegen den Code geschnitten |
| H4 | **Autopilot zwischen den Checkpoints:** `/to-tickets` und `/implement-spec` laufen ohne Rückfrage, Einwände von Pascal jederzeit im Lagebild | Kein Warten auf Antworten, auch nachts | Inhaltlich gleich; geprüft wird gebündelt am Checkpoint |
| H5 | **Bündel:** M13 + M13.1, M11.1 + M11.2, M28 + M30 je ein Branch, ein Spec, ein PR | 3× Fixkosten (Spec, volle Suiten, E2E, Review, CI) ≈ 6–9 h | Die Kanten zwischen ihnen werden Ticket-Kanten im selben Spec |
| H6 | **Warme Lane-Worktrees und eine Code-Karte je Strang**, über alle Meilensteine der Lane | 5–10 min Kaltbau je Worktree; Erkundung einmal statt je Meilenstein | – |
| H7 | **Fixkosten überlappen:** KI-Testlauf und Code-Review laufen, während die CI des PR läuft; die nächsten Tickets der Lane starten schon | 1–2 h je Meilenstein | – |
| H8 | **Nur der Leitstand schreibt `plan.md`**, gesammelt an jedem Checkpoint | Keine Konflikte in `plan.md` zwischen Lanes | – |
| H9 | **Berichte, Anker-Meldungen und Ankündigungen** im Lagebild | Konflikte werden vor dem Merge sichtbar statt danach | – |

## Regeln, damit keine Abhängigkeit bricht

- **R1 Start:** Eine Lane beginnt einen Meilenstein erst, wenn die **Anker-Tickets** aller seiner Blocker auf deren Integrations-Branch gemergt sind **und sein Spec am Checkpoint freigegeben ist**. Der Branch zweigt dann vom Blocker-Branch ab, bei zwei Blockern von einem Merge beider. Ist ein Blocker schon auf `main`, zweigt er von `main` ab.
- **R2 Nach `main`:** Ein Meilenstein kommt erst nach `main`, wenn alle seine Blocker dort sind. Die Reihenfolge der Merges nach `main` folgt der Reihenfolge der Abhängigkeiten. Der Leitstand mergt.
- **R3 Nachziehen:** Ändert ein Blocker nach dem Abzweigen noch etwas (Review-Fixes, Nachträge), mergt der Merger des abhängigen Meilensteins den Blocker-Branch neu, bevor er das nächste Ticket mergt. Nach jedem Merge nach `main` (Bericht „main-Zug“) ziehen alle Lanes `main` am nächsten Ticket-Ende nach.
- **R4 Anker benennen:** `/to-tickets` des Blockers markiert die Anker-Tickets (im Ticket: „Anker für M<x>“), und der Spec des abhängigen Meilensteins nennt sie. Ist ein Anker gemergt, meldet die Lane es im Lagebild (Anker-Meldung). Der Leitstand prüft R1 vor jedem Start.
- **R5 Erzeugte Dateien** (`app/src/backend/bindings.ts`, `fixtures/agent-guide/AGENTS.md`, Paritäts-Goldens) werden nach einem Merge neu erzeugt, nie von Hand zusammengeführt (wie bisher, siehe `fwt-tools/m9.3/merger.md`), und nur auf einem Rechner mit derselben Architektur wie die CI (R8).
- **R6 Kürzen nur an Blättern:** Wird es eng, rutschen nur Meilensteine nach hinten, auf die nichts wartet ([Reihenfolge unten](#wenn-es-eng-wird)). Ein Meilenstein auf dem kritischen Pfad wird nie gekürzt, um Zeit zu sparen.

### Regeln für mehrere Rechner

Gelten auch in V1 und V3, dort mit nur einem Rechner.

- **R7 Austausch nur über `origin`:** Branches, Tickets, Claims, Lagebild und Berichte laufen über GitHub. Kein Worktree, kein `target/` und keine Datei wird zwischen Rechnern geteilt. Ein Ticket wird nur auf einem Rechner gebaut (Claim per Assignee, Rechner im Lagebild); je Integrations-Branch gibt es genau einen Merger, auf dem Rechner seiner Lane.
- **R8 Architektur:** Die CI baut x64. Golden Files, Bindings und `AGENTS.md` erzeugt nur ein **x64-Rechner** neu. Ein ARM64-Rechner prüft sie nur; ist er der einzige (V3), erzeugt er sie, markiert das im Commit („auf ARM64 erzeugt“), und erst die grüne CI auf dem PR gilt. Ein Test, der nur auf ARM64 rot ist, hält kein Ticket an: der Leitstand entscheidet mit der CI.
- **R9 Messrechner:** Die Performance-Messungen aus M26–M30 laufen immer auf **demselben** Rechner, der Lane B trägt; vorher und nachher auf demselben Rechner. Die Abnahmekriterien werden auf einem x64-Rechner geprüft; in V3 wird diese Prüfung auf dem Hauptrechner nachgeholt, bevor M28 und M30 entschieden werden.
- **R10 Leitstand:** läuft auf genau einem Rechner. Nur dort liegen `ai-key.txt` (KI-Testläufe) und das Recht, nach `main` zu mergen und `plan.md` zu ändern.

### Erwartete Anker-Tickets

Werden in `/to-tickets` des Blockers bestätigt oder berichtigt.

| Blocker → wartet | Anker (was der wartende Meilenstein wirklich braucht) |
| --- | --- |
| M5.2 → M5.3 | neue Felder der Decke im Kernel (#471, #478); die Doku-Tickets #475–#477 und #481 blockieren nicht |
| M26 → M5.3 | `DerivedModel` (3.4) und Indizes im `ProjectSnapshot` (3.3) |
| M26 → M27 | Backend-Thread mit async Commands (3.2), Messung (1), Commit-Stand geparst im Speicher (3.5; ergänzt am CP0, Spec #487) |
| M5.3 → M24, M7, M6 | art-spezifischer Code hinter `ComponentModule`, Rezept `neues-werkzeug.md`, allgemeine Typen-Mechanik, `freeform` als Art |
| M7 → M11, M22 | Subblock als Host, Host-Kette und Löschen über alle Ebenen im Kernel |
| M24 → M11, M13 | View als Record mit Ordner `annotations/` |
| M27 → M29 | `meshKey` und Mesh-Store, inkrementelle Viewports |
| M29 → M25 | ADR für Schnitt, Ansicht und Layout, 2D-Renderer mit `ShaderMaterial` |
| M11 → M11.1, M11.2, M18 | Graph-Format, Node View, Supplementary Nodes (Spec A) |
| M11 → M12 | Node *Objekt* und Freiform (Spec B) |
| M13 → M25 · M13.1 → M19 | Annotation Objects in der View · Konturen und Zauberstab |
| M25 → M14 | Schnitt-View als Record |
| M12, M14 → M15 · M15 → M16 | Dach- und Objektmodell, Layout · IFC- und DXF-Export |
| M14, M19 → M21 · M6, M12 → M20 | Layouts, Zonen · Treppe, Dach mit Boolean |

## Ablauf in Stufen und Checkpoints

Der Ablauf ist für alle Varianten gleich. Eine **Stufe** ist ein Schritt auf dem kritischen Pfad; wie lange sie dauert, hängt von der Variante ab ([Varianten](#varianten)). „Rest“ heißt: Abschluss mit Review, vollen Suiten, E2E und PR. Zwischen den Stufen liegen die Checkpoints; ein **Abschnitt** ist alles zwischen zwei Checkpoints.

| Stufe | Lane A: Kern & Nodes | Lane B: Performance → Nodes-Ausbau | Lane C: 2D & Pläne | Lane D: nebenläufig |
| --- | --- | --- | --- | --- |
| **0** | Einrichtung und Rechner-Probe je Rechner, Entscheidungen, Spec-Paket 1 ([Stufe 0](#stufe-0-einrichtung-und-entscheidungen)) | | | |
| ◆ | **CP0 Start:** Spec-Paket 1 freigeben | | | |
| **1** | **M5.2** (Tickets #471–#482 liegen vor) | **M26** | **M17** (macOS-Build zuerst) | **M23** |
| **2** | **M5.3** (ab Anker aus M5.2 und M26) | **M27** | M17 Rest | M23 Rest |
| ◆ | **CP1 Fundament** | | | |
| **3** | **M7** | M27 Rest → **M29** | **M24** | **M6** |
| ◆ | **CP2 Views und Darstellung** | | | |
| **4** | **M11** A+B (ab Anker M7 und M24) | M29 | **M13 + M13.1** | **M22** (ab Anker M7) |
| **5** | M11 Rest → **M12** | **M11.1 + M11.2** | **M25** | **M19** (ab Anker M13.1) |
| ◆ | **CP3 Nodes und 2D** | | | |
| **6** | M12 Rest → **M20** | **M18** | **M14** | Puffer / Spec-Hilfe |
| ◆ | **CP4 Werkzeuge und Pläne** | | | |
| **7** | **M17.1** (zuletzt) | **M28 + M30**, nur wenn die Messung nach M27 es verlangt | **M15 → M16** | **M21** |
| ◆ | **CP5 Abschluss** | | | |

Alle Kanten aus `plan.md` sind darin eingehalten, z. B. M25 (Stufe 5) nach M13 (Stufe 4), M24 (Stufe 3) und M29 (Stufe 3–4); M15 (Stufe 7) nach M12 und M14 (Stufe 6); M20 (Stufe 6) nach M6 (Stufe 3) und M12; M17.1 zuletzt.

**Lane C trägt den kritischen Pfad** und bekommt bei knappen Ressourcen Vorrang: mehr Implementer-Plätze und ihre E2E zuerst.

**Mit nur 3 Lanes (V1):** M23 und M22 rutschen hinter Stufe 7, M6 geht in Lane B nach M29, M19 und M21 in Lane C nach M14.

**Meilensteine über einen Checkpoint hinweg** (z. B. M27 Rest in Stufe 3, M11 Rest und M12 Rest): Ein Meilenstein, der am Checkpoint noch läuft, läuft weiter, wenn er schon im freigegebenen Spec-Paket war. Neu begonnen wird am Checkpoint nichts.

## Checkpoints

Ein Checkpoint liegt dort, wo eine Entscheidung fertig gebaut ist, auf der danach viel aufbaut. Ein Fehler dort ist vor dem nächsten Abschnitt billig zu beheben, danach teuer.

| Checkpoint | Nach Stufe | Fertig auf `main` | Was Pascal prüft | Spec-Paket zur Freigabe (nächster Abschnitt) | Warum hier |
| --- | --- | --- | --- | --- | --- |
| **CP0 Start** | 0 | – | Rechner-Proben, Entscheidungen aus Stufe 0 | M26, M17, M23, M5.3, M27 | Ohne freigegebene Specs startet kein Meilenstein |
| **CP1 Fundament** | 2 | M5.2, M5.3, M26 (dazu M17, M23, falls fertig) | `Test-8` öffnen ohne Einfrieren, neue Felder der Decke, alte Freiform öffnet als `freeform`, Installer | M7, M24, M6, M29 | Das Rezept für neue Werkzeuge und der Backend-Thread gelten danach für alle weiteren Werkzeuge |
| **CP2 Views und Darstellung** | 3 | M24, M27, M7, M6 | Saved View speichern und nach Neustart wieder öffnen, Wand verschieben in einem großen Projekt, Block mit Subblock, Treppe | M11 (A und B), M13 + M13.1, M22, M12, M11.1 + M11.2, M25, M19 | Views als Records und das Format der Meshes sind die Grundlage für 2D und Nodes |
| **CP3 Nodes und 2D** | 5 | M11, M13 + M13.1, M29, M22, M25, M11.1 + M11.2, M19 | Node-Graph an einer Wand, Freiform, Bemaßung und Label, Schnitt mit Schraffur, Zoom im Grundriss, Zone | M20, M18, M14 | Das **Graph-Format** lässt sich nach M12 und M20 kaum noch ändern (Merge pro Bauteil) |
| **CP4 Werkzeuge und Pläne** | 6 | M12, M14, M18, M20 | Satteldach, Layout A3 mit Planindex, Push/Pull im 3D, Durchbruch durch drei Decken | M15, M16, M21, M17.1, ggf. M28 + M30 (nach der Messung nach M27) | Export und Import in M15 und M16 lesen und schreiben, was hier entstanden ist |
| **CP5 Abschluss** | 7 | M15, M16, M21, M17.1, ggf. M28 + M30 | Rundreise IFC und DXF, Türliste, Konto auf zwei Rechnern | – | Abnahme des ganzen Laufs |

### Was an jedem Checkpoint passiert

1. **Anlaufen:** Erreicht der Lauf einen Checkpoint, beginnt keine Lane einen Meilenstein des nächsten Abschnitts. Laufende Meilensteine laufen bis zum Merge nach `main` weiter. Lanes ohne Arbeit pausieren.
2. **Checkpoint-Paket** (schreibt der Leitstand, als Kommentar „Checkpoint CP<n>“ im Issue „Leitstand“):
   - **Git-Tag `checkpoint-<n>`** auf `main`, damit Pascal genau diesen Stand testet und später dorthin zurückkann; dazu ein Build der App, ab M17 als Installer;
   - die **Entscheidungen** des Abschnitts mit Links auf Spec, ADR und Meilenstein-Berichte;
   - eine **Klickliste** mit 10–15 Schritten aus den „Fertig, wenn“ des Abschnitts;
   - die **Messzahlen** (Performance) und die Ergebnisse der KI-Testläufe;
   - **bekannte offene Punkte** und Einwände, die Pascal im Abschnitt schon geschrieben hat;
   - das **Spec-Paket** des nächsten Abschnitts: je Spec die Test-Seams und die Entscheidungen unter „Zur Prüfung am CP<n>“.
3. **Benachrichtigung** an Pascal (Desktop und Handy).
4. **Antwort von Pascal** im Leitstand oder als Kommentar im Issue, je Punkt eine von drei:
   - **„weiter“:** Was auffällt, kommt als Nachtrag in einen späteren Meilenstein (Workflow-Regel für neue Verbesserungen).
   - **„erst beheben: …“:** Der Leitstand legt einen Zwischenmeilenstein (`M<x>.<n>`) vor den nächsten Abschnitt; nur die Lanes, die davon abhängen, warten darauf.
   - **„zurück: …“:** Eine Entscheidung wird neu getroffen; betroffen sind nur die Meilensteine, die darauf aufbauen. Der Leitstand nennt sie, bevor etwas geändert wird.
   Dazu je Spec im Paket: freigegeben oder mit Änderungen.
5. **Weiter:** Der Leitstand trägt den Status in `plan.md` ein (ein Docs-Commit je Checkpoint, H8), gibt die Specs frei und meldet im Lagebild „Abschnitt <n+1> frei“. Die Lanes laufen von selbst wieder an.

**Pause:** Pascal kann jederzeit „Halt“ schreiben. Dann beendet jede Lane ihr laufendes Ticket bis zum Merge, startet kein neues und wartet; „weiter“ setzt am Lagebild wieder an. Ein Checkpoint ist die natürliche Stelle für eine längere Pause, weil dort kein Meilenstein halb fertig ist.

**Entscheidung mitten im Abschnitt:** Stößt eine Lane beim Schneiden oder Bauen auf eine Entscheidung, die nicht im Spec steht und sich später schwer ändern lässt (Datenformat, Ordnerstruktur, Schnittstelle zu einer anderen Lane), schreibt sie „Entscheidung nötig“ ins Lagebild und baut die übrigen Tickets weiter. Der Leitstand entscheidet nach Doku und ADRs; nur wenn beides nichts hergibt, benachrichtigt er Pascal, und nur dieser Meilenstein wartet.

## Automatischer Ablauf mit den Skills

### Was Pascal tut

| Wann | Eingabe |
| --- | --- |
| Einmal nach der Einrichtung | Im Desktop-Projekt je Thread eine Nachricht an den Coordinator ([Start im Desktop-Projekt](#start-im-desktop-projekt)); ohne Projekt je Rolle ein Fenster mit `/loop /leitstand` bzw. `/loop /lane <a…d>` |
| An jedem Checkpoint | Checkpoint-Paket lesen, Tag testen, Antwort „weiter“ / „erst beheben“ / „zurück“ und Freigabe der Specs |
| Jederzeit (freiwillig) | Einwände als Kommentar im Issue „Leitstand“; „Halt“ für eine Pause, „weiter“ zum Fortsetzen |

`/to-spec`, `/to-tickets` und `/implement-spec` tippt Pascal nicht mehr ein.

### Start im Desktop-Projekt

Einmal eingerichtet (am 20.12.2026 geprüft): Remote Control „Continue and start“, Ordner `C:\Users\pswaa\Programming\Formwerk` ohne Worktree, *Project settings › Environment* „Your computer: On“ mit diesem Ordner als Default, Modelle für Coordinator und Threads auf Opus. Ein Probelauf hat gezeigt: Threads laufen lokal, starten Subagents, planen ihr Aufwachen selbst, laufen im Auto-Modus ohne Rückfragen, der Coordinator kann ihnen nachträglich schreiben und wird bei jeder Antwort geweckt. **Pro Nachricht startet er nur einen Thread.**

Je eine Nachricht an den Coordinator, in dieser Reihenfolge (Lanes nur so viele, wie die Variante auf diesem Rechner vorsieht):

```text
Starte einen Thread „Leitstand“ lokal auf meinem Rechner im Formwerk-Ordner, Modell Opus.
Auftrag: Du bist der Leitstand des Formwerk-Autopilots. Führe den Skill leitstand aus und wiederhole ihn selbst über ScheduleWakeup, bis ich „Ende“ sage. Antworte mir nach jedem Durchgang kurz nach docs/agents/autopilot.md (Zwei Arten zu starten).
```

```text
Starte einen Thread „Lane a“ lokal auf meinem Rechner im Formwerk-Ordner, Modell Opus.
Auftrag: Du bist Lane a des Formwerk-Autopilots. Führe den Skill lane mit dem Argument a aus und wiederhole ihn selbst über ScheduleWakeup, bis ich „Ende“ sage. Antworte mir nach jedem Durchgang kurz nach docs/agents/autopilot.md (Zwei Arten zu starten).
```

Für Lane b, c, d dieselbe Nachricht mit dem anderen Buchstaben. **Antworten an den Leitstand** (Checkpoint, „Halt“, „weiter“) schreibst du dem Coordinator mit dem Zusatz „an den Leitstand weitergeben“.

### Die Skills im Repo

| Skill | Wer ruft ihn auf | Wann | Unterschied zum Skill von Matt Pocock |
| --- | --- | --- | --- |
| [`/leitstand`](../.claude/skills/leitstand/SKILL.md) | Pascal, einmal (`/loop /leitstand`) | läuft dauernd | neu: Zuteilung, Merges nach `main`, Checkpoints ([`checkpoint.md`](../.claude/skills/leitstand/checkpoint.md)), erster Start ([`start.md`](../.claude/skills/leitstand/start.md)) |
| [`/lane`](../.claude/skills/lane/SKILL.md) | Pascal, einmal je Lane (`/loop /lane c`) | läuft dauernd | neu: übernimmt Zuteilungen, prüft R1, Rechner-Probe ([`rechner-probe.md`](../.claude/skills/lane/rechner-probe.md)) |
| [`fw-spec`](../.claude/skills/fw-spec/SKILL.md) | Leitstand | im Abschnitt **vor** dem Bau | wie `/to-spec`, aber Seams und offene Entscheidungen gehen unter „Zur Prüfung am CP<n>“ ins Spec-Paket; Label `ready-for-human` bis zur Freigabe |
| [`fw-tickets`](../.claude/skills/fw-tickets/SKILL.md) | Lane | direkt vor dem Bau, sobald R1 erfüllt ist | wie `/to-tickets`, aber ohne Quiz; markiert Anker und Bereiche, postet die Bereichs-Meldung |
| [`fw-implement`](../.claude/skills/fw-implement/SKILL.md) | Lane | sofort danach, und bei jedem Durchgang bis zum PR | wie `/implement-spec`, dazu Berichte lesen, Ankündigungen, Anker-Meldungen, Meilenstein-Bericht; Bauen und Mergen in [`build.md`](../.claude/skills/fw-implement/build.md) und [`merger.md`](../.claude/skills/fw-implement/merger.md) |
| `tdd`, `code-review`, `diagnosing-bugs`, `pr` | Implementer bzw. Lane | wie bisher | unverändert |

`fw-spec`, `fw-tickets` und `fw-implement` sind Kopien der Skills von Matt Pocock **nur für dieses Repo**: Die Originale in `~/.claude/skills` sind so markiert, dass nur ein Mensch sie starten kann, und bleiben für andere Projekte unverändert. Die Kopien haben eigene Namen, weil bei gleichem Namen der persönliche Skill gewinnt, und Claude darf sie selbst aufrufen. Auch `leitstand` und `lane` darf Claude starten (nötig, damit ein Thread des Desktop-Projekts sie ausführen kann); ihre Beschreibung erlaubt das nur auf ausdrücklichen Auftrag. Ändern sich die Originale, gleicht man die Kopien von Hand ab. Weil sie im Repo liegen, gelten sie auf jedem Rechner und in der Cloud.

**Wiederaufnahme:** Leitstand und Lanes merken sich nichts zwischen zwei Durchgängen. Jeder Durchgang liest den Zustand aus dem Lagebild, den Issues und den Branches. Eine Session kann darum abstürzen, neu starten oder zusammengefasst werden, ohne dass etwas verloren geht.

## Berichte und Absprachen zwischen den Agents

Alles steht im angehefteten **GitHub-Issue „Leitstand“**: Den Text oben pflegt nur der Leitstand (Variante, Abschnitt, Status, Zuteilung, Merges nach `main`). Jede Lane hat **einen eigenen Kommentar** für ihren Stand, den nur sie bearbeitet. Berichte, Meldungen und Checkpoints sind **neue Kommentare**, die niemand mehr ändert. So lesen alle Rechner dasselbe, auch Sessions in der Cloud. Jeder Kommentar eines Agents trägt in der ersten Zeile eine unsichtbare Markierung; **ein Kommentar ohne Markierung ist von Pascal**.

| Art | Wer | Wann | Wer muss reagieren |
| --- | --- | --- | --- |
| **Stand der Lane** | Lane | laufend (eigener Kommentar) | Leitstand |
| **Rechner-Probe** | Lane | einmal je Rechner | Leitstand |
| **Bereichs-Meldung** | Lane | nach `fw-tickets` | Leitstand (Konflikte vorbeugen) |
| **Ankündigung** | Lane | bevor ein Ticket eine Schnittstelle in einer Konfliktzone ändert | Lanes, die dieselbe Stelle anfassen |
| **Anker-Meldung** | Lane | wenn ein Anker-Ticket gemergt ist | wartende Lanes, Leitstand |
| **Entscheidung nötig** | Lane | bei einer Entscheidung außerhalb des Specs | Leitstand |
| **Meilenstein-Bericht** | Lane | wenn der PR bereit ist | alle |
| **Zuteilung** | Leitstand | neue Zuteilung, Antwort auf eine Entscheidung, Halt | betroffene Lane |
| **main-Zug** | Leitstand | nach jedem Merge nach `main` | alle: `main` nachziehen |
| **Checkpoint** | Leitstand | am Ende eines Abschnitts | Pascal |

Jede Lane liest das Issue vor jedem Ticket-Start und jedem Merge (ein kurzer `gh`-Aufruf), und das **Lesezeichen** in ihrem Stand-Kommentar zeigt, bis wohin sie gelesen hat. Formate und Befehle: [`docs/agents/autopilot.md`](agents/autopilot.md).

**Beispiel eines Meilenstein-Berichts:**

```text
## Bericht M24 – Views-Grundlage · PR #… · Lane C
Geänderte Schnittstellen: BackendClient.saveView(…) neu; ProjectSnapshot.views(); Bindings neu (ViewRecord, SavedView)
Neue Records und Ordner, ID-Präfixe: views/view-…/, saved-views/; view-
Berührte Konfliktzonen: BackendClient.ts + Mock, commands.rs, AGENTS.md (neu erzeugt), icons.tsx (+3 Symbole)
Gelieferte Anker: #… View als Record (für M11, M13)
Für andere Lanes zu tun: nach dem main-Zug Bindings neu erzeugen; neue Pflicht-Prop `views` am Grundriss hat einen Standard
Entscheidungen im Meilenstein: Grundriss-View für alte Projekte wird beim Laden angelegt
Volle Suiten: Rust ✓ · clippy ✓ · npm ✓ · E2E demo-m24 ✓
```

## Rechner und Varianten

### Rechnerprofile

| Rechner | Architektur | CPU | RAM | Cargo-Plätze (Formel unten) | Bemerkung |
| --- | --- | --- | --- | --- | --- |
| **Hauptrechner** | x64 | 8 Kerne / 16 Threads | 15,4 GB | 6 | eingerichtet; bisherige Messungen stammen von hier |
| **PC 32 GB** (RTX 3080 Ti) | x64 | Kerne noch offen | 32 GB | 6–10, je nach Kernen | gleiche Architektur wie die CI; die Grafikkarte hilft beim Bauen nicht |
| **Spark-Laptop** (MSI Prestige N16, NVIDIA N1X) | **ARM64** (Windows on ARM) | 20 Kerne | 128 GB | 8 | stärkster Rechner, aber Formwerk ist auf ARM64 noch nie gebaut; Einsatz nur nach grüner Rechner-Probe; drosselt evtl. unter Dauerlast |

**Cargo-Plätze je Rechner** = kleinerer Wert aus (RAM − 3 GB) / 2 GB und Threads / 2,5, abgerundet; jeder Platz ist ein `occtcargo.sh`-Lauf mit `-j 3`. Eine Lane braucht mindestens 2 Plätze (1 Implementer + Merger), gut sind 3–4. Lane C bekommt einen Platz mehr als die anderen. Die Plätze stehen in der Rechner-Datei und werden nach der Rechner-Probe berichtigt.

### Varianten

Laufzeit ohne Stufe 0 (rund ½ Tag, je weiterem Rechner + 1–2 h) und ohne die Prüfzeit an den Checkpoints. Der Autopilot läuft zwischen den Checkpoints rund um die Uhr.

| Variante | Rechner und Lanes | Laufzeit | Ausfallrisiko |
| --- | --- | --- | --- |
| **V1** nur Hauptrechner | Hauptrechner: Leitstand, A, B, C (D verteilt) | 8–10 Tage | gering; RAM ist der Engpass |
| **V2** Hauptrechner + PC 32 GB | Hauptrechner: Leitstand, A, B · PC: C, D | 5–6 Tage | gering; alles x64 |
| **V3** nur Spark-Laptop | Laptop: Leitstand, A, B, C, D | 5–6 Tage | **hoch:** scheitert die ARM-Probe, fällt der Plan auf V1 zurück; Messungen nach R9 |
| **V4** Hauptrechner + Spark-Laptop | Hauptrechner: Leitstand, B (Messrechner) · Laptop: A, C, D | rund 5 Tage | mittel; scheitert die ARM-Probe → V1 |
| **V5** alle drei | Hauptrechner: Leitstand, B · Laptop: A, C · PC: D | rund 4,5 Tage | gering; der PC fängt einen Ausfall des Laptops auf (→ V2) |

Dazu kommen in jeder Variante rund ½ Tag Leerlauf vor den Checkpoints und die Prüfzeit von Pascal. Unter rund 4 Tage reine Laufzeit geht es mit keiner Variante (kritischer Pfad).

**Empfehlung:** V5, sonst V2. Den Spark-Laptop erst nach grüner Rechner-Probe einplanen und den Hauptrechner als Messrechner und Leitstand behalten.

**Wechsel der Variante unterwegs:** Fällt ein Rechner aus oder kommt einer dazu, verteilt der Leitstand die Lanes neu, am liebsten an einem Checkpoint. Eine Lane wechselt nur zwischen zwei Meilensteinen den Rechner; laufende Ticket-Branches liegen auf `origin`, der neue Rechner übernimmt sie mit R7.

## Rollen und Ressourcen

| Rolle | Wo | Modell | Aufgabe |
| --- | --- | --- | --- |
| **Leitstand** (1 Session, `/loop /leitstand`) | Haupt-Checkout des Leitstand-Rechners; Commits im Worktree `~/fwt-tools/leitstand/wt` | Opus | [`/leitstand`](../.claude/skills/leitstand/SKILL.md). Baut selbst nichts. |
| **Lane-Session** (je Lane 1, `/loop /lane <x>`) | Haupt-Checkout des Rechners, dem die Variante die Lane gibt; gebaut wird nur in Worktrees (`.claude/worktrees/lane-<x>`, `<x>-<ticket>`) | Opus | [`/lane`](../.claude/skills/lane/SKILL.md) |
| **Implementer** (je Lane: Plätze der Lane − 1) | Worktree je Ticket, nach Gebrauch weiterverwendet | Sonnet, schwere Tickets Opus | ein Ticket mit `/tdd`, gezielte Tests (wie bisher) |
| **Merger** (je Lane 1) | `~/fwt-tools/merge-lane-<x>` auf dem Rechner der Lane | Sonnet | Ticket-Commits auf den Integrations-Branch, R3, betroffene Tests |

Die Lanes laufen als **eigene Claude-Code-Sessions** (je ein Fenster), nicht als Subagents des Leitstands: Nur so kann jede Lane ihre eigenen Implementer und Merger starten.

| Ressource | Regel |
| --- | --- |
| cargo | höchstens so viele gleichzeitige `occtcargo.sh`-Läufe wie Plätze in der Rechner-Datei, über einen zählenden Semaphor im Wrapper (I1); keine Vorrang-Regel am Semaphor (wurde früher vom Auto-Mode blockiert), Vorrang für Lane C nur über mehr Plätze |
| RAM | vitest mit `--maxWorkers=2`; auf Rechnern mit ≥ 64 GB `--maxWorkers=4` |
| E2E | Warteschlange über `fwlock.sh app` je Rechner; mit I2 (Ports aus der Rechner-Datei) eine eigene Portgruppe je Lane |
| CI | rund 28 PRs × 2–3 Läufe × 27 min, Windows-Minuten zählen im privaten Repo doppelt |
| Claude-Nutzung | 4 Lanes mit je 2–3 Subagents verbrauchen ein Vielfaches des bisherigen; Limits des Abos in Stufe 0 prüfen; bei Engpass zuerst Lane D pausieren |
| KI-Testläufe | höchstens 5 USD je Meilenstein und **25 USD für den Anfang** (CP0, 28.12.2026), Haiku 5.5 und höchstens 10 % der Kosten mit Sonnet; nur vom Leitstand |
| Dauerlast | am Netz, Ruhezustand aus, Windows-Updates pausiert; ein Laptop braucht freie Lüftung, sonst drosselt er |

### Konfliktzonen zwischen Lanes

| Datei oder Bereich | Wer gleichzeitig | Regel |
| --- | --- | --- |
| `bindings.ts`, `AGENTS.md`, Paritäts-Goldens | alle | nach jedem Merge neu erzeugen (R5, R8) |
| `BackendClient.ts`, Mock, Tauri-`commands.rs`, `pub use` im Orchestrator | alle | Ankündigung vor Änderungen an bestehenden Methoden; neue Methoden anhängen; Merger prüft nach Konflikten die Listen vollständig (wie in `merger.md`) |
| `ComponentKind`, Tool Registry, `icons.tsx`/`contract.ts` | A, C, D | nach M5.3 nur noch an den Stellen, die das Rezept nennt; Einträge anhängen, nie umsortieren |
| Viewports, `SceneMesh`, Zustand im Frontend | B (M27, M29) gegen alle mit UI | Ankündigung Pflicht; M27 vor M24 nach `main` (Stufe 3); danach ziehen alle Lanes `main` sofort nach |
| `derivation.rs`, Component Module | B (M26) gegen A (M5.3) | ist schon die Kante M26 → M5.3 |
| `fixtures/ai-tasks/tasks.json`, `GLOSSARY.md` | alle | nur anhängen; Konflikte beim Merge beide Seiten behalten |
| `docs/plan.md`, Spec-Status | – | nur der Leitstand, je Checkpoint (H8) |

## Stufe 0: Einrichtung und Entscheidungen

### Jeden Rechner einrichten

Für jeden Rechner gleich; die Spalte nennt, was auf ARM64 anders ist. Der Hauptrechner ist schon eingerichtet und braucht nur die Schritte 4, 6 und 7.

| # | Schritt | x64 | ARM64 (Spark-Laptop) |
| --- | --- | --- | --- |
| 1 | Git, Node LTS, GitHub CLI mit `gh auth login`, Claude Code (Desktop-App oder VS Code) angemeldet | Standard-Installer | ARM64-Installer von Node und Git |
| 2 | Rust über rustup (Version aus `rust-toolchain.toml`), VS 2022 Build Tools mit C++, CMake und Ninja im PATH ([plan.md › Vor dem Start](plan.md#vor-dem-start)) | Host `x86_64-pc-windows-msvc` | Host `aarch64-pc-windows-msvc`, in den Build Tools die ARM64-Werkzeuge |
| 3 | Repo in einen **kurzen Pfad** klonen (Pfadgrenze 260 Zeichen) | – | – |
| 4 | OpenCascade bereitstellen und `FORMWERK_OCCT_ROOT` in der Rechner-Datei setzen | Ordner `occt-7.8.1` vom Hauptrechner kopieren (853 MB) | einmal aus dem Quellcode bauen (ohne `FORMWERK_OCCT_ROOT`, geschätzt 30–60 min), dann ohne `build/` nach `occt-7.8.1-arm64` kopieren; ggf. `third_party/opencascade-sys/build.rs` für ARM64 anpassen (wäre ein Ticket mit Test) |
| 5 | E2E: WebView2-Runtime, passender msedgedriver, `MSEDGEDRIVER` setzen ([app/README.md › End-to-End-Test](../app/README.md)) | x64-Treiber | ARM64-Treiber |
| 6 | Ordner `~/fwt-tools/` mit der **Rechner-Datei** `rechner.env` (Vorlage [`tools/autopilot/rechner.env.example`](../tools/autopilot/rechner.env.example)); `github-oauth.env` nur, wo die App mit GitHub-Anmeldung gebaut wird; `ai-key.txt` nur auf dem Leitstand-Rechner. Skripte (`tools/autopilot/`), Skills (`.claude/skills/`, auch die von `fw-implement` genutzten `tdd`, `code-review`, `pr`, `diagnosing-bugs`, `codebase-design`) und die erlaubten Befehle (`.claude/settings.json`) kommen mit dem Repo | – | – |
| 7 | Dauerbetrieb: am Netz, Ruhezustand aus, Windows-Updates für die Woche pausieren | – | dazu freie Lüftung |
| 8 | **Rechner-Probe** (unten) | rund 1 h | rund 2–3 h |

**Rechner-Datei** `~/fwt-tools/rechner.env` (nicht im Repo; [`tools/autopilot/occtcargo.sh`](../tools/autopilot/occtcargo.sh), [`fwlock.sh`](../tools/autopilot/fwlock.sh) und die Skills lesen sie; Vorlage mit allen Feldern: [`rechner.env.example`](../tools/autopilot/rechner.env.example)):

```sh
FWT_RECHNER=laptop-spark        # Name im Lagebild
FWT_ARCH=arm64                  # x64 | arm64 (R8)
FWT_CARGO_SLOTS=8               # Formel oben, nach der Probe berichtigt
FWT_CARGO_JOBS=3                # -j je Lauf
FORMWERK_OCCT_ROOT=C:/Users/<name>/occt-7.8.1-arm64
FWT_E2E_PORT_BASE=4444          # mit I2: Lane a = 4444/4445, Lane b = 4446/4447, …
FWT_LANES=a,c,d                 # aus der Variante
FWT_ROLLE=lanes                 # leitstand | lanes
```

**Rechner-Probe:** Ein Rechner bekommt erst eine Lane, wenn auf `main` alles grün ist: `occtcargo.sh test --workspace`, `occtcargo.sh clippy --workspace --all-targets -- -D warnings`, in `app/` `npm ci`, `npm run typecheck`, `npm test` und eine E2E-Demo. Golden Files und Bindings werden dabei **nur geprüft**, nicht neu erzeugt; danach muss `git status` leer sein. Gemessen werden der kalte Build, der Speicher-Höchststand und die Dauer der Suiten; daraus folgen die Plätze. Ergebnis als Kommentar im Issue „Leitstand“. Tests, die nur auf ARM64 rot sind, listet die Probe einzeln; der Leitstand entscheidet, ob der Rechner trotzdem eine Lane bekommt (R8) oder die Variante wechselt.

### Entscheidungen von Pascal

**Am CP0 (28.12.2026) entschieden** ([Checkpoint-Kommentar](https://github.com/ghostcrawler24/Formwerk/issues/484#issuecomment-8149670677)):

- 1 → vorerst **nur der Hauptrechner** (verbunden), Lanes a und b; weitere Rechner später.
- 2, 3, 4, 5, 6 → ja, wie vorgeschlagen.
- 7 → **unsigniert** (keine Zertifikate); Repo `ghostcrawler24/Formwerk` seit 28.12.2026 **öffentlich** (Lizenz offen), darum kein Actions-Limit und Releases im Haupt-Repo statt `formwerk-releases`. Ein später integrierter externer Harness darf nie in dieses öffentliche Repo.
- 8 → DWG zurückgestellt (PDF, DXF, IFC, OBJ bleiben).
- 9 → Supabase als Konto-Dienst für M17.1.
- 10 → eigener Loop in Rust, Gedächtnis im Benutzerordner, kein MCP in M23 (Spec #488).
- 12 → **KI-Testläufe höchstens 25 USD für den Anfang**, Haiku 5.5 und höchstens 10 % der Kosten mit Sonnet; CI-Minuten und Claude-Nutzung wie vorgeschlagen.
- Specs M26 #489, M27 #487, M5.3 #486, M23 #488 freigegeben; M17 #485 (Punkt 7 am selben Tag nachgereicht).

1. **Variante** (V1–V5); bei V3, V4 oder V5 erst nach der Rechner-Probe des Spark-Laptops endgültig. Für die Formel noch offen: Kerne des PC 32 GB.
2. **Autopilot zwischen den Checkpoints:** Seams und Ticket-Schnitt gelten ohne Rückfrage; Pascal prüft am Checkpoint und kann jederzeit Einwände schreiben.
3. **Regel „Spec und Tickets direkt vor dem Bauen“** ändern in „Spec im Abschnitt davor, Freigabe am Checkpoint, Tickets direkt vor dem Bauen“.
4. **Checkpoints** CP0–CP5 wie oben, oder andere Stellen.
5. **Bündel** M13 + M13.1, M11.1 + M11.2, M28 + M30 je als ein Branch und ein PR.
6. **Demos:** Pascal klickt sie an den Checkpoints durch; der Merge nach `main` wartet nach grüner CI und grüner E2E-Demo nicht darauf.
7. **M17:** GitHub-Abrechnung und Ausgabenlimit; signieren oder vorerst unsigniert (Apple Developer und Windows-Zertifikat brauchen Tage); Ort der Releases (z. B. `formwerk-releases`).
8. **M15:** DWG über die Lizenz der Open Design Alliance oder DWG zurückstellen (PDF, DXF, IFC, OBJ bleiben).
9. **M17.1:** Konto-Dienst (Supabase, Firebase oder Clerk).
10. **M23:** eigener Loop oder Agent-SDK; Ort des Gedächtnisses; MCP-Server oder Plugin ja oder nein. Ohne Entscheidung tauscht Lane D M23 gegen M6, und M23 rutscht ans Ende.
11. **Skills im Repo** (entschieden am 20.12.2026): `/leitstand`, `/lane`, `fw-spec`, `fw-tickets` und `fw-implement` liegen unter `.claude/skills/` im Repo; die Originale von Matt Pocock bleiben unverändert. Seit 28.12.2026 liegen auch unveränderte Kopien von `tdd`, `code-review`, `pr`, `diagnosing-bugs` und `codebase-design` dort, damit der Autopilot auf jedem Rechner läuft.
12. **Budget:** KI-Testläufe ≤ 75 USD, CI-Minuten, Claude-Nutzung.

### Infrastruktur

Vorbereitet am 20.12.2026 (I1, I4, I5, I6); kommt mit dem Merge dieses Plans nach `main` auf jeden Rechner. Offen: I2 und I3.


- **I1** ✓ [`tools/autopilot/occtcargo.sh`](../tools/autopilot/occtcargo.sh) und [`fwlock.sh`](../tools/autopilot/fwlock.sh) lesen die Rechner-Datei; zählender Semaphor für cargo mit `FWT_CARGO_SLOTS` Plätzen. Lösen die bisherigen Skripte unter `C:/Users/pswaa/fwt-tools/` ab.
- **I2** E2E-Ports aus einer Umgebungsvariable statt fest 4444/4445 (`app/e2e/desktopApp.ts`), als Nachtrag-Ticket zu M26 mit Test (Workflow-Regel für neue Verbesserungen).
- **I3** Lane- und Merge-Worktrees je Rechner anlegen und über Nacht warm bauen (macht die Rechner-Probe der ersten Lane) (mit `git worktree add` selbst anlegen, nicht über `isolation: worktree`, das am kleinen `c:` scheitert).
- **I4** ✓ Bauen, Mergen und Notizen allgemein statt je Meilenstein: [`build.md`](../.claude/skills/fw-implement/build.md), [`merger.md`](../.claude/skills/fw-implement/merger.md), [`notes-vorlage.md`](../.claude/skills/fw-implement/notes-vorlage.md) (aus der Vorlage `fwt-tools/m9.3/`); die Code-Karte je Strang legt die Lane an.
- **I5** ✓ Protokoll und Vorlagen in [`docs/agents/autopilot.md`](agents/autopilot.md); das Issue legt der Leitstand beim ersten Start an ([`start.md`](../.claude/skills/leitstand/start.md)).
- **I6** ✓ Skills `/leitstand`, `/lane`, `fw-spec`, `fw-tickets`, `fw-implement`; [Wegweiser](wegweiser.md) und [`agents/workflow.md`](agents/workflow.md) nennen den Autopilot.

## Wenn es eng wird

Nur Blätter rutschen nach hinten (R6), in dieser Reihenfolge:

1. **M28 + M30**, wenn die Messung nach M27 die Abnahmekriterien erfüllt (sie sind ohnehin bedingt).
2. **M23** (unabhängig, nichts wartet darauf).
3. **M17.1** (soll ohnehin zuletzt kommen).
4. **Experimentelles** innerhalb der Meilensteine: Mehrflächendach (M12), gewendelte Stufen und Spindeltreppe (M6), DWG (M15/M16).
5. **M18**, dann **M22**.

Nie gekürzt: M5.2, M5.3, M24, M13, M25, M14, M15, M16 (kritischer Pfad) und M26, M27, M29 (zweiter Pfad). Ob gekürzt wird, entscheidet Pascal am Checkpoint.

## Risiken

| Risiko | Gegenmittel |
| --- | --- |
| RAM und CPU reichen für die Lanes eines Rechners nicht | Semaphor I1 mit Plätzen aus der Probe; Lane auf einen anderen Rechner verlegen; Variante mit weniger Lanes |
| OpenCascade oder Tests laufen auf ARM64 nicht oder rechnen anders | Rechner-Probe vor jeder Lane; R8 (CI auf x64 entscheidet); Rückfall auf V2 oder V1 |
| Messungen von verschiedenen Rechnern sind nicht vergleichbar | R9: ein fester Messrechner, Abnahme auf x64 |
| Ein Rechner fällt mitten im Abschnitt aus | R7: alles liegt auf `origin`; der Leitstand verteilt die Lanes neu |
| Nutzungslimit von Claude bei 4 Lanes | Limits in Stufe 0 prüfen; Implementer auf Sonnet; bei Engpass Lane D pausieren |
| Autopilot trifft eine Entscheidung, die Pascal anders getroffen hätte | Entscheidungen stehen im Spec-Paket und in den Berichten; „zurück“ am Checkpoint trifft nur die Meilensteine darauf; schwer umkehrbare Entscheidungen außerhalb des Specs gehen über „Entscheidung nötig“ |
| Blocker ändert nach dem Abzweigen seine Schnittstelle (Review) | R3, Ankündigung; Anker-Tickets so wählen, dass sie Schnittstellen festlegen |
| Konflikte in Querschnittsdateien | Bereichs-Meldungen und Ankündigungen, Konfliktzonen oben, R5, M5.3 früh |
| Eine Lane übersieht einen Bericht | Lesezeichen im Stand-Kommentar; der Leitstand prüft vor jedem Merge nach `main`, ob alle betroffenen Lanes den letzten main-Zug nachgezogen haben |
| macOS-Build mit OpenCascade in der CI (M17) | erstes Ticket von M17; scheitert es, läuft M17 nur mit Windows weiter und macOS wird ein Nachtrag |
| E2E-Flakes unter Last | bekannte Flakes einmal wiederholen (wie bisher); E2E-Demos nicht während der Kaltbauten |
| Pascal antwortet an einem Checkpoint lange nicht | Der Lauf steht dann; das ist gewollt (Pause). Laufende Meilensteine werden noch fertig, nichts Neues beginnt |
