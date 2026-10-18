import type { BackendClient, RecentProject } from "./BackendClient";
import { commands } from "./bindings";

/**
 * {@link BackendClient} of the desktop app: calls the commands of the Rust side through
 * Tauri's IPC, using the generated bindings.
 */
export class TauriBackendClient implements BackendClient {
  recentProjects(): Promise<RecentProject[]> {
    return commands.recentProjects();
  }
}
