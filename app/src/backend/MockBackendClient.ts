import type {
  AiAccess,
  AiAccount,
  AiChatRecord,
  AiChatSummary,
  AiDecision,
  AiDirectiveScope,
  AiKeyCheck,
  AiLockAnswer,
  AiMemory,
  AllStoreysScene,
  BranchCodeSuggestion,
  AiOpenSet,
  AiOrder,
  AiOrderAttachments,
  AiOrderEnded,
  AiPriceList,
  AiProviderInfo,
  AiRates,
  AiUsage,
  AvailableUpdate,
  BackendClient,
  BackendProgress,
  CadAttributeEdit,
  CadAttributeKind,
  CadAttributeList,
  ChangeResult,
  CommentThread,
  CompareBase,
  CompareModelScene,
  CompareScene,
  NewSavedView,
  SavedViewSetting,
  Note,
  ComponentEntry,
  ComponentIssue,
  CornerMove,
  Criterion,
  ErrorMessage,
  FoundMeshes,
  ModelCommit,
  MoveIntoBlock,
  NewSlab,
  NewSlabCutout,
  NewStair,
  NewWall,
  NewWindow,
  MultiplyOpening,
  NewDoor,
  OpeningDetailEntry,
  OpeningMove,
  OpeningFlip,
  OpeningRehost,
  OpeningTypeSave,
  OpeningTypeValue,
  ObjectParameter,
  ObjectTransform,
  ParameterDefinition,
  PartPromotion,
  ParameterSetting,
  ParameterValue,
  ProgressAction,
  ProjectSettings,
  ProjectState,
  RecentProject,
  Result,
  SlabFromWalls,
  SlabOutlineEdit,
  SlabSlopeEdit,
  SlopeOperation,
  StoreyEntry,
  StoreyScene,
  WalkingLineEdit,
  WallAdjust,
  WallChain,
  WallCurve,
  WallSplit,
  WallTrim,
  WorkingChanges,
  HistoryCommit,
  ModelBranch,
  ProjectRemote,
  PullOutcome,
  GithubAccount,
  GithubIssue,
  GithubIssueComment,
  GithubSignIn,
  GithubSignInStatus,
  GithubRepository,
  SwitchChoice,
  MergeAnswer,
  MergeFix,
  MergeModelScene,
  MergeSceneSide,
  MergeScenes,
  MergeIntoMain,
  MergeState,
} from "./BackendClient";
import { MockAi, type MockAiState } from "./MockAi";
import { mockComponentList } from "./MockComponents";
import {
  MOCK_ATTRIBUTES,
  MOCK_SUPPLIED_RENOVATION_FILTERS,
  MOCK_ATTRIBUTE_KINDS,
  MOCK_NEW_PROJECT_PEN_SETS,
  MOCK_SUPPLIED,
  mockStandardAttributeValue,
  withRowPositions,
  type MockAttributeEntry,
  type MockAttributes,
} from "./mock/Attributes";
import { attributeUsages } from "./mock/AttributeUsages";
import {
  MOCK_STANDARD_TYPES,
  typeUsages,
  mockKindParameters,
  mockNewKindValues,
  mockTypeEntryValues,
} from "./mock/OpeningTypes";
import {
  criterionHolds,
  criterionProblem,
  withRecordId,
} from "./mock/Criteria";
import { drawnComponentProperties } from "./mock/ComponentProperties";
import { NO_LOOKS, overrideLooks } from "./mock/OverrideRules";
import {
  MOCK_AUTHOR,
  MockProject,
  invalid,
  noChange,
  refusedWith,
  MERGE_BLOCKED,
  MERGE_RUNS,
  type MockChange,
  type MockCommit,
  type MockFolder,
  type MockIdCounters,
  type MockIdNumbers,
  type MockProjectState,
} from "./mock/MockProject";
import { meshesFromBytes } from "./MeshBytes";
import { MockMeshes } from "./mock/Meshes";
import { branchMissing } from "./mock/Branches";
import { MockIdRandom } from "./mock/Ids";
import { emptyRemote, REMOTE_UNREACHABLE, type MockRemote } from "./mock/Remote";
import {
  answersOf,
  giveAnswers,
  MAX_REFUSED_PUSHES,
  NO_ANSWERS,
  NOT_FINISHED,
  REFUSED_THRICE,
  type MockAnswers,
} from "./mock/IntoMain";
import { AliasedIds, MockGithub, type MockGithubIssue, type MockGithubState } from "./mock/Github";
import { findPart } from "./mock/PartDetails";
import { MOCK_PROJECT_SETTINGS_PARAMETERS, projectSettingValues } from "./mock/ProjectSettings";
import { MOCK_RENOVATION_STATUS, renovationStatusError } from "./mock/RenovationStatus";
import { newProject } from "./mock/Scene";
import {
  MOCK_DESCRIPTION,
  MOCK_WALL_PARAMETERS,
  MOCK_WALL_PRESET_PARAMETERS,
  MOCK_WALL_PRESETS,
  wallParameters,
  type MockWallParameters,
} from "./mock/WallParameters";
import { undrawnProperties } from "./mock/Undrawn";
import {
  resetViewOverrides,
  setViewOverride,
  viewOverrideParameters,
} from "./mock/ViewOverrides";
import { componentsOnLayers, shownComponents } from "./mock/Visibility";
import { commitBlocked } from "./mock/WorkingChanges";
import {
  AUTHOR_NAME_MISSING,
  commentThreads,
  createComment,
  issueText,
  linkCommentToIssue,
  replyToComment,
  resolveComment,
} from "./mock/Comments";
import { changeNote, createNote, deleteNote, notes } from "./mock/Notes";
import { withLayerStates, type MockLayerStates } from "./mock/LayerStates";
import {
  createSavedView,
  deleteSavedView,
  duplicateSavedView,
  renameSavedView,
  viewIdIn,
} from "./mock/SavedViews";
import { adjustWalls } from "./mock/changes/AdjustWalls";
import { changeAiAccess } from "./mock/changes/ChangeAiAccess";
import { changeCadAttributes } from "./mock/changes/ChangeCadAttributes";
import { changeParameters, sprayToolPresets } from "./mock/changes/ChangeParameters";
import { changeParts, openingOrPartParameters, partValuesOf } from "./mock/changes/ChangeParts";
import { changeProjectSettings } from "./mock/changes/ChangeProjectSettings";
import { changeStoreys } from "./mock/changes/ChangeStoreys";
import { changeWithBaseStorey } from "./mock/changes/ChangeBaseStorey";
import { createSlab } from "./mock/changes/CreateSlab";
import { createWindow } from "./mock/changes/CreateWindow";
import { createDoor } from "./mock/changes/CreateDoor";
import { createStair } from "./mock/changes/CreateStair";
import { editWalkingLine } from "./mock/changes/EditWalkingLine";
import {
  changeStairs,
  deleteStairs,
  moveStairs,
  sprayStair,
  stairsToStoreys,
  transformStairs,
} from "./mock/changes/EditStairs";
import {
  MOCK_STAIR_PARAMETERS,
  MOCK_STAIR_PRESET_PARAMETERS,
  standardStairValues,
} from "./mock/StairParameters";
import { copiesAlsoStairs } from "./mock/HostedCopies";
import { alsoStairs, isStair, stairParameters } from "./mock/Stairs";
import { MOCK_DOOR_PARAMETERS, MOCK_DOOR_PRESET_PARAMETERS, MOCK_DOOR_PRESETS } from "./mock/Doors";
import {
  MOCK_SLAB_SIDES,
  MOCK_WALL_SIDES,
  surfacesBySide,
  type Sides,
} from "./mock/SideSurfaces";
import { toolParameterList } from "./mock/ToolParameters";
import { fitOpenings } from "./mock/changes/FitOpenings";
import { flipOpenings } from "./mock/changes/FlipOpenings";
import { moveOpenings } from "./mock/changes/MoveOpenings";
import { multiplyOpening } from "./mock/changes/MultiplyOpening";
import { moveIntoBlock } from "./mock/changes/MoveIntoBlock";
import { demotePart, openingDetails, promotePart } from "./mock/changes/PartPromotion";
import { rehostOpening } from "./mock/changes/RehostOpening";
import { resetToType, saveAsType, takeIntoType, valueOrigins } from "./mock/changes/OpeningTypeValues";
import {
  MOCK_WINDOW_PARAMETERS,
  MOCK_WINDOW_PRESET_PARAMETERS,
  MOCK_WINDOW_PRESETS,
} from "./mock/Openings";
import {
  changeOpenings,
  isDoor,
  isOpening,
  openingParameters,
  sprayOpening,
  withInherited,
} from "./mock/OpeningSettings";
import { createSlabCutout } from "./mock/changes/CreateSlabCutout";
import { createSlabFromWalls } from "./mock/changes/CreateSlabFromWalls";
import { editSlabSlope } from "./mock/changes/EditSlabSlope";
import {
  MOCK_SLAB_PARAMETERS,
  MOCK_SLAB_PRESET_PARAMETERS,
  MOCK_SLAB_PRESETS,
  changeSlabs,
  isSlab,
  slabParameters,
  spraySlab,
  type MockSlabParameters,
} from "./mock/SlabParameters";
import { createWall, createWalls } from "./mock/changes/CreateWall";
import { curveWall } from "./mock/changes/CurveWall";
import { deleteObjects } from "./mock/changes/DeleteObjects";
import { editSlabOutline } from "./mock/changes/EditSlabOutline";
import { joinCorners } from "./mock/changes/JoinCorners";
import { moveCorner } from "./mock/changes/MoveCorner";
import { moveObjects } from "./mock/changes/MoveObjects";
import { moveToStoreys } from "./mock/changes/MoveToStoreys";
import {
  copyToClipboard,
  pasteFromClipboard,
  type MockClipboard,
} from "./mock/changes/PasteFromClipboard";
import { offsetWall } from "./mock/changes/OffsetWall";
import { splitObjects } from "./mock/changes/SplitObjects";
import { splitWall } from "./mock/changes/SplitWall";
import { switchReferenceSides } from "./mock/changes/SwitchReferenceSides";
import { transformNames, transformObjects } from "./mock/changes/TransformObjects";
import { trimWall } from "./mock/changes/TrimWall";

// The mock's parts keep their old address, so that tests and `main.tsx` import them from here.
export type { MockAttributeEntry } from "./mock/Attributes";
export type { MockFolder } from "./mock/MockProject";
export { MOCK_DEFAULT_UNITS } from "./mock/ProjectSettings";
export {
  MOCK_EMPTY_PLAN,
  mockAllStoreysScene,
  mockProject,
  mockSceneWall,
  mockStoreyScene,
  mockWallMesh,
  withMockPlan,
  type MockWall,
  type MockWallMeasures,
} from "./mock/Scene";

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
  /**
   * The Werkzeug-Voreinstellungen saved in the user-local folder, per tool (`wall`) and
   * parameter key; what is left out has its standard value.
   */
  toolPresets?: Record<string, Record<string, ParameterValue | null>>;
  /**
   * The CAD Attributes an opened project has, by kind, in place of the mock's (e.g. Layers
   * in folders for the panel „Ebenen“, #174); a kind left out has the mock's.
   */
  attributes?: Partial<Record<CadAttributeKind, readonly MockAttributeEntry[]>>;
  /** The answers of the AI (#217), see {@link MockAi}; left out, there is no provider. */
  ai?: MockAiState;
  /**
   * The GitHub account (#409), see {@link MockGithub}; left out, there is no host, as in a
   * build without the Client-ID.
   */
  github?: MockGithubState;
  /**
   * Whether the app is a debug build (`debugBuild`): only then does the panel Git offer the
   * address field „Mit Remote verbinden“; left out, a debug build, as in every test so far.
   */
  debugBuild?: boolean;
  /**
   * What the check for a new version finds (`checkForUpdate`, #529): the version `available`,
   * or the message of its `error`; left out, there is no new version. Installing the version
   * (`installUpdate`, #530) works, or fails with the message `installError`.
   */
  update?: { available: AvailableUpdate; installError?: string } | { error: string };
}

/** Longest list of recently used projects, as in the core. */
const MAX_RECENT_PROJECTS = 10;

/** The core's error for a call that needs an open project, without one. */
const NO_OPEN_PROJECT = "Es ist kein Projekt geöffnet.";

/** The core's message for a new or cloned project in a folder that is not empty. */
function folderNotEmpty(folder: string): string {
  return `Der Ordner „${folder}“ ist nicht leer. Ein neues Projekt braucht einen leeren Ordner.`;
}

/**
 * The Undo Step of each operation on the slopes of a slab (#314) or on its slope dividers
 * (#315) and the start of its message when blocked, as in the core
 * (`SlopeOperation::title_and_failure`).
 */
const SLOPE_WORDING: Readonly<Record<SlopeOperation["kind"], readonly [string, string]>> = {
  set: ["Gefälle setzen", "Das Gefälle wurde nicht gesetzt"],
  move: ["Gefälle verschieben", "Das Gefälle wurde nicht verschoben"],
  turn: ["Gefälle drehen", "Das Gefälle wurde nicht gedreht"],
  delete: ["Gefälle löschen", "Das Gefälle wurde nicht gelöscht"],
  setDivider: ["Teilungslinie setzen", "Die Teilungslinie wurde nicht gesetzt"],
  moveDivider: ["Teilungslinie verschieben", "Die Teilungslinie wurde nicht verschoben"],
  turnDivider: ["Teilungslinie drehen", "Die Teilungslinie wurde nicht gedreht"],
  deleteDivider: ["Teilungslinie löschen", "Die Teilungslinie wurde nicht gelöscht"],
};

/**
 * The tools with Werkzeug-Voreinstellungen in the mock, by the name `toolPresets` takes: the
 * parameters of their presets, the whole parameter list of their kind (which `saveToolPresets`
 * checks a key against), the core's standard values and the sides that can have a Surface of
 * their own. A further kind with presets adds its line here.
 */
const MOCK_PRESET_TOOLS: Readonly<
  Record<
    string,
    {
      readonly presetParameters: readonly ParameterDefinition[];
      readonly parameters: readonly ParameterDefinition[];
      readonly standard: Readonly<Record<string, ParameterValue | null>>;
      readonly sides: Sides;
    }
  >
> = {
  wall: {
    presetParameters: MOCK_WALL_PRESET_PARAMETERS,
    parameters: MOCK_WALL_PARAMETERS,
    standard: MOCK_WALL_PRESETS,
    sides: MOCK_WALL_SIDES,
  },
  slab: {
    presetParameters: MOCK_SLAB_PRESET_PARAMETERS,
    parameters: MOCK_SLAB_PARAMETERS,
    standard: MOCK_SLAB_PRESETS,
    sides: MOCK_SLAB_SIDES,
  },
  window: {
    presetParameters: MOCK_WINDOW_PRESET_PARAMETERS,
    parameters: MOCK_WINDOW_PARAMETERS,
    standard: MOCK_WINDOW_PRESETS,
    sides: [],
  },
  door: {
    presetParameters: MOCK_DOOR_PRESET_PARAMETERS,
    parameters: MOCK_DOOR_PARAMETERS,
    standard: MOCK_DOOR_PRESETS,
    sides: [],
  },
  stair: {
    presetParameters: MOCK_STAIR_PRESET_PARAMETERS,
    parameters: MOCK_STAIR_PARAMETERS,
    standard: standardStairValues(MOCK_ATTRIBUTES),
    sides: [],
  },
};

/**
 * {@link BackendClient} without Rust, for UI tests and for the UI in the browser
 * (`npm run dev`). It keeps its data in memory and answers like the core would, with the
 * core's messages. Tests pass the state they need and watch calls with `vi.spyOn`.
 *
 * The open project, its Undo Steps and Change Entries are a {@link MockProject}; each change
 * is a module of its own in `mock/changes/`, and this class applies it with the name of its
 * Undo Step and the reason it was not done, like the orchestrator.
 */
export class MockBackendClient implements BackendClient {
  #recentProjects: RecentProject[];
  /** The branches each view stands on, by project folder and View ID (#585). */
  readonly #viewBranches = new Map<string, Map<string, Set<string>>>();
  readonly #folders: Map<string, MockFolder>;
  readonly #folderDialog: (title: string) => string | null;
  readonly #missingAuthorSettings: string[];
  /** The saved Werkzeug-Voreinstellungen, per tool; they outlast closing the project. */
  readonly #toolPresets: Map<string, Record<string, ParameterValue | null>>;
  /** The open project; `null` without one. */
  #project: MockProject | null = null;
  /** How many Model Commits the mock made, for their IDs. */
  #commitCount = 0;
  /** The repositories projects connect with (#405), by their address. */
  readonly #remotes = new Map<string, MockRemote<MockCommit>>();
  /** Whether every Remote is out of reach, as without network (#405); see {@link setOffline}. */
  #offline = false;
  /**
   * What „In main mergen“ with a Remote keeps between its tries (#464): the branch merged, the
   * answers of the last merge and how many Pushes were refused in a row; `null` without one.
   */
  #intoMain: { source: string; answers: MockAnswers; rejected: number } | null = null;
  /** Runs between the merge commit of „In main mergen“ and its Push; see {@link beforeMergePush}. */
  #beforeMergePush: (() => void) | null = null;
  /** The IDs given out, like `id-counters.json`; they outlast closing the project. */
  readonly #counters: MockIdCounters = {
    walls: new Map(),
    slabs: new Map(),
    windows: new Map(),
    doors: new Map(),
    stairs: new Map(),
    freeforms: new Map(),
    parts: new Map(),
    generics: new Map(),
    storeys: new Map(),
    comments: new Map(),
    notes: new Map(),
    views: new Map(),
    savedViews: new Map(),
    overrides: new Map(),
    attributes: new Map(),
  };
  /**
   * Where the random parts of Branch IDs come from (#456): the fixed sequence with seed 1,
   * like the orchestrator in the tests, so the parity seam sees the same Branch IDs.
   */
  readonly #idRandom = MockIdRandom.seeded(1);
  /** The CAD Attributes an opened project starts with (see `MockBackendState.attributes`). */
  readonly #startAttributes: MockAttributes;
  /** The AI of the mock (#217). */
  readonly #ai: MockAi;
  /** The GitHub account of the mock (#409). */
  readonly #github: MockGithub;
  /** Whether the mock answers as a debug build (see `MockBackendState.debugBuild`). */
  readonly #debugBuild: boolean;
  /** What the check for a new version finds (see `MockBackendState.update`). */
  readonly #update: MockBackendState["update"];
  /** The Zwischenablage of the open project (#325); `null` while empty. */
  #clipboard: MockClipboard | null = null;
  /** Who hears the progress of a long action (#502). */
  readonly #progressListeners = new Set<(progress: BackendProgress) => void>();

  constructor(state: MockBackendState = {}) {
    this.#recentProjects = state.recentProjects?.map((project) => ({ ...project })) ?? [];
    this.#folders = new Map(Object.entries(state.folders ?? {}));
    this.#folderDialog = state.folderDialog ?? (() => null);
    this.#missingAuthorSettings = [...(state.missingAuthorSettings ?? [])];
    this.#toolPresets = new Map(
      Object.entries(state.toolPresets ?? {}).map(([tool, values]) => [tool, { ...values }]),
    );
    this.#startAttributes = { ...MOCK_ATTRIBUTES, ...state.attributes };
    this.#ai = new MockAi(state.ai);
    this.#github = new MockGithub(state.github);
    this.#debugBuild = state.debugBuild ?? true;
    this.#update = state.update;
  }

  recentProjects(): Promise<RecentProject[]> {
    return Promise.resolve(this.#recentProjects.map((project) => ({ ...project })));
  }

  // Through the binary format of the core, so its reader is part of every UI test (#620).
  async meshes(keys: readonly string[]): Promise<FoundMeshes> {
    return meshesFromBytes((this.#project?.state.meshes ?? new MockMeshes()).bytes(keys));
  }

  // No build behind the mock, so no number that would have to follow the crate's.
  appVersion(): Promise<string> {
    return Promise.resolve("0.0.0");
  }

  checkForUpdate(): Promise<Result<AvailableUpdate | null, ErrorMessage>> {
    const update = this.#update;
    return Promise.resolve(
      update !== undefined && "error" in update
        ? { status: "error", error: { message: update.error } }
        : { status: "ok", data: update === undefined ? null : { ...update.available } },
    );
  }

  // The desktop app restarts after it, so there the answer of a success hardly arrives.
  installUpdate(): Promise<Result<null, ErrorMessage>> {
    const update = this.#update;
    const message = update !== undefined && "available" in update ? update.installError : undefined;
    return Promise.resolve(
      message === undefined
        ? { status: "ok", data: null }
        : { status: "error", error: { message } },
    );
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
      return error(folderNotEmpty(folder));
    }
    const project = newProject(folder);
    // Not committed yet: the first Model Commit of the user is the first commit.
    this.#folders.set(folder, { project, workingChanges: true });
    // A new project brings the Window and Door Types of the standard set (#346), all supplied
    // Umbau-Filters (#587) and all supplied Pen Sets (#583).
    return this.#open(project, {
      ...this.#startAttributes,
      ...MOCK_STANDARD_TYPES,
      renovationFilter: MOCK_SUPPLIED_RENOVATION_FILTERS,
      penSet: MOCK_NEW_PROJECT_PEN_SETS,
    });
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
    return this.#open(contents.project, this.#startAttributes, "openProject");
  }

  viewBranches(): Promise<Partial<Record<string, string[]>>> {
    const project = this.#project;
    if (project === null) {
      return Promise.resolve({});
    }
    const existing = new Set(project.branches().map((branch) => branch.name));
    const chosen: Record<string, string[]> = {};
    for (const [viewId, branches] of this.#viewBranchesOf(project)) {
      const names = [...branches].filter((branch) => existing.has(branch));
      if (names.length > 0) {
        chosen[viewId] = names;
      }
    }
    return Promise.resolve(chosen);
  }

  rememberViewBranch(viewId: string, branch: string): Promise<void> {
    if (this.#project !== null) {
      const views = this.#viewBranchesOf(this.#project);
      views.set(viewId, (views.get(viewId) ?? new Set()).add(branch));
    }
    return Promise.resolve();
  }

  forgetViewBranch(viewId: string, branch: string): Promise<void> {
    if (this.#project !== null) {
      this.#viewBranchesOf(this.#project).get(viewId)?.delete(branch);
    }
    return Promise.resolve();
  }

  /**
   * The branches each view of `project` stands on, under the IDs its Views have now (#579), as the
   * core moves them after a merge, a switch and the migration.
   */
  #viewBranchesOf(project: MockProject): Map<string, Set<string>> {
    const aliases = project.idAliases();
    return this.#renameViewBranches(project, (id) => viewIdIn(project.state.project, aliases, id));
  }

  /** Keeps the branches of every view of `project` under the ID `idNow` names for its ID. */
  #renameViewBranches(
    project: MockProject,
    idNow: (id: string) => string,
  ): Map<string, Set<string>> {
    const views = new Map<string, Set<string>>();
    for (const [id, branches] of this.#viewBranches.get(project.folder) ?? []) {
      views.set(idNow(id), new Set([...(views.get(idNow(id)) ?? []), ...branches]));
    }
    this.#viewBranches.set(project.folder, views);
    return views;
  }

  closeProject(): Promise<void> {
    this.#project = null;
    this.#clipboard = null;
    this.#ai.discardSet();
    return Promise.resolve();
  }

  projectState(): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => project.answer());
  }

  /** „Wand anlegen“, see {@link createWall}; drawn in the Saved View `savedView`, if any (#593). */
  createWall(
    wall: NewWall,
    savedView: string | null = null,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      this.#drawnIn(savedView, (seen) => createWall(wall, seen)),
      "Wand anlegen",
      "Die Wand wurde nicht angelegt",
    );
  }

  /**
   * The change `change` makes with what the view it is drawn in says of the Layers: the Saved View
   * `savedView`, without one the floor plan of the Storey. The core's message for an ID that is no
   * Saved View.
   */
  #drawnIn(
    savedView: string | null,
    change: (seen: (storeyId: string) => MockLayerStates | null) => MockChange,
  ): MockChange {
    return (state, numbers) => {
      const project = this.#project;
      if (project === null) {
        return change(() => null)(state, numbers);
      }
      const plans = project.plans();
      const display = savedView === null ? null : project.displayOfSavedView(savedView);
      if (typeof display === "string") {
        return invalid(display);
      }
      const seen = (storeyId: string) =>
        (display ?? plans.storeys.get(storeyId) ?? plans.standard).layers;
      return change(seen)(state, numbers);
    };
  }

  /** „Verschieben“, see {@link moveObjects}. */
  moveObjects(
    entityIds: string[],
    offset: [number, number],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      alsoStairs(
        entityIds,
        (ids) => moveObjects(ids, offset),
        (ids) => moveStairs(ids, offset),
      ),
      "Verschieben",
      "Die Bauteile wurden nicht verschoben",
    );
  }

  /** „Ecke verschieben“, see {@link moveCorner}. */
  moveCorner(move: CornerMove): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(moveCorner(move), "Ecke verschieben", "Die Ecke wurde nicht verschoben");
  }

  /** „Wand teilen“, see {@link splitWall}. */
  splitWall(split: WallSplit): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(splitWall(split), "Wand teilen", "Die Wand wurde nicht geteilt");
  }

  /**
   * The parameter list of `tool` like the kernel's, with the CAD Attributes and Storeys of the
   * open project as options (see {@link toolParameterList}); an error for a tool without
   * settings, like the core.
   */
  parameterList(tool: string): Promise<Result<ParameterDefinition[], ErrorMessage>> {
    return this.#query((project) => parameterList(project.state, tool));
  }

  /**
   * The values of the walls `entityIds`, merged like the core: thickness, Reference Side and
   * height from their scene data and mesh, the rest from what the mock was given, at first
   * a wall with direct thickness, without Building Material, on `layer-001`. Of slabs and of
   * windows (#332) likewise, with their lists.
   */
  objectParameters(entityIds: string[]): Promise<Result<ObjectParameter[], ErrorMessage>> {
    return this.#query((project) => objectParameters(project.state, entityIds));
  }

  /**
   * The values of the components `entityIds` on the branch `branch` (#385), like
   * {@link objectParameters} of the state of its last commit (see {@link MockProject.branchState}).
   */
  branchObjectParameters(
    branch: string,
    entityIds: string[],
  ): Promise<Result<ObjectParameter[], ErrorMessage>> {
    return this.#query((project) => {
      const state = project.branchState(branch);
      return typeof state === "string" ? failure(state) : objectParameters(state, entityIds);
    });
  }

  /**
   * The parameter list of `tool` like {@link parameterList}, with the CAD Attributes and Storeys
   * of the last commit of the branch `branch` as options (#472).
   */
  branchParameterList(
    branch: string,
    tool: string,
  ): Promise<Result<ParameterDefinition[], ErrorMessage>> {
    return this.#query((project) => {
      const state = project.branchState(branch);
      return typeof state === "string" ? failure(state) : parameterList(state, tool);
    });
  }

  /** The CAD Attributes of the last commit of `branch` like {@link cadAttributes} (#472). */
  branchCadAttributes(branch: string): Promise<Result<CadAttributeList[], ErrorMessage>> {
    return this.#query((project) => {
      const state = project.branchState(branch);
      return typeof state === "string" ? failure(state) : cadAttributes(state);
    });
  }

  /** „Einstellungen ändern“, see {@link changeParameters}. */
  changeObjectParameters(
    entityIds: string[],
    settings: ParameterSetting[],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const all = (is: (state: MockProjectState, id: string) => boolean) =>
      entityIds.length > 0 &&
      this.#project !== null &&
      entityIds.every((id) => is(this.#project!.state, id));
    const change = all(isOpening)
      ? changeOpenings
      : all(isOpeningOrPart)
        ? changeParts
        : all(isSlab)
          ? changeSlabs
          : changeParameters;
    return this.#apply(
      alsoStairs(
        entityIds,
        (ids) => changeWithBaseStorey(ids, settings, change) ?? change(ids, settings),
        (ids) => changeStairs(ids, settings),
        false,
      ),
      "Einstellungen ändern",
      "Die Einstellungen wurden nicht geändert",
    );
  }

  /**
   * „Spritze“ with the saved presets of the tool that draws the component, see
   * {@link sprayToolPresets}; an error for one no tool draws, like the core.
   */
  sprayToolPresets(entityId: string): Promise<Result<ChangeResult, ErrorMessage>> {
    const kind = this.#project === null ? undefined : kindOf(this.#project, entityId);
    if (kind !== undefined && MOCK_PRESET_TOOLS[kind] === undefined) {
      return error(`Das Werkzeug „${kind}“ hat keine Einstellungen.`);
    }
    if (this.#project !== null && isOpening(this.#project.state, entityId)) {
      return this.#apply(
        sprayOpening(
          entityId,
          this.#toolPresets.get(isDoor(this.#project.state, entityId) ? "door" : "window") ?? {},
        ),
        "Spritze",
        "Die Voreinstellung wurde nicht übertragen",
      );
    }
    if (this.#project !== null && isSlab(this.#project.state, entityId)) {
      return this.#apply(
        spraySlab(entityId, this.#toolPresets.get("slab") ?? {}),
        "Spritze",
        "Die Voreinstellung wurde nicht übertragen",
      );
    }
    if (this.#project !== null && isStair(this.#project.state, entityId)) {
      return this.#apply(
        sprayStair(entityId, this.#toolPresets.get("stair") ?? {}),
        "Spritze",
        "Die Voreinstellung wurde nicht übertragen",
      );
    }
    return this.#apply(
      sprayToolPresets(entityId, this.#toolPresets.get("wall") ?? {}),
      "Spritze",
      "Die Voreinstellung wurde nicht übertragen",
    );
  }

  /**
   * The Project Settings of the open project: name and units from its state, the project
   * info from what „Projekt-Einstellungen ändern“ gave it, at first none.
   */
  projectSettings(): Promise<Result<ProjectSettings, ErrorMessage>> {
    return this.#query((project) => {
      const values = projectSettingValues(project.state.project, project.state.projectInfo);
      return {
        parameters: structuredClone(MOCK_PROJECT_SETTINGS_PARAMETERS),
        values: MOCK_PROJECT_SETTINGS_PARAMETERS.map(({ key }) => ({
          key,
          value: values[key] ?? null,
          varied: false,
        })),
      };
    });
  }

  /** „Projekt-Einstellungen ändern“, see {@link changeProjectSettings}. */
  changeProjectSettings(settings: ParameterSetting[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      changeProjectSettings(settings),
      "Projekt-Einstellungen ändern",
      "Die Projekt-Einstellungen wurden nicht geändert",
    );
  }

  /**
   * The CAD Attributes of the open project, one list per kind like the core's: the mock's
   * Layers, Building Materials and Assemblies, no Criteria Set (and what „Attribute ändern“
   * made of them), each with how many walls of the scenes use it; the Pen Sets and Surfaces
   * with the supplied ones of {@link MOCK_SUPPLIED}.
   */
  cadAttributes(): Promise<Result<CadAttributeList[], ErrorMessage>> {
    return this.#query((project) => cadAttributes(project.state));
  }

  /** „Attribute ändern“, one Undo Step `stepName`, see {@link changeCadAttributes}. */
  changeCadAttributes(
    edits: CadAttributeEdit[],
    stepName?: string | null,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      changeCadAttributes(edits),
      stepName ?? "Attribute ändern",
      "Die Attribute wurden nicht geändert",
    );
  }

  /**
   * The Werkzeug-Voreinstellungen of `tool` (see {@link MOCK_PRESET_TOOLS}), as saved in the
   * mock, else the core's standard values: of the wall 2.80 m high, 0.24 m thick, centre,
   * straight, on `layer-001`; of the slab (#303) 0.25 m thick on `layer-001`; of the window
   * (#331) 1.00 × 1.25 m, 0.90 m above the floor, exterior left, on `layer-001`.
   */
  toolPresets(tool: string): Promise<Result<ParameterSetting[], ErrorMessage>> {
    return this.#query(() => {
      const presets = MOCK_PRESET_TOOLS[tool];
      if (presets === undefined) {
        return failure(`Das Werkzeug „${tool}“ hat keine Einstellungen.`);
      }
      const saved = this.#toolPresets.get(tool) ?? {};
      return presets.presetParameters.map(({ key }) => ({
        key,
        value: key in saved ? (saved[key] ?? null) : (presets.standard[key] ?? null),
      }));
    });
  }

  /** Whether presets of `tool` are saved in the mock, from its state or by `saveToolPresets`. */
  hasSavedToolPresets(tool: string): Promise<Result<boolean, ErrorMessage>> {
    if (MOCK_PRESET_TOOLS[tool] === undefined) {
      return error(`Das Werkzeug „${tool}“ hat keine Einstellungen.`);
    }
    return Promise.resolve({
      status: "ok",
      data: Object.keys(this.#toolPresets.get(tool) ?? {}).length > 0,
    });
  }

  /**
   * Saves `settings` into the presets of `tool`; like the core, the description and an
   * unknown key are an error, and a Surface of all sides beside that of a side goes to the
   * sides without one ({@link surfacesBySide}).
   */
  saveToolPresets(tool: string, settings: ParameterSetting[]): Promise<Result<null, ErrorMessage>> {
    const presets = MOCK_PRESET_TOOLS[tool];
    if (presets === undefined) {
      return error(`Das Werkzeug „${tool}“ hat keine Einstellungen.`);
    }
    if (settings.some(({ key }) => key === MOCK_DESCRIPTION)) {
      return error(
        `invalid change: ${MOCK_DESCRIPTION} belongs to one component and is no preset of a wall`,
      );
    }
    const unknown = settings.find(
      (setting) => !presets.parameters.some(({ key }) => key === setting.key),
    );
    if (unknown !== undefined) {
      return error(`invalid change: ${unknown.key} is no parameter of a ${tool}`);
    }
    for (const setting of settings) {
      const message =
        setting.key === MOCK_RENOVATION_STATUS ? renovationStatusError(setting) : null;
      if (message !== null) {
        return error(message);
      }
    }
    const saved = { ...this.#toolPresets.get(tool) };
    for (const { key, value } of surfacesBySide(settings, presets.sides)) {
      saved[key] = value;
    }
    this.#toolPresets.set(tool, saved);
    return Promise.resolve({ status: "ok", data: null });
  }

  undo(): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#result((project) => project.undo());
  }

  redo(): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#result((project) => project.redo());
  }

  /** „Löschen“, see {@link deleteObjects}. */
  deleteObjects(entityIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      alsoStairs(entityIds, deleteObjects, deleteStairs),
      "Löschen",
      "Die Bauteile wurden nicht gelöscht",
    );
  }

  /** „Schnittpunkt“, see {@link joinCorners}. */
  joinCorners(wallIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      joinCorners(wallIds),
      "Schnittpunkt",
      "Die Wände wurden nicht zum Schnittpunkt geführt",
    );
  }

  modelCommit(title: string, description: string): Promise<Result<ModelCommit, ErrorMessage>> {
    return this.#query((project) => {
      const made = this.#commit(project, title, description);
      return typeof made === "string" ? failure(made) : made;
    });
  }

  /**
   * A Model Commit of the state of `project` with the checks of the core: the commit, or the
   * core's message for why there is none.
   */
  #commit(project: MockProject, title: string, description: string): ModelCommit | string {
    const contents = this.#folders.get(project.folder);
    const workingChanges =
      contents !== undefined && "project" in contents && contents.workingChanges;
    const { project: state } = project.state;
    if (title.trim() === "") {
      return "Ein Model Commit braucht einen Titel.";
    }
    const blocked = commitBlocked(project.checked);
    if (blocked !== null) {
      return blocked;
    }
    if (workingChanges !== true) {
      return "Keine Änderungen";
    }
    const missing = this.#missingAuthorSettings;
    if (missing.length > 0) {
      const verb = missing.length === 1 ? "fehlt" : "fehlen";
      return `Für den Autor des Model Commits ${verb} in der Git-Konfiguration ${missing.join(" und ")}.`;
    }
    this.#folders.set(project.folder, {
      project: state,
      workingChanges: false,
      components: project.components === undefined ? undefined : [...project.components],
      stairs: project.state.stairs,
    });
    const commitId = this.#nextCommitId();
    project.committed(commitId, title, description);
    return { commitId };
  }

  /** The Working Changes since the last Model Commit (#357), see `mock/WorkingChanges.ts`. */
  workingChanges(): Promise<Result<WorkingChanges, ErrorMessage>> {
    return this.#query((project) => project.workingChanges());
  }

  /** The Compare Mode of a floor plan (#386, #394), see {@link MockProject.compareScene}. */
  compareScene(
    storeyId: string,
    base: CompareBase,
    branch: string | null,
    savedView: string | null,
  ): Promise<Result<CompareScene, ErrorMessage>> {
    return this.#query((project) =>
      orFailure(project.compareScene(storeyId, base, branch, savedView)),
    );
  }

  /** The Compare Mode of the 3D view (#390), see {@link MockProject.compareModelScene}. */
  compareModelScene(
    base: CompareBase,
    branch: string | null,
  ): Promise<Result<CompareModelScene, ErrorMessage>> {
    return this.#query((project) => orFailure(project.compareModelScene(base, branch)));
  }

  /** The Model Branches of the open project (#360), see {@link MockProject.branches}. */
  branches(): Promise<Result<ModelBranch[], ErrorMessage>> {
    return this.#query((project) => project.branches());
  }

  /**
   * „Neuer Branch“ (#360), see {@link MockProject.createBranch}: like the core, the branch gets
   * a first commit of its own for its Branch Code (#455).
   */
  createBranch(
    name: string,
    code: string | null,
  ): Promise<Result<ModelBranch[], ErrorMessage>> {
    // A caller without a code (the Golden Files of the other scenarios) takes the suggestion.
    const given = code ?? null;
    return this.#query((project) => {
      const branches = project.createBranch(name, given);
      if (typeof branches === "string") {
        return failure(branches);
      }
      project.recordBranchCode(this.#nextCommitId(), name, given);
      this.#reportAll("createBranch", project.answer());
      return project.branches();
    });
  }

  /** The code the dialog „Neuer Branch“ suggests (#455), see {@link MockProject.suggestBranchCode}. */
  suggestBranchCode(name: string): Promise<Result<BranchCodeSuggestion, ErrorMessage>> {
    return this.#query((project) => project.suggestBranchCode(name));
  }

  /** Why a code cannot be used (#455), see {@link MockProject.checkBranchCode}. */
  checkBranchCode(
    code: string,
    ownBranch: string | null,
  ): Promise<Result<string | null, ErrorMessage>> {
    return this.#query((project) => project.checkBranchCode(code, ownBranch));
  }

  /** „Kürzel ändern…“ (#455), see {@link MockProject.changeBranchCode}. */
  setBranchCode(name: string, code: string): Promise<Result<ModelBranch[], ErrorMessage>> {
    return this.#query((project) => {
      const branches = project.changeBranchCode(this.#nextCommitId(), name, code);
      return typeof branches === "string" ? failure(branches) : branches;
    });
  }

  /** The ID of the next commit the mock makes. */
  #nextCommitId(): string {
    this.#commitCount += 1;
    return this.#commitCount.toString(16).padStart(40, "0");
  }

  /**
   * „Branch hier anlegen“ (#362), see {@link MockProject.createBranchAt}: like the core, the
   * new branch becomes the current one as with {@link switchBranch}, with its rules for
   * Working Changes and `choice`; it does not stay if the switch does not take place.
   */
  createBranchAt(
    name: string,
    code: string | null,
    commitId: string,
    choice: SwitchChoice | null = null,
  ): Promise<Result<ProjectState, ErrorMessage>> {
    const given = code ?? null;
    return this.#query((project) => {
      const branches = project.createBranchAt(name, given, commitId);
      if (typeof branches === "string") {
        return failure(branches);
      }
      const state = this.#switch(project, name, choice);
      if (state instanceof Failure) {
        project.deleteBranch(name);
        return state;
      }
      project.recordBranchCode(this.#nextCommitId(), name, given);
      this.#reportAll("createBranch", state);
      return state;
    });
  }

  /** The history of the open project (#362), see {@link MockProject.history}. */
  history(offset: number, limit: number): Promise<Result<HistoryCommit[], ErrorMessage>> {
    return this.#query((project) => project.history(offset, limit));
  }

  /**
   * „Wechseln“ (#360), see {@link MockProject.switchBranch}: like the core, an open AI Change
   * Set lapses once the switch is made (a refused one keeps it) and the Zwischenablage stays.
   * With Working Changes, `choice` (#361) commits them first (a failing commit cancels the
   * switch) or discards them.
   */
  switchBranch(
    name: string,
    choice: SwitchChoice | null = null,
  ): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => {
      const current = project.branches().find((branch) => branch.current)?.name;
      const state = this.#switch(project, name, choice);
      if (!(state instanceof Failure) && current !== name) {
        this.#reportAll("switchBranch", state);
      }
      return state;
    });
  }

  /** {@link switchBranch} in `project`. */
  #switch(project: MockProject, name: string, choice: SwitchChoice | null): ProjectState | Failure {
    const current = project.branches().find((branch) => branch.current)?.name;
    const other = current !== name && project.branches().some((branch) => branch.name === name);
    if (other && choice !== null && project.hasWorkingChanges()) {
      if (choice.kind === "discard") {
        project.discardWorkingChanges();
      } else {
        const made = this.#commit(project, choice.title, choice.description);
        if (typeof made === "string") {
          return failure(made);
        }
      }
    }
    const state = project.switchBranch(name);
    if (typeof state === "string") {
      return failure(state);
    }
    if (other) {
      this.#ai.discardSet();
    }
    return state;
  }

  /**
   * The answer to the question about the Working Changes of the current branch from before the
   * ID system (#465), see {@link MockProject.migrateCurrentBranch}: like the core, `choice`
   * commits or discards them first, as on a switch of branch.
   */
  migrateCurrentBranch(
    choice: SwitchChoice | null = null,
  ): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => {
      if (choice !== null && project.hasWorkingChanges()) {
        if (choice.kind === "discard") {
          project.discardWorkingChanges();
        } else {
          const made = this.#commit(project, choice.title, choice.description);
          if (typeof made === "string") {
            return failure(made);
          }
        }
      }
      const state = project.migrateCurrentBranch(this.#nextCommitId());
      if (typeof state === "string") {
        return failure(state);
      }
      this.#reportAll("migrateBranch", state);
      return state;
    });
  }

  /** „Löschen“ of a branch (#361), see {@link MockProject.deleteBranch}. */
  deleteBranch(name: string): Promise<Result<ModelBranch[], ErrorMessage>> {
    return this.#query((project) => {
      const branches = project.deleteBranch(name);
      if (typeof branches === "string") {
        return failure(branches);
      }
      // A new branch of this name is another one (#585).
      this.#viewBranches.get(project.folder)?.forEach((views) => views.delete(name));
      return branches;
    });
  }

  /** How many commits of a branch stand in no other one (#361), see {@link MockProject.unmergedCommits}. */
  unmergedCommits(name: string): Promise<Result<number, ErrorMessage>> {
    return this.#query((project) => {
      const count = project.unmergedCommits(name);
      return count === null ? failure(branchMissing(name)) : count;
    });
  }

  /**
   * „Von GitHub öffnen“ (#407): clones the repository at `address` into `folder`, a folder
   * without files, and opens the project on the standard branch (`main`, else the first one by
   * name) as „Projekt öffnen“ does. Only a repository a project was connected with or pushed to
   * is known; any other address cannot be reached. A repository without a commit holds no
   * Formwerk project, and nothing changes then, as with a folder that is not empty.
   */
  cloneProject(address: string, folder: string): Promise<Result<ProjectState, ErrorMessage>> {
    if (this.#offline) {
      return error(REMOTE_UNREACHABLE);
    }
    const contents = this.#folders.get(folder);
    if (contents !== undefined && ("project" in contents || contents.files.length > 0)) {
      return error(folderNotEmpty(folder));
    }
    const expired = this.#github.remoteRefusal(address.trim());
    if (expired !== null) {
      return error(expired);
    }
    const repository = this.#remotes.get(address.trim());
    if (repository === undefined) {
      return error(REMOTE_UNREACHABLE);
    }
    const branch = repository.branches.has("main") ? "main" : [...repository.branches.keys()].sort()[0];
    const tip = repository.commits.get(repository.branches.get(branch) ?? "");
    if (tip === undefined) {
      return error(`„${folder}“ ist kein Formwerk-Projekt: project.json und storeys.json fehlen.`);
    }
    const { state } = tip.commit;
    const project = { ...state.project, folder };
    this.#folders.set(folder, { project, workingChanges: false });
    // Opened first, which makes it the most recent project; the commits give its state then.
    void this.#open(project, state.attributes, "openProject");
    this.#project?.adoptClone(address.trim(), repository, branch);
    return Promise.resolve({ status: "ok", data: this.#project?.answer() ?? project });
  }

  /**
   * The Remote of the open project (#405), see {@link MockProject.remote}, with its page on
   * GitHub (#410).
   */
  remote(): Promise<Result<ProjectRemote | null, ErrorMessage>> {
    return this.#query((project) => {
      const remote = project.remote();
      const page = remote === null ? undefined : this.#github.page(remote.address);
      return remote === null || page === undefined ? remote : { ...remote, page };
    });
  }

  /**
   * „Mit Remote verbinden“ (#405), see {@link MockProject.connectRemote}: every address the mock
   * does not know yet is an empty repository.
   */
  connectRemote(address: string): Promise<Result<ModelBranch[], ErrorMessage>> {
    return this.#query((project) => {
      if (this.#offline) {
        return failure(REMOTE_UNREACHABLE);
      }
      const expired = this.#github.remoteRefusal(address.trim());
      if (expired !== null) {
        return failure(expired);
      }
      const repository = this.#remotes.get(address.trim()) ?? emptyRemote<MockCommit>();
      const branches = project.connectRemote(address.trim(), repository);
      if (typeof branches === "string") {
        return failure(branches);
      }
      this.#remotes.set(address.trim(), repository);
      return branches;
    });
  }

  /** Fetch (#405), see {@link MockProject.fetch}. */
  fetchRemote(): Promise<Result<ModelBranch[], ErrorMessage>> {
    return this.#query((project) =>
      orFailure(this.#remoteRefusal(project) ?? project.fetch()),
    );
  }

  /** Push (#405), see {@link MockProject.push}. */
  pushRemote(): Promise<Result<ModelBranch[], ErrorMessage>> {
    return this.#query((project) => orFailure(this.#remoteRefusal(project) ?? project.push()));
  }

  /**
   * Why the Remote of `project` cannot be reached now: without network, or on GitHub with a
   * token GitHub no longer takes (Story 7); `null` if it can.
   */
  #remoteRefusal(project: MockProject): string | null {
    return this.#offline
      ? REMOTE_UNREACHABLE
      : this.#github.remoteRefusal(project.remote()?.address ?? null);
  }

  /**
   * Pull (#406), see {@link MockProject.pull}: like the core, `choice` commits or discards the
   * Working Changes first, as on a switch of branch, and an open AI Change Set lapses on a
   * fast-forward.
   */
  pullRemote(choice: SwitchChoice | null = null): Promise<Result<PullOutcome, ErrorMessage>> {
    return this.#query((project) => {
      const refusal = project.pullRefusal();
      if (refusal !== null) {
        return failure(refusal);
      }
      if (choice !== null && project.hasWorkingChanges()) {
        if (choice.kind === "discard") {
          project.discardWorkingChanges();
        } else {
          const made = this.#commit(project, choice.title, choice.description);
          if (typeof made === "string") {
            return failure(made);
          }
        }
      }
      const unreachable = this.#remoteRefusal(project);
      if (unreachable !== null && !project.hasWorkingChanges()) {
        return failure(unreachable);
      }
      const pulled = project.pull();
      if (typeof pulled === "string") {
        return failure(pulled);
      }
      if (pulled.kind !== "upToDate") {
        this.#reportComputing("pull");
      }
      if (pulled.kind === "fastForwarded") {
        this.#ai.discardSet();
        this.#reportAll("pull", pulled.project);
      }
      return pulled;
    });
  }

  /**
   * „Branch aktualisieren“ (#459), see {@link MockProject.updateBranch}: like the core, the
   * Fetch of a project with a Remote out of reach is refused after the checks before it.
   */
  updateBranch(): Promise<Result<MergeState, ErrorMessage>> {
    return this.#query((project) => {
      const refusal = project.updateRefusal();
      if (refusal !== null) {
        return failure(refusal);
      }
      const unreachable = project.remote() === null ? null : this.#remoteRefusal(project);
      if (unreachable !== null) {
        return failure(unreachable);
      }
      this.#reportComputing("updateBranch");
      return orFailure(project.updateBranch());
    });
  }

  /**
   * For tests (#405): with `offline`, every Remote is out of reach, as without network, and
   * Push, Fetch and „Verbinden“ answer „Keine Verbindung zu GitHub“.
   */
  setOffline(offline: boolean): void {
    this.#offline = offline;
  }

  /**
   * For tests (#405): a second computer pushes a Model Commit `title` by `author` to the branch
   * `branch` of the repository at `address`, with the state of the commit before it and the
   * `walls` it drew and the `savedViews` it made (#579) on top, each as „Wand anlegen“ and „Saved
   * View anlegen“ do with the numbers of that commit (#463); a Fetch of a project connected with it brings it. Returns the ID of the commit.
   */
  commitOnRemote(
    address: string,
    branch: string,
    title: string,
    author: string,
    walls: NewWall[] = [],
    savedViews: NewSavedView[] = [],
  ): string {
    const repository = this.#remotes.get(address);
    const tip = repository?.branches.get(branch);
    const before = tip === undefined ? undefined : repository?.commits.get(tip);
    if (repository === undefined || before === undefined) {
      throw new Error(`„${address}“ has no branch „${branch}“ in the mock.`);
    }
    let { state } = before.commit;
    let numbers: MockIdNumbers = before.commit.numbers ?? {
      wall: 0,
      slab: 0,
      storey: 0,
      attributes: new Map(),
    };
    const changes = [
      ...walls.map((wall) => createWall(wall)),
      ...savedViews.map((savedView) => createSavedView(savedView)),
    ];
    for (const change of changes) {
      const outcome = change(state, numbers);
      if (outcome.status !== "changed") {
        throw new Error(`A change of „${title}“ is not made in the mock.`);
      }
      state = outcome.state;
      numbers = { ...numbers, ...outcome.numbers, attributes: numbers.attributes };
    }
    this.#commitCount += 1;
    const id = this.#commitCount.toString(16).padStart(40, "0");
    repository.commits.set(id, {
      commit: { ...before.commit, id, parents: [before.commit.id], state, numbers },
      entry: {
        ...before.entry,
        id,
        parents: [before.commit.id],
        title,
        description: "",
        warnings: [],
        author,
        time: before.entry.time + 60,
      },
    });
    repository.branches.set(branch, id);
    return id;
  }

  /** „In <aktuell> mergen“ (#363), see {@link MockProject.mergeStart}. */
  mergeStart(source: string): Promise<Result<MergeState, ErrorMessage>> {
    return this.#query((project) => orFailure(project.mergeStart(source)));
  }

  /** The merge that runs (#363), see {@link MockProject.mergeState}. */
  mergeState(): Promise<Result<MergeState | null, ErrorMessage>> {
    return this.#query((project) => {
      const merge = project.mergeState();
      return merge === null ? null : this.#pushing(merge);
    });
  }

  /** Answers an entry of the merge (#363), see {@link MockProject.mergeAnswer}. */
  mergeAnswer(key: string, answer: MergeAnswer): Promise<Result<MergeState, ErrorMessage>> {
    return this.#query((project) => this.#pushingOr(project.mergeAnswer(key, answer)));
  }

  /** „Alle behalten“ (#363). */
  mergeKeepAll(): Promise<Result<MergeState, ErrorMessage>> {
    return this.#query((project) => this.#pushingOr(project.mergeKeepAll()));
  }

  /** „Alle ohne Widerspruch übernehmen“ (#363). */
  mergeTakeAllWithoutConflict(): Promise<Result<MergeState, ErrorMessage>> {
    return this.#query((project) => this.#pushingOr(project.mergeTakeAllWithoutConflict()));
  }

  /** Repairs a component in the result of the merge (#369), see {@link MockProject.mergeFix}. */
  mergeFix(entityId: string, fix: MergeFix): Promise<Result<MergeState, ErrorMessage>> {
    return this.#query((project) => this.#pushingOr(project.mergeFix(entityId, fix)));
  }

  /** `merge` with whether its finish pushes (#464): one of „In main mergen“ with a Remote. */
  #pushing(merge: MergeState): MergeState {
    return this.#intoMain !== null &&
      merge.target === "main" &&
      merge.source === this.#intoMain.source
      ? { ...merge, pushes: true }
      : merge;
  }

  /** {@link #pushing} for an answer of the merge, or the core's message as a failure. */
  #pushingOr(merge: MergeState | string): MergeState | Failure {
    return typeof merge === "string" ? failure(merge) : this.#pushing(merge);
  }

  /**
   * „In main mergen“ (#464), like `merge_into_main_start` of the core: on `main` with a
   * Remote, a Fetch first, then `main` comes up to `origin/main` (a fast-forward, or the Pull
   * with moving up first when `main` has commits of its own), then the merge of `source` with
   * the answers kept from an earlier try; without a Remote or on another branch the merge of
   * {@link mergeStart}.
   */
  mergeIntoMainStart(source: string): Promise<Result<MergeIntoMain, ErrorMessage>> {
    return this.#query((project) => {
      const current = project.branches().find((branch) => branch.current)?.name;
      if (current !== "main" || project.remote() === null) {
        this.#intoMain = null;
        const merge = project.mergeStart(source);
        return typeof merge === "string" ? failure(merge) : { kind: "merging", merge, rejected: 0 };
      }
      if (project.mergeState() !== null) {
        return failure(MERGE_RUNS);
      }
      if (project.hasWorkingChanges()) {
        return failure(MERGE_BLOCKED);
      }
      const unreachable = this.#remoteRefusal(project);
      if (unreachable !== null) {
        return failure(unreachable);
      }
      project.fetch();
      this.#reportComputing("startMerge");
      return orFailure(this.#startIntoMain(project, source, "startMerge"));
    });
  }

  /**
   * After the Fetch: `main` up to `origin/main`, reported as `action` if there is one, then the
   * merge of `source` into it.
   */
  #startIntoMain(
    project: MockProject,
    source: string,
    action?: ProgressAction,
  ): MergeIntoMain | string {
    const upstream = project.branches().find((branch) => branch.current)?.upstream;
    if (upstream !== undefined && upstream !== null && upstream.behind > 0) {
      const pulled = project.pull();
      if (typeof pulled === "string") {
        return pulled;
      }
      if (pulled.kind === "merging") {
        return { kind: "pulling", merge: pulled.merge, moved: pulled.moved };
      }
      this.#ai.discardSet();
      if (action !== undefined && pulled.kind === "fastForwarded") {
        this.#reportAll(action, pulled.project);
      }
    }
    const started = project.mergeStart(source);
    if (typeof started === "string") {
      return started;
    }
    if (this.#intoMain?.source !== source) {
      this.#intoMain = { source, answers: NO_ANSWERS, rejected: 0 };
    }
    const { answers, rejected } = this.#intoMain;
    giveAnswers(
      {
        answer: (key, answer) => project.mergeAnswer(key, answer),
        keepAll: () => project.mergeKeepAll(),
        fix: (entityId, fix) => project.mergeFix(entityId, fix),
      },
      answers,
    );
    const merge = project.mergeState() ?? started;
    return { kind: "merging", merge: this.#pushing(merge), rejected };
  }

  /**
   * „Merge abschließen“ of „In main mergen“ (#464), like `merge_into_main_finish` of the core:
   * the merge commit and at once the Push of `main`. Has someone pushed `main` meanwhile (the
   * Remote moved on since the Fetch), the Push is refused: nothing stays of the merge commit,
   * `main` comes up to the new state and the merge runs again with the old answers, finishing
   * by itself without new open entries; after three refused Pushes, or with the Remote out of
   * reach, `main` stays as before the merge. A merge whose finish does not push finishes as
   * {@link mergeFinish} does.
   */
  mergeIntoMainFinish(): Promise<Result<MergeIntoMain, ErrorMessage>> {
    return this.#query((project) => {
      const merge = project.mergeState();
      const intoMain = this.#intoMain;
      if (merge === null || intoMain === null || this.#pushing(merge).pushes !== true) {
        const finished = this.#finishMerge(project);
        if (typeof finished === "string") {
          return failure(finished);
        }
        this.#intoMain = null;
        this.#reportAll("finishMerge", finished);
        return { kind: "finished", project: finished };
      }
      for (let tries = 1; ; tries++) {
        const running = project.mergeState();
        // A step open or an error in the result: refused as the merge commit refuses it.
        if (running?.result?.canFinish !== true) {
          const refused = this.#finishMerge(project);
          return typeof refused === "string"
            ? failure(refused)
            : { kind: "finished", project: refused };
        }
        if (tries === 1) {
          // The core loads the merged project before the first Push and reports it then, and no
          // later try; the mock has it only after the Push, so it counts the state before.
          this.#reportAll("finishMerge", project.answer());
        }
        this.#beforeMergePush?.();
        const unreachable = this.#remoteRefusal(project);
        if (unreachable !== null) {
          project.mergeAbort();
          this.#intoMain = null;
          return failure(`${NOT_FINISHED} ${unreachable}`);
        }
        if (!project.remoteMovedOn()) {
          const finished = this.#finishMerge(project);
          if (typeof finished === "string") {
            return failure(finished);
          }
          project.push();
          this.#intoMain = null;
          return { kind: "finished", project: finished };
        }
        // Refused: nothing stays of the merge commit, `main` as before the merge.
        project.mergeAbort();
        intoMain.rejected += 1;
        intoMain.answers = answersOf(running);
        if (intoMain.rejected >= MAX_REFUSED_PUSHES) {
          this.#intoMain = null;
          return failure(REFUSED_THRICE);
        }
        project.fetch();
        const again = this.#startIntoMain(project, intoMain.source);
        if (typeof again === "string") {
          this.#intoMain = null;
          return failure(`${NOT_FINISHED} ${again}`);
        }
        if (again.kind !== "merging" || again.merge.result?.canFinish !== true) {
          return again;
        }
      }
    });
  }

  /**
   * For tests (#464): `hook` runs between the merge commit of „In main mergen“ and each of its
   * Pushes, e.g. {@link commitOnRemote} as if someone pushed `main` while this one merged;
   * `null` takes it back.
   */
  beforeMergePush(hook: (() => void) | null): void {
    this.#beforeMergePush = hook;
  }

  /**
   * „Merge abschließen“ (#363), see {@link MockProject.mergeFinish}: like the core, an open AI
   * Change Set lapses.
   */
  mergeFinish(): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => {
      const state = this.#finishMerge(project);
      if (typeof state === "string") {
        return failure(state);
      }
      this.#reportAll("finishMerge", state);
      return state;
    });
  }

  /** The merge commit of {@link mergeFinish}; the core's message if it is refused. */
  #finishMerge(project: MockProject): ProjectState | string {
    const merge = project.mergeState();
    if (merge?.result?.canFinish === true) {
      this.#ai.discardSet();
    }
    const commitId = (this.#commitCount + 1).toString(16).padStart(40, "0");
    const state = project.mergeFinish(commitId);
    if (typeof state === "string") {
      return state;
    }
    this.#commitCount += 1;
    const moved = project.movedIds;
    this.#renameViewBranches(project, (id) => moved.find(({ from }) => from === id)?.to ?? id);
    return state;
  }

  /** The 3D view of a Model Branch (#393), see {@link MockProject.branchModelScene}. */
  branchModelScene(branch: string): Promise<Result<AllStoreysScene, ErrorMessage>> {
    return this.#query((project) => orFailure(project.branchModelScene(branch)));
  }

  /**
   * The Comment Threads of a Model Branch (#393): those of the state of its last commit (see
   * {@link MockProject.branchState}).
   */
  branchCommentThreads(branch: string): Promise<Result<CommentThread[], ErrorMessage>> {
    return this.#query((project) => {
      const state = project.branchState(branch);
      return typeof state === "string" ? failure(state) : [...commentThreads(state)];
    });
  }

  /** The floor plan of a Storey on a Model Branch (#385), see {@link MockProject.branchScene}. */
  branchScene(
    branch: string,
    storeyId: string,
    savedView: string | null,
  ): Promise<Result<StoreyScene, ErrorMessage>> {
    return this.#query((project) => orFailure(project.branchScene(branch, storeyId, savedView)));
  }

  /** The floor plans of a Storey in the merge (#368), see {@link MockProject.mergeScene}. */
  mergeScene(storeyId: string): Promise<Result<MergeScenes, ErrorMessage>> {
    return this.#query((project) => orFailure(project.mergeScene(storeyId)));
  }

  /** The 3D view of a side of the merge (#379), see {@link MockProject.mergeModelScene}. */
  mergeModelScene(side: MergeSceneSide): Promise<Result<MergeModelScene | null, ErrorMessage>> {
    return this.#query((project) => orFailure(project.mergeModelScene(side)));
  }

  /** „Abbrechen“ (#363): forgets the merge, and what „In main mergen“ kept (#464). */
  mergeAbort(): Promise<void> {
    this.#project?.mergeAbort();
    this.#intoMain = null;
    return Promise.resolve();
  }

  /** „Geschosse ändern“, see {@link changeStoreys}. */
  changeStoreys(storeys: StoreyEntry[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      changeStoreys(storeys),
      "Geschosse ändern",
      "Die Geschosse wurden nicht geändert",
    );
  }

  /** „Bezugsseite ändern“, see {@link switchReferenceSides}. */
  switchReferenceSides(wallIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      switchReferenceSides(wallIds),
      "Bezugsseite ändern",
      "Die Bezugsseite wurde nicht geändert",
    );
  }

  /** „Auf Geschoss verschieben“ or „Auf Geschoss kopieren“, see {@link moveToStoreys}. */
  moveToStoreys(
    entityIds: string[],
    storeys: string[],
    copy: boolean,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      copiesAlsoStairs(
        entityIds,
        copy ? storeys.length : 0,
        (own, ids) => moveToStoreys(own, storeys, copy, ids),
        (own, ids) => stairsToStoreys(own, storeys, copy, ids),
      ),
      copy ? "Auf Geschoss kopieren" : "Auf Geschoss verschieben",
      copy
        ? "Die Auswahl wurde nicht auf die Geschosse kopiert"
        : "Die Auswahl wurde nicht auf das Geschoss verschoben",
    );
  }

  /** „Kopieren“ (#325) into the Zwischenablage of the open project, see {@link copyToClipboard}. */
  copyToClipboard(entityIds: string[]): Promise<Result<null, ErrorMessage>> {
    return this.#result((project) => {
      const copied = copyToClipboard(project.state, entityIds);
      if (typeof copied === "string") {
        return { status: "error", error: { message: copied } };
      }
      this.#clipboard = copied;
      return { status: "ok", data: null };
    });
  }

  /** The Comment Threads of the open project (#383), see `mock/Comments.ts`. */
  commentThreads(): Promise<Result<CommentThread[], ErrorMessage>> {
    return this.#query((project) =>
      commentThreads(project.state).map((thread) => {
        const issue = thread.issue ?? null;
        const known =
          issue === null
            ? null
            : this.#github.knownIssue(project.remote()?.address ?? null, issue.number);
        return issue === null || known === null
          ? thread
          : { ...thread, issue: { ...issue, title: known.title } };
      }),
    );
  }

  /** The Notes of the open project (#384), see `mock/Notes.ts`. */
  notes(): Promise<Result<Note[], ErrorMessage>> {
    return this.#query((project) => [...notes(project.state)]);
  }

  /**
   * „Notiz anlegen“ (#384), see {@link createNote}: by the author of the Git configuration,
   * now; without `user.name` the core's error.
   */
  createNote(title: string, text: string): Promise<Result<ChangeResult, ErrorMessage>> {
    if (this.#project !== null && this.#missingAuthorSettings.includes("user.name")) {
      return error(AUTHOR_NAME_MISSING);
    }
    const time = new Date().toISOString().replace(/\.\d+Z$/, "Z");
    return this.#apply(
      createNote(title, text, MOCK_AUTHOR, time),
      "Notiz anlegen",
      "Die Notiz wurde nicht angelegt",
    );
  }

  /** „Notiz ändern“ (#384), see {@link changeNote}. */
  changeNote(id: string, title: string, text: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(changeNote(id, title, text), "Notiz ändern", "Die Notiz wurde nicht geändert");
  }

  /** „Notiz löschen“ (#384), see {@link deleteNote}. */
  deleteNote(id: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(deleteNote(id), "Notiz löschen", "Die Notiz wurde nicht gelöscht");
  }

  /** „Saved View anlegen“ (#580), see {@link createSavedView}. */
  createSavedView(savedView: NewSavedView): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#result((project) => {
      const { ownOf = null } = savedView;
      const own = ownOf === null ? [] : project.viewSessions.ownOf(project.state.project, ownOf);
      return project.apply(
        typeof own === "string" ? () => invalid(own) : createSavedView(savedView, own),
        "Saved View anlegen",
        "Die Saved View wurde nicht angelegt",
      );
    });
  }

  /** Shows a Saved View, or a floor plan View (#583), with other settings for the session (#581). */
  changeSavedView(
    id: string,
    settings: SavedViewSetting[],
  ): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => {
      const refusal = project.viewSessions.set(project.state, id, settings);
      return refusal === null ? project.answer() : failure(refusal);
    });
  }

  /** „Saved View speichern“ (#581): what is unsaved of it, as one Undo Step. */
  saveSavedView(id: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      (state, numbers) =>
        this.#project?.viewSessions.save(id)(state, numbers) ??
        invalid(`invalid change: ${id} is no Saved View`),
      "Saved View speichern",
      "Die Saved View wurde nicht gespeichert",
    );
  }

  /** The Saved Views a switch loses something of, see {@link MockProject.unsavedLostAtCommit}. */
  unsavedLostAtCommit(commitId: string): Promise<Result<string[], ErrorMessage>> {
    return this.#query((project) => {
      const lost = project.unsavedLostAtCommit(commitId);
      return typeof lost === "string" ? failure(lost) : lost;
    });
  }

  /** „Eigene Einstellungen“ of a Saved View (#594). */
  useOwnSettings(id: string, kind: CadAttributeKind): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#ofKind((project) =>
      project.viewSessions.useOwn(project.state.project, id, kind, (change) =>
        project.apply(
          change,
          "Eigene Einstellungen",
          "Die Saved View bekam keine eigenen Einstellungen",
        ),
      ),
    );
  }

  /** „Als Kombination speichern…“ of a Saved View (#594). */
  saveAsCombination(
    id: string,
    kind: CadAttributeKind,
    names: string[],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#ofKind((project) =>
      project.viewSessions.saveAsCombination(project.state.project, id, kind, names, (change) =>
        project.apply(
          change,
          "Als Kombination speichern",
          "Die Kombination wurde nicht gespeichert",
        ),
      ),
    );
  }

  /**
   * What `answer` gives, a change of one kind of a Saved View (#594); blocked, the state has what
   * was unsaved again.
   */
  #ofKind(
    answer: (project: MockProject) => Result<ChangeResult, ErrorMessage>,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#result((project) => {
      const result = answer(project);
      return result.status === "ok" && result.data.status === "blocked"
        ? { status: "ok", data: { ...result.data, state: project.answer() } }
        : result;
    });
  }

  /** „Zurücksetzen“ of a Saved View (#581). */
  resetSavedView(id: string): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => {
      project.viewSessions.reset(id);
      return project.answer();
    });
  }

  /** Opens a Saved View (#583): the state has a scene of its own for it. */
  openSavedView(id: string): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => {
      const refusal = project.viewSessions.open(project.state.project, id);
      return refusal === null ? project.answer() : failure(refusal);
    });
  }

  /** Closes a Saved View (#583) and forgets what is unsaved of it. */
  closeSavedView(id: string): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => {
      project.viewSessions.close(id);
      return project.answer();
    });
  }

  /**
   * „Kommentar anlegen“ (#383), see {@link createComment}: by the author of the Git
   * configuration, now; without `user.name` (`MockBackendState.missingAuthorSettings`) the
   * core's error.
   */
  createComment(objectRefs: string[], text: string): Promise<Result<ChangeResult, ErrorMessage>> {
    if (this.#project !== null && this.#missingAuthorSettings.includes("user.name")) {
      return error(AUTHOR_NAME_MISSING);
    }
    const time = new Date().toISOString().replace(/\.\d+Z$/, "Z");
    return this.#apply(
      createComment(objectRefs, text, MOCK_AUTHOR, time),
      "Kommentar anlegen",
      "Der Kommentar wurde nicht angelegt",
    );
  }

  /** „Antworten“ (#387), see {@link replyToComment}; author and error as for {@link createComment}. */
  replyToComment(id: string, text: string): Promise<Result<ChangeResult, ErrorMessage>> {
    if (this.#project !== null && this.#missingAuthorSettings.includes("user.name")) {
      return error(AUTHOR_NAME_MISSING);
    }
    const time = new Date().toISOString().replace(/\.\d+Z$/, "Z");
    return this.#apply(
      replyToComment(id, text, MOCK_AUTHOR, time),
      "Antworten",
      "Die Antwort wurde nicht gespeichert",
    );
  }

  /** „Erledigt“ and „Wieder öffnen“ (#387), see {@link resolveComment}. */
  resolveComment(id: string, resolved: boolean): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      resolveComment(id, resolved),
      resolved ? "Kommentar erledigen" : "Kommentar wieder öffnen",
      "Der Kommentar wurde nicht geändert",
    );
  }

  /**
   * „Mit Issue verknüpfen“ (#414), see {@link linkCommentToIssue}: the issue must be in the
   * list read from GitHub last, as in the core.
   */
  linkCommentToIssue(id: string, number: number): Promise<Result<ChangeResult, ErrorMessage>> {
    const known =
      this.#project === null
        ? null
        : this.#github.knownIssue(this.#project.remote()?.address ?? null, number);
    if (this.#project !== null && known === null) {
      return error(`Das Issue #${number} steht nicht in der Liste von GitHub. Lade die Liste neu.`);
    }
    return this.#apply(
      linkCommentToIssue(id, known?.url ?? null),
      "Mit Issue verknüpfen",
      "Die Verknüpfung wurde nicht geändert",
    );
  }

  /** „Verknüpfung lösen“ (#414), see {@link linkCommentToIssue}. */
  unlinkCommentFromIssue(id: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      linkCommentToIssue(id, null),
      "Verknüpfung lösen",
      "Die Verknüpfung wurde nicht geändert",
    );
  }

  /**
   * *Als Issue anlegen* (#414): a new issue on GitHub of the thread `id` (see
   * {@link issueText}) and the link to it, as the core does.
   */
  async createIssueFromComment(id: string): Promise<Result<ChangeResult, ErrorMessage>> {
    const project = this.#project;
    if (project === null) {
      return error(NO_OPEN_PROJECT);
    }
    const thread = commentThreads(project.state).find((other) => other.id === id);
    if (thread === undefined) {
      return error(`${id} ist kein Kommentar des Projekts.`);
    }
    const { title, body } = issueText(thread);
    const created = this.#github.createIssue(
      project.remote()?.address ?? null,
      title,
      body,
      componentIds(project),
    );
    if (created.status === "error") {
      return created;
    }
    return this.#apply(
      linkCommentToIssue(id, created.data.url),
      "Mit Issue verknüpfen",
      "Die Verknüpfung wurde nicht geändert",
    );
  }

  /**
   * „Kopieren“ in a view on the branch `branch` (#389): the components of the state of its last
   * commit into the Zwischenablage, like {@link copyToClipboard} (see
   * {@link MockProject.branchState}).
   */
  branchCopyToClipboard(branch: string, entityIds: string[]): Promise<Result<null, ErrorMessage>> {
    return this.#result((project) => {
      const state = project.branchState(branch);
      const copied = typeof state === "string" ? state : copyToClipboard(state, entityIds);
      if (typeof copied === "string") {
        return { status: "error", error: { message: copied } };
      }
      this.#clipboard = copied;
      return { status: "ok", data: null };
    });
  }

  /** „Aus Branch übernehmen“ (#389), see {@link MockProject.takeOverFromBranch}. */
  takeOverFromBranch(
    branch: string,
    entityIds: string[],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#result((project) => {
      const result = project.takeOverFromBranch(branch, entityIds);
      if (result.status === "ok" && result.data.status === "accepted") {
        this.#reportAll("takeOver", result.data.state);
      }
      return result;
    });
  }

  /** „Einfügen“ (#325) on `storey`, see {@link pasteFromClipboard}. */
  pasteFromClipboard(storey: string): Promise<Result<ChangeResult, ErrorMessage>> {
    const clipboard = this.#clipboard;
    if (this.#project !== null && clipboard === null) {
      return error("Die Zwischenablage ist leer.");
    }
    return this.#apply(
      pasteFromClipboard(clipboard as MockClipboard, storey),
      "Einfügen",
      "Die Bauteile wurden nicht eingefügt",
    );
  }

  /**
   * „Nach Kriterien auswählen“ like the core, on what the mock knows of each component (see
   * `ComponentProperties.ts`), and only what the view shows (#593): the Saved View `savedView`
   * (#599), else the floor plan of `storey`, without both 3D. Invalid criteria are an error in the
   * kernel's words. Changes nothing.
   */
  selectByCriteria(
    criteria: Criterion[],
    storey: string | null,
    savedView: string | null,
  ): Promise<Result<string[], ErrorMessage>> {
    return this.#query((project) => {
      const { state } = project;
      const plans = project.plans();
      const display =
        savedView !== null
          ? project.displayOfSavedView(savedView)
          : storey === null
            ? null
            : (plans.storeys.get(storey) ?? plans.standard);
      if (typeof display === "string") {
        return failure(display);
      }
      for (const [index, criterion] of criteria.entries()) {
        const problem = criterionProblem(criterion);
        if (problem !== null) {
          return failure(`invalid criteria: criterion ${index + 1}: ${problem}`);
        }
      }
      const aliases = project.idAliases();
      const components = [
        ...drawnComponentProperties(state, aliases),
        ...undrawnProperties(withInherited(state), aliases),
      ];
      const known = new Set(components.map(({ entityId }) => entityId));
      const resolved = criteria.map((criterion) => withRecordId(criterion, aliases, known));
      // Like the core, only what the view shows: nothing on a hidden Layer (#171) and nothing its
      // Umbau-Filter (#326), an Override-Regel (#590) or a View Override (#591) hides; and nothing
      // locked.
      const isShown =
        display === null
          ? shownComponents(state, project.renovation, NO_LOOKS).inModel
          : shownComponents(
              withLayerStates(state, display.layers),
              display.renovation,
              overrideLooks(state, display.rules),
            ).inPlan;
      const locked = componentsOnLayers(state, (layer) => layer.values.locked === true);
      return components
        .filter(({ storeyId }) => storey === null || storeyId === storey)
        .filter(({ entityId }) => isShown(entityId) && !locked.has(entityId))
        .filter(({ properties }) =>
          resolved.every((criterion) => criterionHolds(criterion, properties)),
        )
        .map(({ entityId }) => entityId);
    });
  }

  /**
   * „Transformieren“ (see {@link transformObjects}): „Verschieben“, „Drehen“, „Spiegeln“ or
   * „Erhöhen“; with `copies` ≥ 1 the walls stay and copies are made instead, the Undo Step
   * „Kopieren“.
   */
  transformObjects(transform: ObjectTransform): Promise<Result<ChangeResult, ErrorMessage>> {
    const { step, notDone } = transformNames(transform, "Kopieren");
    return this.#apply(transformAlsoStairs(transform), step, notDone);
  }

  /**
   * „Multiplizieren“ like the orchestrator (#148): the copies of {@link transformObjects},
   * `copies` rounds of them in one change, the one Undo Step „Multiplizieren“; no copies are
   * its error.
   */
  multiplyObjects(transform: ObjectTransform): Promise<Result<ChangeResult, ErrorMessage>> {
    if (transform.copies === 0) {
      return error("Multiplizieren braucht mindestens eine Kopie.");
    }
    const { step, notDone } = transformNames(transform, "Multiplizieren");
    return this.#apply(transformAlsoStairs(transform), step, notDone);
  }

  /** „Stutzen“, see {@link trimWall}. */
  trimWall(trim: WallTrim): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(trimWall(trim), "Stutzen", "Die Wand wurde nicht gestutzt");
  }

  /** „Versetzen“, see {@link offsetWall}. */
  offsetWall(wallId: string, distance: number): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(offsetWall(wallId, distance), "Versetzen", "Die Wand wurde nicht versetzt");
  }

  /** „Anpassen“, see {@link adjustWalls}. */
  adjustWalls(adjust: WallAdjust): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(adjustWalls(adjust), "Anpassen", "Die Wände wurden nicht angepasst");
  }

  /** „Fenster anlegen“ (#331), see {@link createWindow}. */
  createWindow(window: NewWindow): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(createWindow(window), "Fenster anlegen", "Das Fenster wurde nicht angelegt");
  }

  /** „Tür anlegen“ (#335), see {@link createDoor}. */
  createDoor(door: NewDoor): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(createDoor(door), "Tür anlegen", "Die Tür wurde nicht angelegt");
  }

  /** „Treppe anlegen“ (#604), see {@link createStair}. */
  createStair(stair: NewStair): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(createStair(stair), "Treppe anlegen", "Die Treppe wurde nicht angelegt");
  }

  /** „Lauflinie bearbeiten“ (#610), named after its operation, see {@link editWalkingLine}. */
  editWalkingLine(edit: WalkingLineEdit): Promise<Result<ChangeResult, ErrorMessage>> {
    const [title, failure] = {
      insertPoint: ["Knick einfügen", "Der Knick wurde nicht eingefügt"],
      movePoint: [
        "Punkt der Lauflinie verschieben",
        "Der Punkt der Lauflinie wurde nicht verschoben",
      ],
      deletePoint: ["Knick löschen", "Der Knick wurde nicht gelöscht"],
    }[edit.operation.kind];
    return this.#apply(editWalkingLine(edit), title, failure);
  }

  /** „In Wand einpassen“ (#347), see {@link fitOpenings}. */
  fitOpenings(entityIds: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      fitOpenings(entityIds),
      "In Wand einpassen",
      "Die Öffnung wurde nicht in die Wand eingepasst",
    );
  }

  /** „Öffnung verschieben“ (#337), see {@link moveOpenings}. */
  moveOpenings(moves: OpeningMove[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      moveOpenings(moves),
      "Öffnung verschieben",
      "Die Öffnung wurde nicht verschoben",
    );
  }

  /** „Öffnung multiplizieren“ (#339), see {@link multiplyOpening}. */
  multiplyOpening(multiply: MultiplyOpening): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      multiplyOpening(multiply),
      "Öffnung multiplizieren",
      "Die Öffnung wurde nicht multipliziert",
    );
  }

  /** „In Typ übernehmen“ (#345), see {@link takeIntoType}. */
  takeIntoType(value: OpeningTypeValue): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      takeIntoType(value),
      "In Typ übernehmen",
      "Der Wert wurde nicht in den Typ übernommen",
    );
  }

  /** „Auf Typ zurücksetzen“ (#345), see {@link resetToType}. */
  resetToType(value: OpeningTypeValue): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      resetToType(value),
      "Auf Typ zurücksetzen",
      "Der Wert wurde nicht auf den Typ zurückgesetzt",
    );
  }

  /** „Als Typ speichern“ (#345), see {@link saveAsType}. */
  saveAsType(save: OpeningTypeSave): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(saveAsType(save), "Als Typ speichern", "Der Typ wurde nicht gespeichert");
  }

  /** „In andere Wand verschieben“ (#338), see {@link rehostOpening}. */
  rehostOpening(rehost: OpeningRehost): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      rehostOpening(rehost),
      "Öffnung in andere Wand verschieben",
      "Die Öffnung wurde nicht in die andere Wand verschoben",
    );
  }

  /** „In Block aufnehmen“ and „Aus Block lösen“ (#642), see {@link moveIntoBlock}. */
  moveIntoBlock(change: MoveIntoBlock): Promise<Result<ChangeResult, ErrorMessage>> {
    return change.hostRef === null
      ? this.#apply(moveIntoBlock(change), "Aus Block lösen", "Die Bauteile wurden nicht gelöst")
      : this.#apply(
          moveIntoBlock(change),
          "In Block aufnehmen",
          "Die Bauteile wurden nicht aufgenommen",
        );
  }

  /** The details of a window or door for „Detail fördern“ (#647), see {@link openingDetails}. */
  openingDetails(entityId: string): Promise<Result<OpeningDetailEntry[], ErrorMessage>> {
    return this.#query((project) => orFailure(openingDetails(project.state, entityId)));
  }

  /** „Detail fördern“ (#647), see {@link promotePart}. */
  promotePart(promotion: PartPromotion): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(promotePart(promotion), "Detail fördern", "Das Detail wurde nicht gefördert");
  }

  /** „Detail zurücknehmen“ (#647), see {@link demotePart}. */
  demotePart(entityId: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      demotePart(entityId),
      "Detail zurücknehmen",
      "Das Detail wurde nicht zurückgenommen",
    );
  }

  /** „Links/rechts spiegeln“ and „Aufschlag wechseln“ (#342), see {@link flipOpenings}. */
  flipOpenings(flip: OpeningFlip): Promise<Result<ChangeResult, ErrorMessage>> {
    return flip.flip === "hinge"
      ? this.#apply(
          flipOpenings(flip),
          "Links/rechts spiegeln",
          "Die Öffnung wurde nicht gespiegelt",
        )
      : this.#apply(
          flipOpenings(flip),
          "Aufschlag wechseln",
          "Der Aufschlag wurde nicht gewechselt",
        );
  }

  /** „Decke anlegen“ (#303), see {@link createSlab}. */
  createSlab(slab: NewSlab): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(createSlab(slab), "Decke anlegen", "Die Decke wurde nicht angelegt");
  }

  /** „Aussparung anlegen“ (#307), see {@link createSlabCutout}. */
  createSlabCutout(cutout: NewSlabCutout): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      createSlabCutout(cutout),
      "Aussparung anlegen",
      "Die Aussparung wurde nicht angelegt",
    );
  }

  /** „Umriss bearbeiten“ (#309), named after its operation, see {@link editSlabOutline}. */
  editSlabOutline(edit: SlabOutlineEdit): Promise<Result<ChangeResult, ErrorMessage>> {
    const [title, failure] = {
      insertPoint: ["Punkt einfügen", "Der Punkt wurde nicht eingefügt"],
      movePoint: ["Punkt verschieben", "Der Punkt wurde nicht verschoben"],
      deletePoint: ["Punkt löschen", "Der Punkt wurde nicht gelöscht"],
      addPolygon: ["Polygon addieren", "Das Polygon wurde nicht addiert"],
      subtractPolygon: ["Polygon abziehen", "Das Polygon wurde nicht abgezogen"],
      offsetEdge: ["Kante versetzen", "Die Kante wurde nicht versetzt"],
      offsetAll: ["Alle Kanten versetzen", "Die Kanten wurden nicht versetzt"],
      curveEdge: ["Kante krümmen", "Die Kante wurde nicht gekrümmt"],
      setEdgeAngle: ["Kantenwinkel setzen", "Der Kantenwinkel wurde nicht gesetzt"],
      setEdgeAngles: ["Kantenwinkel setzen", "Der Kantenwinkel wurde nicht gesetzt"],
    }[edit.operation.kind];
    return this.#apply(editSlabOutline(edit), title, failure);
  }

  /** „Decke aus Wänden“ (#317, Zauberstab), see {@link createSlabFromWalls}. */
  createSlabFromWalls(wand: SlabFromWalls): Promise<Result<ChangeResult, ErrorMessage>> {
    return wand.slabId == null
      ? this.#apply(createSlabFromWalls(wand), "Decke aus Wänden", "Die Decke wurde nicht angelegt")
      : this.#apply(
          createSlabFromWalls(wand),
          "Aussparung aus Wänden",
          "Die Aussparung wurde nicht angelegt",
        );
  }

  /**
   * „Gefälle setzen“, „Gefälle verschieben“, „Gefälle drehen“, „Gefälle löschen“ (#314), see
   * {@link editSlabSlope}.
   */
  editSlabSlope(edit: SlabSlopeEdit): Promise<Result<ChangeResult, ErrorMessage>> {
    const [step, notDone] = SLOPE_WORDING[edit.operation.kind];
    return this.#apply(editSlabSlope(edit), step, notDone);
  }

  /** „Wände anlegen“, see {@link createWalls}; drawn in the Saved View `savedView`, if any (#593). */
  createWalls(
    walls: NewWall[],
    chain: WallChain,
    savedView: string | null = null,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      this.#drawnIn(savedView, (seen) => createWalls(walls, chain, seen)),
      "Wände anlegen",
      "Die Wände wurden nicht angelegt",
    );
  }

  /** „Teilen“, see {@link splitObjects}. */
  splitObjects(
    entityIds: string[],
    line: [[number, number], [number, number]],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      splitObjects(entityIds, line),
      "Teilen",
      "Die Bauteile wurden nicht geteilt",
    );
  }

  /** „Kante krümmen“, see {@link curveWall}. */
  curveWall(curve: WallCurve): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(curveWall(curve), "Kante krümmen", "Die Kante wurde nicht gekrümmt");
  }

  /**
   * Like the core (#326): the Umbau-Filter of 3D, for the session only: its scene lacks the
   * components it hides, and no selection there takes them; no Working Change, no Undo Step.
   */
  chooseRenovationFilter(filterId: string): Promise<Result<ProjectState, ErrorMessage>> {
    return this.#query((project) => {
      project.chooseRenovationFilter(filterId);
      return project.answer();
    });
  }

  /** The Bauteil-Liste (#224): see {@link mockComponentList}. */
  componentList(): Promise<Result<ComponentEntry[], ErrorMessage>> {
    return this.#query(({ state, components }) =>
      mockComponentList(state.project, components, state.lockedForAi, state.stairs),
    );
  }

  /** An order to the AI (#217): see {@link MockAi}; whatever it asks, the next answer. */
  sendAiOrder(_order: AiOrder, _attachments?: AiOrderAttachments | null): Promise<number> {
    return Promise.resolve(this.#ai.send(this.#project !== null));
  }

  cancelAiOrder(orderId: number): Promise<void> {
    this.#ai.cancel(orderId);
    return Promise.resolve();
  }

  onAiOrderEnded(listener: (ended: AiOrderEnded) => void): () => void {
    return this.#ai.onEnded(listener);
  }

  onBackendProgress(listener: (progress: BackendProgress) => void): () => void {
    this.#progressListeners.add(listener);
    return () => void this.#progressListeners.delete(listener);
  }

  /** Tells every listener `progress`; tests use it to stop an action halfway. */
  reportProgress(progress: BackendProgress): void {
    this.#progressListeners.forEach((listener) => listener(progress));
  }

  /**
   * „AI Access ändern“ (#225), one Undo Step „Für KI sperren“ or „Für KI freigeben“, see
   * {@link changeAiAccess}.
   */
  changeAiAccess(
    entityIds: string[],
    access: AiAccess,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    const locked = access === "locked";
    return this.#apply(
      changeAiAccess(entityIds, access, this.#project?.components),
      locked ? "Für KI sperren" : "Für KI freigeben",
      locked
        ? "Die Bauteile wurden nicht für die KI gesperrt"
        : "Die Bauteile wurden nicht für die KI freigegeben",
    );
  }

  /** Konten (#218): see {@link MockAi}; the keys stay in the mock. */
  aiAccounts(): Promise<Result<AiAccount[], ErrorMessage>> {
    return Promise.resolve({ status: "ok", data: this.#ai.accounts() });
  }

  setAiKey(provider: string, key: string): Promise<Result<AiAccount, ErrorMessage>> {
    return Promise.resolve(this.#ai.setKey(provider, key));
  }

  removeAiKey(provider: string): Promise<Result<AiAccount, ErrorMessage>> {
    return Promise.resolve(this.#ai.removeKey(provider));
  }

  checkAiKey(provider: string): Promise<AiKeyCheck> {
    return Promise.resolve(this.#ai.check(provider));
  }

  /** The GitHub account (#409): see {@link MockGithub}. */
  githubAccount(): Promise<Result<GithubAccount | null, ErrorMessage>> {
    return Promise.resolve(this.#github.account());
  }

  startGithubSignIn(): Promise<Result<GithubSignIn, ErrorMessage>> {
    return Promise.resolve(this.#github.startSignIn());
  }

  githubSignInStatus(): Promise<GithubSignInStatus> {
    return Promise.resolve(this.#github.signInStatus());
  }

  cancelGithubSignIn(): Promise<void> {
    this.#github.cancelSignIn();
    return Promise.resolve();
  }

  signOutOfGithub(): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#github.signOut());
  }

  openGithubPage(address: string): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#github.openPage(address));
  }

  /** The repositories of the GitHub account (#410), see {@link MockGithub}. */
  githubRepositories(): Promise<Result<GithubRepository[], ErrorMessage>> {
    return Promise.resolve(this.#github.repositories());
  }

  /**
   * „Mit GitHub verbinden“ with a new repository (#410): created under the account, then
   * connected as {@link connectRemote} does; nothing is created without an open project.
   */
  async connectNewGithubRepository(
    name: string,
    hidden: boolean,
  ): Promise<Result<ModelBranch[], ErrorMessage>> {
    if (this.#project === null) {
      return error(NO_OPEN_PROJECT);
    }
    const created = this.#github.createRepository(name, hidden);
    if (created.status === "error") {
      return created;
    }
    return this.connectRemote(created.data.address);
  }

  /** Whether the app is a debug build (#405): see `MockBackendState.debugBuild`. */
  debugBuild(): Promise<boolean> {
    return Promise.resolve(this.#debugBuild);
  }

  /** For tests (Story 7): GitHub no longer takes the token of the account. */
  expireGithubToken(): void {
    this.#github.expireToken();
  }

  /** For tests (#409): the pages of GitHub opened in the browser so far. */
  openedGithubPages(): readonly string[] {
    return [...this.#github.openedPages];
  }

  /** The issues of the project's repository on GitHub (#411): see {@link MockGithub}. */
  remoteOnGithub(): Promise<Result<boolean, ErrorMessage>> {
    return this.#query((project) => this.#github.onGithub(project.remote()?.address ?? null));
  }

  knownGithubIssues(): Promise<Result<GithubIssue[], ErrorMessage>> {
    return this.#query((project) =>
      this.#github.knownIssues(project.remote()?.address ?? null, componentIds(project)),
    );
  }

  githubIssues(): Promise<Result<GithubIssue[], ErrorMessage>> {
    return this.#query((project) =>
      answerOrFailure(
        this.#github.issues(project.remote()?.address ?? null, componentIds(project)),
      ),
    );
  }

  githubIssueComments(number: number): Promise<Result<GithubIssueComment[], ErrorMessage>> {
    return this.#query((project) =>
      answerOrFailure(
        this.#github.issueComments(
          project.remote()?.address ?? null,
          number,
          componentIds(project),
        ),
      ),
    );
  }

  createGithubIssue(title: string, body: string): Promise<Result<GithubIssue, ErrorMessage>> {
    return this.#query((project) =>
      answerOrFailure(
        this.#github.createIssue(
          project.remote()?.address ?? null,
          title,
          body,
          componentIds(project),
        ),
      ),
    );
  }

  componentIssues(id: string): Promise<Result<ComponentIssue[], ErrorMessage>> {
    return this.#query((project) =>
      this.#github.componentIssues(project.remote()?.address ?? null, componentIds(project), id),
    );
  }

  /** For tests (#411): someone opens `issue` in the repository at `address` on GitHub. */
  openGithubIssue(address: string, issue: MockGithubIssue): void {
    this.#github.openIssue(address, issue);
  }

  /**
   * The open AI Change Set (#223): see {@link MockAi}. From then on `meshes` also answers with the
   * geometry of its preview (#622).
   */
  aiOpenSet(): Promise<AiOpenSet | null> {
    const openSet = this.#ai.openSet();
    const project = this.#project;
    if (openSet === null || project === null) {
      return Promise.resolve(openSet);
    }
    const { meshes } = project.state;
    const { scenes, viewScenes, allStoreysScene } = openSet.preview;
    return Promise.resolve({
      ...openSet,
      preview: {
        scenes: scenes.map((scene) => meshes.named(scene)),
        ...(viewScenes === undefined
          ? {}
          : {
              viewScenes: viewScenes.map((view) => ({ ...view, scene: meshes.named(view.scene) })),
            }),
        allStoreysScene: meshes.named(allStoreysScene),
      },
    });
  }

  /**
   * Accepts or rejects entries of the open AI Change Set (#223), see {@link MockAi}; the
   * mock's project stays as it is.
   */
  decideAiEntries(
    numbers: number[],
    decision: AiDecision,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    if (this.#project === null) {
      return error(NO_OPEN_PROJECT);
    }
    const message = this.#ai.decide(numbers, decision);
    return this.#apply(() => (message === null ? noChange() : refusedWith(message)), "", "");
  }

  /** Modellwahl und Chatverlauf (#220): see {@link MockAi}; they stay in the mock. */
  aiProviders(): Promise<AiProviderInfo[]> {
    return Promise.resolve(this.#ai.providers());
  }

  setDefaultModel(
    provider: string,
    model: string | null,
  ): Promise<Result<AiProviderInfo, ErrorMessage>> {
    return Promise.resolve(this.#ai.setDefaultModel(provider, model));
  }

  aiMaxRounds(): Promise<number> {
    return Promise.resolve(this.#ai.maxRounds());
  }

  setAiMaxRounds(rounds: number): Promise<Result<number, ErrorMessage>> {
    return Promise.resolve(this.#ai.setMaxRounds(rounds));
  }

  aiChat(): Promise<Result<AiChatRecord, ErrorMessage>> {
    return Promise.resolve(this.#ai.chat(this.#project?.folder ?? null));
  }

  saveAiChat(chat: AiChatRecord): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#ai.saveChat(this.#project?.folder ?? null, chat));
  }

  newAiChat(): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#ai.newChat(this.#project?.folder ?? null));
  }

  aiChats(): Promise<Result<AiChatSummary[], ErrorMessage>> {
    return Promise.resolve(this.#ai.chats(this.#project?.folder ?? null));
  }

  aiChatById(id: string): Promise<Result<AiChatRecord, ErrorMessage>> {
    return Promise.resolve(this.#ai.chatById(this.#project?.folder ?? null, id));
  }

  deleteAiChat(id: string): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#ai.deleteChat(this.#project?.folder ?? null, id));
  }

  rememberAiDirective(id: string): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#ai.rememberDirective(this.#project?.folder ?? null, id));
  }

  aiMemory(): Promise<Result<AiMemory, ErrorMessage>> {
    return Promise.resolve(this.#ai.memory(this.#project?.folder ?? null));
  }

  editAiDirective(
    scope: AiDirectiveScope,
    id: string,
    text: string,
  ): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(
      this.#ai.editDirective(this.#project?.folder ?? null, scope, id, text),
    );
  }

  moveAiDirective(
    scope: AiDirectiveScope,
    id: string,
    to: AiDirectiveScope,
  ): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#ai.moveDirective(this.#project?.folder ?? null, scope, id, to));
  }

  deleteAiDirective(scope: AiDirectiveScope, id: string): Promise<Result<null, ErrorMessage>> {
    return Promise.resolve(this.#ai.deleteDirective(this.#project?.folder ?? null, scope, id));
  }

  /** For tests (#517): the texts of the AI Directives kept for the open project. */
  aiDirectives(): string[] {
    return this.#ai.directives(this.#project?.folder ?? null);
  }

  setAiServer(provider: string, address: string, model: string): Promise<Result<AiAccount, ErrorMessage>> {
    return Promise.resolve(this.#ai.setServer(provider, address, model));
  }

  /**
   * Nachfrage bei Sperren (#226), see {@link MockAi}: the entry becomes open like in the
   * core's Approval; `unlock` frees the components like {@link changeAiAccess}, one Undo Step
   * „Für KI freigeben“. The mock's project stays as it is otherwise.
   */
  answerAiLock(number: number, answer: AiLockAnswer): Promise<Result<ChangeResult, ErrorMessage>> {
    if (this.#project === null) {
      return error(NO_OPEN_PROJECT);
    }
    const answered = this.#ai.answerLock(number, answer);
    if (answered.status === "refused") {
      return this.#apply(() => refusedWith(answered.message), "", "");
    }
    if (answered.unlock.length > 0) {
      return this.changeAiAccess(answered.unlock, "free");
    }
    return this.#apply(() => noChange(), "", "");
  }

  /** Verbrauch und Preise (#231): see {@link MockAi}; they stay in the mock. */
  aiUsage(): Promise<AiUsage> {
    return Promise.resolve(this.#ai.usage());
  }

  aiPrices(): Promise<AiPriceList> {
    return Promise.resolve(this.#ai.prices());
  }

  setAiPrice(model: string, rates: AiRates): Promise<Result<AiPriceList, ErrorMessage>> {
    return Promise.resolve(this.#ai.setPrice(model, rates));
  }

  resetAiPrices(): Promise<Result<AiPriceList, ErrorMessage>> {
    return Promise.resolve(this.#ai.resetPrices());
  }

  /** The fields of a View Override (#591), see `mock/ViewOverrides.ts`. */
  viewOverrideParameters(): Promise<Result<ParameterDefinition[], ErrorMessage>> {
    return this.#query((project) => viewOverrideParameters(project.state.attributes));
  }

  /** „Darstellung in View ändern“ (#591), see {@link setViewOverride}. */
  setViewOverride(
    viewId: string,
    entityIds: string[],
    settings: ParameterSetting[],
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      setViewOverride(viewId, entityIds, settings),
      "Darstellung in View ändern",
      "Die Darstellung wurde nicht geändert",
    );
  }

  /** „Darstellung in View zurücksetzen“ (#591), see {@link resetViewOverrides}. */
  resetViewOverrides(viewId: string, ids: string[]): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      resetViewOverrides(viewId, ids),
      "Darstellung in View zurücksetzen",
      "Die Darstellung wurde nicht zurückgesetzt",
    );
  }

  /** „Saved View umbenennen“ (#582), see {@link renameSavedView}. */
  renameSavedView(id: string, name: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      renameSavedView(id, name),
      "Saved View umbenennen",
      "Die Saved View wurde nicht umbenannt",
    );
  }

  /** „Saved View duplizieren“ (#582), see {@link duplicateSavedView}. */
  duplicateSavedView(id: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      duplicateSavedView(id),
      "Saved View duplizieren",
      "Die Saved View wurde nicht dupliziert",
    );
  }

  /** „Saved View löschen“ (#582), see {@link deleteSavedView}. */
  deleteSavedView(id: string): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#apply(
      deleteSavedView(id),
      "Saved View löschen",
      "Die Saved View wurde nicht gelöscht",
    );
  }

  /**
   * Applies `change` to the open project, see {@link MockProject.apply}: the Undo Step
   * `stepName`, or the message starting with `notDone`; without an open project the core's
   * error.
   */
  #apply(
    change: MockChange,
    stepName: string,
    notDone: string,
  ): Promise<Result<ChangeResult, ErrorMessage>> {
    return this.#result((project) => project.apply(change, stepName, notDone));
  }

  /** The answer `answer` gives for the open project; without one the core's error. */
  #result<T>(
    answer: (project: MockProject) => Result<T, ErrorMessage>,
  ): Promise<Result<T, ErrorMessage>> {
    const project = this.#project;
    return project === null ? error(NO_OPEN_PROJECT) : Promise.resolve(answer(project));
  }

  /**
   * What `answer` gives for the open project, as the core's answer: a {@link failure} as an
   * error, any other value as data; without an open project the core's error.
   */
  #query<T>(answer: (project: MockProject) => T | Failure): Promise<Result<T, ErrorMessage>> {
    return this.#result((project) => {
      const answered = answer(project);
      return answered instanceof Failure
        ? { status: "error", error: { message: answered.message } }
        : { status: "ok", data: answered };
    });
  }

  /**
   * Opens `project`: it becomes the open project, without Undo Steps, and the first
   * recently used one. With `action`, its components are reported as the progress of that
   * action (#502), as the core does; a project without components reports nothing.
   */
  #open(
    project: ProjectState,
    attributes: MockAttributes = this.#startAttributes,
    action?: ProgressAction,
  ): Promise<Result<ProjectState, ErrorMessage>> {
    this.#ai.discardSet();
    this.#clipboard = null;
    this.#project = new MockProject(project.folder, this.#folders, {
      attributes,
      counters: this.#counters,
      idRandom: this.#idRandom,
    });
    const entry: RecentProject = {
      folder: project.folder,
      name: project.name,
      lastOpened: new Date().toISOString().replace(/\.\d+Z$/, "Z"),
    };
    this.#recentProjects = [
      entry,
      ...this.#recentProjects.filter((other) => other.folder !== project.folder),
    ].slice(0, MAX_RECENT_PROJECTS);
    const state = this.#project.answer();
    if (action !== undefined) {
      this.#reportAll(action, state);
    }
    return Promise.resolve({ status: "ok", data: state });
  }

  /** Reports the components of `state` as the progress of `action`, from 0 to all of them. */
  #reportAll(action: ProgressAction, state: ProjectState): void {
    const { meshes } = state.allStoreysScene;
    const total = new Set(meshes.map((mesh) => mesh.entityId)).size;
    for (let done = 0; total > 0 && done <= total; done++) {
      this.reportProgress({ action, done, total });
    }
  }

  /** Reports that `action` has what it needs of the network and computes now (#503). */
  #reportComputing(action: ProgressAction): void {
    this.reportProgress({ action, done: 0, total: 0 });
  }
}

/** The core's error `message`, as a query of {@link MockBackendClient} answers it. */
class Failure {
  constructor(readonly message: string) {}
}

/**
 * The parameter list of `tool` for `state`, see {@link MockBackendClient.parameterList}: of the
 * project now, or of the last commit of a branch for a view on it (#472).
 */
function parameterList(state: MockProjectState, tool: string): ParameterDefinition[] | Failure {
  return (
    toolParameterList(state, tool) ?? failure(`Das Werkzeug „${tool}“ hat keine Einstellungen.`)
  );
}

/** The CAD Attributes of `state`, see {@link MockBackendClient.cadAttributes}. */
function cadAttributes(state: MockProjectState): CadAttributeList[] {
  const { attributes } = state;
  const usages = attributeUsages(state);
  const shown = (
    values: Readonly<Record<string, ParameterValue | null>>,
    kind: CadAttributeKind,
  ): ObjectParameter[] =>
    mockKindParameters(kind, attributes).map(({ key }) => ({
      key,
      value: values[key] ?? mockStandardAttributeValue(kind, key),
      varied: false,
    }));
  return MOCK_ATTRIBUTE_KINDS.map(({ kind }) => ({
    kind,
    parameters: mockKindParameters(kind, attributes),
    newValues: shown(mockNewKindValues(kind, attributes), kind),
    entries: attributes[kind].map((entry) => ({
      id: entry.id,
      name: String(entry.values.name ?? ""),
      values: shown(withRowPositions(mockTypeEntryValues(kind, entry)), kind),
      usages:
        (usages.get(entry.id)?.length ?? 0) +
        typeUsages(state, entry.id),
    })),
    supplied: (MOCK_SUPPLIED[kind] ?? []).map(({ name, values }) => ({
      name,
      values: shown(values, kind),
    })),
  }));
}

/**
 * The values of the walls `entityIds` of `state`, see {@link MockBackendClient.objectParameters}:
 * of the project now, or of the last commit of a branch for a view on it (#385).
 */
function objectParameters(
  state: MockProjectState,
  entityIds: string[],
): ObjectParameter[] | Failure {
  const all = (is: (of: MockProjectState, id: string) => boolean) =>
    entityIds.length > 0 && entityIds.every((id) => is(state, id));
  const slab = all(isSlab);
  const opening = all(isOpeningOrPart);
  const stair = all(isStair);
  const shown: { list: readonly ParameterDefinition[]; values: MockWallParameters }[] = [];
  for (const id of entityIds) {
    const part = findPart(state, id);
    const values = opening && part !== null
      ? partValuesOf(state, part)
      : opening
        ? openingParameters(state, id)
        : stair
          ? stairParameters(state, id)
          : slab
            ? (slabParameters(state, id) as MockSlabParameters | null)
            : wallParameters(state, id);
    if (values === null) {
      return failure(`invalid change: ${id} is no 3D Object of the project`);
    }
    const list = opening
      ? openingOrPartParameters(state, id)
      : stair
        ? MOCK_STAIR_PARAMETERS
        : slab
          ? MOCK_SLAB_PARAMETERS
          : MOCK_WALL_PARAMETERS;
    shown.push({ list, values });
  }
  // Whether the values come from the type of a window or door (#345), like the core.
  const origins = opening ? entityIds.map((id) => valueOrigins(state, id)) : [];
  const has = ({ list }: (typeof shown)[number], key: string) =>
    list.some((parameter) => parameter.key === key);
  const keys = [...new Set(shown.flatMap(({ list }) => list.map(({ key }) => key)))];
  return keys.map((key): ObjectParameter => {
    const values = shown.filter((one) => has(one, key)).map((one) => one.values[key] ?? null);
    // By content, like the core: a table of each window is its own array (#302). A parameter
    // that only a later component has differs, too.
    const varied =
      !has(shown[0]!, key) ||
      values.some((value) => JSON.stringify(value) !== JSON.stringify(values[0]));
    const of = origins.map((origin) => origin.get(key));
    const origin = of.includes("override")
      ? "override"
      : of.length > 0 && of.every((one) => one === "type")
        ? "type"
        : null;
    return {
      key,
      value: varied ? null : (values[0] ?? null),
      varied,
      ...(origin === null ? {} : { origin }),
    };
  });
}

/** „Transformieren“ of the components of `transform`, the stairs among them with it (#604). */
function transformAlsoStairs(transform: ObjectTransform): MockChange {
  const { entityIds, transformation, copies } = transform;
  return copiesAlsoStairs(
    entityIds,
    copies,
    (own, ids) => transformObjects({ ...transform, entityIds: own }, ids),
    (own, ids) => transformStairs(own, transformation, copies, ids),
  );
}

/** Whether `id` is a window, a door or a promoted detail of one (#647). */
function isOpeningOrPart(state: MockProjectState, id: string): boolean {
  return isOpening(state, id) || findPart(state, id) !== null;
}

/** The Component Kind of `entityId` in the Bauteil-Liste of `project`, `undefined` if it is none. */
function kindOf({ state, components }: MockProject, entityId: string): string | undefined {
  return mockComponentList(state.project, components, state.lockedForAi, state.stairs).find(
    ({ id }) => id === entityId,
  )?.objectType;
}

/** `answer`, or a failure with the core's message `answer`. */
/** The IDs of the components of `project`, which references in issues name (#411). */
function componentIds(project: MockProject): AliasedIds {
  const { state, components } = project;
  return new AliasedIds(
    mockComponentList(state.project, components, state.lockedForAi, state.stairs).map(({ id }) => id),
    project.idAliases(),
  );
}

/** The data of `answer`, or its message as a failure. */
function answerOrFailure<T>(answer: Result<T, ErrorMessage>): T | Failure {
  return answer.status === "ok" ? answer.data : failure(answer.error.message);
}

function orFailure<T>(answer: T | string): T | Failure {
  return typeof answer === "string" ? failure(answer) : answer;
}

function failure(message: string): Failure {
  return new Failure(message);
}

function error<T>(message: string): Promise<Result<T, ErrorMessage>> {
  return Promise.resolve({ status: "error", error: { message } });
}
