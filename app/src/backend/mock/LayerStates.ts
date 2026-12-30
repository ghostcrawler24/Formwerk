/*
 * The Layers as a view of the mock shows them (#599), like `layer_states.rs` of the kernel: what a
 * Layer Combination says of the visibility, the wireframe and the intersection group of each
 * Layer, never of the lock. Nothing in the project changes with it.
 */

import type { ParameterValue } from "../BackendClient";
import type { MockAttributes } from "./Attributes";
import type { MockProjectState } from "./MockProject";

/** The values it gives a Layer, by their keys; one it does not have stays as in the project. */
type MockLayerState = Readonly<Record<string, ParameterValue>>;

/** What a Layer Combination says of the Layers, by the ID of the Layer. */
export type MockLayerStates = ReadonlyMap<string, MockLayerState>;

/** The kind of each value a view takes from a combination: not `locked`. */
const VALUES = { visible: "boolean", wireframe: "boolean", intersectionGroup: "number" } as const;

/** What the Layer Combination `id` of the project says; `null` without one it has. */
export function layerStates(attributes: MockAttributes, id: string | null): MockLayerStates | null {
  const combination = attributes.layerCombination.find((entry) => entry.id === id);
  if (combination === undefined) {
    return null;
  }
  const rows = combination.values.layers;
  return new Map(
    (Array.isArray(rows) ? rows : []).flatMap((row): [string, MockLayerState][] => {
      const layerRef = row.find(({ key }) => key === "layerRef")?.value;
      const values = Object.entries(VALUES).flatMap(([key, type]) => {
        const value = row.find((cell) => cell.key === key)?.value;
        return value != null && typeof value === type ? [[key, value] as const] : [];
      });
      return typeof layerRef === "string" ? [[layerRef, Object.fromEntries(values)]] : [];
    }),
  );
}

/** `state` with its Layers as `layers` says; as it is with `null`. */
export function withLayerStates(
  state: MockProjectState,
  layers: MockLayerStates | null,
): MockProjectState {
  if (layers === null) {
    return state;
  }
  const layer = state.attributes.layer.map((entry) => ({
    ...entry,
    values: { ...entry.values, ...layers.get(entry.id) },
  }));
  return { ...state, attributes: { ...state.attributes, layer } };
}
