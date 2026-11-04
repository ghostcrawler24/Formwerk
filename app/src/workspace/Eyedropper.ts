import { useEffect, useState } from "react";

import type {
  ParameterSetting,
  SceneOpening,
  SceneSlab,
  SceneWall,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { valueOf } from "./ParameterForm";
import { wallUnder } from "./Track";
import type { WallTool } from "./WallTool";

/** What a click does with the keys held: the Pipette, the Spritze, or nothing of both. */
export type EyedropperAction = "eyedropper" | "syringe";

/**
 * The tools whose components Pipette and Spritze work on: wall, slab (#305), window (#332),
 * door (#335).
 */
export type EyedropperTool = "wall" | "slab" | "window" | "door";

/** A component Pipette and Spritze work on: its ID and whether its Layer is locked. */
type EyedropperTarget = Pick<SceneWall, "entityId" | "locked">;

/** How the message of a refused Spritze names a component of each tool, like the kernel. */
const ARTICLE_AND_TYPE: Readonly<Record<EyedropperTool, string>> = {
  wall: "Die Wand",
  slab: "Die Decke",
  window: "Das Fenster",
  door: "Die Tür",
};

/**
 * The one decision of what a click on `entityId` does (#155, #199), for the click and for
 * the pointer alike: Alt on a wall is the Pipette; Strg+Alt on a wall the Spritze, once
 * settings are picked up (`pickedUp`), before that nothing. `null`: neither, see
 * {@link altClick} for whether the click is a click like any other.
 */
export function eyedropperAction(
  entityId: string | null,
  keys: Pick<ViewportPointer, "alt" | "ctrl">,
  walls: readonly SceneWall[],
  pickedUp: boolean,
  slabs: readonly SceneSlab[] = [],
  openings: readonly SceneOpening[] = [],
): EyedropperAction | null {
  return altClick(entityId, keys, walls, pickedUp, slabs, openings)?.action ?? null;
}

/**
 * The click with Alt on the wall `entityId` and what it does there, see
 * {@link eyedropperAction}; Strg+Alt before settings are picked up takes the click and does
 * nothing (`action` `null`), not even a selection. `null` beside the walls or without Alt:
 * the click is a click like any other.
 */
function altClick(
  entityId: string | null,
  keys: Pick<ViewportPointer, "alt" | "ctrl">,
  walls: readonly SceneWall[],
  pickedUp: boolean,
  slabs: readonly SceneSlab[] = [],
  openings: readonly SceneOpening[] = [],
): { wall: EyedropperTarget; tool: EyedropperTool; action: EyedropperAction | null } | null {
  if (!keys.alt) {
    return null;
  }
  const of = (components: readonly EyedropperTarget[], tool: EyedropperTool) => {
    const found = components.find((candidate) => candidate.entityId === entityId);
    return found === undefined ? [] : [{ wall: found, tool }];
  };
  const [click] = [
    ...of(walls, "wall"),
    ...of(slabs, "slab"),
    ...of(
      openings.filter((opening) => opening.kind === "window"),
      "window",
    ),
    ...of(
      openings.filter((opening) => opening.kind === "door"),
      "door",
    ),
  ];
  if (click === undefined) {
    return null;
  }
  return { ...click, action: !keys.ctrl ? "eyedropper" : pickedUp ? "syringe" : null };
}

/** Pipette and Spritze of the floor plan, see {@link useEyedropper}. */
export interface Eyedropper {
  /**
   * What a click on `entityId` with the keys held at the last move would do, see
   * {@link eyedropperAction}; the pointer shows it.
   */
  readonly actionFor: (entityId: string | null) => EyedropperAction | null;
  /** The wall under the pointer while Alt is held, as the last move reported it. */
  readonly wallUnderPointer: string | null;
  /** Takes the keys held and the wall under the pointer from a move of the pointer. */
  readonly onPointer: (pointer: ViewportPointer) => void;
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
 *   and saves those of the fields of its Werkzeug-Voreinstellungen (`toolPresets`, so never
 *   its description, #283) into them, like the infobox does (`savePresets`, no change to the
 *   project and no Undo Step); an empty value only where the field may be empty. Once saved,
 *   `onPicked` switches the wall tool on, so the infobox shows the values of the next wall.
 * - **Spritze** (Strg+Alt+Klick on a wall): `sprayToolPresets`, the Werkzeug-Voreinstellungen
 *   onto the wall without its place and geometry, the Undo Step „Spritze“; the answer goes to
 *   `handleChange`. On a wall whose Layer is locked (`SceneWall.locked`, #171) it sends
 *   nothing and always shows the message of the kernel, also when the wall already has the
 *   presets (which changes nothing and so would show none).
 *
 * The Spritze needs settings picked up: after the Pipette, or after the presets were saved in
 * the dialog, in this session of the project, or presets saved before (`hasSavedToolPresets`,
 * e.g. in an earlier session); before that Strg+Alt+Klick on a wall does nothing (#199).
 *
 * A slab (#305) and a window (#332) take both like a wall, with the presets of their tools.
 *
 * An error of the backend goes to `handleChange` as well, which shows its message.
 */
export function useEyedropper({
  walls,
  slabs = [],
  openings = [],
  savePresets,
  saveComponentPresets,
  onPicked,
  handleChange,
}: {
  walls: readonly SceneWall[];
  /** The slabs of the view: Pipette and Spritze work on them too (#305). */
  slabs?: readonly SceneSlab[];
  /** The windows of the view: Pipette and Spritze work on them too (#332). */
  openings?: readonly SceneOpening[];
  savePresets: WallTool["savePresets"];
  /**
   * Saves the presets of the tool `tool` other than the wall, e.g. *Decke* or *Fenster*;
   * without it the Pipette does nothing on their components.
   */
  saveComponentPresets?: (
    tool: Exclude<EyedropperTool, "wall">,
    settings: ParameterSetting[],
  ) => ReturnType<WallTool["savePresets"]>;
  onPicked: (tool: EyedropperTool) => void;
  handleChange: ChangeHandler;
}): Eyedropper {
  const backend = useBackend();
  const [pickedUp, setPickedUp] = useState(false);
  // The keys held and the wall under the pointer, as the last move reported them (#199).
  const [held, setHeld] = useState<{ alt: boolean; ctrl: boolean; wallId: string | null }>({
    alt: false,
    ctrl: false,
    wallId: null,
  });
  useEffect(() => {
    let current = true;
    for (const tool of ["wall", "slab", "window", "door"]) {
      void backend.hasSavedToolPresets(tool).then((saved) => {
        if (current && saved.status === "ok" && saved.data) {
          setPickedUp(true);
        }
      });
    }
    return () => {
      current = false;
    };
  }, [backend]);

  async function pick(wallId: string, tool: EyedropperTool): Promise<void> {
    const [list, values, presets] = await Promise.all([
      backend.parameterList(tool),
      backend.objectParameters([wallId]),
      backend.toolPresets(tool),
    ]);
    if (list.status === "error") {
      handleChange(list);
      return;
    }
    if (values.status === "error") {
      handleChange(values);
      return;
    }
    if (presets.status === "error") {
      handleChange(presets);
      return;
    }
    const settings: ParameterSetting[] = values.data.flatMap(({ key, value }) => {
      const parameter = list.data.find((candidate) => candidate.key === key);
      const preset = presets.data.some((candidate) => candidate.key === key);
      return parameter !== undefined && preset && (value !== null || parameter.optional)
        ? [{ key, value }]
        : [];
    });
    const saved = await (tool === "wall"
      ? savePresets(settings)
      : saveComponentPresets?.(tool, settings));
    if (saved === undefined) {
      return;
    }
    if (saved.status === "error") {
      handleChange(saved);
      return;
    }
    setPickedUp(true);
    onPicked(tool);
  }

  /**
   * The message of a Spritze on the locked component `wallId` of the tool `tool`, worded like
   * the kernel's, with the name of its Layer.
   */
  async function refuseLocked(wallId: string, tool: EyedropperTool): Promise<void> {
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
        message: `Die Voreinstellung wurde nicht übertragen: ${ARTICLE_AND_TYPE[tool]} ${wallId} liegt auf ${where}.`,
      },
    });
  }

  return {
    actionFor: (entityId) => eyedropperAction(entityId, held, walls, pickedUp, slabs, openings),
    wallUnderPointer: held.wallId,
    onPointer: (pointer) => {
      if (pointer.kind !== "move") {
        return;
      }
      const wallId = pointer.alt ? (wallUnder(pointer.point, 0, walls, true) ?? null) : null;
      setHeld((was) =>
        was.alt === pointer.alt && was.ctrl === pointer.ctrl && was.wallId === wallId
          ? was
          : { alt: pointer.alt, ctrl: pointer.ctrl, wallId },
      );
    },
    markPickedUp: () => setPickedUp(true),
    onPick: (entityId, pointer) => {
      const click = altClick(entityId, pointer, walls, pickedUp, slabs, openings);
      if (click === null) {
        return false;
      }
      const { wall, action, tool } = click;
      if (action === "syringe" && wall.locked) {
        void refuseLocked(wall.entityId, tool);
      } else if (action === "syringe") {
        void backend.sprayToolPresets(wall.entityId).then(handleChange);
      } else if (action === "eyedropper") {
        void pick(wall.entityId, tool);
      }
      return true;
    },
  };
}
