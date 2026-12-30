/*
 * How the floor plan draws each component beside what its pieces say, like the core
 * (`scene/appearance.rs`): its pen, colour, fill and Line Type, stage by stage in the order
 * Stiftset, Umbau-Filter, Override-Regeln (#590), View Override (#591); a later stage goes before
 * an earlier one, field by field. What the stages hide is in `Visibility.ts`.
 */

import type { ParameterValue, StoreyScene } from "../BackendClient";
import { colorsByRenovationStatus, type MockAttributeEntry } from "./Attributes";

/** What a stage says about a component; a missing field leaves what is below. */
export interface MockAppearance {
  readonly pen?: number;
  readonly color?: string;
  readonly lineType?: string;
  /** What fills its cut areas in the place of the hatch (#590). */
  readonly fill?: string;
  /** Whether the floor plan shows it (#590). */
  readonly visible?: boolean;
}

/** The colours of the floor plan drawn with „Umbau“ (#327), by status, as in the kernel. */
const STATUS_COLOURS: Record<string, string> = {
  new: "#ff0000",
  demolish: "#ffcc00",
  existing: "#000000",
};

/** `lower` with what `upper` says; a pen of `upper` brings its own colour. */
export function over(lower: MockAppearance, upper: MockAppearance): MockAppearance {
  return {
    pen: upper.pen ?? lower.pen,
    color: upper.pen === undefined ? (upper.color ?? lower.color) : upper.color,
    lineType: upper.lineType ?? lower.lineType,
    fill: upper.fill ?? lower.fill,
    visible: upper.visible ?? lower.visible,
  };
}

/** What an Override-Regel or a View Override with the values `values` says of a component. */
export function lookOf(values: MockAttributeEntry["values"]): MockAppearance {
  const text = (key: string) => {
    const value = values[key];
    return typeof value === "string" ? value : undefined;
  };
  return {
    pen: typeof values.pen === "number" ? values.pen : undefined,
    color: text("color"),
    fill: text("fill"),
    lineType: text("lineTypeRef"),
    visible: values.visibility === undefined || values.visibility === null
      ? undefined
      : values.visibility === "visible",
  };
}

/** What the Umbau-Filter with the values `values` says about components of `status`. */
function filterStage(
  values: MockAttributeEntry["values"] | undefined,
  status: string,
): MockAppearance {
  const field = (key: string): ParameterValue | null | undefined => values?.[`${status}.${key}`];
  const pen = field("pen");
  const color = field("color");
  const lineType = field("lineTypeRef");
  return {
    pen: typeof pen === "number" ? pen : undefined,
    color: typeof color === "string" ? color : undefined,
    lineType: typeof lineType === "string" ? lineType : undefined,
  };
}

/**
 * `scene` as the Pen Set with the values `penSet` and the Umbau-Filter with the values `filter`
 * draw its components `entityIds`, whose Renovation Status `statusOf` gives, and as the
 * Override-Regeln and the View Overrides say of them, `looks`: another pen or a Line Type of
 * `lineTypes` in the pieces themselves, another colour and a fill in `appearances`. The geometry
 * stays, and so does the Line Type of the symbols of a stair, e.g. of what lies above the cut plane.
 */
export function withAppearances(
  scene: StoreyScene,
  entityIds: readonly string[],
  statusOf: (entityId: string) => string,
  penSet: MockAttributeEntry["values"],
  filter: MockAttributeEntry["values"] | undefined,
  looks: ReadonlyMap<string, MockAppearance>,
  lineTypes: ReadonlySet<string>,
): StoreyScene {
  const appearances = new Map(
    entityIds.map((entityId) => {
      const status = statusOf(entityId);
      const stiftset = colorsByRenovationStatus(penSet) ? { color: STATUS_COLOURS[status] } : {};
      const filtered = over(stiftset, filterStage(filter, status));
      return [entityId, over(filtered, looks.get(entityId) ?? {})];
    }),
  );
  const of = (entityId: string) => appearances.get(entityId);
  const stairs = new Set((scene.stairs ?? []).map(({ entityId }) => entityId));
  const drawn = [...appearances]
    .filter(([, { color, fill }]) => color !== undefined || fill !== undefined)
    .map(([entityId, { color, fill }]) => ({
      entityId,
      ...(color === undefined ? {} : { color }),
      ...(fill === undefined ? {} : { fill }),
    }))
    .sort((a, b) => a.entityId.localeCompare(b.entityId));
  return {
    ...scene,
    cutPolygons: scene.cutPolygons.map((polygon) => ({
      ...polygon,
      foregroundPen: of(polygon.entityId)?.pen ?? polygon.foregroundPen,
    })),
    outlines: scene.outlines.map((outline) => ({
      ...outline,
      pen: of(outline.entityId)?.pen ?? outline.pen,
    })),
    lines: scene.lines.map((line) => {
      const { pen, lineType } = of(line.entityId) ?? {};
      const isFixed = stairs.has(line.entityId) && line.kind !== "view";
      return {
        ...line,
        pen: pen ?? line.pen,
        ...(!isFixed && lineType !== undefined && lineTypes.has(lineType) ? { lineType } : {}),
      };
    }),
    ...(drawn.length === 0 ? {} : { appearances: drawn }),
  };
}
