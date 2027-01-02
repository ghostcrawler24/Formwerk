import { expect, test } from "vitest";

import type {
  AllStoreysScene,
  CadAttributeList,
  ChangeResult,
  CommentThread,
  CompareModelScene,
  ComponentEntry,
  CompareScene,
  Note,
  ObjectParameter,
  ErrorMessage,
  HistoryCommit,
  MergeModelScene,
  MergeScene,
  MergeScenes,
  ModelBranch,
  ParameterDefinition,
  ProjectState,
  SavedViewSetting,
  PullOutcome,
  Result,
  SceneOpening,
  SceneSlab,
  SceneStair,
  SceneWall,
  StoreyScene,
} from "../src/backend/BackendClient";
import { MockBackendClient } from "../src/backend/MockBackendClient";
import { newProject } from "../src/backend/mock/Scene";
import type { MockListedComponent } from "../src/backend/mock/Undrawn";

/*
 * Paritäts-Seam (ADR 0001): Tests an Seam B (`crates/application-orchestrator/tests/parity.rs`)
 * spielen Aufrufe von `BackendClient` in einem neuen Projekt und halten die Antworten als
 * Golden Files in `tests/parity/` fest. Dieser Test spielt dieselben Aufrufe gegen den Mock und
 * vergleicht, was beide gleich antworten müssen: Status, Meldung, Hinweis, Bericht, Change
 * Entries und vom Projektzustand Geschosse, Views, Meldungen, Undo Steps und je Szene die Wände, die
 * Decken und Öffnungen (wo es welche gibt) und die Umrisse des Grundrisses. Meshes bleiben draußen (die Fake-Engine an Seam B baut keine echte
 * Geometrie), ebenso der Projektordner; Werte, die TypeScript als optional nimmt, fehlen, wenn
 * sie der Standard sind. Zahlen gelten auf acht Nachkommastellen als gleich (Kern und Mock
 * runden Koordinaten auf 1e-9 m, aber an verschiedenen Stellen). Neu schreiben: `app/README.md`.
 */

/** A Golden File: the calls after creating a project in `folder`, with the core's answers. */
interface GoldenFile {
  about: string;
  folder: string;
  /** Freiformen the project holds from the start (#642), which no call creates. */
  components?: MockListedComponent[];
  start: unknown;
  steps: GoldenStep[];
}

interface GoldenStep {
  call: string;
  args: unknown[];
  answer: unknown;
}

const GOLDEN_FILES = import.meta.glob<GoldenFile>("./parity/*.json", {
  eager: true,
  import: "default",
});

/**
 * A method of the mock the Golden Files call, with any arguments; „Kopieren“ answers `null`,
 * `modelCommit` and `workingChanges` with their own data (#357), the Model Branches with
 * theirs and `switchBranch` with a project state (#360); `deleteBranch` answers with the Model
 * Branches, `unmergedCommits` with a number (#361), the merge with its state, finishing it with
 * a project state (#363).
 */
type Played = (...args: unknown[]) => Promise<Result<unknown, ErrorMessage>>;

/**
 * What `backend`, a mock without any project, answers to the calls of `golden` after creating
 * the project, in the view of the Golden Files.
 */
async function played(golden: GoldenFile, backend: MockBackendClient): Promise<GoldenFile> {
  const folder = `/parity/${golden.folder}`;
  const start = answerView(
    await (golden.components === undefined
      ? backend.createProject(folder)
      : backend.openProject(folder)),
    stateView,
  );
  const steps: GoldenStep[] = [];
  for (const { call, args } of golden.steps) {
    const called = (backend as unknown as Record<string, Played>)[call].bind(backend);
    // Aborting a merge (#363) answers nothing, the core's command `null`.
    const method: Played =
      call === "mergeAbort"
        ? async (...args) => {
            await called(...args);
            return { status: "ok", data: null };
          }
        : called;
    // „Kopieren“ (#325) answers without a change; a Model Commit by whether it was made, as
    // its ID differs, and the Working Changes as they are (#357); the Model Branches without
    // the IDs of their commits, switching with the state of the project (#360); the merge as
    // it is, finishing it with the state of the project (#363), its floor plans by their marks
    // (#368), its 3D views likewise (#379); the Comment Threads without the keys and times of
    // their entries (#383), in the merge too (#395); the floor plan of a view on a branch as a
    // project state holds it (#385); the Compare Mode without the ID of its commit (#386); the
    // calls to the Remote with the Model Branches, the Remote as it is (#405), Pull with what
    // it did in the view of its answer (#406).
    const view = (data: unknown) =>
      call === "modelCommit"
        ? null
        : call === "componentList"
          ? freeformsView(data as ComponentEntry[])
        : call === "selectByCriteria"
          ? [...(data as string[])].sort()
        : call === "notes"
          ? notesView(data as Note[])
          : call === "commentThreads" || call === "branchCommentThreads"
          ? commentThreadsView(data as CommentThread[])
          : call === "branchModelScene"
            ? branchModelSceneView(data as AllStoreysScene)
          : call === "openingDetails"
            ? data
          : call === "objectParameters"
            ? (args[0] as string[]).every((id) => id.startsWith("part-"))
              ? data
              : surfacesView(data as ObjectParameter[])
          : call === "branchParameterList"
            ? branchParameterListView(data as ParameterDefinition[])
          : call === "branchCadAttributes"
            ? branchCadAttributesView(data as CadAttributeList[])
          : call === "branches" ||
              call === "createBranch" ||
              call === "deleteBranch" ||
              call === "setBranchCode" ||
              REMOTE_CALLS.includes(call)
            ? branchesView(data as ModelBranch[])
            : call === "pullRemote"
              ? pullView(data as PullOutcome)
            : call === "history"
              ? historyView(data as HistoryCommit[])
              : call === "changeSavedView" && changesLooks(args[1] as SavedViewSetting[])
                ? looksView(data as ProjectState)
              : call === "switchBranch" || call === "mergeFinish" || call === "changeSavedView" || call === "resetSavedView" || call === "openSavedView" || call === "closeSavedView"
                ? stateView(data as ProjectState)
                : call === "branchScene"
                  ? sceneView(data as StoreyScene)
                  : call === "compareScene"
                    ? compareSceneView(data as CompareScene)
                    : call === "compareModelScene"
                      ? compareSceneView(data as CompareModelScene)
                    : call === "mergeScene"
                      ? mergeScenesView(data as MergeScenes)
                      : call === "mergeModelScene"
                        ? mergeModelSceneView(data as MergeModelScene | null)
                        : call.startsWith("merge")
                          ? withoutEntryKeys(data)
                          : call === "workingChanges" ||
                              call === "unmergedCommits" ||
                              call === "suggestBranchCode" ||
                              call === "checkBranchCode" ||
                              call === "remote" ||
                              data === null
                            ? data
                            : changeView(data as ChangeResult);
    steps.push({ call, args, answer: answerView(await method(...args), view) });
  }
  return { ...golden, start, steps };
}

/** A mock with one folder for the project of `golden`, empty but for its Freiformen (#642). */
function mockFor({ folder: name, components }: GoldenFile): MockBackendClient {
  const folder = `/parity/${name}`;
  return new MockBackendClient({
    folders: {
      [folder]:
        components === undefined
          ? { files: [] }
          : { project: newProject(folder), components },
    },
  });
}

/**
 * `actual` answers like `golden`, step by step, but for the {@link KNOWN_DIFFERENCES}, which
 * are left out of both.
 */
function expectParity(actual: GoldenFile, golden: GoldenFile): void {
  const compared = (answer: unknown) => roundedTexts(KNOWN_DIFFERENCES.reduce(leftOut, answer));
  expect(compared(actual.start), "createProject").toEqual(
    withinTolerance(compared(golden.start)),
  );
  golden.steps.forEach((step, index) => {
    expect(compared(actual.steps[index].answer), `Schritt ${index + 1}: ${step.call}`).toEqual(
      withinTolerance(compared(step.answer)),
    );
  });
}

/**
 * Where the mock knowingly answers otherwise than the core, each with why; the comparison
 * leaves it out of both sides. A new entry belongs in the report of its ticket.
 */
const KNOWN_DIFFERENCES: readonly KnownDifference[] = [
  {
    name: "Umriss einer an ihren Enden verknüpften Wand",
    why:
      "Der Kern schneidet den Grundriss einer Wand an ihren Ecken und an den T-Anschlüssen " +
      "ihrer Enden zu (Gehrung, WallBody::joined); der Mock zeigt den Umriss ihres eigenen " +
      "Körpers (footprint). Die Wand, an deren Körper ein T anschließt, vergleicht der Test.",
    scene: (scene) => {
      const joined = new Set(
        scene.walls
          .filter(({ connections }) =>
            ["start", "end", "startOnBody", "endOnBody"].some(
              (key) => (connections[key] ?? []).length > 0,
            ),
          )
          .map(({ entityId }) => entityId),
      );
      return {
        ...scene,
        outlines: scene.outlines.filter(({ entityId }) => !joined.has(entityId)),
      };
    },
  },
  {
    name: "Umriss einer Bogenwand",
    why:
      "Der Kern teilt jede Längsseite in ihre eigenen Sehnen (Profile::polyline); der Mock " +
      "nimmt für beide Seiten die Stellen der äußeren (footprint), damit sein Mesh aus Vierecken " +
      "zwischen ihnen besteht. Die Achse der Bogenwand mit ihrem Winkel vergleicht der Test.",
    scene: (scene) => {
      const arcs = new Set(
        scene.walls.filter(({ arcAngle }) => arcAngle !== 0).map(({ entityId }) => entityId),
      );
      return { ...scene, outlines: scene.outlines.filter(({ entityId }) => !arcs.has(entityId)) };
    },
  },
  {
    name: "Decke über der Schnittebene",
    why:
      "Der Kern zeichnet eine Decke, die ganz über der Schnittebene des Grundrisses liegt, im " +
      "Grundriss nicht; der Mock zeichnet jede Decke als Ansicht (Scene.ts). Der Fall " +
      "tuer-decke-darueber (#448) braucht eine Decke über dem Raum; die Decken darunter " +
      "vergleicht der Test.",
    scene: (scene) => {
      const above = new Set(
        (scene.slabs ?? [])
          .filter(({ top, thickness }) => top - thickness > CUT_PLANE)
          .map(({ entityId }) => entityId),
      );
      return {
        ...scene,
        outlines: scene.outlines.filter(({ entityId }) => !above.has(entityId)),
      };
    },
  },
  // Differences no Golden File plays (#302): named so that none is silent, without `scene`.
  {
    name: "Knick der Laibung im Grundriss",
    why:
      "Der Kern knickt eine schräge Laibung an der Einbauposition, der Mitte des Rahmens aus " +
      "insetReference, insetOffset und Rahmentiefe über die Schichten der Wand " +
      "(OpeningParameters::inset_faces, #343); der Mock knickt in der Mitte der Wanddicke, weil " +
      "er die Schichten der Wand nicht kennt. Gleich, solange der Rahmen in der Wandmitte sitzt, " +
      "wie in den Goldens der Laibung.",
  },
  {
    name: "Tür mit Bezug Oberkante Decke nach einer Änderung der Decke",
    why:
      "Der Kern leitet die Unterkante einer Öffnung mit heightReference slabTop bei jeder " +
      "Änderung neu aus der Decke darunter ab (#348); der Mock rechnet sie nur, wenn die Öffnung " +
      "angelegt oder eingestellt wird, nicht wenn sich die Decke ändert, und ein Gefälle nur mit " +
      "dem ersten Pfeil einer Decke ohne Teilungslinien.",
  },
  {
    name: "Mengen der Fenster und Türen",
    why:
      "Der Kern gibt in der Bauteil-Liste je Fenster und Tür Mengen (Rohbaumaß, Glasfläche, " +
      "Rahmenanteil, Laibung, #349); der Mock gibt für Öffnungen keine `quantities`. Die " +
      "Bauteil-Liste ist nicht Teil der Parität, die Mengen prüft Seam A " +
      "(project-kernel/tests/opening_quantities.rs).",
  },
  {
    name: "Volumen der Treppe in der Bauteil-Liste",
    why:
      "Der Kern addiert das Volumen der Teile einer Treppe (#605, #607); der Mock zerlegt sie " +
      "nicht und nähert es aus Trittstufen, Setzstufen, Podesten und Laufplatte oder Wangen an, " +
      "ohne Handlauf und Säule. Die übrigen Mengen rechnet er wie der Kern (#613). Die " +
      "Bauteil-Liste ist nicht Teil der Parität, die Mengen prüft Seam A " +
      "(project-kernel/tests/stair_module.rs).",
  },
  {
    name: "Decke und Treppe, die beide Seiten eines Merge ändern",
    why:
      "Der Kern merged jeden Record Feld für Feld (three_way.rs); der Mock tut das für Wände, " +
      "Öffnungen, Geschosse und CAD-Attribute, eine Decke und eine Treppe vergleicht er als " +
      "Ganzes und nimmt sie von einer Seite (Merge.ts). Kein Golden spielt einen solchen " +
      "Merge; den Merge je Feld prüft Seam A (project-kernel/tests/merge.rs).",
  },
  {
    name: "Umschlag-Streifen im Grundriss",
    why:
      "Der Kern zeigt den Streifen einer umgeschlagenen Schicht in der Laibung der anderen " +
      "Schichten als eigene Schnittfläche (#302); der Mock zeigt ihn nicht. Schnittflächen und " +
      "Linien vergleicht die Parität nicht, den Umriss der Wand ändert er nicht.",
  },
  {
    name: "Taschentür, die ihre Wand nur mit der Tasche berührt",
    why:
      "Der Kern zählt die Wandtasche einer Schiebetür in die Wand zur Tür: liegt die Öffnung " +
      "ganz neben der Wand, berührt die Tür sie mit der Tasche allein, ohne subblockDetached " +
      "(#443). Der Mock prüft das Berühren nur mit dem Rohbaumaß, weil detachedErrors die " +
      "Parameter der Tür nicht liest. Kein Golden spielt eine solche Tür.",
  },
];

/** A scene as the Golden Files hold it, for {@link KNOWN_DIFFERENCES}. */
interface SceneView {
  walls: {
    entityId: string;
    arcAngle: number;
    connections: Record<string, unknown[] | undefined>;
  }[];
  outlines: { entityId: string }[];
  openings?: { hostId: string }[];
  slabs?: { entityId: string; top: number; thickness: number }[];
}

/** The height of the cut plane of the plan above the Storey in core and mock (metres). */
const CUT_PLANE = 1.1;

/**
 * A difference of the mock to the core that the comparison leaves out of each scene; without
 * `scene` one that no Golden File plays, listed with why.
 */
interface KnownDifference {
  name: string;
  why: string;
  scene?: (scene: SceneView) => SceneView;
}

/** `answer` without the difference `difference` in any of its scenes. */
function leftOut(answer: unknown, difference: KnownDifference): unknown {
  if (Array.isArray(answer)) {
    return answer.map((entry) => leftOut(entry, difference));
  }
  if (answer === null || typeof answer !== "object") {
    return answer;
  }
  const value = Object.fromEntries(
    Object.entries(answer).map(([key, entry]) => [key, leftOut(entry, difference)]),
  );
  return "walls" in value && "outlines" in value && difference.scene !== undefined
    ? difference.scene(value as unknown as SceneView)
    : value;
}

for (const [path, golden] of Object.entries(GOLDEN_FILES)) {
  test(`the mock answers like the core: ${path.replace("./parity/", "")}`, async () => {
    expectParity(await played(golden, mockFor(golden)), golden);
  });
}

test("a mock that offsets a wall 1 cm too far does not answer like the core", async () => {
  class DeviatingMock extends MockBackendClient {
    override offsetWall(wallId: string, distance: number) {
      return super.offsetWall(wallId, distance + 0.01);
    }
  }
  const golden = GOLDEN_FILES["./parity/versetzen.json"];
  const backend = new DeviatingMock({
    folders: { [`/parity/${golden.folder}`]: { files: [] } },
  });

  const actual = await played(golden, backend);

  expect(() => expectParity(actual, golden)).toThrow(/Schritt \d+: offsetWall/);
});

/**
 * Where the Freiformen of the Bauteil-Liste are (#642), by ID: the core lists them by their files,
 * whose folder changes, the mock as its folder gives them.
 */
function freeformsView(entries: ComponentEntry[]): unknown {
  return entries
    .filter(({ objectType }) => objectType === "freeform" || objectType === "part")
    .map(({ id, hostId = null, storeyId = null }) => ({ id, hostId, storeyId }))
    .sort((a, b) => a.id.localeCompare(b.id));
}

/**
 * Whether one of `settings` says how a plan draws its components (#593), beside the Pen Set and the
 * Layers, whose Golden Files are older.
 */
function changesLooks(settings: readonly SavedViewSetting[]): boolean {
  return settings.some((setting) =>
    setting.setting === "combination"
      ? setting.kind === "renovationFilter" || setting.kind === "modelViewOptions"
      : setting.setting !== "scale" && setting.setting !== "region",
  );
}

/** {@link stateView}, and of each floor plan, also of the open Saved Views, its {@link looksOf}. */
function looksView(state: ProjectState): unknown {
  const view = stateView(state) as { scenes: object[]; viewScenes?: { scene: object }[] };
  const { viewScenes = [] } = state;
  return {
    ...view,
    scenes: view.scenes.map((scene, index) => ({ ...scene, ...looksOf(state.scenes[index]) })),
    ...(view.viewScenes === undefined
      ? {}
      : {
          viewScenes: view.viewScenes.map((shown, index) => ({
            ...shown,
            scene: { ...shown.scene, ...looksOf(viewScenes[index].scene) },
          })),
        }),
  };
}

/**
 * How `scene` draws its components: its `appearances` and the IDs of its Line Types (#587), and
 * with windows or doors their `openingLines` (#589), the kind and the points of each line, by
 * opening; with stairs their `stairLines`, the kind, pen and Line Type of each line, by stair.
 */
function looksOf({ appearances, lineTypes, openings, stairs, lines }: StoreyScene): object {
  return {
    appearances: appearances ?? [],
    lineTypes: lineTypes.map(({ id }) => id),
    ...((openings ?? []).length === 0
      ? {}
      : {
          openingLines: (openings ?? []).map(({ entityId }) => ({
            entityId,
            lines: lines
              .filter((line) => line.entityId === entityId)
              .map(({ kind, points }) => ({ kind, points })),
          })),
        }),
    ...((stairs ?? []).length === 0
      ? {}
      : {
          stairLines: (stairs ?? []).map(({ entityId }) => ({
            entityId,
            lines: lines
              .filter((line) => line.entityId === entityId)
              .map(({ kind, pen, lineType }) => ({ kind, pen, lineType: lineType ?? null })),
          })),
        }),
  };
}

/** The answer as the Golden Files hold it, with the data in the view `view`. */
function answerView<T>(result: Result<T, ErrorMessage>, view: (data: T) => unknown): unknown {
  return result.status === "ok"
    ? { status: "ok", data: view(result.data) }
    : { status: "error", error: { message: result.error.message } };
}

/**
 * `value`, a merge, without the key of an entry of a Comment Thread in a path (`entries.…`) and
 * without the time in the value of an entry: both differ from run to run (#395).
 */
function withoutEntryKeys(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(withoutEntryKeys);
  }
  if (typeof value !== "object" || value === null) {
    return value;
  }
  const fields = Object.entries(value as Record<string, unknown>)
    .filter(([field]) => field !== "time" || !("author" in value && "text" in value))
    .map(([field, item]): [string, unknown] =>
      field === "path" && typeof item === "string" && item.startsWith("entries.")
        ? [field, "entries.…"]
        : [field, withoutEntryKeys(item)],
    );
  return Object.fromEntries(fields);
}

/** The floor plans of a merge (#368) as the Golden Files hold them: the marks of each state. */
function mergeScenesView({ target, incoming, result }: MergeScenes): unknown {
  return {
    target: mergeSceneView(target),
    incoming: mergeSceneView(incoming),
    result: result === null ? null : mergeSceneView(result),
  };
}

/**
 * A floor plan of a merge: its marks and which components it draws (walls and openings by ID,
 * what it deleted from the common state by ID, #354), not their meshes.
 */
function mergeSceneView({ scene, deletedMeshes, marks }: MergeScene): unknown {
  return {
    marks,
    walls: scene.walls.map(({ entityId }) => entityId),
    openings: (scene.openings ?? []).map(({ entityId }) => entityId),
    deleted: [...new Set(deletedMeshes.map(({ entityId }) => entityId))].sort(),
  };
}

/**
 * The 3D view of a side of a merge (#379) as the Golden Files hold it: its marks and which
 * components it shows and draws from the common state, each by ID and sorted, not their meshes.
 */
function mergeModelSceneView(scene: MergeModelScene | null): unknown {
  const ids = (meshes: readonly { entityId: string }[]) =>
    [...new Set(meshes.map(({ entityId }) => entityId))].sort();
  return scene === null
    ? null
    : {
        marks: scene.marks,
        components: ids(scene.scene.meshes),
        deleted: ids(scene.deletedMeshes),
      };
}

/**
 * The values of components: those of the group „Oberflächen“, of a stair (#604) all but the CAD
 * Attributes; see `support/parity.rs`.
 */
function surfacesView(values: ObjectParameter[]): unknown {
  if (values.some(({ key }) => key === "walkingLineSide")) {
    return values.filter(({ key }) => !key.endsWith("Ref"));
  }
  return values.filter(
    ({ key }) => ["surface", "separateSides"].includes(key) || key.startsWith("sideSurfaces."),
  );
}

/** The parameter list of a branch (#472) as the Golden Files hold it: the Storeys it offers. */
function branchParameterListView(list: ParameterDefinition[]): unknown {
  const base = list.find(({ key }) => key === "baseStorey");
  return { baseStorey: (base?.options ?? []).map(({ label }) => label) };
}

/**
 * The CAD Attributes of a branch (#472) as the Golden Files hold them: the Layer Combinations by
 * name, the kind a new project has none of.
 */
function branchCadAttributesView(lists: CadAttributeList[]): unknown {
  const combinations = lists.find(({ kind }) => kind === "layerCombination");
  return { layerCombination: (combinations?.entries ?? []).map(({ name }) => name) };
}

/** The 3D view on a branch (#393) as the Golden Files hold it: the components it shows, by ID, sorted. */
function branchModelSceneView({ meshes }: AllStoreysScene): unknown {
  return { components: [...new Set(meshes.map(({ entityId }) => entityId))].sort() };
}

/**
 * The Compare Mode of a floor plan (#386) as the Golden Files hold it: whether it compares with
 * a commit (not its ID), the Change Summary, the marks and which components it draws from the
 * commit, by ID and sorted, not their meshes.
 */
function compareSceneView({
  baseCommitId,
  changes,
  marks,
  baseMeshes,
}: CompareScene | CompareModelScene): unknown {
  return {
    hasBaseCommit: baseCommitId !== null,
    changes,
    marks,
    fromBase: [...new Set(baseMeshes.map(({ entityId }) => entityId))].sort(),
  };
}

/** The calls to the Remote that answer with the Model Branches (#405). */
const REMOTE_CALLS: readonly string[] = ["connectRemote", "fetchRemote", "pushRemote"];

/**
 * What a Pull did as the Golden Files hold it (#406): the Model Branches, the state of the
 * project or the merge, each in its view.
 */
function pullView(pulled: PullOutcome): unknown {
  switch (pulled.kind) {
    case "upToDate":
      return { kind: pulled.kind, branches: branchesView(pulled.branches) };
    case "fastForwarded":
      return { kind: pulled.kind, project: stateView(pulled.project) };
    case "merging":
      // The own objects that moved up on a Pull on `main` only where there are some (#463).
      return {
        kind: pulled.kind,
        merge: withoutEntryKeys(pulled.merge),
        ...(pulled.moved.length === 0 ? {} : { moved: pulled.moved }),
      };
  }
}

/**
 * The Model Branches as the Golden Files hold them: whether a branch has a commit, not its ID,
 * and its Upstream where there is one (#405).
 */
function branchesView(branches: ModelBranch[]): unknown {
  return branches.map(({ name, commitId, current, upstream, branchCode }) => ({
    name,
    hasCommit: commitId !== null,
    current,
    ...(branchCode === undefined || branchCode === null ? {} : { branchCode }),
    ...(upstream === undefined || upstream === null ? {} : { upstream }),
  }));
}

/**
 * The Comment Threads as the Golden Files hold them (#383): each entry without its key and
 * time, which differ from run to run, and by text: entries of the same second are ordered by
 * their random short ID (#387), the order by time is a test of the kernel and the panel.
 */
function commentThreadsView(threads: CommentThread[]): unknown {
  return threads.map(({ id, objectRefs, resolved, issue, entries }) => ({
    id,
    objectRefs,
    resolved,
    // Only a linked thread (#414) has the field.
    ...(issue == null ? {} : { issue: { number: issue.number, title: issue.title } }),
    entries: entries
      .map(({ author, text }) => ({ author, text }))
      .sort((left, right) => (left.text < right.text ? -1 : left.text > right.text ? 1 : 0)),
  }));
}

/** The Notes as the Golden Files hold them (#384): without the creation time. */
function notesView(notes: Note[]): unknown {
  return notes.map(({ id, title, text, author }) => ({ id, title, text, author }));
}

/** The history as the Golden Files hold it: no IDs and times, the parents as their number. */
function historyView(commits: HistoryCommit[]): unknown {
  return commits.map(
    ({ title, description, warnings, author, parents, branches, remoteBranches }) => ({
      title,
      description,
      warnings,
      author,
      parents: parents.length,
      branches,
      // The remote-tracking branches (#405) where there are some.
      ...(remoteBranches === undefined ? {} : { remoteBranches }),
    }),
  );
}

/** What the mock must answer of a change like the core. */
function changeView({ status, report, message, notice, entries, state }: ChangeResult): unknown {
  return {
    status,
    report,
    message,
    ...(notice === undefined || notice === null ? {} : { notice }),
    entries,
    state: stateView(state),
  };
}

/**
 * What the mock must answer of a project state like the core: everything but the folder, the
 * meshes, the floor plan beside its outlines and the Pen Sets.
 */
function stateView(state: ProjectState): unknown {
  const { name, units, storeys, views, diagnostics, geometryHints, undo, undoSteps, redo } = state;
  return {
    name,
    units,
    storeys,
    views,
    diagnostics,
    geometryHints,
    undo,
    undoSteps,
    redo,
    scenes: state.scenes.map(sceneView),
    // The Saved Views only where there are some, as in the Golden Files (#580).
    ...((state.savedViews ?? []).length > 0 ? { savedViews: state.savedViews } : {}),
    // The scenes of the open ones with their Pen Set, likewise (#583).
    ...((state.viewScenes ?? []).length > 0
      ? {
          viewScenes: (state.viewScenes ?? []).map(({ viewId, scene }) => ({
            viewId,
            scene: { ...(sceneView(scene) as object), penSetId: scene.penSetId },
          })),
        }
      : {}),
    // The View Overrides only where there are some (#591).
    ...((state.viewOverrides ?? []).length === 0 ? {} : { viewOverrides: state.viewOverrides }),
  };
}

/**
 * What the mock must answer of the floor plan of a Storey like the core, in a project state or
 * on its own (#385): its walls and outlines, its slabs, openings and stairs where there are some.
 */
function sceneView(scene: StoreyScene): unknown {
  return {
    storeyId: scene.storeyId,
    walls: scene.walls.map(wallView),
    outlines: scene.outlines.map(outlineView),
    // The slabs only where there are some, as in the Golden Files (#303).
    ...((scene.slabs ?? []).length > 0 ? { slabs: (scene.slabs ?? []).map(slabView) } : {}),
    // The openings likewise (#331).
    ...((scene.openings ?? []).length > 0
      ? { openings: (scene.openings ?? []).map(slabView) }
      : {}),
    // The stairs likewise (#609).
    ...((scene.stairs ?? []).length > 0 ? { stairs: (scene.stairs ?? []).map(slabView) } : {}),
    // The promoted details likewise, by the opening whose mesh has them (#647).
    ...(scene.meshes.some(({ parts }) => parts != null)
      ? {
          parts: scene.meshes.flatMap(({ entityId, parts }) =>
            parts == null ? [] : [{ entityId, parts }],
          ),
        }
      : {}),
  };
}

/**
 * A wall of a scene without the values TypeScript takes as optional when they are the
 * standard: not locked, free for the AI, no T connections.
 */
function wallView({ locked, aiAccess, proposed, connections, ...wall }: SceneWall): unknown {
  const { start, end, ...tees } = connections;
  return {
    ...wall,
    ...(locked === true ? { locked } : {}),
    ...(aiAccess === undefined || aiAccess === "free" ? {} : { aiAccess }),
    ...(proposed === undefined ? {} : { proposed }),
    connections: {
      start,
      end,
      ...Object.fromEntries(Object.entries(tees).filter(([, ends]) => ends.length > 0)),
    },
  };
}

/**
 * A slab of a scene without `locked` and `aiAccess` while they are the standard (#303); an
 * opening (#331) and a stair (#609) likewise.
 */
function slabView({ locked, aiAccess, ...slab }: SceneSlab | SceneOpening | SceneStair): unknown {
  return {
    ...slab,
    ...(locked === true ? { locked } : {}),
    ...(aiAccess === undefined || aiAccess === "free" ? {} : { aiAccess }),
  };
}

/** An outline of the floor plan with its corners as a ring (see {@link ring}). */
function outlineView(outline: StoreyScene["outlines"][number]): unknown {
  return { ...outline, points: ring(outline.points) };
}

/**
 * `points`, the corners of a polygon, as a ring: counter-clockwise, from the corner lowest on
 * the left (x first, then y, the same up to 1e-9), without a closing corner.
 */
function ring(corners: readonly [number, number][]): [number, number][] {
  const points = [...corners];
  const [first, last] = [points[0], points.at(-1)];
  if (points.length > 1 && first[0] === last?.[0] && first[1] === last[1]) {
    points.pop();
  }
  const area = points.reduce((sum, [ax, ay], index) => {
    const [bx, by] = points[(index + 1) % points.length];
    return sum + ax * by - bx * ay;
  }, 0);
  if (area < 0) {
    points.reverse();
  }
  const lower = ([ax, ay]: [number, number], [bx, by]: [number, number]) =>
    Math.abs(ax - bx) > 1e-9 ? ax < bx : ay < by - 1e-9;
  const lowest = points.reduce((best, point, index) => (lower(point, points[best]) ? index : best), 0);
  return [...points.slice(lowest), ...points.slice(0, lowest)];
}

/**
 * `value` with every number in a text, e.g. a length in a message of the kernel, rounded to
 * eight decimals like the numbers themselves: Rust and JavaScript may differ in the last digit
 * (`f64::hypot` and `Math.hypot`).
 */
function roundedTexts(value: unknown): unknown {
  if (typeof value === "string") {
    return value.replace(/-?\d+\.\d{9,}/g, (number) => Number(number).toFixed(8));
  }
  if (Array.isArray(value)) {
    return value.map(roundedTexts);
  }
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([key, entry]) => [key, roundedTexts(entry)]),
    );
  }
  return value;
}

/** `value` with every number as a matcher that takes any number equal to it to eight decimals. */
function withinTolerance(value: unknown): unknown {
  if (typeof value === "number") {
    return expect.closeTo(value, 8);
  }
  if (Array.isArray(value)) {
    return value.map(withinTolerance);
  }
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([key, entry]) => [key, withinTolerance(entry)]),
    );
  }
  return value;
}
