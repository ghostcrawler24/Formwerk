# Plattformen: Desktop, Web, iPad

**Stand:** Beschlossen am 08.10.2026, nicht gebaut

Formwerk wird **zuerst als Desktop-App** gebaut. Die Architektur bleibt aber so modular, dass später eine **Web-Version** und eine **für das iPad optimierte Version** ohne Neubau möglich sind. Dafür sind die Stellen, die sich je Plattform unterscheiden, hinter Schnittstellen gelegt (siehe [Modularität](README.md#modularität)).

| Plattform | Stand |
| --- | --- |
| Desktop | Erste Version |
| Web | Später |
| iPad | Später, **nicht in der ersten Version** |

Die genaue Abgrenzung der ersten Version gegenüber dem, was später geplant ist, folgt noch.

## Was sich je Plattform unterscheidet

| Stelle | Desktop | Web | iPad | Schnittstelle |
| --- | --- | --- | --- | --- |
| **Verbindung UI ↔ Kern** | Tauri IPC | Rust-Kern als WebAssembly im Browser oder auf einem Server | Tauri 2 (läuft auch auf iOS) | `BackendClient` in der UI |
| **Projektablage** | Vollständiger Git-Ordner auf der Festplatte | Online beim Anbieter, lokal nichts; optional eine lokale Kopie als Backup | Automatisch der Stand des letzten Commits; mehr nur durch manuellen Export | `trait ProjectStore` |
| **Git** | Lokal, volle Historie | Nur über Verbindung zu einem Anbieter (GitHub o. ä.) | Nur über Verbindung zu einem Anbieter, Arbeit landet in einem iPad-Branch | `trait VersionControl` |
| **Plugins** | Ja | Vorerst nein | Vorerst nein | `Plugin Manager` |
| **Eingabe** | Maus und Tastatur | Maus und Tastatur | **Finger und Apple Pencil**; Maus und Tastatur nur optional | Pointer Events |
| **Rendering** | three.js in der Webview | three.js im Browser | three.js in der Webview | `Viewport` (siehe [Rendering und Export](rendering-export.md)) |

Weil die UI nur über `BackendClient` mit dem Kern spricht, bleibt **dieselbe React-UI auf allen drei Plattformen nutzbar**. Für das iPad kommt ein eigenes Layout für Touch dazu, die Logik bleibt gleich.

Auf Web und iPad läuft Git wie bei Claude Code im Web über eine Verbindung zu einem Anbieter (GitHub o. ä.). Der [Project Kernel](project-kernel.md) prüft auf allen Plattformen gleich. Er hat nur `serde_json` als Abhängigkeit und lässt sich deshalb ohne Umbau nach WebAssembly und iOS kompilieren.

## Web: rein online

- Die Web-Version ist **rein online**. Im Normalfall werden **keine Daten lokal gespeichert**, das Projekt liegt beim Anbieter.
- Bei Bedarf lässt sich eine **lokale Kopie als Backup** speichern. Sie hat **keine Verbindung zur Web-Version** und wird nicht automatisch abgeglichen.

## iPad: Ablage und iPad-Branch

- **Automatisch gespeichert** wird nur der **Stand des letzten Commits** (technisch ein Shallow Clone mit Tiefe 1) plus die eigenen Working Changes. Das hält den Platzbedarf klein.
- **Ältere Stände und andere Branches** werden vom Anbieter geladen oder müssen **manuell exportiert** werden.
- Der Schwerpunkt liegt auf der **Online-Verbindung zu Git**. Ohne Internet kann man lokal speichern (Save), ein Model Commit braucht aber eine Verbindung.
- **Alles, was auf dem iPad entsteht, landet in einem eigenen iPad-Branch.** Dieser Branch wird später geprüft und übernommen, über den Branch-Vergleich mit dem Übernehmen einzelner Änderungen (siehe [Git-Struktur](../git-struktur/README.md#umfang-im-mvp)). So gibt es auf dem iPad nie einen Konflikt mit neueren Ständen.

## iPad: Eingabe und Flow Mode

- **Hauptbedienung sind Finger und Apple Pencil.** Externe Maus und Tastatur werden unterstützt, sind aber nicht der Schwerpunkt. Tastenkürzel sind deshalb nur eine Abkürzung, nie der einzige Weg zu einer Funktion.
- Werkzeuge reagieren auf allgemeine Zeiger-Ereignisse (Pointer Events), die Maus, Finger und Stift gleich abdecken.
- Der [Flow Mode](../ui/README.md#flow-mode) wird für das iPad **vereinfacht**: Die Bedienung soll möglichst knapp sein, und Formwerk übernimmt im Hintergrund automatisch Schritte für den Nutzer.

## Offen

- **Was genau der Flow Mode auf dem iPad automatisch übernimmt**, ist nicht festgelegt. Auch automatische Schritte laufen wie jede Änderung über den Project Kernel (siehe [KI-Änderungsablauf](ki-aenderungsablauf.md)).
- ⚠ **Desktop und Remote:** Das MVP ist laut ADR [0030](https://github.com/ghostcrawler24/CAD-Agent/blob/4471135/docs/adr/0030-mvp-is-local-first-without-remote-collaboration.md) rein lokal, ohne Push/Pull. Um einen iPad- oder Web-Branch auf dem Desktop zu prüfen und zu übernehmen, braucht der Desktop später Push/Pull zu demselben Anbieter.
- **Exakte Geometrie im Web:** OpenCascade ist eine große C++-Bibliothek. Im Browser macht es die Web-Version schwer und langsam. Die `trait GeometryEngine` erlaubt dort eine leichtere Engine oder das Rechnen auf einem Server.
