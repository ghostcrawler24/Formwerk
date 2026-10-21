import type { ProjectPoint } from "../viewport";
import type { SpecialSnap } from "./SpecialSnap";
import type { Track } from "./Track";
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
  /**
   * Arbeitsumgebung (Winkel-Liste, Fangradius, Konstruktionsraster), set in the dialog
   * „Arbeitsumgebung“; the switch „Raster“ sets `grid.visible`.
   */
  readonly environment: WorkEnvironment;
  /**
   * The user origin (Benutzerursprung), a temporary zero point in project coordinates,
   * without rotation, which the action „Benutzerursprung setzen“ sets with a click; `null`
   * for the project zero point. The coordinates of the status bar are taken from it, and the
   * pointer snaps onto it (`"userOrigin"`, right after a wall end, connected to nothing).
   */
  readonly userOrigin: ProjectPoint | null;
  /**
   * The track (Spur) of the temporary guide lines: the kept points and the last straight
   * wall the pointer went over, from which track lines (Spurlinien) snap. Unlike the other
   * fields, the tools of a tab hold it (see `useTools`), not the workspace, which leaves it
   * empty: a new tab starts without kept points.
   */
  readonly track: Track;
  /**
   * The special snap (Sonderfang) chosen in the dialog „Sonderfang“ of the topbar: „Teilung“
   * with *n* parts or „Abstand“ with a length; `null` for none. It stays chosen over every
   * wall and tab until the user chooses none; Alt lifts it, like every snap to points.
   */
  readonly specialSnap: SpecialSnap | null;
}

/** The input aids when a project opens: „Fang“ on, the user origin on the project zero point. */
export const DEFAULT_INPUT_AIDS: InputAids = {
  snapping: true,
  environment: DEFAULT_WORK_ENVIRONMENT,
  userOrigin: null,
  track: { points: [], wall: null },
  specialSnap: null,
};
