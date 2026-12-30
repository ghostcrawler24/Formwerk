/*
 * The stairs of the mock in its scenes (#609): the data and the mesh of each on its Base Storey,
 * and its floor plan with the areas a click hits, as the core draws them (`scene/stair.rs`). The
 * mesh is simpler than the body of the core: a block per step, per landing and for the
 * column of a spiral stair, without waist,
 * stringers and handrail, its faces named and coloured like those of the core.
 */

import type { SceneStair, StoreyScene } from "../BackendClient";
import {
  StairLayoutError,
  stairLayout,
  stairOutlines,
  type StairLayout,
  type StairShape,
} from "../../plan/StairLayout";
import type { MockMesh } from "./Meshes";
import type { MockProjectState } from "./MockProject";
import type { MockPlanDisplay } from "./ModelViewOptions";
import { mockSlabMesh, withMeshKey } from "./Scene";
import { handrailAxes } from "./StairHandrail";
import { stairPlan } from "./StairPlan";
import { shapeOf, stairStorey, stairsOf, type MockStair } from "./Stairs";

/** The Line Type of what lies above the cut plane, which the scene brings along like the core. */
export const HIDDEN_LINE_TYPE = "builtin:hidden";

/** The Hatch Pattern of the dot at the Antritt, brought along like {@link HIDDEN_LINE_TYPE}. */
const SOLID_FILL = "builtin:solid";

/** Height of the cut plane of the floor plan above the Storey in the mock (metres). */
const CUT_PLANE = 1.1;

/** The stairs on the Storey `storeyId` whose layout can be made, each with it and its shape. */
function laidOut(
  state: MockProjectState,
  storeyId: string,
): {
  readonly stair: MockStair;
  readonly shape: StairShape;
  readonly layout: StairLayout;
}[] {
  return stairsOf(state)
    .filter((stair) => stairStorey(stair) === storeyId)
    .flatMap((stair) => {
      const shape = shapeOf(state, stair);
      if (shape === null) {
        return [];
      }
      const layout = stairLayout(shape);
      return layout instanceof StairLayoutError ? [] : [{ stair, shape, layout }];
    });
}

/** The data of the stairs on the Storey `storeyId` and their meshes. */
export function stairParts(
  state: MockProjectState,
  storeyId: string,
): { stairs: SceneStair[]; meshes: MockMesh[] } {
  const found = laidOut(state, storeyId);
  return {
    stairs: found.map(({ stair: { id }, shape: { walkingLine, ...shape } }) => ({
      entityId: id,
      walkingLine: walkingLine.map(([x, y]) => [x, y]),
      shape: { ...shape, spiral: shape.spiral ?? null },
    })),
    meshes: found.map(({ stair, layout }) => stairMesh(state, stair, layout)),
  };
}

/** The faces of a block of the mesh, by the names of {@link mockSlabMesh}, as the core has them. */
const STEP_FACES = { top: "tread", edge: "riser", bottom: "soffit" };
const COLUMN_FACES = { top: "column", edge: "column", bottom: "column" };
const LANDING_FACES = { top: "landing-top", edge: "landing-edge", bottom: "landing-bottom" };

/** The mesh of `stair`: its blocks as one, each group of faces with the Surface of its part. */
function stairMesh(
  state: MockProjectState,
  { id, values }: MockStair,
  layout: StairLayout,
): MockMesh {
  const surfaceOf = (part: string): string | null => {
    const material = state.attributes.buildingMaterial.find(
      (entry) => entry.id === values[`${part}.materialRef`],
    );
    const surface = material?.values.surfaceRef;
    return typeof surface === "string" ? surface : null;
  };
  const surfaces: Record<string, string | null> = {
    tread: surfaceOf("tread"),
    riser: surfaceOf(values["riser.closed"] === true ? "tread" : "waist"),
    soffit: surfaceOf("waist"),
    column: surfaceOf(values.construction === "stringer" ? "stringer" : "waist"),
  };
  const blocks = [
    ...[...layout.runs, ...(layout.flight === null ? [] : [layout.flight])].flatMap(({ steps }) =>
      steps.map(({ outline, elevation }) => ({
        faces: STEP_FACES,
        mesh: mockSlabMesh(id, outline, elevation, layout.riserHeight),
      })),
    ),
    ...layout.landings.map(({ outline, elevation }) => ({
      faces: LANDING_FACES,
      mesh: mockSlabMesh(id, outline, elevation, Number(values["landing.thickness"] ?? 0.2)),
    })),
  ];
  const column = layout.flight?.column ?? null;
  if (column !== null) {
    const height = layout.top - layout.base;
    blocks.push({ faces: COLUMN_FACES, mesh: mockSlabMesh(id, column.outline, layout.top, height) });
  }
  const positions: number[] = [];
  const normals: number[] = [];
  const byFace = new Map<string, number[]>();
  for (const { faces, mesh } of blocks) {
    const first = positions.length / 3;
    positions.push(...mesh.positions);
    normals.push(...mesh.normals);
    for (const { name, start, count } of mesh.groups) {
      const face = name === "top" || name === "bottom" ? faces[name] : faces.edge;
      const indices = mesh.indices.slice(start, start + count).map((index) => first + index);
      byFace.set(face, [...(byFace.get(face) ?? []), ...indices]);
    }
  }
  const indices: number[] = [];
  const groups = [...byFace].map(([name, own]) => {
    const start = indices.length;
    indices.push(...own);
    const surfaceId = name.startsWith("landing") ? surfaceOf("landing") : surfaces[name];
    return { name, start, count: own.length, surfaceId };
  });
  return withMeshKey({
    entityId: id,
    positions,
    normals,
    indices,
    layerIndex: 0,
    surfaceId: surfaces.tread,
    wireframe: false,
    groups,
  });
}

/**
 * `scene` with the floor plan of its stairs after everything else, as the core draws them, all in
 * the contour pen of the stair: sides, risers and handrail before the break line in its Line Type,
 * the break line, what lies beyond it dashed, Walking Line, arrow and numbers solid, the dot at the Antritt
 * filled. The outlines are the areas of all its runs and landings, or of its wound steps and
 * its column, whatever the cut plane. Simplified (#589), they have neither numbers nor handrail.
 */
export function withStairPlans(
  state: MockProjectState,
  scene: StoreyScene,
  display: MockPlanDisplay,
): StoreyScene {
  const shown = new Set((scene.stairs ?? []).map(({ entityId }) => entityId));
  const stairs = laidOut(state, scene.storeyId).filter(({ stair }) => shown.has(stair.id));
  if (stairs.length === 0) {
    return scene;
  }
  const elevation = state.project.storeys.find(({ id }) => id === scene.storeyId)?.elevation ?? 0;
  const cutZ = elevation + CUT_PLANE;
  const drawn = stairs.map(({ stair: { id, values }, layout }) => {
    const pen = Number(values.cutContourPen ?? 1);
    const plan = stairPlan(layout, {
      width: Number(values.width),
      numbers: display === "detailed" && values["plan.numbers"] === true,
      handrails: display === "detailed" ? handrailAxes(layout, values) : [],
      cutZ,
    });
    const lineTypeRef = values.cutContourLineTypeRef;
    const known = state.attributes.lineType.some((entry) => entry.id === lineTypeRef);
    const contour = known ? String(lineTypeRef) : null;
    const lines = (
      points: [number, number][][],
      kind: StoreyScene["lines"][number]["kind"],
      lineType: string | null,
    ) => points.map((line) => ({ entityId: id, points: line, pen, kind, layer: null, lineType }));
    const kind = layout.base < cutZ && cutZ < layout.top ? ("cut" as const) : ("view" as const);
    return {
      outlines: stairOutlines(layout).map((points) => ({
        entityId: id,
        points: points.map(([x, y]): [number, number] => [x, y]),
        pen,
        kind,
      })),
      lines: [
        ...lines(plan.visible, "view", contour),
        ...lines(plan.hidden, "symbol", HIDDEN_LINE_TYPE),
        ...lines(plan.breakLine === null ? [] : [plan.breakLine], "contour", null),
        ...lines(plan.walkingLine, "symbol", null),
        ...lines(plan.numbers, "symbol", null),
      ],
      dot: {
        entityId: id,
        layers: [],
        points: plan.dot,
        hatchPatternId: SOLID_FILL,
        foregroundPen: pen,
        backgroundPen: null,
        hatchOrientation: {
          origin: [0, 0] as [number, number],
          xAxis: [1, 0] as [number, number],
          yAxis: [0, 1] as [number, number],
        },
      },
    };
  });
  return {
    ...scene,
    outlines: [...scene.outlines, ...drawn.flatMap(({ outlines }) => outlines)],
    lines: [...scene.lines, ...drawn.flatMap(({ lines }) => lines)],
    cutPolygons: [...scene.cutPolygons, ...drawn.map(({ dot }) => dot)],
    hatchPatterns: [
      ...scene.hatchPatterns,
      { id: SOLID_FILL, kind: "solid", lines: [], scale: "model", opacity: 100 },
    ],
  };
}
