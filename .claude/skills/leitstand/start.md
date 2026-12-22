# Erster Start des Leitstands (Stufe 0)

Nur, wenn es noch kein offenes Issue mit dem Label `leitstand` gibt.

1. **Label und Issue anlegen:** `gh label create leitstand --description "Lagebild des Autopilots" --color 5319e7` (falls es fehlt), dann `gh issue create --title "Leitstand: Lagebild des Autopilots" --label leitstand --body-file <datei>` mit dem Text unten, und `gh issue pin <N>`.
2. **Variante:** aus der Antwort von Pascal oder aus den Rechner-Dateien; offen → im Text „Variante: offen“ und in CP0 fragen.
3. **Spec-Paket 1** mit `fw-spec` schreiben (Tabelle *Checkpoints* in `docs/plan-woche.md`, Zeile CP0). M5.2 hat Spec und Tickets schon (#470): nur prüfen, ob die Tickets zu R4 passen (Anker #471, #478 für M5.3 markieren, falls nicht geschehen).
4. **Rechner-Proben abwarten:** Jede Lane macht beim ersten Start die Probe ihres Rechners (`probe`-Kommentar). Ein Rechner ohne grüne Probe bekommt keine Lane.
5. **CP0 ausrufen** (`checkpoint.md`): Dort fragt das Paket zusätzlich die **Entscheidungen von Pascal** aus `docs/plan-woche.md` › *Stufe 0* ab, die noch offen sind.

## Text des Issues

```markdown
<!-- fw-autopilot:lagebild -->
# Lagebild

Variante: <V1–V5 | offen> · Rechner: <Name (Arch, Plätze, Lanes)>, …
Abschnitt: <0–5> · Status: <läuft | Checkpoint CP<n> | Halt>
Freigegeben bis: <CP<n>>

## Zuteilung

| Lane | Rechner | Meilenstein | Spec | Basis | Zustand |
| --- | --- | --- | --- | --- | --- |
| a | … | – | – | – | frei |
| b | … | – | – | – | frei |
| c | … | – | – | – | frei |
| d | … | – | – | – | frei |

## Merges nach main

| Meilenstein | PR | Commit | Datum |
| --- | --- | --- | --- |

## Für Pascal

Antworten und Einwände als normalen Kommentar schreiben (ohne Markierung). „Halt“ hält den Lauf an, „weiter“ setzt ihn fort.
```
