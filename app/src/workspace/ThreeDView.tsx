import { useEffect, useMemo, useState, type ReactNode } from "react";

import type { AllStoreysScene, CompareModelScene, ProjectState } from "../backend/BackendClient";
import { useAction, useLayoutContract } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import {
  ModelViewportView,
  type ModelDisplayMode,
  type ViewportCompareColours,
  type ViewportPointerStyle,
} from "../viewport";
import { useAiPreview } from "./AiOpenSet";
import type { ChangeHandler } from "./Changes";
import { useClipboardActions } from "./Clipboard";
import { CHANGES_PANEL } from "./ChangesPanel";
import { CompareChoice } from "./CompareChoice";
import { compareCaption, type Compared, type CompareSettings } from "./CompareMode";
import { CompareSwitch } from "./CompareSwitch";
import { NotesSwitch } from "./NotesPanel";
import { useObjectSettingsDialog } from "./ObjectSettingsDialog";
import { useSelection } from "./Selection";
import { useSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import { ViewHead } from "./ViewHead";
import "./ThreeDView.css";

/** The id of the tab 3D in the layout contract. */
export const THREE_D_VIEW = "3d";

/** Title of the tab 3D. */
export const THREE_D_TITLE = "3D";

/** The display modes (Darstellungsarten) of the tab 3D with their names, in this order. */
const DISPLAY_MODES: readonly { mode: ModelDisplayMode; label: string }[] = [
  { mode: "shaded", label: "Einfach schattiert" },
  { mode: "rendered", label: "Voll gerendert" },
];

/**
 * The tab 3D: the walls of all Storeys perspectively, as the backend sends them in
 * `scene`, in the display mode `displayMode`. A switch over the view chooses it and hands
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
 * With a Markierungsbereich in the floor plan shown last (#162), it shows only the
 * components that touch it, `marked`, whole; Strg+A selects every component it shows, and
 * *Suchen & Auswählen* keeps to them. Escape, once nothing is selected, and the button
 * „Markierungsbereich entfernen“ over the view hand on to `onRemoveMarquee`, which removes it.
 *
 * Its head ({@link ViewHead}, a strip over the view) has the switch *Vergleich* (#390): while
 * `comparing`, which the caller keeps for the tab and `onCompareChange` switches, the model
 * is drawn in `compareColors` by the comparison `comparison` of the Working Changes with the
 * base of `compareSettings`, as the floor plans are, and the panel „Änderungen“ comes into
 * sight; beside the switch the head chooses the base and „Geändert violett“ (#394), which go to
 * `onCompareSettingsChange`.
 *
 * Over the view it draws the pointer of the floor plan (#276), `pointerStyle`, the one the
 * working environment chose.
 */
export function ThreeDView({
  scene,
  lastFloorPlan,
  displayMode,
  onDisplayModeChange,
  pointerStyle,
  onChanged,
  handleChange,
  pasteStoreyId,
  selectionTargets,
  marked,
  onRemoveMarquee,
  compareColors,
  comparing,
  comparison,
  onCompareChange,
  compareSettings,
  onCompareSettingsChange,
}: {
  scene: AllStoreysScene;
  lastFloorPlan: () => string | null;
  displayMode: ModelDisplayMode;
  onDisplayModeChange: (mode: ModelDisplayMode) => void;
  pointerStyle: ViewportPointerStyle;
  onChanged: (state: ProjectState) => void;
  handleChange: ChangeHandler;
  /** The Storey Einfügen puts the copies on; `null` without a Storey. */
  pasteStoreyId: string | null;
  selectionTargets: SelectionTargets;
  /** The IDs of the components in the Markierungsbereich; `null` without one: all. */
  marked: ReadonlySet<string> | null;
  onRemoveMarquee: () => void;
  /** The colours of the Compare Mode, from the working environment (#391). */
  compareColors: ViewportCompareColours;
  comparing: boolean;
  /** The comparison of the model while `comparing`; `null` until the core answers. */
  comparison: (CompareModelScene & Compared) | null;
  onCompareChange: (comparing: boolean) => void;
  /** The base and the display of the changed of the Compare Mode of the tab (#394). */
  compareSettings: CompareSettings;
  onCompareSettingsChange: (settings: CompareSettings) => void;
}) {
  const contract = useLayoutContract();
  const shown = useMemo(
    (): AllStoreysScene =>
      marked === null
        ? scene
        : { ...scene, meshes: scene.meshes.filter((mesh) => marked.has(mesh.entityId)) },
    [scene, marked],
  );
  const selection = useSelection(shown);
  // The preview of an open AI Change Set (#223), drawn with the model.
  const proposal = useAiPreview()?.allStoreysScene ?? null;
  useSelectionTarget(selectionTargets, null, selection, (entityIds) =>
    marked === null ? entityIds : entityIds.filter((id) => marked.has(id)),
  );
  /** Opens the settings dialog for the walls `entityIds`, the only components of M3. */
  const openSettings = useObjectSettingsDialog(onChanged);
  // No tool to stop here before „Ausschneiden“ or „Einfügen“.
  useClipboardActions({ storeyId: pasteStoreyId, selection, before: () => {}, handleChange });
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
  const viewportComparison = useMemo(
    () =>
      comparing && comparison !== null
        ? {
            colours: compareColors,
            changedAsOverlay: compareSettings.changedAsOverlay,
            marks: comparison.marks,
            baseMeshes: comparison.baseMeshes,
          }
        : null,
    [comparing, comparison, compareColors, compareSettings.changedAsOverlay],
  );
  // Switched on, the panel „Änderungen“ comes into sight, once its registration is there.
  const [switchedOn, setSwitchedOn] = useState(false);
  useEffect(() => {
    if (switchedOn && comparing) {
      setSwitchedOn(false);
      contract.showPanel(CHANGES_PANEL);
    }
  }, [switchedOn, comparing, contract]);
  useEffect(() => {
    contract.setStatus("hint", selection.hint);
    return () => contract.setStatus("hint", null);
  }, [contract, selection.hint]);

  return (
    <div className="three-d-view">
      <ViewHead>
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
        {comparing && <NotesSwitch />}
      </ViewHead>
      <div className="three-d-body">
        <ModelViewportView
          label={THREE_D_TITLE}
          scene={shown}
          highlighted={selection.ids}
          proposed={proposal}
          comparison={viewportComparison}
          displayMode={displayMode}
          pointerStyle={pointerStyle}
          onPick={(entityId, { shift }) => selection.click(entityId, shift)}
          onOpen={(entityId) => {
            if (selection.ids.has(entityId)) {
              openSettings([...selection.ids]);
            } else if (selection.selectable([entityId]).length > 0) {
              // A component on a locked Layer (#171) gets no settings.
              selection.click(entityId, false);
              openSettings([entityId]);
            }
          }}
        />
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

/**
 * A floor plan as a tab: while it is shown, it is the floor plan shown last (`onShown`
 * gets its tab's `id`), and F3 switches to 3D, as in Archicad; F2, the key of the floor
 * plan, does nothing here. Tab belongs to the tools: it steps through the components under
 * the pointer (see `StepThrough.ts`).
 */
export function FloorPlanTab({
  id,
  onShown,
  children,
}: {
  id: string;
  onShown: (id: string) => void;
  children: ReactNode;
}) {
  const contract = useLayoutContract();
  useEffect(() => onShown(id), [id, onShown]);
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
