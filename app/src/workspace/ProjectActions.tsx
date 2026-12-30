import type { ProjectSavedView, ProjectState, ProjectStorey } from "../backend/BackendClient";
import { useAction } from "../layout/contract";
import { useCheckForUpdatesAction } from "../layout/updates";
import { useAccountsAction } from "./AccountsDialog";
import { useAttributeActions } from "./AttributeEditor";
import { useCloneAction } from "./CloneDialog";
import type { ChangeHandler } from "./Changes";
import { useHistoryActions } from "./History";
import { useIdMigrationQuestion } from "./IdMigrationQuestion";
import type { InputAids } from "./InputAids";
import { useModelCommitAction } from "./ModelCommitDialog";
import { useProjectSettingsAction } from "./ProjectSettingsDialog";
import { useSavedViewActions } from "./SavedViewSaving";
import { useSelectionMethodAction } from "./SelectionTool";
import { useSpecialSnapAction } from "./SpecialSnapDialog";
import { useStoreysAction } from "./StoreysDialog";
import { useThreeDAction } from "./ThreeDView";
import { useLeaveQuestion } from "./UnsavedLostDialog";
import { useWorkEnvironmentAction } from "./WorkEnvironmentDialog";

/**
 * The actions of the open project itself, not of a tab, offered through the layout
 * contract while it is mounted, so that a later shell can show them elsewhere, with the
 * dialogs they open: „Rückgängig“ and „Wiederholen“ with the names of the next Undo Steps
 * `undo` and `redo` and the history of Rückgängig `undoSteps` (see {@link useHistoryActions},
 * which gets `onHistoryStep` and `handleChange`), „Model Commit“, which hands its
 * confirmation to `notify`, „Projekt-Einstellungen“ and „Geschosse“ of `storeys` (both of the
 * menu „Projekt“), the attribute editors (menu „Attribute“), „Arbeitsumgebung“, „Konten“
 * and „Nach Updates suchen…“ (#531, all menu „Einstellungen“), „3D“, the button „Auswahlmethode“ (#430, see
 * {@link useSelectionMethodAction}) and the switch „Fang“, pressed while the input aids `aids`
 * snap, the switch „Raster“, pressed while the construction grid is shown, the switch
 * „Rasterfang“, pressed while points snap to the grid, and „Sonderfang“, pressed while a
 * special snap is chosen, which opens its dialog; each switch, the Arbeitsumgebung and the
 * Sonderfang hand the new input aids to `onAidsChange`. The dialogs hand a new project state
 * to `onChanged`. „Projekt schließen“ at the end of the menu „Projekt“ hands on to
 * `onCloseProject` (#206), after a question while one of `savedViews` has something unsaved. „Von GitHub öffnen…“ (#407), which clones a project and opens it
 * instead of this one, after the same question, hands it to `onOpened`. „Saved View speichern“ and „Saved View
 * zurücksetzen“ (#581) are for `savedView`, the one of the tab shown, `null` for another tab. If the core names a branch from before the ID
 * system in `idMigrationPending` (#465), it asks about its Working Changes or, with
 * `idMigrationFailure` (#678), says why the migration failed (see
 * {@link useIdMigrationQuestion}). It shows nothing itself.
 */
export function ProjectActions({
  undo,
  undoSteps,
  redo,
  onHistoryStep,
  handleChange,
  onChanged,
  notify,
  storeys,
  aids,
  onAidsChange,
  onCloseProject,
  onOpened,
  idMigrationPending,
  idMigrationFailure,
  savedView,
  savedViews,
}: {
  undo: string | null;
  undoSteps: readonly string[];
  redo: string | null;
  onHistoryStep: () => void;
  handleChange: ChangeHandler;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
  storeys: readonly ProjectStorey[];
  aids: InputAids;
  onAidsChange: (update: (aids: InputAids) => InputAids) => void;
  onCloseProject: () => Promise<void>;
  onOpened: (project: ProjectState) => void;
  idMigrationPending?: string | null;
  idMigrationFailure?: string | null;
  savedView: ProjectSavedView | null;
  savedViews: readonly ProjectSavedView[];
}): null {
  const { snapping, specialSnap } = aids;
  const grid = aids.environment.grid;
  const changeGrid = (change: Partial<typeof grid>) =>
    onAidsChange((current) => ({
      ...current,
      environment: {
        ...current.environment,
        grid: { ...current.environment.grid, ...change },
      },
    }));
  useHistoryActions({ undo, undoSteps, redo, onStep: onHistoryStep, handleChange });
  useModelCommitAction(notify);
  useIdMigrationQuestion(idMigrationPending, idMigrationFailure, onChanged);
  useProjectSettingsAction(onChanged);
  useStoreysAction(storeys, onChanged);
  const askBeforeLeaving = useLeaveQuestion({ savedViews }, onChanged);
  useCloneAction(onOpened, (open) => void askBeforeLeaving("replace", open));
  useSavedViewActions(savedView, { handleChange, onChanged, notify });
  useAttributeActions(onChanged);
  useThreeDAction();
  useSelectionMethodAction();
  useWorkEnvironmentAction(aids.environment, (environment) =>
    onAidsChange((current) => ({ ...current, environment })),
  );
  useAccountsAction();
  useCheckForUpdatesAction();
  useAction({
    id: "snapping",
    label: "Fang",
    title:
      "Punktfang: Punkte rasten an Wandenden, Mitten, Schnittpunkten und Bezugslinien ein. Shift rastet die Richtung ein, Alt hebt den Punktfang auf.",
    group: "snap",
    icon: "snap",
    pressed: snapping,
    run: () => onAidsChange((current) => ({ ...current, snapping: !snapping })),
  });
  useAction({
    id: "grid",
    label: "Raster",
    title: "Raster: Konstruktionsraster im Grundriss zeigen",
    group: "snap",
    icon: "grid",
    pressed: grid.visible,
    run: () => changeGrid({ visible: !grid.visible }),
  });
  useAction({
    id: "grid-snap",
    label: "Rasterfang",
    title:
      "Rasterfang: Punkte rasten an Kreuzungen und Linien des Konstruktionsrasters ein, nach allen Fangpunkten an Bauteilen. Alt hebt ihn auf.",
    group: "snap",
    icon: "grid-snap",
    pressed: grid.snap,
    run: () => changeGrid({ snap: !grid.snap }),
  });
  useSpecialSnapAction(specialSnap, (chosen) =>
    onAidsChange((current) => ({ ...current, specialSnap: chosen })),
  );
  useAction({
    id: "close-project",
    label: "Projekt schließen",
    title: "Projekt schließen und zur Startseite",
    menu: "project",
    run: () => void askBeforeLeaving("close", onCloseProject),
  });
  return null;
}
