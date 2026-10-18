import type {
  BackendClient,
  ChangeResult,
  ErrorMessage,
  ModelCommit,
  NewWall,
  ProjectDiagnostic,
  ProjectState,
  RecentProject,
  Result,
  SceneMesh,
} from "./BackendClient";

/** What the mock starts with; whatever is left out starts empty. */
export interface MockBackendState {
  recentProjects?: RecentProject[];
  /** The folders on disk by their path; every other folder does not exist. */
  folders?: Record<string, MockFolder>;
  /**
   * The native folder dialog: gets the title and answers with a folder, or `null` like a
   * cancelled dialog. Without it, every dialog is cancelled.
   */
  folderDialog?: (title: string) => string | null;
  /**
   * The settings for the author of a Model Commit that the Git configuration lacks, e.g.
   * `["user.email"]`; left out, the configuration names the author.
   */
  missingAuthorSettings?: string[];
}

/**
 * A folder on disk: a Formwerk project with the state the core would load from it, or a
 * folder that is no Formwerk project, with the names of the files in it (none: an empty
 * folder). `workingChanges` says whether the project changed since its last Model Commit
 * (or was never committed); left out, there is nothing to commit.
 */
export type MockFolder = { project: ProjectState; workingChanges?: boolean } | { files: string[] };

/** Longest list of recently used projects, as in the core. */
const MAX_RECENT_PROJECTS = 10;

/** Most Undo Steps kept, as in the core; with one more, the oldest falls out. */
const MAX_UNDO_STEPS = 100;

/** An Undo Step of the mock: the name of the change and the project state around it. */
interface MockUndoStep {
  name: string;
  before: ProjectState;
  after: ProjectState;
}

/**
 * {@link BackendClient} without Rust, for UI tests and for the UI in the browser
 * (`npm run dev`). It keeps its data in memory and answers like the core would, with the
 * core's messages. Tests pass the state they need and watch calls with `vi.spyOn`.
 */
export class MockBackendClient implements BackendClient {
  #recentProjects: RecentProject[];
  readonly #folders: Map<string, MockFolder>;
  readonly #folderDialog: (title: string) => string | null;
  readonly #missingAuthorSettings: string[];
  /** The folder of the open project; `null` without one. */
  #openFolder: string | null = null;
  /** How many Model Commits the mock made, for their IDs. */
  #commitCount = 0;
  /**
   * The Undo Steps of the open project, the latest last; like the core, they last as long
   * as the project is open.
   */
  #undoSteps: MockUndoStep[] = [];
  #redoSteps: MockUndoStep[] = [];
  /**
   * The highest wall number given out per folder, like `id-counters.json`: Rückgängig of a
   * new wall does not give its ID out again.
   */
  readonly #wallCounters = new Map<string, number>();

  constructor(state: MockBackendState = {}) {
    this.#recentProjects = state.recentProjects?.map((project) => ({ ...project })) ?? [];
    this.#folders = new Map(Object.entries(state.folders ?? {}));
    this.#folderDialog = state.folderDialog ?? (() => null);
    this.#missingAuthorSettings = [...(state.missingAuthorSettings ?? [])];
  }

  recentProjects(): Promise<RecentProject[]> {
    return Promise.resolve(this.#recentProjects.map((project) => ({ ...project })));
  }

  pickFolder(title: string): Promise<string | null> {
    return Promise.resolve(this.#folderDialog(title));
  }

  createProject(folder: string): Promise<Result<ProjectState, ErrorMessage>> {
    const contents = this.#folders.get(folder);
    if (contents === undefined) {
      return error(`Der Ordner „${folder}“ existiert nicht.`);
    }
    if ("project" in contents || contents.files.length > 0) {
      return error(
        `Der Ordner „${folder}“ ist nicht leer. Ein neues Projekt braucht einen leeren Ordner.`,
      );
    }
    const project = newProject(folder);
    // Not committed yet: the first Model Commit of the user is the first commit.
    this.#folders.set(folder, { project, workingChanges: true });
    return this.#open(project);
  }

  openProject(folder: string): Promise<Result<ProjectState, ErrorMessage>> {
    const contents = this.#folders.get(folder);
    if (contents === undefined) {
      this.#recentProjects = this.#recentProjects.filter((entry) => entry.folder !== folder);
      return error(`Der Ordner „${folder}“ existiert nicht.`);
    }
    if ("files" in contents) {
      const missing = ["project.json", "storeys.json"].filter(
        (record) => !contents.files.includes(record),
      );
      const verb = missing.length === 1 ? "fehlt" : "fehlen";
      return error(`„${folder}“ ist kein Formwerk-Projekt: ${missing.join(" und ")} ${verb}.`);
    }
    return this.#open(contents.project);
  }

  closeProject(): Promise<void> {
    this.#openFolder = null;
    this.#undoSteps = [];
    this.#redoSteps = [];
    return Promise.resolve();
  }

  projectState(): Promise<Result<ProjectState, ErrorMessage>> {
    const folder = this.#openFolder;
    const contents = folder === null ? undefined : this.#folders.get(folder);
    if (contents === undefined || !("project" in contents)) {
      return error("Es ist kein Projekt geöffnet.");
    }
    return Promise.resolve({ status: "ok", data: this.#state(contents.project) });
  }

  createWall(wall: NewWall): Promise<Result<ChangeResult, ErrorMessage>> {
    const folder = this.#openFolder;
    const contents = folder === null ? undefined : this.#folders.get(folder);
    if (folder === null || contents === undefined || !("project" in contents)) {
      return error("Es ist kein Projekt geöffnet.");
    }
    const project = contents.project;
    const wallNumber = nextWallNumber(project, this.#wallCounters.get(folder) ?? 0);
    const entityId = `wall-${String(wallNumber).padStart(3, "0")}`;
    // The kernel's rules a wall from the wall tool can break, in its order and wording.
    const storey = project.storeys.find((candidate) => candidate.id === wall.baseStorey);
    const errors: string[] = [];
    if (storey === undefined) {
      errors.push(`baseStorey references missing Storey ${wall.baseStorey}`);
    }
    if (wall.start[0] === wall.end[0] && wall.start[1] === wall.end[1]) {
      errors.push(`wall ${entityId} placement.axis must have a length greater than zero in plan`);
    }
    // A missing Storey is among the errors; checked again so that it is known below.
    if (errors.length > 0 || storey === undefined) {
      const report = [
        ...project.diagnostics,
        ...errors.map(
          (message): ProjectDiagnostic => ({
            severity: "error",
            entityId,
            recordPath: `objects/${entityId}/object.json`,
            message,
          }),
        ),
      ];
      return Promise.resolve({
        status: "ok",
        data: {
          status: "blocked",
          report,
          message: `Die Wand wurde nicht angelegt: ${errors.join("; ")}.`,
          state: this.#state(project),
        },
      });
    }

    const mesh = mockWallMesh(
      entityId,
      { x: wall.start[0], y: wall.start[1] },
      { x: wall.end[0], y: wall.end[1] },
      { thickness: wall.thickness, height: wall.height, elevation: storey.elevation },
    );
    const changed: ProjectState = {
      ...project,
      scenes: project.scenes.map((scene) =>
        scene.storeyId === storey.id ? { ...scene, meshes: [...scene.meshes, mesh] } : scene,
      ),
    };
    this.#folders.set(folder, { project: changed, workingChanges: true });
    this.#wallCounters.set(folder, wallNumber);
    this.#undoSteps.push({ name: "Wand anlegen", before: project, after: changed });
    if (this.#undoSteps.length > MAX_UNDO_STEPS) {
      this.#undoSteps.shift();
    }
    this.#redoSteps = [];
    return accepted(this.#state(changed));
  }

  undo(): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#step("undo");
  }

  redo(): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#step("redo");
  }

  modelCommit(message: string): Promise<Result<ModelCommit, ErrorMessage>> {
    const folder = this.#openFolder;
    const contents = folder === null ? undefined : this.#folders.get(folder);
    if (folder === null || contents === undefined || !("project" in contents)) {
      return error("Es ist kein Projekt geöffnet.");
    }
    if (message.trim() === "") {
      return error("Ein Model Commit braucht eine Nachricht.");
    }
    // Like the core, which checks the folder again: the diagnostics of the folder count.
    const errorCount = contents.project.diagnostics.filter(
      (diagnostic) => diagnostic.severity === "error",
    ).length;
    if (errorCount > 0) {
      return error(`Kein Model Commit möglich: Das Projekt hat ${errorCount} Fehler.`);
    }
    if (contents.workingChanges !== true) {
      return error("Keine Änderungen");
    }
    const missing = this.#missingAuthorSettings;
    if (missing.length > 0) {
      const verb = missing.length === 1 ? "fehlt" : "fehlen";
      return error(
        `Für den Autor des Model Commits ${verb} in der Git-Konfiguration ${missing.join(" und ")}.`,
      );
    }
    this.#folders.set(folder, { ...contents, workingChanges: false });
    this.#commitCount += 1;
    const commitId = this.#commitCount.toString(16).padStart(40, "0");
    return Promise.resolve({ status: "ok", data: { commitId } });
  }

  /**
   * Rückgängig or Wiederholen of the open project: the state before or after the next Undo
   * Step that way. Every step is accepted; the mock has no files to change outside it.
   */
  #step(direction: "undo" | "redo"): Promise<Result<ChangeResult, ErrorMessage>> {
    const folder = this.#openFolder;
    const contents = folder === null ? undefined : this.#folders.get(folder);
    if (folder === null || contents === undefined || !("project" in contents)) {
      return error("Es ist kein Projekt geöffnet.");
    }
    const [from, to] =
      direction === "undo" ? [this.#undoSteps, this.#redoSteps] : [this.#redoSteps, this.#undoSteps];
    const step = from.pop();
    if (step === undefined) {
      return error(
        direction === "undo"
          ? "Es gibt nichts rückgängig zu machen."
          : "Es gibt nichts zu wiederholen.",
      );
    }
    to.push(step);
    const project = direction === "undo" ? step.before : step.after;
    this.#folders.set(folder, { project, workingChanges: true });
    return accepted(this.#state(project));
  }

  /**
   * A copy of `project`, the state of the open project, with the names of its next Undo
   * Steps, for an answer.
   */
  #state(project: ProjectState): ProjectState {
    return {
      ...structuredClone(project),
      undo: this.#undoSteps.at(-1)?.name ?? null,
      redo: this.#redoSteps.at(-1)?.name ?? null,
    };
  }

  /**
   * Opens `project`: it becomes the open project, without Undo Steps, and the first
   * recently used one.
   */
  #open(project: ProjectState): Promise<Result<ProjectState, ErrorMessage>> {
    this.#openFolder = project.folder;
    this.#undoSteps = [];
    this.#redoSteps = [];
    const entry: RecentProject = {
      folder: project.folder,
      name: project.name,
      lastOpened: new Date().toISOString().replace(/\.\d+Z$/, "Z"),
    };
    this.#recentProjects = [
      entry,
      ...this.#recentProjects.filter((other) => other.folder !== project.folder),
    ].slice(0, MAX_RECENT_PROJECTS);
    return Promise.resolve({ status: "ok", data: this.#state(project) });
  }
}

/**
 * The state of a valid project named `name` in `folder`, with the one Storey of a new
 * project and nothing on it, for the folders of the mock.
 */
export function mockProject(folder: string, name: string): ProjectState {
  return {
    folder,
    name,
    storeys: [{ id: "storey-ground", name: "Erdgeschoss", elevation: 0 }],
    diagnostics: [],
    geometryHints: [],
    scenes: [{ storeyId: "storey-ground", meshes: [] }],
    undo: null,
    redo: null,
  };
}

/** The measures of a wall for {@link mockWallMesh}, in metres. */
export interface MockWallMeasures {
  /** Default 0.24, like the wall tool. */
  thickness?: number;
  /** Default 2.80, like the wall tool. */
  height?: number;
  /** Height of the axis, the elevation of its Storey; default 0. */
  elevation?: number;
}

/**
 * The display mesh of a straight wall from `start` to `end` (project coordinates in
 * metres, seen from above), as the geometry engine sends it: a box with its own vertices
 * per face, triangles counter-clockwise seen from outside. For scenes of the mock.
 */
export function mockWallMesh(
  entityId: string,
  start: { x: number; y: number },
  end: { x: number; y: number },
  { thickness = 0.24, height = 2.8, elevation = 0 }: MockWallMeasures = {},
): SceneMesh {
  const length = Math.hypot(end.x - start.x, end.y - start.y);
  // Half the thickness to the left of the axis.
  const left = {
    x: (-(end.y - start.y) / length) * (thickness / 2),
    y: ((end.x - start.x) / length) * (thickness / 2),
  };
  // The footprint, counter-clockwise seen from above.
  const footprint = [
    { x: start.x - left.x, y: start.y - left.y },
    { x: end.x - left.x, y: end.y - left.y },
    { x: end.x + left.x, y: end.y + left.y },
    { x: start.x + left.x, y: start.y + left.y },
  ];
  const bottom = elevation;
  const top = elevation + height;
  const at = (corner: number, z: number): [number, number, number] => {
    const point = footprint[corner % 4];
    return [point.x, point.y, z];
  };

  const mesh: SceneMesh = { entityId, positions: [], normals: [], indices: [] };
  const face = (corners: [number, number, number][], normal: [number, number, number]) => {
    const first = mesh.positions.length / 3;
    for (const corner of corners) {
      mesh.positions.push(...corner);
      mesh.normals.push(...normal);
    }
    mesh.indices.push(first, first + 1, first + 2, first, first + 2, first + 3);
  };
  face([at(0, top), at(1, top), at(2, top), at(3, top)], [0, 0, 1]);
  face([at(0, bottom), at(3, bottom), at(2, bottom), at(1, bottom)], [0, 0, -1]);
  for (let corner = 0; corner < 4; corner++) {
    const from = footprint[corner];
    const to = footprint[(corner + 1) % 4];
    const side = Math.hypot(to.x - from.x, to.y - from.y);
    face(
      [at(corner, bottom), at(corner + 1, bottom), at(corner + 1, top), at(corner, top)],
      [(to.y - from.y) / side, -(to.x - from.x) / side, 0],
    );
  }
  return mesh;
}

/** A new project as the core creates it: named after its folder, with one Storey. */
function newProject(folder: string): ProjectState {
  const name = folder.split(/[\\/]/).filter((part) => part !== "").at(-1) ?? folder;
  return mockProject(folder, name);
}

/**
 * The number the kernel gives the next wall of `project`, whose highest wall number given
 * out so far is `counter`: one more than that and than the highest number of its walls,
 * e.g. 1 for `wall-001`, the first.
 */
function nextWallNumber(project: ProjectState, counter: number): number {
  const ids = [
    ...project.scenes.flatMap((scene) => scene.meshes.map((mesh) => mesh.entityId)),
    ...project.geometryHints.map((hint) => hint.entityId),
  ];
  const highest = Math.max(
    counter,
    ...ids.map((id) => Number(/^wall-(\d+)$/.exec(id)?.[1] ?? 0)),
  );
  return highest + 1;
}

/** The answer to an accepted change, after which the open project has the state `state`. */
function accepted(state: ProjectState): Promise<Result<ChangeResult, ErrorMessage>> {
  return Promise.resolve({
    status: "ok",
    data: {
      status: "accepted",
      report: structuredClone(state.diagnostics),
      message: null,
      state,
    },
  });
}

function error<T>(message: string): Promise<Result<T, ErrorMessage>> {
  return Promise.resolve({ status: "error", error: { message } });
}
