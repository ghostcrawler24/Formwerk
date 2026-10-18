import type {
  BackendClient,
  ErrorMessage,
  ProjectState,
  RecentProject,
  Result,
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
}

/**
 * A folder on disk: a Formwerk project with the state the core would load from it, or a
 * folder that is no Formwerk project, with the names of the files in it (none: an empty
 * folder).
 */
export type MockFolder = { project: ProjectState } | { files: string[] };

/** Longest list of recently used projects, as in the core. */
const MAX_RECENT_PROJECTS = 10;

/**
 * {@link BackendClient} without Rust, for UI tests and for the UI in the browser
 * (`npm run dev`). It keeps its data in memory and answers like the core would, with the
 * core's messages. Tests pass the state they need and watch calls with `vi.spyOn`.
 */
export class MockBackendClient implements BackendClient {
  #recentProjects: RecentProject[];
  readonly #folders: Map<string, MockFolder>;
  readonly #folderDialog: (title: string) => string | null;

  constructor(state: MockBackendState = {}) {
    this.#recentProjects = state.recentProjects?.map((project) => ({ ...project })) ?? [];
    this.#folders = new Map(Object.entries(state.folders ?? {}));
    this.#folderDialog = state.folderDialog ?? (() => null);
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
    this.#folders.set(folder, { project });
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
    // The mock keeps no open project: what it was opened with stays in its folder.
    return Promise.resolve();
  }

  /** Opens `project`: it becomes the first recently used project. */
  #open(project: ProjectState): Promise<Result<ProjectState, ErrorMessage>> {
    const entry: RecentProject = {
      folder: project.folder,
      name: project.name,
      lastOpened: new Date().toISOString().replace(/\.\d+Z$/, "Z"),
    };
    this.#recentProjects = [
      entry,
      ...this.#recentProjects.filter((other) => other.folder !== project.folder),
    ].slice(0, MAX_RECENT_PROJECTS);
    return Promise.resolve({ status: "ok", data: structuredClone(project) });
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
  };
}

/** A new project as the core creates it: named after its folder, with one Storey. */
function newProject(folder: string): ProjectState {
  const name = folder.split(/[\\/]/).filter((part) => part !== "").at(-1) ?? folder;
  return mockProject(folder, name);
}

function error(message: string): Promise<Result<ProjectState, ErrorMessage>> {
  return Promise.resolve({ status: "error", error: { message } });
}
