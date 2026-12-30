import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type {
  CompareModelScene,
  CompareScene,
  CompareBase,
  MergeState,
  ModelBranch,
  MovedId,
  ProjectDiagnostic,
  ProjectState,
  ProjectRenovationFilter,
  ProjectModelViewOptions,
  OwnSettings,
  ProjectOverrideRule,
  ProjectStorey,
  ProjectSavedView,
  SavedViewSetting,
  StoreyScene,
} from "../backend/BackendClient";
import { DEFAULT_PAPER_SCALE, type ModelDisplayMode, type ViewportLineWeight } from "../viewport";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { Shell } from "../layout/Shell";
import { useToast } from "../toast/useToast";
import { AI_CHAT_PANEL, AI_CHAT_TITLE, AiChatPanel } from "./AiChatPanel";
import { BranchFloorPlan } from "./BranchFloorPlan";
import { currentBranch, useModelBranches } from "./BranchFollow";
import {
  branchColour,
  branchThreeDId,
  branchThreeDTitle,
  branchViewId,
  branchViewStorey,
  branchViewTitle,
  currentTabId,
  formerViewIds,
  viewStorey,
  withTabIds,
  withViewIds,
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
  type ViewCompare,
} from "./CompareMode";
import {
  COMPONENT_LIST_PANEL,
  COMPONENT_LIST_TITLE,
  ComponentListPanel,
  placedNextToChat,
  type ComponentListPlacement,
} from "./ComponentListPanel";
import { ComponentListProvider } from "./ComponentListSource";
import { FIND_SELECT_PANEL, FIND_SELECT_TITLE, FindSelectPanel } from "./FindSelectPanel";
import { COMMENTS_PANEL, COMMENTS_TITLE, CommentsPanel } from "./CommentsPanel";
import { NAVIGATOR_PANEL, NAVIGATOR_TITLE, NavigatorPanel, type Capture } from "./NavigatorPanel";
import { useMovedIds } from "./MovedIds";
import { NOTES_PANEL, NOTES_TITLE, NotesPanel } from "./NotesPanel";
import { FloorPlan, floorPlanTitle } from "./FloorPlan";
import { BranchThreeDView } from "./BranchThreeDView";
import { CurrentBranchButton, onBranchDeleted } from "./GitBranches";
import { GIT_PANEL, GIT_TAB, GIT_TITLE, GitPanel } from "./GitPanel";
import {
  ISSUES_PANEL,
  ISSUES_TAB,
  ISSUES_TITLE,
  IssuesPanel,
  useRemoteOnGithub,
} from "./IssuesPanel";
import { IssueDialogHost } from "./IssueDialog";
import { MERGE_PANEL, MERGE_PANEL_TAB, MergePanel } from "./MergePanel";
import { useMergeSelection, type MergeSelection } from "./MergeSelection";
import { MERGE_TAB, MergeTab, mergeTabTitle } from "./MergeTab";
import { DEFAULT_INPUT_AIDS, type InputAids } from "./InputAids";
import { LAYERS_PANEL, LAYERS_TITLE, LayersPanel } from "./LayersPanel";
import { MARQUEES, touchedBy, withMarquee } from "./Marquee";
import { ProjectActions } from "./ProjectActions";
import { EarlierIdInfoboxHost } from "./EarlierIdInfobox";
import { SavedViewHead } from "./SavedViewSaving";
import { ShownRegion } from "./ShownRegion";
import {
  capturedSettings,
  combinationSetting,
  savedViewOfTab,
  savedViewStorey,
  savedViewTabId,
  shownCombination,
  shownSettings,
  shownStyle,
} from "./SavedViews";
import { useSelectionTargets, type SelectionTargets } from "./SelectionTarget";
import { SessionSettingsProvider, useSessionSettings } from "./SessionSettings";
import { Statusbar } from "./Statusbar";
import { floorPlanId, floorPlanViewId, StoreySwitching } from "./StoreySwitcher";
import {
  SURFACE_CATALOG_PANEL,
  SURFACE_CATALOG_TITLE,
  SurfaceCatalogPanel,
} from "./SurfaceCatalogPanel";
import { ShownView, type ShownHandler, type ShownViewInfo, type ViewKind } from "./ShownView";
import { FloorPlanTab, THREE_D_TITLE, THREE_D_VIEW, ThreeDView } from "./ThreeDView";
import { UnitsProvider } from "./Units";
import { ValidationPanel, shownDiagnostics } from "./ValidationPanel";
import { ViewAppearanceDialogHost } from "./ViewAppearanceDialog";

/** For a view without overlaid branches: the same empty list every render. */
const NO_BRANCHES: readonly string[] = [];
/** For a project without Saved Views. */
const NO_SAVED_VIEWS: readonly ProjectSavedView[] = [];
const NO_RENOVATION_FILTERS: readonly ProjectRenovationFilter[] = [];
const NO_MODEL_VIEW_OPTIONS: readonly ProjectModelViewOptions[] = [];
const NO_OVERRIDE_RULES: readonly ProjectOverrideRule[] = [];
const NO_RULE_IDS: readonly string[] = [];
const NO_OWN_SETTINGS: readonly OwnSettings[] = [];

/**
 * The open project: registers its components with the layout contract and leaves their
 * arrangement to the shell. A component that changes the project, like the wall tool,
 * hands the answer of the backend to one {@link ChangeHandler}: the new state goes to
 * `onChanged`, the message of a blocked change or an error appears as a toast, like other
 * short messages of the components (the confirmation of a Model Commit). „Projekt
 * schließen“ closes the project in the backend and then hands on to `onClosed`; „Von GitHub
 * öffnen…“ (#407) hands the project it cloned to `onOpened`, which replaces this one. Every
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
  onOpened,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
  onClosed: () => void;
  onOpened: (project: ProjectState) => void;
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
  // The paper scale of each floor plan by the ID of its tab while it is open, kept here while it
  // is not shown; not in the project (#193). Without an entry 1:100; closing the tab drops it. The
  // tab of a Saved View has none: its settings, as saved and as set since, are in the project
  // state (#581).
  const [paperScales, setPaperScales] = useState<ReadonlyMap<string, number>>(() => new Map());
  // Shows the Saved View `id` with `setting`, unsaved until „Speichern“; every setting of a Saved
  // View goes this way, and so do those of a floor plan View, e.g. its Pen Set (#583) or its
  // Umbau-Filter (#593), which hold for the session.
  const changeSavedView = useCallback(
    async (id: string, setting: SavedViewSetting) => {
      const result = await backend.changeSavedView(id, [setting]);
      if (result.status === "ok") {
        onChanged(result.data);
      } else {
        showToast(result.error.message);
      }
    },
    [backend, onChanged, showToast],
  );
  const setPaperScale = useCallback(
    (viewId: string, paperScale: number) => {
      const savedView = savedViewOfTab({ savedViews: project.savedViews }, viewId);
      if (savedView === undefined) {
        setPaperScales((current) => new Map(current).set(viewId, paperScale));
      } else {
        void changeSavedView(savedView.id, { setting: "scale", value: paperScale });
      }
    },
    [project.savedViews, changeSavedView],
  );
  // What the floor plan shown shows of the project (#584), asked only when it is taken.
  const [shownRegion] = useState(() => new ShownRegion());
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
  // Whether the Remote lies on GitHub: only then the tab „Issues“ (#411).
  const remoteOnGithub = useRemoteOnGithub(project);
  // The dialog „Neues Issue“ (#412); each issue made lets the tab „Issues“ show the new list.
  const [issuesCreated, setIssuesCreated] = useState(0);
  const onIssueCreated = useCallback(() => setIssuesCreated((count) => count + 1), []);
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
  // The own objects of `main` that moved up in the Pull the finish of „In main mergen“ runs
  // first (#464), for the band in the panel *Git*.
  const [movedInMerge, setMovedInMerge] = useState<readonly MovedId[]>([]);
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
  // The views in the Compare Mode (#386, #390, #394) by the ID of their tab, each switched for
  // its tab and the session, not in the project; their comparisons, anew after every change.
  const [comparing, setComparingViews] = useState<ReadonlySet<string>>(() => new Set());
  const setComparing = useCallback(
    (viewId: string, on: boolean) =>
      setComparingViews((current) => {
        const next = new Set(current);
        if (on) {
          next.add(viewId);
        } else {
          next.delete(viewId);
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
  // The view shown (#393): the branch of a view only to look at for the panel „Kommentare“.
  const [shownView, setShownView] = useState<ShownViewInfo | null>(null);
  const shownBranch = shownView?.branch ?? null;
  // The kind of the view shown last, for „View auf Branch öffnen“ (#393), and the floor plan
  // of the current branch shown last, for F2 in 3D and its Markierungsbereich there.
  const [shownKind, setShownKind] = useState<ViewKind>("floor-plan");
  const [lastFloorPlan, setLastFloorPlan] = useState<ShownViewInfo | null>(null);
  const viewShown = useCallback<ShownHandler>((view) => {
    setShownView(view);
    if (view === null) {
      return;
    }
    setShownKind(view.kind);
    if (view.kind === "floor-plan" && view.branch === null) {
      setLastFloorPlan(view);
    }
  }, []);
  // The Storey of that floor plan and what touches its Markierungsbereich, which 3D shows:
  // with „einfach“ the components of that Storey, with „alle Geschosse“ those of every one.
  const lastStoreyId =
    project.storeys.find((storey) => storey.id === lastFloorPlan?.storeyId)?.id ?? null;
  const lastMarquee = lastStoreyId === null ? null : (marquees.get(lastStoreyId) ?? null);
  const markedInThreeD = useMemo(
    () =>
      lastStoreyId === null || lastMarquee === null
        ? null
        : touchedBy(lastMarquee.points, {
            meshes: (lastMarquee.scope === "single"
              ? sceneOf(project, lastStoreyId)
              : project.allStoreysScene
            ).meshes,
            // What has no mesh does not show in 3D, wherever its outline lies.
            outlines: [],
          }),
    [project, lastStoreyId, lastMarquee],
  );
  const [seenBranches, setSeenBranches] = useState<readonly string[]>([]);
  // A branch that appears in a view for the first time gets the next colour.
  const seeBranches = useCallback(
    (branches: readonly string[]) =>
      setSeenBranches((seen) => {
        const added = branches.filter(
          (branch, index) => !seen.includes(branch) && branches.indexOf(branch) === index,
        );
        return added.length === 0 ? seen : [...seen, ...added];
      }),
    [],
  );
  // The Model Branches, for every view: which is the current one, which a view overlays (#392)
  // and compares with (#394); anew with every new state and every Model Commit.
  const branches = useModelBranches(project);
  // The current branch, which every view not fixed on another one shows, with its colour.
  const currentName = currentBranch(branches);
  useEffect(() => {
    if (currentName !== null) {
      seeBranches([currentName]);
    }
  }, [currentName, seeBranches]);
  // The views fixed on a Model Branch (#385), each in a tab of its own; and the branches in the
  // order they first appeared in a view, for their colours, for the session. Which view stands
  // on which branch, the core keeps for the next start (#585).
  const [branchViews, setBranchViews] = useState<readonly BranchView[]>([]);
  // The 3D views on branches (#393), by branch.
  const [branchThreeDs, setBranchThreeDs] = useState<readonly string[]>([]);
  // The views on a branch come back with the project (#585), beside those opened meanwhile.
  useEffect(() => {
    void backend.viewBranches().then((chosen) => {
      const views = Object.entries(chosen).flatMap(([viewId, names]) =>
        (names ?? []).map((branch): BranchView => ({ viewId, branch })),
      );
      const floorPlans = views.filter((view) => view.viewId !== THREE_D_VIEW);
      const threeDs = views.filter((view) => view.viewId === THREE_D_VIEW);
      setBranchViews((open) => {
        const known = new Set(open.map(branchViewId));
        return [...open, ...floorPlans.filter((view) => !known.has(branchViewId(view)))];
      });
      setBranchThreeDs((open) => [
        ...open,
        ...threeDs.map((view) => view.branch).filter((branch) => !open.includes(branch)),
      ]);
      seeBranches(views.map((view) => view.branch));
    });
  }, [backend, seeBranches]);
  const openBranchView = useCallback(
    (branch: string): string | null => {
      // A view of the kind shown last: the 3D view on the branch when 3D is shown.
      if (shownKind === "3d") {
        setBranchThreeDs((open) => (open.includes(branch) ? open : [...open, branch]));
        void backend.rememberViewBranch(THREE_D_VIEW, branch);
        seeBranches([branch]);
        return branchThreeDId(branch);
      }
      const storeyId = viewStorey(project.storeys, lastStoreyId);
      if (storeyId === null) {
        return null;
      }
      const view: BranchView = { viewId: floorPlanViewId(project.views, storeyId), branch };
      setBranchViews((views) =>
        views.some((open) => branchViewId(open) === branchViewId(view)) ? views : [...views, view],
      );
      void backend.rememberViewBranch(view.viewId, branch);
      seeBranches([branch]);
      return branchViewId(view);
    },
    [backend, project.storeys, project.views, lastStoreyId, shownKind, seeBranches],
  );
  // The Saved Views open in a tab of their own (#580), by ID in the order they were opened: those
  // the backend has a scene for (#583), so that only they cost anything. For the session: a project
  // opened again has them in the Navigator only.
  const openSavedViews = useMemo(
    () => (project.viewScenes ?? []).map(({ viewId }) => viewId),
    [project.viewScenes],
  );
  const openSavedView = useCallback(
    async (savedViewId: string): Promise<string | null> => {
      const result = await backend.openSavedView(savedViewId);
      if (result.status === "error") {
        showToast(result.error.message);
        return null;
      }
      onChanged(result.data);
      return savedViewTabId(savedViewId);
    },
    [backend, onChanged, showToast],
  );
  // The floor plan of the current branch shown last, for F2 in 3D: its tab, or once that is
  // gone (a Saved View or a view on a branch closed meanwhile) the floor plan of its Storey.
  const lastFloorPlanTab = useCallback((): string | null => {
    if (lastFloorPlan === null || lastStoreyId === null) {
      return null;
    }
    const open = [...openSavedViews.map(savedViewTabId), ...branchViews.map(branchViewId)];
    return open.includes(lastFloorPlan.id)
      ? lastFloorPlan.id
      : floorPlanId(floorPlanViewId(project.views, lastStoreyId));
  }, [lastFloorPlan, lastStoreyId, openSavedViews, branchViews, project.views]);
  // What „Saved View anlegen…“ keeps (#580): the floor plan of the current branch shown last with
  // the region (#584), the scale and the combinations it is shown with, else that of the
  // Erdgeschoss. A tab that is not in front, e.g. behind 3D, shows the region it opens with.
  const capture = useMemo((): Capture => {
    if (shownBranch !== null) {
      return {
        impossible: `Die gezeigte View steht auf dem Branch „${shownBranch}“; eine Saved View entsteht auf dem aktuellen Branch.`,
      };
    }
    const storeyId = viewStorey(project.storeys, lastStoreyId);
    const storey = project.storeys.find(({ id }) => id === storeyId);
    const view = project.views?.find(
      (view) => view.viewType === "floorPlan" && view.storeyId === storeyId,
    );
    if (storey === undefined || view === undefined) {
      return { impossible: "Der Grundriss hat in diesem Projekt keine gespeicherte View." };
    }
    const tabId = lastFloorPlanTab() ?? floorPlanId(view.id);
    const savedView = savedViewOfTab(project, tabId);
    return {
      viewId: view.id,
      storey,
      scale: paperScaleOf(project, paperScales, tabId),
      region: () => shownRegion.current() ?? savedView?.shown.region ?? null,
      settings: capturedSettings(
        project,
        shownSettings(project, savedView, storey.id),
        savedView?.id,
      ),
    };
  }, [project, shownBranch, lastStoreyId, lastFloorPlanTab, paperScales, shownRegion]);
  // The branches each view overlays (#392) by the ID of its tab, in the order they were chosen,
  // kept here while the tab is not shown; not in the project. Closing the tab drops them.
  const [overlaid, setOverlaid] = useState<ReadonlyMap<string, readonly string[]>>(() => new Map());
  const setOverlaidOf = useCallback(
    (viewId: string, branches: readonly string[]) => {
      setOverlaid((all) => new Map(all).set(viewId, branches));
      seeBranches(branches);
    },
    [seeBranches],
  );
  // A view that gets another ID while the project is open (#579), in a merge, a switch of the
  // branch or when its Storey gets its View, gives its tabs another ID: what is kept for them goes
  // along.
  const { movedIds, justMoved } = useMovedIds(project);
  const namedBranchViews = withViewIds(project, justMoved, branchViews);
  if (namedBranchViews !== branchViews) {
    setBranchViews(namedBranchViews);
  }
  const keepForTabs = <T,>(
    kept: ReadonlyMap<string, T>,
    set: (kept: ReadonlyMap<string, T>) => void,
  ) => {
    const named = withTabIds(project, justMoved, kept);
    if (named !== kept) {
      set(named);
    }
  };
  keepForTabs(paperScales, setPaperScales);
  keepForTabs(compareBases, setCompareBases);
  keepForTabs(changedOverlays, setChangedOverlays);
  keepForTabs(overlaid, setOverlaid);
  const tabIdNow = (id: string) => currentTabId(project, justMoved, id);
  if ([...comparing].some((id) => tabIdNow(id) !== id)) {
    setComparingViews(new Set([...comparing].map(tabIdNow)));
  }
  if (lastFloorPlan !== null && tabIdNow(lastFloorPlan.id) !== lastFloorPlan.id) {
    setLastFloorPlan({ ...lastFloorPlan, id: tabIdNow(lastFloorPlan.id) });
  }
  if (shownView !== null && tabIdNow(shownView.id) !== shownView.id) {
    setShownView({ ...shownView, id: tabIdNow(shownView.id) });
  }
  // Closing the tab of a view drops all that is kept for it: its paper scale, its Compare Mode
  // and what its head chose for it, its overlaid branches, and a view on a branch itself.
  const closeView = useCallback((viewId: string) => {
    const without = <T,>(map: ReadonlyMap<string, T>): ReadonlyMap<string, T> => {
      if (!map.has(viewId)) {
        return map;
      }
      const next = new Map(map);
      next.delete(viewId);
      return next;
    };
    setBranchViews((views) =>
      views.some((view) => branchViewId(view) === viewId)
        ? views.filter((view) => branchViewId(view) !== viewId)
        : views,
    );
    setBranchThreeDs((open) =>
      open.some((branch) => branchThreeDId(branch) === viewId)
        ? open.filter((branch) => branchThreeDId(branch) !== viewId)
        : open,
    );
    setComparingViews((current) => {
      if (!current.has(viewId)) {
        return current;
      }
      const next = new Set(current);
      next.delete(viewId);
      return next;
    });
    setCompareBases(without);
    setChangedOverlays(without);
    setOverlaid(without);
    setPaperScales(without);
  }, []);
  // A Saved View the project no longer has closes its tab for good, e.g. after Rückgängig or a
  // switch of the branch: brought back, it opens at its saved scale.
  const openBefore = useRef(openSavedViews);
  useEffect(() => {
    openBefore.current
      .filter((id) => !openSavedViews.includes(id))
      .forEach((id) => closeView(savedViewTabId(id)));
    openBefore.current = openSavedViews;
  }, [openSavedViews, closeView]);
  // Closed by its ×, a Saved View loses its scene and what is unsaved in it, so that the saved
  // settings count when it is opened again (#581, #583).
  const closeSavedView = useCallback(
    (tabId: string, id: string) => {
      void backend.closeSavedView(id).then((result) => {
        if (result.status === "ok") {
          onChanged(result.data);
        }
      });
      closeView(tabId);
    },
    [backend, onChanged, closeView],
  );
  // Closed by its ×, a view on a branch does not come back after a restart (#585).
  const closeBranchView = useCallback(
    (tabId: string, viewId: string, branch: string) => {
      void backend.forgetViewBranch(viewId, branch);
      closeView(tabId);
    },
    [backend, closeView],
  );
  // The comparisons the floor plans in the Compare Mode ask for, with the base each chose: of a
  // Storey and of a Saved View with the state now, of a view on another branch with that branch
  // (#394).
  const compareRequests = useMemo(
    (): CompareRequest[] =>
      [
        ...project.storeys.map((storey) => ({
          key: floorPlanId(floorPlanViewId(project.views, storey.id)),
          storeyId: storey.id,
          branch: null,
          savedViewId: null,
        })),
        ...branchViews.flatMap((view) => {
          const storey = branchViewStorey(project, view);
          return storey === undefined
            ? []
            : [
                {
                  key: branchViewId(view),
                  storeyId: storey.id,
                  branch: view.branch === currentName ? null : view.branch,
                  savedViewId: null,
                },
              ];
        }),
        ...openSavedViews.flatMap((id) => {
          const key = savedViewTabId(id);
          const savedView = savedViewOfTab(project, key);
          const storey = savedView && savedViewStorey(project, savedView);
          return storey === undefined
            ? []
            : [{ key, storeyId: storey.id, branch: null, savedViewId: id }];
        }),
      ]
        .filter(({ key }) => comparing.has(key))
        .map((request) => ({ ...request, base: compareBases.get(request.key) ?? LAST_COMMIT })),
    [comparing, branchViews, openSavedViews, compareBases, project, currentName],
  );
  const comparisons = useComparisons(project, compareRequests);
  // Those of the 3D view and of the 3D views on branches (#393), by the ID of their tab.
  const modelRequests = useMemo(
    (): ModelCompareRequest[] =>
      [
        { key: THREE_D_VIEW, branch: null },
        ...branchThreeDs.map((branch) => ({
          key: branchThreeDId(branch),
          branch: branch === currentName ? null : branch,
        })),
      ]
        .filter(({ key }) => comparing.has(key))
        .map((request) => ({ ...request, base: compareBases.get(request.key) ?? LAST_COMMIT })),
    [branchThreeDs, comparing, compareBases, currentName],
  );
  const modelComparisons = useModelComparisons(project, modelRequests);
  // The comparison of the view shown for the panel „Änderungen“, else of the first view that
  // compares.
  const shownViewId = shownView?.id ?? null;
  const shownComparison = useMemo(
    () =>
      (shownViewId === null
        ? undefined
        : (comparisons.get(shownViewId) ?? modelComparisons.get(shownViewId))) ??
      comparisons.values().next().value ??
      modelComparisons.values().next().value ??
      null,
    [shownViewId, comparisons, modelComparisons],
  );
  // „Mit aktuellem Stand vergleichen“ in the history (#394): the floor plan shown last (else
  // that of the Erdgeschoss) compares with the commit; answers with the ID of its tab.
  const compareWithCommit = useCallback(
    (commitId: string): string | null => {
      const storeyId = viewStorey(project.storeys, lastStoreyId);
      if (storeyId === null) {
        return null;
      }
      const viewId = floorPlanId(floorPlanViewId(project.views, storeyId));
      setCompareBases((bases) => new Map(bases).set(viewId, { kind: "commit", id: commitId }));
      setComparing(viewId, true);
      return viewId;
    },
    [project.storeys, project.views, lastStoreyId, setComparing],
  );
  // The views on a branch that is deleted go back to the current branch, with a note (#393);
  // the one shown opens the view of the current branch itself.
  useEffect(
    () =>
      onBranchDeleted((name) => {
        const gone = [
          ...branchViews.filter((view) => view.branch === name).map(branchViewId),
          ...branchThreeDs.filter((branch) => branch === name).map(branchThreeDId),
        ];
        if (gone.length === 0) {
          return;
        }
        gone.forEach(closeView);
        showToast(
          `Der Branch „${name}“ wurde gelöscht. Die View zeigt wieder den aktuellen Branch.`,
        );
      }),
    [branchViews, branchThreeDs, closeView, showToast],
  );
  const closeProject = useCallback(async () => {
    await backend.closeProject();
    onClosed();
  }, [backend, onClosed]);
  // The Umbau-Filter of 3D, which the backend keeps for the session and names in the state; not
  // in the project (#326).
  const chooseRenovationFilter = useCallback(
    (filterId: string) =>
      void backend.chooseRenovationFilter(filterId).then((result) => {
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
        closeProject,
        onOpened,
        showToast,
        cancelInputSignal,
        cancelInput,
        lastFloorPlan: lastFloorPlanTab,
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
        changeSavedView,
        chooseRenovationFilter,
        paperScales,
        setPaperScale,
        shownRegion,
        componentListPlacement,
        remoteOnGithub,
        issuesCreated,
        onIssueCreated,
        merge,
        mergeSelection,
        setMerge,
        abortMerge,
        movedInMerge,
        movedIds,
        setMovedInMerge,
        branchViews,
        branchThreeDs,
        branches,
        current: currentName,
        seenBranches,
        openBranchView,
        openSavedViews,
        openSavedView,
        shownTabId: shownViewId,
        capture,
        closeView,
        closeSavedView,
        closeBranchView,
        comparing,
        setComparing,
        comparisons,
        shownThread,
        showThread,
        modelComparisons,
        shownComparison,
        overlaid,
        setOverlaidOf,
        compareSettingsOf,
        setCompareSettings,
        compareWithCommit,
      }),
    [
      project,
      onChanged,
      handleChange,
      closeProject,
      onOpened,
      showToast,
      cancelInputSignal,
      cancelInput,
      lastFloorPlanTab,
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
      changeSavedView,
      chooseRenovationFilter,
      paperScales,
      setPaperScale,
      shownRegion,
      componentListPlacement,
      remoteOnGithub,
      issuesCreated,
      onIssueCreated,
      merge,
      mergeSelection,
      abortMerge,
      movedInMerge,
      movedIds,
      branchViews,
      branchThreeDs,
      branches,
      currentName,
      seenBranches,
      openBranchView,
      openSavedViews,
      openSavedView,
      shownViewId,
      capture,
      closeView,
      closeSavedView,
      closeBranchView,
      comparing,
      setComparing,
      comparisons,
      shownThread,
      showThread,
      modelComparisons,
      shownComparison,
      overlaid,
      setOverlaidOf,
      compareSettingsOf,
      setCompareSettings,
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
        <ComponentListProvider project={project}>
          <Shell registrations={registrations} title={project.name} />
        </ComponentListProvider>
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
 * floor plans to drop a begun input; `cancelInput` gives the next one. `lastFloorPlan` gives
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
 * (`null` without one); `removeThreeDMarquee` removes it. A floor plan chooses the Pen Set, the
 * Umbau-Filter and the like it is drawn with through `changeSavedView` (#185, #583, #593), 3D its
 * Umbau-Filter with `chooseRenovationFilter`. `paperScales` is the paper scale of each floor plan
 * by the ID of its tab, which it changes with `setPaperScale` (#193). `shownRegion` gives the part
 * of the project the floor plan shown shows (#584). `merge` is
 * the merge that runs (#363), with its list in the tab
 * „Merge“ of the left panel and its views in the tab „Merge“ in the middle while it runs (#377),
 * which share `mergeSelection`; `setMerge` takes its state after every answer, `null` once it
 * is finished or aborted; `abortMerge` aborts it in the core too. `branchViews` are the views on
 * other Model Branches (#385), each a tab after the floor plans with the colour of its branch
 * from `seenBranches`, and `branchThreeDs` the branches with a 3D view (#393); the panel Git
 * opens a view of the kind shown last with `openBranchView`, on the current branch too; the view
 * stays on its branch after a switch, only to look at while its branch is not `current` and
 * like the view of the current branch while it is (Story 22). Every other view shows `current`
 * and names it in the title of its tab, with its colour (Story 18). Closing the tab of any view
 * hands its ID to `closeView`, which drops all that is kept for it (paper scale, Compare Mode,
 * overlays, a view on a branch itself). `openSavedViews` are the Saved Views in a
 * tab of their own (#580), each with its own scene (#583), which the panel *Navigator* opens with `openSavedView`; `shownTabId`
 * is the tab it marks, and `capture` the floor plan its „Saved View anlegen…“ keeps.
 * `viewShown` hears which view is shown, and `shownBranch` is the branch of the view only to
 * look at that is shown (`null` otherwise), whose comments the panel „Kommentare“ lists.
 * `comparing` are the views in the Compare Mode by the ID of their tab (#386, #390, #394), which
 * each switches with `setComparing`; `comparisons` are the comparisons of the floor plans and
 * `modelComparisons` those of the 3D views, likewise by the ID of their tab; while one view is
 * in the Compare Mode, the panel „Änderungen“ is there with `shownComparison`.
 * `compareSettingsOf` gives what a view chose in its head (base, „Geändert violett“), which it
 * changes with `setCompareSettings`.
 * `compareWithCommit` puts a floor plan into the Compare Mode against a commit of the history.
 * `remoteOnGithub` says whether the Remote lies on GitHub, with the tab „Issues“ (#411).
 */
function workspaceRegistrations({
  project,
  onChanged,
  handleChange,
  closeProject,
  onOpened,
  showToast,
  cancelInputSignal,
  cancelInput,
  lastFloorPlan,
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
  changeSavedView,
  chooseRenovationFilter,
  paperScales,
  setPaperScale,
  shownRegion,
  componentListPlacement,
  remoteOnGithub,
  issuesCreated,
  onIssueCreated,
  merge,
  mergeSelection,
  setMerge,
  abortMerge,
  movedInMerge,
  movedIds,
  setMovedInMerge,
  branchViews,
  branchThreeDs,
  branches,
  current,
  seenBranches,
  openBranchView,
  openSavedViews,
  openSavedView,
  shownTabId,
  capture,
  closeView,
  closeSavedView,
  closeBranchView,
  comparing,
  setComparing,
  comparisons,
  shownThread,
  showThread,
  modelComparisons,
  shownComparison,
  overlaid,
  setOverlaidOf,
  compareSettingsOf,
  setCompareSettings,
  compareWithCommit,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
  handleChange: ChangeHandler;
  closeProject: () => Promise<void>;
  onOpened: (project: ProjectState) => void;
  showToast: (message: string) => void;
  cancelInputSignal: number;
  cancelInput: () => void;
  /** The ID of the tab of the floor plan shown last, to which F2 in 3D goes back. */
  lastFloorPlan: () => string | null;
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
  /** Shows a Saved View or the floor plan View of a Storey with a setting (#581, #583). */
  changeSavedView: (id: string, setting: SavedViewSetting) => Promise<void>;
  /** Shows 3D with another Umbau-Filter for the session (#326). */
  chooseRenovationFilter: (filterId: string) => void;
  paperScales: ReadonlyMap<string, number>;
  setPaperScale: (viewId: string, paperScale: number) => void;
  shownRegion: ShownRegion;
  componentListPlacement: ComponentListPlacement;
  /** Whether the Remote lies on GitHub: only then the tab „Issues“ (#411). */
  remoteOnGithub: boolean;
  /** How many issues were made with the dialog „Neues Issue“ (#412). */
  issuesCreated: number;
  /** Told of each issue made with the dialog; the dialog lives beside the status bar. */
  onIssueCreated: () => void;
  merge: MergeState | null;
  mergeSelection: MergeSelection;
  setMerge: (merge: MergeState | null) => void;
  abortMerge: () => void;
  /** The own objects of `main` that moved up when „In main mergen“ pulled first (#464). */
  movedInMerge: readonly MovedId[];
  /** What the last merge gave another ID (#579), for the tabs of its views. */
  movedIds: readonly MovedId[];
  setMovedInMerge: (moved: readonly MovedId[]) => void;
  branchViews: readonly BranchView[];
  branchThreeDs: readonly string[];
  /** The Model Branches of the project, empty until the core answered. */
  branches: readonly ModelBranch[];
  /** The name of the current branch; `null` until the core named it. */
  current: string | null;
  seenBranches: readonly string[];
  openBranchView: (branch: string) => string | null;
  /**
   * The Saved Views open in a tab (#580), by ID; `openSavedView` opens one and gives its tab,
   * `null` if the core refuses.
   */
  openSavedViews: readonly string[];
  openSavedView: (savedViewId: string) => Promise<string | null>;
  /** The ID of the tab shown; `null` without one. */
  shownTabId: string | null;
  /** What „Saved View anlegen…“ keeps now, or why it cannot. */
  capture: Capture;
  closeView: (viewId: string) => void;
  /** Closes the tab `tabId` of the Saved View `id` and forgets what is unsaved in it (#581). */
  closeSavedView: (tabId: string, id: string) => void;
  /** Closes the tab `tabId` of the view `viewId` on `branch` for good (#585). */
  closeBranchView: (tabId: string, viewId: string, branch: string) => void;
  comparing: ReadonlySet<string>;
  setComparing: (viewId: string, on: boolean) => void;
  comparisons: ReadonlyMap<string, CompareScene & Compared>;
  /** The thread the panel Kommentare shows (#388); `showThread` sets it. */
  shownThread: { threadId: string; signal: number } | null;
  showThread: (threadId: string) => void;
  /** The comparisons of the 3D views by the ID of their tab (#390, #394). */
  modelComparisons: ReadonlyMap<string, CompareModelScene & Compared>;
  /** What the panel „Änderungen“ shows: the comparison of the view shown, else the first. */
  shownComparison: (CompareModelScene & Compared) | null;
  overlaid: ReadonlyMap<string, readonly string[]>;
  setOverlaidOf: (viewId: string, branches: readonly string[]) => void;
  compareSettingsOf: (viewId: string) => CompareSettings;
  setCompareSettings: (viewId: string, settings: CompareSettings) => void;
  compareWithCommit: (commitId: string) => string | null;
}): Registration[] {
  // The IDs the view `id` may have had before (#579), so that its tab stays open.
  const former = (id: string) => formerViewIds(project, movedIds, id);
  // The Compare Mode of the view of the tab `viewId`, with its comparison in `of`.
  const compareOf = <Comparison,>(
    viewId: string,
    of: ReadonlyMap<string, Comparison>,
  ): ViewCompare<Comparison> => ({
    on: comparing.has(viewId),
    comparison: of.get(viewId) ?? null,
    settings: compareSettingsOf(viewId),
    onChange: (on) => setComparing(viewId, on),
    onSettingsChange: (settings) => setCompareSettings(viewId, settings),
  });
  // The colour of the branch a tab shows, beside its title; none while the branch is unknown.
  const accentOf = (branch: string | null): Pick<Registration, "accent"> =>
    branch === null ? {} : { accent: branchColour(seenBranches, branch) };
  // The floor plan of `storey` on the current branch, to edit, in the tab `viewId`; its drawing
  // is named `label`. The tab of `savedView` draws the scene of its own (#583) and has the buttons
  // of the Saved View at the end of its head.
  const floorPlanOf = (
    storey: ProjectStorey,
    viewId: string,
    label: string,
    savedView?: ProjectSavedView,
  ) => {
    // What the view is shown with, and how it is shown with something else (#593).
    const shown = shownSettings(project, savedView, storey.id);
    const set = (setting: SavedViewSetting) =>
      changeSavedView(savedView?.id ?? floorPlanViewId(project.views, storey.id), setting);
    const setCombination =
      (kind: "penSet" | "renovationFilter" | "modelViewOptions") => (id: string) =>
        void set(combinationSetting(project, kind, savedView?.saved ?? null, id));
    const scene =
      savedView === undefined
        ? sceneOf(project, storey.id)
        : viewSceneOf(project, savedView, storey.id);
    const penSets = project.penSets ?? [];
    return (
      <ShownView id={viewId} kind="floor-plan" storeyId={storey.id} branch={null} onShown={viewShown}>
        <FloorPlanTab>
          <FloorPlan
            label={label}
            storey={storey}
            savedViewId={savedView?.id ?? null}
            storeys={project.storeys}
            scene={scene}
            sceneBelow={sceneBelow(project, storey, savedView)}
            cancelInputSignal={cancelInputSignal}
            aids={inputAids}
            onUserOriginChange={(userOrigin) => setInputAids((aids) => ({ ...aids, userOrigin }))}
            handleChange={handleChange}
            onChanged={onChanged}
            lineWeight={lineWeights.get(storey.id) ?? "pen"}
            onLineWeightChange={(lineWeight) => setLineWeight(storey.id, lineWeight)}
            selectionTargets={selectionTargets}
            display={{
              penSets,
              penSet: scene.penSetId ?? penSets[0]?.id ?? "",
              onPenSetChange: setCombination("penSet"),
              renovationFilters: project.renovationFilters ?? NO_RENOVATION_FILTERS,
              renovationFilter: shownCombination(project, "renovationFilter", shown),
              onRenovationFilterChange: setCombination("renovationFilter"),
              modelViewOptions: project.modelViewOptions ?? NO_MODEL_VIEW_OPTIONS,
              modelViewOptionsId: shownCombination(project, "modelViewOptions", shown),
              onModelViewOptionsChange: setCombination("modelViewOptions"),
              displayStyle: shownStyle(shown),
              onDisplayStyleChange: (value) => void set({ setting: "style", value }),
              overrideRules: project.overrideRules ?? NO_OVERRIDE_RULES,
              activeOverrideRules: shown.overrideRules ?? NO_RULE_IDS,
              onOverrideRulesChange: (ids) => set({ setting: "overrideRules", ids: [...ids] }),
              own: shown.own ?? NO_OWN_SETTINGS,
            }}
            paperScale={paperScaleOf(project, paperScales, viewId)}
            onPaperScaleChange={(paperScale) => setPaperScale(viewId, paperScale)}
            region={savedView?.shown.region}
            shownRegion={shownRegion}
            compare={compareOf(viewId, comparisons)}
            project={project}
            onShowThread={showThread}
            branches={branches}
            overlaid={overlaid.get(viewId) ?? NO_BRANCHES}
            seenBranches={seenBranches}
            onOverlaidChange={(branches) => setOverlaidOf(viewId, branches)}
            headPart={
              savedView === undefined ? undefined : (
                <SavedViewHead
                  savedView={savedView}
                  handleChange={handleChange}
                  onChanged={onChanged}
                  notify={showToast}
                />
              )
            }
          />
        </FloorPlanTab>
      </ShownView>
    );
  };
  // The 3D view of the current branch, to edit, in the tab `viewId`; its drawing is named `label`.
  const threeDOf = (viewId: string, label: string) => (
    <ShownView id={viewId} kind="3d" storeyId={null} branch={null} onShown={viewShown}>
      <ThreeDView
        label={label}
        scene={project.allStoreysScene}
        lastFloorPlan={lastFloorPlan}
        displayMode={threeDMode}
        onDisplayModeChange={setThreeDMode}
        pointerStyle={inputAids.environment.pointer.style}
        onChanged={onChanged}
        handleChange={handleChange}
        pasteStoreyId={lastStoreyId ?? project.storeys[0]?.id ?? null}
        storeyScenes={project.scenes}
        selectionTargets={selectionTargets}
        marked={markedInThreeD}
        onRemoveMarquee={removeThreeDMarquee}
        compareColors={inputAids.environment.compareColors}
        compare={compareOf(viewId, modelComparisons)}
        branches={branches}
        renovationFilters={project.renovationFilters ?? NO_RENOVATION_FILTERS}
        renovationFilter={project.renovationFilter ?? ""}
        onRenovationFilterChange={chooseRenovationFilter}
      />
    </ShownView>
  );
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
            onOpened={onOpened}
            idMigrationPending={project.idMigrationPending}
            idMigrationFailure={project.idMigrationFailure}
            savedView={
              shownTabId === null ? null : (savedViewOfTab(project, shownTabId) ?? null)
            }
            savedViews={project.savedViews ?? NO_SAVED_VIEWS}
          />
          <StoreySwitching
            targets={selectionTargets}
            scenes={project.scenes}
            views={project.views}
          />
        </>
      ),
    },
    // The floor plan of each Storey: the tab of its View (#577).
    ...project.storeys.map((storey): Registration => {
      const viewId = floorPlanViewId(project.views, storey.id);
      const id = floorPlanId(viewId);
      return {
        id,
        formerIds: [...former(viewId), storey.id].map(floorPlanId),
        // With the current branch and its colour (Story 18), once the core named it.
        title: current === null ? floorPlanTitle(storey) : branchViewTitle(storey, current),
        place: "center",
        ...accentOf(current),
        onClose: () => closeView(id),
        component: floorPlanOf(storey, id, floorPlanTitle(storey)),
      };
    }),
    // The views fixed on a Model Branch (#385), each a tab of its own until it is closed: only to
    // look at, but like the floor plan while their branch is the current one (#393, Story 22).
    ...branchViews.flatMap((view): Registration[] => {
      const storey = branchViewStorey(project, view);
      if (storey === undefined) {
        return [];
      }
      const id = branchViewId(view);
      const title = branchViewTitle(storey, view.branch);
      return [
        {
          id,
          formerIds: [...former(view.viewId), storey.id].map((viewId) =>
            branchViewId({ viewId, branch: view.branch }),
          ),
          title,
          place: "center",
          ...accentOf(view.branch),
          onClose: () => closeBranchView(id, view.viewId, view.branch),
          component:
            view.branch === current ? (
              floorPlanOf(storey, id, title)
            ) : (
              <ShownView
                id={id}
                kind="floor-plan"
                storeyId={storey.id}
                branch={view.branch}
                onShown={viewShown}
              >
                <BranchFloorPlan
                  storey={storey}
                  viewId={floorPlanViewId(project.views, storey.id)}
                  branch={view.branch}
                  aids={inputAids}
                  reload={project}
                  handleChange={handleChange}
                  selectionTargets={selectionTargets}
                  branches={branches}
                  overlaid={overlaid.get(id) ?? NO_BRANCHES}
                  seenBranches={seenBranches}
                  onOverlaidChange={(branches) => setOverlaidOf(id, branches)}
                  compare={compareOf(id, comparisons)}
                />
              </ShownView>
            ),
        },
      ];
    }),
    // The Saved Views opened from the Navigator (#580), each a tab of its own until it is closed:
    // the floor plan of their View on the current branch, to edit, at their own scale.
    ...openSavedViews.flatMap((savedViewId): Registration[] => {
      const id = savedViewTabId(savedViewId);
      const savedView = savedViewOfTab(project, id);
      const storey = savedView && savedViewStorey(project, savedView);
      if (savedView === undefined || storey === undefined) {
        return [];
      }
      const name = savedView.name || savedView.id;
      return [
        {
          id,
          formerIds: former(savedViewId).map(savedViewTabId),
          title: current === null ? name : `${name} · ${current}`,
          place: "center",
          ...accentOf(current),
          unsaved: savedView.unsaved,
          onClose: () => closeSavedView(id, savedView.id),
          component: floorPlanOf(storey, id, name, savedView),
        },
      ];
    }),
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
                compareColors={inputAids.environment.compareColors}
              />
            ),
          } satisfies Registration,
        ]),
    {
      id: THREE_D_VIEW,
      title: current === null ? THREE_D_TITLE : branchThreeDTitle(current),
      place: "center",
      ...accentOf(current),
      // Closing the tab ends its Compare Mode (#390), as that of a floor plan.
      onClose: () => closeView(THREE_D_VIEW),
      component: threeDOf(THREE_D_VIEW, THREE_D_TITLE),
    },
    // The 3D views fixed on a branch (#393), after the 3D view, like the views fixed on a branch.
    ...branchThreeDs.map((branch): Registration => {
      const id = branchThreeDId(branch);
      return {
        id,
        title: branchThreeDTitle(branch),
        place: "center",
        ...accentOf(branch),
        onClose: () => closeBranchView(id, THREE_D_VIEW, branch),
        component:
          branch === current ? (
            threeDOf(id, branchThreeDTitle(branch))
          ) : (
            <ShownView id={id} kind="3d" storeyId={null} branch={branch} onShown={viewShown}>
              <BranchThreeDView
                branch={branch}
                branches={branches}
                reload={project}
                pointerStyle={inputAids.environment.pointer.style}
                compareColors={inputAids.environment.compareColors}
                compare={compareOf(id, modelComparisons)}
              />
            </ShownView>
          ),
      };
    }),
    // The panel „Änderungen“ while a floor plan is in the Compare Mode (#386).
    ...(comparing.size === 0
      ? []
      : [
          {
            id: CHANGES_PANEL,
            title: CHANGES_TITLE,
            place: "right",
            icon: "changes",
            component: (
              <ChangesPanel comparison={shownComparison} targets={selectionTargets} />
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
          branch={
            <>
              <CurrentBranchButton project={project} panel={GIT_PANEL} />
              <IssueDialogHost project={project} onCreated={onIssueCreated} />
              <ViewAppearanceDialogHost project={project} onChanged={onChanged} />
              {/* The row „Früher“ of the infobox for the selected entity that changed its ID (#461). */}
              <EarlierIdInfoboxHost targets={selectionTargets} aliases={project.idAliases} />
            </>
          }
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
      component: (
        <NotesPanel project={project} targets={selectionTargets} handleChange={handleChange} />
      ),
    },
    {
      id: GIT_PANEL,
      title: GIT_TITLE,
      place: "left",
      icon: "git",
      // The tab „Git“ (#357); the Navigator and the Ebenen stand under „Panels“.
      tab: GIT_TAB,
      component: (
        <GitPanel
          project={project}
          targets={selectionTargets}
          onChanged={onChanged}
          onMergeStarted={setMerge}
          onOpenView={openBranchView}
          onCompare={compareWithCommit}
          movedInMerge={movedInMerge}
        />
      ),
    },
    // The issues of the repository on GitHub in a tab „Issues“ beside „Git“ (#411).
    ...(remoteOnGithub
      ? [
          {
            id: ISSUES_PANEL,
            title: ISSUES_TITLE,
            place: "left",
            icon: "git",
            tab: ISSUES_TAB,
            component: (
              <IssuesPanel
                project={project}
                targets={selectionTargets}
                onNotice={showToast}
                created={issuesCreated}
              />
            ),
          } satisfies Registration,
        ]
      : []),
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
                onMoved={setMovedInMerge}
                onStopped={(message, state) => {
                  // „In main mergen“ gave up (#464): `main` is as before the merge.
                  setMerge(null);
                  showToast(message);
                  if (state !== null) {
                    onChanged(state);
                  }
                }}
              />
            ),
          } satisfies Registration,
        ]),
    {
      // The Views and the Saved Views of the project (#580), above the Ebenen.
      id: NAVIGATOR_PANEL,
      title: NAVIGATOR_TITLE,
      place: "left",
      icon: "navigator",
      component: (
        <NavigatorPanel
          project={project}
          shownTabId={shownTabId}
          shownBranch={shownBranch}
          capture={capture}
          onOpenSavedView={openSavedView}
          onSetSavedView={changeSavedView}
          shownRegion={shownRegion.current}
          answers={{ handleChange, onChanged, notify: showToast }}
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

/**
 * The paper scale of the floor plan in the tab `tabId`: the one its Saved View is shown at (#580,
 * #581), else the one chosen in it for the session (`paperScales`), else 1:100.
 */
function paperScaleOf(
  project: ProjectState,
  paperScales: ReadonlyMap<string, number>,
  tabId: string,
): number {
  return (
    savedViewOfTab(project, tabId)?.shown.scale ?? paperScales.get(tabId) ?? DEFAULT_PAPER_SCALE
  );
}

/** The tab of the right side with the KI-Chat and the Bauteil-Liste (#235). */
const AI_TAB = "KI";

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
 * file, as the view above shows its own; `null` for the lowest. The state brings it where that is
 * not its floor plan, e.g. because View Overrides draw there (#591).
 */
function sceneBelow(
  project: ProjectState,
  storey: ProjectStorey,
  savedView: ProjectSavedView | undefined,
): StoreyScene | null {
  const own =
    savedView === undefined
      ? project.scenesBelow?.find(({ storeyId }) => storeyId === storey.id)?.scene
      : project.viewScenes?.find(({ viewId }) => viewId === savedView.id)?.sceneBelow;
  if (own != null) {
    return own;
  }
  const below = project.storeys
    .filter((other) => other.elevation < storey.elevation)
    .reduce<ProjectStorey | null>(
      (highest, other) =>
        highest === null || other.elevation > highest.elevation ? other : highest,
      null,
    );
  return below === null ? null : sceneOf(project, below.id);
}

/** The scene of the open Saved View `savedView`, of the Storey `storeyId` (#583). */
function viewSceneOf(
  project: ProjectState,
  savedView: ProjectSavedView,
  storeyId: string,
): StoreyScene {
  return (
    project.viewScenes?.find(({ viewId }) => viewId === savedView.id)?.scene ??
    sceneOf(project, storeyId)
  );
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
