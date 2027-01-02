import { useEffect, useMemo, useRef, useState } from "react";

import type {
  CompareScene,
  ModelBranch,
  ObjectParameter,
  ParameterDefinition,
  ProjectStorey,
  StoreyScene,
} from "../backend/BackendClient";
import { useBackend, useMeshStore, useWithMeshes } from "../backend/BackendContext";
import { keysOfPlans } from "../backend/MeshStore";
import { useAction, useInfobox, useLayoutContract, useTabLifetime } from "../layout/contract";
import { useAnswerEffect } from "../project/ProjectContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import {
  ViewportView,
  type PreviewShape,
  type ViewportDrag,
  type ViewportPointer,
} from "../viewport";
import { currentBranch, useBranchReload, useReturnWhenDeleted } from "./BranchFollow";
import { branchColour, branchViewTitle } from "./BranchViews";
import type { ChangeHandler } from "./Changes";
import { useBranchClipboardActions } from "./Clipboard";
import { placeOf } from "./CommentBubbles";
import { CompareHead } from "./CompareHead";
import { useViewportComparison, type Compared, type ViewCompare } from "./CompareMode";
import { componentOf } from "./ComponentKinds";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { requestBranchSwitch } from "./GitBranches";
import type { InputAids } from "./InputAids";
import { MEASURE_TOOL, useMeasureTool } from "./MeasureTool";
import { announceModelCommit } from "./ModelCommitDialog";
import { useObjectSettingsDialog } from "./ObjectSettingsDialog";
import { OverlayChoice, overlayBranches, useOverlays } from "./Overlays";
import type { PointerField } from "./PointerField";
import { PointerInput } from "./PointerInput";
import { ReadOnlyBand } from "./ReadOnlyBand";
import { usePointerState } from "./PointerState";
import { SELECTION_METHOD, componentIds, useSelection, type Selection } from "./Selection";
import { SELECTION_TOOL } from "./SelectionTool";
import { useReveal, useSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import { useSessionSetting } from "./SessionSettings";
import { floorPlanId } from "./StoreySwitcher";
import { TOOLS } from "./ToolRegistry";
import { useUnits } from "./Units";
import { viewAppearanceItem } from "./ViewAppearanceDialog";
import { ViewHead } from "./ViewHead";
import { readOnlyField } from "./ReadOnlyField";
import { slabFields } from "./SlabInfobox";
import { stairFields } from "./StairInfobox";
import { infoboxLengthFormat, wallFields } from "./WallInfobox";
import { windowFields } from "./WindowInfobox";
// The bar „Alles zeigen“ over the top right corner, as in every floor plan.
import "./FloorPlan.css";
import "./BranchFloorPlan.css";

/**
 * The floor plan of the Storey `storey` on the Model Branch `branch` (#385), a view on a branch
 * other than the current one, only to look at: the core draws it from the state of the last
 * commit of the branch, without a checkout (`branchScene`), anew with every new
 * state of the project (e.g. another Pen Set or Umbau-Filter of the session) and with every
 * Model Commit (#393). The head of the view ({@link ViewHead}) holds the band „Nur lesbar:
 * <branch>“ with the button „Zu <branch> wechseln“, the switch of the list of branches with
 * its question about Working Changes (see {@link requestBranchSwitch}); once the switch took
 * place, the floor plan of the Storey on the now current branch is shown, and the workspace
 * shows the view on its branch as that floor plan while the branch is current (Story 22). Once
 * the branch is deleted, the floor plan is shown instead (the workspace drops the view).
 *
 * The band also holds „Auswahl in <aktueller Branch> übernehmen“ (#389): the selection goes
 * to `takeOverFromBranch`, a change of the current branch like any other, whose answer goes to
 * `handleChange` (a blocked change or a window without its wall as a toast). The context menu
 * of a component, with „Auswahl“ on, offers „Eigenschaften“, the same, „Kopieren“ and „Zu
 * <branch> wechseln“;
 * Strg+C copies the selection into the Zwischenablage of the app (`branchCopyToClipboard`),
 * „Einfügen“ works only in a view of the current branch.
 *
 * Of the tools only „Auswahl“ (a click or a rectangle) and „Messen“ work, with their keys Q and
 * M; the others stand greyed out in the toolbar and their keys do nothing, nor do Entf and the
 * Edit Actions but „Kopieren“. With exactly one component selected, the infobox shows its values
 * on the branch (`branchObjectParameters`), every field read only (see
 * {@link useBranchInfobox}). A double click on a component, Strg+T with a selection and
 * „Eigenschaften“ open the settings dialog with the values on the branch, only to look at
 * (#472, see {@link useObjectSettingsDialog}). „Alles zeigen“ and Pos1 show the whole plan.
 * While it is shown, its selection is the one `selectionTargets` hands to the panels (#385,
 * Story 11/12/24): *Suchen & Auswählen* selects there what the plan of the branch shows, and a
 * row of the panel *Änderungen* selects its component there and moves the plan to it; nothing
 * of it changes the branch.
 *
 * Its head has the parts of the Compare Mode as a floor plan has (#394, {@link CompareHead}):
 * while `compare` is on, the plan is drawn in the colours of its comparison, the last commit of
 * the branch against the base the head chose (by default the last commit of the current
 * branch), without the Working Changes; the head names both. As a base it offers of the
 * branches only the current one (see {@link currentOnly}).
 */
export function BranchFloorPlan({
  storey,
  viewId,
  branch,
  aids,
  handleChange,
  selectionTargets,
  branches,
  overlaid,
  seenBranches,
  onOverlaidChange,
  compare,
}: {
  storey: ProjectStorey;
  /** The floor plan View of `storey` on the current branch (#577), to go back to. */
  viewId: string;
  branch: string;
  aids: InputAids;
  handleChange: ChangeHandler;
  selectionTargets: SelectionTargets;
  /** The Model Branches of the project, empty until the core answered. */
  branches: readonly ModelBranch[];
  /** The branches the view overlays, the colours' order and the change, as in {@link FloorPlan}. */
  overlaid: readonly string[];
  seenBranches: readonly string[];
  onOverlaidChange: (overlaid: readonly string[]) => void;
  /** The Compare Mode of the view (#394), which the caller keeps for the tab. */
  compare: ViewCompare<CompareScene & Compared>;
}) {
  const backend = useBackend();
  const meshStore = useMeshStore();
  const openUntil = useTabLifetime();
  const contract = useLayoutContract();
  const loadAgain = useBranchReload();
  const target = currentBranch(branches);
  useReturnWhenDeleted(branch, floorPlanId(viewId));
  const [loaded, setLoaded] = useState<StoreyScene | null>(null);
  // Why the core gives no floor plan, e.g. a branch deleted meanwhile.
  const [refusal, setRefusal] = useState<string | null>(null);
  // After a refusal the next state asks again.
  const failed = useAnswerEffect([], (failed) => {
    let current = true;
    void backend.branchScene(branch, storey.id, null).then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "ok") {
        setLoaded(result.data);
        setRefusal(null);
      } else {
        setRefusal(result.error.message);
        failed();
      }
    });
    return () => {
      current = false;
    };
  }, [backend, branch, storey.id, loadAgain]);
  const empty = useMemo(() => emptyScene(storey.id), [storey.id]);
  const scene = useWithMeshes(loaded ?? empty, planKeysOf, empty, failed);

  const overlays = useOverlays({ storeyId: storey.id, overlaid, seen: seenBranches });
  // Only to look at: nothing in the dialog changes the project.
  const openDialog = useObjectSettingsDialog(() => {});
  const openSettings = (entityIds: readonly string[]) =>
    openDialog(entityIds, { name: branch, scene });
  const tools = useReadOnlyTools({ scene, aids, openSettings });
  // Searches keep to what the plan of the branch shows; a row of a panel moves the plan there.
  const shownIds = useMemo(() => new Set(componentIds(scene)), [scene]);
  const [revealed, reveal] = useReveal((entityId) => placeOf(scene, entityId));
  useSelectionTarget(
    selectionTargets,
    storey.id,
    tools.selection,
    (entityIds) => entityIds.filter((id) => shownIds.has(id)),
    reveal,
  );
  useBranchInfobox({ branch, selection: tools.selection, scene });
  const pointer = usePointerState({ aids, preview: tools.preview, tool: null });
  const [showAllSignal, setShowAllSignal] = useState(0);
  const showAll = () => setShowAllSignal((signal) => signal + 1);
  const openSelected = () => {
    if (tools.selection.ids.size > 0) {
      openSettings([...tools.selection.ids]);
    }
  };
  useShortcuts({ Home: showAll, "Ctrl+T": openSelected });

  // The Compare Mode in the colours of the working environment, as in a floor plan.
  const viewportComparison = useViewportComparison(compare, aids.environment.compareColors);

  const switchToBranch = () =>
    requestBranchSwitch(branch, () => {
      if (loaded !== null) {
        contract.openTab(floorPlanId(viewId));
      }
    });

  const busy = useRef(false);
  const selected = tools.selection.ids.size > 0;
  const takeOver = () => {
    if (!selected || busy.current) {
      return;
    }
    busy.current = true;
    void backend
      .takeOverFromBranch(branch, [...tools.selection.ids])
      .then((result) => {
        // The core migrates a branch from before first (#682), also if it refuses afterwards: that
        // is a commit on the branch, so whatever shows it loads anew with the new IDs.
        announceModelCommit();
        return handleChange(result);
      })
      .finally(() => {
        busy.current = false;
      });
  };
  const takeOverLabel = `Auswahl in ${target ?? "aktuellen Branch"} übernehmen`;
  const copy = useBranchClipboardActions({ branch, selection: tools.selection, handleChange });
  // Where the last right click was on the screen, and where the context menu is open.
  const rightClick = useRef({ x: 0, y: 0 });
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const menuItems: ContextMenuItem[] = [
    { id: "properties", label: "Eigenschaften", disabled: !selected, run: openSelected },
    // The View Overrides are those of the branch, which nothing here changes (#592).
    viewAppearanceItem(`Nur lesbar: ${branch}`, () => {}),
    {
      id: "take-over",
      label: takeOverLabel,
      changesProject: true,
      disabled: !selected,
      run: takeOver,
    },
    copy,
    {
      id: "switch",
      label: `Zu ${branch} wechseln`,
      changesProject: true,
      run: switchToBranch,
    },
  ];

  return (
    <div className="branch-floor-plan">
      <ViewHead>
        <ReadOnlyBand
          branch={branch}
          onSwitch={switchToBranch}
          takeOver={{ label: takeOverLabel, disabled: !selected, run: takeOver }}
        />
        <CompareHead compare={compare} branches={currentOnly(branches)} />
        <OverlayChoice
          branches={overlayBranches(branches, branch)}
          overlaid={overlaid}
          colourOf={(other) => branchColour(seenBranches, other)}
          onChange={onOverlaidChange}
        />
      </ViewHead>
      <div
        className="branch-floor-plan-view"
        onPointerMove={pointer.onPlanMove}
        onContextMenuCapture={(event) => {
          rightClick.current = { x: event.clientX, y: event.clientY };
        }}
      >
        <ViewportView
          label={branchViewTitle(storey, branch)}
          scene={scene}
          planGeometryOf={meshStore.planGeometry}
          keep={{ until: openUntil }}
          overlays={overlays}
          preview={tools.preview}
          highlighted={tools.highlighted}
          comparison={viewportComparison}
          pointerStyle={pointer.style}
          pointerSnap={pointer.snap}
          onPick={tools.onPick}
          onDoublePick={tools.onDoublePick}
          onContextPick={(entityId) => {
            if (tools.onContextPick(entityId)) {
              setMenu(rightClick.current);
            }
          }}
          onPointer={(moved) => {
            pointer.follow(moved);
            tools.onPointer(moved);
          }}
          onDrag={tools.onDrag}
          showAllSignal={showAllSignal}
          reveal={revealed}
        />
        <div className="floor-plan-navigation">
          <button type="button" className="btn" title="Alles zeigen (Pos1)" onClick={showAll}>
            Alles zeigen
          </button>
        </div>
        {tools.pointerField !== null && <PointerInput field={tools.pointerField} at={pointer.at} />}
        {refusal === null ? null : (
          <p className="branch-floor-plan-refusal" role="alert">
            {refusal}
          </p>
        )}
        {menu !== null && (
          <ContextMenu {...menu} items={menuItems} onClose={() => setMenu(null)} />
        )}
      </div>
    </div>
  );
}

/** The tools that change nothing, which a view on another branch keeps working. */
const LOOKING_TOOLS: ReadonlySet<string> = new Set([SELECTION_TOOL.id, MEASURE_TOOL.id]);

/** What the tools of a view only to look at give it. */
interface ReadOnlyTools {
  readonly selection: Selection;
  readonly highlighted: ReadonlySet<string>;
  readonly preview: readonly PreviewShape[];
  readonly pointerField: PointerField | null;
  readonly onPick: (entityId: string | null, pointer: ViewportPointer) => void;
  /**
   * Takes a double click on the component `entityId`, `null` beside every one: with „Auswahl“
   * on, it opens the settings of the selection, or of that one alone if it is not selected.
   */
  readonly onDoublePick: (entityId: string | null) => void;
  /**
   * Takes a right click on the component `entityId`, `null` beside every one: with „Auswahl“ on
   * and on a component, it selects exactly that one unless it is selected, and the context menu
   * opens (`true`).
   */
  readonly onContextPick: (entityId: string | null) => boolean;
  readonly onPointer: (pointer: ViewportPointer) => void;
  readonly onDrag: (drag: ViewportDrag) => void;
}

/**
 * The tools of a view only to look at (#385), while the calling component is mounted: every tool
 * of the Tool Registry offered as its action in the toolbar, as in a floor plan, but greyed out
 * but „Auswahl“ (on at the start) and „Messen“ (see {@link LOOKING_TOOLS}). Their keys Q and M
 * switch them on, Escape takes back a step of „Messen“, then goes back to „Auswahl“, then
 * clears the selection. The hint text is that of the tool on.
 */
function useReadOnlyTools({
  scene,
  aids,
  openSettings,
}: {
  scene: StoreyScene;
  aids: InputAids;
  openSettings: (entityIds: readonly string[]) => void;
}): ReadOnlyTools {
  const contract = useLayoutContract();
  const [measuring, setMeasuring] = useState(false);
  const [method] = useSessionSetting(SELECTION_METHOD);
  const selection = useSelection(scene, method);
  const measure = useMeasureTool({ active: measuring, walls: scene.walls, aids });
  useInfobox(measure.infobox);

  const switchMeasuring = (on: boolean) => {
    if (!on) {
      measure.cancel();
    }
    setMeasuring(on);
  };
  // The list never changes, so the actions are offered in the same order on every render.
  for (const description of TOOLS) {
    const looking = LOOKING_TOOLS.has(description.id);
    const isMeasure = description.id === MEASURE_TOOL.id;
    useAction({
      ...description.action,
      group: "tool",
      pressed: looking && isMeasure === measuring,
      disabled: !looking,
      run: () => switchMeasuring(isMeasure && !measuring),
    });
  }
  useShortcuts({
    Q: () => switchMeasuring(false),
    M: () => switchMeasuring(true),
    Escape: () => {
      if (!measuring) {
        selection.clear();
      } else if (!measure.cancel()) {
        setMeasuring(false);
      }
    },
  });

  const hint = measuring ? measure.hint : selection.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  const highlighted = useMemo(
    (): ReadonlySet<string> =>
      measuring && measure.highlighted.size > 0
        ? new Set([...selection.ids, ...measure.highlighted])
        : selection.ids,
    [measuring, measure.highlighted, selection.ids],
  );
  return {
    selection,
    highlighted,
    preview: measuring ? measure.preview : selection.preview,
    pointerField: measuring ? measure.field : null,
    onPick: (entityId, pointer) => {
      if (measuring) {
        measure.onPick(entityId, pointer);
      } else {
        selection.click(entityId, pointer.shift);
      }
    },
    onDoublePick: (entityId) => {
      if (measuring || entityId === null) {
        return;
      }
      if (selection.ids.has(entityId)) {
        openSettings([...selection.ids]);
      } else if (selection.selectable([entityId]).length > 0) {
        // A component on a locked Layer (#171) gets no settings.
        selection.click(entityId, false);
        openSettings([entityId]);
      }
    },
    onContextPick: (entityId) => {
      if (measuring || entityId === null) {
        return false;
      }
      if (!selection.ids.has(entityId)) {
        selection.click(entityId, false);
      }
      return true;
    },
    onPointer: (pointer) => {
      if (measuring) {
        measure.onPointer(pointer);
      }
    },
    onDrag: (drag) => {
      if (!measuring) {
        selection.drag(drag);
      }
    },
  };
}

/**
 * The infobox of a view on the branch `branch` (#385) while the calling component is mounted:
 * with exactly one component of `scene` selected, a wall, a slab, a window or a door, the fields
 * of the infobox of its kind (see {@link wallFields}, {@link slabFields}, {@link windowFields})
 * with its values on the branch, loaded anew for every new scene, each read only with the note
 * „Nur lesbar: <branch>“; otherwise nothing. The options of its choices are those of the branch
 * (`branchParameterList`), so that an entry only there has its name, without previews.
 */
function useBranchInfobox({
  branch,
  selection,
  scene,
}: {
  branch: string;
  selection: Selection;
  scene: StoreyScene;
}): void {
  const backend = useBackend();
  const units = useUnits();
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [selectedId] = selection.ids.size === 1 ? selection.ids : [];
  const selected = componentOf(scene, selectedId);
  const kind = selected?.kind ?? null;
  const entityId = selected?.component.entityId ?? null;
  const [loaded, setLoaded] = useState<{
    readonly entityId: string;
    readonly parameters: readonly ParameterDefinition[];
    readonly values: readonly ObjectParameter[];
  } | null>(null);
  useAnswerEffect([], (failed) => {
    if (entityId === null || kind === null) {
      return;
    }
    let current = true;
    void Promise.all([
      backend.branchParameterList(branch, kind),
      backend.branchObjectParameters(branch, [entityId]),
    ]).then(([parameters, values]) => {
      if (current) {
        setLoaded(
          parameters.status === "ok" && values.status === "ok"
            ? { entityId, parameters: parameters.data, values: values.data }
            : null,
        );
        if (parameters.status === "error" || values.status === "error") {
          failed();
        }
      }
    });
    return () => {
      current = false;
    };
  }, [backend, branch, entityId, kind, scene]);
  const note = `Nur lesbar: ${branch}`;
  const shown = loaded !== null && loaded.entityId === entityId ? loaded : null;
  const fields =
    shown === null || selected === null
      ? []
      : selected.kind === "wall"
        ? wallFields(
            {
              thickness: selected.component.thickness,
              height: selected.component.height,
              ...shown,
              attributes: null,
            },
            format,
            { parameter: () => undefined, referenceSide: () => undefined },
          )
        : selected.kind === "slab"
          ? slabFields(
              {
                ...shown,
                thickness: selected.component.thickness,
                top: selected.component.top,
                attributes: null,
              },
              format,
              { parameter: () => undefined },
            )
          : selected.kind === "stair"
            ? stairFields(shown, units, { parameter: () => undefined })
            : windowFields(shown.parameters, shown.values, format, () => undefined);
  useInfobox(fields.map((field) => readOnlyField(field, note)));
}

/**
 * Of `branches` only the current one: a view on another branch compares with it or with a
 * commit, never with a third branch (Out of Scope of #355: a comparison of two branches of
 * which none is the current one).
 */
export function currentOnly(branches: readonly ModelBranch[]): readonly ModelBranch[] {
  return branches.filter((branch) => branch.current);
}

/** The Plan-Geometrie-Schlüssel of `scene`, whose floor plan draws no meshes. */
function planKeysOf(scene: StoreyScene): ReadonlySet<string> {
  return keysOfPlans(scene.planKeys);
}

/** The floor plan of the Storey `storeyId` without anything, until the core sent it. */
function emptyScene(storeyId: string): StoreyScene {
  return {
    storeyId,
    meshes: [],
    walls: [],
    surfaces: [],
    parts: [],
    cutPolygons: [],
    outlines: [],
    hatchPatterns: [],
    pens: [],
    lines: [],
    lineTypes: [],
  };
}
