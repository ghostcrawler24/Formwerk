import { DEFAULT_WORK_ENVIRONMENT, type WorkEnvironment } from "./WorkEnvironment";

/**
 * The state of the input aids (Eingabehilfen) the user sets for the session and every tab:
 * the workspace holds it, and every tool that sets points (Wand, Ecke verschieben, Wand
 * teilen, Verschieben, Messen, Eingabefeld am Zeiger) hands it unchanged to the drawing aid
 * (see `drawingAid`), which alone reads its fields. UI state only: not in the project, not
 * through the backend, not stored (per user with M4).
 *
 * A new input aid (e.g. the user origin or the working environment of M3.2) becomes a field
 * here with its default in {@link DEFAULT_INPUT_AIDS}; the tools pass it on without change.
 */
export interface InputAids {
  /**
   * Whether the snap is on (Schalter „Fang“). Off, nothing snaps: the point is the pointer
   * to the millimetre, connected to nothing, without a snap marker.
   */
  readonly snapping: boolean;
  /** Arbeitsumgebung (Winkel-Liste, Fangradius), set in the dialog „Arbeitsumgebung“. */
  readonly environment: WorkEnvironment;
}

/** The input aids when a project opens: „Fang“ on. */
export const DEFAULT_INPUT_AIDS: InputAids = {
  snapping: true,
  environment: DEFAULT_WORK_ENVIRONMENT,
};
