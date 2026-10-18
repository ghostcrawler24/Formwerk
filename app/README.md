# Frontend

Die Oberfläche der Desktop-App: React und TypeScript, gebaut mit Vite, Pakete über npm. Getestet wird mit Vitest, React Testing Library und jsdom. Bisher zeigt sie nur einen Platzhalter und hat noch keine Anbindung an Rust.

Voraussetzung ist Node.js 22 mit npm, dieselbe Hauptversion wie in der CI.

## Befehle

Alle Befehle laufen im Ordner `app/`.

| Befehl | Was er tut |
| --- | --- |
| `npm ci` | Installiert die Abhängigkeiten genau nach `package-lock.json`. Einmal vorab und nach jeder Änderung an der Datei. |
| `npm run dev` | Startet den Entwicklungsserver von Vite; die UI läuft dann im Browser unter <http://localhost:5173>. |
| `npm test` | Führt die UI-Tests einmal aus (Vitest). Im Watch-Modus: `npx vitest`. |
| `npm run typecheck` | Prüft die Typen mit TypeScript, ohne etwas auszugeben. |
| `npm run build` | Typecheck und Build für die Auslieferung nach `dist/`. |

Die CI (Job *Frontend*) führt `npm ci`, `npm run typecheck` und `npm test` aus.

## Tests

- Tests liegen unter `tests/` als `<thema>.test.tsx`, nicht neben dem Code in `src/`.
- Sie prüfen, was der Nutzer sieht und auslöst: Rollen, Texte und Eingaben über React Testing Library. Auf interne Komponenten und ihren Zustand greifen sie nicht zu (Seam C in [ADR 0001](../docs/adr/0001-teststrategie.md)). Das Backend ersetzt im Test ein Mock von `BackendClient`, sobald es diese Schnittstelle gibt.
- Sie laufen in jsdom, ohne Browser und ohne WebGL. `tests/setup.ts` lädt die Matcher von jest-dom (z. B. `toBeInTheDocument`) und räumt nach jedem Test das DOM ab.
- Funktionen von Vitest werden importiert (`import { expect, test } from "vitest"`); globale Testfunktionen gibt es nicht.

## Abhängigkeiten

Alle Versionen stehen exakt in `package.json`, ohne `^`; `.npmrc` sorgt dafür auch bei `npm install <paket>`. `package-lock.json` ist eingecheckt.

## Gestaltung

Farben und Schriften kommen aus dem [UI-Template](../Documentation/Refernez/formwerk-ui.html), Eckradien und No-Gos aus der [UI-Doku](../Documentation/ui/ui-README.md). Die Werte stehen als CSS-Variablen in `src/styles.css`.
