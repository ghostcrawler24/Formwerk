# KI-Verbesserungen

Erkenntnisse aus der Analyse von Token-Verbrauch und Projektformat (Stand 02.11.2026, Beispielprojekt `Test-Projekts/Test-3.8`). Grundlage für den späteren eigenen KI-Harness.

## Ausgangslage

- Ein KI-Auftrag kostet etwa 100k Tokens, obwohl das ganze Projekt weniger als 30k Tokens gross ist.
- Der Projektordner wird gar nicht an die KI geschickt. Pro Anfrage gehen nur der System-Text (Regeln und eine kompakte Übersicht), die Tool-Definitionen und der bisherige Verlauf des Auftrags raus.
- Die Kosten entstehen in der Tool-Schleife (`run.rs`, bis zu 10 Runden). Jede Runde sendet den ganzen bisherigen Kontext neu, und die Input-Tokens aller Runden werden addiert.
- Das Schema von `propose_change` ist gross, weil es alle Änderungstypen mit `$defs` enthält. Es wird in jeder Runde neu mitgeschickt.
- Prompt Caching ist nicht aktiv (kein `cache_control` im Claude-Provider).
- `read_component` liefert weniger als die Datei selbst: Achse und Verbindungen fehlen. Deshalb konnte die KI im Chat vom 25.10. die Wände nicht verlängern, obwohl die Daten in `object.json` stehen.

## Empfohlene Lösung: Die KI bearbeitet, der Kernel kompiliert

Das Vorbild ist das Programmieren. Die KI arbeitet auf Dateien, und eine Prüfinstanz entscheidet, ob das Ergebnis gültig ist. Beim Code sind das Compiler und Tests, bei Formwerk ist es der **Kernel**.

### Lesen über Dateien

- Die KI liest die Records direkt: `objects/*/object.json`, `storeys.json`, `cad/*.json`.
- Zusätzlich gibt es einen **generierten Index** mit abgeleiteten Werten (siehe unten).
- Dateien lassen sich durchsuchen und gezielt laden. Ein Harness mit Index und Memory holt nur das, was der Auftrag braucht.

### Einfache Änderungen: Patch auf eine Kopie, der Kernel prüft

1. Die KI schreibt einen JSON-Patch auf eine **Arbeitskopie** des Projekts, nie auf das Original.
2. Der Kernel lädt die Kopie und prüft sie, so wie ein Compiler kompiliert.
3. Fehler kommen wie Compilerfehler zurück: Datei, JSON-Pfad und Meldung. Die KI korrigiert und versucht es erneut.
4. Ist die Kopie gültig, macht Formwerk aus dem Unterschied zum Original ein `ChangeSet`.
5. Ab da gilt der bestehende Weg: Approval-Vorschau oder Full Access, Undo Step, Provenance Log, Locks.

Das eignet sich für Parameteränderungen, Namen, Layer, Assemblies, Materialien und CAD-Attribute.

### Geometrie: weiter über Befehle

Für „Ecke verschieben“, „Schnittpunkt“, „Wand teilen“, „Wände anlegen“ und Ähnliches ruft die KI weiterhin semantische Befehle auf (`propose_change`).

Begründung:
- Verbindungen stehen auf **beiden Seiten** (`wall-022.end → wall-023.start` und umgekehrt). Ein direkter Edit muss alle betroffenen Dateien und Achsen konsistent nachziehen.
- Die KI müsste die Geometrie selbst berechnen. Darin ist sie schlechter als der Kernel, und es kostet mehr Tokens.

### Warum nicht alles direkt im JSON

Ohne Kernel-Prüfung gehen diese Dinge verloren oder leicht kaputt:
- doppelt gespeicherte Verbindungen
- `id-counters.json` beim Anlegen neuer Objekte
- Undo (ADR 0005), Provenance Log, Locks und AI Access, Approval-Vorschau

## Was am heutigen Format schon gut ist

- eine Datei pro Objekt (`objects/wall-022/object.json`)
- stabile IDs mit Typ-Präfix (`wall-022`, `material-004`, `assembly-001`)
- `type` und `recordSchemaVersion` in den Records
- explizite Referenzen (`assemblyRef`, `materialRef`, `layerRef`, `wallRef`)
- Einheiten durchgehend in Metern, Koordinatensystem angegeben (`coordinateFrame: "project"`)
- sprechende Namen (`Außenwand verputzt`, `Mauerwerk`, `Erdgeschoss`)
- das Projekt ist ein Git-Repo, Änderungen sind als Diff sichtbar
- `.cache/` ist schon in `.gitignore`, ein Platz für generierte Daten wie den Index existiert also bereits

## Verbesserungen am Format

| Problem | Beispiel | Vorschlag |
|---|---|---|
| Float-Rauschen | `4.1819999999999995` | beim Speichern auf mm runden (3 bis 4 Nachkommastellen) |
| Arrays über viele Zeilen | `axis` braucht 12 Zeilen, eine Zahl pro Zeile | kurze Arrays inline: `[-4.64, -1.58, 0.0]`, wie schon in `pen-sets.json` |
| Standardbibliothek im Projekt | `pen-sets.json` hat 71 KB und 788 Zeilen, der Grossteil des Projekts | nur Abweichungen speichern, den Standard per `builtin:` referenzieren (wie bei `texture`) |
| Referenzen an drei Orten | `layerRef` oben, `references.baseStorey` ohne Suffix, `assemblyRef` in `parameters` | eine Konvention: alle Refs unter `references`, alle mit `…Ref` |
| Uneinheitliche Kopfzeilen | Root-Dateien haben `type`, die `cad/*.json` nicht | `type` in jeder Datei |
| Magische Zahlen | `cutContourPen: 1`, aber aus welchem Pen-Set? | aktives Pen-Set in `project.json` nennen |
| Unklare Begriffe | `role: "block"`, `kind: "other"` | in der Formatbeschreibung erklären |
| Abgeleitetes fehlt | Länge, Dicke (0.36 aus der Assembly), freie Enden | nicht in die Records, sondern in den generierten Index |

### Ergänzungen für den Harness

1. **Formatbeschreibung im Projekt**: `FORMAT.md` oder JSON-Schema-Dateien mit `$schema` in jedem Record. Sie erklärt Koordinatensystem, Achsrichtung, `referenceSide`, Verbindungen, Einheiten und Begriffe.
2. **Generierter Index** in `.cache/`: pro Bauteil Länge, Richtung, Dicke, Storey, verbundene und freie Enden. Damit wäre die Wandverlängerung vom 25.10. in einer Runde möglich gewesen.
3. **Prompt Caching** für System-Text und Tool-Definitionen: Gecachte Tokens kosten nur etwa 10 % des normalen Input-Preises.
4. **Weniger Runden**: `read_component` mit mehreren IDs, mehrere Vorschläge in einer Antwort.
5. **Tokens pro Runde loggen**: Dann sieht man, ob die Runden oder das Schema der Haupttreiber sind.

Erwartung: Mit Rundung, inline-Arrays, schlanken Bibliotheken und Index landet ein Projekt dieser Grösse deutlich unter 10k Tokens. Das ist geschätzt, nicht gemessen.

## Offene Punkte

- **Grenze zwischen Patch und Befehl**: Welche Änderungen sind „einfach“ genug für einen Patch? Was passiert, wenn ein Patch eine Achse ändert?
- **Vom Unterschied zum `ChangeSet`**: Bildet der Diff auf die bestehenden `ProjectChange`-Typen ab, oder gibt es einen generischen Change „Records ersetzen“? Wie sieht dann die Vorschau aus?
- **Doppelte Daten**: Schreibt die KI Verbindungen nur auf einer Seite und der Kernel ergänzt die andere, oder lehnt der Kernel einseitige Verbindungen ab?
- **Neue IDs**: Vergibt der Kernel die IDs (die KI arbeitet mit Platzhaltern), oder zählt die KI `id-counters.json` selbst hoch?
- **Locks und AI Access**: Der Kernel muss den Patch auch gegen Locks prüfen. Wird ein Patch ganz abgelehnt oder nur der gesperrte Teil?
- **Arbeitskopie**: Wo liegt sie (`.cache/ai-draft/`, eigener Git-Branch, nur im Speicher)? Wie geht sie mit gleichzeitigen Änderungen des Nutzers um?
- **Format der Fehlermeldungen**: Welche Struktur haben die „Compilerfehler“, damit die KI sie zuverlässig umsetzt?
- **Index**: genaue Felder, wann er neu erzeugt wird (bei jedem Speichern, beim Öffnen, auf Abruf) und ob er auch für die Suche des Nutzers taugt
- **Rundung**: Reicht mm-Genauigkeit für alle Werte (auch Winkel, Bögen, Texturgrössen)? Braucht die Umstellung ein neues `recordSchemaVersion` mit Migration?
- **Bibliotheken nur als Abweichung**: Wie werden die eingebauten Pen-Sets, Schraffuren und Linientypen versioniert, damit alte Projekte gleich aussehen?
- **Messung**: Die Grösse des `propose_change`-Schemas und die Tokens pro Runde sind noch nicht gemessen.
- **Verhältnis zum heutigen Tool-Weg**: Ersetzt der Datei-Weg `read_component` und `propose_change`, oder laufen beide parallel?
