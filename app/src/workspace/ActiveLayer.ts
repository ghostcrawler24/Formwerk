import type { ParameterDefinition } from "../backend/BackendClient";
import type { InputAids } from "./InputAids";

/**
 * The active Layer (aktive Ebene, #177) among the Layers `layerIds` of the project, in the
 * order of their file: `chosen`, the Layer chosen in the panel „Ebenen“, whether or not the
 * project still has it; without one the first Layer, `null` without any.
 */
export function activeLayerOf(chosen: string | null, layerIds: readonly string[]): string | null {
  return chosen ?? layerIds[0] ?? null;
}

/**
 * The Layer a new wall gets instead of that of its Werkzeug-Voreinstellungen: with the switch
 * „Neue Bauteile auf die aktive Ebene“ of `aids` on, the active Layer among the options of
 * `layerRef` in the parameter list `list` of the wall (the Layers of the project); `null`
 * with it off, so the presets' Layer stays.
 */
export function newWallLayer(
  aids: InputAids,
  list: readonly ParameterDefinition[],
): string | null {
  if (!aids.environment.layers.newOnActiveLayer) {
    return null;
  }
  const options = list.find((parameter) => parameter.key === "layerRef")?.options ?? [];
  return activeLayerOf(
    aids.activeLayer,
    options.map((option) => option.value),
  );
}

/**
 * The marking of the active Layer in the panel „Ebenen“ while the switch „Neue Bauteile auf
 * die aktive Ebene“ is on: the Layer chosen (`null` for none yet) and how to choose another,
 * for the session.
 */
export interface ActiveLayerMarking {
  readonly chosen: string | null;
  readonly choose: (layerId: string) => void;
}
