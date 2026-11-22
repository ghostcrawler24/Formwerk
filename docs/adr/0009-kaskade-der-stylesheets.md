# Kaskade der Stylesheets: Grundlagen zuerst, Komponenten danach

Die Regeln einer Komponente stehen in einer **eigenen CSS-Datei neben ihr** (`Shell.tsx` und `Shell.css`) und werden aus der Komponente importiert (`import "./Shell.css";`). Die gemeinsame Datei `app/src/styles.css` hält nur die **Grundlagen**: die Variablen in `:root` (Farben, Schriften, Eckradien), den Reset, Knöpfe (`.btn`), Felder (`.field*`), den Dialog (`.dialog*`), die Regel jedes Popups (`.popup`, seit #400: kein seitliches Scrollen) und das Raster der Shell (`.shell`, `.shell--no-left`, `.shell--no-right`). Die Reihenfolge der Kaskade ist festgelegt: **Grundlagen zuerst, Komponenten danach.** `main.tsx` importiert `styles.css` vor allem anderen, also steht es im Bundle vor jeder Datei einer Komponente. Ein **Override einer Grundlage steht in der Datei der Komponente**, die ihn braucht (`.pointer-input .field-input`, `.dialog:has(.storeys-form)`), mit höherer Spezifität als die Grundlage, nie in der gemeinsamen Datei.

Gewählt, weil eine einzige Datei von rund 2900 Zeilen jedes parallele UI-Ticket an dieselbe Stelle führt (Merge-Konflikte) und eine Komponente nicht einzeln zu übernehmen ist, und weil die Reihenfolge der Dateien im Bundle der Import-Reihenfolge folgt, die kein Entwickler im Kopf hat: **Keine Regel darf davon abhängen, in welcher Reihenfolge zwei Dateien von Komponenten geladen werden.** Zwei Regeln verschiedener Komponenten, die dasselbe Element treffen und dieselbe Eigenschaft setzen, müssen sich in der Spezifität unterscheiden oder in der Struktur ausschließen (verschiedene Container). Gilt eine Datei für mehrere Komponenten (`TopbarMenu.css`, `AttributeList.css`, `Viewport.css`), importiert jede dieser Komponenten sie.

Die Regel „Werte als CSS-Variablen" aus [app/README.md](../../app/README.md) gilt ohne Ausnahme: Auch die Vorschau (`PreviewPicture`) nimmt die Farben ihres Verlaufs aus Variablen (`--preview-light`, `--preview-shade`).

## Tests

Der Test `tests/stylesheets.test.ts` prüft, dass in `styles.css` nur Klassen der Grundlagen stehen und dass jede andere CSS-Datei aus einer Komponente im selben Ordner importiert wird. Der Helfer `tests/computedColours.ts` liest `styles.css` zuerst und danach alle anderen Stylesheets unter `src`, so wie der Browser sie lädt; die Tests mit berechneten Farben bleiben dadurch unverändert.

## Considered Options

- **Eine Datei für alles (vorher):** einfach, aber jeder Konflikt landet dort.
- **CSS-Module oder CSS-in-JS:** würde Klassennamen umbenennen und damit die Tests und E2E-Demos, die Klassen als Anker nutzen; ein reiner Umbau (M3.6) soll weder Aussehen noch Anker anfassen.
- **Eine Datei je Komponente, Reihenfolge nach Import (gewählt):** Klassennamen und Spezifität bleiben, nur der Ort wechselt.

Beschlossen in der Spec von M3.6 ([#237](https://github.com/ghostcrawler24/Formwerk/issues/237)), gebaut im Ticket [#242](https://github.com/ghostcrawler24/Formwerk/issues/242).
