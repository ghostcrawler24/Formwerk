/*
 * The components of the mock that no scene draws, e.g. a Freiform (`freeform`) or an imported
 * Objekt (`genericObject`): they stand only in the Bauteil-Liste of the project (#554).
 */

import type { ComponentEntry, Criterion, ProjectState } from "../BackendClient";
import type { MockProjectState } from "./MockProject";
import { stairsOf, stairStorey } from "./Stairs";
import {
  criterionHolds,
  idProperties,
  type CriterionProperties,
} from "./Criteria";

/** An entry of the Bauteil-Liste a folder of the mock gives, with what the list does not say. */
export type MockListedComponent = ComponentEntry & {
  /** The Layer of a component no scene draws, as its file names it; the core's list has none. */
  readonly layerRef?: string;
  /** Of a promoted detail (`part`) the name of the detail, e.g. `frame` (#646). */
  readonly detail?: string;
  /** The Renovation Status of a promoted detail, that of its opening (#647). */
  readonly renovationStatus?: string;
};

/** The kinds the scenes of the mock have; the others stand only in its Bauteil-Liste. */
const KINDS_IN_SCENES: readonly string[] = ["wall", "slab", "window", "door", "stair"];

/** Those of `listed` of a kind no scene draws. */
export function undrawnAmong(
  listed: readonly MockListedComponent[] | undefined,
): MockListedComponent[] {
  return (listed ?? []).filter(({ objectType }) => !KINDS_IN_SCENES.includes(objectType));
}

/** What of the state of the mock says which component sits in which. */
type Hosting = Pick<MockProjectState, "components" | "stairs"> & { readonly project: ProjectState };

/**
 * The hosts above the component `id` in `state`, from its own up to its topmost Block, like the
 * core's `HostChain` (ADR 0022): of a window or door its wall, of a component no scene has the
 * host in the Bauteil-Liste.
 */
export function hostsAbove({ project, components }: Hosting, id: string): string[] {
  const hostOf = (current: string) =>
    project.scenes
      .flatMap((scene) => scene.openings ?? [])
      .find(({ entityId }) => entityId === current)?.hostId ??
    components?.find((entry) => entry.id === current)?.hostId ??
    null;
  const hosts: string[] = [];
  let host = hostOf(id);
  while (host !== null && host !== id && !hosts.includes(host)) {
    hosts.push(host);
    host = hostOf(host);
  }
  return hosts;
}

/**
 * The topmost Block of the component `id` in `state`, itself for a Block, and the Storey that
 * stands on, like `HostChain::top` and `HostChain::base_storey` in the core (#640); without a
 * Storey where no scene, no stair and not the Bauteil-Liste says one.
 */
export function blockOf(
  state: Hosting,
  id: string,
): { readonly id: string; readonly storeyId: string | null } {
  const block = hostsAbove(state, id).at(-1) ?? id;
  const scene = state.project.scenes.find((scene) =>
    [...scene.walls, ...(scene.slabs ?? [])].some(({ entityId }) => entityId === block),
  );
  const stair = stairsOf(state).find((other) => other.id === block);
  const listed = state.components?.find((entry) => entry.id === block);
  return {
    id: block,
    storeyId:
      scene?.storeyId ??
      (stair === undefined ? undefined : stairStorey(stair)) ??
      listed?.storeyId ??
      null,
  };
}

/** The path of the record of the component `id`, in the folder of its topmost Block. */
export function objectRecordPath(state: Hosting, id: string): string {
  const block = hostsAbove(state, id).at(-1);
  return block === undefined ? `objects/${id}/object.json` : `objects/${block}/${id}.json`;
}

/**
 * Those of `entries` that sit in one of the components `ids`, at any depth: level by level, each
 * host before what sits in it, a level in the order of `entries`.
 */
export function insideOf<Entry extends Pick<ComponentEntry, "id" | "hostId">>(
  entries: readonly Entry[],
  ids: readonly string[],
): Entry[] {
  const found = new Set<Entry>();
  let level = ids;
  while (level.length > 0) {
    const hosts = new Set(level);
    const inside = entries.filter(
      (entry) => entry.hostId != null && hosts.has(entry.hostId) && !found.has(entry),
    );
    inside.forEach((entry) => found.add(entry));
    level = inside.map(({ id }) => id);
  }
  return [...found];
}

/**
 * The components `entityIds` a change works on, like the core's `listed_components`: a window
 * or door and what no scene draws that sits, at any depth, in another one listed goes along with
 * it and drops out.
 * The core's text for one without a host listed, with `goes`, e.g. „moves“.
 */
export function listedComponents(
  state: Hosting,
  entityIds: readonly string[],
  goes: string,
): string[] | string {
  const inside = new Set([
    ...undrawnAmong(state.components).map(({ id }) => id),
    ...state.project.scenes
      .flatMap((scene) => scene.openings ?? [])
      .map(({ entityId }) => entityId),
  ]);
  const kept: string[] = [];
  for (const id of entityIds) {
    const hosts = inside.has(id) ? hostsAbove(state, id) : [];
    if (hosts.length === 0) {
      kept.push(id);
    } else if (!hosts.some((host) => entityIds.includes(host))) {
      return `invalid change: ${id} is a Subblock of ${hosts[0]} and ${goes} only with its host`;
    }
  }
  return kept;
}

/**
 * The IDs of the components of `state` of a kind no scene draws that every one of `criteria`
 * hits on the Storey `storey` (`null`: on all); like in the core, none on the Layers
 * `unselectable` and none whose Renovation Status is `hidden`. The list says their type, name,
 * Layer, host, detail and, by their topmost Block, Storey and Block; the mock knows no more of
 * them.
 */
export function undrawnHits(
  criteria: readonly Criterion[],
  state: Hosting,
  storey: string | null,
  aliases: Parameters<typeof idProperties>[1],
  unselectable: ReadonlySet<string>,
  hidden: (renovationStatus: string) => boolean,
): string[] {
  return undrawnAmong(state.components)
    .filter((entry) => !hidden(entry.renovationStatus ?? "new"))
    .map((entry) => ({ entry, block: blockOf(state, entry.id) }))
    .filter(({ block }) => storey === null || block.storeyId === storey)
    .filter(({ entry }) => entry.layerRef === undefined || !unselectable.has(entry.layerRef))
    .filter(({ entry, block }) => {
      const properties: CriterionProperties = {
        ...idProperties(entry.id, aliases),
        type: entry.objectType,
        layer: entry.layerRef ?? null,
        storey: block.storeyId,
        name: entry.name ?? null,
        renovationStatus: entry.renovationStatus ?? "new",
        host: entry.hostId ?? null,
        block: block.id,
        part: entry.detail ?? null,
      };
      return criteria.every((criterion) => criterionHolds(criterion, properties));
    })
    .map(({ entry }) => entry.id);
}
