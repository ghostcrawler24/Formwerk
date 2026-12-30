/*
 * The components of the mock that no scene draws, e.g. a Freiform (`freeform`) or an imported
 * Objekt (`genericObject`): they stand only in the Bauteil-Liste of the project (#554).
 */

import type { ComponentEntry, Criterion } from "../BackendClient";
import {
  criterionHolds,
  idProperties,
  type CriterionProperties,
} from "./Criteria";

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
 * The IDs of the components among `listed` of a kind no scene draws that every one of `criteria`
 * hits on the Storey `storey` (`null`: on all); like in the core, none on the Layers
 * `unselectable`. The list says their type, name, Storey and Layer; the mock knows no more of them.
 */
export function undrawnHits(
  criteria: readonly Criterion[],
  listed: readonly MockListedComponent[] | undefined,
  storey: string | null,
  aliases: Parameters<typeof idProperties>[1],
  unselectable: ReadonlySet<string>,
): string[] {
  return undrawnAmong(listed)
    .filter((entry) => storey === null || entry.storeyId === storey)
    .filter(({ layerRef }) => layerRef === undefined || !unselectable.has(layerRef))
    .filter((entry) => {
      const properties: CriterionProperties = {
        ...idProperties(entry.id, aliases),
        type: entry.objectType,
        layer: entry.layerRef ?? null,
        storey: entry.storeyId ?? null,
        name: entry.name ?? null,
        renovationStatus: "new",
      };
      return criteria.every((criterion) => criterionHolds(criterion, properties));
    })
    .map(({ id }) => id);
}
