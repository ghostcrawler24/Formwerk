# Merge pro Bauteil in zwei Schritten

Formwerk mergt **pro Bauteil und Parameter**, nicht nach Textzeilen. Der Branch, **in den** gemergt wird (das Ziel), ist der **Grundbaustein**; meist ist es `main`, es kann aber auch eine Variante sein, die neue Stände aus `main` übernimmt. Verglichen wird jede Seite mit dem **gemeinsamen Stand** der beiden Branches (Merge-Base). Der Merge läuft in zwei Schritten, und das Ergebnis erscheint erst, wenn beide fertig sind. Festgelegt vom Nutzer am 17. und 18.11.2026 im Prototyp P2 ([#351](https://github.com/ghostcrawler24/Formwerk/issues/351)); der Prototyp liegt auf dem Branch [`prototype/p2-merge-pro-bauteil`](https://github.com/ghostcrawler24/Formwerk/tree/prototype/p2-merge-pro-bauteil) (`crates/project-kernel/prototype/p2-merge-pro-bauteil.prototype.html`, Zustandsmodell im Skript `merge-kernel`).

## Ablauf

1. **Schritt 1 · Ziel bestätigen.** Jede Änderung des Ziels seit dem gemeinsamen Stand erscheint pro Bauteil (neu, geändert mit den Parametern, gelöscht) und wird **behalten** oder **zurückgenommen**. Zurücknehmen heißt: Das Bauteil steht wieder wie im gemeinsamen Stand, ein neues fällt weg. „Alle behalten“ erledigt den Schritt auf einmal.
2. **Schritt 2 · Hereinkommendes bearbeiten.** Jede Änderung des anderen Branch seit dem gemeinsamen Stand wird gegen das Ziel **nach Schritt 1** gemessen und pro Bauteil **übernommen** oder **nicht übernommen**. Ein **Widerspruch** verlangt eine Wahl:
   - **Gleicher Parameter, verschiedene Werte:** pro Parameter „wie Ziel“ oder „wie hereinkommend“. Andere Parameter desselben Bauteils, die sich nicht widersprechen, kommen mit.
   - **Gelöscht gegen geändert:** eine Frage an der **obersten gelöschten Stelle** (der Wand, nicht jedem Fenster): im Ziel gelöscht → „gelöscht lassen“ oder „wiederherstellen wie hereinkommend“; hereinkommend gelöscht, im Ziel geändert → „löschen“ oder „behalten“. Die Antwort gilt für alles, was darin sitzt, auch für neue Fenster der anderen Seite.
   - „Alle ohne Widerspruch übernehmen“ erledigt den Rest auf einmal.
   - Wird eine Antwort in Schritt 1 geändert, gilt Schritt 2 neu: Was dort ein Widerspruch war, kann danach ein einfaches Übernehmen sein (die Höhe des Ziels zurückgenommen, die des anderen Branch übernehmen).
3. **Ergebnis.** Es wird mit dem gemeinsamen Stand verglichen: was neu, geändert oder gelöscht ist und was unterm Strich **gleich geblieben** ist. Der Project Kernel prüft es neu. Warnungen halten nicht auf und stehen im Merge-Commit unter `Warnungen:`; **Fehler sperren den Abschluss**, bis sie im Ergebnis behoben sind (einpassen, verschieben, weglassen). Erst dann entsteht der Merge-Commit im Ziel.

## Regeln

- **Parameter** sind die Pfade unter dem Record: Objekte werden pro Schlüssel verglichen, Zahlen, Texte und Listen (z. B. die Achse) als ein Wert. **Ein fehlendes Feld ist ein eigener Wert**, nicht „unverändert“, und nicht dasselbe wie `null`: fehlt = Wert vom Typ, `null` = ausgeschaltet ([ADR 0015](0015-typen-mit-ueberschreibung.md)). „Auf Typ zurücksetzen“ gegen „Rahmenbreite ändern“ ist darum ein Widerspruch.
- **Host vor Subblock.** Ein Bauteil kommt erst an die Reihe, wenn über seinen Host entschieden ist; fällt der Host weg (neue Wand zurückgenommen oder nicht übernommen), entfällt es mit. Gilt in beiden Schritten.
- **Zusammengehörige Änderungen sind eine.** Löschen nimmt die Subblöcke mit (eine Zeile „Wand wall-001 mit window-001“). Ein Anschluss, der an der Partnerwand nur wegen des Löschens wegfiel oder nur für eine neue Wand dazukam, gehört zu diesem Löschen bzw. dieser neuen Wand und wird mit ihr behalten, zurückgenommen oder übernommen. Wird eine gelöschte Wand behalten oder wiederhergestellt, kommen ihre Anschlüsse aus dem gemeinsamen Stand zurück.
- **Gleiche neue ID:** Das **hereinkommende** Bauteil wird ohne Frage umnummeriert, auf die höchste Nummer aus beiden Branches (Zähler und vorhandene IDs) plus 1, Hosts vor ihren Subblöcken. Mit ihm ändern sich alle Verweise darauf (unter `references`, auch verschachtelt wie `connections[].wallRef`, und Felder, die auf `Ref`/`Refs` enden) und der Ordner unter `objects/`. Schritt 2 nennt den alten Namen („hieß in variante wall-003“). `id-counters.json` nimmt pro Schlüssel das Maximum, danach die neuen Nummern.
- **Provenance:** Jeder Merge schreibt eine eigene Datei `provenance/merge/<Zeit>-<Kurz-ID>.json` (zwei Branches ändern nie dieselbe Datei) mit Ziel, Quelle, den Umnummerierungen **samt Branch** und den Antworten. Ein alter Verweis „#wall-003“ meint je nach Branch, auf dem er geschrieben wurde, ein anderes Bauteil; aufgelöst wird er darum mit dem Branch (bzw. Commit) des Verweises.
- **Ein Subblock, der nicht in seinen Host passt, ist ein Fehler** (über die Länge oder die Höhe), beim Merge und bei jeder anderen Änderung. Das ändert [ADR 0014](0014-warnung-statt-sperre.md), nach dem es eine Warnung war; umgesetzt im ersten Ticket von M8 ([#352](https://github.com/ghostcrawler24/Formwerk/issues/352)).
- **Ansicht:** drei Grundrisse nebeneinander: Ziel und hereinkommend, je gegen den gemeinsamen Stand (grün neu, gelb geändert, rot gestrichelt gelöscht), und das Ergebnis, das erst nach beiden Schritten erscheint. Eine Antwort zeigt sich sofort: bestätigt wird grau, zurückgenommen bzw. nicht übernommen steht wieder wie im gemeinsamen Stand. Was gerade dran ist, ist markiert.

## Considered Options

- **Klassischer Dreiwege-Merge, der nur bei Widersprüchen fragt** (erste Fassung des Prototyps): Alles ohne Widerspruch ginge still durch, und die Seiten wären gleichrangig. Abgelehnt: Wer mergt, will die Änderungen des Ziels und des anderen Branch sehen und bestätigen, und das Ziel ist der Grundbaustein, nicht eine von zwei gleichen Seiten.
- **Eine Frage pro Fenster beim Löschen der Wand:** Die Fenster hängen an der Wand; eine Antwort für die Wand ist, wie man als Architekt entscheidet, und verhindert ein Fenster ohne Wand.
- **Umnummerieren mit Rückfrage:** Es gibt nichts zu entscheiden, beide Bauteile bleiben; die Frage hielte nur auf.
- **Nicht passender Subblock als Warnung** (ADR 0014): Ein Fenster, das aus der Wand ragt, ist kein gültiges Modell; der Nutzer behebt es sofort, nicht später.

## Consequences

- M8 baut das Modell im Project Kernel nach (Änderungen pro Bauteil und Parameter gegen die Merge-Base, Schritte, Reihenfolge, Umnummerieren, Provenance) und die Ansicht in der App. Grundlage ist die Change Summary pro Bauteil und Parameter aus *Kernel anpassen* in M8.
- Ein Merge ändert erst mit dem Abschluss etwas im Ziel; bis dahin sind alle Antworten änderbar.
- Ein Projekt mit einer nicht passenden Öffnung lässt sich nach #352 öffnen, aber nicht mehr committen, bis sie passt.
- Attribute unter `cad/` (Layer, Stiftsets, Typen …) mergen nach denselben Regeln pro Eintrag und Feld; im Prototyp nicht gezeigt, gebaut mit [#370](https://github.com/ghostcrawler24/Formwerk/issues/370): ein Stift eines Stiftsets ist ein Eintrag pro Nummer, ein neuer Eintrag mit derselben ID wird umnummeriert wie ein Bauteil. Storeys gehen ebenso pro Eintrag, die Projekteinstellungen pro Feld, `provenance/` wird vereinigt, jede andere Datei geht als Ganzes (ein Widerspruch pro Datei).
