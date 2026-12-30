/*
 * The stairs of the mock (#604): what a stair is beside the scenes, which draw it
 * (`StairScene.ts`), its values with the computed ones, the kernel's checks of it, and how a
 * change of the other components takes the stairs of a selection along.
 */

import type {
  Criterion,
  ParameterValue,
  ProjectDiagnostic,
  ProjectState,
} from "../BackendClient";
import { PLANE_TOLERANCE } from "../../plan/Plane";
import {
  NO_WALKING_LINE,
  StairLayoutError,
  stairLayout,
  type StairLayout,
  type StairShape,
} from "../../plan/StairLayout";
import { signedArea } from "../../plan/Polygon";
import { roundCoordinate } from "../../plan/WallPlan";
import type { MockAttributeEntry, MockAttributes } from "./Attributes";
import { criterionHolds, idProperties, type CriterionProperties } from "./Criteria";
import {
  changedTo,
  noChange,
  type MockChange,
  type MockProjectState,
} from "./MockProject";
import { handrailErrors } from "./StairHandrail";
import {
  sidesOf,
  stairApplies,
  stairMaterials,
  stairValueErrors,
  type MockStairValues,
} from "./StairParameters";
import { hostsAbove } from "./Undrawn";

/** A stair of the mock, like its record: its Walking Line and the value of every parameter. */
export interface MockStair {
  readonly id: string;
  /** From the Antritt at the bottom to the Austritt at the top, in metres. */
  readonly walkingLine: readonly (readonly [number, number])[];
  /** By the keys of the parameter list, also its Storeys; the computed ones are left out. */
  readonly values: MockStairValues;
}

/** The most characters a description may have, as in the kernel. */
const MAX_DESCRIPTION = 500;

/** The stairs of the project in `state`, by ID. */
export function stairsOf(state: Pick<MockProjectState, "stairs">): readonly MockStair[] {
  return state.stairs ?? [];
}

/** `stairs` as the stairs of `state`, by ID. */
export function withStairs(state: MockProjectState, stairs: readonly MockStair[]): MockProjectState {
  return {
    ...state,
    stairs: [...stairs].sort((left, right) => (left.id < right.id ? -1 : left.id > right.id ? 1 : 0)),
  };
}

/** The stair `id` of the project in `state`, `undefined` if it is none. */
export function findStair(state: MockProjectState, id: string): MockStair | undefined {
  return stairsOf(state).find((stair) => stair.id === id);
}

export function isStair(state: MockProjectState, id: string): boolean {
  return findStair(state, id) !== undefined;
}

/** The Base Storey of `stair`, on which it stands. */
export function stairStorey(stair: MockStair): string {
  return String(stair.values.baseStorey);
}

/** Where the record of the stair `id` lies. */
export function stairRecordPath(id: string): string {
  return `objects/${id}/object.json`;
}

/** What a stair needs of a state for its layout: the project with its Storeys, also of an answer. */
interface StairProject {
  readonly project: ProjectState;
}

/** The heights at which `stair` begins and ends, `null` without a Storey of the project there. */
function extentOf(
  state: StairProject,
  { values }: MockStair,
): [number, number] | null {
  const height = (storey: string, offset: string) => {
    const found = state.project.storeys.find(({ id }) => id === values[storey]);
    return found === undefined
      ? null
      : roundCoordinate(found.elevation + Number(values[offset] ?? 0));
  };
  const [base, top] = [height("baseStorey", "baseOffset"), height("topStorey", "topOffset")];
  return base === null || top === null ? null : [base, top];
}

/**
 * What decides the layout of `stair` in the project of `state`; `null` without a Storey at its
 * base or its top.
 */
export function shapeOf(state: StairProject, stair: MockStair): StairShape | null {
  const { walkingLine, values } = stair;
  const extent = extentOf(state, stair);
  if (extent === null) {
    return null;
  }
  const [base, top] = extent;
  const optional = (key: string) => (typeof values[key] === "number" ? Number(values[key]) : null);
  const stepRule = values.riserMode === "stepRule";
  return {
    form: String(values.form),
    spiral:
      values.form === "spiral"
        ? { turn: String(values["spiral.turn"]), angle: Number(values["spiral.angle"]) }
        : null,
    walkingLine,
    walkingLineSide: String(values.walkingLineSide),
    width: Number(values.width),
    base,
    top,
    landingLength: optional("landing.length"),
    rise: {
      kind: stepRule ? "stepRule" : "targetRiser",
      length: Number(values[stepRule ? "stepRule" : "targetRiser"]),
    },
    riserCount: optional("riserCountOverride"),
    going: optional("goingOverride"),
  };
}

/**
 * The layout of `stair` in the project of `state`, or why it has none; `null` without a Storey
 * at its base or its top.
 */
export function layoutOf(
  state: StairProject,
  stair: MockStair,
): StairLayout | StairLayoutError | null {
  const shape = shapeOf(state, stair);
  return shape === null ? null : stairLayout(shape);
}

/**
 * The quantities of `stair` in the Bauteil-Liste (#613), with the keys of the core; `undefined`
 * for one without a layout. All but `volume` are computed like the core. The mock does not build
 * the parts of a stair, so its volume is an approximation: treads, riser boards, landings and
 * either the waist with its steps or the stringers, without handrail and column.
 */
export function stairQuantities(
  state: StairProject,
  stair: MockStair,
): Record<string, number> | undefined {
  const layout = layoutOf(state, stair);
  if (layout === null || layout instanceof StairLayoutError) {
    return undefined;
  }
  const { values } = stair;
  const { flight, riserCount, riserHeight, going, runLength, totalHeight } = layout;
  const value = (key: string) => Number(values[key] ?? 0);
  // Between the stringers, to the right and to the left of the Walking Line.
  const [left, right] = layout.edgeDistances;
  const stringers = values.construction === "stringer" ? stringerSides(layout, values) : [false, false];
  const thickness = value("stringer.thickness");
  const between: [number, number] = [
    left - (stringers[0] ? thickness : 0),
    right - (stringers[1] ? thickness : 0),
  ];
  const area = (points: readonly (readonly [number, number])[]) =>
    Math.abs(signedArea(points.map(([x, y]) => ({ point: [x, y], bulge: 0 }))));
  let treadArea = runLength * (between[0] + between[1]);
  if (flight !== null) {
    const sides = [flight.edge(-between[1]), flight.edge(between[0])];
    treadArea = flight.steps.reduce(
      (sum, _, step) => sum + area([...sides[0].step(step), ...sides[1].step(step).reverse()]),
      0,
    );
  }
  const landingArea = layout.landings.reduce((sum, { sides: [rights, lefts] }) => {
    // A point `offset` to the left of the Walking Line, across the landing from its right side.
    const beside = (offset: number) =>
      rights.map(([x, y], index): [number, number] => {
        const share = (offset + right) / (left + right);
        return [x + (lefts[index][0] - x) * share, y + (lefts[index][1] - y) * share];
      });
    return sum + area([...beside(-between[1]), ...beside(between[0]).reverse()]);
  }, 0);
  const width = between[0] + between[1];
  const slope = Math.hypot(runLength, totalHeight);
  const carried =
    values.construction === "stringer"
      ? stringers.filter(Boolean).length * slope * value("stringer.height") * thickness
      : (slope * value("waist.thickness") + (riserCount * going * riserHeight) / 2) * (left + right);
  const boards =
    values["riser.closed"] === true ? riserCount * riserHeight * value("riser.thickness") * width : 0;
  const volume =
    treadArea * value("tread.thickness") +
    landingArea * value("landing.thickness") +
    boards +
    carried;
  return Object.fromEntries(
    Object.entries({
      count: 1,
      riserCount,
      runLength,
      treadArea,
      landingArea,
      height: totalHeight,
      volume,
    }).map(([key, quantity]) => [key, roundCoordinate(quantity)]),
  );
}

/** The values of the stair `id` with the computed ones; `null` if it is no stair. */
export function stairParameters(
  state: MockProjectState,
  id: string,
): Record<string, ParameterValue | null> | null {
  const stair = findStair(state, id);
  if (stair === undefined) {
    return null;
  }
  const layout = layoutOf(state, stair);
  if (layout === null || layout instanceof StairLayoutError) {
    return { ...stair.values };
  }
  const { totalHeight, riserCount, riserHeight, going, runLength } = layout;
  return { ...stair.values, totalHeight, riserCount, riserHeight, going, runLength };
}

/**
 * The IDs of the stairs in `state` that every one of `criteria` hits on the Storey `storey`
 * (`null`: on all), like the core: by the height from base to top and the Building Materials of
 * the parts a stair has as it is built; none of `unselectable`.
 */
export function stairHits(
  state: MockProjectState,
  criteria: readonly Criterion[],
  storey: string | null,
  aliases: Parameters<typeof idProperties>[1],
  unselectable: ReadonlySet<string>,
): string[] {
  return stairsOf(state)
    .filter((stair) => storey === null || stairStorey(stair) === storey)
    .filter(({ id }) => !unselectable.has(id))
    .filter((stair) => {
      const { id, values } = stair;
      const extent = extentOf(state, stair);
      const materials = stairMaterials(values).flatMap(([path, material]) =>
        stairApplies(path.replace("parameters.", ""), values) ? [material] : [],
      );
      const properties: CriterionProperties = {
        ...idProperties(id, aliases),
        type: "stair",
        layer: typeof values.layerRef === "string" ? values.layerRef : null,
        storey: stairStorey(stair),
        height: extent === null ? null : roundCoordinate(extent[1] - extent[0]),
        name: "Treppe",
        renovationStatus: String(values.renovationStatus ?? "new"),
        block: id,
      };
      return criteria.every((criterion) => {
        if (criterion.field !== "buildingMaterial") {
          return criterionHolds(criterion, properties);
        }
        const has =
          criterion.value === null
            ? materials.length === 0
            : materials.includes(String(criterion.value));
        return has === (criterion.operator === "is");
      });
    })
    .map(({ id }) => id);
}

/** The CAD Attributes `stair` names, each once. */
export function stairAttributes({ values }: MockStair): string[] {
  return [
    ...new Set(
      [
        values.layerRef,
        values.cutContourLineTypeRef,
        ...stairMaterials(values).map(([, material]) => material),
      ].filter((id): id is string => typeof id === "string"),
    ),
  ];
}

/** The IDs of the stairs in `state` on a Layer for which `which` holds. */
export function stairsOnLayers(
  state: MockProjectState,
  which: (layer: MockAttributeEntry) => boolean,
): Set<string> {
  const layers = new Set(state.attributes.layer.filter(which).map(({ id }) => id));
  return new Set(
    stairsOf(state)
      .filter(({ values }) => typeof values.layerRef === "string" && layers.has(values.layerRef))
      .map(({ id }) => id),
  );
}

/**
 * The kernel's Validation Errors of the stairs `ids` of the project in `state`: a Layer or Line
 * Type the project lacks, missing Storeys, then those of the stair itself (`stair/validation.rs`),
 * its layout only once nothing else is wrong.
 */
export function stairErrors(
  state: MockProjectState,
  ids: readonly string[] = stairsOf(state).map(({ id }) => id),
): ProjectDiagnostic[] {
  const { attributes, project } = state;
  const lacks = (kind: "layer" | "lineType" | "buildingMaterial", id: unknown) =>
    typeof id === "string" && !attributes[kind].some((entry) => entry.id === id);
  return stairsOf(state)
    .filter(({ id }) => ids.includes(id))
    .flatMap((stair) => {
      const { id, values, walkingLine } = stair;
      const general: string[] = [];
      if (lacks("layer", values.layerRef)) {
        general.push(`3D Object ${id} layerRef references missing Layer ${String(values.layerRef)}`);
      }
      if (lacks("lineType", values.cutContourLineTypeRef)) {
        general.push(
          `3D Object ${id} parameters.cutContourLineTypeRef references missing Line Type ${String(values.cutContourLineTypeRef)}`,
        );
      }
      const storey = (key: string) => project.storeys.find((other) => other.id === values[key]);
      for (const key of ["baseStorey", "topStorey"]) {
        if (storey(key) === undefined) {
          general.push(`${key} references missing Storey ${String(values[key])}`);
        }
      }
      const description = values.description;
      if (typeof description === "string" && [...description].length > MAX_DESCRIPTION) {
        general.push(
          `stair ${id} description must be a text of at most ${MAX_DESCRIPTION} characters`,
        );
      }
      const own = stairValueErrors(values);
      for (const [path, material] of stairMaterials(values)) {
        if (lacks("buildingMaterial", material)) {
          own.push(`${path} references missing Building Material ${material}`);
        }
      }
      if (typeof values["handrail.profileRef"] === "string") {
        own.push(
          `parameters.handrail.profileRef references missing Profile ${values["handrail.profileRef"]}`,
        );
      }
      const [base, top] = [storey("baseStorey"), storey("topStorey")];
      if (base !== undefined && top !== undefined && top.elevation <= base.elevation) {
        own.push("must have a Top Storey above its Base Storey");
      }
      if (walkingLine.some((point) => point.some((number) => !Number.isFinite(number)))) {
        own.push(NO_WALKING_LINE);
      }
      const layout = own.length === 0 ? layoutOf(state, stair) : null;
      if (layout instanceof StairLayoutError) {
        own.push(layout.message);
      } else if (layout !== null) {
        own.push(
          ...stepErrors(layout, values),
          ...handrailErrors(layout, values, stringerSides(layout, values)),
          ...turnErrors(layout, values),
        );
      }
      return [...general, ...own.map((message) => `stair ${id} ${message}`)].map(
        (message): ProjectDiagnostic => ({
          severity: "error",
          entityId: id,
          recordPath: stairRecordPath(id),
          message,
        }),
      );
    });
}

/**
 * Whether a stair with `layout` and `values` has a stringer on its left and on its right where
 * its values say so: never at the column of a spiral stair.
 */
function stringerSides(
  { flight }: StairLayout,
  values: MockStairValues,
): readonly [boolean, boolean] {
  const sides = sidesOf(values["stringer.side"]);
  return flight?.withStringer(sides) ?? sides;
}

/**
 * What of the steps of a stair with `values` does not fit into its `layout` (#605): a tread that
 * would reach down to the one below it, a riser board as thick as a tread is deep, stringers
 * that leave no width for the steps (#607).
 */
function stepErrors(layout: StairLayout, values: MockStairValues): string[] {
  const reaches = (key: string, limit: number) =>
    Number(values[key] ?? 0) >= limit - PLANE_TOLERANCE;
  const width = Number(values.width);
  const [left, right] = stringerSides(layout, values);
  const [room, stringerLimit] = left && right ? ["half width", width / 2] : ["width", width];
  return [
    ...(reaches("tread.thickness", layout.riserHeight)
      ? [`parameters.tread.thickness must be less than the riser height of ${layout.riserHeight} m`]
      : []),
    ...(values["riser.closed"] === true && reaches("riser.thickness", layout.going)
      ? [`parameters.riser.thickness must be less than the going of ${layout.going} m`]
      : []),
    ...(values.construction === "stringer" && (left || right) && reaches("stringer.thickness", stringerLimit)
      ? [`parameters.stringer.thickness must be less than the ${room} of ${stringerLimit} m`]
      : []),
  ];
}

/**
 * Why a spiral stair with `values` would run into itself where one turn lies above the one before;
 * nothing for any other stair and for less than a turn.
 */
function turnErrors(layout: StairLayout, values: MockStairValues): string[] {
  const round = layout.flight?.round ?? null;
  if (round === null) {
    return [];
  }
  const length = (key: string) => Number(values[key] ?? 0);
  const { riserHeight: riser, going, riserCount } = layout;
  const step = going / round.radius;
  // The nosing and the handrail begin up to half a step before the first riser.
  if (step * (riserCount - 1 + 0.5) <= 2 * Math.PI) {
    return [];
  }
  const slant = Math.hypot(riser / going, 1);
  const stringer = values.construction === "stringer" ? length("stringer.height") * slant : null;
  const below = stringer ?? length("tread.thickness") + length("waist.thickness") * slant;
  const rail = values["handrail.enabled"] === true ? length("handrail.height") : 0;
  const above = Math.max(stringer ?? 0, rail);
  // Its lines lie at most a riser off the front edges of the steps, on either side.
  const needed = Math.ceil((above + below + 2 * riser) * 1000) / 1000;
  const height = Math.round(((riser * 2 * Math.PI) / step) * 1000) / 1000;
  return height < needed - PLANE_TOLERANCE
    ? [
        `parameters.spiral.angle leaves ${height} m of height for a full turn, but the stair itself takes up ${needed} m: turn it by less or make it higher`,
      ]
    : [];
}

/**
 * Gesperrter Layer (#171) like the kernel, as `lockErrors` for walls: the first of the stairs
 * `before` and `after` a change that is or will be on a locked Layer of `attributes`.
 */
export function stairLockErrors(
  attributes: MockAttributes,
  stairs: readonly MockStair[],
): ProjectDiagnostic[] {
  for (const { id, values } of stairs) {
    const layer = attributes.layer.find(
      (entry) => entry.id === values.layerRef && entry.values.locked === true,
    );
    if (layer !== undefined) {
      return [
        {
          severity: "error",
          entityId: id,
          recordPath: stairRecordPath(id),
          message: `Die Treppe ${id} liegt auf dem gesperrten Layer „${String(layer.values.name ?? "")}“`,
        },
      ];
    }
  }
  return [];
}

/**
 * A change of the components `entityIds` in which the stairs go through `stairs` and the others
 * through `others`, as one change. An ID that is no stair is up to `others`; but what sits in one
 * of the stairs goes along with it, unless `goesAlong` is false.
 */
export function alsoStairs(
  entityIds: readonly string[],
  others: (entityIds: string[]) => MockChange,
  stairs: (entityIds: string[]) => MockChange,
  goesAlong = true,
): MockChange {
  return (state, numbers) => {
    const own = entityIds.filter((id) => isStair(state, id));
    const rest = entityIds.filter(
      (id) =>
        !isStair(state, id) &&
        !(goesAlong && hostsAbove(state, id).some((host) => own.includes(host))),
    );
    const change =
      own.length === 0
        ? others(rest)
        : rest.length === 0
          ? stairs(own)
          : together(others(rest), stairs(own));
    return change(state, numbers);
  };
}

/**
 * `first` and then `second`, on what the first one made, as one change; the first of them that is
 * not accepted is the outcome.
 */
export function together(first: MockChange, second: MockChange): MockChange {
  return (state, numbers) => {
    const before = first(state, numbers);
    if (before.status !== "changed" && before.status !== "unchanged") {
      return before;
    }
    const after = second(before.status === "changed" ? before.state : state, numbers);
    if (after.status !== "changed" && after.status !== "unchanged") {
      return after;
    }
    const notices = [before.notice, after.notice].filter((notice) => notice !== null);
    const notice = notices.length === 0 ? null : notices.join(" ");
    const last = after.status === "changed" ? after : before;
    return last.status === "unchanged"
      ? noChange(notice)
      : changedTo(last.state, {
          numbers: {
            ...(before.status === "changed" ? before.numbers : {}),
            ...(after.status === "changed" ? after.numbers : {}),
          },
          notice,
        });
  };
}
