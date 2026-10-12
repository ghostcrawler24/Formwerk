# Git-Struktur

## Grundidee

Jedes Projekt **ist** ein Git-Repository (Aufbau: [Text-basiertes Speichern](../text-basiertes-speichern/README.md)). Dieselben stabilen IDs, mit denen die KI Bauteile anspricht, nutzt Git, um sie über die Historie zu verfolgen. In der App sieht der Nutzer keine Dateien, sondern **Bauteile**: „Fenster window-001 erstellt“ statt „Datei hinzugefügt“.

## Formwerk-Begriffe und Git

| Formwerk | Git | Erklärung |
| --- | --- | --- |
| **Save** | – (nur Dateien schreiben) | Manuell oder im Intervall. **Kein** Commit. |
| **Working Changes** | ungespeicherte Änderungen (`git status`) | Angezeigt als Liste von Bauteilen, nicht von Dateien |
| **Change Entry** | eine Zeile im Diff | „Wand wall-001 geändert“; der Dateipfad ist nur ein technisches Detail |
| **Model Commit** | `git commit` | Speichert zusätzlich eine Zusammenfassung der Warnungen (z. B. veraltete Bemaßungen) |
| **Model Branch** | `git branch` (1:1) | Varianten parallel entwickeln |
| **Provenance Log** | Datei `provenance.jsonl` im Repo | Wer oder was (Nutzer, KI, Workflow, Routine, Import) hat welches Bauteil erzeugt oder geändert. Wird mit committet. |

## Ablauf

```mermaid
flowchart LR
    edit["Modell bearbeiten<br/>Nutzer, KI oder Workflow"] --> check["Project Kernel<br/>prüft die Änderung"]
    check -->|gültig| save["Save<br/>Dateien auf Platte"]
    check -->|ungültig| block["blockiert"]
    save --> wc["Working Changes<br/>Liste der Change Entries"]
    wc --> commit["Model Commit<br/>= Git-Commit"]
    commit --> branch["Model Branch<br/>= Git-Branch"]
    branch -.->|"vergleichen, einzelne<br/>Änderungen übernehmen"| other["anderer Model Branch"]
```

## Umfang im MVP

- **Drin:** lokale Branches anlegen, wechseln und visuell vergleichen; einzelne Änderungen aus einem anderen Branch übernehmen.
- **Nicht drin:** Push/Pull, gemeinsame Remotes, Rechte, echtes Mergen mit Konfliktlösung.
- **Bei Vorschlägen:** Ein Fenster kann erst angenommen werden, wenn über seine Wand entschieden ist (Abhängigkeitsreihenfolge).
- **Provenance:** Bei KI-Aktionen werden der Auftrag und das strukturierte Ergebnis protokolliert. Ask-Mode-Fragen landen nicht im Projekt, der Chatverlauf bleibt lokal (siehe [KI-Änderungsablauf](../software-architektur/ki-aenderungsablauf.md)).

## Web und iPad

Der Ablauf oben gilt für den **Desktop**: lokales Git mit voller Historie. Auf **Web und iPad** (beide später) gibt es kein vollständiges lokales Repo. Git läuft dort nur über eine Verbindung zu einem Anbieter (GitHub o. ä.):

- **Web:** rein online. Lokal wird nichts gespeichert, außer man legt bewusst eine lokale Kopie als Backup an.
- **iPad:** Lokal liegt automatisch nur der Stand des letzten Commits. Alles, was auf dem iPad entsteht, landet in einem **eigenen iPad-Branch**, der später geprüft und übernommen wird.

Details: [Plattformen](../software-architektur/plattformen.md).

## Stand

Git selbst ist **noch nicht angebunden**. Gebaut ist der Baustein für die spätere Working-Changes-Ansicht: `cad-agent-kernel summarize` vergleicht zwei Projektordner und listet die Änderungen pro Bauteil auf (siehe [Project Kernel](../software-architektur/project-kernel.md)). Der folgende Ausgabetext ist in einem Test festgehalten:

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
