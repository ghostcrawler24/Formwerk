import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type {
  CompareModelScene,
  CompareScene,
  CompareBase,
  MergeState,
  ProjectDiagnostic,
  ProjectState,
  RenovationFilter,
  ProjectStorey,
  StoreyScene,
} from "../backend/BackendClient";
import { DEFAULT_PAPER_SCALE, type ModelDisplayMode, type ViewportLineWeight } from "../viewport";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { Shell } from "../layout/Shell";
import { useToast } from "../toast/useToast";
import { AI_CHAT_PANEL, AI_CHAT_TITLE, AiChatPanel } from "./AiChatPanel";
import { BranchFloorPlan } from "./BranchFloorPlan";
import {
  branchColour,
  branchThreeDId,
  branchThreeDTitle,
  branchViewId,
  branchViewTitle,
  viewStorey,
  type BranchView,
} from "./BranchViews";
import { changeHandler, type ChangeHandler } from "./Changes";
import { CHANGES_PANEL, CHANGES_TITLE, ChangesPanel } from "./ChangesPanel";
import {
  LAST_COMMIT,
  useComparisons,
  useModelComparisons,
  type CompareRequest,
  type ModelCompareRequest,
  type Compared,
  type CompareSettings,
} from "./CompareMode";
import {
  COMPONENT_LIST_PANEL,
  COMPONENT_LIST_TITLE,
  ComponentListPanel,
  placedNextToChat,
  type ComponentListPlacement,
} from "./ComponentListPanel";
import { FIND_SELECT_PANEL, FIND_SELECT_TITLE, FindSelectPanel } from "./FindSelectPanel";
import { COMMENTS_PANEL, COMMENTS_TITLE, CommentsPanel } from "./CommentsPanel";
import { NOTES_PANEL, NOTES_TITLE, NotesPanel } from "./NotesPanel";
import { FloorPlan, floorPlanTitle } from "./FloorPlan";
import { BranchThreeDView } from "./BranchThreeDView";
import { CurrentBranchButton, onBranchDeleted } from "./GitBranches";
import { GIT_PANEL, GIT_TAB, GIT_TITLE, GitPanel } from "./GitPanel";
import { MERGE_PANEL, MERGE_PANEL_TAB, MergePanel } from "./MergePanel";
import { useMergeSelection, type MergeSelection } from "./MergeSelection";
import { MERGE_TAB, MergeTab, mergeTabTitle } from "./MergeTab";
import { DEFAULT_INPUT_AIDS, type InputAids } from "./InputAids";
import { LAYERS_PANEL, LAYERS_TITLE, LayersPanel } from "./LayersPanel";
import { MARQUEES, touchedBy, withMarquee } from "./Marquee";
import { ProjectActions } from "./ProjectActions";
import { useSelectionTargets, type SelectionTargets } from "./SelectionTarget";
import { SessionSettingsProvider, useSessionSettings } from "./SessionSettings";
import { Statusbar } from "./Statusbar";
import { floorPlanId } from "./StoreySwitcher";
import {
  SURFACE_CATALOG_PANEL,
  SURFACE_CATALOG_TITLE,
  SurfaceCatalogPanel,
} from "./SurfaceCatalogPanel";
import { ShownView, type ShownHandler, type ViewKind } from "./ShownView";
import { FloorPlanTab, THREE_D_TITLE, THREE_D_VIEW, ThreeDView } from "./ThreeDView";
import { UnitsProvider } from "./Units";
import { ValidationPanel, shownDiagnostics } from "./ValidationPanel";

/** For a view without overlaid branches: the same empty list every render. */
const NO_BRANCHES: readonly string[] = [];

/**
 * The open project: registers its components with the layout contract and leaves their
 * arrangement to the shell. A component that changes the project, like the wall tool,
 * hands the answer of the backend to one {@link ChangeHandler}: the new state goes to
 * `onChanged`, the message of a blocked change or an error appears as a toast, like other
 * short messages of the components (the confirmation of a Model Commit). „Projekt
 * schließen“ closes the project in the backend and then hands on to `onClosed`. Every
 * component gets the units of the Project Settings through `UnitsProvider`, and the settings
 * of the tools for the session of the project through `SessionSettingsProvider` (see
 * `useSessionSetting`), e.g. the Konstruktionsmethode of the wall tool. Each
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
  // The settings of the tools for the session, e.g. the Konstruktionsmethode of the wall tool
  // and the Markierungsbereich of each floor plan; not in the project.
  const sessionSettings = useSessionSettings();
  const marquees = sessionSettings.get(MARQUEES);
  const { set: setSessionSetting } = sessionSettings;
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
  // The merge of a Model Branch that runs (#363), shown in its tabs while it runs: the list
  // in the left panel, the views in the middle, which share what is shown (#377).
  const [merge, setMerge] = useState<MergeState | null>(null);
  const mergeSelection = useMergeSelection(merge);
  const abortMerge = useCallback(() => {
    void backend.mergeAbort();
    setMerge(null);
  }, [backend]);
  // A change of the current branch aborts the merge in the core (#354), which says so in the
  // notice of the change; its tab closes then. The state of the project when the merge
  // started changed nothing.
  const merging = merge !== null;
  const projectWhileMerging = useRef(project);
  useEffect(() => {
    const changed = projectWhileMerging.current !== project;
    projectWhileMerging.current = project;
    if (!merging || !changed) {
      return;
    }
    let current = true;
    void backend.mergeState().then((result) => {
      if (current && result.status === "ok" && result.data === null) {
        setMerge(null);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, project, merging]);
  // The floor plans in the Compare Mode by Storey ID (#386), each switched for its tab and
  // the session, not in the project, and the views on other branches by the ID of their tab
  // (#394); their comparisons, anew after every change.
  const [comparing, setComparing] = useState<ReadonlySet<string>>(() => new Set());
  const setCompare = useCallback(
    (storeyId: string, on: boolean) =>
      setComparing((current) => {
        const next = new Set(current);
        if (on) {
          next.add(storeyId);
        } else {
          next.delete(storeyId);
        }
        return next;
      }),
    [],
  );
  // The thread the panel Kommentare shows, after a click on its bubble in a floor plan (#388).
  const [shownThread, setShownThread] = useState<{ threadId: string; signal: number } | null>(
    null,
  );
  const showThread = useCallback(
    (threadId: string) =>
      setShownThread((last) => ({ threadId, signal: (last?.signal ?? 0) + 1 })),
    [],
  );
  // What each view in the Compare Mode chose in its head (#394), by the ID of its tab, for the
  // session: the base, and „Geändert violett“ once switched there; what it did not choose is
  // the last commit and the working environment. Apart, so „Geändert violett“ compares nothing
  // anew.
  const [compareBases, setCompareBases] = useState<ReadonlyMap<string, CompareBase>>(
    () => new Map(),
  );
  const [changedOverlays, setChangedOverlays] = useState<ReadonlyMap<string, boolean>>(
    () => new Map(),
  );
  const compareSettingsOf = useCallback(
    (viewId: string): CompareSettings => ({
      base: compareBases.get(viewId) ?? LAST_COMMIT,
      changedAsOverlay:
        changedOverlays.get(viewId) ?? inputAids.environment.compareChangedAsOverlay,
    }),
    [compareBases, changedOverlays, inputAids.environment.compareChangedAsOverlay],
  );
  const setCompareSettings = useCallback(
    (viewId: string, settings: CompareSettings) => {
      const was = compareSettingsOf(viewId);
      if (settings.base !== was.base) {
        setCompareBases((bases) => new Map(bases).set(viewId, settings.base));
      }
      if (settings.changedAsOverlay !== was.changedAsOverlay) {
        setChangedOverlays((overlays) =>
          new Map(overlays).set(viewId, settings.changedAsOverlay),
        );
      }
    },
    [compareSettingsOf],
  );
  const forgetCompareSettings = useCallback((viewId: string) => {
    const without = <T,>(map: ReadonlyMap<string, T>) => {
      const next = new Map(map);
      next.delete(viewId);
      return next;
    };
    setCompareBases(without);
    setChangedOverlays(without);
  }, []);
  // The 3D view in the Compare Mode likewise (#390).
  const [comparingThreeD, setComparingThreeD] = useState(false);
  // The tab of the floor plan shown last, for F2 in 3D and its Markierungsbereich there.
  const [lastFloorPlan, setLastFloorPlan] = useState<string | null>(null);
  // The kind of the view shown last, for „View auf Branch öffnen“ (#393), and the branch of the
  // view shown when it is one only to look at, for the panel „Kommentare“.
  const [shownKind, setShownKind] = useState<ViewKind>("floor-plan");
  const [shownBranch, setShownBranch] = useState<string | null>(null);
  const viewShown = useCallback<ShownHandler>((kind, branch) => {
    if (kind !== null) {
      setShownKind(kind);
    }
    setShownBranch(branch);
  }, []);
  const viewSwitch = useMemo(
    (): ViewSwitch => ({
      floorPlanShown: (id) => {
        setLastFloorPlan(id);
        setShownKind("floor-plan");
      },
      lastFloorPlan: () => lastFloorPlan,
    }),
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
  // The views on other Model Branches (#385), each in a tab of its own, only to look at; and the
  // branches in the order they first appeared in one, for their colours. Both for the session.
  const [branchViews, setBranchViews] = useState<readonly BranchView[]>([]);
  const [seenBranches, setSeenBranches] = useState<readonly string[]>([]);
  // The 3D views on branches (#393), by branch.
  const [branchThreeDs, setBranchThreeDs] = useState<readonly string[]>([]);
  const openBranchView = useCallback(
    (branch: string): string | null => {
      // A view of the kind shown last: the 3D view on the branch when 3D is shown.
      if (shownKind === "3d") {
        setBranchThreeDs((open) => (open.includes(branch) ? open : [...open, branch]));
        setSeenBranches((seen) => (seen.includes(branch) ? seen : [...seen, branch]));
        return branchThreeDId(branch);
      }
      const storeyId = viewStorey(project.storeys, lastStoreyId);
      if (storeyId === null) {
        return null;
      }
      const view: BranchView = { storeyId, branch };
      setBranchViews((views) =>
        views.some((open) => branchViewId(open) === branchViewId(view)) ? views : [...views, view],
      );
      setSeenBranches((seen) => (seen.includes(branch) ? seen : [...seen, branch]));
      return branchViewId(view);
    },
    [project.storeys, lastStoreyId, shownKind],
  );
  // The branches each view overlays (#392) by the ID of its tab, in the order they were chosen,
  // kept here while the tab is not shown; not in the project. Closing the tab drops them.
  const [overlaid, setOverlaid] = useState<ReadonlyMap<string, readonly string[]>>(() => new Map());
  const setOverlaidOf = useCallback((viewId: string, branches: readonly string[] | null) => {
    setOverlaid((all) => {
      const next = new Map(all);
      if (branches === null || branches.length === 0) {
        next.delete(viewId);
      } else {
        next.set(viewId, branches);
      }
      return next;
    });
    setSeenBranches((seen) => {
      const added = (branches ?? []).filter((branch) => !seen.includes(branch));
      return added.length === 0 ? seen : [...seen, ...added];
    });
  }, []);
  // Closing a view on a branch drops its overlays and ends its Compare Mode (#394).
  const closeBranchView = useCallback(
    (view: BranchView) => {
      setBranchViews((views) => views.filter((open) => branchViewId(open) !== branchViewId(view)));
      setOverlaidOf(branchViewId(view), null);
      setCompare(branchViewId(view), false);
      forgetCompareSettings(branchViewId(view));
    },
    [setOverlaidOf, setCompare, forgetCompareSettings],
  );
  const closeBranchThreeD = useCallback(
    (branch: string) => {
      setBranchThreeDs((open) => open.filter((name) => name !== branch));
      setCompare(branchThreeDId(branch), false);
      forgetCompareSettings(branchThreeDId(branch));
    },
    [setCompare, forgetCompareSettings],
  );
  // The comparisons the floor plans in the Compare Mode ask for, with the base each chose: of a
  // Storey with the state now, of a view on another branch with that branch (#394).
  const compareRequests = useMemo(
    (): CompareRequest[] =>
      [...comparing].flatMap((key): CompareRequest[] => {
        const view = branchViews.find((open) => branchViewId(open) === key);
        if (view !== undefined) {
          return [
            {
              key,
              storeyId: view.storeyId,
              base: compareBases.get(key) ?? LAST_COMMIT,
              branch: view.branch,
            },
          ];
        }
        return project.storeys.some((storey) => storey.id === key)
          ? [{ key, storeyId: key, base: compareBases.get(floorPlanId(key)) ?? LAST_COMMIT, branch: null }]
          : [];
      }),
    [comparing, branchViews, compareBases, project.storeys],
  );
  const comparisons = useComparisons(project, compareRequests);
  // Those of the 3D view and of the 3D views on branches (#393), by the ID of their tab.
  const modelRequests = useMemo(
    (): ModelCompareRequest[] => [
      ...(comparingThreeD
        ? [{ key: THREE_D_VIEW, base: compareBases.get(THREE_D_VIEW) ?? LAST_COMMIT, branch: null }]
        : []),
      ...branchThreeDs
        .filter((branch) => comparing.has(branchThreeDId(branch)))
        .map((branch) => ({
          key: branchThreeDId(branch),
          base: compareBases.get(branchThreeDId(branch)) ?? LAST_COMMIT,
          branch,
        })),
    ],
    [comparingThreeD, branchThreeDs, comparing, compareBases],
  );
  const modelComparisons = useModelComparisons(project, modelRequests);
  const modelComparison = modelComparisons.get(THREE_D_VIEW) ?? null;
  // „Mit aktuellem Stand vergleichen“ in the history (#394): the floor plan shown last (else
  // that of the Erdgeschoss) compares with the commit; answers with the ID of its tab.
  const compareWithCommit = useCallback(
    (commitId: string): string | null => {
      const storeyId = viewStorey(project.storeys, lastStoreyId);
      if (storeyId === null) {
        return null;
      }
      const viewId = floorPlanId(storeyId);
      setCompareBases((bases) => new Map(bases).set(viewId, { kind: "commit", id: commitId }));
      setCompare(storeyId, true);
      return viewId;
    },
    [project.storeys, lastStoreyId, setCompare],
  );
  // The views on a branch that is deleted go back to the current branch, with a note (#393);
  // the one shown opens the view of the current branch itself.
  useEffect(
    () =>
      onBranchDeleted((name) => {
        if (!branchViews.some((view) => view.branch === name) && !branchThreeDs.includes(name)) {
          return;
        }
        branchViews.filter((view) => view.branch === name).forEach(closeBranchView);
        closeBranchThreeD(name);
        showToast(
          `Der Branch „${name}“ wurde gelöscht. Die View zeigt wieder den aktuellen Branch.`,
        );
      }),
    [branchViews, branchThreeDs, closeBranchView, closeBranchThreeD, showToast],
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
  // The Umbau-Filter, which the backend keeps for the session too and names in the state;
  // not in the project (#326).
  const renovationFilter = project.renovationFilter ?? "all";
  const chooseRenovationFilter = useCallback(
    (filter: RenovationFilter) =>
      void backend.chooseRenovationFilter(filter).then((result) => {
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
        viewShown,
        shownBranch,
        threeDMode,
        setThreeDMode,
        lineWeights,
        setLineWeight,
        inputAids,
        setInputAids,
        selectionTargets,
        markedInThreeD,
        lastStoreyId,
        removeThreeDMarquee: () => {
          if (lastStoreyId !== null) {
            setSessionSetting(MARQUEES, (current) => withMarquee(current, lastStoreyId, null));
          }
        },
        choosePenSet,
        renovationFilter,
        chooseRenovationFilter,
        paperScales,
        setPaperScale,
        componentListPlacement,
        merge,
        mergeSelection,
        setMerge,
        abortMerge,
        branchViews,
        branchThreeDs,
        seenBranches,
        openBranchView,
        closeBranchView,
        closeBranchThreeD,
        comparing,
        setCompare,
        comparisons,
        shownThread,
        showThread,
        comparingThreeD,
        setComparingThreeD,
        modelComparison,
        modelComparisons,
        overlaid,
        setOverlaidOf,
        compareSettingsOf,
        setCompareSettings,
        forgetCompareSettings,
        compareWithCommit,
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
      viewShown,
      shownBranch,
      threeDMode,
      lineWeights,
      setLineWeight,
      inputAids,
      selectionTargets,
      setSessionSetting,
      markedInThreeD,
      lastStoreyId,
      choosePenSet,
      renovationFilter,
      chooseRenovationFilter,
      paperScales,
      setPaperScale,
      componentListPlacement,
      merge,
      mergeSelection,
      abortMerge,
      branchViews,
      branchThreeDs,
      seenBranches,
      openBranchView,
      closeBranchView,
      closeBranchThreeD,
      comparing,
      setCompare,
      comparisons,
      shownThread,
      showThread,
      comparingThreeD,
      modelComparison,
      modelComparisons,
      overlaid,
      setOverlaidOf,
      compareSettingsOf,
      setCompareSettings,
      forgetCompareSettings,
      compareWithCommit,
    ],
  );
  // The Bauteil-Liste above or below the KI-Chat, as the session has it.
  const registrations = useMemo(
    () => placedNextToChat(placeableRegistrations, componentsBelowChat),
    [placeableRegistrations, componentsBelowChat],
  );
  return (
    <UnitsProvider units={project.units}>
      <SessionSettingsProvider settings={sessionSettings}>
        <Shell registrations={registrations} title={project.name} />
      </SessionSettingsProvider>
      {toast}
    </UnitsProvider>
  );
}

/**
 * Every component of the open project, with its preferred place. A new panel or tab gets its
 * entry here; a dialog does not, it registers itself with the component that opens it
 * (`useDialog`, #251) and keeps what it is opened for. Each gets what it needs of the
 * project as props,
 * `handleChange` (or `onChanged`, if it shows the messages itself) if it changes the
 * project, and `showToast` for a short message. Each new `cancelInputSignal` tells the
 * floor plans to drop a begun input; `cancelInput` gives the next one. `viewSwitch` keeps
 * the floor plan shown last, to which F2 in 3D goes back. `threeDMode` is the display mode
 * of the tab 3D, which it changes with `setThreeDMode`; `lineWeights` the line weight of
 * each floor plan by Storey ID, which it changes with `setLineWeight`; `inputAids` the input
 * aids (Eingabehilfen) of all floor plans, whose switch „Fang“ the snap palette, whose working
 * environment (Arbeitsumgebung) the dialog of that name, whose user origin the floor plans
 * and whose active Layer the panel „Ebenen“ (#177) change with `setInputAids`. The view shown
 * hands its selection to the panel *Suchen & Auswählen* through `selectionTargets`. The
 * settings of the tools for the session do not come through here, but with
 * `useSessionSetting`. `markedInThreeD` are the components that touch
 * the Markierungsbereich of the floor plan shown last, the only ones the tab 3D shows
 * (`null` without one); `removeThreeDMarquee` removes it. A floor plan chooses the Pen Set
 * it is drawn with through `choosePenSet` (#185). `paperScales` is the paper scale of each
 * floor plan by Storey ID, which it changes with `setPaperScale` and which closing its tab
 * drops (`null`, #193). `merge` is the merge that runs (#363), with its list in the tab
 * „Merge“ of the left panel and its views in the tab „Merge“ in the middle while it runs (#377),
 * which share `mergeSelection`; `setMerge` takes its state after every answer, `null` once it
 * is finished or aborted; `abortMerge` aborts it in the core too. `branchViews` are the views on
 * other Model Branches (#385), each a tab after the floor plans with the colour of its branch
 * from `seenBranches`, and `branchThreeDs` the branches with a 3D view (#393); the panel Git
 * opens a view of the kind shown last with `openBranchView`, and closing its tab drops it
 * (`closeBranchView`, `closeBranchThreeD`); the view stays after a switch to its branch.
 * `viewShown` hears which view is shown, and `shownBranch` is the branch of the view only to
 * look at that is shown (`null` otherwise), whose comments the panel „Kommentare“ lists.
 * `comparing` are the floor
 * plans in the Compare Mode by Storey ID (#386), which each switches with `setCompare`, and
 * `comparisons` their comparisons; `comparingThreeD` is the same for the tab 3D (#390), switched
 * with `setComparingThreeD`, `modelComparison` its comparison; while one view is in the Compare
 * Mode, the panel „Änderungen“ is there. A view on another branch is in `comparing` by the ID
 * of its tab, its comparison in `comparisons` likewise (#394). `compareSettingsOf` gives what
 * a view, by the ID of its tab, chose in its head (base, „Geändert violett“), which it changes
 * with `setCompareSettings`; closing its tab forgets it (`forgetCompareSettings`).
 * `compareWithCommit` puts a floor plan into the Compare Mode against a commit of the history.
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
  viewShown,
  shownBranch,
  threeDMode,
  setThreeDMode,
  lineWeights,
  setLineWeight,
  inputAids,
  setInputAids,
  selectionTargets,
  markedInThreeD,
  lastStoreyId,
  removeThreeDMarquee,
  choosePenSet,
  renovationFilter,
  chooseRenovationFilter,
  paperScales,
  setPaperScale,
  componentListPlacement,
  merge,
  mergeSelection,
  setMerge,
  abortMerge,
  branchViews,
  branchThreeDs,
  seenBranches,
  openBranchView,
  closeBranchView,
  closeBranchThreeD,
  comparing,
  setCompare,
  comparisons,
  shownThread,
  showThread,
  comparingThreeD,
  setComparingThreeD,
  modelComparison,
  modelComparisons,
  overlaid,
  setOverlaidOf,
  compareSettingsOf,
  setCompareSettings,
  forgetCompareSettings,
  compareWithCommit,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
  handleChange: ChangeHandler;
  closeProject: () => void;
  showToast: (message: string) => void;
  cancelInputSignal: number;
  cancelInput: () => void;
  viewSwitch: ViewSwitch;
  viewShown: ShownHandler;
  shownBranch: string | null;
  threeDMode: ModelDisplayMode;
  setThreeDMode: (mode: ModelDisplayMode) => void;
  lineWeights: ReadonlyMap<string, ViewportLineWeight>;
  setLineWeight: (storeyId: string, lineWeight: ViewportLineWeight) => void;
  inputAids: InputAids;
  setInputAids: (update: (aids: InputAids) => InputAids) => void;
  selectionTargets: SelectionTargets;
  markedInThreeD: ReadonlySet<string> | null;
  /** The Storey of the floor plan shown last; `null` before one was shown. */
  lastStoreyId: string | null;
  removeThreeDMarquee: () => void;
  choosePenSet: (storeyId: string, penSetId: string) => void;
  renovationFilter: RenovationFilter;
  chooseRenovationFilter: (filter: RenovationFilter) => void;
  paperScales: ReadonlyMap<string, number>;
  setPaperScale: (storeyId: string, paperScale: number | null) => void;
  componentListPlacement: ComponentListPlacement;
  merge: MergeState | null;
  mergeSelection: MergeSelection;
  setMerge: (merge: MergeState | null) => void;
  abortMerge: () => void;
  branchViews: readonly BranchView[];
  branchThreeDs: readonly string[];
  seenBranches: readonly string[];
  openBranchView: (branch: string) => string | null;
  closeBranchView: (view: BranchView) => void;
  closeBranchThreeD: (branch: string) => void;
  comparing: ReadonlySet<string>;
  setCompare: (storeyId: string, on: boolean) => void;
  comparisons: ReadonlyMap<string, CompareScene & Compared>;
  /** The thread the panel Kommentare shows (#388); `showThread` sets it. */
  shownThread: { threadId: string; signal: number } | null;
  showThread: (threadId: string) => void;
  comparingThreeD: boolean;
  setComparingThreeD: (on: boolean) => void;
  modelComparison: (CompareModelScene & Compared) | null;
  /** The comparisons of the 3D views on branches by the ID of their tab (#394). */
  modelComparisons: ReadonlyMap<string, CompareModelScene & Compared>;
  overlaid: ReadonlyMap<string, readonly string[]>;
  setOverlaidOf: (viewId: string, branches: readonly string[] | null) => void;
  compareSettingsOf: (viewId: string) => CompareSettings;
  setCompareSettings: (viewId: string, settings: CompareSettings) => void;
  forgetCompareSettings: (viewId: string) => void;
  compareWithCommit: (commitId: string) => string | null;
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
            onChanged={onChanged}
            notify={showToast}
            storeys={project.storeys}
            aids={inputAids}
            onAidsChange={setInputAids}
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
        // Closing the tab drops its paper scale and ends its Compare Mode (#386) and its
        // overlaid branches (#392).
        onClose: () => {
          setPaperScale(storey.id, null);
          setCompare(storey.id, false);
          setOverlaidOf(floorPlanId(storey.id), null);
          forgetCompareSettings(floorPlanId(storey.id));
        },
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
              handleChange={handleChange}
              onChanged={onChanged}
              lineWeight={lineWeights.get(storey.id) ?? "pen"}
              onLineWeightChange={(lineWeight) => setLineWeight(storey.id, lineWeight)}
              selectionTargets={selectionTargets}
              penSets={project.penSets ?? []}
              onPenSetChange={(penSetId) => choosePenSet(storey.id, penSetId)}
              renovationFilter={renovationFilter}
              onRenovationFilterChange={chooseRenovationFilter}
              paperScale={paperScales.get(storey.id) ?? DEFAULT_PAPER_SCALE}
              onPaperScaleChange={(paperScale) => setPaperScale(storey.id, paperScale)}
              comparing={comparing.has(storey.id)}
              comparison={comparisons.get(storey.id) ?? null}
              onCompareChange={(on) => setCompare(storey.id, on)}
              project={project}
              onShowThread={showThread}
              overlaid={overlaid.get(floorPlanId(storey.id)) ?? NO_BRANCHES}
              seenBranches={seenBranches}
              onOverlaidChange={(branches) => setOverlaidOf(floorPlanId(storey.id), branches)}
              compareSettings={compareSettingsOf(floorPlanId(storey.id))}
              onCompareSettingsChange={(settings) =>
                setCompareSettings(floorPlanId(storey.id), settings)
              }
            />
          </FloorPlanTab>
        ),
      }),
    ),
    // The views on other Model Branches (#385), each a tab of its own until it is closed.
    ...branchViews.flatMap((view): Registration[] => {
      const storey = project.storeys.find((candidate) => candidate.id === view.storeyId);
      return storey === undefined
        ? []
        : [
            {
              id: branchViewId(view),
              title: branchViewTitle(storey, view.branch),
              place: "center",
              accent: branchColour(seenBranches, view.branch),
              onClose: () => closeBranchView(view),
              component: (
                <ShownView kind="floor-plan" branch={view.branch} onShown={viewShown}>
                  <BranchFloorPlan
                    storey={storey}
                    branch={view.branch}
                    aids={inputAids}
                    reload={project}
                    handleChange={handleChange}
                    overlaid={overlaid.get(branchViewId(view)) ?? NO_BRANCHES}
                    seenBranches={seenBranches}
                    onOverlaidChange={(branches) => setOverlaidOf(branchViewId(view), branches)}
                    comparing={comparing.has(branchViewId(view))}
                    comparison={comparisons.get(branchViewId(view)) ?? null}
                    onCompareChange={(on) => setCompare(branchViewId(view), on)}
                    compareSettings={compareSettingsOf(branchViewId(view))}
                    onCompareSettingsChange={(settings) =>
                      setCompareSettings(branchViewId(view), settings)
                    }
                  />
                </ShownView>
              ),
            },
          ];
    }),
    // The 3D views on branches (#393), each a tab of its own until it is closed.
    ...branchThreeDs.map(
      (branch): Registration => ({
        id: branchThreeDId(branch),
        title: branchThreeDTitle(branch),
        place: "center",
        accent: branchColour(seenBranches, branch),
        onClose: () => closeBranchThreeD(branch),
        component: (
          <ShownView kind="3d" branch={branch} onShown={viewShown}>
            <BranchThreeDView
              branch={branch}
              reload={project}
              pointerStyle={inputAids.environment.pointer.style}
              compareColors={inputAids.environment.compareColors}
              comparing={comparing.has(branchThreeDId(branch))}
              comparison={modelComparisons.get(branchThreeDId(branch)) ?? null}
              onCompareChange={(on) => setCompare(branchThreeDId(branch), on)}
              compareSettings={compareSettingsOf(branchThreeDId(branch))}
              onCompareSettingsChange={(settings) =>
                setCompareSettings(branchThreeDId(branch), settings)
              }
            />
          </ShownView>
        ),
      }),
    ),
    // The tab „Merge“ with the views while a merge runs (#363); closing it with its × aborts
    // the merge.
    ...(merge === null
      ? []
      : [
          {
            id: MERGE_TAB,
            title: mergeTabTitle(merge),
            place: "center",
            onClose: abortMerge,
            component: (
              <MergeTab
                merge={merge}
                storeys={project.storeys}
                storeyId={lastStoreyId}
                selection={mergeSelection}
              />
            ),
          } satisfies Registration,
        ]),
    {
      id: THREE_D_VIEW,
      title: THREE_D_TITLE,
      place: "center",
      // Closing the tab ends its Compare Mode (#390), as that of a floor plan.
      onClose: () => {
        setComparingThreeD(false);
        forgetCompareSettings(THREE_D_VIEW);
      },
      component: (
        <ShownView kind="3d" branch={null} onShown={viewShown}>
          <ThreeDView
            scene={project.allStoreysScene}
            lastFloorPlan={viewSwitch.lastFloorPlan}
            displayMode={threeDMode}
            onDisplayModeChange={setThreeDMode}
            pointerStyle={inputAids.environment.pointer.style}
            onChanged={onChanged}
            handleChange={handleChange}
            pasteStoreyId={lastStoreyId ?? project.storeys[0]?.id ?? null}
            selectionTargets={selectionTargets}
            marked={markedInThreeD}
            onRemoveMarquee={removeThreeDMarquee}
            compareColors={inputAids.environment.compareColors}
            comparing={comparingThreeD}
            comparison={modelComparison}
            onCompareChange={setComparingThreeD}
            compareSettings={compareSettingsOf(THREE_D_VIEW)}
            onCompareSettingsChange={(settings) => setCompareSettings(THREE_D_VIEW, settings)}
          />
        </ShownView>
      ),
    },
    // The panel „Änderungen“ while a floor plan is in the Compare Mode (#386).
    ...(comparing.size === 0 && !comparingThreeD
      ? []
      : [
          {
            id: CHANGES_PANEL,
            title: CHANGES_TITLE,
            place: "right",
            icon: "changes",
            component: (
              <ChangesPanel
                comparisons={comparisons}
                model={modelComparison ?? modelComparisons.values().next().value ?? null}
                targets={selectionTargets}
              />
            ),
          } satisfies Registration,
        ]),
    {
      id: "validation",
      title: "Prüfung",
      place: "right",
      icon: "validation",
      component: (
        <ValidationPanel
          diagnostics={shownDiagnostics(project.diagnostics, inputAids.environment.hints)}
          geometryHints={project.geometryHints}
          targets={selectionTargets}
          handleChange={handleChange}
        />
      ),
    },
    {
      id: "statusbar",
      title: "Statusleiste",
      place: "statusbar",
      // From the project state, so the counters stay whether the panel „Prüfung“ is shown
      // or not; like the panel without the hints the working environment leaves out (#314).
      component: (
        <Statusbar
          counters={countersText(
            shownDiagnostics(project.diagnostics, inputAids.environment.hints),
          )}
          branch={<CurrentBranchButton project={project} panel={GIT_PANEL} />}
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
      // The Comment Threads of the project (#383).
      id: COMMENTS_PANEL,
      title: COMMENTS_TITLE,
      place: "right",
      icon: "comments",
      component: (
        <CommentsPanel
          project={project}
          targets={selectionTargets}
          handleChange={handleChange}
          shown={shownThread}
          branch={shownBranch}
        />
      ),
    },
    {
      // The Notes of the project (#384).
      id: NOTES_PANEL,
      title: NOTES_TITLE,
      place: "right",
      icon: "notes",
      component: <NotesPanel project={project} targets={selectionTargets} handleChange={handleChange} />,
    },
    {
      id: GIT_PANEL,
      title: GIT_TITLE,
      place: "left",
      icon: "git",
      // The tab „Git“ (#357); the Ebenen stand under „Panels“.
      tab: GIT_TAB,
      component: (
        <GitPanel
          project={project}
          targets={selectionTargets}
          onChanged={onChanged}
          onMergeStarted={setMerge}
          onOpenView={openBranchView}
          onCompare={compareWithCommit}
        />
      ),
    },
    // The list of the merge in a tab „Merge“ of its own beside „Git“ while a merge runs (#377).
    ...(merge === null
      ? []
      : [
          {
            id: MERGE_PANEL,
            title: mergeTabTitle(merge),
            place: "left",
            icon: "git",
            tab: MERGE_PANEL_TAB,
            component: (
              <MergePanel
                merge={merge}
                selection={mergeSelection}
                onMergeChanged={setMerge}
                onFinished={(state) => {
                  setMerge(null);
                  onChanged(state);
                }}
                onAborted={() => setMerge(null)}
              />
            ),
          } satisfies Registration,
        ]),
    {
      id: LAYERS_PANEL,
      title: LAYERS_TITLE,
      place: "left",
      icon: "layers",
      component: (
        <LayersPanel
          project={project}
          handleChange={handleChange}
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
  ];
}

/** The tab of the right side with the KI-Chat and the Bauteil-Liste (#235). */
const AI_TAB = "KI";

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
