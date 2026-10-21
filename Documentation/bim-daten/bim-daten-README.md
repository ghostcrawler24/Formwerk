# BIM-Daten

**Stand:** Beschlossen am 21.10.2026 (I1–I4, BS2, [Archicad-Kernfunktionen](../archicad-funktionen.md)), nicht gebaut

Wie in Archicad trägt jedes Bauteil neben seiner Geometrie **Daten**: Eigenschaften, Klassifizierungen und eine Nummer. Daraus entstehen **Listen** (Raumliste, Tür- und Fensterliste, Mengen) und der IFC-Export. BIM-Daten sind **keine Nodes**: Nodes gelten nur für Geometrie und Parametrik (siehe [Node-Flow](../node-flow/node-flow-README.md#grundidee)).

## Eigenschaften

- **Definitionen** liegen als CAD-Attribut in `cad/properties.json`: Name, Gruppe, Typ (**Text, Zahl, Länge/Fläche/Volumen, Liste, Ja/Nein, Formel**), Standardwert und für welche Klassifizierungen sie gelten (eine Eigenschaft *Brandschutz* z. B. nur für Türen).
- **Werte** stehen am Bauteil bzw. am Baustoff (BS2), je mit Verweis auf die Definition. Fehlt ein Wert, gilt der Standard. So ändert eine neue Eigenschaft keine Bauteil-Datei.
- **Formeln** rechnen aus Parametern, berechneten Werten (Fläche, Volumen, Länge) und anderen Eigenschaften, z. B. `Fläche × Preis pro m²`. Ihr Ergebnis wird **nie gespeichert**, nur berechnet. Zyklen zwischen Formeln sind ein Validation Error.
- **Eingebaute Werte** wie Länge, Fläche, Volumen, Geschoss, Baustoff und Layer kann jede Formel und jede Liste lesen, ohne sie als Eigenschaft anzulegen.

## Klassifizierung

- **IFC** folgt automatisch aus dem Werkzeug (Wand → `IfcWall`, Zone → `IfcSpace` …) und wird nur gespeichert, wenn man sie ändert.
- **eBKP-H** (Schweiz) liefert die App als Katalog; man wählt pro Bauteil einen Eintrag.
- **Eigene Systeme** legt man in `cad/classifications.json` an (Baum aus Code und Name).
- Ein Bauteil hat pro System höchstens einen Eintrag.

## Nummerierung

- Fenster, Türen, Zonen und alle anderen Bauteilarten bekommen eine **sichtbare Nummer** nach einem **Muster** pro Art, z. B. `{Geschoss}.{Zähler:2}` → `EG.01` oder `F-{Zähler:3}` → `F-001`. Muster stehen in den Projekt-Einstellungen.
- Die Nummer ist **getrennt von der ID** (`window-001`): Die ID ändert sich nie, die Nummer darf man ändern und neu vergeben.
- **Neu nummerieren** ist ein Befehl (nach Geschoss, Lage oder Auswahl) und ein Undo-Schritt; jedes geänderte Bauteil ist ein Change Entry.
- Doppelte Nummern sind eine **Warnung**, kein Fehler, auch nach einem Merge (siehe [Git-Struktur](../git-struktur/git-struktur-README.md#merge-und-konflikte)).

## Listen

- Eine **Liste** (Interaktive Auswertung in Archicad) ist eine **View** mit eigenem Typ: Sie hält ein [Kriterien-Set](../ui/ui-README.md#auswahl-nach-archicad) (welche Bauteile), die Spalten (Parameter, Eigenschaften, eingebaute Werte), Sortierung und Gruppierung. Gespeichert wird nur diese Definition unter `views/<view-id>/view.json`; die **Zeilen werden berechnet**.
- **Werte darin ändern:** Ein geänderter Wert ist eine normale Änderung des Bauteils über den Project Kernel (mit Undo-Schritt und AI Access). Berechnete Werte und Formeln sind schreibgeschützt.
- **Auf dem Layout:** Eine Liste lässt sich wie eine Saved View auf einem Layout platzieren.
- **Export** als CSV und Excel über einen `Exporter` (siehe [Rendering und Export](../software-architektur/rendering-export.md#drei-ebenen-für-den-export)).
- **Mitgeliefert:** Raumliste (mit Flächen nach SIA 416), Türliste, Fensterliste, Bauteilliste mit Mengen.

## Offen

- Feldnamen und die Syntax der Muster und Formeln.
