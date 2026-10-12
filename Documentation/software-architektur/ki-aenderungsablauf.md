# KI-Änderungsablauf

**Stand:** Beschlossen, nicht gebaut

Die KI ändert das Modell wie jeder andere Weg **nur über den Project Kernel** (siehe [Grundregel](software-architektur-README.md#bausteine)). Auch im Full Access Mode darf sie die Prüfung nicht umgehen; nur die Freigabe durch den Nutzer entfällt.

| AI Interaction Mode | Verhalten |
| --- | --- |
| **Ask** | Nur antworten, keine Änderung. Landet nicht im Provenance Log. |
| **Approval** | KI schlägt ein AI Change Set vor, der Nutzer gibt es ganz oder pro Eintrag frei. |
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

Quellen: ADR [0019](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0019-full-access-mode-applies-directly-with-reviewable-summary.md), [0023](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0023-all-model-change-paths-use-the-same-validation-rules.md)–[0027](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0027-ai-provenance-stores-structured-results-not-raw-responses.md)
