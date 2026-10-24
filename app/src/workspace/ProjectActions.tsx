import { useAction } from "../layout/contract";
import { useAccountsAction } from "./AccountsDialog";
import { useAttributeActions } from "./AttributeEditor";
import type { ChangeHandler } from "./Changes";
import { useHistoryActions } from "./History";
import { useModelCommitAction } from "./ModelCommitDialog";
import { useProjectSettingsAction } from "./ProjectSettingsDialog";
import type { SpecialSnap } from "./SpecialSnap";
import { useSpecialSnapAction } from "./SpecialSnapDialog";
import { useStoreysAction } from "./StoreysDialog";
import { useThreeDAction } from "./ThreeDView";
import { useWorkEnvironmentAction } from "./WorkEnvironmentDialog";

/**
 * The actions of the open project itself, not of a tab, offered through the layout
 * contract while it is mounted, so that a later shell can show them elsewhere: „Rückgängig“
 * and „Wiederholen“ with the names of the next Undo Steps `undo` and `redo` and the
 * history of Rückgängig `undoSteps` (see {@link useHistoryActions}, which gets
 * `onHistoryStep` and `handleChange`), „Model Commit“,
 * „Projekt-Einstellungen“ and „Geschosse“ (both of the menu „Projekt“), the attribute
 * editors (menu „Attribute“), „Arbeitsumgebung“ and „Konten“ (menu „Einstellungen“), „3D“ and the switch
 * „Fang“, pressed while `snapping` is on, which hands the other state to `onSnappingChange`,
 * and the switch „Raster“, pressed while the construction grid is shown (`gridVisible`),
 * which hands the other state to `onGridVisibleChange`, the switch „Rasterfang“, pressed
 * while points snap to the grid (`gridSnap`), which hands the other state to
 * `onGridSnapChange`, and „Sonderfang“, pressed while `specialSnap` is chosen, which opens
 * its dialog, and „Projekt schließen“ at the end of the menu „Projekt“, which hands on to
 * `onCloseProject` (#206). It shows nothing itself.
 */
export function ProjectActions({
  undo,
  undoSteps,
  redo,
  onHistoryStep,
  handleChange,
  snapping,
  onSnappingChange,
  gridVisible,
  onGridVisibleChange,
  gridSnap,
  onGridSnapChange,
  specialSnap,
  onCloseProject,
}: {
  undo: string | null;
  undoSteps: readonly string[];
  redo: string | null;
  onHistoryStep: () => void;
  handleChange: ChangeHandler;
  snapping: boolean;
  onSnappingChange: (snapping: boolean) => void;
  gridVisible: boolean;
  onGridVisibleChange: (visible: boolean) => void;
  gridSnap: boolean;
  onGridSnapChange: (snap: boolean) => void;
  specialSnap: SpecialSnap | null;
  onCloseProject: () => void;
}): null {
  useHistoryActions({ undo, undoSteps, redo, onStep: onHistoryStep, handleChange });
  useModelCommitAction();
  useProjectSettingsAction();
  useStoreysAction();
  useAttributeActions();
  useThreeDAction();
  useWorkEnvironmentAction();
  useAccountsAction();
  useAction({
    id: "snapping",
    label: "Fang",
    title:
      "Punktfang: Punkte rasten an Wandenden, Mitten, Schnittpunkten und Bezugslinien ein. Shift rastet die Richtung ein, Alt hebt den Punktfang auf.",
    group: "snap",
    icon: "snap",
    pressed: snapping,
    run: () => onSnappingChange(!snapping),
  });
  useAction({
    id: "grid",
    label: "Raster",
    title: "Raster: Konstruktionsraster im Grundriss zeigen",
    group: "snap",
    icon: "grid",
    pressed: gridVisible,
    run: () => onGridVisibleChange(!gridVisible),
  });
  useAction({
    id: "grid-snap",
    label: "Rasterfang",
    title:
      "Rasterfang: Punkte rasten an Kreuzungen und Linien des Konstruktionsrasters ein, nach allen Fangpunkten an Bauteilen. Alt hebt ihn auf.",
    group: "snap",
    icon: "grid-snap",
    pressed: gridSnap,
    run: () => onGridSnapChange(!gridSnap),
  });
  useSpecialSnapAction(specialSnap);
  useAction({
    id: "close-project",
    label: "Projekt schließen",
    title: "Projekt schließen und zur Startseite",
    menu: "project",
    run: onCloseProject,
  });
  return null;
}
