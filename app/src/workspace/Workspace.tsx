import { useCallback, useMemo, useState } from "react";

import type { ProjectDiagnostic, ProjectState, StoreyScene } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { Registration } from "../layout/contract";
import { Shell } from "../layout/Shell";
import { useToast } from "../toast/useToast";
import { FloorPlan, floorPlanTitle } from "./FloorPlan";
import { MODEL_COMMIT_DIALOG, ModelCommitDialog } from "./ModelCommitDialog";
import { Statusbar } from "./Statusbar";
import { STOREYS_DIALOG, StoreysDialog } from "./StoreysDialog";
import { Topbar } from "./Topbar";
import { ValidationPanel } from "./ValidationPanel";

/**
 * The open project: registers its components with the layout contract and leaves their
 * arrangement to the shell. A component that changes the project, like the wall tool,
 * hands the new state from the backend to `onChanged`. „Projekt schließen“ closes the
 * project in the backend and then hands on to `onClosed`. Short messages of the
 * components, like the confirmation of a Model Commit, appear as a toast. It counts the
 * Rückgängig and Wiederholen started in the topbar, so that the floor plan drops an input
 * it has begun.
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
  const [historySteps, setHistorySteps] = useState(0);
  const countHistoryStep = useCallback(() => setHistorySteps((count) => count + 1), []);
  const closeProject = useCallback(async () => {
    await backend.closeProject();
    onClosed();
  }, [backend, onClosed]);
  const registrations = useMemo(
    () =>
      workspaceRegistrations({
        project,
        onChanged,
        closeProject: () => void closeProject(),
        showToast,
        historySteps,
        countHistoryStep,
      }),
    [project, onChanged, closeProject, showToast, historySteps, countHistoryStep],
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
 * dialog gets its entry here; it gets what it needs of the project as props, `onChanged`
 * if it changes the project, and `showToast` for a short message. `historySteps` counts the
 * Rückgängig and Wiederholen started so far; `countHistoryStep` counts one more.
 */
function workspaceRegistrations({
  project,
  onChanged,
  closeProject,
  showToast,
  historySteps,
  countHistoryStep,
}: {
  project: ProjectState;
  onChanged: (state: ProjectState) => void;
  closeProject: () => void;
  showToast: (message: string) => void;
  historySteps: number;
  countHistoryStep: () => void;
}): Registration[] {
  return [
    {
      id: "topbar",
      title: "Topbar",
      place: "topbar",
      component: (
        <Topbar
          projectName={project.name}
          undo={project.undo}
          redo={project.redo}
          onHistoryStep={countHistoryStep}
          onChanged={onChanged}
          notify={showToast}
          onCloseProject={closeProject}
        />
      ),
    },
    ...project.storeys.map(
      (storey): Registration => ({
        id: `floor-plan:${storey.id}`,
        title: floorPlanTitle(storey),
        place: "center",
        component: (
          <FloorPlan
            storey={storey}
            scene={sceneOf(project, storey.id)}
            historySteps={historySteps}
            onChanged={onChanged}
            notify={showToast}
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

/** The scene of the Storey `storeyId`; empty if the project state has none for it. */
function sceneOf(project: ProjectState, storeyId: string): StoreyScene {
  return (
    project.scenes.find((scene) => scene.storeyId === storeyId) ?? { storeyId, meshes: [] }
  );
}
