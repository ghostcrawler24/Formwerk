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
 * The Layer new walls get for the active Layer `layer` among the Layers the project has now,
 * the options of `layerRef` in the parameter list `current` of the wall: `layer` itself, or,
 * once it is deleted, the first Layer, with the notice that names the active Layer by its
 * name in the older list `known` (else by its ID), e.g. „Die aktive Ebene „Stützen“ gibt es
 * im Projekt nicht; die Wand liegt auf „Wand“.“ (`count` walls).
 */
export function activeLayerFallback(
  layer: string,
  known: readonly ParameterDefinition[],
  current: readonly ParameterDefinition[],
  count: number,
): { layer: string; notice: string | null } {
  const options = (list: readonly ParameterDefinition[]) =>
    list.find((parameter) => parameter.key === "layerRef")?.options ?? [];
  const first = options(current)[0];
  if (first === undefined || options(current).some((option) => option.value === layer)) {
    return { layer, notice: null };
  }
  const name = options(known).find((option) => option.value === layer)?.label ?? layer;
  const walls = count === 1 ? "die Wand liegt" : "die Wände liegen";
  return {
    layer: first.value,
    notice: `Die aktive Ebene „${name}“ gibt es im Projekt nicht; ${walls} auf „${first.label}“.`,
  };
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
