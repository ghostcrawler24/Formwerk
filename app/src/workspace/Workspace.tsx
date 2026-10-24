import { useCallback, useMemo, useState } from "react";

import type {
  CadAttributeKind,
  ProjectDiagnostic,
  ProjectState,
  ProjectStorey,
  StoreyScene,
} from "../backend/BackendClient";
import { DEFAULT_PAPER_SCALE, type ModelDisplayMode, type ViewportLineWeight } from "../viewport";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { Shell } from "../layout/Shell";
import { useToast } from "../toast/useToast";
import { ACCOUNTS_DIALOG, ACCOUNTS_TITLE, AccountsDialog } from "./AccountsDialog";
import { AI_CHAT_PANEL, AI_CHAT_TITLE, AiChatPanel } from "./AiChatPanel";
import { ATTRIBUTE_EDITORS, AttributeEditor } from "./AttributeEditor";
import { changeHandler, type ChangeHandler } from "./Changes";
import {
  COMPONENT_LIST_PANEL,
  COMPONENT_LIST_TITLE,
  ComponentListPanel,
  placedNextToChat,
  type ComponentListPlacement,
} from "./ComponentListPanel";
import { FIND_SELECT_PANEL, FIND_SELECT_TITLE, FindSelectPanel } from "./FindSelectPanel";
import { FloorPlan, floorPlanTitle } from "./FloorPlan";
import { DEFAULT_INPUT_AIDS, type InputAids } from "./InputAids";
import { LAYERS_PANEL, LAYERS_TITLE, LayersPanel } from "./LayersPanel";
import {
  DEFAULT_MARQUEE_SETTINGS,
  touchedBy,
  type Marquee,
  type MarqueeSettings,
} from "./Marquee";
import { MODEL_COMMIT_DIALOG, ModelCommitDialog } from "./ModelCommitDialog";
import {
  MULTIPLY_DIALOG,
  MultiplyDialog,
  NO_MULTIPLY_TARGET,
  type MultiplyTarget,
} from "./MultiplyDialog";
import { DEFAULT_MULTIPLY_SETTINGS, type MultiplySettings } from "./Multiplying";
import {
  OBJECT_SETTINGS_DIALOG,
  ObjectSettingsDialog,
  TOOL_PRESETS_DIALOG,
  type SettingsTarget,
} from "./ObjectSettingsDialog";
import { ProjectActions } from "./ProjectActions";
import { PROJECT_SETTINGS_DIALOG, ProjectSettingsDialog } from "./ProjectSettingsDialog";
import type { SelectionMethod } from "./Selection";
import { useSelectionTargets, type SelectionTargets } from "./SelectionTarget";
import { SPECIAL_SNAP_DIALOG, SpecialSnapDialog } from "./SpecialSnapDialog";
import { Statusbar } from "./Statusbar";
import { STOREY_MOVE_DIALOG, StoreyMoveDialog, type StoreyMoveTarget } from "./StoreyMoveDialog";
import { STOREYS_DIALOG, StoreysDialog } from "./StoreysDialog";
import { floorPlanId } from "./StoreySwitcher";
import {
  SURFACE_CATALOG_PANEL,
  SURFACE_CATALOG_TITLE,
  SurfaceCatalogPanel,
} from "./SurfaceCatalogPanel";
import { FloorPlanTab, THREE_D_TITLE, THREE_D_VIEW, ThreeDView } from "./ThreeDView";
import { UnitsProvider } from "./Units";
import type { WallMethod } from "./WallMethods";
import { WORK_ENVIRONMENT_DIALOG, WorkEnvironmentDialog } from "./WorkEnvironmentDialog";
import { ValidationPanel } from "./ValidationPanel";

/**
 * The open project: registers its components with the layout contract and leaves their
 * arrangement to the shell. A component that changes the project, like the wall tool,
 * hands the answer of the backend to one {@link ChangeHandler}: the new state goes to
 * `onChanged`, the message of a blocked change or an error appears as a toast, like other
 * short messages of the components (the confirmation of a Model Commit). „Projekt
 * schließen“ closes the project in the backend and then hands on to `onClosed`. Every
 * component gets the units of the Project Settings through `UnitsProvider`. Each
 * Rückgängig and Wiederholen gives a new `cancelInputSignal`, so that the floor plan drops
 * an input it has begun.
 */
export function Workspace({
  project,
  onChanged,
  onClosed,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
  onClosed: () => void;
}) {
  const backend = useBackend();
  const { toast, showToast } = useToast();
  const [cancelInputSignal, setCancelInputSignal] = useState(0);
  const cancelInput = useCallback(() => setCancelInputSignal((signal) => signal + 1), []);
  // The components the settings dialog shows, set before it opens.
  const [settingsTarget, setSettingsTarget] = useState<SettingsTarget>(NO_SETTINGS_TARGET);
  // The selection the popup „Auf Geschoss“ moves or copies, set before it opens.
  const [storeyMoveTarget, setStoreyMoveTarget] = useState<StoreyMoveTarget>({ entityIds: [] });
  // What OK in the dialog „Multiplizieren“ starts, set before it opens, and its values for
  // the session; not in the project.
  const [multiplyTarget, setMultiplyTarget] = useState<MultiplyTarget>(NO_MULTIPLY_TARGET);
  const [multiplySettings, setMultiplySettings] =
    useState<MultiplySettings>(DEFAULT_MULTIPLY_SETTINGS);
  const handleChange = useMemo(() => changeHandler(onChanged, showToast), [onChanged, showToast]);
  // The display mode of the tab 3D, kept here while the tab is not shown; not in the project.
  const [threeDMode, setThreeDMode] = useState<ModelDisplayMode>("shaded");
  // The line weight of each floor plan by Storey ID, kept here while its tab is not shown;
  // not in the project. Without an entry, the pens' widths.
  const [lineWeights, setLineWeights] = useState<ReadonlyMap<string, ViewportLineWeight>>(
    () => new Map(),
  );
  const setLineWeight = useCallback(
    (storeyId: string, lineWeight: ViewportLineWeight) =>
      setLineWeights((weights) => new Map(weights).set(storeyId, lineWeight)),
    [],
  );
  // The paper scale of each floor plan by Storey ID while its tab is open, kept here while it
  // is not shown; not in the project (#193). Without an entry, 1:100; closing the tab drops it.
  const [paperScales, setPaperScales] = useState<ReadonlyMap<string, number>>(() => new Map());
  const setPaperScale = useCallback(
    (storeyId: string, paperScale: number | null) =>
      setPaperScales((current) => {
        const next = new Map(current);
        if (paperScale === null) {
          next.delete(storeyId);
        } else {
          next.set(storeyId, paperScale);
        }
        return next;
      }),
    [],
  );
  // The input aids (Eingabehilfen), e.g. the switch „Fang“, for every tab and the session;
  // not in the project, nor stored.
  const [inputAids, setInputAids] = useState<InputAids>(DEFAULT_INPUT_AIDS);
  // How a rectangle of „Auswahl“ selects, for every floor plan and the session; not in the
  // project. „berührt“ at the start.
  const [selectionMethod, setSelectionMethod] = useState<SelectionMethod>("touched");
  // The Konstruktionsmethode of the wall tool, for every tab and the session; not stored.
  const [wallMethod, setWallMethod] = useState<WallMethod>("single");
  // The Markierungsbereich of each floor plan by Storey ID, kept here while its tab is not
  // shown, and the fields of its tool for every tab and the session; not in the project.
  const [marquees, setMarquees] = useState<ReadonlyMap<string, Marquee>>(() => new Map());
  const setMarquee = useCallback(
    (storeyId: string, marquee: Marquee | null) =>
      setMarquees((current) => {
        const next = new Map(current);
        if (marquee === null) {
          next.delete(storeyId);
        } else {
          next.set(storeyId, marquee);
        }
        return next;
      }),
    [],
  );
  const [marqueeSettings, setMarqueeSettings] = useState<MarqueeSettings>(
    DEFAULT_MARQUEE_SETTINGS,
  );
  // The selection of the view shown, for the panel „Suchen & Auswählen“.
  const selectionTargets = useSelectionTargets();
  // Whether the Bauteil-Liste stands below the KI-Chat instead of above it, for the session.
  const [componentsBelowChat, setComponentsBelowChat] = useState(false);
  const componentListPlacement = useMemo(
    (): ComponentListPlacement => ({
      belowChat: componentsBelowChat,
      setBelowChat: setComponentsBelowChat,
    }),
    [componentsBelowChat],
  );
  // The entry an attribute editor opens on, set before it opens and dropped once it has
  // (a double click in the panel „Ebenen“, #174); without one, the first entry.
  const [editorStart, setEditorStart] = useState<AttributeEditorStart | null>(null);
  // The tab of the floor plan shown last, for F2 in 3D and its Markierungsbereich there.
  const [lastFloorPlan, setLastFloorPlan] = useState<string | null>(null);
  const viewSwitch = useMemo(
    (): ViewSwitch => ({ floorPlanShown: setLastFloorPlan, lastFloorPlan: () => lastFloorPlan }),
    [lastFloorPlan],
  );
  // The Storey of that floor plan and what touches its Markierungsbereich, which 3D shows:
  // with „einfach“ the components of that Storey, with „alle Geschosse“ those of every one.
  const lastStoreyId =
    project.storeys.find((storey) => floorPlanId(storey.id) === lastFloorPlan)?.id ?? null;
  const lastMarquee = lastStoreyId === null ? null : (marquees.get(lastStoreyId) ?? null);
  const markedInThreeD = useMemo(
    () =>
      lastStoreyId === null || lastMarquee === null
        ? null
        : touchedBy(
            lastMarquee.points,
            lastMarquee.scope === "single"
              ? sceneOf(project, lastStoreyId).meshes
              : project.allStoreysScene.meshes,
          ),
    [project, lastStoreyId, lastMarquee],
  );
  const closeProject = useCallback(async () => {
    await backend.closeProject();
    onClosed();
  }, [backend, onClosed]);
  // The Pen Set of a floor plan, which the backend keeps for the session; not in the project
  // (#185).
  const choosePenSet = useCallback(
    (storeyId: string, penSetId: string) =>
      void backend.choosePlanPenSet(storeyId, penSetId).then((result) => {
        if (result.status === "ok") {
          onChanged(result.data);
        } else {
          showToast(result.error.message);
        }
      }),
    [backend, onChanged, showToast],
  );
  const placeableRegistrations = useMemo(
    () =>
      workspaceRegistrations({
        project,
        onChanged,
        handleChange,
        closeProject: () => void closeProject(),
        showToast,
        cancelInputSignal,
        cancelInput,
        viewSwitch,
        threeDMode,
        setThreeDMode,
        lineWeights,
        setLineWeight,
        inputAids,
        setInputAids,
        selectionMethod,
        setSelectionMethod,
        settingsTarget,
        openSettings: setSettingsTarget,
        storeyMoveTarget,
        openStoreyMove: setStoreyMoveTarget,
        multiplyTarget,
        openMultiply: setMultiplyTarget,
        multiplySettings,
        setMultiplySettings,
        wallMethod,
        setWallMethod,
        selectionTargets,
        marquees,
        setMarquee,
        marqueeSettings,
        setMarqueeSettings,
        markedInThreeD,
        removeThreeDMarquee: () => {
          if (lastStoreyId !== null) {
            setMarquee(lastStoreyId, null);
          }
        },
        editorStart,
        setEditorStart,
        choosePenSet,
        paperScales,
        setPaperScale,
        componentListPlacement,
      }),
    [
      project,
      onChanged,
      handleChange,
      closeProject,
      showToast,
      cancelInputSignal,
      cancelInput,
      viewSwitch,
      threeDMode,
      lineWeights,
      setLineWeight,
      inputAids,
      selectionMethod,
      settingsTarget,
      storeyMoveTarget,
      multiplyTarget,
      multiplySettings,
      wallMethod,
      selectionTargets,
      marquees,
      setMarquee,
      marqueeSettings,
      markedInThreeD,
      lastStoreyId,
      editorStart,
      choosePenSet,
      paperScales,
      setPaperScale,
      componentListPlacement,
    ],
  );
  // The Bauteil-Liste above or below the KI-Chat, as the session has it.
  const registrations = useMemo(
    () => placedNextToChat(placeableRegistrations, componentsBelowChat),
    [placeableRegistrations, componentsBelowChat],
  );
  return (
    <UnitsProvider units={project.units}>
      <Shell registrations={registrations} title={project.name} />
      {toast}
    </UnitsProvider>
  );
}

/**
 * Every component of the open project, with its preferred place. A new panel, tab or
 * dialog gets its entry here; it gets what it needs of the project as props,
 * `handleChange` (or `onChanged`, if it shows the messages itself) if it changes the
 * project, and `showToast` for a short message. Each new `cancelInputSignal` tells the
 * floor plans to drop a begun input; `cancelInput` gives the next one. `viewSwitch` keeps
 * the floor plan shown last, to which F2 in 3D goes back. `threeDMode` is the display mode
 * of the tab 3D, which it changes with `setThreeDMode`; `lineWeights` the line weight of
 * each floor plan by Storey ID, which it changes with `setLineWeight`; `inputAids` the input
 * aids (Eingabehilfen) of all floor plans, whose switch „Fang“ the snap palette, whose working
 * environment (Arbeitsumgebung) the dialog of that name, whose user origin the floor plans
 * and whose active Layer the panel „Ebenen“ (#177) change with `setInputAids`; `wallMethod`
 * the Konstruktionsmethode of the wall tool of
 * all floor plans, which they change with `setWallMethod`. The view shown hands its
 * selection to the panel *Suchen & Auswählen* through `selectionTargets`. `marquees` is the
 * Markierungsbereich of each floor plan by Storey ID, which it changes with `setMarquee`
 * (`null` removes it), and `marqueeSettings` the fields of its tool for all floor plans,
 * which they change with `setMarqueeSettings`. `markedInThreeD` are the components that touch
 * the Markierungsbereich of the floor plan shown last, the only ones the tab 3D shows
 * (`null` without one); `removeThreeDMarquee` removes it. `multiplyTarget` is what OK in the
 * dialog „Multiplizieren“ starts, which a floor plan sets with `openMultiply` before it opens
 * it, and `multiplySettings` the values of that dialog for the session, which it changes
 * with `setMultiplySettings`. `editorStart` is the entry an attribute editor opens on, which
 * the panel „Ebenen“ sets with `setEditorStart` before it opens the Layer editor, and which
 * the editor drops once it has opened. A floor plan chooses the Pen Set it is drawn with through
 * `choosePenSet` (#185). `paperScales` is the paper scale of each floor plan by Storey ID,
 * which it changes with `setPaperScale` and which closing its tab drops (`null`, #193).
 */
function workspaceRegistrations({
  project,
  onChanged,
  handleChange,
  closeProject,
  showToast,
  cancelInputSignal,
  cancelInput,
  viewSwitch,
  threeDMode,
  setThreeDMode,
  lineWeights,
  setLineWeight,
  inputAids,
  setInputAids,
  selectionMethod,
  setSelectionMethod,
  settingsTarget,
  openSettings,
  storeyMoveTarget,
  openStoreyMove,
  multiplyTarget,
  openMultiply,
  multiplySettings,
  setMultiplySettings,
  wallMethod,
  setWallMethod,
  selectionTargets,
  marquees,
  setMarquee,
  marqueeSettings,
  setMarqueeSettings,
  markedInThreeD,
  removeThreeDMarquee,
  editorStart,
  setEditorStart,
  choosePenSet,
  paperScales,
  setPaperScale,
  componentListPlacement,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
  handleChange: ChangeHandler;
  closeProject: () => void;
  showToast: (message: string) => void;
  cancelInputSignal: number;
  cancelInput: () => void;
  viewSwitch: ViewSwitch;
  threeDMode: ModelDisplayMode;
  setThreeDMode: (mode: ModelDisplayMode) => void;
  lineWeights: ReadonlyMap<string, ViewportLineWeight>;
  setLineWeight: (storeyId: string, lineWeight: ViewportLineWeight) => void;
  inputAids: InputAids;
  setInputAids: (update: (aids: InputAids) => InputAids) => void;
  selectionMethod: SelectionMethod;
  setSelectionMethod: (method: SelectionMethod) => void;
  settingsTarget: SettingsTarget;
  openSettings: (target: SettingsTarget) => void;
  storeyMoveTarget: StoreyMoveTarget;
  openStoreyMove: (target: StoreyMoveTarget) => void;
  multiplyTarget: MultiplyTarget;
  openMultiply: (target: MultiplyTarget) => void;
  multiplySettings: MultiplySettings;
  setMultiplySettings: (settings: MultiplySettings) => void;
  wallMethod: WallMethod;
  setWallMethod: (method: WallMethod) => void;
  selectionTargets: SelectionTargets;
  marquees: ReadonlyMap<string, Marquee>;
  setMarquee: (storeyId: string, marquee: Marquee | null) => void;
  marqueeSettings: MarqueeSettings;
  setMarqueeSettings: (settings: MarqueeSettings) => void;
  markedInThreeD: ReadonlySet<string> | null;
  removeThreeDMarquee: () => void;
  editorStart: AttributeEditorStart | null;
  setEditorStart: (start: AttributeEditorStart | null) => void;
  choosePenSet: (storeyId: string, penSetId: string) => void;
  paperScales: ReadonlyMap<string, number>;
  setPaperScale: (storeyId: string, paperScale: number | null) => void;
  componentListPlacement: ComponentListPlacement;
}): Registration[] {
  return [
    {
      id: "topbar",
      title: "Topbar",
      place: "topbar",
      component: (
        <>
          <ProjectActions
            undo={project.undo}
            undoSteps={project.undoSteps}
            redo={project.redo}
            onHistoryStep={cancelInput}
            handleChange={handleChange}
            snapping={inputAids.snapping}
            onSnappingChange={(snapping) => setInputAids((aids) => ({ ...aids, snapping }))}
            gridVisible={inputAids.environment.grid.visible}
            onGridVisibleChange={(visible) =>
              setInputAids((aids) => ({
                ...aids,
                environment: { ...aids.environment, grid: { ...aids.environment.grid, visible } },
              }))
            }
            gridSnap={inputAids.environment.grid.snap}
            onGridSnapChange={(snap) =>
              setInputAids((aids) => ({
                ...aids,
                environment: { ...aids.environment, grid: { ...aids.environment.grid, snap } },
              }))
            }
            specialSnap={inputAids.specialSnap}
            onCloseProject={closeProject}
          />
        </>
      ),
    },
    ...project.storeys.map(
      (storey): Registration => ({
        id: floorPlanId(storey.id),
        title: floorPlanTitle(storey),
        place: "center",
        onClose: () => setPaperScale(storey.id, null),
        component: (
          <FloorPlanTab id={floorPlanId(storey.id)} onShown={viewSwitch.floorPlanShown}>
            <FloorPlan
              storey={storey}
              storeys={project.storeys}
              scene={sceneOf(project, storey.id)}
              sceneBelow={sceneBelow(project, storey)}
              cancelInputSignal={cancelInputSignal}
              aids={inputAids}
              onUserOriginChange={(userOrigin) =>
                setInputAids((aids) => ({ ...aids, userOrigin }))
              }
              selectionMethod={selectionMethod}
              onSelectionMethodChange={setSelectionMethod}
              handleChange={handleChange}
              onOpenSettings={openSettings}
              onOpenStoreyMove={openStoreyMove}
              onOpenMultiply={openMultiply}
              lineWeight={lineWeights.get(storey.id) ?? "pen"}
              onLineWeightChange={(lineWeight) => setLineWeight(storey.id, lineWeight)}
              wallMethod={wallMethod}
              onWallMethodChange={setWallMethod}
              selectionTargets={selectionTargets}
              marquee={marquees.get(storey.id) ?? null}
              onMarqueeChange={(marquee) => setMarquee(storey.id, marquee)}
              marqueeSettings={marqueeSettings}
              onMarqueeSettingsChange={setMarqueeSettings}
              penSets={project.penSets ?? []}
              onPenSetChange={(penSetId) => choosePenSet(storey.id, penSetId)}
              paperScale={paperScales.get(storey.id) ?? DEFAULT_PAPER_SCALE}
              onPaperScaleChange={(paperScale) => setPaperScale(storey.id, paperScale)}
            />
          </FloorPlanTab>
        ),
      }),
    ),
    {
      id: THREE_D_VIEW,
      title: THREE_D_TITLE,
      place: "center",
      component: (
        <ThreeDView
          scene={project.allStoreysScene}
          lastFloorPlan={viewSwitch.lastFloorPlan}
          displayMode={threeDMode}
          onDisplayModeChange={setThreeDMode}
          onOpenSettings={openSettings}
          selectionTargets={selectionTargets}
          marked={markedInThreeD}
          onRemoveMarquee={removeThreeDMarquee}
        />
      ),
    },
    {
      id: "validation",
      title: "Prüfung",
      place: "right",
      icon: "validation",
      component: (
        <ValidationPanel diagnostics={project.diagnostics} geometryHints={project.geometryHints} />
      ),
    },
    {
      id: "statusbar",
      title: "Statusleiste",
      place: "statusbar",
      // From the project state, so the counters stay whether the panel „Prüfung“ is shown
      // or not.
      component: <Statusbar counters={countersText(project.diagnostics)} />,
    },
    {
      id: MODEL_COMMIT_DIALOG,
      title: "Model Commit",
      place: "dialog",
      component: <ModelCommitDialog notify={showToast} />,
    },
    {
      id: STOREYS_DIALOG,
      title: "Geschosse",
      place: "dialog",
      component: <StoreysDialog storeys={project.storeys} onChanged={onChanged} />,
    },
    {
      id: PROJECT_SETTINGS_DIALOG,
      title: "Projekt-Einstellungen",
      place: "dialog",
      component: <ProjectSettingsDialog onChanged={onChanged} />,
    },
    {
      id: WORK_ENVIRONMENT_DIALOG,
      title: "Arbeitsumgebung",
      place: "dialog",
      component: (
        <WorkEnvironmentDialog
          environment={inputAids.environment}
          onChange={(environment) => setInputAids((aids) => ({ ...aids, environment }))}
        />
      ),
    },
    {
      id: SPECIAL_SNAP_DIALOG,
      title: "Sonderfang",
      place: "dialog",
      component: (
        <SpecialSnapDialog
          specialSnap={inputAids.specialSnap}
          onChange={(specialSnap) => setInputAids((aids) => ({ ...aids, specialSnap }))}
        />
      ),
    },
    ...ATTRIBUTE_EDITORS.map(
      ({ kind, id, label }): Registration => ({
        id,
        title: label,
        place: "dialog",
        component: (
          <AttributeEditor
            kind={kind}
            dialogId={id}
            onChanged={onChanged}
            start={editorStart?.kind === kind ? editorStart.id : null}
            onStarted={() => setEditorStart(null)}
          />
        ),
      }),
    ),
    {
      id: OBJECT_SETTINGS_DIALOG,
      title: "Einstellungen",
      place: "dialog",
      component: <ObjectSettingsDialog target={settingsTarget} onChanged={onChanged} />,
    },
    {
      id: TOOL_PRESETS_DIALOG,
      title: "Werkzeug-Voreinstellungen",
      place: "dialog",
      // The same dialog, for the presets of the tool instead of components.
      component: (
        <ObjectSettingsDialog
          target={{ ...settingsTarget, entityIds: [] }}
          onChanged={onChanged}
        />
      ),
    },
    {
      id: STOREY_MOVE_DIALOG,
      title: "Auf Geschoss",
      place: "dialog",
      component: (
        <StoreyMoveDialog
          target={storeyMoveTarget}
          storeys={project.storeys}
          onChanged={onChanged}
        />
      ),
    },
    {
      id: FIND_SELECT_PANEL,
      title: FIND_SELECT_TITLE,
      place: "right",
      icon: "find-select",
      component: (
        <FindSelectPanel
          project={project}
          targets={selectionTargets}
          handleChange={handleChange}
        />
      ),
    },
    {
      id: MULTIPLY_DIALOG,
      title: "Multiplizieren",
      place: "dialog",
      component: (
        <MultiplyDialog
          target={multiplyTarget}
          settings={multiplySettings}
          onSettingsChange={setMultiplySettings}
        />
      ),
    },
    {
      id: LAYERS_PANEL,
      title: LAYERS_TITLE,
      place: "left",
      icon: "layers",
      component: (
        <LayersPanel
          project={project}
          handleChange={handleChange}
          onEditLayer={(id) => setEditorStart({ kind: "layer", id })}
          activeLayer={
            inputAids.environment.layers.newOnActiveLayer
              ? {
                  chosen: inputAids.activeLayer,
                  choose: (activeLayer) => setInputAids((aids) => ({ ...aids, activeLayer })),
                }
              : null
          }
        />
      ),
    },
    {
      id: SURFACE_CATALOG_PANEL,
      title: SURFACE_CATALOG_TITLE,
      place: "right",
      icon: "surface-catalog",
      component: <SurfaceCatalogPanel project={project} handleChange={handleChange} />,
    },
    {
      id: COMPONENT_LIST_PANEL,
      title: COMPONENT_LIST_TITLE,
      place: "right",
      icon: "component-list",
      // The tab „KI“ with the chat; hidden and shown together with it (#235).
      tab: AI_TAB,
      with: AI_CHAT_PANEL,
      component: (
        <ComponentListPanel
          project={project}
          targets={selectionTargets}
          placement={componentListPlacement}
          handleChange={handleChange}
        />
      ),
    },
    {
      id: AI_CHAT_PANEL,
      title: AI_CHAT_TITLE,
      place: "right",
      icon: "ai-chat",
      tab: AI_TAB,
      component: (
        <AiChatPanel project={project} targets={selectionTargets} onChanged={onChanged} />
      ),
    },
    {
      id: ACCOUNTS_DIALOG,
      title: ACCOUNTS_TITLE,
      place: "dialog",
      component: <AccountsDialog />,
    },
  ];
}

/** The tab of the right side with the KI-Chat and the Bauteil-Liste (#235). */
const AI_TAB = "KI";

/** The entry `id` of the kind `kind` an attribute editor opens on. */
interface AttributeEditorStart {
  readonly kind: CadAttributeKind;
  readonly id: string;
}

/** What the settings dialog shows before a component asks for it: nothing. */
const NO_SETTINGS_TARGET: SettingsTarget = { tool: "wall", entityIds: [] };

/** Which floor plan was shown last: each floor plan tells it when shown, 3D asks it. */
interface ViewSwitch {
  floorPlanShown: (id: string) => void;
  lastFloorPlan: () => string | null;
}

/**
 * The counters of the status bar, „n Fehler · m Warnungen“ (with „1 Warnung“ for a single
 * one), of the Validation Errors and Warnings; geometry hints are neither and are not
 * counted.
 */
function countersText(diagnostics: readonly ProjectDiagnostic[]): string {
  const errors = diagnostics.filter((diagnostic) => diagnostic.severity === "error").length;
  const warnings = diagnostics.length - errors;
  return `${errors} Fehler · ${warnings} ${warnings === 1 ? "Warnung" : "Warnungen"}`;
}

/**
 * The scene of the Storey directly below `storey` by elevation, whatever the order in the
 * file; `null` for the lowest.
 */
function sceneBelow(project: ProjectState, storey: ProjectStorey): StoreyScene | null {
  const below = project.storeys
    .filter((other) => other.elevation < storey.elevation)
    .reduce<ProjectStorey | null>(
      (highest, other) =>
        highest === null || other.elevation > highest.elevation ? other : highest,
      null,
    );
  return below === null ? null : sceneOf(project, below.id);
}

/** The scene of the Storey `storeyId`; empty if the project state has none for it. */
function sceneOf(project: ProjectState, storeyId: string): StoreyScene {
  return (
    project.scenes.find((scene) => scene.storeyId === storeyId) ?? {
      storeyId,
      meshes: [],
      walls: [],
      surfaces: [],
      cutPolygons: [],
      outlines: [],
      hatchPatterns: [],
      pens: [],
      lines: [],
      lineTypes: [],
    }
  );
}
