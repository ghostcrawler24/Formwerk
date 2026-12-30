import { expect, test } from "vitest";

import { measurementTable, type MeasuredRun } from "../../tools/performance/table";

/*
 * Die Auswertung des Mess-Skripts (#493): aus den Profil-Zeilen des Kerns und den Messungen
 * des Webviews wird je Projekt eine Tabelle der Stufen t1–t9.
 */

/** Eine Zeile des Kerns: `open_project` mit 100 ms, davon 5 ms außerhalb der Stufen. */
const OPEN_LINE =
  'formwerk-profile {"action":"open_project","ms":100.0,"stages":[' +
  '{"stage":"load","count":3,"ms":10.0},{"stage":"validate","count":3,"ms":20.0},' +
  '{"stage":"derive","count":6,"ms":15.0},{"stage":"occt","count":403,"ms":30.0,"cacheHits":0,"cacheMisses":403},' +
  '{"stage":"state","count":1,"ms":20.0},{"stage":"json","count":1,"ms":8.0}],"answerBytes":2500000}';

const FOLLOW_LINE =
  'formwerk-profile {"action":"working_changes","ms":40.0,"stages":[],"answerBytes":2}';

/** Der Empfang dauert 150 ms, also 50 ms mehr als der Kern (100), davon 8 ms JSON. */
const OPENED = {
  shownAt: 1260,
  quietAt: 3000,
  measures: [
    { name: "formwerk-profile:receive-state", command: "openProject", start: 1000, ms: 150 },
    { name: "formwerk-profile:set-scene-plan", start: 1160, ms: 60 },
  ],
};

const SHOWN_3D = {
  shownAt: 5100,
  quietAt: 5100,
  measures: [{ name: "formwerk-profile:set-scene-3d", start: 5000, ms: 70 }],
};

function run(changes: Partial<MeasuredRun> = {}): MeasuredRun {
  return {
    project: "1000",
    build: "Debug",
    log: `${OPEN_LINE}\n${FOLLOW_LINE}\n`,
    phases: { open: OPENED, model: SHOWN_3D },
    failure: null,
    ...changes,
  };
}

/** Die Zellen der Zeile, deren Beschriftung mit `label` beginnt, ohne die Beschriftung. */
function cells(table: string, label: string): string[] {
  const line = table.split("\n").find((candidate) => candidate.startsWith(`| ${label}`));
  if (line === undefined) {
    throw new Error(`keine Zeile „${label}“ in\n${table}`);
  }
  return line.split("|").slice(2, -1).map((cell) => cell.trim());
}

test("the lines of the core and the measures of the webview become the stages", () => {
  const table = measurementTable([run()]);

  expect(table).toContain("### 1000");
  expect(cells(table, "Stufe")).toEqual(["Debug"]);
  expect(cells(table, "Ergebnis")).toEqual(["1 von 1 ganz gemessen"]);
  expect(cells(table, "t1 Laden")).toEqual(["10 ms · 3×"]);
  expect(cells(table, "t1 Prüfen")).toEqual(["20 ms · 3×"]);
  expect(cells(table, "t2")).toEqual(["15 ms · 6×"]);
  expect(cells(table, "t3")).toEqual(["30 ms · 403×"]);
  expect(cells(table, "t4")).toEqual(["20 ms · 1×"]);
  expect(cells(table, "Übriges im Backend")).toEqual(["5,0 ms"]);
  expect(cells(table, "t5 + t6")).toEqual(["50 ms"]);
  expect(cells(table, "davon t5 JSON serialisieren")).toEqual(["8,0 ms · 1×"]);
  expect(cells(table, "t7")).toEqual(["70 ms · 1×"]);
  expect(cells(table, "t8")).toEqual(["60 ms · 1×"]);
  // Vom Ende des Empfangs (1150) bis zum Bild (1260), ohne setScene (60).
  expect(cells(table, "t9")).toEqual(["50 ms"]);
  expect(cells(table, "Gesamt")).toEqual(["260 ms"]);
  expect(cells(table, "Folgeaufrufe")).toEqual(["40 ms · 1×"]);
  expect(cells(table, "Größe der Antwort")).toEqual(["2,5 MB"]);
});

test("other lines of the log do not matter", () => {
  const log = [
    "[1229/101500.123:ERROR:gpu] formwerk",
    "formwerk-profile kein JSON",
    "formwerk-profile null",
    'formwerk-profile {"measure":"formwerk-profile:set-scene-3d","ms":1}',
    `${OPEN_LINE}\r`,
    FOLLOW_LINE,
    "",
  ].join("\n");

  expect(measurementTable([run({ log })])).toBe(measurementTable([run()]));
  expect(cells(measurementTable([run({ log })]), "t1 Laden")).toEqual(["10 ms · 3×"]);
});

test("a missing stage shows as missing, not as 0", () => {
  const log = OPEN_LINE.replace('{"stage":"derive","count":6,"ms":15.0},', "");
  const table = measurementTable([run({ log, phases: { open: OPENED } })]);

  expect(cells(table, "t2")).toEqual(["fehlt"]);
  expect(cells(table, "Übriges im Backend")).toEqual(["fehlt"]);
  expect(cells(table, "t7")).toEqual(["fehlt"]);
  expect(cells(table, "t1 Laden")).toEqual(["10 ms · 3×"]);
});

test("without the line of the core, transfer and parsing cannot be told apart from its work", () => {
  const table = measurementTable([run({ log: "" })]);

  expect(cells(table, "t5 + t6")).toEqual(["fehlt"]);
  expect(cells(table, "Folgeaufrufe")).toEqual(["fehlt"]);
  expect(cells(table, "t8")).toEqual(["60 ms · 1×"]);
});

test("a stage that ran without work is 0, not missing", () => {
  const log = OPEN_LINE.replace('"count":403,"ms":30.0', '"count":0,"ms":0.0');

  expect(cells(measurementTable([run({ log })]), "t3")).toEqual(["0 ms · 0×"]);
});

test("several runs give the median and the range, each build its column", () => {
  const loading = (ms: string) => OPEN_LINE.replace('"count":3,"ms":10.0', `"count":3,"ms":${ms}`);
  const table = measurementTable([
    run({ log: loading("1500") }),
    run({ log: loading("900") }),
    run({ log: loading("12000") }),
    run({ build: "Release" }),
  ]);

  expect(cells(table, "Stufe")).toEqual(["Debug", "Release"]);
  expect(cells(table, "t1 Laden")).toEqual(["1,5 s (900 ms – 12,0 s) · 3×", "10 ms · 3×"]);
});

test("a run that was stopped is a result with its reason", () => {
  const failure = "Zeitlimit von 600 s beim Öffnen";
  const table = measurementTable([run(), run({ log: "", phases: {}, failure })]);

  expect(cells(table, "Ergebnis")).toEqual([`1 von 2 ganz gemessen; 1× ${failure}`]);
  expect(cells(table, "t1 Laden")).toEqual(["10 ms · 3× · 1 von 2 Läufen"]);

  const none = measurementTable([run({ log: "", phases: {}, failure })]);
  expect(cells(none, "Ergebnis")).toEqual([`0 von 1 ganz gemessen; 1× ${failure}`]);
  expect(cells(none, "**Öffnen** (alle Stufen)")).toEqual(["fehlt"]);
  expect(cells(none, "**Wand anlegen** (alle Stufen)")).toEqual(["fehlt"]);
});

test("a long error of WebDriver is cut to its kind and what the script was doing", () => {
  const failure =
    'WebDriverError: element click intercepted: Element <button id="a|b">...</button> is not clickable\n' +
    '  (Session info: MicrosoftEdge=159) when running "element/f.1/click" with method "POST" beim Öffnen des Tabs 3D';

  expect(cells(measurementTable([run({ failure })]), "Ergebnis")).toEqual([
    "0 von 1 ganz gemessen; 1× WebDriver: element click intercepted beim Öffnen des Tabs 3D",
  ]);
  const long = cells(measurementTable([run({ failure: `Meldung der App: ${"a".repeat(500)}` })]), "Ergebnis");
  expect(long[0]!.length).toBeLessThan(200);
});

test("what the script did besides is named, without it there is no row", () => {
  const notes = ["Dialog „Frage“ geschlossen"];
  const table = measurementTable([run({ notes }), run({ notes }), run({ build: "Release" })]);

  expect(cells(table, "Hinweis")).toEqual(["2× Dialog „Frage“ geschlossen", "–"]);
  expect(measurementTable([run()])).not.toContain("Hinweis");
});

test("the change has its own rows, from the line of its command", () => {
  const change =
    'formwerk-profile {"action":"create_wall","ms":70.0,"stages":[],"answerBytes":3000}';
  const changed = {
    shownAt: 9100,
    quietAt: 9200,
    measures: [
      { name: "formwerk-profile:receive-state", command: "createWall", start: 9000, ms: 80 },
      { name: "formwerk-profile:set-scene-plan", start: 9080, ms: 15 },
    ],
  };
  const table = measurementTable([
    run({
      log: `${OPEN_LINE}\n${FOLLOW_LINE}\n${change}\n${FOLLOW_LINE}\n${FOLLOW_LINE}\n`,
      phases: { open: OPENED, model: SHOWN_3D, change: changed },
    }),
  ]);
  const [opening, changing] = table.split("| **Wand anlegen**");

  expect(cells(opening!, "Folgeaufrufe")).toEqual(["40 ms · 1×"]);
  expect(cells(changing!, "Backend gesamt")).toEqual(["70 ms"]);
  expect(cells(changing!, "Gesamt")).toEqual(["100 ms"]);
  expect(cells(changing!, "Folgeaufrufe")).toEqual(["80 ms · 2×"]);
});

/**
 * Eine Verschiebung: `move_objects` mit `ms` im Kern, gesendet bei `start`, gelesen 30 ms nach
 * dem Kern, gezeichnet `drawn` ms nach dem Senden.
 */
function move(start: number, ms: number, drawn: number) {
  return {
    shownAt: start + drawn + 1,
    quietAt: start + drawn + 500,
    measures: [
      { name: "formwerk-profile:receive-state", command: "moveObjects", start, ms: ms + 30 },
      { name: "formwerk-profile:set-scene-plan", start: start + ms + 40, ms: 10 },
      { name: "formwerk-profile:command-to-frame", command: "moveObjects", start, ms: drawn },
    ],
  };
}

const moveLine = (ms: number, bytes: number) =>
  `formwerk-profile {"action":"move_objects","ms":${ms},"stages":[],"answerBytes":${bytes}}`;
const UNDO_LINE = 'formwerk-profile {"action":"undo","ms":900.0,"stages":[],"answerBytes":9}';
const MESHES_LINE = 'formwerk-profile {"action":"meshes","ms":5.0,"stages":[],"answerBytes":4000}';

test("each move is measured from its command to the frame, as mean and range over all of them", () => {
  const log = [
    OPEN_LINE,
    moveLine(100, 2_000_000),
    FOLLOW_LINE,
    UNDO_LINE,
    FOLLOW_LINE,
    moveLine(200, 2_000_000),
    FOLLOW_LINE,
    MESHES_LINE,
    UNDO_LINE,
  ].join("\n");
  const moves = [move(1000, 100, 200), move(5000, 200, 500)];
  const table = measurementTable([run({ log, phases: { open: OPENED, moves } })]);
  const [, moving] = table.split("| **Wand verschieben**");

  // Mittel, nicht Median, über alle Verschiebungen.
  expect(cells(moving!, "Senden bis gezeichnet")).toEqual(["350 ms (200 ms – 500 ms) · 2 Verschiebungen"]);
  expect(cells(moving!, "Backend gesamt")).toEqual(["150 ms (100 ms – 200 ms) · 2 Verschiebungen"]);
  expect(cells(moving!, "t5 + t6")).toEqual(["30 ms (30 ms – 30 ms) · 2 Verschiebungen"]);
  expect(cells(moving!, "t8")).toEqual(["10 ms (10 ms – 10 ms) · 1× · 2 Verschiebungen"]);
  // Was nach dem Rückgängig kommt, gehört nicht dazu.
  expect(cells(moving!, "Folgeaufrufe im Backend danach")).toEqual([
    "43 ms (40 ms – 45 ms) · 1/2× · 2 Verschiebungen",
  ]);
  expect(cells(moving!, "Größe der Antwort (Zustand)")).toEqual([
    "2,0 MB (2,0 MB – 2,0 MB) · 2 Verschiebungen",
  ]);
  expect(cells(moving!, "Größe der Antworten von `meshes()`")).toEqual([
    "4,0 kB (4,0 kB – 4,0 kB) · 1× · 1 Verschiebungen",
  ]);
});

test("without `meshes` its size is missing, and without moves the whole part", () => {
  const log = [OPEN_LINE, moveLine(100, 3000), FOLLOW_LINE].join("\n");
  const table = measurementTable([run({ log, phases: { open: OPENED, moves: [move(1000, 100, 200)] } })]);

  expect(cells(table, "Größe der Antworten von `meshes()`")).toEqual(["fehlt"]);
  expect(cells(measurementTable([run()]), "**Wand verschieben** (alle Stufen)")).toEqual(["fehlt"]);
});

test("moves and their Rückgängig do not count to the follow-ups of drawing the wall", () => {
  const change = 'formwerk-profile {"action":"create_wall","ms":70.0,"stages":[],"answerBytes":3000}';
  const log = [OPEN_LINE, change, FOLLOW_LINE, UNDO_LINE, moveLine(100, 3000), FOLLOW_LINE].join("\n");
  const changed = { shownAt: 9100, quietAt: 9200, measures: [] };
  const table = measurementTable([run({ log, phases: { open: OPENED, change: changed } })]);
  const [, changing] = table.split("| **Wand anlegen**");

  expect(cells(changing!, "Folgeaufrufe")).toEqual(["40 ms · 1×"]);
});
