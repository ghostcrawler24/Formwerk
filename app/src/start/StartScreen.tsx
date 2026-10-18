import { useEffect, useState } from "react";

import type { RecentProject } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";

/**
 * The start screen: a screen of its own before the shell, not a panel. It lists the
 * recently used projects with name and folder, the last opened first, so two projects
 * with the same name stay apart.
 */
export function StartScreen() {
  const backend = useBackend();
  // null until the backend has answered.
  const [recentProjects, setRecentProjects] = useState<RecentProject[] | null>(null);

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

  return (
    <main className="start-screen">
      <h1 className="logo">FORMWERK</h1>
      <section className="start-section" aria-labelledby="recent-projects-heading">
        <h2 id="recent-projects-heading" className="start-section-heading">
          Zuletzt verwendet
        </h2>
        {recentProjects === null ? null : recentProjects.length === 0 ? (
          <p className="start-hint">Noch keine Projekte verwendet.</p>
        ) : (
          <ul className="recent-projects" aria-labelledby="recent-projects-heading">
            {recentProjects.map((project) => (
              <li key={project.folder} className="recent-project">
                <span className="recent-project-name">{project.name}</span>
                <span className="recent-project-folder">{project.folder}</span>
              </li>
            ))}
          </ul>
        )}
      </section>
    </main>
  );
}
