/*
 * The common commands on the stairs of a selection in the mock (#604), each as the kernel does
 * it: „Verschieben“, „Transformieren“, „Auf Geschoss“, „Einstellungen ändern“, „Spritze“,
 * „Einfügen“ and „Löschen“. The other components of the selection go through the change of their
 * own (see `alsoStairs`).
 */

import type { ParameterSetting, ParameterValue, Transformation } from "../../BackendClient";
import {
  isIdentity,
  timesOver,
  transformedPoint,
  transformWording,
} from "../../../plan/Transformation";
import { roundCoordinate } from "../../../plan/WallPlan";
import { applicableSettings, conditionError } from "../Conditions";
import {
  blockedBy,
  changedTo,
  highestNumber,
  invalid,
  noChange,
  type MockChange,
  type MockIdNumbers,
  type MockOutcome,
  type MockProjectState,
} from "../MockProject";
import { idsOfCopies, undrawnCopies, type CopyIds, type MockCopySource } from "../HostedCopies";
import { newParameters } from "../PresetFallbacks";
import {
  MOCK_STAIR_PARAMETERS,
  MOCK_STAIR_PRESET_PARAMETERS,
  stairSettingError,
  standardStairValues,
  type MockStairValues,
} from "../StairParameters";
import {
  findStair,
  stairErrors,
  stairLockErrors,
  stairStorey,
  stairsOf,
  withStairs,
  type MockStair,
} from "../Stairs";
import { insideOf, undrawnAmong } from "../Undrawn";
import { overrideNumber, withoutOverrides } from "../ViewOverrides";

/** The parameters whose side „Spiegeln“ swaps. */
const MIRRORED_KEYS: readonly string[] = [
  "walkingLineSide",
  "stringer.side",
  "handrail.side",
  "spiral.turn",
];

/** The stairs `ids`, or the kernel's error for the first that is none. */
function listed(state: MockProjectState, ids: readonly string[]): MockStair[] | MockOutcome {
  const stairs: MockStair[] = [];
  for (const id of new Set(ids)) {
    const stair = findStair(state, id);
    if (stair === undefined) {
      return invalid(`invalid change: ${id} is no 3D Object of the project`);
    }
    stairs.push(stair);
  }
  return stairs;
}

/**
 * The outcome with the stairs `changed` in place of those with their IDs: nothing if all are as
 * they were, and blocked by a locked Layer or the kernel's Validation Errors of one of them.
 */
export function withChanged(
  state: MockProjectState,
  changed: readonly MockStair[],
  notice: string | null = null,
): MockOutcome {
  const before = changed.flatMap(({ id }) => findStair(state, id) ?? []);
  const different = changed.filter(
    (stair) => JSON.stringify(stair) !== JSON.stringify(findStair(state, stair.id)),
  );
  if (different.length === 0) {
    return noChange(notice);
  }
  const ids = different.map(({ id }) => id);
  const after = withStairs(state, [
    ...stairsOf(state).filter(({ id }) => !ids.includes(id)),
    ...different,
  ]);
  const errors = [
    ...stairLockErrors(state.attributes, [
      ...before.filter(({ id }) => ids.includes(id)),
      ...different,
    ]),
    ...stairErrors(after, ids),
  ];
  return errors.length > 0 ? blockedBy(errors) : changedTo(after, { notice });
}

/**
 * The outcome with the copies `rounds` of the stairs of `source` beside those of `state`, round by
 * round, each with the next ID, or that of `given`, and with copies of what sits in its original,
 * at any depth.
 */
function withCopies(
  state: MockProjectState,
  numbers: MockIdNumbers,
  rounds: readonly (readonly MockStair[])[],
  given: CopyIds | undefined,
  source: MockCopySource = state,
): MockOutcome {
  const ids = (rounds[0] ?? []).map(({ id }) => id);
  const copied = idsOfCopies(state, source, ids, rounds.length, numbers, given);
  const added = rounds.flatMap((copies, round) =>
    copies.map((stair): MockStair => ({ ...stair, id: copied.renamed[round].get(stair.id)! })),
  );
  const parameters = new Map(state.parameters);
  const inside = copied.renamed.flatMap((names) => undrawnCopies(source, names, parameters));
  const after = withStairs(
    inside.length === 0
      ? state
      : { ...state, parameters, components: [...(state.components ?? []), ...inside] },
    [...stairsOf(state), ...added],
  );
  const errors = [
    ...stairLockErrors(state.attributes, added),
    ...stairErrors(
      after,
      added.map(({ id }) => id),
    ),
  ];
  return errors.length > 0 ? blockedBy(errors) : changedTo(after, { numbers: copied.numbers });
}

/**
 * `stair` gone through `transformation`: its Walking Line in plan, from the Antritt to the
 * Austritt as before, so „Spiegeln“ swaps left and right; „Erhöhen“ changes its base offset, its
 * top stays on its Storey.
 */
function transformedStair(stair: MockStair, transformation: Transformation): MockStair {
  if (transformation.kind === "raise") {
    const offset = Number(stair.values.baseOffset ?? 0) + transformation.difference;
    return { ...stair, values: { ...stair.values, baseOffset: roundCoordinate(offset) } };
  }
  return {
    ...stair,
    walkingLine: stair.walkingLine.map(([x, y]) => transformedPoint(transformation, x, y)),
    values: transformation.kind === "mirror" ? mirroredValues(stair.values) : stair.values,
  };
}

/**
 * `values` with left and right swapped. A spiral stair that does not say how it turns turns to
 * the left, so mirrored it says that it turns to the right.
 */
function mirroredValues(values: MockStairValues): MockStairValues {
  const given = values.form === "spiral" ? { "spiral.turn": "left", ...values } : values;
  const swapped = (side: ParameterValue | null) =>
    side === "left" ? "right" : side === "right" ? "left" : side;
  return {
    ...values,
    ...Object.fromEntries(
      MIRRORED_KEYS.flatMap((key) => (key in given ? [[key, swapped(given[key])]] : [])),
    ),
  };
}

/** „Verschieben“ of the stairs `entityIds` by `offset`. */
export function moveStairs(entityIds: string[], offset: [number, number]): MockChange {
  return transformStairs(entityIds, { kind: "move", offset }, 0);
}

/**
 * „Transformieren“ of the stairs `entityIds`; with `copies` ≥ 1 they stay and copies are made,
 * round by round, with the IDs `given` where others are copied with them.
 */
export function transformStairs(
  entityIds: string[],
  transformation: Transformation,
  copies: number,
  given?: CopyIds,
): MockChange {
  return (state, numbers) => {
    if (entityIds.length === 0) {
      const { gerund } = transformWording(transformation);
      return invalid(`invalid change: ${gerund} needs at least one 3D Object`);
    }
    if (transformation.kind === "mirror" && copies > 1) {
      return invalid("invalid change: mirroring makes at most one copy");
    }
    const stairs = listed(state, entityIds);
    if (!Array.isArray(stairs)) {
      return stairs;
    }
    if (copies > 0) {
      return withCopies(
        state,
        numbers,
        Array.from({ length: copies }, (_, round) => timesOver(transformation, round + 1)).map(
          (step) => stairs.map((stair) => transformedStair(stair, step)),
        ),
        given,
      );
    }
    const identity =
      transformation.kind === "raise"
        ? transformation.difference === 0
        : isIdentity(transformation);
    return identity
      ? noChange()
      : withChanged(
          state,
          stairs.map((stair) => transformedStair(stair, transformation)),
        );
  };
}

/**
 * `stair` on the Storey `storey`, its Top Storey as many Storeys away as before in the order of
 * `storeys`; the kernel's error where the project has no Storey there.
 */
function onStorey(
  storeys: MockProjectState["project"]["storeys"],
  stair: MockStair,
  storey: string,
): MockStair | string {
  const index = (id: unknown) => storeys.findIndex((other) => other.id === id);
  const distance = index(stair.values.topStorey) - index(stair.values.baseStorey);
  const top = storeys[index(storey) + distance];
  if (top === undefined) {
    return `invalid change: the Top Storey of ${stair.id} cannot go along: the project has no storey ${Math.abs(distance)} ${distance > 0 ? "above" : "below"} ${storey}`;
  }
  return { ...stair, values: { ...stair.values, baseStorey: storey, topStorey: top.id } };
}

/**
 * „Auf Geschoss verschieben“ or, with `copy`, „Auf Geschoss kopieren“ of the stairs `entityIds`,
 * with the IDs `given` where others are copied with them.
 */
export function stairsToStoreys(
  entityIds: string[],
  storeys: string[],
  copy: boolean,
  given?: CopyIds,
): MockChange {
  return (state, numbers) => {
    if (entityIds.length === 0) {
      return invalid(
        `invalid change: ${copy ? "copying" : "moving"} to a storey needs at least one 3D Object`,
      );
    }
    if (!copy && storeys.length !== 1) {
      return invalid("invalid change: moving to a storey needs exactly one storey");
    }
    if (copy && storeys.length === 0) {
      return invalid("invalid change: copying to storeys needs at least one storey");
    }
    const all = state.project.storeys;
    for (const [position, storey] of storeys.entries()) {
      if (!all.some(({ id }) => id === storey)) {
        return invalid(`invalid change: there is no Storey ${storey}`);
      }
      if (storeys.indexOf(storey) !== position) {
        return invalid(`invalid change: ${storey} is named twice`);
      }
    }
    const stairs = listed(state, entityIds);
    if (!Array.isArray(stairs)) {
      return stairs;
    }
    // Like the kernel, every stair is asked for every Storey before anything goes there.
    const placed = stairs.map((stair) => storeys.map((storey) => onStorey(all, stair, storey)));
    const refused = placed.flat().find((stair) => typeof stair === "string");
    if (refused !== undefined) {
      return invalid(refused);
    }
    const there = placed as MockStair[][];
    return copy
      ? withCopies(
          state,
          numbers,
          storeys.map((_, target) => there.map((copies) => copies[target])),
          given,
        )
      : withChanged(
          state,
          there.map(([stair]) => stair),
        );
  };
}

/**
 * „Einstellungen ändern“ of the stairs `entityIds` like the kernel: a new Base Storey takes the
 * Top Storey along unless the same change sets it; the value of a part the stair no longer has
 * stays; a computed value, one that does not apply and a Top Storey below the Base Storey are
 * invalid, and the Validation Errors of a stair block it.
 */
export function changeStairs(entityIds: string[], settings: ParameterSetting[]): MockChange {
  return (state) => {
    for (const setting of settings) {
      const message = stairSettingError(setting);
      if (message !== null) {
        return invalid(message);
      }
    }
    const stairs = listed(state, entityIds);
    if (!Array.isArray(stairs)) {
      return stairs;
    }
    const { storeys } = state.project;
    const elevation = (id: unknown) => storeys.find((storey) => storey.id === id)?.elevation;
    const base = settings.find(({ key }) => key === "baseStorey")?.value;
    if (typeof base === "string" && elevation(base) === undefined) {
      return invalid(`invalid change: there is no Storey ${base}`);
    }
    const written = Object.fromEntries(
      settings
        .filter(({ key }) => stored(key))
        .map(({ key, value }) => [key, key === "description" && value === "" ? null : value]),
    );
    const changed: MockStair[] = [];
    for (const stair of stairs) {
      const placed = typeof base === "string" ? onStorey(storeys, stair, base) : stair;
      if (typeof placed === "string") {
        return invalid(placed);
      }
      const values: MockStairValues = { ...placed.values, ...written };
      const [from, to] = [elevation(values.baseStorey), elevation(values.topStorey)];
      if (
        settings.some(({ key }) => key === "baseStorey" || key === "topStorey") &&
        from !== undefined &&
        to !== undefined &&
        to < from
      ) {
        return invalid(
          `invalid change: the Top Storey of ${stair.id} would lie below its Base Storey`,
        );
      }
      const inapplicable = conditionError(MOCK_STAIR_PARAMETERS, values, stair.id, settings);
      if (inapplicable !== null) {
        return invalid(inapplicable);
      }
      changed.push({ ...stair, values });
    }
    return withChanged(state, changed);
  };
}

/** Whether the value of the stair parameter `key` stands in a stair, as no computed one does. */
function stored(key: string): boolean {
  return MOCK_STAIR_PARAMETERS.some(
    (parameter) => parameter.key === key && parameter.readOnly !== true,
  );
}

/**
 * „Spritze“ of the stair `entityId` like the core: the presets `saved` of the stair (the standard
 * ones where it saved none) without its Storeys and offsets, those that apply to the stair as it
 * then is, as {@link changeStairs}; what the project lacks falls back, with the core's notice.
 */
export function sprayStair(
  entityId: string,
  saved: Readonly<Record<string, ParameterValue | null>>,
): MockChange {
  return (state, numbers) => {
    const values = findStair(state, entityId)?.values;
    if (values === undefined) {
      return invalid(`invalid change: ${entityId} is no 3D Object of the project`);
    }
    const standard = standardStairValues(state.attributes);
    const { settings, notice } = newParameters(
      "stair",
      MOCK_STAIR_PARAMETERS,
      MOCK_STAIR_PRESET_PARAMETERS.filter(({ group }) => group !== "storeys").map(({ key }) => ({
        key,
        value: (key in saved ? saved[key] : standard[key]) ?? null,
      })),
      state,
    );
    const after: Record<string, ParameterValue | null> = {
      ...values,
      ...Object.fromEntries(settings.map(({ key, value }) => [key, value])),
    };
    const applicable = applicableSettings(
      MOCK_STAIR_PARAMETERS,
      Object.entries(after).map(([key, value]) => ({ key, value })),
    ).filter(
      ({ key, value }) =>
        settings.some((setting) => setting.key === key) && value !== (values[key] ?? null),
    );
    const outcome =
      applicable.length === 0 ? noChange() : changeStairs([entityId], applicable)(state, numbers);
    return outcome.status === "changed" || outcome.status === "unchanged"
      ? { ...outcome, notice }
      : outcome;
  };
}

/**
 * „Einfügen“ of the stairs `stairs`, as they were when they were copied, on the Storey `storey`:
 * their Top Storey as many Storeys away as before, in the Storeys the project has now, with what
 * sat in them in `source`, the state they were copied from, and the IDs `given`.
 */
export function pasteStairs(
  stairs: readonly MockStair[],
  storey: string,
  source: MockCopySource,
  given: CopyIds,
): MockChange {
  return (state, numbers) => {
    const { storeys } = state.project;
    const placed: MockStair[] = [];
    for (const stair of stairs) {
      const { baseStorey, topStorey } = stair.values;
      if (!storeys.some(({ id }) => id === baseStorey)) {
        return invalid(
          `invalid change: ${stair.id} stands on ${stairStorey(stair)}, which the project does not have`,
        );
      }
      if (!storeys.some(({ id }) => id === topStorey)) {
        return invalid(
          `invalid change: the Top Storey ${String(topStorey)} of ${stair.id} is no Storey of the project`,
        );
      }
      const there = onStorey(storeys, stair, storey);
      if (typeof there === "string") {
        return invalid(there);
      }
      placed.push(there);
    }
    return withCopies(state, numbers, [placed], given, source);
  };
}

/**
 * „Löschen“ of the stairs `entityIds` with all that sits in them and the View Overrides of all
 * that goes (#591); like `id-counters.json`, no ID comes back.
 */
export function deleteStairs(entityIds: string[]): MockChange {
  return (state, numbers) => {
    const stairs = listed(state, entityIds);
    if (!Array.isArray(stairs)) {
      return stairs;
    }
    const locked = stairLockErrors(state.attributes, stairs);
    if (locked.length > 0) {
      return blockedBy(locked);
    }
    const all = stairsOf(state);
    const inside = new Set(
      insideOf(
        undrawnAmong(state.components),
        stairs.map(({ id }) => id),
      ).map(({ id }) => id),
    );
    const project = withoutOverrides(
      state.project,
      ({ entityId }) =>
        entityId !== null && (inside.has(entityId) || stairs.some(({ id }) => id === entityId)),
    );
    return changedTo(
      withStairs(
        inside.size === 0
          ? { ...state, project }
          : {
              ...state,
              project,
              components: state.components?.filter(({ id }) => !inside.has(id)),
            },
        all.filter((stair) => !stairs.includes(stair)),
      ),
      {
        numbers: {
          stair: highestNumber(
            all.map(({ id }) => id),
            "stair",
            numbers.stair ?? 0,
          ),
          override: overrideNumber(state, numbers.override),
        },
      },
    );
  };
}
