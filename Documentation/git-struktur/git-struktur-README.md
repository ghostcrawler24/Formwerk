# Git-Struktur

## Grundidee

Jedes Projekt **ist** ein Git-Repository (Aufbau: [Text-basiertes Speichern](../text-basiertes-speichern/text-basiertes-speichern-README.md)). Dieselben stabilen IDs, mit denen die KI Bauteile anspricht, nutzt Git, um sie über die Historie zu verfolgen. In der App sieht der Nutzer keine Dateien, sondern **Bauteile**: „Fenster window-001 erstellt“ statt „Datei hinzugefügt“.

## Formwerk-Begriffe und Git

| Formwerk | Git | Erklärung |
| --- | --- | --- |
| **Save** | – (nur Dateien schreiben) | Manuell oder im Intervall. **Kein** Commit. |
| **Working Changes** | ungespeicherte Änderungen (`git status`) | Angezeigt als Liste von Bauteilen, nicht von Dateien |
| **Change Entry** | eine Zeile im Diff | „Wand wall-001 geändert“; der Dateipfad ist nur ein technisches Detail |
| **Model Commit** | `git commit` | Speichert zusätzlich eine Zusammenfassung der Warnungen (z. B. veraltete Bemaßungen, Fenster, die nicht mehr in ihre Wand passen). Warnungen blockieren keinen Commit. |
| **Model Branch** | `git branch` (1:1) | Varianten parallel entwickeln |
| **Provenance Log** | Datei `provenance.jsonl` im Repo | Wer oder was (Nutzer, KI, Routine, Import) hat welches Bauteil erzeugt oder geändert. Wird mit committet. |

## Ablauf

```mermaid
flowchart LR
    edit["Modell bearbeiten<br/>Nutzer, KI oder Import"] --> check["Project Kernel<br/>prüft die Änderung"]
    check -->|gültig| save["Save<br/>Dateien auf Platte"]
    check -->|ungültig| block["blockiert"]
    save --> wc["Working Changes<br/>Liste der Change Entries"]
    wc --> commit["Model Commit<br/>= Git-Commit"]
    commit --> branch["Model Branch<br/>= Git-Branch"]
    branch -.->|"vergleichen, mergen oder<br/>einzelne Änderungen übernehmen"| other["anderer Model Branch"]
    commit <-->|"Push / Pull"| gh[("GitHub<br/>Remote und Issues")]
```

*Als Datei: [SVG](diagramme/svg/git-struktur.svg) · [PNG](diagramme/png/git-struktur.png)*

## Umfang im MVP

**Stand:** Beschlossen am 12.10.2026. Gebaut ist davon in M1 nur der Model Commit im lokalen Repository (siehe [Stand](#stand)); Branches, Push/Pull, Merge, Issues und die Darstellung als Grafik sind nicht gebaut.

Git ist im MVP **lokal und online (GitHub) verbunden**. Ein Projekt lässt sich zwischen **mindestens zwei Computern** austauschen und gemeinsam bearbeiten.

| Funktion | Im MVP |
| --- | --- |
| Commit | Model Commit, wie oben |
| Branch | Anlegen, wechseln, vergleichen |
| Push / Pull | Zu und von GitHub |
| Merge | **Echtes Mergen mit Konfliktlösung pro Bauteil**. Einzelne Änderungen aus einem anderen Branch zu übernehmen, bleibt zusätzlich möglich. |
| Issues | GitHub Issues **in Formwerk anzeigen und erstellen** |
| Visuelle Darstellung | Stände (Commits) und Branches als Grafik, z. B. als Verlaufsbaum |
| Planindex | „Neuer Index“ auf einem Layout erstellt einen Commit mit Git-Tag (z. B. `layout-03/C`). Die Historie lässt sich auf **nur Index-Commits** filtern (beschlossen am 13.10.2026, siehe [Planindex](../plaene/plaene-README.md#planindex)) |

- **Geänderte ADRs:** ADR [0030](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0030-mvp-is-local-first-without-remote-collaboration.md) sah ein rein lokales MVP ohne Push/Pull und Remotes vor, ADR [0031](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0031-mvp-compares-local-branches-without-full-merge-resolution.md) nur den Branch-Vergleich ohne echtes Mergen. Beide werden an diesen Beschluss angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).
- **Anmeldung bei GitHub:** über **Login im Browser** (OAuth), wie in VS Code. Der Zugang wird im Schlüsselbund des Betriebssystems gespeichert, nie im Projekt.
- **Rechte** (beschlossen am 12.10.2026): Formwerk verwaltet **keine eigenen Rechte**. Es gilt, was auf GitHub eingestellt ist (Mitglieder des Repos, geschützte Branches). Lehnt GitHub einen Push ab, zeigt Formwerk eine verständliche Meldung.
- **Issues und Bauteile** (beschlossen am 12.10.2026): Eine Bauteil-ID mit `#` in einem Issue, z. B. „#wall-001 zu dünn“, wird zum **Link**. Ein Klick wählt das Bauteil im Modell aus. In den Eigenschaften eines Bauteils sieht man, welche Issues es erwähnen. Die Schreibweise ist dieselbe wie im KI-Chat (siehe [UI](../ui/ui-README.md#ki-chat)).
  - Wird ein Bauteil beim Merge umnummeriert, zeigen alte Issues weiter auf die alte ID. Formwerk löst sie über den Eintrag im Provenance Log auf.
- **Bei Vorschlägen:** Ein Fenster kann erst angenommen werden, wenn über seine Wand entschieden ist (Abhängigkeitsreihenfolge).
- **Provenance:** Bei KI-Aktionen werden der Auftrag und das strukturierte Ergebnis protokolliert. Ask-Mode-Fragen landen nicht im Projekt, der Chatverlauf bleibt lokal (siehe [KI-Änderungsablauf](../software-architektur/ki-aenderungsablauf.md)).

## Merge und Konflikte

**Stand:** Beschlossen am 12.10.2026, nicht gebaut

Formwerk mergt **nach Bedeutung, nicht nach Textzeilen** wie Git. Der Project Kernel vergleicht die beiden Stände pro Bauteil und pro Parameter.

| Fall | Beispiel | Verhalten |
| --- | --- | --- |
| **Gleiches Bauteil, verschiedene Parameter** | A ändert die Höhe der Wand, B die Dicke | Wird **automatisch zusammengeführt**, kein Konflikt |
| **Gleiches Bauteil, gleicher Parameter** | A setzt die Höhe auf 2.80, B auf 3.00 | **Konflikt:** Der Nutzer wählt pro Parameter A oder B |
| **Gelöscht gegen geändert** | A löscht die Wand, B verschiebt ihr Fenster | **Konflikt:** Der Nutzer wählt „löschen“ (mit allen abhängigen Elementen, siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)) oder „behalten“ (mit den Änderungen von B) |
| **Gleiche ID neu angelegt** | Beide Computer legen `wall-005` an | **Automatisch umnummeriert:** Das hereinkommende Bauteil bekommt die nächste freie Nummer (`wall-006`), alle Verweise darauf werden mitgeändert |
| **Einzeln passend, zusammen nicht** | A schiebt das Fenster ans Wandende, B kürzt die Wand | Nach dem Merge prüft der Kernel alles neu. Passt das Fenster nicht mehr, gibt es eine **Warnung**, wie bei [Fenster und Tür](../zeichenwerkzeuge/fenster-tuer.md). Ein **Fehler** muss gelöst sein, bevor der Merge abgeschlossen werden kann (siehe [Fehler und Warnungen](../software-architektur/software-architektur-README.md#fehler-und-warnungen)) |

- **Umnummerieren** ist die einzige Ausnahme von der Regel „eine ID ändert sich nie“ (siehe [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md)). Die Umbenennung wird im Provenance Log festgehalten, damit die Historie des Bauteils nachvollziehbar bleibt.
- **`id-counters.json`** (gebaut seit M2, siehe [Wie IDs vergeben werden](../text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden)): Legen zwei Branches Bauteile an, ändern beide die Datei. Beim Merge gilt **pro Schlüssel das Maximum**, damit keine ID wiederkommt; umgesetzt wird das mit P2 und M8.
- **Konflikte** werden wie ein AI Change Set angezeigt: als Liste von Bauteilen, die man einzeln entscheidet. Ein Fenster kommt erst an die Reihe, wenn über seine Wand entschieden ist (Abhängigkeitsreihenfolge).

**Archicad-Funktionen und Merge** (beschlossen am 21.10.2026, siehe [Leitplanken](../archicad-funktionen.md#git)):

- **Attribute und Kombinationen** (Layer, Linientypen, Stiftsets, Layer-Kombinationen, Modellansichtsoptionen, Override-Regeln, Kriterien) werden **pro Eintrag und Feld** gemergt wie ein Bauteil, auch wenn mehrere Einträge in einer Datei unter `cad/` stehen. Ein Stiftset mit 255 Stiften mergt pro Stift.
- **Verschneidung, Öffnung, Gruppe:** Die Beziehung steht in genau einer Datei (Ziel, Host bzw. Gruppe). Löscht A den Operator und B ändert die Verschneidung am Ziel, ist das ein Konflikt „gelöscht gegen geändert“ wie oben. Abhängigkeitsreihenfolge: erst der Operator bzw. Host, dann das Ziel.
- **Module:** Geändert wird nur das Original; die Instanzen haben keine eigenen Bauteil-Dateien und können nicht in Konflikt geraten.
- **Automatische Zonen** speichern nur einen Innenpunkt; Wände verschieben ändert keine Zonen-Datei (siehe [Zone](../zeichenwerkzeuge/zone.md)).
- **Nummern** (z. B. `F-001`) sind keine IDs: Vergeben zwei Branches dieselbe Nummer, ist das eine **Warnung** nach dem Merge, kein Umnummerieren. „Neu nummerieren“ ist ein eigener Befehl.
- **Gesperrte Layer** halten einen Merge nicht auf.
- **Keine Reservierung** wie in Archicad-Teamwork (J1): Parallel arbeiten alle auf Branches, Konflikte löst der Merge.
- **Änderungsliste im Plankopf** kommt aus den Index-Commits eines Layouts (Tag und Änderungstext), sie wird nicht gespeichert (H4, siehe [Planindex](../plaene/plaene-README.md#planindex)).

## Vergleich und Kommentare

**Stand:** Beschlossen am 23.10.2026 (aus `verbesserungen_PW.md`), nicht gebaut; kommt mit M8, die Verknüpfung mit GitHub-Issues mit M9 und Saved Views mit Branch auf Layouts mit M14.

- **Vergleichsansicht** (Compare Mode): färbt den Vergleich zweier Stände im Grundriss und in 3D. Unverändertes (Bestand) erscheint schwarz/grau, **gelöscht orange**, **hinzugefügt blau**. Ein **geändertes** Bauteil zeigt standardmäßig alten und neuen Stand überlagert (alt in der Farbe für gelöscht, neu in der für hinzugefügt); per Schalter stattdessen nur den neuen Stand in einer dritten Farbe (**violett**). Die Farben sind in der Arbeitsumgebung änderbar. Sie sind bewusst andere als die des Umbau-Filters nach SIA (siehe [Pläne](../plaene/plaene-README.md#darstellung-nach-archicad)).
- **Basis frei wählbar:** Standard sind die Working Changes gegen den letzten Commit; wählbar sind der aktuelle Branch gegen einen anderen Branch oder gegen einen Commit aus dem Verlauf. Grundlage ist die Change Summary pro Bauteil und Parameter (M8, *Kernel anpassen*).
- **Kommentare** wie in Word: An ein Bauteil lässt sich ein Kommentar heften und darauf antworten (Thread), um Änderungen zu besprechen; erledigt markieren statt löschen. Threads liegen **im Projekt** als eigene Project Records (eine Datei pro Thread, Ordner im Spec festzulegen), sind versioniert und mergen pro Thread. Mit M9 lässt sich ein Thread mit einem GitHub-Issue verknüpfen.
- **Notizblock:** In der Vergleichsansicht ein- und ausblendbar; einfache Notizen, z. B. aus einer Sitzung, mit Verweisen auf Bauteile in der Schreibweise `#wall-001` (ein Klick wählt das Bauteil aus, wie bei Issues). Liegt im Projekt.
- **Branch pro View:** Jede View, 2D oder 3D, hält ihren Model Branch. Views verschiedener Branches sind gleichzeitig offen (z. B. in Split-Views), jede mit farbiger Kennung; eine View kann zusätzlich weitere Branches **überlagern**, jeder in eigener Farbe (wie Trace & Reference). Als Saved View aufs Layout: siehe [Saved Views](../plaene/plaene-README.md#saved-views).
- **Commit mit Beschreibung:** Der Dialog des Model Commit hat eine Titelzeile und eine mehrzeilige **Beschreibung**; sie steht in der Nachricht zwischen Titel und dem Abschnitt `Warnungen:`. Der Verlauf zeigt den Titel, die Beschreibung beim Aufklappen.

## Web und iPad

Der Ablauf oben gilt für den **Desktop**: lokales Git mit voller Historie und Push/Pull zu GitHub. Auf **Web und iPad** (beide später) gibt es kein vollständiges lokales Repo. Git läuft dort nur über eine Verbindung zu einem Anbieter (GitHub o. ä.):

- **Web:** rein online. Lokal wird nichts gespeichert, außer man legt bewusst eine lokale Kopie als Backup an.
- **iPad:** Lokal liegt automatisch nur der Stand des letzten Commits. Alles, was auf dem iPad entsteht, landet in einem **eigenen iPad-Branch**, der später geprüft und übernommen wird.

Details: [Plattformen](../software-architektur/plattformen.md).

## Stand

Git ist **zum Teil angebunden**, gebaut in M1 ([#23](https://github.com/ghostcrawler24/Formwerk/issues/23), [#25](https://github.com/ghostcrawler24/Formwerk/issues/25), [#33](https://github.com/ghostcrawler24/Formwerk/issues/33)). Der Aufbau der Git Integration ist gebaut, wie am 17.10.2026 beschlossen ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md#versioncontrol-version-control-und-version-control-git)): `trait VersionControl` im Crate `version-control`, lokales Git über libgit2 (gebündelt, statisch gelinkt) im Crate `version-control-git`; der Application Orchestrator kennt nur den Trait, sodass Web und iPad später eine Umsetzung über GitHub bekommen können. Sie kann ein **Repository sicherstellen**: Ist ein Projektordner beim Anlegen oder Öffnen selbst kein Repository, wird eines angelegt, mit Standard-Branch `main` und einer `.gitignore`, die `.cache/` ausschließt, ohne Commit. Übergeordnete Ordner werden nie durchsucht; ein Projekt in einem anderen Repository bekommt ein eigenes, und das andere bleibt unverändert. Außerdem kann sie prüfen, ob es **Working Changes** gibt, und einen **Model Commit** machen, den der Application Orchestrator anbietet; in der App kommt er mit dem Dialog in der Topbar ([#33](https://github.com/ghostcrawler24/Formwerk/issues/33)). Der Model Commit nimmt alles im Projektordner auf, was `.gitignore` nicht ausschließt, also nie `.cache/`, auch gelöschte Dateien. Autor sind Name und E-Mail aus der Git-Konfiguration (`user.name`, `user.email`); fehlen sie, nennt die Meldung die fehlenden Einstellungen. Ohne Nachricht, solange der Kernel im Projektordner Fehler findet, und ohne Working Changes („Keine Änderungen“) entsteht kein Commit. Beim Anlegen eines Projekts entsteht keiner; der erste Model Commit des Nutzers ist der erste Commit. Die Nachricht beginnt mit der Nachricht des Nutzers; gibt es Warnungen, folgt nach einer Leerzeile der Abschnitt `Warnungen:` mit einer Zeile pro Warnung (Bauteil-ID, Meldung des Kernels), z. B.:

```text
Notiz zur Tür

Warnungen:
- annotation-orphaned-door-note: annotation annotation-orphaned-door-note is orphaned: related 3D Object door-missing is missing
```

Eine Ansicht der Working Changes gibt es noch nicht (M8). Gebaut ist außerdem der Baustein für die spätere Working-Changes-Ansicht: `cad-agent-kernel summarize` vergleicht zwei Projektordner und listet die Änderungen pro Bauteil auf (siehe [Project Kernel](../software-architektur/project-kernel.md)). Der folgende Ausgabetext ist in einem Test festgehalten:

```text
Change Summary
- Updated 3D Object wall-001
  status: valid
  records: objects/wall-001/object.json -> objects/wall-001/object.json
- Created 3D Object door-001 hosted by wall-001
  status: valid
  records: <none> -> objects/wall-001/door-001.json
- Created 3D Object window-001 hosted by wall-001
  status: valid
  records: <none> -> objects/wall-001/window-001.json
```

Quellen: ADR [0001](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0001-model-branches-map-to-git-branches.md)–[0003](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0003-change-proposals-enforce-host-dependency-order.md), [0013](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0013-ai-commands-record-provenance.md)–[0018](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0018-ask-mode-is-not-written-to-project-provenance.md), [0028](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0028-chat-history-is-user-local-by-default.md), [0030](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0030-mvp-is-local-first-without-remote-collaboration.md), [0031](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0031-mvp-compares-local-branches-without-full-merge-resolution.md), [0115](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0115-related-view-documentation-is-marked-stale-not-auto-deleted.md)–[0118](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0118-validation-warning-summaries-live-only-in-model-commit-metadata.md) · Code: [`change_summary.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/change_summary.rs) · Leere Stubs: [`dokumentation/cadagent/git/git.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/git.md), [`löschverhalten.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/l%C3%B6schverhalten.md)
