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
| Visuelle Darstellung | Stände (Commits) und Branches als Grafik, z. B. als Verlaufsbaum. Gebaut mit M8 ([#362](https://github.com/ghostcrawler24/Formwerk/issues/362)): eine Spur pro Branch, Verzweigungen und Merge-Commits mit zwei Eltern, die Namen der Branches an ihren Commits (siehe [Stand](#stand)) |
| Planindex | „Neuer Index“ auf einem Layout erstellt einen Commit mit Git-Tag (z. B. `layout-03/C`). Die Historie lässt sich auf **nur Index-Commits** filtern (beschlossen am 13.10.2026, siehe [Planindex](../plaene/plaene-README.md#planindex)) |

- **Geänderte ADRs:** ADR [0030](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0030-mvp-is-local-first-without-remote-collaboration.md) sah ein rein lokales MVP ohne Push/Pull und Remotes vor, ADR [0031](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0031-mvp-compares-local-branches-without-full-merge-resolution.md) nur den Branch-Vergleich ohne echtes Mergen. Beide werden an diesen Beschluss angepasst (siehe [Geänderte ADRs](../mvp.md#geänderte-adrs)).
- **Anmeldung bei GitHub:** über **Login im Browser** (OAuth), wie in VS Code. Der Zugang wird im Schlüsselbund des Betriebssystems gespeichert, nie im Projekt.
- **Rechte** (beschlossen am 12.10.2026): Formwerk verwaltet **keine eigenen Rechte**. Es gilt, was auf GitHub eingestellt ist (Mitglieder des Repos, geschützte Branches). Lehnt GitHub einen Push ab, zeigt Formwerk eine verständliche Meldung.
- **Issues und Bauteile** (beschlossen am 12.10.2026): Eine Bauteil-ID mit `#` in einem Issue, z. B. „#wall-001 zu dünn“, wird zum **Link**. Ein Klick wählt das Bauteil im Modell aus. In den Eigenschaften eines Bauteils sieht man, welche Issues es erwähnen. Die Schreibweise ist dieselbe wie im KI-Chat (siehe [UI](../ui/ui-README.md#ki-chat)).
  - Wird ein Bauteil beim Merge umnummeriert, zeigen alte Issues weiter auf die alte ID. Formwerk löst sie über den Eintrag im Provenance Log auf.
- **Bei Vorschlägen:** Ein Fenster kann erst angenommen werden, wenn über seine Wand entschieden ist (Abhängigkeitsreihenfolge).
- **Provenance:** Bei KI-Aktionen werden der Auftrag und das strukturierte Ergebnis protokolliert. Ask-Mode-Fragen landen nicht im Projekt, der Chatverlauf bleibt lokal (siehe [KI-Änderungsablauf](../software-architektur/ki-aenderungsablauf.md)).

## Merge und Konflikte

**Stand:** Beschlossen am 12.10.2026, im Prototyp P2 am 17. und 18.11.2026 neu gefasst ([ADR 0016](../../docs/adr/0016-merge-pro-bauteil-in-zwei-schritten.md), [#351](https://github.com/ghostcrawler24/Formwerk/issues/351)). Gebaut ist der Merge ohne Widerspruch bis zum Merge-Commit ([#363](https://github.com/ghostcrawler24/Formwerk/issues/363), siehe [Stand](#stand)) und die Prüfung des Ergebnisses mit Nachbesserungen ([#369](https://github.com/ghostcrawler24/Formwerk/issues/369)); Antworten pro Eintrag, Widersprüche, Umnummerieren, die drei Grundrisse und der Merge von Storeys, CAD-Attributen und übrigen Dateien folgen in M8.

Formwerk mergt **nach Bedeutung, nicht nach Textzeilen** wie Git. Der Project Kernel vergleicht jede Seite pro Bauteil und pro Parameter mit dem **gemeinsamen Stand** der beiden Branches. Der Branch, **in den** gemergt wird (das Ziel, meist `main`), ist der **Grundbaustein**.

1. **Schritt 1 · Ziel bestätigen:** Jede Änderung des Ziels seit dem gemeinsamen Stand wird pro Bauteil **behalten** oder **zurückgenommen**.
2. **Schritt 2 · Hereinkommendes bearbeiten:** Jede Änderung des anderen Branch wird pro Bauteil **übernommen** oder **nicht übernommen**, gemessen am Ziel nach Schritt 1. Bei einem **Widerspruch** wählt der Nutzer, was gilt.
3. **Ergebnis:** erscheint erst nach beiden Schritten, verglichen mit dem gemeinsamen Stand (neu, geändert, gelöscht, gleich geblieben). Der Kernel prüft es neu; ein **Fehler** muss im Ergebnis gelöst sein, bevor der Merge-Commit entsteht.

| Fall | Beispiel | Verhalten |
| --- | --- | --- |
| **Gleiches Bauteil, verschiedene Parameter** | Ziel ändert die Höhe der Wand, der andere Branch die Dicke | **Kein Widerspruch:** Schritt 1 behält die Höhe, Schritt 2 übernimmt die Dicke |
| **Gleiches Bauteil, gleicher Parameter** | Ziel setzt die Höhe auf 3.00, der andere Branch auf 3.20 | **Widerspruch:** pro Parameter „wie Ziel“ oder „wie hereinkommend“. Wurde die Höhe in Schritt 1 zurückgenommen, ist es nur noch „übernehmen“ |
| **Gelöscht gegen geändert** | Ziel löscht die Wand, der andere Branch verschiebt ihr Fenster | **Widerspruch an der Wand**, nicht an jedem Fenster: „gelöscht lassen“ oder „wiederherstellen“ (mit allen Änderungen und neuen Fenstern darin, siehe [Verschachtelung](../text-basiertes-speichern/text-basiertes-speichern-README.md#verschachtelung)) |
| **Gleiche ID neu angelegt** | Beide Branches legen `wall-003` an | **Automatisch umnummeriert:** Das hereinkommende Bauteil bekommt die nächste freie Nummer (`wall-004`), alle Verweise und der Ordner gehen mit |
| **Einzeln passend, zusammen nicht** | Ziel schiebt das Fenster ans Wandende, der andere Branch kürzt die Wand | **Fehler** im Ergebnis: Ein Subblock, der nicht in seinen Host passt, ist ein Fehler (ab [#352](https://github.com/ghostcrawler24/Formwerk/issues/352), vorher eine Warnung nach [Fenster und Tür](../zeichenwerkzeuge/fenster-tuer.md)). Der Merge schließt erst ab, wenn das Fenster eingepasst, verschoben oder weggelassen ist (siehe [Fehler und Warnungen](../software-architektur/software-architektur-README.md#fehler-und-warnungen)). Gebaut mit [#369](https://github.com/ghostcrawler24/Formwerk/issues/369): Die Prüfung im Ergebnis zeigt pro Fehler an einem Subblock *Einpassen* („In Wand einpassen“), *Verschieben…* (Feld „Abstand entlang der Wand“) und *Weglassen* (das Bauteil fällt mit seinen Subblöcken aus dem Ergebnis); *Merge abschließen* bleibt bis dahin ausgegraut. Die Nachbesserungen gelten nach jeder neuen Antwort wieder; hat das Bauteil den Fehler nicht mehr oder fehlt es, fallen sie mit Hinweis weg. Sie stehen unter `answers.fixes` der Provenance-Datei (`fit`, `move` mit `centerDistanceAlongHost`, `omit`) und im Merge-Commit (z. B. „- window-001: eingepasst“) |
| **Warnung im Ergebnis** | Der andere Branch setzt eine Tür ein, die schmaler ist als das Mindestmass | **Sperrt nicht:** Warnungen stehen im Merge-Commit unter `Warnungen:` ([#369](https://github.com/ghostcrawler24/Formwerk/issues/369)) |
| **Ziel bewegt sich während des Merge** | Neben dem offenen Merge entsteht ein Commit auf dem Ziel, oder es gibt Working Changes | **Abschluss gesperrt:** Der Abschluss prüft noch einmal (keine Fehler, keine Working Changes, Ziel noch auf dem Commit vom Start), sonst kommt eine Meldung und nichts wird geschrieben |

- **Ansicht:** drei Grundrisse nebeneinander: Ziel und hereinkommend, je gegen den gemeinsamen Stand (grün neu, gelb geändert, rot gestrichelt gelöscht), und das Ergebnis, das erst nach beiden Schritten erscheint. Eine Antwort zeigt sich sofort: bestätigt (*behalten*, *übernehmen*) grau, zurückgenommen bzw. nicht übernommen wieder wie im gemeinsamen Stand. Was gerade dran ist, ist in Liste und Grundriss markiert; ein Klick auf eine Zeile zeigt das Bauteil in allen drei Grundrissen, ein Klick auf ein Bauteil markiert seine Zeile. Die drei haben einen gemeinsamen Storey-Wechsler und einen gekoppelten Ausschnitt (Zoomen und Verschieben in einem wirkt in allen), zeichnen mit der bestehenden Grundriss-Darstellung und sind nur lesbar (gebaut mit [#368](https://github.com/ghostcrawler24/Formwerk/issues/368)).
- **Umnummerieren** ist die einzige Ausnahme von der Regel „eine ID ändert sich nie“ (siehe [Bauteil-Datei](../text-basiertes-speichern/bauteil-datei.md)). Die Umbenennung steht mit dem Branch, aus dem das Bauteil kam, in einer eigenen Datei unter `provenance/merge/`; ein alter Verweis wie „#wall-003“ wird mit dem Branch aufgelöst, auf dem er geschrieben wurde.
- **`id-counters.json`** (gebaut seit M2, siehe [Wie IDs vergeben werden](../text-basiertes-speichern/bauteil-datei.md#wie-ids-vergeben-werden)): Legen zwei Branches Bauteile an, ändern beide die Datei. Beim Merge gilt **pro Schlüssel das Maximum**, danach die neuen Nummern; umgesetzt mit M8.
- **Reihenfolge:** Ein Fenster kommt erst an die Reihe, wenn über seine Wand entschieden ist; fällt die Wand weg, entfällt das Fenster mit (Abhängigkeitsreihenfolge).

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
- **Commit mit Beschreibung** (gebaut in M8, #359): Der Dialog des Model Commit hat eine Titelzeile und eine mehrzeilige **Beschreibung**; sie steht in der Nachricht zwischen Titel und dem Abschnitt `Warnungen:`. Der Verlauf zeigt den Titel, die Beschreibung beim Aufklappen.

## Web und iPad

Der Ablauf oben gilt für den **Desktop**: lokales Git mit voller Historie und Push/Pull zu GitHub. Auf **Web und iPad** (beide später) gibt es kein vollständiges lokales Repo. Git läuft dort nur über eine Verbindung zu einem Anbieter (GitHub o. ä.):

- **Web:** rein online. Lokal wird nichts gespeichert, außer man legt bewusst eine lokale Kopie als Backup an.
- **iPad:** Lokal liegt automatisch nur der Stand des letzten Commits. Alles, was auf dem iPad entsteht, landet in einem **eigenen iPad-Branch**, der später geprüft und übernommen wird.

Details: [Plattformen](../software-architektur/plattformen.md).

## Stand

Git ist **zum Teil angebunden**, gebaut in M1 ([#23](https://github.com/ghostcrawler24/Formwerk/issues/23), [#25](https://github.com/ghostcrawler24/Formwerk/issues/25), [#33](https://github.com/ghostcrawler24/Formwerk/issues/33)). Der Aufbau der Git Integration ist gebaut, wie am 17.10.2026 beschlossen ([ADR 0003](../../docs/adr/0003-trait-und-umsetzung-in-getrennten-crates.md#versioncontrol-version-control-und-version-control-git)): `trait VersionControl` im Crate `version-control`, lokales Git über libgit2 (gebündelt, statisch gelinkt) im Crate `version-control-git`; der Application Orchestrator kennt nur den Trait, sodass Web und iPad später eine Umsetzung über GitHub bekommen können. Sie kann ein **Repository sicherstellen**: Ist ein Projektordner beim Anlegen oder Öffnen selbst kein Repository, wird eines angelegt, mit Standard-Branch `main` und einer `.gitignore`, die `.cache/` ausschließt, ohne Commit. Übergeordnete Ordner werden nie durchsucht; ein Projekt in einem anderen Repository bekommt ein eigenes, und das andere bleibt unverändert. Außerdem kann sie prüfen, ob es **Working Changes** gibt, und einen **Model Commit** machen, den der Application Orchestrator anbietet; in der App kommt er mit dem Dialog in der Topbar ([#33](https://github.com/ghostcrawler24/Formwerk/issues/33)). Der Model Commit nimmt alles im Projektordner auf, was `.gitignore` nicht ausschließt, also nie `.cache/`, auch gelöschte Dateien. Autor sind Name und E-Mail aus der Git-Konfiguration (`user.name`, `user.email`); fehlen sie, nennt die Meldung die fehlenden Einstellungen. Ohne Nachricht, solange der Kernel im Projektordner Fehler findet, und ohne Working Changes („Keine Änderungen“) entsteht kein Commit. Beim Anlegen eines Projekts entsteht keiner; der erste Model Commit des Nutzers ist der erste Commit. Der Dialog hat ein Feld **Titel** und ein mehrzeiliges Feld **Beschreibung** (M8, [#359](https://github.com/ghostcrawler24/Formwerk/issues/359)); *Commit* ist ohne Titel ausgegraut, und eine Beschreibung allein ergibt keinen Commit. Er öffnet aus der Topbar und aus dem Knopf *Commit…* im Teil Working Changes des Panels Git, das danach neu lädt. Die Nachricht beginnt mit dem Titel; danach folgt, wenn vorhanden, nach einer Leerzeile die Beschreibung (getrimmt); gibt es Warnungen, folgt nach einer weiteren Leerzeile der Abschnitt `Warnungen:` mit einer Zeile pro Warnung (Bauteil-ID, Meldung des Kernels), z. B.:

```text
Notiz zur Tür

Warnungen:
- annotation-orphaned-door-note: annotation annotation-orphaned-door-note is orphaned: related 3D Object door-missing is missing
```

**Working Changes (M8, [#357](https://github.com/ghostcrawler24/Formwerk/issues/357)):** Das Panel **Git** links (eigener Tab „Git“, siehe [Linkes Panel](../ui/ui-README.md#linkes-panel-navigator-und-git)) zeigt im Teil *Working Changes* die Change Entries seit dem letzten Commit des aktuellen Branch, vor dem ersten Commit gegen ein leeres Projekt. Der Application Orchestrator (`working_changes`, Operation `workingChanges` am `BackendClient`) liest dazu den Stand des letzten Commits über `VersionControl` (`head_commit`, `write_commit_to`) einmal pro Commit ohne Checkout nach `.cache/commits/<id>/` und lässt den Project Kernel ihn mit dem Projektordner vergleichen. Die **Change Summary** vergleicht seit M8 **nach Bedeutung, nicht nach Text** (`record_diff.rs`): Ein Parameter ist ein Pfad unter dem Record (`parameters.height`); Objekte werden pro Schlüssel verglichen, Zahlen, Texte und Listen (z. B. die Achse) als ein Wert; ein **fehlendes Feld ist ein eigener Zustand**, nicht dasselbe wie `null` ([ADR 0015](../../docs/adr/0015-typen-mit-ueberschreibung.md)). Reine Formatierung (Einrückung, Reihenfolge der Schlüssel, `3` statt `3.0`) ergibt keinen Entry, und Storeys werden mit allen Feldern verglichen. Ein geänderter Entry trägt seine Parameteränderungen (Pfad, vorher, nachher), ein Entry eines Subblock nennt seinen Host, und ein gelöschter Host steht mit seinen gelöschten Subblöcken in **einem** Entry („Wand wall-003 mit window-004 gelöscht“). Die Change Entries einer einzelnen Änderung (`ChangeResult.entries`) bleiben einer pro Project Entity.

**CAD-Attribute in den Working Changes (M8, [#358](https://github.com/ghostcrawler24/Formwerk/issues/358)):** Die Change Summary nimmt die Einträge unter `cad/` pro Eintrag und Feld auf, auch wenn mehrere in einer Datei stehen (Layer, Layer-Kombination, Linientyp, Typ, Baustoff, Criteria Set …). Ein Entry heißt nach dem Eintrag („Layer Wand geändert“, Parameter `locked: false → true`); Umformatieren einer Datei ergibt nichts. Ein **Stiftset** mit 255 Stiften ergibt einen Entry **je geändertem, neuem oder gelöschtem Stift** (ID `<Stiftset-ID>/pen-<Nr.>`, Name „Stift 3 von Stiftset Standard“, Parameter `color`, `width` …), nicht einen für das Set; Felder des Sets selbst (z. B. `name`) sind ein eigener Entry. Ein Klick auf so einen Entry wählt nichts aus.

`cad-agent-kernel summarize` vergleicht zwei Projektordner auf dieselbe Weise und listet die Änderungen pro Bauteil mit ihren Parametern auf (siehe [Project Kernel](../software-architektur/project-kernel.md)); fehlt ein Feld auf einer Seite, steht dort `<missing>`. Der folgende Ausgabetext ist in einem Test festgehalten:

```text
Change Summary
- Updated 3D Object wall-001
  status: valid
  parameter: name: "Reference Wall" -> "Wall With Hosted Openings"
  records: objects/wall-001/object.json -> objects/wall-001/object.json
- Created 3D Object door-001 hosted by wall-001
  status: valid
  warning: objects/wall-001/door-001.json: door door-001 has a clear width of 0.78 m, below the minimum of 0.8 m
  records: <none> -> objects/wall-001/door-001.json
- Created 3D Object window-001 hosted by wall-001
  status: valid
  records: <none> -> objects/wall-001/window-001.json
```

Ein gelöschter Host mit Subblöcken heißt dort z. B. `Deleted 3D Object wall-003 with window-004`.

**Model Branches anlegen und wechseln (M8, [#360](https://github.com/ghostcrawler24/Formwerk/issues/360)):** `VersionControl` kennt in neutralen Typen den aktuellen Branch (`current_branch`, auch vor dem ersten Commit), die Liste der Branches (`branches`: `BranchInfo` mit Name, Commit, ob aktuell, nach Namen sortiert; vor dem ersten Commit nur `main` ohne Commit), **Anlegen** (`create_branch`, ab dem letzten Commit des aktuellen Branch oder ab einem Commit; der aktuelle Branch bleibt) und **Wechseln** (`switch_branch`). Der Name wird nach den Regeln von Git geprüft (`git check-ref-format --branch`); die Meldung nennt die verletzte Regel auf Deutsch, z. B. „„neue variante“ ist kein gültiger Name für einen Branch: Der Name darf keine Leerzeichen enthalten.“, ebenso „Einen Branch „main“ gibt es schon.“ und vor dem ersten Commit „Ein neuer Branch braucht einen ersten Model Commit.“. Wechseln schreibt den Stand des letzten Commits des anderen Branch in den Projektordner, Wort für Wort ohne Umwandlung der Zeilenenden; ignorierte Dateien (`.cache/`) bleiben. Working Changes sperren den Wechsel („Der Branch „main“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind.“), außer der andere Branch steht auf demselben Commit (dann bleibt der Ordner, wie bei `git switch`).

Der Application Orchestrator bietet dazu `branches`, `create_branch` und `switch_branch` (Operationen `branches`, `createBranch`, `switchBranch` am `BackendClient`). Ein **neuer Branch** entsteht ab dem aktuellen Stand und wird der aktuelle; Working Changes und Undo Steps kommen mit. **Wechseln** lädt das Projekt danach neu wie beim Öffnen: Die Undo Steps sind leer, ein offenes AI Change Set verfällt mit „Branch gewechselt“, die Zwischenablage der App und die Wahl der Sitzung (Stiftsets der Grundrisse, Umbau-Filter) bleiben; anders als beim Öffnen schreibt das Neuladen nichts (weder Agent-Doku noch fehlende CAD-Attribute). Das AI Change Set verfällt **vor** der Prüfung auf Working Changes, damit sein Provenance Log im Branch bleibt, in dem der Auftrag lief: Die Datei unter `provenance/ai/` ist dann eine Working Change und sperrt den Wechsel, bis sie committet ist.

**Wechseln mit Working Changes und Branch löschen (M8, [#361](https://github.com/ghostcrawler24/Formwerk/issues/361)):** Working Changes sperren den Wechsel nicht mehr für immer: `switch_branch(name, choice)` nimmt eine Wahl. Ohne Wahl bleibt es bei der Sperre mit der Meldung von oben. `commit` (Titel, Beschreibung) macht zuerst einen Model Commit auf dem Branch, auf dem die Änderungen entstanden sind, mit den Prüfungen jedes Model Commit; scheitert er (leerer Titel, Fehler im Projekt, Autor fehlt), ist seine Meldung die Antwort und es wird nichts gewechselt. `discard` setzt den Projektordner auf den letzten Commit zurück, auch neue Dateien, nie `.cache/` (`VersionControl::discard_working_changes`, wie `git reset --hard` plus `git clean -d` ohne ignorierte Dateien). Ohne Working Changes oder beim Wechsel auf den aktuellen Branch tut die Wahl nichts. Die Provenance-Datei eines AI Change Set, das beim Wechsel verfallen ist, gehört zu den Working Changes: `commit` nimmt sie in den Commit auf, `discard` entfernt sie mit allen neuen Dateien (der Nutzer verwirft damit alles Uncommittete, auch das Protokoll eines Vorschlags, der mit dem Branch ohnehin verfallen ist). **Löschen** (`delete_branch`, `VersionControl::delete_branch`) geht nicht für `main` („Der Branch „main“ lässt sich nicht löschen.“) und nicht für den aktuellen Branch („Der Branch „variante“ ist der aktuelle und lässt sich nicht löschen.“); `unmerged_commits` zählt die Commits, die in keinem anderen Branch stehen (Revwalk ab der Spitze, alle anderen Branches ausgeblendet), damit die App vor dem Löschen fragen kann. Die Commits eines gelöschten Branch bleiben im Repository, sind aber nur noch über ihre ID erreichbar. Operationen am `BackendClient`: `switchBranch(name, choice)` mit `choice` als `null`, `{ kind: "commit", title, description }` oder `{ kind: "discard" }`, `deleteBranch(name)` und `unmergedCommits(name)`.

**Verlauf als Grafik (M8, [#362](https://github.com/ghostcrawler24/Formwerk/issues/362)):** `VersionControl` liefert den Verlauf (`history(offset, limit)`: `CommitInfo` mit ID, Eltern, Titel, Beschreibung, Warnungen, Autor, Zeit und den Namen der Branches am Commit) in topologischer Reihenfolge, neueste zuerst, über alle Branches und seitenweise; vor dem ersten Commit ist er leer. Titel, Beschreibung und Warnungen liest `parse_commit_message` (Crate `version-control`) aus der Nachricht in der Form des Model Commit (Titel, Leerzeile, Beschreibung, Leerzeile, `Warnungen:` mit einer Zeile `- …` je Warnung); eine Nachricht ohne diese Form ergibt einen Titel und alles Weitere als Beschreibung. Ein Merge-Commit hat zwei Eltern. Der Application Orchestrator bietet `history(offset, limit)` (Wire `HistoryCommit`, die Zeit in Sekunden seit 1970) und `create_branch_at(name, commit_id)` (*Branch hier anlegen*; legt nur an, der aktuelle Branch bleibt; Operationen `history`, `createBranchAt` am `BackendClient`). Die UI rechnet die Spuren aus den Eltern selbst aus ([Linkes Panel](../ui/ui-README.md#linkes-panel-navigator-und-git)).

**Merge ohne Widerspruch (M8, [#363](https://github.com/ghostcrawler24/Formwerk/issues/363)):** `VersionControl` kennt zusätzlich den **gemeinsamen Stand** zweier Commits (`merge_base`, `None` bei Historien ohne gemeinsamen Commit) und den **Merge-Commit** (`merge_commit`: nimmt den Projektordner auf wie der Model Commit, mit dem letzten Commit des aktuellen Branch und dem des anderen Branch als Eltern; der andere Branch bleibt, wie er war). Das **Merge-Modell** liegt rein im Project Kernel (`merge/`, `MergeSession`): Es bekommt drei geladene Stände (gemeinsamer Stand, Ziel, hereinkommend) und die Namen und Commits der Branches, kennt weder Git noch das Dateisystem und rechnet bei jeder Abfrage alles neu aus den drei Ständen und den Antworten: die Einträge von **Schritt 1** (Änderungen des Ziels pro Bauteil, neu, geändert mit Parametern oder gelöscht mit seinen Subblöcken), die von **Schritt 2** (Änderungen des Hereinkommenden, gemessen am Ziel nach Schritt 1, mit Widersprüchen pro Parameter), Host vor Subblock (ein Eintrag ist gesperrt, bis über seinen Host entschieden ist, und entfällt mit ihm), die Antworten „Alle behalten“ und „Alle ohne Widerspruch übernehmen“ und, wenn beide Schritte fertig sind, das **Ergebnis** gegen den gemeinsamen Stand (neu, geändert, gelöscht, gleich geblieben) mit dem `ValidationReport` des Kernels. Ein Widerspruch bleibt offen, bis jeder seiner Parameter beantwortet ist; so lange gibt es kein Ergebnis. Gemergt werden bisher die 3D Objects; alle übrigen Records bleiben wie im Ziel.

Der Application Orchestrator bietet `merge_start`, `merge_state`, `merge_answer`, `merge_keep_all`, `merge_take_all_without_conflict`, `merge_finish` und `merge_abort` (Operationen `mergeStart` … `mergeAbort` am `BackendClient`). Gemergt wird immer **in den aktuellen Branch**. Der Start schreibt den gemeinsamen Stand und den Stand der Quelle einmal nach `.cache/commits/<id>/` und lädt sie mit dem Kernel; Working Changes sperren ihn („Ein Merge braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.“), ebenso ein laufender Merge, und hat die Quelle keinen Commit, der nicht schon im Ziel ist, kommt „Es gibt nichts zu mergen: „variante“ hat keinen Commit, der nicht schon in „main“ ist.“. Der Merge lebt nur im Speicher; Schließen des Projekts bricht ihn ab, und solange er läuft, sind Wechseln und Anlegen eines Branch gesperrt („Während eines Merge lässt sich der Branch nicht wechseln.“). **Abbrechen** ändert nichts. **Merge abschließen** prüft noch einmal (beide Schritte fertig, kein Fehler im Ergebnis, keine Working Changes, das Ziel steht noch auf dem Commit vom Start), lässt ein offenes AI Change Set mit „Merge abgeschlossen“ verfallen (sein Provenance Log kommt in den Merge-Commit), schreibt über den Kernel die geänderten und gelöschten Records, `id-counters.json` (pro Schlüssel das Maximum der drei Stände) und die Datei `provenance/merge/<Zeit>-<Kurz-ID>.json` (Zeit ohne `:`, Kurz-ID = die ersten sieben Zeichen des Commits der Quelle), macht den Merge-Commit „Merge <Quelle> in <Ziel>“ und lädt das Projekt neu wie nach einem Wechsel (Undo Steps leer). Schlägt der Commit fehl, bekommen die geschriebenen Dateien ihren Text von vorher zurück. Ein Record, den der Merge nicht verändert, wird Wort für Wort aus seinem Branch übernommen. Die Nachricht des Merge-Commits nennt nach einer Leerzeile die Antworten, die nicht „behalten“ oder „übernehmen“ waren, und danach die Warnungen des Ergebnisses:

```text
Merge variante in main

- wall-001: zurückgenommen
- wall-002: nicht übernommen

Warnungen:
- wall-003: …
```

Die Provenance-Datei hat die in [#354](https://github.com/ghostcrawler24/Formwerk/issues/354) bestätigten Felder (`renumbered` bleibt bis zum Umnummerieren leer, `fixes` siehe unten):

```json
{
  "time": "2026-11-19T10:12:00Z",
  "target": "main",
  "source": "variante",
  "baseCommit": "<sha>",
  "targetCommit": "<sha>",
  "sourceCommit": "<sha>",
  "renumbered": [],
  "answers": {
    "step1": [{ "entityId": "wall-001", "decision": "keep" }],
    "step2": [{ "entityId": "wall-001", "decision": "take" }],
    "fixes": []
  }
}
```

In der App startet das Kontextmenü *In <aktuell> mergen* im Teil *Branches* den Merge und öffnet in der Mitte den Tab *Merge <Quelle> → <Ziel>*: oben die Schrittleiste (Schritt 1, Schritt 2, Ergebnis) mit der Zahl der entschiedenen Einträge, darunter die Liste des Schritts mit *Alle behalten* bzw. *Alle ohne Widerspruch übernehmen*, im Ergebnis die Liste gegen den gemeinsamen Stand, die Prüfung und *Merge abschließen* (ausgegraut bei einem Fehler), unten *Abbrechen*. Das × des Tabs bricht den Merge ebenfalls ab. Antworten pro Eintrag folgen.

Über der Schrittleiste stehen die drei Grundrisse ([#368](https://github.com/ghostcrawler24/Formwerk/issues/368), siehe [Ansicht](#merge-und-konflikte)). Der Application Orchestrator liefert sie mit `merge_scene(storey_id)` (Operation `mergeScene` am `BackendClient`): je Seite die Szene des Storey wie im Grundriss, ohne Umbau-Filter, mit dem Stiftset, das das Projekt dem Grundriss gibt, und die Färbung pro Bauteil (`marks`: `entityId`, `change` = `created`/`updated`/`deleted`, `confirmed`). Die Seiten rechnet das Merge-Modell des Project Kernel (`MergeSession::preview`): das Ziel mit den in Schritt 1 zurückgenommenen Bauteilen wie im gemeinsamen Stand, das Hereinkommende ebenso mit den in Schritt 2 nicht übernommenen (erst wenn Schritt 1 fertig ist), das Ergebnis erst nach beiden Schritten. Was eine Seite gelöscht hat, ist nicht in ihrer Szene; Meshes und Umrisse kommen aus dem gemeinsamen Stand (`deletedMeshes`, `deletedOutlines`) und werden nur gestrichelt darübergezeichnet, ein Klick trifft sie nicht. Bis #370 haben alle Seiten die Storeys und CAD-Attribute des Ziels. Jede Seite hält ihre Meshes in einem eigenen Cache.

**Widerspruch pro Parameter (M8, [#365](https://github.com/ghostcrawler24/Formwerk/issues/365)):** Haben beide Branches denselben Parameter verschieden geändert, zeigt Schritt 2 ihn mit beiden Werten und den Wahlen *wie <Ziel>* und *wie <Quelle>* (Antwort `target` bzw. `incoming` unter dem Schlüssel `<Eintrag>|<Pfad>`, z. B. `chg:wall-001|parameters.height`); die übrigen Parameter desselben Bauteils kommen mit. Ein Parameter, der auf einer Seite fehlt (Wert vom Typ) und auf der anderen gesetzt ist, ist ein Widerspruch ([ADR 0015](../../docs/adr/0015-typen-mit-ueberschreibung.md)). Der Eintrag gilt als übernommen, sobald jeder Widerspruch beantwortet ist; als Ganzes übernehmen oder nicht übernehmen lässt er sich nicht. *Alle ohne Widerspruch übernehmen* lässt ihn offen, das Ergebnis bleibt bis dahin ausgegraut. Nimmt Schritt 1 den Parameter zurück, verschwindet der Widerspruch samt Antwort, und es bleibt ein einfaches *übernehmen*. Die Provenance-Datei hält jede Antwort pro Parameter mit Pfad fest (`{"entityId": "wall-001", "path": "parameters.height", "decision": "incoming"}`), der Merge-Commit listet sie als `- wall-001 parameters.height: wie variante`.

**Gelöscht gegen geändert (M8, [#366](https://github.com/ghostcrawler24/Formwerk/issues/366)):** Löscht ein Branch ein Bauteil, in dem der andere etwas geändert oder neu gesetzt hat, fragt Schritt 2 **einmal an der obersten gelöschten Stelle** (der Wand, nicht jedem Fenster), und die Antwort gilt für alles darin, auch für neue Fenster der anderen Seite. Hat das Ziel gelöscht, ist es ein Eintrag der Art `restore` (Schlüssel `res:<ID>`, z. B. `res:wall-001`) mit *Gelöscht lassen* (`skip`) oder *Wiederherstellen wie <Quelle>* (`take`: das Bauteil mit allem darin, wie die Quelle es hat); hat die Quelle gelöscht, ist es der Eintrag `del:<ID>` mit *Löschen* (`take`, auch neue Fenster des Ziels darin gehen) oder *Behalten* (`skip`). Der Eintrag nennt in `against`, was die andere Seite darin geändert oder neu gesetzt hat; *Alle ohne Widerspruch übernehmen* lässt ihn offen. Wird eine gelöschte Wand behalten oder wiederhergestellt, kommen ihre Anschlüsse aus dem gemeinsamen Stand zurück (auch an der Partnerwand); ein Anschluss an eine Wand, die es im Ergebnis nicht gibt, fällt weg. In der Provenance-Datei stehen die Antworten als `restore`, `keepDeleted`, `delete` bzw. `keep`, im Merge-Commit als `- wall-001: wiederhergestellt`, `gelöscht gelassen`, `gelöscht` bzw. `behalten`.

**Ergebnis prüfen und nachbessern (M8, [#369](https://github.com/ghostcrawler24/Formwerk/issues/369)):** Ein Fehler im Ergebnis sperrt den Abschluss („Das Ergebnis hat 1 Fehler; der Merge lässt sich erst abschließen, wenn sie behoben sind.“). Pro Fehler an einem Subblock gibt es im Ergebnis drei **Nachbesserungen** (`MergeSession::fix`, Orchestrator `merge_fix`, Operation `mergeFix` mit `{ kind: "fit" }`, `{ kind: "move", centerDistance }` oder `{ kind: "omit" }`): *Einpassen* und *Verschieben…* wenden die Befehle „In Wand einpassen“ und „Öffnung verschieben“ ohne deren Prüfung auf das Ergebnis an, *Weglassen* nimmt das Bauteil mit seinen Subblöcken heraus. Eine Nachbesserung ersetzt eine frühere am selben Bauteil und gilt nach jeder neuen Antwort wieder; hat das Bauteil im Ergebnis (vor den Nachbesserungen) keinen Fehler mehr oder fehlt es, fällt sie mit einem Hinweis weg („„Einpassen“ an window-001 entfällt: window-001 hat im Ergebnis keinen Fehler mehr.“). Der Merge-Commit nennt sie nach den Antworten („- window-001: eingepasst“, „verschoben“, „weggelassen“), die Provenance-Datei unter `answers.fixes`, z. B. `{ "entityId": "window-001", "fix": "move", "centerDistanceAlongHost": 3.0 }`. Im Tab steht unter jedem solchen Fehler die Gruppe *Nachbessern von <ID>*; *Verschieben…* öffnet das Feld „Abstand entlang der Wand“ (in m).

**Gleiche neue ID umnummerieren (M8, [#367](https://github.com/ghostcrawler24/Formwerk/issues/367)):** Legen beide Branches dieselbe ID neu an, mit verschiedenem Inhalt, bekommt beim **Start** des Merge das **hereinkommende** Bauteil ohne Frage eine neue ID (`MergeSession::renumbered`, `Renumbering` mit `from`, `to`, `branch`): die höchste Nummer seines Präfixes (aus dem Modul pro Bauteilart, [#356](https://github.com/ghostcrawler24/Formwerk/issues/356)) in den Zählern und den vorhandenen IDs beider Branches plus 1, Hosts vor ihren Subblöcken. Ein Subblock, der nur wegen seines umnummerierten Host anders ist, behält seine ID. Mit dem Bauteil ändern sich alle Verweise darauf (Strings unter `references`, auch verschachtelt wie `connections[].wallRef`, und Felder, die auf `Ref`/`Refs` enden) und sein Ordner unter `objects/` samt den Dateien seiner Subblöcke (`objects/wall-003/window-001.json` wird `objects/wall-004/window-001.json`). Schritt 2 nennt den alten Namen („Wand wall-004 erstellt (offen) hieß in variante wall-003“, Feld `renamedFrom` am `MergeEntry`), `id-counters.json` nimmt nach dem Maximum der drei Stände die neuen Nummern, die Provenance-Datei nennt die Umnummerierung unter `renumbered` (`{"from": "wall-003", "to": "wall-004", "branch": "variante"}`) und die Nachricht des Merge-Commits nach den Antworten eine Zeile „- wall-003 aus variante heißt jetzt wall-004“.

Der Kernel **liest** die Dateien unter `provenance/merge/` als eigene Art von Eintrag (`read_merge_logs`, `MergeLog`); eine Datei, die kein gültiger Eintrag ist (kein JSON oder ein Pflichtfeld fehlt), ist eine **Warnung** am Log, kein Fehler. `resolve_old_id(logs, id, written_on)` bildet eine alte ID samt dem Branch (oder dem Commit der Quelle), auf dem sie geschrieben wurde, auf die heutige ID ab: „#wall-003“ aus `variante` meint nach dem Merge oben `wall-004`, aus `main` weiter `wall-003`. Das Auflösen in Issues kommt mit M9. CAD-Attribute mit gleicher neuer ID (je ein neuer Layer auf jeder Seite) nummeriert der Merge noch nicht um; sie kommen mit dem Merge der CAD-Attribute ([#370](https://github.com/ghostcrawler24/Formwerk/issues/370)).

Quellen: ADR [0001](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0001-model-branches-map-to-git-branches.md)–[0003](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0003-change-proposals-enforce-host-dependency-order.md), [0013](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0013-ai-commands-record-provenance.md)–[0018](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0018-ask-mode-is-not-written-to-project-provenance.md), [0028](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0028-chat-history-is-user-local-by-default.md), [0030](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0030-mvp-is-local-first-without-remote-collaboration.md), [0031](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0031-mvp-compares-local-branches-without-full-merge-resolution.md), [0115](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0115-related-view-documentation-is-marked-stale-not-auto-deleted.md)–[0118](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0118-validation-warning-summaries-live-only-in-model-commit-metadata.md) · Code: [`change_summary.rs`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/crates/project-kernel/src/change_summary.rs) · Leere Stubs: [`dokumentation/cadagent/git/git.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/git.md), [`löschverhalten.md`](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/dokumentation/cadagent/git/l%C3%B6schverhalten.md)
