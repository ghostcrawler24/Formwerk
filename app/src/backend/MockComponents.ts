import type {
  AiAccess,
  ComponentEntry,
  ProjectState,
  SceneSlab,
} from "./BackendClient";
import { stairQuantities, stairStorey, type MockStair } from "./mock/Stairs";
import { blockOf, type MockListedComponent } from "./mock/Undrawn";
import { perimeter as ringPerimeter, pieceLength, ringPieces, signedArea } from "../plan/Polygon";

/**
 * The Bauteil-Liste of the mock (#224): `listed`, what the folder says the core lists (it has
 * names and further object types, which the mock otherwise lacks), else the walls, slabs,
 * windows and doors of the scenes of `project`, without names, each on the Storey whose scene
 * has it. A Subblock stands on the Storey of its topmost Block (#640).
 * The stairs `stairs` the changes made (#604) follow, with their name.
 * The components among `lockedForAi` are locked for the AI, the others free (#225).
 */
export function mockComponentList(
  project: ProjectState,
  listed: readonly ComponentEntry[] | undefined,
  lockedForAi: ReadonlySet<string> = new Set(),
  stairs: readonly MockStair[] = [],
): ComponentEntry[] {
  const entries =
    listed !== undefined
      ? structuredClone([...listed])
      : project.scenes.flatMap((scene) => [
          ...scene.walls.map((wall): ComponentEntry => ({
            id: wall.entityId,
            objectType: "wall",
            storeyId: scene.storeyId,
          })),
          ...(scene.slabs ?? []).map((slab): ComponentEntry => ({
            id: slab.entityId,
            objectType: "slab",
            storeyId: scene.storeyId,
            quantities: mockSlabQuantities(slab),
          })),
          // The windows and doors (#332), on the Storey of their wall.
          ...(scene.openings ?? []).map((opening): ComponentEntry => ({
            id: opening.entityId,
            objectType: opening.kind,
            storeyId: scene.storeyId,
          })),
        ]);
  const known = new Set(entries.map(({ id }) => id));
  entries.push(
    ...stairs
      .filter(({ id }) => !known.has(id))
      .map((stair): ComponentEntry => ({
        id: stair.id,
        objectType: "stair",
        name: "Treppe",
        storeyId: stairStorey(stair),
        quantities: stairQuantities({ project }, stair),
      })),
  );
  const state = { project, components: listed, stairs };
  // The core's list names neither the Layer nor the detail of a `part`.
  return entries.map(({ layerRef: _, detail: _detail, ...entry }: MockListedComponent) => {
    const storeyId = entry.hostId == null ? entry.storeyId : blockOf(state, entry.id).storeyId;
    return {
      ...entry,
      ...(storeyId == null ? {} : { storeyId }),
      aiAccess: aiAccessOf(entry.id, lockedForAi),
    };
  });
}

/** The IDs of the components `listed` locked for the AI (#225), as an opened project has them. */
export function mockLockedForAi(
  listed: readonly ComponentEntry[] | undefined,
): Set<string> {
  return new Set(
    (listed ?? [])
      .filter((entry) => entry.aiAccess === "locked")
      .map((entry) => entry.id),
  );
}

/** `part` of a scene with the AI Access of its 3D Object, locked if among `lockedForAi`. */
export function withAiAccess<
  Part extends { entityId: string; aiAccess?: AiAccess },
>(part: Part, lockedForAi: ReadonlySet<string>): Part {
  return { ...part, aiAccess: aiAccessOf(part.entityId, lockedForAi) };
}

function aiAccessOf(id: string, lockedForAi: ReadonlySet<string>): AiAccess {
  return lockedForAi.has(id) ? "locked" : "free";
}

/**
 * The quantities of a slab in the mock (#318): the plan areas, the perimeter, the edge area
 * like the core's (each piece of the outline by its length times the thickness over the cosine
 * of its edge angle, an arc upright), the volume with its thickness and the one layer, without
 * a slope and without the leaning edges in the volume (the core computes those).
 */
export function mockSlabQuantities(slab: SceneSlab): Record<string, number> {
  const ring = (points: SceneSlab["outline"]) =>
    points.map(({ point, bulge }) => ({ point, bulge }));
  const gross = Math.abs(signedArea(ring(slab.outline)));
  const net =
    gross -
    (slab.cutouts ?? []).reduce(
      (sum, cutout) => sum + Math.abs(signedArea(ring(cutout))),
      0,
    );
  const perimeter = ringPerimeter(ring(slab.outline));
  const edgeArea = ringPieces(ring(slab.outline)).reduce((sum, piece, index) => {
    const { bulge, edgeAngle } = slab.outline[index];
    const cosine = bulge === 0 && edgeAngle != null ? Math.cos((edgeAngle * Math.PI) / 180) : 1;
    return sum + (pieceLength(piece) * slab.thickness) / cosine;
  }, 0);
  const volume = net * slab.thickness;
  return {
    count: 1,
    areaGross: gross,
    areaNet: net,
    area: net,
    perimeter,
    edgeArea,
    thickness: slab.thickness,
    volumeNet: volume,
    volume,
    layer1Area: net,
    layer1Volume: volume,
  };
}
