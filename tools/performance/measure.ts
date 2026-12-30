/**
 * Measures how long the desktop app takes to open a project, to draw a wall in it (#493) and to
 * move one until it is drawn again (#616),
 * per project and build, and writes the table of the stages t1–t9 in Markdown. The call is
 * described in app/README.md, „Zeiten messen mit dem Mess-Skript“.
 *
 * Each run has a fresh copy of the project, fresh user-local data and a fresh WebView2 folder
 * in a temporary folder; the source is only read, and its files are compared by their hash
 * before and after. Every process of a run is ended with it, no other one is touched.
 */

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  closeSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { arch, cpus, release, tmpdir, totalmem, version } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import type { PhaseName, SessionInput, SessionMessage } from "./session.ts";
import { measurementTable, MOVES, type MeasuredPhase, type MeasuredRun } from "./table.ts";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const SESSION = fileURLToPath(new URL("session.ts", import.meta.url));

/** The variable with the folder of `Test-8`, which is not in the repository. */
const TEST_8_VARIABLE = "FORMWERK_MEASURE_TEST_8";
/** The variable with the folder that holds the generated projects `1000`, `2500`, `5000`. */
const GENERATED_VARIABLE = "FORMWERK_MEASURE_GENERATED";

const BUILDS = {
  debug: { label: "Debug", program: "target/debug/formwerk-desktop.exe" },
  release: {
    label: "Release mit `debug-assertions`¹",
    program: "target/messung/release/formwerk-desktop.exe",
  },
} as const;
type BuildName = keyof typeof BUILDS;

const DOING: Record<PhaseName | "start", string> = {
  start: "beim Start der App",
  open: "beim Öffnen",
  model: "beim Öffnen des Tabs 3D",
  change: "beim Anlegen der Wand",
  move: "beim Verschieben der Wand",
};

/** How long a session may take to close the app after its last phase. */
const CLOSE_LIMIT_MS = 30_000;

const { values: options } = parseArgs({
  options: {
    projects: { type: "string", default: "Test-8,1000,2500,5000" },
    builds: { type: "string", default: "debug,release" },
    repeat: { type: "string", default: "3" },
    limit: { type: "string", default: "600" },
    "open-only": { type: "boolean", default: false },
    out: { type: "string" },
    combine: { type: "string" },
  },
});

/** A running process; its creation time tells it from a later one with the same ID. */
interface ProcessEntry {
  readonly id: number;
  readonly parent: number;
  readonly created: number;
  readonly name: string;
}

/** The processes of the run going on, for the end of the script by Ctrl+C. */
let running: ProcessTree | undefined;

/** The processes a run started, as far as they were seen. */
class ProcessTree {
  readonly #root: number;
  readonly #seen = new Map<number, ProcessEntry>();

  constructor(root: number) {
    this.#root = root;
  }

  /** Looks for new descendants; those stay known when their parent ends. */
  update(): ProcessEntry[] {
    const all = processes();
    const alive = new Map(all.map((entry) => [entry.id, entry]));
    for (const [id, { created }] of this.#seen) {
      if (alive.get(id)?.created !== created) {
        this.#seen.delete(id);
      }
    }
    const root = alive.get(this.#root);
    if (root !== undefined && root.parent === process.pid) {
      this.#seen.set(root.id, root);
    }
    for (let found = true; found; ) {
      found = false;
      for (const entry of all) {
        const parent = this.#seen.get(entry.parent);
        // An older process only has the ID of an ended parent that was given again.
        if (parent !== undefined && entry.created >= parent.created && !this.#seen.has(entry.id)) {
          this.#seen.set(entry.id, entry);
          found = true;
        }
      }
    }
    return [...this.#seen.values()];
  }

  /** Ends what is left of the run and says what it was. */
  end(): string[] {
    const left = this.update();
    for (const { id } of left) {
      spawnSync("taskkill", ["/F", "/PID", String(id)], { stdio: "ignore" });
    }
    return left.map(({ name }) => name);
  }
}

function processes(): ProcessEntry[] {
  const query =
    "Get-CimInstance Win32_Process | ForEach-Object { " +
    "'{0} {1} {2} {3}' -f $_.ProcessId, $_.ParentProcessId, $_.CreationDate.Ticks, $_.Name }";
  const result = spawnSync("powershell", ["-NoProfile", "-NonInteractive", "-Command", query], {
    encoding: "utf8",
  });
  if (result.status !== 0) {
    throw new Error(`Die Prozesse lassen sich nicht auflisten: ${result.stderr}`);
  }
  return result.stdout.split(/\r?\n/).flatMap((line) => {
    const match = /^(\d+) (\d+) (\d+) (.+)$/.exec(line);
    return match === null
      ? []
      : [{ id: Number(match[1]), parent: Number(match[2]), created: Number(match[3]), name: match[4]! }];
  });
}

/** Runs the app once with a copy of `source` and returns what it left. */
async function measureOnce(
  project: string,
  source: string,
  build: BuildName,
  limitMs: number,
  logFile: string,
): Promise<{ run: MeasuredRun; timedOut: boolean }> {
  const temporary = mkdtempSync(path.join(tmpdir(), "formwerk-messung-"));
  const input: SessionInput = {
    projectFolder: path.join(temporary, project),
    userDataFolder: path.join(temporary, "user-data"),
    webviewDataFolder: path.join(temporary, "webview"),
    openOnly: options["open-only"],
  };
  copyProject(source, input.projectFolder, temporary);

  const phases: Partial<Record<Exclude<PhaseName, "move">, MeasuredPhase>> = {};
  const moves: MeasuredPhase[] = [];
  let doing: PhaseName | "start" = "start";
  let failure: string | null = null;
  const notes: string[] = [];

  const errors = openSync(logFile, "w");
  const output = openSync(`${logFile}.out`, "w");
  const child = spawn(process.execPath, ["--no-warnings", SESSION, JSON.stringify(input)], {
    env: {
      ...process.env,
      FORMWERK_PROFILE: "1",
      FORMWERK_E2E_APP: path.join(REPOSITORY, BUILDS[build].program),
    },
    stdio: ["ignore", output, errors, "ipc"],
  });
  const tree = new ProcessTree(child.pid!);
  running = tree;
  child.on("message", (message: SessionMessage) => {
    if (message.kind === "started") {
      tree.update();
      child.send("go");
    } else if (message.kind === "begins") {
      doing = message.phase;
    } else if (message.kind === "measured") {
      if (message.phase === "move") {
        moves[message.move!] = message.result;
      } else {
        phases[message.phase] = message.result;
      }
    } else if (message.kind === "note") {
      notes.push(message.text);
      console.log(`  ${message.text}`);
    } else {
      failure ??= `${message.reason} ${DOING[doing]}`;
    }
  });
  const ended = new Promise<number | null>((resolve) => {
    child.once("exit", (code) => resolve(code));
    child.once("error", () => resolve(null));
  });
  const done = await within(ended, limitMs);
  if (done === undefined) {
    const last = options["open-only"] ? phases.model : moves[MOVES - 1];
    if (last === undefined || last.quietAt === null) {
      // Assigned in the listener above, which the narrowing of the type does not see.
      const phase = doing as PhaseName | "start";
      const current = phase === "move" ? moves.at(-1) : phase === "start" ? undefined : phases[phase];
      const shown = current !== undefined && current.shownAt !== null;
      failure ??= `Zeitlimit von ${limitMs / 1000} s ${shown ? "in den Folgeaufrufen " : ""}${DOING[doing]}`;
    }
  } else if (done !== 0) {
    failure ??= `Der Lauf endete mit Code ${done} ${DOING[doing]}`;
  }
  // Closing the app also ends the processes of its WebView2, a moment later.
  if (done !== undefined) {
    await new Promise((resolve) => setTimeout(resolve, 2_000));
  }
  const left = tree.end();
  if (left.length > 0) {
    console.log(`  beendet: ${left.join(", ")}`);
  }
  await within(ended, CLOSE_LIMIT_MS);
  running = undefined;
  closeSync(errors);
  closeSync(output);
  rmSync(temporary, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  const run = {
    project: label(project),
    build: BUILDS[build].label,
    log: readFileSync(logFile, "utf8"),
    phases: { ...phases, ...(moves.length > 0 ? { moves } : {}) },
    failure,
    notes,
  };
  return { run, timedOut: done === undefined && failure !== null };
}

/** `promise`, or `undefined` after `limitMs`. */
async function within<T>(promise: Promise<T>, limitMs: number): Promise<T | undefined> {
  let timer: NodeJS.Timeout | undefined;
  const limit = new Promise<undefined>((resolve) => {
    timer = setTimeout(() => resolve(undefined), limitMs);
  });
  try {
    return await Promise.race([promise, limit]);
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Copies the project `source` to `target`. A project without a repository gets one with a
 * commit, so that not every component is a Working Change; one with a repository loses its
 * remotes in the copy, so that no run can reach GitHub.
 */
function copyProject(source: string, target: string, temporary: string): void {
  cpSync(source, target, { recursive: true, preserveTimestamps: true });
  const configuration = path.join(temporary, "gitconfig");
  writeFileSync(configuration, "");
  const git = (...args: string[]) => {
    const result = spawnSync("git", ["-C", target, ...args], {
      encoding: "utf8",
      env: { ...process.env, GIT_CONFIG_GLOBAL: configuration, GIT_CONFIG_NOSYSTEM: "1" },
    });
    if (result.status !== 0) {
      throw new Error(`git ${args.join(" ")}: ${result.stderr}`);
    }
    return result.stdout;
  };
  const repository = path.join(target, ".git");
  if (!existsSync(repository)) {
    git("init", "--quiet", "--initial-branch=main");
    git("config", "user.name", "Formwerk Messung");
    git("config", "user.email", "messung@formwerk.invalid");
    git("add", "--all");
    git("commit", "--quiet", "--message", "Ausgangsstand der Messung");
  } else if (lstatSync(repository).isDirectory()) {
    for (const remote of git("remote").split(/\r?\n/).filter(Boolean)) {
      git("remote", "remove", remote);
    }
  } else {
    // The .git file of a worktree leads back to the repository of the source.
    throw new Error(`${source} ist ein Worktree; gemessen wird nur ein eigenes Repository.`);
  }
}

/** The hash of all files in `folder`, by their paths and contents, with .git. */
function folderHash(folder: string): string {
  const hash = createHash("sha256");
  const files = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => !entry.isDirectory())
    .map((entry) => path.join(entry.parentPath, entry.name))
    .sort();
  for (const file of files) {
    const contents = createHash("sha256").update(readFileSync(file)).digest("hex");
    hash.update(`${path.relative(folder, file)}\0${contents}\n`);
  }
  return `${files.length} Dateien, sha256 ${hash.digest("hex")}`;
}

/** The folder of the project `name`, from the variables. */
function sourceOf(name: string): string {
  const variable = name === "Test-8" ? TEST_8_VARIABLE : GENERATED_VARIABLE;
  const value = process.env[variable];
  if (value === undefined || value === "") {
    throw new Error(`${variable} fehlt (Ordner für ${name}).`);
  }
  const folder = name === "Test-8" ? value : path.join(value, name);
  if (!existsSync(path.join(folder, "project.json"))) {
    throw new Error(`${folder} ist kein Projekt (${variable}).`);
  }
  return folder;
}

function label(project: string): string {
  return /^\d+$/.test(project) ? `${project} Elemente (erzeugt)` : `\`${project}\``;
}

/** The machine, the builds and the commit, to stand above the tables. */
function circumstances(builds: readonly BuildName[], repeat: number, limitMs: number): string {
  const git = (...args: string[]) =>
    spawnSync("git", ["-C", REPOSITORY, ...args], { encoding: "utf8" }).stdout.trim();
  const changed = git("status", "--porcelain") === "" ? "" : " mit nicht eingecheckten Änderungen";
  const [cpu] = cpus();
  const built = builds.map(
    (build) =>
      `${build} vom ${statSync(path.join(REPOSITORY, BUILDS[build].program)).mtime.toLocaleString("de-CH")}`,
  );
  return [
    `- **Gemessen:** ${new Date().toLocaleString("de-CH")}, bis zu ${repeat} Läufe (Median, in Klammern die Spanne; nach einem Zeitlimit keine Wiederholung), Zeitlimit ${limitMs / 1000} s je Lauf${options["open-only"] ? ", nur Öffnen (*Wand anlegen* und *Wand verschieben* nicht gemessen)" : ""}`,
    `- **Rechner:** ${cpu?.model.trim()}, ${cpus().length} Threads, ${Math.round(totalmem() / 2 ** 30)} GB RAM, ${version()} (${release()}, ${arch()})`,
    `- **Commit:** ${git("rev-parse", "--short=8", "HEAD")}${changed}; Programme: ${built.join(", ")}`,
  ].join("\n");
}

const NOTES = `¹ Wie ausgeliefert optimiert; nur das Crate \`formwerk-desktop\` hat \`debug-assertions\`, damit es die Test-Variablen liest (\`overflow-checks\` aus).

- „fehlt“: Der Lauf hat dafür keinen Wert hinterlassen. „n×“: so oft lief die Stufe.
- t5 + t6: Zeit vom Aufruf bis zur gelesenen Antwort ohne *Backend gesamt*. Darin stecken das Serialisieren der Antwort (eigene Zeile *davon t5*), die Übertragung, das Parsen und eine Wartezeit in der Schlange des Backends; außer dem Serialisieren sind sie nicht trennbar.
- t7 läuft beim Öffnen nicht, sondern erst, wenn der Tab *3D* gezeigt wird; er zählt nicht zu *Gesamt*.
- *Wand verschieben*: je Lauf ${MOVES} Verschiebungen derselben Wand um 0,1 m quer zu ihrer Achse, jede danach mit *Rückgängig* zurück (nicht gemessen); Mittel und Spanne über alle. *Senden bis gezeichnet* ist die Zeit vom Senden des Commands bis zum Animation Frame nach dem, der die neue Szene gerendert hat. \`meshes()\` fehlt, solange es den Command nicht gibt.
- t9: vom Ende des Parsens bis nach dem ersten Bild mit dem Grundriss, ohne \`setScene\`; das Zeichnen auf der GPU danach ist nicht enthalten.
- *Folgeaufrufe*: was die Oberfläche danach vom Backend verlangt (z. B. Working Changes); beim Öffnen bis zum Anlegen der Wand.
- **Vergleich mit „Vor M26“** (performance.md, Abschnitt 12): Damals serialisierte das Profil die Antwort zusätzlich zu Tauri, seit #501 serialisiert die App sie nur einmal. *t5 + t6* enthält damals wie heute ein Serialisieren und ist vergleichbar, ebenso die übrigen Zeilen, bis auf zwei: *Gesamt vom Aufruf bis zum Bild* enthielt damals auch die *JSON-Messung des Profils* (für den Vergleich dort abziehen), und diese Zeile gibt es nicht mehr; *davon t5* ist heute ein Teil von *t5 + t6*, damals kam sie dazu.`;

async function main(): Promise<void> {
  if (options.combine !== undefined) {
    // One table of several measurements, e.g. of builds measured one after the other. The
    // rows t5 + t6 and Gesamt hold for runs since #501 only, see NOTES.
    const runs = options.combine
      .split(",")
      .flatMap((folder) => JSON.parse(readFileSync(path.join(folder, "laeufe.json"), "utf8")) as MeasuredRun[]);
    console.log(`${measurementTable(runs)}\n\n${NOTES}`);
    return;
  }
  const projects = options.projects.split(",");
  const builds = options.builds.split(",").map((name) => {
    if (!(name in BUILDS)) {
      throw new Error(`Unbekannter Build ${name}; es gibt ${Object.keys(BUILDS).join(", ")}.`);
    }
    return name as BuildName;
  });
  const repeat = positive("repeat", options.repeat);
  const limitMs = positive("limit", options.limit) * 1000;
  const sources = projects.map((project) => ({ project, source: sourceOf(project) }));
  for (const build of builds) {
    if (!existsSync(path.join(REPOSITORY, BUILDS[build].program))) {
      throw new Error(`${BUILDS[build].program} fehlt; siehe app/README.md.`);
    }
  }
  const out = options.out ?? mkdtempSync(path.join(tmpdir(), "formwerk-messwerte-"));
  mkdirSync(out, { recursive: true });
  const relative = path.relative(REPOSITORY, path.resolve(out));
  if (!relative.startsWith("..") && !path.isAbsolute(relative)) {
    throw new Error("Die Roh-Logs gehören nicht ins Repo: --out auf einen Ordner außerhalb setzen.");
  }

  const above = circumstances(builds, repeat, limitMs);
  const runs: MeasuredRun[] = [];
  const changed: string[] = [];
  for (const { project, source } of sources) {
    const before = folderHash(source);
    console.log(`${project}: Quelle vorher ${before}`);
    for (const build of builds) {
      for (let index = 1; index <= repeat; index += 1) {
        const start = Date.now();
        const logFile = path.join(out, `${project}-${build}-${index}.log`);
        const { run, timedOut } = await measureOnce(project, source, build, limitMs, logFile);
        runs.push(run);
        const seconds = Math.round((Date.now() - start) / 1000);
        console.log(`  ${build} ${index}/${repeat}: ${run.failure ?? "gemessen"} (${seconds} s)`);
        // After every run, so that an interrupted measurement keeps what it has.
        writeFileSync(path.join(out, "laeufe.json"), JSON.stringify(runs, null, 1));
        writeFileSync(
          path.join(out, "tabelle.md"),
          `${above}\n\n${measurementTable(runs)}\n\n${NOTES}\n`,
        );
        if (timedOut) {
          // The next run would only take as long again.
          break;
        }
      }
    }
    const after = folderHash(source);
    console.log(`${project}: Quelle nachher ${after}`);
    if (after !== before) {
      changed.push(project);
    }
  }
  console.log(`\n${readFileSync(path.join(out, "tabelle.md"), "utf8")}\nRoh-Logs: ${out}`);
  if (changed.length > 0) {
    throw new Error(`Die Quelle hat sich verändert: ${changed.join(", ")}`);
  }
}

function positive(name: string, value: string): number {
  const number = Number(value);
  if (!Number.isInteger(number) || number < 1) {
    throw new Error(`--${name} ist keine ganze Zahl ab 1: ${value}`);
  }
  return number;
}

process.once("SIGINT", () => {
  running?.end();
  process.exit(130);
});

try {
  await main();
} catch (error) {
  running?.end();
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
}
