/*
 * The components of the mock that no scene draws, e.g. a Freiform (`freeform`) or an imported
 * Objekt (`genericObject`): they stand only in the Bauteil-Liste of the project (#554).
 */

import type { ComponentEntry } from "../BackendClient";
import type { MockAttributeEntry } from "./Attributes";
import type { MockComponentProperties } from "./ComponentProperties";
import { idProperties } from "./Criteria";
import type { MockProjectState } from "./MockProject";

/** An entry of the Bauteil-Liste a folder of the mock gives, with what the list does not say. */
export type MockListedComponent = ComponentEntry & {
  /** The Layer of a component no scene draws, as its file names it; the core's list has none. */
  readonly layerRef?: string;
};

/** The kinds the scenes of the mock have; the others stand only in its Bauteil-Liste. */
const KINDS_IN_SCENES: readonly string[] = ["wall", "slab", "window", "door", "stair"];

/** Those of `listed` of a kind no scene draws. */
export function undrawnAmong(
  listed: readonly MockListedComponent[] | undefined,
): MockListedComponent[] {
  return (listed ?? []).filter(({ objectType }) => !KINDS_IN_SCENES.includes(objectType));
}

/**
 * What a criterion compares of the components among `listed` of a kind no scene draws: the list
 * says their type, name, Storey and Layer; the mock knows no more of them.
 */
export function undrawnProperties(
  listed: readonly MockListedComponent[] | undefined,
  aliases: Parameters<typeof idProperties>[1],
): (Omit<MockComponentProperties, "storeyId"> & { readonly storeyId: string | null })[] {
  return undrawnAmong(listed).map((entry) => ({
    entityId: entry.id,
    storeyId: entry.storeyId ?? null,
    properties: {
      ...idProperties(entry.id, aliases),
      type: entry.objectType,
      layer: entry.layerRef ?? null,
      storey: entry.storeyId ?? null,
      name: entry.name ?? null,
      renovationStatus: "new",
    },
  }));
}

/** The IDs of the components of `state` no scene draws on a Layer that `which` takes. */
export function undrawnOnLayers(
  state: MockProjectState,
  which: (layer: MockAttributeEntry) => boolean,
): string[] {
  const layers = new Set(state.attributes.layer.filter(which).map(({ id }) => id));
  return undrawnAmong(state.components)
    .filter(({ layerRef }) => layerRef !== undefined && layers.has(layerRef))
    .map(({ id }) => id);
}
