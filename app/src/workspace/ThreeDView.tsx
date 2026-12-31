import { useEffect, useMemo, useState, type ReactNode } from "react";

import type {
  AllStoreysScene,
  CompareModelScene,
  ModelBranch,
  ProjectRenovationFilter,
  ProjectState,
} from "../backend/BackendClient";
import { useMeshStore } from "../backend/BackendContext";
import { useAction, useLayoutContract } from "../layout/contract";
import { useProject } from "../project/ProjectContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import {
  ModelViewportView,
  type ModelDisplayMode,
  type ModelHit,
  type ViewportCompareColours,
  type ViewportPointerStyle,
} from "../viewport";
import { useAiPreview } from "./AiOpenSet";
import type { ChangeHandler } from "./Changes";
import { useClipboardActions } from "./Clipboard";
import { markedOf, touchedBy, useMarqueeSubjects, type Marquee } from "./Marquee";
import { CompareHead } from "./CompareHead";
import { useBlockMoveActions } from "./BlockMoveActions";
import { useDetailComponents, useNestableComponents, useUndrawnIds } from "./ComponentListSource";
import { ContextMenu, type ContextMenuItem } from "./ContextMenu";
import { useDetailActions, useDetailMenu } from "./DetailActions";
import { useHostPick } from "./HostPick";
import { useViewportComparison, type Compared, type ViewCompare } from "./CompareMode";
import { useObjectSettingsDialog } from "./ObjectSettingsDialog";
import { usePartInfobox } from "./PartInfobox";
import { useSelection } from "./Selection";
import { useReveal, useSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import { sceneOf } from "./StoreyScenes";
import { ViewChoice } from "./ViewChoice";
import { ViewHead } from "./ViewHead";
import "./ThreeDView.css";

/** The id of the tab 3D in the layout contract. */
export const THREE_D_VIEW = "3d";

/** Title of the tab 3D. */
export const THREE_D_TITLE = "3D";

/** With a Markierungsbereich: the same empty list every render. */
const NO_UNDRAWN: readonly string[] = [];

const allStoreysOf = (project: ProjectState): AllStoreysScene => project.allStoreysScene;
const storeyScenesOf = (project: ProjectState) => project.scenes;
const NO_RENOVATION_FILTERS: readonly ProjectRenovationFilter[] = [];
const renovationFiltersOf = (project: ProjectState) =>
  project.renovationFilters ?? NO_RENOVATION_FILTERS;
const renovationFilterOf = (project: ProjectState) => project.renovationFilter ?? "";

/** The display modes (Darstellungsarten) of the tab 3D with their names, in this order. */
const DISPLAY_MODES: readonly { mode: ModelDisplayMode; label: string }[] = [
  { mode: "shaded", label: "Einfach schattiert" },
  { mode: "rendered", label: "Voll gerendert" },
];

/**
 * The tab 3D: the walls of all Storeys perspectively, as the project store has them (#627),
 * in the display mode `displayMode`. A switch over the view chooses it and hands
 * the choice to `onDisplayModeChange`; it belongs to the tab, not to the project, so the
 * caller keeps it while the tab is not shown and nothing goes to the backend. A click
 * selects like the tool „Auswahl“ in the floor plan (Shift adds or takes out), shown
 * highlighted and in the hint text; selecting calls no backend. Editing (moving and the
 * like) happens only in the floor plan, so it offers no tool. Tab switches to the floor
 * plan shown last, the tab with the id `lastFloorPlan()`. A double click on a
 * wall, or Strg+T with a selection, opens the settings dialog, which hands a new project
 * state to `onChanged`: the whole selection if the wall is in it, otherwise the wall alone, which
 * it selects. Strg+T without a selection does nothing, as in the floor plan with „Auswahl“
 * on: the only tool here has no Werkzeug-Voreinstellungen. While it is shown, its selection
 * is the one `selectionTargets` hands to the panel *Suchen & Auswählen*, for every Storey.
 * Kopieren, Ausschneiden and Einfügen (#325) work as in the floor plan, with the same keys
 * and entries of the menu *Bearbeiten* (see {@link useClipboardActions}): Einfügen puts the
 * copies on `pasteStoreyId`, the Storey of the floor plan shown last; every answer of the
 * backend goes to `handleChange`.
 *
 * With a Markierungsbereich `marquee` in the floor plan shown last (#162), that of the Storey
 * `marqueeStoreyId`, it shows only the components that touch it, whole, with „einfach“ those of
 * that Storey, with „alle Geschosse“ those of every one; Strg+A selects every component it
 * shows, and *Suchen & Auswählen* keeps to them. Escape, once nothing is selected, and the button
 * „Markierungsbereich entfernen“ over the view hand on to `onRemoveMarquee`, which removes it.
 *
 * Its head ({@link ViewHead}, a strip over the view) has the parts of the Compare Mode
 * ({@link CompareHead}, #390, #394): while `compare` is on, which the caller keeps for the tab,
 * the model is drawn in `compareColors` by its comparison of the Working Changes with the base
 * the head chose among `branches` and the commits, as the floor plans are. Beside them the choice
 * „Umbau-Filter“ (#326) shows `renovationFilter`, that of 3D alone, for the session (#593); another
 * goes to `onRenovationFilterChange`.
 *
 * Of the Edit Actions only „In Block aufnehmen“ and „Aus Block lösen“ (#642) and „Detail fördern“
 * and „Detail zurücknehmen“ (#647) are here, among the commands of the topbar; while a host is
 * being chosen, a click names it (see {@link useHostPick}).
 *
 * A right click on a component selects it, unless it is selected, and opens a context menu (#647):
 * on a window or door with its details to promote, the one under the pointer first, on a promoted
 * detail with „Detail zurücknehmen“, on every one with „Eigenschaften“. On a component on a locked
 * Layer it opens nothing.
 *
 * The infobox shows the values of the one promoted detail selected (#648, see
 * {@link usePartInfobox}), and of no other component.
 *
 * Over the view it draws the pointer of the floor plan (#276), `pointerStyle`, the one the
 * working environment chose.
 */
export function ThreeDView({
  label = THREE_D_TITLE,
  lastFloorPlan,
  displayMode,
  onDisplayModeChange,
  pointerStyle,
  onChanged,
  handleChange,
  pasteStoreyId,
  selectionTargets,
  marquee,
  marqueeStoreyId,
  onRemoveMarquee,
  compareColors,
  compare,
  branches,
  onRenovationFilterChange,
}: {
  /** The name of the drawing, by default that of the tab 3D. */
  label?: string;
  lastFloorPlan: () => string | null;
  displayMode: ModelDisplayMode;
  onDisplayModeChange: (mode: ModelDisplayMode) => void;
  pointerStyle: ViewportPointerStyle;
  onChanged: (state: ProjectState) => void;
  handleChange: ChangeHandler;
  /** The Storey Einfügen puts the copies on; `null` without a Storey. */
  pasteStoreyId: string | null;
  selectionTargets: SelectionTargets;
  /** The Markierungsbereich; `null` without one: every component shows. */
  marquee: Marquee | null;
  /** The Storey of the floor plan shown last; `null` before one was shown. */
  marqueeStoreyId: string | null;
  onRemoveMarquee: () => void;
  /** The colours of the Compare Mode, from the working environment (#391). */
  compareColors: ViewportCompareColours;
  /** The Compare Mode of the view (#390), which the caller keeps for the tab. */
  compare: ViewCompare<CompareModelScene & Compared>;
  /** The Model Branches of the project, to compare with (#394). */
  branches: readonly ModelBranch[];
  /** Takes the Umbau-Filter chosen for 3D (#326); the scene without the hidden components comes back. */
  onRenovationFilterChange: (filterId: string) => void;
}) {
  const contract = useLayoutContract();
  const meshStore = useMeshStore();
  const scene = useProject(allStoreysOf);
  // Where Kopieren finds the originals (#426).
  const storeyScenes = useProject(storeyScenesOf);
  // The Umbau-Filters of the project and the one of 3D, which hides components (#326).
  const renovationFilters = useProject(renovationFiltersOf);
  const renovationFilter = useProject(renovationFilterOf);
  // The meshes the Markierungsbereich can take, `null` without one.
  const markable = useProject((project) =>
    marquee === null || marqueeStoreyId === null
      ? null
      : (marquee.scope === "single" ? sceneOf(project, marqueeStoreyId) : project.allStoreysScene)
          .meshes,
  );
  const marked = useMemo(
    () =>
      marquee === null || markable === null
        ? null
        : touchedBy(
            marquee.points,
            // What has no mesh does not show in 3D, wherever its outline lies.
            { meshes: markable, outlines: [] },
            (meshKey) => meshStore.geometry(meshKey),
          ),
    [marquee, markable, meshStore],
  );
  const shown = useMemo(
    (): AllStoreysScene =>
      marked === null
        ? scene
        : { ...scene, meshes: scene.meshes.filter((mesh) => marked.has(mesh.entityId)) },
    [scene, marked],
  );
  // What the project has without a drawing, e.g. a Freiform (#554); none of it touches a
  // Markierungsbereich.
  const everyUndrawn = useUndrawnIds(null);
  const undrawn = marked === null ? everyUndrawn : NO_UNDRAWN;
  const selection = useSelection(shown, "touched", undrawn);
  // The preview of an open AI Change Set (#223), drawn with the model.
  const proposal = useAiPreview()?.allStoreysScene ?? null;
  const within = (entityIds: readonly string[]) => markedOf(marked, entityIds);
  const [revealed, reveal] = useReveal();
  useSelectionTarget(selectionTargets, null, selection, within, reveal);
  // What „Kopieren“ and „Ausschneiden“ take of the selection.
  const limited = useMarqueeSubjects(selection, within, marked);
  /** Opens the settings dialog for the components `entityIds`. */
  const openSettings = useObjectSettingsDialog(onChanged, selection.select);
  // No tool to stop here before „Ausschneiden“ or „Einfügen“.
  useClipboardActions({
    storeyId: pasteStoreyId,
    scenes: storeyScenes,
    selection,
    undrawn,
    subjects: limited.subjects,
    before: () => {},
    handleChange,
  });
  useShortcuts({
    "Ctrl+T": () => {
      if (selection.ids.size > 0) {
        openSettings([...selection.ids]);
      }
    },
    F2: () => {
      const floorPlan = lastFloorPlan();
      if (floorPlan !== null) {
        contract.openTab(floorPlan);
      }
    },
    F3: () => {},
    "Ctrl+A": () => selection.select(shown.meshes.map((mesh) => mesh.entityId)),
    // As the last step, after the selection, the Markierungsbereich.
    Escape: () => {
      if (!selection.clear() && marked !== null) {
        onRemoveMarquee();
      }
    },
  });
  // „In Block aufnehmen“ and „Aus Block lösen“ (#642) for what no view draws.
  const nestable = useNestableComponents();
  const hostPick = useHostPick();
  useBlockMoveActions({ ids: selection.ids, nestable, before: hostPick.cancel, handleChange });
  usePartInfobox({ selection, onChange: hostPick.cancel, handleChange });
  const details = useDetailComponents();
  useDetailActions({
    ids: selection.ids,
    details,
    before: hostPick.cancel,
    handleChange,
    selectNew: selection.selectNew,
  });
  const detailMenuOf = useDetailMenu(details, handleChange, selection.selectNew);
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  const openMenu = async (hit: ModelHit | null, at: { readonly x: number; readonly y: number }) => {
    if (hit === null || hostPick.on || selection.selectable([hit.entityId]).length === 0) {
      return;
    }
    const selected = selection.ids.has(hit.entityId);
    if (!selected) {
      selection.click(hit.entityId, false);
    }
    const ids = selected ? selection.ids : new Set([hit.entityId]);
    const items = await detailMenuOf(ids, hit.meshGroup);
    setMenu({
      ...at,
      items: [
        ...(items ?? []),
        { id: "properties", label: "Eigenschaften", run: () => openSettings([...ids]) },
      ],
    });
  };
  const viewportComparison = useViewportComparison(compare, compareColors);
  const hint = hostPick.hint ?? limited.hint ?? selection.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  return (
    <div className="three-d-view">
      <ViewHead>
        <CompareHead compare={compare} branches={branches} />
        <ViewChoice
          label="Umbau-Filter"
          title="Umbau-Filter, nach dem Bauteile in 3D gezeigt werden"
          entries={renovationFilters}
          chosen={renovationFilter}
          onChoose={onRenovationFilterChange}
        />
      </ViewHead>
      <div className="three-d-body">
        <ModelViewportView
          label={label}
          scene={shown}
          geometryOf={(meshKey) => meshStore.geometry(meshKey)}
          highlighted={selection.ids}
          proposed={proposal}
          reveal={revealed}
          comparison={viewportComparison}
          displayMode={displayMode}
          pointerStyle={pointerStyle}
          onPick={(entityId, { shift }) =>
            hostPick.on ? hostPick.pick(entityId) : selection.click(entityId, shift)
          }
          onContextPick={(hit, at) => void openMenu(hit, at)}
          onOpen={(entityId) => {
            if (hostPick.on) {
              return;
            }
            if (selection.ids.has(entityId)) {
              openSettings([...selection.ids]);
            } else if (selection.selectable([entityId]).length > 0) {
              // A component on a locked Layer (#171) gets no settings.
              selection.click(entityId, false);
              openSettings([entityId]);
            }
          }}
        />
        {menu !== null && <ContextMenu {...menu} onClose={() => setMenu(null)} />}
        <div className="three-d-modes" role="radiogroup" aria-label="Darstellungsart">
          {DISPLAY_MODES.map(({ mode, label }) => (
            <button
              key={mode}
              type="button"
              role="radio"
              className="btn"
              aria-checked={mode === displayMode}
              onClick={() => onDisplayModeChange(mode)}
            >
              {label}
            </button>
          ))}
        </div>
        {marked !== null && (
          <div className="three-d-marquee">
            <button type="button" className="btn" onClick={onRemoveMarquee}>
              Markierungsbereich entfernen
            </button>
          </div>
        )}
      </div>
    </div>
  );
}

/** The context menu of a right click, at the pointer. */
interface OpenMenu {
  readonly x: number;
  readonly y: number;
  readonly items: readonly ContextMenuItem[];
}

/**
 * A floor plan as a tab: F3 switches to 3D, as in Archicad; F2, the key of the floor plan,
 * does nothing here. Tab belongs to the tools: it steps through the components under the
 * pointer (see `StepThrough.ts`). That it is shown it tells with `ShownView`.
 */
export function FloorPlanTab({ children }: { children: ReactNode }) {
  const contract = useLayoutContract();
  useShortcuts({ F3: () => contract.openTab(THREE_D_VIEW), F2: () => {} });
  return children;
}

/**
 * Offers the action „3D“ while the calling component is mounted: it opens the tab 3D. It
 * belongs to the project, not to a tab.
 */
export function useThreeDAction(): void {
  const contract = useLayoutContract();
  useAction({
    id: "3d",
    icon: "three-d",
    label: THREE_D_TITLE,
    title: "3D (F3)",
    run: () => contract.openTab(THREE_D_VIEW),
  });
}
