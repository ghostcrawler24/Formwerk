import { useEffect, useMemo, useRef, useState } from "react";

import type {
  CompareScene,
  ModelBranch,
  ObjectParameter,
  ParameterDefinition,
  ProjectStorey,
  SceneWall,
  StoreyScene,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useInfobox, useLayoutContract, type InfoboxField } from "../layout/contract";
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
import { CHANGES_PANEL } from "./ChangesPanel";
import { useBranchClipboardActions } from "./Clipboard";
import { CompareChoice } from "./CompareChoice";
import { compareCaption, type Compared, type CompareSettings } from "./CompareMode";
import { CompareSwitch } from "./CompareSwitch";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { requestBranchSwitch } from "./GitBranches";
import type { InputAids } from "./InputAids";
import { MEASURE_TOOL, useMeasureTool } from "./MeasureTool";
import { OverlayChoice, overlayBranches, useOverlays } from "./Overlays";
import type { PointerField } from "./PointerField";
import { PointerInput } from "./PointerInput";
import { usePointerState } from "./PointerState";
import { SELECTION_METHOD, useSelection, type Selection } from "./Selection";
import { SELECTION_TOOL } from "./SelectionTool";
import { useSessionSetting } from "./SessionSettings";
import { floorPlanId } from "./StoreySwitcher";
import { TOOLS } from "./ToolRegistry";
import { useUnits } from "./Units";
import { ViewHead } from "./ViewHead";
import { infoboxLengthFormat, wallFields } from "./WallInfobox";
// The bar „Alles zeigen“ over the top right corner, as in every floor plan.
import "./FloorPlan.css";
import "./BranchFloorPlan.css";

/**
 * The floor plan of the Storey `storey` on the Model Branch `branch` (#385), a view on a branch
 * other than the current one, only to look at: the core draws it from the state of the last
 * commit of the branch, without a checkout (`branchScene`), anew with every `reload` (a new
 * state of the project, e.g. another Pen Set or Umbau-Filter of the session) and with every
 * Model Commit (#393). The head of the view ({@link ViewHead}) holds the band „Nur lesbar:
 * <branch>“ with the button „Zu <branch> wechseln“, the switch of the list of branches with
 * its question about Working Changes (see {@link requestBranchSwitch}); once the switch took
 * place, the floor plan of the Storey on the now current branch is shown, and the view stays
 * on its branch, without the button (#393). Once the branch is deleted, the floor plan is shown
 * instead (the workspace drops the view).
 *
 * The band also holds „Auswahl in <aktueller Branch> übernehmen“ (#389): the selection goes
 * to `takeOverFromBranch`, a change of the current branch like any other, whose answer goes to
 * `handleChange` (a blocked change or a window without its wall as a toast). The context menu
 * of a component, with „Auswahl“ on, offers the same, „Kopieren“ and „Zu <branch> wechseln“;
 * Strg+C copies the selection into the Zwischenablage of the app (`branchCopyToClipboard`),
 * „Einfügen“ works only in a view of the current branch.
 *
 * Of the tools only „Auswahl“ (a click or a rectangle) and „Messen“ work, with their keys Q and
 * M; the others stand greyed out in the toolbar and their keys do nothing, nor do Entf and the
 * Edit Actions but „Kopieren“. With exactly one wall selected, the infobox shows its values on
 * the branch (`branchObjectParameters`), every field read only. „Alles zeigen“ and Pos1 show
 * the whole plan. Its selection is its own: the panels act on the view of the current branch.
 *
 * Its head has the switch *Vergleich* as a floor plan has (#394): while `comparing`, the plan is
 * drawn in the colours of `comparison`, the last commit of the branch against the base of
 * `compareSettings` (by default the last commit of the current branch), without the Working
 * Changes; the head names both and chooses the base and „Geändert violett“.
 */
export function BranchFloorPlan({
  storey,
  branch,
  aids,
  reload,
  handleChange,
  branches,
  overlaid,
  seenBranches,
  onOverlaidChange,
  comparing,
  comparison,
  onCompareChange,
  compareSettings,
  onCompareSettingsChange,
}: {
  storey: ProjectStorey;
  branch: string;
  aids: InputAids;
  reload: unknown;
  handleChange: ChangeHandler;
  /** The Model Branches of the project, empty until the core answered. */
  branches: readonly ModelBranch[];
  /** The branches the view overlays, the colours' order and the change, as in {@link FloorPlan}. */
  overlaid: readonly string[];
  seenBranches: readonly string[];
  onOverlaidChange: (overlaid: readonly string[]) => void;
  /** Whether the view is in the Compare Mode (#394), which the caller keeps for the tab. */
  comparing: boolean;
  /** The comparison of the view while `comparing`; `null` until the core answers. */
  comparison: (CompareScene & Compared) | null;
  onCompareChange: (comparing: boolean) => void;
  compareSettings: CompareSettings;
  onCompareSettingsChange: (settings: CompareSettings) => void;
}) {
  const backend = useBackend();
  const contract = useLayoutContract();
  const loadAgain = useBranchReload(reload);
  const target = currentBranch(branches);
  const isCurrent = target === branch;
  useReturnWhenDeleted(branch, floorPlanId(storey.id));
  const [loaded, setLoaded] = useState<StoreyScene | null>(null);
  // Why the core gives no floor plan, e.g. a branch deleted meanwhile.
  const [refusal, setRefusal] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    void backend.branchScene(branch, storey.id).then((result) => {
      if (!current) {
        return;
      }
      if (result.status === "ok") {
        setLoaded(result.data);
        setRefusal(null);
      } else {
        setRefusal(result.error.message);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, branch, storey.id, loadAgain]);
  const empty = useMemo(() => emptyScene(storey.id), [storey.id]);
  const scene = loaded ?? empty;

  const overlays = useOverlays({ storeyId: storey.id, overlaid, seen: seenBranches, reload });
  const tools = useReadOnlyTools({ scene, aids });
  useBranchWallInfobox({ branch, selection: tools.selection, walls: scene.walls });
  const pointer = usePointerState({ aids, preview: tools.preview, tool: null });
  const [showAllSignal, setShowAllSignal] = useState(0);
  const showAll = () => setShowAllSignal((signal) => signal + 1);
  useShortcuts({ Home: showAll });

  // The Compare Mode in the colours of the working environment, as in a floor plan.
  const viewportComparison = useMemo(
    () =>
      comparing && comparison !== null
        ? {
            colours: aids.environment.compareColors,
            changedAsOverlay: compareSettings.changedAsOverlay,
            marks: comparison.marks,
            baseMeshes: comparison.baseMeshes,
            baseOutlines: comparison.baseOutlines,
          }
        : null,
    [comparing, comparison, aids.environment.compareColors, compareSettings.changedAsOverlay],
  );
  const [switchedOn, setSwitchedOn] = useState(false);
  useEffect(() => {
    if (switchedOn && comparing) {
      setSwitchedOn(false);
      contract.showPanel(CHANGES_PANEL);
    }
  }, [switchedOn, comparing, contract]);

  const switchToBranch = () =>
    requestBranchSwitch(branch, () => {
      if (loaded !== null) {
        contract.openTab(floorPlanId(storey.id));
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
      .then(handleChange)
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
    { id: "take-over", label: takeOverLabel, disabled: !selected, run: takeOver },
    copy,
    { id: "switch", label: `Zu ${branch} wechseln`, run: switchToBranch },
  ];

  return (
    <div className="branch-floor-plan">
      <ViewHead>
        <ReadOnlyBand
          branch={branch}
          current={isCurrent}
          onSwitch={switchToBranch}
          takeOver={{ label: takeOverLabel, disabled: !selected, run: takeOver }}
        />
        <CompareSwitch
          on={comparing}
          caption={comparing ? compareCaption(comparison) : null}
          onToggle={() => {
            setSwitchedOn(!comparing);
            onCompareChange(!comparing);
          }}
        >
          <CompareChoice
            settings={compareSettings}
            onChange={onCompareSettingsChange}
            reload={comparison}
          />
        </CompareSwitch>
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
          overlays={overlays}
          preview={tools.preview}
          highlighted={tools.highlighted}
          comparison={viewportComparison}
          pointerStyle={pointer.style}
          pointerSnap={pointer.snap}
          onPick={tools.onPick}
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

/**
 * The band of a view on a branch: „Nur lesbar: <branch>“, the button „Zu <branch> wechseln“
 * (`onSwitch`) and the button „Auswahl in <aktueller Branch> übernehmen“ (`takeOver`, greyed
 * out without a selection, #389). On the current branch (`current`, #393) the band says so,
 * with what the view leaves out, and has neither button (`takeOver` is optional then: the 3D
 * view has none).
 */
export function ReadOnlyBand({
  branch,
  current,
  onSwitch,
  takeOver,
}: {
  branch: string;
  current: boolean;
  onSwitch: () => void;
  takeOver?: { label: string; disabled: boolean; run: () => void };
}) {
  return (
    <div className="read-only-band" role="note">
      <span className="read-only-band-text">
        Nur lesbar: {branch}
        {current && " (aktueller Branch, Stand des letzten Commits)"}
      </span>
      {!current && (
        <button type="button" className="btn" onClick={onSwitch}>
          Zu {branch} wechseln
        </button>
      )}
      {!current && takeOver !== undefined && (
        <button type="button" className="btn" disabled={takeOver.disabled} onClick={takeOver.run}>
          {takeOver.label}
        </button>
      )}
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
function useReadOnlyTools({ scene, aids }: { scene: StoreyScene; aids: InputAids }): ReadOnlyTools {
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
 * with exactly one wall of `walls` selected, the fields of the infobox of a wall (see
 * {@link wallFields}) with its values on the branch, loaded anew for every new scene, each read
 * only with the note „Nur lesbar: <branch>“; otherwise nothing.
 */
function useBranchWallInfobox({
  branch,
  selection,
  walls,
}: {
  branch: string;
  selection: Selection;
  walls: readonly SceneWall[];
}): void {
  const backend = useBackend();
  const units = useUnits();
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [selectedId] = selection.ids.size === 1 ? selection.ids : [];
  const wall = walls.find((candidate) => candidate.entityId === selectedId);
  const wallId = wall?.entityId ?? null;
  const [loaded, setLoaded] = useState<{
    readonly wallId: string;
    readonly parameters: readonly ParameterDefinition[];
    readonly values: readonly ObjectParameter[];
  } | null>(null);
  useEffect(() => {
    if (wallId === null) {
      return;
    }
    let current = true;
    void Promise.all([
      backend.parameterList("wall"),
      backend.branchObjectParameters(branch, [wallId]),
    ]).then(([parameters, values]) => {
      if (current) {
        setLoaded(
          parameters.status === "ok" && values.status === "ok"
            ? { wallId, parameters: parameters.data, values: values.data }
            : null,
        );
      }
    });
    return () => {
      current = false;
    };
  }, [backend, branch, wallId, walls]);
  const note = `Nur lesbar: ${branch}`;
  const fields =
    wall === undefined || loaded === null || loaded.wallId !== wall.entityId
      ? []
      : wallFields(
          {
            thickness: wall.thickness,
            height: wall.height,
            parameters: loaded.parameters,
            values: loaded.values,
            attributes: null,
          },
          format,
          { parameter: () => undefined, referenceSide: () => undefined },
        ).map((field) => readOnly(field, note));
  useInfobox(fields);
}

/** `field` only to look at, with `note` as why; a choice without previews and symbols. */
function readOnly(field: InfoboxField, note: string): InfoboxField {
  switch (field.kind) {
    case "length":
      return { ...field, readOnly: true, note };
    case "cycle":
      return { ...field, readOnly: true };
    case "choice":
      return {
        ...field,
        readOnly: true,
        note,
        options: field.options.map(({ value, label }) => ({ value, label })),
      };
  }
}

/** The floor plan of the Storey `storeyId` without anything, until the core sent it. */
function emptyScene(storeyId: string): StoreyScene {
  return {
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
  };
}
