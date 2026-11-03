/*
 * What the commands of the mock do to a slab (#306), by the rule of the Project Kernel: the
 * outline goes through a transformation like the axis of a wall, a mirror image turns the
 * bulges round, „Erhöhen“ lifts the top. The slab's mesh is built from its scene data again.
 */

import type { SceneMesh, SceneSlab, StoreyScene, Transformation } from "../BackendClient";
import { ringPolyline } from "../../plan/Polygon";
import { transformedPoint } from "../../plan/Transformation";
import { roundCoordinate } from "../../plan/WallPlan";
import type { MockAttributeEntry } from "./Attributes";
import type { MockProjectState } from "./MockProject";
import { mockSlabMesh } from "./Scene";

/** `slab` gone through `transformation` like the kernel does it; the mesh is up to {@link slabMesh}. */
export function transformedSlab(slab: SceneSlab, transformation: Transformation): SceneSlab {
  if (transformation.kind === "raise") {
    return { ...slab, top: roundCoordinate(slab.top + transformation.difference) };
  }
  const transformed = (ring: SceneSlab["outline"]) =>
    ring.map(({ point: [x, y], bulge }) => ({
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
  };
}

/** The display mesh of `slab`, as the geometry engine builds it for its one layer. */
export function slabMesh(slab: SceneSlab): SceneMesh {
  return mockSlabMesh(
    slab.entityId,
    // The arcs split into chords, as „Decke anlegen“ builds it (#304).
    ringPolyline(slab.outline),
    slab.top,
    slab.thickness,
  );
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
