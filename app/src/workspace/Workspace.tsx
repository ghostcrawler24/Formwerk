import { useCallback, useMemo, useState } from "react";

import type {
  ProjectDiagnostic,
  ProjectState,
  ProjectStorey,
  StoreyScene,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { Shell } from "../layout/Shell";
import { useToast } from "../toast/useToast";
import { changeHandler, type ChangeHandler } from "./Changes";
import { FloorPlan, floorPlanTitle } from "./FloorPlan";
import { MODEL_COMMIT_DIALOG, ModelCommitDialog } from "./ModelCommitDialog";
import { ProjectActions } from "./ProjectActions";
import { Statusbar } from "./Statusbar";
import { STOREYS_DIALOG, StoreysDialog } from "./StoreysDialog";
import { floorPlanId } from "./StoreySwitcher";
import { Topbar } from "./Topbar";
import { ValidationPanel } from "./ValidationPanel";

/**
 * The open project: registers its components with the layout contract and leaves their
 * arrangement to the shell. A component that changes the project, like the wall tool,
 * hands the answer of the backend to one {@link ChangeHandler}: the new state goes to
 * `onChanged`, the message of a blocked change or an error appears as a toast, like other
 * short messages of the components (the confirmation of a Model Commit). „Projekt
 * schließen“ closes the project in the backend and then hands on to `onClosed`. Each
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
  const closeProject = useCallback(async () => {
    await backend.closeProject();
    onClosed();
  }, [backend, onClosed]);
  const registrations = useMemo(
    () =>
      workspaceRegistrations({
        project,
        onChanged,
        handleChange,
        closeProject: () => void closeProject(),
        showToast,
        cancelInputSignal,
        cancelInput,
      }),
    [project, onChanged, handleChange, closeProject, showToast, cancelInputSignal, cancelInput],
  );
  return (
    <>
      <Shell registrations={registrations} />
      {toast}
    </>
  );
}

/**
 * Every component of the open project, with its preferred place. A new panel, tab or
 * dialog gets its entry here; it gets what it needs of the project as props,
 * `handleChange` (or `onChanged`, if it shows the messages itself) if it changes the
 * project, and `showToast` for a short message. Each new `cancelInputSignal` tells the
 * floor plans to drop a begun input; `cancelInput` gives the next one.
 */
function workspaceRegistrations({
  project,
  onChanged,
  handleChange,
  closeProject,
  showToast,
  cancelInputSignal,
  cancelInput,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
  handleChange: ChangeHandler;
  closeProject: () => void;
  showToast: (message: string) => void;
  cancelInputSignal: number;
  cancelInput: () => void;
}): Registration[] {
  return [
    {
      id: "topbar",
      title: "Topbar",
      place: "topbar",
      component: (
        <>
          <ProjectActions
            undoSteps={project.undoSteps}
            redo={project.redo}
            onHistoryStep={cancelInput}
            handleChange={handleChange}
          />
          <Topbar projectName={project.name} onCloseProject={closeProject} />
        </>
      ),
    },
    ...project.storeys.map(
      (storey): Registration => ({
        id: floorPlanId(storey.id),
        title: floorPlanTitle(storey),
        place: "center",
        component: (
          <FloorPlan
            storey={storey}
            storeys={project.storeys}
            scene={sceneOf(project, storey.id)}
            sceneBelow={sceneBelow(project, storey)}
            cancelInputSignal={cancelInputSignal}
            handleChange={handleChange}
          />
        ),
      }),
    ),
    {
      id: "validation",
      title: "Prüfung",
      place: "right",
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
  ];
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
    }
  );
}
