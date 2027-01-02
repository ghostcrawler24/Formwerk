/**
 * The measured parts of an action in the webview (#491): each leaves a `performance.measure`
 * entry with a fixed name, for the profiler of the webview and the measuring script. With
 * `FORMWERK_PROFILE=1` the desktop app sets {@link Window.__FORMWERK_PROFILE__} before the UI
 * starts (`app/src-tauri/src/profile_log.rs`); then each entry also goes to the console, as a
 * line with the prefix of the profile lines of the core.
 */

/** What each line of the profile starts with, here and in the log of the core. */
export const PROFILE_PREFIX = "formwerk-profile";

/** The names of the `performance.measure` entries. */
export const PROFILE_MEASURES = {
  /**
   * A command whose answer holds the state of the project, from the call until the parsed
   * answer is there: the work of the core and the serialization of its answer (both in the
   * core's own line), the transfer and the parsing.
   */
  receiveState: "formwerk-profile:receive-state",
  /**
   * From sending a command until the first frame a view draws with the scene of its answer
   * (#616): `performance.now()` at the call, and the animation frame after the one that
   * rendered the scene. An answer that leaves the scene of the view shown as it is ends at the
   * next frame (#627).
   */
  commandToFrame: "formwerk-profile:command-to-frame",
  /** `setScene` of the 3D view. */
  setSceneModel: "formwerk-profile:set-scene-3d",
  /** `setScene` of a floor plan. */
  setScenePlan: "formwerk-profile:set-scene-plan",
} as const;

export type ProfileMeasure = (typeof PROFILE_MEASURES)[keyof typeof PROFILE_MEASURES];

declare global {
  interface Window {
    /** Set by the desktop app started with `FORMWERK_PROFILE=1`. */
    __FORMWERK_PROFILE__?: boolean;
  }
}

/**
 * Leaves the entry `name` from `start` (a `performance.now()`) until now; `command` is the
 * method of the backend it belongs to, if it belongs to one.
 */
export function measureSince(name: ProfileMeasure, start: number, command?: string): void {
  const end = performance.now();
  performance.measure(name, { start, end, detail: { command } });
  if (window.__FORMWERK_PROFILE__ === true) {
    // `command` is left out of the JSON where it is undefined.
    console.info(`${PROFILE_PREFIX} ${JSON.stringify({ measure: name, command, ms: end - start })}`);
  }
}

/** A command whose answer holds the state of the project: when it was sent. */
export interface SentCommand {
  readonly command: string;
  readonly start: number;
}

/** The commands answered whose scene no view has yet. */
let unshown: SentCommand[] = [];

/** The state of the project that `sent` answered with is there. */
export function receivedState(sent: SentCommand): void {
  measureSince(PROFILE_MEASURES.receiveState, sent.start, sent.command);
  unshown.push(sent);
}

/** The scene of `sent`, taken with {@link takeUnshown} while its meshes were missing, is complete. */
export function showLater(sent: readonly SentCommand[]): void {
  unshown.push(...sent);
}

/** The commands whose scene a view got just now; each is given to one view only. */
export function takeUnshown(): SentCommand[] {
  return unshown.splice(0);
}

/**
 * A view has rendered the scene of `shown`: at the next animation frame that picture is
 * drawn, and the way from each command to it ends.
 */
export function frameRendered(shown: readonly SentCommand[]): void {
  if (shown.length === 0) {
    return;
  }
  requestAnimationFrame(() => {
    for (const { start, command } of shown) {
      measureSince(PROFILE_MEASURES.commandToFrame, start, command);
    }
  });
}

/** Runs `work` as the entry `name`. */
export function measured<T>(name: ProfileMeasure, work: () => T): T {
  const start = performance.now();
  try {
    return work();
  } finally {
    measureSince(name, start);
  }
}
