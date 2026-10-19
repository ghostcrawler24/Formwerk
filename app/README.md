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
| `cargo run -p formwerk-desktop` | Startet die Desktop-App (im Wurzelordner des Repos). Vorher `npm run build`; der erste Build dauert lange (siehe [Desktop-App bauen und starten](#desktop-app-bauen-und-starten)). |
| `npm run e2e` | Führt die End-to-End-Tests in der gebauten Desktop-App aus, nur lokal unter Windows (siehe [End-to-End-Test](#end-to-end-test)). |

Die CI führt im Job *Frontend* `npm ci`, `npm run typecheck` und `npm test` aus; der Job *Rust (Windows)* baut das Frontend mit `npm ci` und `npm run build`, bevor er Clippy und die Tests startet. Die End-to-End-Tests führt sie nicht aus.

## Desktop-App bauen und starten

In **PowerShell** (im Terminal von VS Code über das Menü neben „+“ wählbar), im Ordner `app/`:

```powershell
cd C:\Users\pswaa\Programming\Formwerk\app   # Pfad des eigenen Klons
npm ci                                       # einmal und nach jeder Änderung an package-lock.json
npm run build                                # baut dist/, das Tauri in die App einbettet
cargo build -p formwerk-desktop              # baut die Debug-App
```

- **Der erste Build dauert rund 50 Minuten**, weil er OpenCascade baut (siehe *Vor dem Start* in [`docs/plan.md`](../docs/plan.md)). Er landet im Target-Ordner von Cargo, ohne `CARGO_TARGET_DIR` in `target\` im Repo. Gibt es schon einen Target-Ordner mit gebautem OpenCascade (auf Pascals Rechner `C:\Users\pswaa\fwt` aus dem Bau von M1), vor dem Build `$env:CARGO_TARGET_DIR = 'C:\Users\pswaa\fwt'` setzen; dann dauert er rund eine Minute. Die Variable gilt nur im aktuellen Terminal.
- **Starten:** `cargo run -p formwerk-desktop` baut bei Bedarf und startet. Oder die gebaute Datei direkt: `<Target-Ordner>\debug\formwerk-desktop.exe`, ohne `CARGO_TARGET_DIR` also `target\debug\formwerk-desktop.exe` im Repo.
  - Im Explorer (Windows-Taste + E) den Ordner `debug` in die Adressleiste eingeben, dann Doppelklick auf `formwerk-desktop.exe`. Oder Windows-Taste + R und den vollen Pfad der Datei.
  - Verknüpfung auf dem Desktop: Rechtsklick auf die Datei → *Weitere Optionen anzeigen* → *Senden an* → *Desktop (Verknüpfung erstellen)*. Jeder Build überschreibt die Datei; die Verknüpfung startet also immer den zuletzt gebauten Stand.
- Nach einer Änderung an UI oder Rust erst `npm run build`, dann `cargo build -p formwerk-desktop`; ohne `npm run build` zeigt die App die alte Oberfläche.
- Nur die Oberfläche, ohne Desktop-App und ohne Build von OpenCascade: `npm run dev` (Mock-Backend, nichts wird auf die Platte geschrieben).

**Zum Ausprobieren:**

1. *Neues Projekt*, im Ordner-Dialog einen leeren Ordner anlegen und wählen. Ein nicht leerer Ordner ergibt eine Meldung, *Abbrechen* hat keine Folgen.
2. **W** oder *Wand*, dann Anfangs- und Endpunkt klicken. Die Wand erscheint sofort, das Werkzeug bleibt aktiv; die Statusleiste zeigt die Koordinaten und Dicke und Höhe der neuen Wand. **Escape** bricht ab, ein zweites Escape führt zurück zum Werkzeug *Auswahl*. Zweimal derselbe Punkt ergibt die Meldung des Kernels.
3. Mausrad zoomt, gedrückte mittlere Maustaste verschiebt. Mit *Auswahl* (**Q**, beim Öffnen aktiv) wählt ein Klick eine Wand aus: Sie ist blau hervorgehoben, die Statusleiste zeigt ihre ID. Ein Klick daneben oder Escape hebt die Auswahl auf.
4. *Model Commit* mit Nachricht. Ein zweiter Commit ohne Änderung meldet „Keine Änderungen“.
5. *Projekt schließen*, dann über „Zuletzt verwendet“ wieder öffnen: Die Wand ist da. Im Projektordner zeigt `git log` den Commit.

## Desktop-App

- Tauri bettet `dist/` beim Kompilieren in die App ein, auch im Debug-Build. Deshalb braucht jeder Build des Workspace (`cargo build`, `cargo clippy`, `cargo test --workspace`) vorher `npm run build`; ohne `dist/` bricht `tauri::generate_context!` ab. Nach einer Änderung an der UI zeigt die App sie erst nach `npm run build` und einem neuen Build.
- Bundle-Identifier: `de.formwerk.desktop` (in `src-tauri/tauri.conf.json`). Er bestimmt den Ordner für nutzerlokale Daten, unter Windows `%APPDATA%\de.formwerk.desktop`; dort liegt z. B. `recent-projects.json` („Zuletzt verwendet“). Wird er geändert, ist die Liste weg.
- Die Befehle in `src-tauri/src/commands.rs` sind dünne Adapter auf den Application Orchestrator (Zustand hinter einem Mutex), ohne eigene Logik. Getestet wird der Orchestrator selbst (Seam B in [ADR 0001](../docs/adr/0001-teststrategie.md)).
- Den Ordner-Dialog („Ordner wählen“) öffnet der Rust-Teil über das Dialog-Plugin von Tauri, nur in `src-tauri/src/folder_dialog.rs`. Die UI ruft das Plugin nicht selbst auf; deshalb braucht es kein npm-Paket und keinen Eintrag in `capabilities/`. Im End-to-End-Test ersetzt ihn ein Debug-Build durch einen festen Ordner, ebenso den Ordner für nutzerlokale Daten (siehe [Was der Test ersetzt](#was-der-test-ersetzt)).
- Das Programm-Icon (`src-tauri/icons/`) ist das Wand-Symbol des UI-Templates in Weiß auf der Akzentfarbe.

## `BackendClient`

`BackendClient` (`src/backend/BackendClient.ts`) ist die einzige Verbindung der UI zum Kern. Komponenten holen ihn mit `useBackend()`, nie über Tauri direkt. Umsetzungen:

- `TauriBackendClient`: in der Desktop-App, über die erzeugten Befehle.
- `MockBackendClient`: in Tests und im Browser; hält seine Daten im Speicher und antwortet wie der Kern, mit dessen Meldungen. Ein Test gibt ihm die Ordner auf der Platte (Projekt oder andere Dateien, bei einem Projekt auch, ob es Working Changes hat), die Antwort des Ordner-Dialogs und die in der Git-Konfiguration fehlenden Angaben zum Autor mit. `src/main.tsx` wählt ihn, wenn die UI nicht in Tauri läuft; dort fragt der Ordner-Dialog nach einem Pfad.

Eine Operation, die nicht stattfindet, antwortet mit `{ status: "error", error: { message } }`; die UI zeigt `message` als Toast. Die Texte kommen aus dem Orchestrator (`OrchestratorError`), die UI formuliert keine eigenen.

Den Projektzustand (`ProjectState`: Name, Storeys, Diagnosen, Geometrie-Hinweise, Szenen, die Namen der nächsten Undo-Schritte `undo` und `redo`) liefern `createProject` und `openProject` beim Öffnen, jede Änderung danach in ihrem Ergebnis und `projectState()` jederzeit für das offene Projekt (ohne eins ein Fehler). Die Szene eines Storeys steckt im Zustand: `scenes` hat je Storey ein `StoreyScene` mit `storeyId`, den Anzeige-Meshes seiner Wände (`meshes`) und den Daten seiner Wände für die Werkzeuge (`walls`, je `SceneWall` mit `entityId`, Achse `axis` als zwei Punkte `[x, y]` (die Bezugslinie), `thickness`, `referenceSide` (`left`, `right` oder `center`, aus der Bezugsseite der typisierten Wandparameter) und den Verknüpfungen `connections`: je Ende `start` und `end` eine Liste von Wandenden `{ wallId, end }`; auch die Hotspots des Viewports kommen daraus), in der Reihenfolge von `storeys`. Eine eigene Methode nur für die Szene gibt es in M1 nicht; der Grundriss nimmt die Szene seines Storeys aus dem Zustand.

Eine Änderung am Projekt, in M1 `createWall` („Wand anlegen“), antwortet mit einem `ChangeResult`: `status` ist `accepted` (geschrieben) oder `blocked` (der Kernel hat einen Validation Error gefunden, nichts wurde geschrieben, `message` nennt ihn im Wortlaut), `state` ist in beiden Fällen der Projektzustand danach. Die Komponente gibt die Antwort an einen `ChangeHandler` (`src/workspace/Changes.ts`, gebaut mit `changeHandler`), der den Status zurückgibt (`null` bei einem Fehler): Den Projektzustand gibt er an `onChanged`, `App` ersetzt damit den Zustand des offenen Projekts, und alles, was davon abhängt, zeichnet neu; die Meldung bei `blocked` und die eines Fehlers zeigt er als Toast. `Workspace` baut ihn einmal und gibt ihn als `handleChange` an alles, was das Projekt ändert; das Popup *Geschosse* baut sich einen, der die Meldung im Popup zeigt. Der Mock legt Wände wie der Kernel an: IDs `wall-001`, `wall-002`, …, das Mesh aus `mockWallMesh` auf der Höhenlage des Storeys und die Wanddaten in `walls` (wie `mockSceneWall`); eine Wand ohne Länge oder auf einem fehlenden Storey blockiert er mit der Meldung des Kernels. `createWall` nimmt optional `connections` (je Ende die Wandenden, mit denen die neue Wand verknüpft wird); der Kern schreibt jede Verknüpfung in beide Wände, ein Partner, der fehlt oder dessen Ende nicht genau auf dem der neuen Wand liegt, blockiert. Der Mock trägt sie in beide Wände von `walls` ein und blockiert beides mit den Meldungen des Kernels.

`moveObjects(entityIds, offset)` („Verschieben“) verschiebt die Bauteile um `offset`, `[dx, dy]` in Metern im Grundriss, ebenfalls mit einem `ChangeResult`; blockiert beginnt `message` mit „Die Bauteile wurden nicht verschoben: …“. Kann der Kernel nicht verschieben, was `entityIds` nennt (keine ID, eine unbekannte, ein Fenster ohne seine Wand, ein Bauteil ohne Achse), ist das ein Fehler mit seiner Meldung („invalid change: …“). Wird eine verknüpfte Wand ohne ihren Partner verschoben, löst der Kern die Verknüpfung in beiden Wänden. Der Mock verschiebt die Meshes und Achsen der Bauteile in x und y, löst Verknüpfungen ebenso und legt den Undo-Schritt „Verschieben“ ab; eine leere Liste und eine ID ohne Mesh sind bei ihm ein Fehler mit der Meldung des Kernels, blockieren kann er nicht.

`changeThickness(wallId, thickness)` („Dicke ändern“) gibt einer Wand eine neue Gesamtdicke in Metern, mit einem `ChangeResult`; Achse (die Bezugslinie), Bezugsseite und gehostete Fenster und Türen bleiben, nur diese Wand geht neu an die Engine. Eine Dicke ≤ 0 ist blockiert, `message` beginnt mit „Die Dicke wurde nicht geändert: …“; eine unbekannte ID oder ein Bauteil, das keine Wand ist, ist ein Fehler („invalid change: …“). Der Mock baut das Mesh der Wand mit der neuen Dicke um dieselbe Achse neu (Höhe und Höhenlage aus dem alten Mesh), setzt `thickness` in der Szene und legt den Undo-Schritt „Dicke ändern“ ab; eine Dicke ≤ 0 blockiert er mit der Meldung des Kernels.

`undo()` und `redo()` (Rückgängig und Wiederholen) antworten ebenso mit einem `ChangeResult`. Jede angenommene Änderung, die eine Datei ändert, ist ein Undo-Schritt; `ProjectState.undo` und `redo` nennen den nächsten Schritt in jede Richtung, z. B. „Wand anlegen“, oder sind `null`. Ein blockierter Schritt bleibt liegen, `message` beginnt mit „Rückgängig ist nicht möglich: …“ bzw. „Wiederholen ist nicht möglich: …“; ist eine betroffene Datei außerhalb von Formwerk geändert worden, ist das Ergebnis ebenfalls `blocked`, `message` nennt die Datei, und danach sind beide leer. Ohne Schritt antworten sie mit dem Fehler „Es gibt nichts rückgängig zu machen.“ bzw. „Es gibt nichts zu wiederholen.“. Der Mock führt die Schritte im Speicher mit den Projektzuständen davor und danach, leert sie beim Anlegen, Öffnen und Schließen und vergibt wie der Kernel keine ID zweimal, auch nicht nach Rückgängig; blockierte Schritte und Konflikte kennt er nicht (ein Test gibt sie mit `vi.spyOn(backend, "undo").mockResolvedValue(…)` vor).

`deleteObjects(entityIds)` („Löschen“) löscht die 3D Objects mit diesen IDs in einer Änderung, samt allem, was über `hostRef` darin sitzt, und antwortet mit einem `ChangeResult`; eine angenommene Löschung ist der Undo-Schritt „Löschen“, bei `blocked` beginnt `message` mit „Die Bauteile wurden nicht gelöscht: …“. Keine ID, eine unbekannte oder eine, die kein 3D Object ist, ist ein Fehler mit dem Text des Kernels („invalid change: …“). Die Verknüpfungen einer gelöschten Wand entfernt der Kern bei ihren Partnern. Der Mock löscht die Wände aus Szenen (samt ihren Verknüpfungen bei den Partnern) und Geometrie-Hinweisen, kennt also keine Fenster darin, nimmt jede Löschung an und vergibt die ID einer gelöschten Wand nicht wieder; ein blockiertes Ergebnis gibt ein Test mit `vi.spyOn` vor.

`switchReferenceSides(wallIds)` („Bezugsseite umschalten“) gibt jeder der Wände die nächste Bezugsseite, `left` → `center` → `right` → `left`, in einer Änderung, und antwortet mit einem `ChangeResult`; der Körper bleibt liegen, die Achse springt auf die neue Bezugslinie. Eine Verknüpfung, deren Enden danach nicht mehr zusammenfallen, löst der Kern in beiden Wänden. Angenommen ist es der Undo-Schritt „Bezugsseite ändern“, blockiert beginnt `message` mit „Die Bezugsseite wurde nicht geändert: …“; keine ID, eine unbekannte oder eine, die keine Wand ist, ist ein Fehler mit dem Text des Kernels („invalid change: …“). Der Mock rechnet die neue Achse wie der Kern (auf 1e-9 m gerundet), lässt das Mesh liegen, löst Verknüpfungen ebenso und nimmt jede Änderung an.

`joinCorners(wallIds)` („Ecken zusammenfügen“) bekommt genau zwei Wand-IDs: Der Kernel verlängert oder kürzt beide Wände bis zum Schnittpunkt ihrer Achsen, jeweils am näheren Ende, und verknüpft sie dort; eine Verknüpfung eines weggezogenen Endes löst sich. Angenommen ist es der Undo-Schritt „Ecken zusammenfügen“ (außer es hat nichts geändert), bei `blocked` (Wand ohne Länge, Öffnung passt nicht mehr) beginnt `message` mit „Die Ecken wurden nicht zusammengefügt: …“. Nicht genau zwei Wände, eine ID, die keine Wand ist, und parallele Achsen sind ein Fehler mit dem Text des Kernels („invalid change: …“). Der Mock rechnet das an den Achsen in `StoreyScene.walls` nach, streckt die Meshes entlang der Achse, pflegt die Verknüpfungen wie der Kernel und nimmt jedes Zusammenfügen an (er kennt keine Öffnungen).

`changeStoreys(storeys)` („Geschosse ändern“) bekommt die vollständige neue Liste der Storeys von unten nach oben, Einträge `StoreyEntry` mit `{ id: string | null, name, elevation, height }`, und antwortet mit einem `ChangeResult`. Ein Eintrag mit `id: null` ist ein neuer Storey, dem der Kernel eine ID gibt (`storey-001`, …, nie zweimal); ein Storey, der fehlt, wird gelöscht; die Wände eines Storeys mit neuer Höhenlage rücken mit. `height` ist die Geschosshöhe, der Abstand zum nächsten Storey darüber (nur beim obersten frei); der Kernel schreibt sie für jeden Storey und blockiert eine, die nicht zum Abstand passt. `ProjectState.storeys` hat dieselbe `height`, vom Kernel abgeleitet, wo `storeys.json` keine hat (Abstand zum nächsten, beim obersten 3.0). Einen Storey, auf dem noch eine Wand steht, blockiert der Kernel („Die Geschosse wurden nicht geändert: baseStorey references missing Storey …“); eine unbekannte ID ist ein Fehler. Angenommen ist es der Undo-Schritt „Geschosse ändern“, außer es hat nichts geändert. Der Mock rechnet das im Speicher nach: neue IDs über einen eigenen Zähler, Storeys nach Höhenlage sortiert, die Meshes eines verschobenen Storeys um den Unterschied in z verschoben, und die Storey-Regeln des Kernels mit dessen Meldungen, auch die für die Geschosshöhe.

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
  - mit `useLayoutContract()` Dialoge per id öffnen und schließen (`openDialog`, `closeDialog`), Tabs per id öffnen (`openTab`) und in die Statusleiste schreiben: `setStatus(feld, text)` mit den Feldern `coordinates`, `hint` und `counters`. Ein Text bleibt stehen, bis jemand anderes schreibt; mit `null` gibt sie das Feld zurück, z. B. beim Aushängen, und die Statusleiste zeigt dort wieder, was sie von sich aus zeigt. Eine id, die nicht als Dialog bzw. Tab angemeldet ist, ist ein Fehler;
  - mit `useAction({ id, label, title, pressed, disabled, run })` eine Aktion anbieten, solange sie eingehängt ist, z. B. ein Werkzeug (`pressed`: an oder aus). In M1 steht jede Aktion als Knopf in der Topbar.
- **Shell in M1:** feste Anordnung, jede Komponente an ihrem bevorzugten Platz. Mehrere an einem Seitenplatz stehen untereinander; jede Anmeldung in `center` ist ein Tab, und nur der aktive Tab ist eingehängt. Aktiv ist der erste, bis ein anderer gewählt wird; kommen Tabs dazu oder fallen andere weg, bleibt der aktive aktiv, erst wenn er selbst wegfällt, ist es wieder der erste. Eine Komponente muss also damit rechnen, jederzeit aus- und wieder eingehängt zu werden. Höchstens ein Dialog ist offen, als `<dialog>` mit `showModal()`: Ein neuer verdrängt den offenen, Escape schließt ihn. Panels ein- und ausblenden, Tabs schließen, Werkzeugleiste und Infobox kommen mit M4L.
- **Eine andere Shell** prüft die Anmeldungen mit `registrationsById` und legt `LayoutContractProvider` (`src/layout/LayoutContractProvider.tsx`) um alles, was sie rendert. Selbst entscheidet sie nur, welcher Dialog offen und welcher Tab aktiv ist (`navigation`); Statusleiste und Aktionen kommen aus dem Provider. Topbar (`useActions()`) und Statusleiste (`useStatus()`) sind gewöhnliche angemeldete Komponenten.

## Viewport

Der Viewport (`src/viewport/`) zeigt Anzeige-Meshes und meldet Klicks, Ziehen und den Mauszeiger. Er ist das einzige Modul, das three.js benutzt; alle anderen importieren ihn aus `src/viewport/index.ts` und reden mit ihm in einfachen Daten, damit sich die Engine austauschen lässt. `BackendClient` kennt er nicht: Die übrige UI holt die Szene über `BackendClient` und gibt sie ihm. `tests/three-boundary.test.ts` schlägt fehl, sobald ein Modul außerhalb von `src/viewport/` three.js importiert.

- **Schnittstelle:** `new Viewport(element, { onPick, onPointer, onDrag, renderer })` legt ein `<canvas>` in `element` und füllt es.
  - `setScene({ meshes, walls })` zeigt die Meshes, ein Objekt pro Bauteil-ID. Ein Mesh hat `entityId`, `positions`, `normals` und `indices` in Projektkoordinaten (Meter, Z oben). `walls` (darf fehlen) sind die Wände im Grundriss für ihre Hotspots: `entityId`, `axis` (Anfangs- und Endpunkt `[x, y]`, die Bezugslinie), `thickness` und `referenceSide` (`left`, `right` oder `center`, Blick vom Anfangs- zum Endpunkt). Ein `StoreyScene` aus `BackendClient` passt so, wie es ist. Verschiebung und Maßstab bleiben dabei stehen.
  - `setPreview(formen)` zeigt die Vorschau, eine Liste von Formen, `setPreview([])` keine. Jede Form sagt mit `kind`, was sie ist: eine Linie (`{ kind: "line", start, end }`, z. B. die Achse einer Wand), ein Rechteck aus zwei Ecken (`{ kind: "rectangle", corners }`, z. B. das Rechteck der Auswahl), ein geschlossener Umriss durch Punkte (`{ kind: "polygon", points }`, z. B. der Grundriss einer Wand mit versetzter Kante) oder die Umrisse von Bauteilen, um einen Versatz verschoben (`{ kind: "outlines", entityIds, offset }`, z. B. wohin die Auswahl beim Verschieben käme; der Viewport nimmt dafür die Umrisse der Bauteile in der Szene, auch einer späteren). Eine neue Art der Vorschau ist eine neue Form.
  - `setHighlighted(ids)` zeichnet die Bauteile mit den IDs der Menge `ids` hervorgehoben, z. B. die Auswahl; das gilt auch für spätere Szenen. Was die Auswahl ist, weiß der Viewport nicht. Von einer hervorgehobenen Wand aus `walls`, die ein Mesh hat, zeigt er dazu die Bezugslinie (`axis`) in `--accent` und ihre beiden Endpunkte als anfassbare Punkte (Quadrate von 7 px bei jedem Zoom).
  - `showAll()` zeigt die ganze Szene mittig; `dispose()` räumt auf.
  - `onPick(id, zeiger, hotspots)`: Klick mit der linken Maustaste, die ID des getroffenen Bauteils oder `null` daneben, dazu der Klick, wie ihn `onPointer` bekommen hat, und die **Hotspots** unter dem Zeiger: zuerst die Endpunkte der Achsen (`{ kind: "endpoint", entityId, end: 0 | 1 }`), dann die Längskanten (`{ kind: "edge", entityId, side: "left" | "right" }`), beide bis `HOTSPOT_PIXELS` (6 px) auf dem Bildschirm daneben, eine Längskante nach innen aber höchstens ein Viertel der Dicke weit (so bleibt die Mitte einer dünnen Wand ihr Körper: 0.24 m sind bei 50 px/m nur 12 px), und je die nächsten zuerst, zuletzt die Körper unter dem Zeiger (`{ kind: "body", entityId }`, der oberste zuerst); daneben keine. Wo die Kanten liegen, folgt aus Dicke und Bezugsseite. Was ausgewählt ist und was ein Hotspot anbietet, weiß der Viewport nicht. `onPointer({ kind, point, offset, shift, pixelsPerMetre })`: Zeiger bewegt (`"move"`) oder geklickt (`"click"`, vor `onPick`), `point` in Projektkoordinaten (Meter), `offset` in px ab der linken oberen Ecke des Viewports (z. B. für die Pet Palette am Zeiger), `shift`, ob Shift gedrückt war, `pixelsPerMetre` der Maßstab der Ansicht in diesem Moment (z. B. für einen Fangradius auf dem Bildschirm). Während die mittlere Maustaste verschiebt, kommt kein `onPointer`.
  - `onDrag({ kind, corners, shift, entityIds })`: Bewegt sich der Zeiger bei gedrückter linker Taste um mehr als 4 px, ist es ein Ziehen statt eines Klicks. Bei jeder Bewegung danach kommt nach `onPointer` ein `onDrag` mit `kind: "move"` und den beiden Ecken in Projektkoordinaten (wo die Taste gedrückt wurde, wo der Zeiger ist); beim Loslassen eins mit `kind: "end"` und dazu in `entityIds` den IDs aller Bauteile, deren Anzeige-Mesh das Rechteck im Grundriss berührt, in der Reihenfolge der Szene. Der Klick, den der Browser danach schickt, kommt nicht als Klick an. Nimmt der Browser den Zeiger vorher weg, kommt `kind: "cancel"`. Eine Bewegung bis 4 px bleibt ein Klick.
- **Grundriss in M1:** orthografische Draufsicht, Blick von oben auf Z, x nach rechts, y nach oben. Zu Beginn liegt der Projektursprung in der Mitte, 1 m sind 50 px. Die mittlere Maustaste verschiebt, das Mausrad zoomt um den Mauszeiger. Wände sind in `--dim` gefüllt und in `--text` umrandet, hervorgehobene in `--accent-dim` gefüllt und in `--accent` umrandet, die Vorschau ist `--accent`; die Farben liest der Viewport beim Start aus den CSS-Variablen.
- **In React:** `<ViewportView label scene preview highlighted onPick onPointer onDrag />` legt den Viewport in ein `<div role="img">` mit dem Namen `label`. Beim Einhängen zeigt er die ganze Szene; danach bleiben Verschiebung und Maßstab, auch wenn eine neue Szene kommt (z. B. nach einer neuen Wand).
- **Renderer:** WebGL 2 über `WebGLRenderer` von three.js; WebGPU kommt später. Ohne Angabe zeichnet der Viewport, wo der Browser WebGL 2 hat, in jsdom also nicht; `renderer: "none"` schaltet das Zeichnen ab. Szenenaufbau, Klick auf Bauteil und Umrechnung in Projektkoordinaten laufen auch ohne Renderer, deshalb lassen sie sich in jsdom testen. `viewportContent(element)` liefert, was der Viewport in `element` zeigt, als Daten für Tests: die IDs der Objekte (`objectIds`) und unter ihnen die der hervorgehobenen (`highlightedIds`), beide in der Reihenfolge der Szene, sowie die Formen der Vorschau (`preview`, ohne Vorschau `[]`; Umrisse nennen nur die IDs, die die Szene zeigt) und die Bezugslinien (`referenceLines`, je hervorgehobener Wand mit Mesh `{ entityId, ends: [Anfang, Ende] }` in der Reihenfolge von `walls`).

Der **Grundriss** (`src/workspace/FloorPlan.tsx`) meldet sich für jeden Storey in `center` an, mit dem Titel „Grundriss “ + Name des Storeys, z. B. „Grundriss Erdgeschoss“. Er zeigt die Szene seines Storeys aus dem aktuellen Projektzustand und schreibt die Koordinaten des Mauszeigers in Metern, auf den Millimeter gerundet, in die Statusleiste (`x 1.235 m · y -0.500 m`). Seine Werkzeuge holt er sich aus `useTools`; ihre Auswahl zeigt er hervorgehoben, ihre Vorschau als Vorschau des Viewports.

Die **Werkzeuge** (`src/workspace/Tools.ts`, `useTools`) sind das Werkzeug-Modell des Grundrisses. Wie Auswahl und Wandwerkzeug liegen sie außerhalb des Viewports und kennen three.js nicht, nur IDs, Punkte in Projektkoordinaten und die Formen der Vorschau; so kann die 3D-View aus M3 sie übernehmen. Die Vorschau ist die des aktiven Werkzeugs: die Achse der begonnenen Wand, das Rechteck der Auswahl, Linie und Umrisse beim Verschieben oder der Grundriss der Wand mit versetzter Kante.

- *Auswahl* (Standard) und *Wand*, immer genau eins aktiv. Beide bieten sich als Aktionen an (in M2 Knöpfe in der Topbar, `pressed` = aktiv); ein zweiter Klick auf *Wand* führt zurück zu *Auswahl*. **Q** aktiviert *Auswahl*, **W** *Wand*. Das Aktivieren der Wand hebt die Auswahl auf, und ein Wechsel des Werkzeugs verwirft eine begonnene Wand. Jede Wahl eines Werkzeugs schließt die Pet Palette und bricht ein begonnenes Verschieben ab, auch **Q** oder die Aktion *Auswahl*, während *Auswahl* schon aktiv ist.
- Die **Pet Palette** (`src/workspace/PetPalette.ts`, `usePetPalette`; Ansicht `PetPaletteView.tsx`): Ein Klick ohne Shift mit *Auswahl* auf ein ausgewähltes Bauteil öffnet sie am Zeiger (`offset` des Klicks), sonst wählt der Klick aus wie bisher. Ihre Einträge berechnet `paletteEntries(hotspots, auswahl)` aus den Hotspots des Klicks, die zu ausgewählten Bauteilen gehören: je Hotspot die Aktionen aus `PALETTE_ACTIONS` für seine Art (`body`, `endpoint`, `edge`), in der Reihenfolge der Hotspots, jede Aktion einmal; ohne Eintrag öffnet sie sich nicht. Der erste Eintrag hat den Fokus (vorgewählt, Enter wählt ihn). Ein Eintrag startet seine Aktion über `startAction` in `useTools`, mit dem Klickpunkt und dem Hotspot. Auf einer Längskante steht *Kante versetzen* vor *Verschieben* des Körpers. Eine neue Aktion (z. B. *Ecke verschieben*) ist ein neuer Eintrag in `PALETTE_ACTIONS`, eine neue `PaletteActionId` und ihr Start in `startAction`. Ein Klick in den Grundriss, solange sie offen ist, schließt sie nur, die Auswahl bleibt; ein Ziehen schließt sie auch. Die Palette liegt in der UI, nicht im Viewport, über dem Grundriss im Tab-Panel.
- Dazu der Modus *Verschieben* auf der Auswahl (`src/workspace/MoveMode.ts`, `useMoveMode`): Der Eintrag *Verschieben* der Pet Palette startet ihn mit dem Klick, der sie geöffnet hat, als Bezugspunkt; eine Taste oder Aktion dafür gibt es seit #50 nicht mehr. Solange er läuft, sind Klicks seine Punkte statt Klicks der Auswahl, und ein Ziehen wählt nichts aus. Die Vorschau ist eine Linie vom Bezugspunkt zum Mauszeiger und die Umrisse der Auswahl am Versatz (`kind: "outlines"`); der Zielpunkt schickt `moveObjects` mit den ausgewählten IDs und dem Unterschied der beiden auf Millimeter gerundeten Punkte, außer er ist null. Danach ist der Modus aus, die Auswahl bleibt; die Antwort geht an `handleChange` (Projektzustand, blockiert und Fehler als Toast).
- Ebenso der Modus *Kante versetzen* (`src/workspace/EdgeOffset.ts`, `useEdgeOffset`): Der Eintrag *Kante versetzen* der Pet Palette auf einer Längskante (Hotspot `edge`) startet ihn für diese Wand und Seite; der nächste Klick ist die neue Lage der Kante. `offsetEdge(wand, seite, punkt)` rechnet aus, was er tut: die Kante auf der Bezugslinie (`side` gleich `referenceSide`) gibt `{ kind: "move", offset }`, den Abstand des Punkts von der Achse entlang der Normalen, auf Millimeter gerundet, und schickt `moveObjects` nur mit dieser Wand; jede andere Kante gibt `{ kind: "thickness", thickness }`, den Abstand von der Bezugslinie (bei `center` das Doppelte) auf Millimeter, und schickt `changeThickness`. Ein Klick ohne Änderung schickt nichts. Die Vorschau ist `offsetOutline`, der Grundriss der Wand danach (`kind: "polygon"`). Abbrechen, Klicks und Ziehen wie beim Verschieben.
- **Escape** nimmt einen Schritt zurück, den ersten aus der Liste `escapeSteps`, der etwas tut: die offene Pet Palette oder ein begonnenes Verschieben samt Bezugspunkt oder Kante versetzen (die Auswahl bleibt), sonst den ersten Punkt einer Wand, sonst *Wand* zurück zu *Auswahl*, sonst die Auswahl. Ein neuer Schritt bekommt seinen Platz in der Liste.
- Jedes Rückgängig und Wiederholen verwirft eine begonnene Eingabe (den ersten Punkt einer Wand, die offene Pet Palette, ein begonnenes Verschieben oder Kante versetzen): `Workspace` gibt dafür mit jedem ein neues `cancelInputSignal` an die Grundrisse, und jeder neue Wert lässt die Werkzeuge abbrechen. Eine neue begonnene Eingabe bricht dort mit ab.
- Der Hinweistext der Statusleiste zeigt den Hinweis eines laufenden Verschiebens oder Kante versetzen oder des aktiven Werkzeugs, sonst den der Auswahl, sonst „Bereit.“.
- *Löschen* (`src/workspace/Deletion.ts`, `useDeleteAction`): Die Aktion (ohne Auswahl ausgegraut), **Entf** und **Backspace** rufen `deleteObjects` einmal mit allen ausgewählten IDs, ohne Rückfrage. Die Pet Palette schließt sich dabei, ein begonnenes Verschieben bricht ab. Die Antwort geht an `handleChange`; angenommen, ist die Auswahl danach leer, blockiert oder bei einem Fehler bleibt sie, weil nichts gelöscht ist, und die Meldung erscheint als Toast. Solange der Kern löscht, schickt ein zweiter Tastendruck dieselben IDs nicht noch einmal.
- *Bezugsseite* (`src/workspace/ReferenceSide.ts`, `useReferenceSideAction`): Die Aktion (ausgegraut, solange keine Wand der Szene ausgewählt ist) ruft `switchReferenceSides` einmal mit allen ausgewählten Wänden; andere ausgewählte Bauteile bleiben außen vor. Wie bei *Löschen* schließt sich die Pet Palette, ein begonnenes Verschieben bricht ab, und ein zweiter Klick, solange der Kern umschaltet, schickt nichts. Die Antwort geht an `handleChange`; die Auswahl bleibt.
- *Ecken zusammenfügen* (`src/workspace/CornerJoin.ts`, `useJoinCornersAction`): Die Aktion ist nur aktiv, wenn genau zwei Wände ausgewählt sind, deren Achsen (aus `StoreyScene.walls`) nicht parallel sind (`joinableWalls`, dieselbe Toleranz wie im Kernel); sie ruft `joinCorners` mit beiden IDs in der Reihenfolge der Auswahl. Die Pet Palette schließt sich dabei, ein begonnenes Verschieben bricht ab, die Auswahl bleibt, die Antwort geht an `handleChange`. Solange der Kern arbeitet, schickt ein zweiter Klick nichts.

**Rückgängig und Wiederholen** (`src/workspace/History.ts`, `useHistoryActions`) gehören zum Projekt, nicht zum Grundriss: `ProjectActions` (`src/workspace/ProjectActions.tsx`, angemeldet mit der Topbar) bietet sie als Aktionen an, zusammen mit *Model Commit* und *Geschosse*, und die Topbar zeigt sie wie jede Aktion (ausgegraut ohne Schritt, Titel z. B. „Rückgängig: Wand anlegen (Strg+Z)“); dazu hören sie auf **Strg+Z** und **Strg+Shift+Z**. Sie rufen `undo` bzw. `redo` und geben die Antwort an `handleChange` (Projektzustand; Meldung bei blockiert, Konflikt oder Fehler als Toast). Die Tasten fragen den Kern auch ohne Schritt, der dann mit seiner Meldung antwortet.

Das Popup **Geschosse** (`src/workspace/StoreysDialog.tsx`) meldet sich als `dialog` an; die Aktion *Geschosse* bietet `ProjectActions` an (`useStoreysAction`), weil sie zum Projekt gehört. Es bekommt die Storeys des Projekts als Props und ist nur eingehängt, solange es offen ist, beginnt also jedes Mal beim Stand des Projekts. Die Liste und was mit ihr geschieht stehen in `src/workspace/StoreyList.ts`, ohne React: `storeyList` (anfangs die oberste Zeile markiert), `markRow`, `renameRow`, `typeElevation` (was im Feld steht, Zahl oder nicht; ist es eine, bekommt der Storey darunter den Abstand als Geschosshöhe, und die darüber rücken mit) und `settleElevation` (beim Verlassen des Feldes auf drei Nachkommastellen), `typeHeight` (ist es eine Geschosshöhe, rücken die Storeys darüber um den Unterschied) und `settleHeight`, `insertAbove` und `insertBelow` (die Regel aus ArchiCAD, siehe [Storey-Verwaltung](../Documentation/ui/ui-README.md#storey-verwaltung)), `deleteRow` und `canDelete` (nie den letzten), `storeyEntries` für `changeStoreys` (auf Millimeter gerundet, `null`, solange eine Höhenlage keine Zahl oder eine Geschosshöhe keine Zahl größer 0 ist; dann sind OK und Einfügen ausgegraut) und `changesStoreys` für „OK ohne Unterschied schließt nur“. Eine Zeile (`StoreyRow`) hat einen eigenen `key`, die `id` (`null` bei einer neuen), den Namen und die Texte der Felder Höhenlage und Geschosshöhe (`elevationText`, `heightText`, gelesen mit `elevationOf` und `heightOf`, mit Punkt oder Komma). Die Felder liegen im Dialog, also greift dort kein Tastenkürzel (`useShortcuts`). Angenommen, gibt das Popup den neuen Projektzustand an `onChanged` und schließt sich; die Tabs folgen den Storeys von selbst, und der angezeigte bleibt angezeigt. Blockiert oder bei einem Fehler zeigt es die Meldung des Kerns und bleibt offen.

Die **Auswahl** (`src/workspace/Selection.ts`, `useSelection`) gehört zum Grundriss und lebt so lange wie er; weil die Shell nur den aktiven Tab einhängt, hebt ein Tabwechsel sie auf. Sie ist kein Teil des Projekts: Auswählen ruft `BackendClient` nicht auf und ist kein Undo-Schritt. Ein Klick mit *Auswahl* wählt genau das getroffene Bauteil, ein Klick daneben nichts; Shift+Klick nimmt das Bauteil dazu oder wieder heraus, Shift+Klick daneben ändert nichts. Beim Ziehen zeigt sie das Rechteck als Vorschau; beim Loslassen ersetzen die Bauteile, die es berührt, die Auswahl, mit Shift kommen sie dazu. Ihr Hinweis ist die ID des ausgewählten Bauteils, bei mehreren „n Bauteile ausgewählt“. Kommt eine neue Szene (nach jeder Änderung des Projekts), bleiben nur die IDs ausgewählt, die sie noch zeigt.

**Tastenkürzel** gehen über `useShortcuts` (`src/shortcuts/useShortcuts.ts`): Eine Komponente gibt ihm, solange sie eingehängt ist, die Kürzel als Objekt von Tastenkombination zu Funktion, z. B. `useShortcuts({ Q: …, W: …, Escape: … })`; ein neues Kürzel ist ein neuer Eintrag. Kombinationen heißen `"Q"`, `"Escape"`, `"Delete"`, `"Backspace"`, `"Ctrl+Z"` oder `"Ctrl+Shift+Z"` (Typ `KeyCombination`); ein Buchstabe gilt in Groß- und Kleinschreibung, Shift zählt nur zusammen mit Strg. Tasten in einem Eingabefeld oder Dialog und mit Alt oder Meta beachtet es nicht, Tasten mit Strg nur, wo die Kombination Strg nennt.

Das **Wandwerkzeug** (`src/workspace/WallTool.ts`, `useWallTool`) bekommt von den Werkzeugen, ob es aktiv ist; Aktion und Tasten gehören den Werkzeugen.

- Ablauf: bereit → erster Punkt → zweiter Klick legt die Wand an → wieder bereit; das Werkzeug bleibt an. Nach dem ersten Klick zeigt der Viewport die Vorschau vom ersten Punkt zum Mauszeiger. Beide Punkte werden auf Millimeter gerundet.
- **Einrasten** (`src/workspace/Snapping.ts`, `snapToWallEnd`): Liegt der Zeiger höchstens `SNAP_PIXELS` (10 px) auf dem Bildschirm neben einem Ende einer Wand aus `walls` der Szene (umgerechnet mit `pixelsPerMetre` des Zeigers), ist der Punkt genau dieses Ende, ungerundet; das nächste Ende gewinnt. Das gilt für Klicks und für die Vorschau. Eine Wand, deren Punkt eingerastet ist, schickt `createWall` mit `connections` an diesem Ende: das Wandende und die schon mit ihm verknüpften Enden; ohne Einrasten sind die Listen leer.
- Es schickt `createWall` mit dem Storey des Tabs und den festen Startwerten Dicke 0.24 m und Höhe 2.80 m (`WALL_THICKNESS`, `WALL_HEIGHT`; M3 nimmt sie aus den Werkzeug-Voreinstellungen). Solange es an ist, nennt der Hinweistext die Startwerte und den nächsten Schritt. Die Antwort gibt es an `handleChange`: Die neue Wand erscheint sofort, eine blockierte Wand oder ein Fehler als Toast mit der Meldung des Kerns.

## Prüfung

Das Panel **Prüfung** (`src/workspace/ValidationPanel.tsx`) meldet sich in `right` an. Es bekommt `diagnostics` und `geometryHints` aus dem Projektzustand als Props und zeigt sie als Tabelle mit den Spalten Stufe, Bauteil-ID und Meldung: zuerst die Diagnosen des Kernels in seiner Reihenfolge („Fehler“, „Warnung“), dann die Geometrie-Hinweise („Geometrie-Hinweis“). Die Meldungen stehen im Wortlaut von Kernel und Engine, die UI übersetzt nichts. Hat eine Diagnose keine Bauteil-ID, steht „—“ in der Spalte und der Pfad des Project Records unter der Meldung. Ohne Einträge zeigt das Panel einen Hinweis.

Die Zähler „n Fehler · m Warnungen“ (bei genau einer „1 Warnung“) in der Statusleiste hängen nicht am Panel: `Workspace` zählt die Diagnosen des Projektzustands und gibt den Text der Statusleiste als Prop `counters` mit; sie zeigt ihn im Feld `counters`, solange keine Komponente dort etwas anderes schreibt. So bleiben die Zähler stehen, auch wenn eine spätere Shell das Panel ausblendet. Geometrie-Hinweise zählen nicht mit. Weil Panel und Statusleiste nur aus den Props zeichnen, ersetzt jeder neue Projektzustand, den die App nach einer Änderung weitergibt, Liste und Zähler.

## Tests

- Tests liegen unter `tests/` als `<thema>.test.tsx`, nicht neben dem Code in `src/`.
- Sie prüfen, was der Nutzer sieht und auslöst: Rollen, Texte und Eingaben über React Testing Library. Auf interne Komponenten und ihren Zustand greifen sie nicht zu (Seam C in [ADR 0001](../docs/adr/0001-teststrategie.md)). Das Backend ersetzt im Test ein `MockBackendClient` mit den Daten, die der Test braucht: `render(<App backend={new MockBackendClient({ … })} />)`.
- Sie laufen in jsdom, ohne Browser und ohne WebGL. `tests/setup.ts` lädt die Matcher von jest-dom (z. B. `toBeInTheDocument`), räumt nach jedem Test das DOM ab und ergänzt `showModal()` und `close()` von `<dialog>`, die jsdom nicht kennt.
- Den Layout-Vertrag prüfen Tests mit Testkomponenten in einer `Shell` (`tests/layout-contract.test.tsx`); was eine angemeldete Komponente zeigt, prüfen sie über `App` mit dem Mock.
- Den Viewport prüfen Tests ohne WebGL (`tests/viewport.test.ts`): Sie geben dem Element eine Größe, weil jsdom nichts anordnet, schalten den Renderer ab und lösen Zeiger-Ereignisse aus. Was er zeigt, lesen sie und Tests über `App` mit `viewportContent`. Die Szene eines Storeys für den Mock baut `mockStoreyScene` aus Wänden (Mesh aus `mockWallMesh`, Grundriss aus `mockSceneWall`, alle in `src/backend/MockBackendClient.ts`).
- Funktionen von Vitest werden importiert (`import { expect, test } from "vitest"`); globale Testfunktionen gibt es nicht.
- Die End-to-End-Tests liegen nicht unter `tests/`, sondern unter `e2e/`, mit eigener Konfiguration (`vitest.e2e.config.ts`); `npm test` führt sie nicht aus.

## End-to-End-Test

Je Meilenstein spielt ein End-to-End-Test (Seam D in [ADR 0001](../docs/adr/0001-teststrategie.md)) dessen „Fertig, wenn“-Demo in der laufenden Desktop-App durch:

- **M1** (`e2e/demo.e2e.ts`): App starten → „Neues Projekt“ → Wand mit zwei Klicks in den Grundriss zeichnen → Model Commit mit Nachricht → Projekt schließen → über „Zuletzt verwendet“ wieder öffnen → die Wand ist im Grundriss (ein Klick in seine Mitte zeigt `wall-001` im Hinweistext der Statusleiste) → `git log` im Projektordner zeigt genau diesen Commit.
- **M2** (`e2e/demo-m2.e2e.ts`): „Neues Projekt“ → im Popup „Geschosse“ „Obergeschoss“ über und „Untergeschoss“ unter dem Erdgeschoss einfügen, OK → je eine Wand in den Grundriss des Unter- und des Obergeschosses zeichnen → die im Obergeschoss mit G und zwei Klicks 2 m verschieben (G gibt es seit #50 nicht mehr; bis das Demo-Ticket #57 den Test auf die Pet Palette umstellt, ist er rot), die im Untergeschoss mit Entf löschen → zweimal Strg+Z, zweimal Strg+Shift+Z (nach jedem Schritt prüft er die Titel von *Rückgängig* und *Wiederholen* und die Dateien) → die App beenden und mit denselben nutzerlokalen Daten neu starten → über „Zuletzt verwendet“ öffnen. Erwartet: drei Tabs der Storeys; die verschobene Wand an der neuen Stelle (der neu geöffnete Grundriss zeigt sie in seiner Mitte, die Statusleiste dort die Koordinaten ihrer neuen Mitte, und ein Klick dort zeigt `wall-002`); die gelöschte weg (ein Klick in die Mitte des Grundrisses zeigt nichts); *Rückgängig* ausgegraut. Außerhalb der App: `storeys.json` mit den drei Storeys aufsteigend nach Höhenlage, die Achse der verschobenen Wand, kein Ordner `objects/wall-001/` und `id-counters.json` mit `storey: 2` und `wall: 2`.

Klappt ein Schritt nicht, schlägt der Test fehl und nennt den Schritt, z. B. ohne Model Commit: „Step „`git log` in the project folder shows the Model Commit with the wall“ failed: … does not have any commits yet“, oder ohne das zweite Strg+Shift+Z: „Step „Strg+Shift+Z repeats „Löschen““ failed: expected [ 'Rückgängig: Verschieben (Strg+Z)', 'Wiederholen: Löschen (Strg+Shift+Z)' ] to deeply equal [ 'Rückgängig: Löschen (Strg+Z)', 'Wiederholen (Strg+Shift+Z), greyed out' ]“.

Sie steuern die App über **tauri-driver** und **WebdriverIO**: tauri-driver ist ein WebDriver-Server, der msedgedriver startet; msedgedriver startet die App und steuert ihre WebView2. Die Tests laufen mit Vitest (`remote()` von WebdriverIO, ohne dessen Testrunner) nacheinander, nur lokal unter Windows vor dem PR, nicht in der CI.

### Voraussetzungen

Einmal einrichten:

1. **tauri-driver:** `cargo install tauri-driver --locked` (getestet mit 2.1.0). Es landet in `%USERPROFILE%\.cargo\bin` und damit im PATH; ein anderer Pfad geht über `TAURI_DRIVER`.
2. **msedgedriver passend zur WebView2-Runtime**, nicht zum Browser Edge: Die App zeichnet in der WebView2, und deren Version weicht oft von der des Browsers ab (am 18.10.2026 WebView2 155.0.4283.62, Edge 154.0.4258.62). Die Version der WebView2 steht in der Registry:

   ```powershell
   (Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}').pv
   ```

   Dazu `https://msedgedriver.microsoft.com/<Version>/edgedriver_win64.zip` laden und außerhalb des Repos entpacken, z. B. nach `%LOCALAPPDATA%\msedgedriver\<Version>\`. `MSEDGEDRIVER` nennt den Pfad zu `msedgedriver.exe`; ohne die Variable sucht tauri-driver `msedgedriver.exe` im PATH. Nach einem Update der WebView2-Runtime braucht es den passenden neuen msedgedriver; mit einem unpassenden hängt der Start oder bricht ab.
3. **Git** im PATH: Der Test von M1 liest `git log` im Projektordner.
4. `npm ci` in `app/` (bringt WebdriverIO mit).

### Aufruf

Am einfachsten in **PowerShell** (nicht in der Eingabeaufforderung oder Git Bash, die `$env:` nicht kennen), im Ordner `app/`, mit geschlossenem Formwerk:

```powershell
cd C:\Users\pswaa\Programming\Formwerk\app   # Pfad des eigenen Klons
$env:CARGO_TARGET_DIR = 'C:\Users\pswaa\fwt' # nur, wenn die App dort gebaut wird (siehe Desktop-App bauen und starten)
$env:MSEDGEDRIVER = "$env:LOCALAPPDATA\msedgedriver\155.0.4283.62\msedgedriver.exe"
npm run build                                # nur nach Änderungen an UI oder Rust
cargo build -p formwerk-desktop              # nur nach Änderungen an UI oder Rust
npm run e2e
```

Die Tests starten die gebaute Debug-App und bauen sie nicht selbst. Ohne Änderung seit dem letzten Build reichen die beiden Variablen und `npm run e2e`. Die Variablen gelten nur im aktuellen Terminal. Nur eine Demo: `npm run e2e -- e2e/demo-m2.e2e.ts`.

- Die App suchen die Tests unter `target\debug\formwerk-desktop.exe` im Repo, mit `CARGO_TARGET_DIR` in dessen Ordner `debug\`; `FORMWERK_E2E_APP` nennt einen anderen Pfad.
- tauri-driver lauscht auf Port 4444, msedgedriver auf 4445; beide müssen frei sein.
- Während des Laufs (rund 15 s) öffnet sich das Fenster der App und wird ferngesteuert, für jede Demo neu und in der von M2 nach dem Neustart noch einmal; Maus und Tastatur ruhen lassen.
- Zeilen mit `FORMWERK_E2E_PICKED_FOLDER` und `FORMWERK_E2E_USER_DATA_FOLDER` sind Hinweise der App bei jedem Start, keine Fehler; PowerShell zeigt sie manchmal rot.
- Grün endet der Lauf mit `Test Files  2 passed (2)`.

### Wenn er nicht startet

| Meldung | Ursache und Abhilfe |
| --- | --- |
| `… is not recognized …` oder `command not found` bei `$env:` | Falsches Terminal: PowerShell nehmen. |
| `npm error Missing script: "e2e"` | Falscher Ordner: erst `cd` in `app/`. |
| `The desktop app is missing at …` | Die App ist nicht gebaut, oder `CARGO_TARGET_DIR` zeigt auf einen anderen Ordner als beim Build: bauen oder die Variable wie beim Build setzen. |
| `tauri-driver could not start …` | tauri-driver fehlt: `cargo install tauri-driver --locked`. |
| `tauri-driver exited with code …` oder `tauri-driver did not listen on port 4444 …` | msedgedriver nicht gefunden (`MSEDGEDRIVER` nicht gesetzt oder falscher Pfad), passt nicht zur WebView2-Runtime (Version prüfen, siehe [Voraussetzungen](#voraussetzungen)), oder Port 4444/4445 ist belegt, weil Formwerk oder ein alter Lauf noch offen ist. |

### Was der Test ersetzt

- **Ordner-Dialog und nutzerlokaler Ordner:** Ein Debug-Build liest zwei Umgebungsvariablen (`src-tauri/src/test_overrides.rs`). `FORMWERK_E2E_PICKED_FOLDER` ist die Antwort jedes Ordner-Dialogs, ohne dass einer erscheint (ersetzt in `src-tauri/src/folder_dialog.rs`); `FORMWERK_E2E_USER_DATA_FOLDER` ist der Ordner für nutzerlokale Daten statt `%APPDATA%\de.formwerk.desktop`. Ist eine gesetzt, schreibt die App das beim Start in ihre Konsole. Ein Release-Build (`cargo build --release`, die App für Nutzer) beachtet beide nicht; das belegt `src-tauri/tests/test_overrides.rs`.
- **Alles im temporären Ordner:** Projektordner, nutzerlokaler Ordner (die eigene Liste „Zuletzt verwendet“ bleibt unberührt) und über `WEBVIEW2_USER_DATA_FOLDER` die Daten der WebView2, ein Ordner je Test. Die Demo von M2 startet die App für den Neustart mit denselben Ordnern, so dass sie das Projekt unter „Zuletzt verwendet“ zeigt. Nach einem grünen Lauf löscht der Test seinen Ordner; nach einem roten bleibt er stehen, und der Test nennt den Pfad.
- **Autor des Commits (Demo von M1):** Die App nimmt Name und E-Mail aus der Git-Konfiguration, die des Repositorys vor der des Nutzers; Umgebungsvariablen wie `GIT_AUTHOR_NAME` liest libgit2 nicht. Der Test setzt deshalb nach dem Anlegen `user.name` und `user.email` in der Konfiguration des neuen Projekts (`Formwerk E2E <e2e@formwerk.invalid>`) und erwartet genau diesen Autor im `git log`. So hängt er nicht von der Git-Identität des Rechners ab. Seine eigenen Git-Aufrufe laufen ohne globale und System-Konfiguration.

## Abhängigkeiten

Alle Versionen stehen exakt in `package.json`, ohne `^`; `.npmrc` sorgt dafür auch bei `npm install <paket>`. `package-lock.json` ist eingecheckt.

three.js steht auf `0.186.1`, die Typen `@types/three` auf `0.186.0`, den neuesten Typen für 0.186 (geprüft auf npm am 18.10.2026). three.js allein hat rund 600 kB; deshalb liegt die Warnschwelle von Vite für die Größe eines Bundles in `vite.config.ts` bei 1000 kB.

WebdriverIO (`webdriverio`, nur für die End-to-End-Tests) steht auf `10.0.2`, der neuesten Version (geprüft auf npm am 18.10.2026; verlangt Node.js ab 22.19). Die letzte 9er-Version 9.32.0 zieht über `@puppeteer/browsers` Pakete mit bekannten Sicherheitslücken (`basic-ftp`, `extract-zip`; `npm audit`), 10.0.2 keine. Die Tests verbinden sich nur mit tauri-driver; WebdriverIO lädt dabei weder Browser noch Treiber herunter.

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
