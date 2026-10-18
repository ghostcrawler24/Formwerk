import type { BackendClient, RecentProject } from "./BackendClient";

/** What the mock starts with; whatever is left out starts empty. */
export interface MockBackendState {
  recentProjects?: RecentProject[];
}

/**
 * {@link BackendClient} without Rust, for UI tests and for the UI in the browser
 * (`npm run dev`). It keeps its data in memory and answers like the core would. Tests
 * pass the state they need and watch calls with `vi.spyOn`.
 */
export class MockBackendClient implements BackendClient {
  readonly #recentProjects: RecentProject[];

  constructor(state: MockBackendState = {}) {
    this.#recentProjects = state.recentProjects ?? [];
  }

  recentProjects(): Promise<RecentProject[]> {
    return Promise.resolve(this.#recentProjects.map((project) => ({ ...project })));
  }
}
