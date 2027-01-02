import type { AiOrder, AiOrderAttachments, AiOrderEnded, CadAttributeEdit } from "./bindings";
import type { ErrorMessage, ProjectState, Result } from "./bindings";
import type { BackendProgress, NewWall, WallChain } from "./bindings";
import type { commands } from "./bindings";
import type { FoundMeshes } from "./MeshBytes";

export type {
  AllStoreysScene,
  BranchCodeSuggestion,
  CadAttributeEdit,
  CadAttributeEntry,
  CadAttributeKind,
  CadAttributeList,
  ChangeEntry,
  ChangeOperation,
  ChangeResult,
  ChangeStatus,
  CornerMove,
  Criterion,
  DiagnosticSeverity,
  DisplayChange,
  DisplayStyle,
  EdgeAngleSetting,
  ErrorMessage,
  GeometryHint,
  ModelCommit,
  NewDoor,
  NewSlab,
  NewSlabCutout,
  NewSlope,
  NewStair,
  NewWall,
  NewWindow,
  ObjectParameter,
  ObjectTransform,
  OpeningAnchor,
  OpeningKind,
  MultiplyOpening,
  OpeningFlip,
  OpeningMove,
  OpeningRehost,
  OpeningTypeSave,
  OpeningTypeValue,
  OutlineOperation,
  OutlinePoint,
  OutlineRing,
  ParameterBound,
  ParameterCondition,
  ParameterDefinition,
  ParameterGroup,
  ParameterKind,
  ParameterOption,
  ParameterSetting,
  ParameterValue,
  ProjectDiagnostic,
  ProjectSettings,
  ProjectState,
  ProjectStorey,
  ProjectUnits,
  ProjectView,
  Protrusion,
  RecentProject,
  Result,
  SceneCorner,
  SceneMesh,
  SceneOutline,
  SceneOpening,
  ScenePlanKey,
  SceneReveal,
  SceneSlab,
  SceneSlope,
  SceneSlopeDivider,
  SceneStair,
  SceneSurface,
  SceneWall,
  SlabFromWalls,
  SlabOutlineEdit,
  SlabSlopeEdit,
  SlopeOperation,
  StoreyEntry,
  StoreyScene,
  SuppliedCadAttribute,
  Transformation,
  WallChain,
  WallConnections,
  WallCurve,
  WallEnd,
  WallEndRef,
  WallAdjust,
  WallSide,
  WallSplit,
  WallTrim,
  ProjectIdAlias,
  TableGrid,
  ValueOrigin,
} from "./bindings";

export type { AiAccess, ComponentEntry } from "./bindings";
// What the project has of a kind of CAD Attribute to choose for a view, the same for each kind.
export type {
  ProjectCadAttribute as ProjectLayerCombination,
  ProjectCadAttribute as ProjectModelViewOptions,
  ProjectCadAttribute as ProjectOverrideRule,
  ProjectCadAttribute as ProjectPenSet,
  ProjectCadAttribute as ProjectRenovationFilter,
} from "./bindings";
export type {
  NewSavedView,
  OwnSettings,
  ProjectSavedView,
  SavedViewSetting,
  SavedViewSettings,
  SceneBelow,
  ViewCombination,
  ViewRegion,
  ViewScene,
} from "./bindings";
export type { ProjectViewOverride } from "./bindings";
export type { SceneStairShape, WalkingLineEdit, WalkingLineOperation } from "./bindings";
export type { BranchUpstream, HistoryCommit, ModelBranch, SwitchChoice } from "./bindings";
export type { MovedId, ProjectRemote, PullOutcome, RemotePage } from "./bindings";
export type { MergeIntoMain } from "./bindings";
export type { GithubAccount, GithubSignIn, GithubSignInStatus } from "./bindings";
export type { GithubRepository } from "./bindings";
export type { GithubIssue, GithubIssueComment, IssueTextPart } from "./bindings";
export type { ComponentIssue } from "./bindings";
export type {
  MergeAnswer,
  MergeAppliedFix,
  MergeEntry,
  MergeEntryKind,
  MergeEntryStatus,
  MergeFix,
  MergeResult,
  MergeResultEntry,
  MergeResultOperation,
  MergeState,
  ParameterConflict,
} from "./bindings";
export type {
  MergeMark,
  MergeMarkChange,
  MergeModelScene,
  MergeScene,
  MergeSceneSide,
  MergeScenes,
} from "./bindings";
export type {
  CompareBase,
  CompareMark,
  CompareMarkChange,
  CompareModelScene,
  CompareScene,
} from "./bindings";
export type {
  ChangedEntityKind,
  ChangeValidation,
  ParameterChange,
  ParameterState,
  WorkingChange,
  WorkingChanges,
} from "./bindings";
export type { CommentEntry, CommentIssue, CommentThread, Note } from "./bindings";
export type { AvailableUpdate } from "./bindings";
export type { AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderEnded, AiOrderStatus } from "./bindings";
export type { AiFile, AiOrderAttachments } from "./bindings";
export type { AiEntryChange, AiEntryStatus, AiSetEntry } from "./bindings";
export type { AiPatch, AiPatchedEntry, AiPatchedField } from "./bindings";
export type { AiAccount, AiKeyCheck, AiServer } from "./bindings";
export type { AiDecision, AiOpenEntry, AiOpenSet, AiPreview, AiProposed } from "./bindings";
export type { AiChatRecord, AiChatSummary, AiModel, AiProviderInfo } from "./bindings";
export type { AiLockAnswer, AiLockQuestion } from "./bindings";
export type { BackendProgress, ProgressAction } from "./bindings";
export type { AiDirective, AiDirectiveList, AiDirectiveScope, AiMemory } from "./bindings";
export type { AiOrderUsage, AiPrice, AiPriceList, AiRates, AiUsage, AiUsageRow } from "./bindings";
export type {
  FoundMeshes,
  MeshFaceGroup,
  MeshGeometry,
  PlanGeometry,
  PlanPolygon,
} from "./MeshBytes";

/** The commands generated from Rust, each with the documentation of its Tauri command. */
type Commands = typeof commands;

/** The settings of a view, which answer only with what is drawn otherwise (#666, ADR 0024). */
type DisplayMethod = "changeSavedView" | "resetSavedView" | "chooseRenovationFilter";

/**
 * What the `BackendGuard` alone calls (#667): it draws behind what a state still lacks, and tells the
 * core what the views show (`useShownPlans`).
 */
type DrawingMethod = "drawPending" | "showPlans";

/** These methods for the components, which get the whole state of the project. */
type WithWholeState = {
  [Name in DisplayMethod]: (
    ...input: Parameters<Commands[Name]>
  ) => Promise<Result<ProjectState, ErrorMessage>>;
};

/**
 * The {@link CoreClient} as the components get it, behind the `BackendGuard`: it puts a
 * {@link DisplayChange} into the last state, so that every answer that changes what is shown has a
 * whole `ProjectState`.
 */
export interface BackendClient
  extends Omit<CoreClient, DisplayMethod | DrawingMethod>,
    WithWholeState {}

/**
 * The only connection between the UI and the core: every component that reads data or
 * changes the project goes through this interface, never through Tauri itself. So the
 * same UI can later run on the web and on the iPad, and UI tests run against a mock
 * (ADR 0001, Seam C).
 *
 * It is the type of the commands that tauri-specta generates from Rust (`commands` in
 * `bindings.ts`) plus the events at the end of an AI order and with the progress of a long
 * action, and {@link BackendClient.meshes}, whose raw bytes tauri-specta has no type for. So a
 * method is documented once, at its Tauri command
 * (`app/src-tauri/src/commands.rs`, `ai_commands.rs`), from where the text goes into the
 * bindings. Implementations: {@link tauriBackendClient} in the desktop
 * app and {@link MockBackendClient} in tests and in the browser. An operation that did not
 * take place answers with `status: "error"` and the message for the user.
 */
export interface CoreClient
  extends Omit<
    Commands,
    "changeCadAttributes" | "sendAiOrder" | "createWall" | "createWalls"
  > {
  // An `Option` at the end may be left out: Tauri reads a missing argument as `None`.
  changeCadAttributes(
    edits: CadAttributeEdit[],
    stepName?: string | null,
  ): ReturnType<Commands["changeCadAttributes"]>;
  sendAiOrder(
    order: AiOrder,
    attachments?: AiOrderAttachments | null,
  ): ReturnType<Commands["sendAiOrder"]>;
  createWall(wall: NewWall, savedView?: string | null): ReturnType<Commands["createWall"]>;
  createWalls(
    walls: NewWall[],
    chain: WallChain,
    savedView?: string | null,
  ): ReturnType<Commands["createWalls"]>;

  /**
   * The geometry of the display meshes `keys` (`SceneMesh.meshKey`, #619) and the triangles of the
   * floor plans among them (`ScenePlanKey.geometryKey`, #662), as the core sends them in binary
   * form. A key it does not hold any more, e.g. of a state long replaced, is no error
   * but stands in `missing`. It answers at once, also while a long action runs, and needs no
   * order among the other calls. Bytes that cannot be read reject the promise.
   */
  meshes(keys: readonly string[]): Promise<FoundMeshes>;

  /**
   * Calls `listener` with the end of every order from now on (the event `aiOrderEnded`: the
   * ID `sendAiOrder` gave and how it ended); the result stops it.
   */
  onAiOrderEnded(listener: (ended: AiOrderEnded) => void): () => void;

  /**
   * Calls `listener` with the progress of every long action from now on, e.g. of `openProject`
   * (the event `backendProgress`, #502); the result stops it. The action itself begins and ends
   * with its method, not with an event.
   */
  onBackendProgress(listener: (progress: BackendProgress) => void): () => void;
}
