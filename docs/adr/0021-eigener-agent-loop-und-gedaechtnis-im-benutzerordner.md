# Eigener Agent-Loop, Gedächtnis im Benutzerordner, fremde Harness nur von aussen

Der AI Harness (M23) behält den **eigenen Agent-Loop** in Rust im AI Orchestrator und baut ihn um; ein Agent-SDK kommt nicht dazu. Das **Gedächtnis** der KI liegt im **Benutzerordner** unter `ai/memory/`, nie im Projekt und nie in Git. Ein **MCP-Server** gehört nicht zu M23. Ein fremder Harness wird nur **von aussen** angebunden, und das öffentliche Repo enthält ihn nie. Vorgeschlagen im Spec von M23 ([#488](https://github.com/ghostcrawler24/Formwerk/issues/488)), freigegeben vom Nutzer am 28.12.2026 (CP0); die Regel zum fremden Harness kam am selben Tag als Nachtrag dazu.

## Kontext

Die KI schreibt über Befehle des Kernels ([ADR 0012](0012-lesen-direkt-schreiben-ueber-befehle.md)). Approval, AI Access, Undo und Provenance hängen in Rust am AI Change Set. Netz ist nur in den Adapter-Crates erlaubt ([ADR 0008](0008-netzzugriff-nur-in-den-adapter-crates.md)), und Formwerk kennt mehrere Anbieter: Claude, OpenAI und lokale Server. Zwischen zwei Gesprächen vergisst die KI heute alles; die Gespräche selbst liegen schon im Benutzerordner.

## Entscheidungen

- **Loop:** Der AI Orchestrator plant die Runden, ruft den KI-Anbieter über `AiProvider` auf und führt die Werkzeuge aus. Sein Lock gilt nur für Kontext und Werkzeuge, nie während des Anbieter-Aufrufs.
- **Gedächtnis:** eine Liste von Vorgaben, je Projekt in `ai/memory/<Projekt-ID>.json` und für alle Projekte in `ai/memory/global.json`. Die KI schlägt eine Vorgabe vor; gespeichert wird sie erst, wenn der Nutzer sie bestätigt, auch im Full Access Mode, weil Undo das Gedächtnis nicht erreicht. Frühere Gespräche liest die KI nur auf Abruf.
- **Werkzeuge:** Alle Werkzeuge der KI kommen aus einem Register (AI Command Registry). Ein MCP-Server wäre später nur eine weitere Ausgabe dieses Registers.
- **Fremder Harness:** Er wird hinter einer von zwei Stellen angebunden, dem Register oder dem Vertrag des KI-Anbieters, und liegt in einem eigenen, privaten Repo. Hier stehen nur diese allgemeinen Stellen.

## Considered Options

- **Claude Agent SDK als Sidecar:** Das SDK gibt es für Python und TypeScript. Die App bekäme eine zweite Laufzeit, wäre an Claude gebunden, und der Schreibweg müsste aus dem Sidecar zurück in den Orchestrator.
- **Offizielles Rust-SDK statt eigener Übersetzung in `ai-claude`:** ändert am Loop nichts; es bliebe ein Tausch im Adapter und ist später möglich.
- **Gedächtnis im Projekt, versioniert:** Das Team teilte die Vorgaben, aber persönliche Angaben kämen ungewollt in Git. Als Schalter je Projekt bleibt das später möglich.
- **Memory-Tool des Anbieters:** läuft nur bei diesem Anbieter; ein eigenes Werkzeug läuft bei jedem.
- **Lesender MCP-Server in M23:** Externe Agents bekämen die Doku, die [ADR 0017](0017-agent-doku-nicht-im-projektordner.md) bewusst in der App hält. Falls gewünscht, ein eigener Meilenstein.
- **Fremden Harness als optionales Feature oder Submodul ins Repo:** Schon Name, Konfiguration oder Verweis wären öffentlich, und ein Build könnte davon abhängen.

## Consequences

- Formwerk pflegt Rundengrenze, Abbruch, Reparaturversuch und Kontext selbst.
- Wer den Rechner wechselt, nimmt das Gedächtnis nicht mit; es hängt am Benutzerordner.
- Das öffentliche Repo baut und testet ohne den fremden Harness. Tests melden an seiner Stelle ein eigenes Werkzeug an.
- Ein von aussen angemeldetes Werkzeug ändert das Projekt nie am AI Change Set vorbei; AI Access, Approval, Undo und Provenance gelten auch für es.
- Der AI Patch wird in M23 zum Schreibweg für Felder ohne eigenen Befehl, mit Vorschau, Undo Step und Provenance-Eintrag.
