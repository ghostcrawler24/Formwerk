import type { ParameterSetting, SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import type { WallTool } from "./WallTool";

/** Pipette and Spritze of the floor plan, see {@link useEyedropper}. */
export interface Eyedropper {
  /**
   * Takes a click on `entityId`: with Alt on a wall the Pipette, with Strg+Alt the Spritze.
   * Whether it took the click; otherwise the click is a click like any other.
   */
  readonly onPick: (entityId: string | null, pointer: Pick<ViewportPointer, "alt" | "ctrl">) => boolean;
}

/**
 * Pipette and Spritze, like Archicad, for a click without a running action (the tools of the
 * floor plan decide when that is; while an action runs, Alt only turns off the point snap).
 *
 * - **Pipette** (Alt+Klick on a wall): reads the values of the wall (`objectParameters`)
 *   and saves those of its fields into the Werkzeug-Voreinstellungen of the wall, like the
 *   infobox does (`savePresets`, no change to the project and no Undo Step); an empty value
 *   only where the field may be empty. Once saved, `onPicked` switches the wall tool on, so
 *   the infobox shows the values of the next wall.
 * - **Spritze** (Strg+Alt+Klick on a wall): `sprayToolPresets`, the Werkzeug-Voreinstellungen
 *   onto the wall without its place and geometry, the Undo Step „Spritze“; the answer goes to
 *   `handleChange`.
 *
 * An error of the backend goes to `handleChange` as well, which shows its message.
 */
export function useEyedropper({
  walls,
  savePresets,
  onPicked,
  handleChange,
}: {
  walls: readonly SceneWall[];
  savePresets: WallTool["savePresets"];
  onPicked: () => void;
  handleChange: ChangeHandler;
}): Eyedropper {
  const backend = useBackend();

  async function pick(wallId: string): Promise<void> {
    const [list, values] = await Promise.all([
      backend.parameterList("wall"),
      backend.objectParameters([wallId]),
    ]);
    if (list.status === "error") {
      handleChange(list);
      return;
    }
    if (values.status === "error") {
      handleChange(values);
      return;
    }
    const settings: ParameterSetting[] = values.data.flatMap(({ key, value }) => {
      const parameter = list.data.find((candidate) => candidate.key === key);
      return parameter !== undefined && (value !== null || parameter.optional)
        ? [{ key, value }]
        : [];
    });
    const saved = await savePresets(settings);
    if (saved.status === "error") {
      handleChange(saved);
      return;
    }
    onPicked();
  }

  return {
    onPick: (entityId, pointer) => {
      if (!pointer.alt || !walls.some((wall) => wall.entityId === entityId) || entityId === null) {
        return false;
      }
      if (pointer.ctrl) {
        void backend.sprayToolPresets(entityId).then(handleChange);
      } else {
        void pick(entityId);
      }
      return true;
    },
  };
}
