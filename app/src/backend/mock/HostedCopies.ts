/*
 * What sits in the components a change of the mock copies („Transformieren“ with copies, „Auf
 * Geschoss kopieren“, „Einfügen“) goes along like in the kernel (`copy_round`): the windows and
 * doors of a wall and the components no scene draws, at any depth, each with a new ID (#654).
 */

import { idForm } from "./Ids";
import {
  highestNumber,
  numberedId,
  objectIdsOf,
  UNDRAWN_PREFIXES,
  type MockChange,
  type MockIdNumbers,
  type MockProjectState,
} from "./MockProject";
import { openingsOf } from "./Openings";
import { slabsOf } from "./Slabs";
import { alsoStairs } from "./Stairs";
import { insideOf, listedComponents, undrawnAmong, type MockListedComponent } from "./Undrawn";
import type { MockWallParameters } from "./WallParameters";

/** What of a state of the mock is copied: that of the open project, or that of the Zwischenablage. */
export type MockCopySource = Pick<MockProjectState, "project" | "parameters" | "components" | "stairs">;

/** The new IDs of copies, per round by the ID of the original, and the numbers given out. */
export interface CopyIds {
  readonly renamed: readonly ReadonlyMap<string, string>[];
  readonly numbers: Partial<MockIdNumbers>;
}

/**
 * The new IDs of `rounds` copies of the components `entityIds` of `source` and of what sits in
 * them. Each kind of component counts its own IDs in `state`, like the kernel's prefixes, round by
 * round in the order of `entityIds`; or those of `given`, where these are only some of the
 * components copied together (see {@link copiesAlsoStairs}).
 */
export function idsOfCopies(
  state: MockCopySource,
  source: MockCopySource,
  entityIds: readonly string[],
  rounds: number,
  numbers: MockIdNumbers,
  given?: CopyIds,
): CopyIds {
  if (given !== undefined) {
    const own = new Set(
      entityIds.flatMap((id) => [id, ...hostedIn(source, id).map((hosted) => hosted.id)]),
    );
    return {
      renamed: given.renamed.map((names) => new Map([...names].filter(([id]) => own.has(id)))),
      numbers: given.numbers,
    };
  }
  const ids = [...objectIdsOf(state), ...(state.components ?? []).map(({ id }) => id)];
  const counted = new Map<string, number>(
    Object.entries({
      wall: numbers.wall,
      slab: numbers.slab,
      window: numbers.window ?? 0,
      door: numbers.door ?? 0,
      stair: numbers.stair ?? 0,
      ...undrawnNumbers(state, numbers),
    }),
  );
  const nextId = (id: string, kind: string): string => {
    const prefix = idForm(id)?.prefix ?? kind;
    const number = highestNumber(ids, prefix, counted.get(prefix) ?? 0) + 1;
    counted.set(prefix, number);
    return numberedId(prefix, number);
  };
  const slabIds = new Set(source.project.scenes.flatMap(slabsOf).map((slab) => slab.entityId));
  const undrawn = new Map(undrawnAmong(source.components).map((entry) => [entry.id, entry]));
  const kindOf = (id: string) =>
    undrawn.get(id)?.objectType ?? (slabIds.has(id) ? "slab" : "wall");
  const renamed = Array.from(
    { length: rounds },
    () =>
      new Map(
        entityIds.flatMap((id) => [
          [id, nextId(id, kindOf(id))] as const,
          ...hostedIn(source, id).map(
            (hosted) => [hosted.id, nextId(hosted.id, hosted.kind)] as const,
          ),
        ]),
      ),
  );
  return {
    renamed,
    numbers: {
      wall: counted.get("wall"),
      slab: counted.get("slab"),
      window: counted.get("window"),
      door: counted.get("door"),
      stair: counted.get("stair"),
      ...Object.fromEntries(UNDRAWN_PREFIXES.map((prefix) => [prefix, counted.get(prefix)])),
    },
  };
}

/**
 * A change that makes `rounds` copies of the components `entityIds`, the stairs through `stairs`
 * and the others through `others` (see {@link alsoStairs}). Their IDs are given out for all of
 * them together, like the kernel's, in the order of `entityIds`.
 */
export function copiesAlsoStairs(
  entityIds: readonly string[],
  rounds: number,
  others: (entityIds: string[], ids: CopyIds) => MockChange,
  stairs: (entityIds: string[], ids: CopyIds) => MockChange,
): MockChange {
  return (state, numbers) => {
    const outermost = listedComponents(state, entityIds, "goes");
    // A Subblock without its host is refused by the change itself, in its own words.
    const copied = typeof outermost === "string" ? entityIds : outermost;
    const ids = idsOfCopies(state, state, [...new Set(copied)], rounds, numbers);
    return alsoStairs(
      entityIds,
      (own) => others(own, ids),
      (own) => stairs(own, ids),
    )(state, numbers);
  };
}

/** The highest numbers given out to the components no scene draws of `state`, by prefix (#647). */
export function undrawnNumbers(
  state: Pick<MockCopySource, "components">,
  numbers: MockIdNumbers,
): Record<(typeof UNDRAWN_PREFIXES)[number], number> {
  const ids = (state.components ?? []).map(({ id }) => id);
  return Object.fromEntries(
    UNDRAWN_PREFIXES.map((prefix) => [prefix, highestNumber(ids, prefix, numbers[prefix] ?? 0)]),
  ) as Record<(typeof UNDRAWN_PREFIXES)[number], number>;
}

/**
 * Gives the copies `renamed` of the walls and slabs of `source` in `parameters` the values of
 * their originals, like the kernel, which copies the whole record; each as `changed` makes them
 * for its copy, `undefined` for one without values of its own.
 */
export function copyBlockValues(
  source: MockCopySource,
  renamed: ReadonlyMap<string, string>,
  parameters: Map<string, MockWallParameters>,
  changed: (
    own: MockWallParameters | undefined,
    kind: "wall" | "slab",
  ) => MockWallParameters | undefined = (own) => own,
): void {
  for (const scene of source.project.scenes) {
    const blocks = [
      ...scene.walls.map(({ entityId }) => [entityId, "wall"] as const),
      ...slabsOf(scene).map(({ entityId }) => [entityId, "slab"] as const),
    ];
    for (const [id, kind] of blocks) {
      const copy = renamed.get(id);
      const values =
        copy === undefined ? undefined : changed(source.parameters.get(id), kind);
      if (copy !== undefined && values !== undefined) {
        parameters.set(copy, values);
      }
    }
  }
}

/**
 * The copies of the components of `source` no scene draws, with the IDs `renamed`; their own
 * parameters, e.g. the description of a promoted detail, go to `parameters`.
 */
export function undrawnCopies(
  source: MockCopySource,
  renamed: ReadonlyMap<string, string>,
  parameters: Map<string, MockWallParameters>,
): MockListedComponent[] {
  return undrawnAmong(source.components).flatMap((entry) => {
    const id = renamed.get(entry.id);
    if (id === undefined) {
      return [];
    }
    const own = source.parameters.get(entry.id);
    if (own !== undefined) {
      parameters.set(id, own);
    }
    const hostId = renamed.get(entry.hostId ?? "");
    return [{ ...entry, id, ...(hostId === undefined ? {} : { hostId }) }];
  });
}

/**
 * The windows, doors and undrawn components in the component `id` of `source`, at any depth, like
 * the kernel: level by level, each by its ID.
 */
function hostedIn(source: MockCopySource, id: string): { id: string; kind: string }[] {
  const hosted = [
    ...source.project.scenes
      .flatMap(openingsOf)
      .map(({ entityId, kind, hostId }) => ({ id: entityId, kind: kind as string, hostId })),
    ...undrawnAmong(source.components).map(({ id, objectType, hostId }) => ({
      id,
      kind: objectType,
      hostId,
    })),
  ].sort((a, b) => a.id.localeCompare(b.id));
  return insideOf(hosted, [id]);
}
