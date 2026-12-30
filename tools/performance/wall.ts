/**
 * The wall the measuring script moves (#616), chosen by a rule from the Project Records, so
 * that it is the same one in every fixture and neither an ID nor a path of `Test-8` stands in
 * the repository. Among the straight walls of the Erdgeschoss under a slab: one that butts with
 * both ends against the body of another wall (a partition), else any of them; of those the one
 * with the smallest ID, which a larger project of the generator has unchanged. It is moved by
 * {@link DISTANCE} at a right angle to its axis.
 */

import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

type Point = readonly [number, number];

interface Connection {
  readonly wallRef: string;
  readonly end: string;
}

export interface WallRecord {
  readonly id: string;
  readonly references: {
    readonly baseStorey: string;
    readonly connections?: { readonly start?: Connection[]; readonly end?: Connection[] };
  };
  readonly placement: { readonly axis: number[][]; readonly bulge?: number };
  readonly parameters: { readonly thickness?: number };
}

interface SlabRecord {
  readonly references: { readonly baseStorey: string };
  readonly placement: { readonly outline: readonly { readonly point: number[] }[] };
}

/** A window or door: its wall, and its centre along the axis and its width in metres. */
interface Opening {
  readonly hostRef: string;
  readonly centre: number;
  readonly width: number;
}

export interface ProjectRecords {
  readonly storeys: readonly { readonly id: string; readonly name: string }[];
  readonly walls: readonly WallRecord[];
  readonly slabs: readonly SlabRecord[];
  readonly openings: readonly Opening[];
}

export interface WallToMove {
  readonly id: string;
  /** Places on the wall to click it at, in metres, the best first. */
  readonly points: readonly Point[];
  /** The way, as typed into the fields „Länge“ and „Winkel“ (degrees from +x). */
  readonly distance: string;
  readonly angle: string;
}

/** Short enough that the moved wall meets nothing it did not meet before. */
const DISTANCE = "0.1";

/** How far a click stays from openings, ends, middle and joints, where the wall allows it. */
const CLEAR = 0.6;

export function wallToMove({ storeys, walls, slabs, openings }: ProjectRecords): WallToMove | null {
  const ground = storeys.find(({ name }) => name === "Erdgeschoss")?.id;
  const under = slabs.filter(({ references }) => references.baseStorey === ground);
  const candidates = walls.filter(
    ({ references, placement }) =>
      references.baseStorey === ground &&
      placement.axis.length === 2 &&
      !placement.bulge &&
      under.some((slab) => inside(middle(placement.axis), slab)),
  );
  const partitions = candidates.filter(({ references }) =>
    [references.connections?.start, references.connections?.end].every((entries) =>
      entries?.some(({ end }) => end === "body"),
    ),
  );
  const [wall] = [...(partitions.length > 0 ? partitions : candidates)].sort((a, b) =>
    a.id.localeCompare(b.id, "en", { numeric: true }),
  );
  if (wall === undefined) {
    return null;
  }
  const [start, end] = wall.placement.axis as [number[], number[]];
  const length = Math.hypot(end[0]! - start[0]!, end[1]! - start[1]!);
  const along: Point = [(end[0]! - start[0]!) / length, (end[1]! - start[1]!) / length];
  const degrees = (Math.atan2(along[1], along[0]) * 180) / Math.PI - 90;
  return {
    id: wall.id,
    points: clickPoints(
      wall,
      partnersOf(wall, walls),
      openings.filter(({ hostRef }) => hostRef === wall.id),
    ),
    distance: DISTANCE,
    angle: ((degrees + 360) % 360).toFixed(2),
  };
}

/** The walls connected to `wall`, from its side or from theirs. */
function partnersOf(wall: WallRecord, walls: readonly WallRecord[]): WallRecord[] {
  const refs = (record: WallRecord) =>
    [
      ...(record.references.connections?.start ?? []),
      ...(record.references.connections?.end ?? []),
    ].map(({ wallRef }) => wallRef);
  const own = refs(wall);
  return walls.filter((other) => own.includes(other.id) || refs(other).includes(wall.id));
}

/**
 * Up to three places along the axis of `wall`, the clearest first, each a third of the
 * thickness beside the axis to either side (the body may lie on one side only) and on it.
 */
function clickPoints(
  wall: WallRecord,
  partners: readonly WallRecord[],
  openings: readonly Opening[],
): Point[] {
  const [start, end] = wall.placement.axis as [number[], number[]];
  const length = Math.hypot(end[0]! - start[0]!, end[1]! - start[1]!);
  const [x, y] = [(end[0]! - start[0]!) / length, (end[1]! - start[1]!) / length];
  // Where along the axis the ends of the partners lie that touch it.
  const joints = partners.flatMap((partner) =>
    partner.placement.axis.flatMap((point) => {
      const at = (point[0]! - start[0]!) * x + (point[1]! - start[1]!) * y;
      const off = Math.abs((point[1]! - start[1]!) * x - (point[0]! - start[0]!) * y);
      return off < 0.5 && at > 0 && at < length ? [at] : [];
    }),
  );
  const clearance = (at: number) =>
    Math.min(
      ...[0, length / 2, length, ...joints].map((taken) => Math.abs(at - taken)),
      ...openings.map(({ centre, width }) => Math.abs(at - centre) - width / 2),
    );
  const samples = Array.from({ length: Math.floor(length / 0.05) + 1 }, (_, index) => index * 0.05)
    .map((at) => ({ at, clear: clearance(at) }))
    .sort((a, b) => b.clear - a.clear || a.at - b.at);
  const places: number[] = [];
  for (const { at, clear } of samples) {
    if (places.length === 0 || (clear >= CLEAR && places.every((place) => Math.abs(place - at) >= CLEAR))) {
      places.push(at);
    }
    if (places.length === 3) {
      break;
    }
  }
  const beside = (wall.parameters.thickness ?? 0.2) / 3;
  return places.flatMap((at) =>
    [beside, -beside, 0].map(
      (off): Point => [start[0]! + at * x - off * y, start[1]! + at * y + off * x],
    ),
  );
}

function middle([start, end]: number[][]): Point {
  return [(start![0]! + end![0]!) / 2, (start![1]! + end![1]!) / 2];
}

/** Whether `point` lies within the outline of `slab`, whose arcs count as straight. */
function inside([x, y]: Point, slab: SlabRecord): boolean {
  const { outline } = slab.placement;
  return outline.reduce((within, { point }, index) => {
    const [ax, ay] = point as [number, number];
    const [bx, by] = outline[(index + 1) % outline.length]!.point as [number, number];
    const crosses = ay > y !== by > y && x < ax + ((y - ay) / (by - ay)) * (bx - ax);
    return crosses ? !within : within;
  }, false);
}

/** What {@link wallToMove} needs of the project in `folder`. */
export function projectRecords(folder: string): ProjectRecords {
  const read = (file: string) => JSON.parse(readFileSync(file, "utf8"));
  const objects = path.join(folder, "objects");
  const walls: WallRecord[] = [];
  const slabs: SlabRecord[] = [];
  const openings: Opening[] = [];
  for (const entry of readdirSync(objects)) {
    const record = path.join(objects, entry, "object.json");
    if (!existsSync(record)) {
      continue;
    }
    const object = read(record);
    if (object.type === "slab") {
      slabs.push(object);
    } else if (object.type === "wall") {
      walls.push(object);
      for (const name of readdirSync(path.join(objects, entry))) {
        if (name === "object.json" || !name.endsWith(".json")) {
          continue;
        }
        const opening = read(path.join(objects, entry, name)).parameters?.opening;
        if (opening !== undefined) {
          openings.push({
            hostRef: object.id,
            centre: opening.centerDistanceAlongHost,
            width: opening.width,
          });
        }
      }
    }
  }
  return { storeys: read(path.join(folder, "storeys.json")).storeys, walls, slabs, openings };
}
