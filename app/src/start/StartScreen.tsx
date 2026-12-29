import { useContext, useEffect, useState } from "react";

import type { ErrorMessage, ProjectState, RecentProject, Result } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { ModalDialog } from "../layout/ModalDialog";
import { CHECK_FOR_UPDATES_LABEL, UpdatesContext } from "../layout/updates";
import { ActionProgress } from "../progress/ActionProgress";
import { useToast } from "../toast/useToast";
import { CloneDialog } from "../workspace/CloneDialog";
import "./StartScreen.css";

/**
 * The start screen: a screen of its own before the shell, not a panel. Here the user
 * creates a new project in an empty folder, opens a project folder, opens a project from
 * GitHub („Von GitHub öffnen…“, the dialog of the menu „Projekt“, #407, Story 14, 15), or
 * opens one of the recently used projects. They are listed with name and folder, the last opened first, so
 * two projects with the same name stay apart. At the bottom stands the version of Formwerk,
 * beside it *Nach Updates suchen…* (#531).
 *
 * A created or opened project goes to `onProjectOpened`; the start screen keeps no project.
 * While the core opens it, the bar shows how far it is (#502), and nothing else can be opened.
 * When the core refuses, a toast shows its message and the start screen stays. A cancelled
 * folder dialog changes nothing.
 */
export function StartScreen({
  onProjectOpened,
}: {
  onProjectOpened: (project: ProjectState) => void;
}) {
  const backend = useBackend();
  const updates = useContext(UpdatesContext);
  // null until the backend has answered.
  const [recentProjects, setRecentProjects] = useState<RecentProject[] | null>(null);
  // null until the backend has answered.
  const [version, setVersion] = useState<string | null>(null);
  // While a folder dialog is open or the core creates or opens a project.
  const [busy, setBusy] = useState(false);
  const { toast, showToast } = useToast();
  // Whether the dialog „Von GitHub öffnen“ is open.
  const [cloning, setCloning] = useState(false);

  useEffect(() => {
    let current = true;
    void backend.recentProjects().then((projects) => {
      if (current) {
        setRecentProjects(projects);
      }
    });
    return () => {
      current = false;
    };
  }, [backend]);

  useEffect(() => {
    let current = true;
    void backend.appVersion().then((answer) => {
      if (current) {
        setVersion(answer);
      }
    });
    return () => {
      current = false;
    };
  }, [backend]);

  /**
   * Runs `operation` and hands its project on, or shows why there is none. `null` stands
   * for a cancelled folder dialog and changes nothing.
   */
  async function run(operation: () => Promise<Result<ProjectState, ErrorMessage> | null>) {
    setBusy(true);
    try {
      const result = await operation();
      if (result === null) {
        return;
      }
      if (result.status === "ok") {
        onProjectOpened(result.data);
        return;
      }
      showToast(result.error.message);
      // The core drops an entry whose folder no longer exists.
      setRecentProjects(await backend.recentProjects());
    } finally {
      setBusy(false);
    }
  }

  const createProject = () =>
    run(async () => {
      const folder = await backend.pickFolder("Leeren Ordner für das neue Projekt wählen");
      return folder === null ? null : backend.createProject(folder);
    });

  const openProject = () =>
    run(async () => {
      const folder = await backend.pickFolder("Projektordner öffnen");
      return folder === null ? null : backend.openProject(folder);
    });

  return (
    <main className="start-screen">
      <h1 className="logo">FORMWERK</h1>
      <div className="start-actions">
        <button type="button" className="btn primary" disabled={busy} onClick={createProject}>
          Neues Projekt
        </button>
        <button type="button" className="btn" disabled={busy} onClick={openProject}>
          Projekt öffnen
        </button>
        <button type="button" className="btn" disabled={busy} onClick={() => setCloning(true)}>
          Von GitHub öffnen…
        </button>
      </div>
      {cloning ? null : <ActionProgress />}
      <section className="start-section" aria-labelledby="recent-projects-heading">
        <h2 id="recent-projects-heading" className="start-section-heading">
          Zuletzt verwendet
        </h2>
        {recentProjects === null ? null : recentProjects.length === 0 ? (
          <p className="start-hint">Noch keine Projekte verwendet.</p>
        ) : (
          <ul className="recent-projects" aria-labelledby="recent-projects-heading">
            {recentProjects.map((project) => (
              <li key={project.folder}>
                <button
                  type="button"
                  className="recent-project"
                  disabled={busy}
                  onClick={() => run(() => backend.openProject(project.folder))}
                >
                  <span className="recent-project-name">{project.name}</span>
                  <span className="recent-project-folder">{project.folder}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
      <div className="start-version">
        {version === null ? null : <p>Formwerk {version}</p>}
        {updates === null ? null : (
          <button type="button" className="btn" disabled={updates.busy} onClick={updates.checkNow}>
            {CHECK_FOR_UPDATES_LABEL}
          </button>
        )}
      </div>
      {cloning ? (
        <ModalDialog
          title="Von GitHub öffnen"
          component={
            <CloneDialog onOpened={onProjectOpened} onClose={() => setCloning(false)} />
          }
          onClosed={() => setCloning(false)}
        />
      ) : null}
      {toast}
    </main>
  );
}
