import { useState } from "react";

import type { ParameterSetting, SceneWall } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { valueOf } from "./ParameterForm";
import type { WallTool } from "./WallTool";

/** What a click does with the keys held: the Pipette, the Spritze, or nothing of both. */
export type EyedropperAction = "eyedropper" | "syringe";

/**
 * The one decision of what a click on `entityId` does (#155, #199), for the click and for
 * the pointer alike: Alt on a wall is the Pipette; Strg+Alt on a wall the Spritze, once
 * settings are picked up (`pickedUp`), before that nothing. `null`: neither, the click is a
 * click like any other.
 */
export function eyedropperAction(
  entityId: string | null,
  keys: Pick<ViewportPointer, "alt" | "ctrl">,
  walls: readonly SceneWall[],
  pickedUp: boolean,
): EyedropperAction | null {
  if (!keys.alt || entityId === null || !walls.some((wall) => wall.entityId === entityId)) {
    return null;
  }
  if (keys.ctrl) {
    return pickedUp ? "syringe" : null;
  }
  return "eyedropper";
}

/** Pipette and Spritze of the floor plan, see {@link useEyedropper}. */
export interface Eyedropper {
  /**
   * What a click on `entityId` with these keys would do, see {@link eyedropperAction}; the
   * pointer shows it.
   */
  readonly actionFor: (
    entityId: string | null,
    keys: Pick<ViewportPointer, "alt" | "ctrl">,
  ) => EyedropperAction | null;
  /**
   * Counts the presets as picked up, e.g. saved in the dialog: the Spritze may then give them.
   */
  readonly markPickedUp: () => void;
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
 *   `handleChange`. On a wall whose Layer is locked (`SceneWall.locked`, #171) it sends
 *   nothing and always shows the message of the kernel, also when the wall already has the
 *   presets (which changes nothing and so would show none).
 *
 * The Spritze needs settings picked up: after the Pipette, or after the presets were saved in
 * the dialog, in this session of the project; before that Strg+Alt does nothing (#199).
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
  const [pickedUp, setPickedUp] = useState(false);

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
    setPickedUp(true);
    onPicked();
  }

  /**
   * The message of a Spritze on the locked wall `wallId`, worded like the kernel's, with the
   * name of its Layer.
   */
  async function refuseLocked(wallId: string): Promise<void> {
    const [values, attributes] = await Promise.all([
      backend.objectParameters([wallId]),
      backend.cadAttributes(),
    ]);
    const layerRef =
      values.status === "ok" ? valueOf(values.data, "layerRef")?.value : undefined;
    const layer =
      attributes.status === "ok"
        ? attributes.data
            .find(({ kind }) => kind === "layer")
            ?.entries.find(({ id }) => id === layerRef)
        : undefined;
    const where =
      layer === undefined ? "einem gesperrten Layer" : `dem gesperrten Layer „${layer.name}“`;
    handleChange({
      status: "error",
      error: {
        message: `Die Voreinstellung wurde nicht übertragen: Die Wand ${wallId} liegt auf ${where}.`,
      },
    });
  }

  return {
    actionFor: (entityId, keys) => eyedropperAction(entityId, keys, walls, pickedUp),
    markPickedUp: () => setPickedUp(true),
    onPick: (entityId, pointer) => {
      const action = eyedropperAction(entityId, pointer, walls, pickedUp);
      if (action === null || entityId === null) {
        return false;
      }
      if (action === "syringe" && walls.some((wall) => wall.entityId === entityId && wall.locked)) {
        void refuseLocked(entityId);
      } else if (action === "syringe") {
        void backend.sprayToolPresets(entityId).then(handleChange);
      } else {
        void pick(entityId);
      }
      return true;
    },
  };
}
