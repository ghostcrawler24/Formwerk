# Frontend und Desktop-App

Die Oberfläche von Formwerk: React und TypeScript, gebaut mit Vite, Pakete über npm. Getestet wird mit Vitest, React Testing Library und jsdom. Die Desktop-App ist eine Tauri-2-App; ihr Rust-Teil liegt in `src-tauri/` und gehört zum Cargo-Workspace.

Voraussetzung ist Node.js 22 mit npm, dieselbe Hauptversion wie in der CI.

## Befehle

Alle npm-Befehle laufen im Ordner `app/`.

| Befehl | Was er tut |
| --- | --- |
| `npm ci` | Installiert die Abhängigkeiten genau nach `package-lock.json`. Einmal vorab und nach jeder Änderung an der Datei. |
| `npm run dev` | Startet den Entwicklungsserver von Vite; die UI läuft dann im Browser unter <http://localhost:5173>, gegen das Mock-Backend mit Beispielprojekten. |
| `npm test` | Führt die UI-Tests einmal aus (Vitest). Im Watch-Modus: `npx vitest`. |
| `npm run typecheck` | Prüft die Typen mit TypeScript, ohne etwas auszugeben. |
| `npm run build` | Typecheck und Build für die Auslieferung nach `dist/`. |
| `cargo run -p formwerk-desktop` | Startet die Desktop-App (im Wurzelordner des Repos). Vorher `npm run build`. |

Die CI führt im Job *Frontend* `npm ci`, `npm run typecheck` und `npm test` aus; der Job *Rust (Windows)* baut das Frontend mit `npm ci` und `npm run build`, bevor er Clippy und die Tests startet.

## Desktop-App

- Tauri bettet `dist/` beim Kompilieren in die App ein, auch im Debug-Build. Deshalb braucht jeder Build des Workspace (`cargo build`, `cargo clippy`, `cargo test --workspace`) vorher `npm run build`; ohne `dist/` bricht `tauri::generate_context!` ab. Nach einer Änderung an der UI zeigt die App sie erst nach `npm run build` und einem neuen Build.
- Bundle-Identifier: `de.formwerk.desktop` (in `src-tauri/tauri.conf.json`). Er bestimmt den Ordner für nutzerlokale Daten, unter Windows `%APPDATA%\de.formwerk.desktop`; dort liegt z. B. `recent-projects.json` („Zuletzt verwendet“). Wird er geändert, ist die Liste weg.
- Die Befehle in `src-tauri/src/commands.rs` sind dünne Adapter auf den Application Orchestrator (Zustand hinter einem Mutex), ohne eigene Logik. Getestet wird der Orchestrator selbst (Seam B in [ADR 0001](../docs/adr/0001-teststrategie.md)).
- Den Ordner-Dialog („Ordner wählen“) öffnet der Rust-Teil über das Dialog-Plugin von Tauri, nur in `src-tauri/src/folder_dialog.rs`. Die UI ruft das Plugin nicht selbst auf; deshalb braucht es kein npm-Paket und keinen Eintrag in `capabilities/`.
- Das Programm-Icon (`src-tauri/icons/`) ist das Wand-Symbol des UI-Templates in Weiß auf der Akzentfarbe.

## `BackendClient`

`BackendClient` (`src/backend/BackendClient.ts`) ist die einzige Verbindung der UI zum Kern. Komponenten holen ihn mit `useBackend()`, nie über Tauri direkt. Umsetzungen:

- `TauriBackendClient`: in der Desktop-App, über die erzeugten Befehle.
- `MockBackendClient`: in Tests und im Browser; hält seine Daten im Speicher und antwortet wie der Kern, mit dessen Meldungen. Ein Test gibt ihm die Ordner auf der Platte (Projekt oder andere Dateien, bei einem Projekt auch, ob es Working Changes hat), die Antwort des Ordner-Dialogs und die in der Git-Konfiguration fehlenden Angaben zum Autor mit. `src/main.tsx` wählt ihn, wenn die UI nicht in Tauri läuft; dort fragt der Ordner-Dialog nach einem Pfad.

Eine Operation, die nicht stattfindet, antwortet mit `{ status: "error", error: { message } }`; die UI zeigt `message` als Toast. Die Texte kommen aus dem Orchestrator (`OrchestratorError`), die UI formuliert keine eigenen.

Die Typen und Befehle in `src/backend/bindings.ts` erzeugt tauri-specta aus Rust; die Datei ist eingecheckt und wird nicht von Hand bearbeitet. Der Test `src-tauri/tests/bindings.rs` erzeugt sie neu und schlägt fehl, wenn sie abweicht. Nach einer Änderung an einem Befehl oder seinen Typen (im Wurzelordner des Repos):

```sh
FORMWERK_UPDATE_BINDINGS=1 cargo test -p formwerk-desktop --test bindings
```

Eine neue Operation bekommt einen Befehl in `commands.rs` (eingetragen in `specta_builder` in `src-tauri/src/lib.rs`), eine Methode in `BackendClient` und je eine Umsetzung in `TauriBackendClient` und `MockBackendClient`.

## Layout-Vertrag

Der *Layout Contract* (Layout-Vertrag, `src/layout/contract.ts`) legt fest, wie eine Komponente auf den Bildschirm kommt, ohne zu wissen, wo. Die Anordnung bestimmt allein die Shell (`src/layout/Shell.tsx`); M4L und M4 ersetzen nur die Shell, Vertrag und Komponenten bleiben.

- **Plätze:** `topbar`, `left`, `center` (Tabs), `right`, `statusbar` und `dialog` (modal, über allem).
- **Anmeldung:** Eine `Registration` hat eine `id` (eindeutig, eine doppelte ist ein Fehler), einen `title`, den bevorzugten Platz `place` und die Komponente `component` als Element mit ihren Props, z. B. `<Topbar projectName={project.name} … />`. Die Anmeldungen des offenen Projekts stehen in `workspaceRegistrations` in `src/workspace/Workspace.tsx`; eine neue Komponente bekommt dort ihren Eintrag und vom Projekt, was sie braucht, als Props. Den Titel zeigt die Shell (Tab, Kopf des Panels oder Dialogs), nicht die Komponente.
- **Ihren Platz erfährt eine Komponente nie:** Die Shell gibt keine Props dazu, und der Vertrag ist an jedem Platz derselbe. Über ihn kann sie:
  - mit `useLayout()` Dialoge per id öffnen und schließen (`openDialog`, `closeDialog`), Tabs per id öffnen (`openTab`) und in die Statusleiste schreiben: `setStatus(feld, text)` mit den Feldern `coordinates`, `hint` und `counters`. Ein Text bleibt stehen, bis jemand anderes schreibt; mit `null` gibt sie das Feld zurück, z. B. beim Aushängen. Eine id, die nicht als Dialog bzw. Tab angemeldet ist, ist ein Fehler;
  - mit `useAction({ id, label, title, pressed, disabled, run })` eine Aktion anbieten, solange sie eingehängt ist, z. B. ein Werkzeug (`pressed`: an oder aus). In M1 steht jede Aktion als Knopf in der Topbar.
- **Shell in M1:** feste Anordnung, jede Komponente an ihrem bevorzugten Platz. Mehrere an einem Seitenplatz stehen untereinander; jede Anmeldung in `center` ist ein Tab, und nur der aktive Tab ist eingehängt. Eine Komponente muss also damit rechnen, jederzeit aus- und wieder eingehängt zu werden. Höchstens ein Dialog ist offen, als `<dialog>` mit `showModal()`: Ein neuer verdrängt den offenen, Escape schließt ihn. Panels ein- und ausblenden, Tabs schließen, Werkzeugleiste und Infobox kommen mit M4L.
- **Eine andere Shell** prüft die Anmeldungen mit `registrationsById` und legt `LayoutProvider` (`src/layout/LayoutContext.tsx`) um alles, was sie rendert. Selbst entscheidet sie nur, welcher Dialog offen und welcher Tab aktiv ist (`navigation`); Statusleiste und Aktionen kommen aus dem Provider. Topbar (`useActions()`) und Statusleiste (`useStatus()`) sind gewöhnliche angemeldete Komponenten.

## Tests

- Tests liegen unter `tests/` als `<thema>.test.tsx`, nicht neben dem Code in `src/`.
- Sie prüfen, was der Nutzer sieht und auslöst: Rollen, Texte und Eingaben über React Testing Library. Auf interne Komponenten und ihren Zustand greifen sie nicht zu (Seam C in [ADR 0001](../docs/adr/0001-teststrategie.md)). Das Backend ersetzt im Test ein `MockBackendClient` mit den Daten, die der Test braucht: `render(<App backend={new MockBackendClient({ … })} />)`.
- Sie laufen in jsdom, ohne Browser und ohne WebGL. `tests/setup.ts` lädt die Matcher von jest-dom (z. B. `toBeInTheDocument`), räumt nach jedem Test das DOM ab und ergänzt `showModal()` und `close()` von `<dialog>`, die jsdom nicht kennt.
- Den Layout-Vertrag prüfen Tests mit Testkomponenten in einer `Shell` (`tests/layout-contract.test.tsx`); was eine angemeldete Komponente zeigt, prüfen sie über `App` mit dem Mock.
- Funktionen von Vitest werden importiert (`import { expect, test } from "vitest"`); globale Testfunktionen gibt es nicht.

## Abhängigkeiten

Alle Versionen stehen exakt in `package.json`, ohne `^`; `.npmrc` sorgt dafür auch bei `npm install <paket>`. `package-lock.json` ist eingecheckt.

Tauri und tauri-specta nur in Versionen, die zueinander passen (geprüft auf crates.io und npm am 18.10.2026):

| Paket | Version | Warum |
| --- | --- | --- |
| `tauri` (Rust) | 2.12.4 | neueste 2.x; ab 2.12 hält Tauri seine eigenen Crates mit `~` zusammen |
| `tauri-build` (Rust) | 2.7.3 | gehört zu `tauri` 2.12.4 |
| `@tauri-apps/api` (npm) | 2.12.4 | dieselbe Haupt- und Nebenversion wie `tauri` |
| `tauri-specta` (Rust) | 2.0.0-rc.21 | noch eine RC-Reihe; verlangt `specta` =2.0.0-rc.22 und `specta-typescript` 0.0.9 |
| `specta` (Rust) | 2.0.0-rc.22 | in `[workspace.dependencies]`, weil auch der Orchestrator seine Typen damit beschreibt |
| `specta-typescript` (Rust) | 0.0.9 | passend zu `tauri-specta` |
| `tauri-plugin-dialog` (Rust) | 2.8.3 | neueste 2.x, verlangt `tauri` ^2.12; 3.0 ist noch Alpha |

## Gestaltung

Farben und Schriften kommen aus dem [UI-Template](../Documentation/Refernez/formwerk-ui.html), Eckradien und No-Gos aus der [UI-Doku](../Documentation/ui/ui-README.md). Die Werte stehen als CSS-Variablen in `src/styles.css`.
