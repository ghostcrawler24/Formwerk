/*
 * What the commands of the mock do to a slab (#306), by the rule of the Project Kernel: the
 * outline goes through a transformation like the axis of a wall, a mirror image turns the
 * bulges round, „Erhöhen“ lifts the top. The start of a slope arrow (#314) goes like the
 * outline, its direction only through a rotation or a mirror image. The slab's mesh is built
 * from its scene data again.
 */

import type {
  SceneSlab,
  SceneSlope,
  StoreyScene,
  Transformation,
} from "../BackendClient";
import { ringPolyline } from "../../plan/Polygon";
import { transformedPoint } from "../../plan/Transformation";
import { roundCoordinate } from "../../plan/WallPlan";
import type { MockAttributeEntry } from "./Attributes";
import type { MockMesh } from "./Meshes";
import type { MockProjectState } from "./MockProject";
import { mockSlabMesh } from "./Scene";

/** `slab` gone through `transformation` like the kernel does it; the mesh is up to {@link slabMesh}. */
export function transformedSlab(slab: SceneSlab, transformation: Transformation): SceneSlab {
  if (transformation.kind === "raise") {
    return { ...slab, top: roundCoordinate(slab.top + transformation.difference) };
  }
  const transformed = (ring: SceneSlab["outline"]) =>
    ring.map(({ point: [x, y], bulge, ...rest }) => ({
      // The edge angle stays as it is (#313).
      ...rest,
      point: transformedPoint(transformation, x, y),
      // The points keep their order, so every piece keeps its number; the arcs bulge to the
      // other side. A straight piece stays 0.
      bulge: transformation.kind === "mirror" && bulge !== 0 ? -bulge : bulge,
    }));
  // The cut-outs go along like the outline (#307).
  return {
    ...slab,
    outline: transformed(slab.outline),
    ...(slab.cutouts === undefined || slab.cutouts === null
      ? {}
      : { cutouts: slab.cutouts.map(transformed) }),
    ...(slab.slopes == null
      ? {}
      : {
          slopes: slab.slopes.map(
            (slope): SceneSlope => ({
              ...slope,
              start: transformedPoint(transformation, ...slope.start),
              direction: transformedDirection(transformation, slope.direction),
            }),
          ),
        }),
    // The slope dividers go like the outline (#315).
    ...(slab.slopeDividers == null
      ? {}
      : {
          slopeDividers: slab.slopeDividers.map(({ from, to }) => ({
            from: transformedPoint(transformation, ...from),
            to: transformedPoint(transformation, ...to),
          })),
        }),
  };
}

/**
 * The direction `[dx, dy]` of a slope arrow turned as `transformation` turns the plan, like
 * the kernel (`transform_direction`): the image of the vector less that of the origin,
 * rounded; a move leaves it.
 */
function transformedDirection(
  transformation: Exclude<Transformation, { kind: "raise" }>,
  [dx, dy]: [number, number],
): [number, number] {
  if (transformation.kind === "move") {
    return [dx, dy];
  }
  const [originX, originY] = transformedPoint(transformation, 0, 0);
  const [x, y] = transformedPoint(transformation, dx, dy);
  return [roundCoordinate(x - originX), roundCoordinate(y - originY)];
}

/**
 * The display mesh of `slab`, as the geometry engine builds it for one layer: its arcs split
 * into chords (#304), each on the edge of its arc, and with the faces along its cut-outs.
 */
export function slabMesh(slab: SceneSlab): MockMesh {
  return mockSlabMesh(slab.entityId, ringPolyline(slab.outline), slab.top, slab.thickness, {
    edges: edgesOf(slab.outline),
    cutouts: (slab.cutouts ?? []).map((ring) => ({
      corners: ringPolyline(ring),
      edges: edgesOf(ring),
    })),
  });
}

/**
 * The display meshes of `slab` with the layers `layers` (their thicknesses from the top down),
 * like the core one per layer: the faces between two layers are `boundary-<n>`, after the upper
 * one counted from 1.
 */
export function slabLayerMeshes(slab: SceneSlab, layers: readonly number[]): MockMesh[] {
  let top = slab.top;
  return layers.map((thickness, index) => {
    const mesh = slabMesh({ ...slab, top, thickness });
    top = roundCoordinate(top - thickness);
    const names: Record<string, string> = {
      ...(index === 0 ? {} : { top: `boundary-${index}` }),
      ...(index === layers.length - 1 ? {} : { bottom: `boundary-${index + 1}` }),
    };
    return {
      ...mesh,
      layerIndex: index,
      groups: mesh.groups.map((group) => ({ ...group, name: names[group.name] ?? group.name })),
    };
  });
}

/**
 * The number of the edge of `ring` that each corner of its {@link ringPolyline} begins,
 * counted from 1: every point of the ring is a corner, in its order; the chords up to the next
 * one are on the edge that begins at it.
 */
function edgesOf(ring: SceneSlab["outline"]): number[] {
  let edge = 0;
  return ringPolyline(ring).map(([x, y]) => {
    const next = ring[edge]?.point;
    if (next !== undefined && next[0] === x && next[1] === y) {
      edge += 1;
    }
    return edge;
  });
}

/** The slabs of `scene`, none if it has none. */
export function slabsOf(scene: Pick<StoreyScene, "slabs">): SceneSlab[] {
  return scene.slabs ?? [];
}

/**
 * The Layer a slab of the mock lies on: „Wand“, else the first, like the core's new slab
 * without `layerRef`. `null` without any Layer.
 */
function slabLayer(state: MockProjectState): MockAttributeEntry | null {
  const layers = state.attributes.layer;
  return layers.find((layer) => layer.values.name === "Wand") ?? layers[0] ?? null;
}

/** The IDs of the slabs of the open project in `state` on a Layer for which `which` holds. */
export function slabsOnLayers(
  state: MockProjectState,
  which: (layer: MockAttributeEntry) => boolean,
): Set<string> {
  const layer = slabLayer(state);
  return layer !== null && which(layer)
    ? new Set(state.project.scenes.flatMap(slabsOf).map((slab) => slab.entityId))
    : new Set();
}
