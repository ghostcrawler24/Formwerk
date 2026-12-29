import {
  BufferGeometry,
  Color,
  DoubleSide,
  EdgesGeometry,
  Float32BufferAttribute,
  Group,
  LineBasicMaterial,
  LineDashedMaterial,
  LineSegments,
  type Material,
  Mesh,
  MeshBasicMaterial,
  Uint32BufferAttribute,
  Vector3,
} from "three";

import type { ViewportCompareColours } from "./Comparison";
import { edges } from "./PlanGeometry";

/** What a state of a merge did to a component since the common state (#368). */
export type ViewportMarkChange = "created" | "updated" | "deleted";

/** A marked component: its ID, what its state did to it, and whether an answer confirmed it. */
export interface ViewportMark {
  readonly entityId: string;
  readonly change: ViewportMarkChange;
  readonly confirmed: boolean;
}

/**
 * The marks of the floor plan of a merge (#368) as a view draws them: each marked component,
 * with the meshes and, where there are some, the outlines it is drawn with. A deleted
 * component is not in the scene; its meshes and outlines come from the common state.
 */
export interface ViewportMarks {
  /** The diff palette of the working environment, that of the Compare Mode (#474). */
  readonly colours: ViewportCompareColours;
  readonly marks: readonly ViewportMark[];
  readonly meshes: readonly {
    readonly entityId: string;
    readonly positions: readonly number[];
    readonly normals: readonly number[];
    readonly indices: readonly number[];
  }[];
  /** The outlines of a floor plan, drawn instead of the meshes where there are some. */
  readonly outlines?: readonly {
    readonly entityId: string;
    readonly points: readonly (readonly [number, number])[];
  }[];
}

/** A mark as a view draws it, as plain data, for tests. */
export interface ViewportDrawnMark extends ViewportMark {
  /** The colour it is drawn in, `#rrggbb`; `null` while the view draws nothing of it. */
  readonly colour: string | null;
  /** Whether it is drawn dashed, as a deleted component in a floor plan. */
  readonly dashed: boolean;
}

/** The colours of the marks. */
export interface MarkColours {
  readonly created: string;
  readonly updated: string;
  readonly deleted: string;
  readonly confirmed: string;
}

/**
 * The colours of the marks from the diff palette `palette`, so a merge and the Compare Mode
 * colour the same (#474): created as added, updated as changed, deleted as deleted, confirmed
 * as unchanged; the floor plan and the 3D view of a merge colour the same.
 */
export function markColours(palette: ViewportCompareColours): MarkColours {
  return {
    created: palette.added,
    updated: palette.changed,
    deleted: palette.deleted,
    confirmed: palette.unchanged,
  };
}

/** Materials by what they are for, e.g. the lines of the marks by their change. */
type MaterialGroups = Readonly<Record<string, Readonly<Record<string, Material>>>>;

/**
 * The materials a view draws marks in, those of a merge or of the Compare Mode: `build` makes
 * them for colours, and new colours or none free the ones before.
 */
export class MarkMaterials<Colours, Groups extends MaterialGroups> {
  readonly #build: (colours: Colours) => Groups;
  #groups: Groups | null = null;

  constructor(build: (colours: Colours) => Groups) {
    this.#build = build;
  }

  /** The materials in the colours last set; `null` without. */
  get groups(): Groups | null {
    return this.#groups;
  }

  /** Makes the materials in `colours` instead of the ones before, which it frees. */
  set(colours: Colours): Groups {
    this.dispose();
    this.#groups = this.#build(colours);
    return this.#groups;
  }

  /** Frees the materials. */
  dispose(): void {
    for (const group of Object.values(this.#groups ?? {})) {
      for (const material of Object.values(group)) {
        material.dispose();
      }
    }
    this.#groups = null;
  }
}

/** The materials of the marks of a floor plan in `colours`. */
function materialsOf(colours: MarkColours) {
  const line = (colour: string) =>
    new LineBasicMaterial({ color: new Color(colour), depthTest: false, transparent: true });
  const dashed = (colour: string) =>
    new LineDashedMaterial({
      color: new Color(colour),
      dashSize: 0.15,
      gapSize: 0.1,
      transparent: true,
      depthTest: false,
    });
  const fill = (colour: string) =>
    new MeshBasicMaterial({
      color: new Color(colour),
      side: DoubleSide,
      transparent: true,
      opacity: 0.35,
      depthWrite: false,
    });
  return {
    lines: {
      created: line(colours.created),
      updated: line(colours.updated),
      deleted: line(colours.deleted),
      confirmed: line(colours.confirmed),
    },
    dashed: { deleted: dashed(colours.deleted), confirmed: dashed(colours.confirmed) },
    fills: {
      created: fill(colours.created),
      updated: fill(colours.updated),
      confirmed: fill(colours.confirmed),
    },
  };
}

/** Draws over the scene, never hit by a click or a highlight. */
const MARK_ORDER = 2;

/**
 * The marks of the floor plan of a merge in a view (#368, ADR 0016), apart from its scene:
 * created, updated and deleted components each in its colour of the diff palette, deleted ones
 * dashed, each in that of unchanged once an answer confirmed it. The floor plan draws their outlines, filled pale, a deleted one only
 * dashed; nothing of it can be clicked.
 */
export class MarkShapes {
  /** Add it to the scene of the view. */
  readonly group = new Group();
  #marks: ViewportMark[] = [];
  /** The materials in the colours of the marks shown; none without marks. */
  readonly #materials = new MarkMaterials(materialsOf);

  constructor() {
    this.group.renderOrder = MARK_ORDER;
  }

  /** Shows `marks` instead of the previous ones; `null`: none. */
  set(marks: ViewportMarks | null): void {
    this.clear();
    this.#materials.dispose();
    this.#marks = marks === null ? [] : marks.marks.map((mark) => ({ ...mark }));
    if (marks === null) {
      return;
    }
    const materials = this.#materials.set(markColours(marks.colours));
    const byId = new Map(this.#marks.map((mark) => [mark.entityId, mark]));
    const objectOf = (entityId: string): Group => {
      let object = this.group.children.find((child) => child.name === entityId);
      if (object === undefined) {
        object = new Group();
        object.name = entityId;
        this.group.add(object);
      }
      return object as Group;
    };
    const lineOf = (mark: ViewportMark, geometry: BufferGeometry) => {
      const deleted = mark.change === "deleted";
      const material = deleted
        ? materials.dashed[mark.confirmed ? "confirmed" : "deleted"]
        : materials.lines[mark.confirmed ? "confirmed" : mark.change];
      const segments = new LineSegments(geometry, material);
      if (deleted) {
        segments.computeLineDistances();
      }
      segments.renderOrder = MARK_ORDER;
      return segments;
    };
    const fillOf = (mark: ViewportMark, geometry: BufferGeometry) => {
      if (mark.change === "deleted") {
        return null;
      }
      const shape = new Mesh(geometry, materials.fills[mark.confirmed ? "confirmed" : mark.change]);
      shape.renderOrder = MARK_ORDER;
      return shape;
    };
    const outlined = new Set((marks.outlines ?? []).map(({ entityId }) => entityId));
    for (const outline of marks.outlines ?? []) {
      const mark = byId.get(outline.entityId);
      if (mark === undefined) {
        continue;
      }
      const geometry = new BufferGeometry().setFromPoints(
        edges(outline.points).flatMap((segment) => segment.map(([x, y]) => new Vector3(x, y, 0))),
      );
      objectOf(mark.entityId).add(lineOf(mark, geometry));
    }
    for (const mesh of marks.meshes) {
      const mark = byId.get(mesh.entityId);
      if (mark === undefined) {
        continue;
      }
      const geometry = new BufferGeometry();
      geometry.setAttribute("position", new Float32BufferAttribute(mesh.positions, 3));
      geometry.setAttribute("normal", new Float32BufferAttribute(mesh.normals, 3));
      geometry.setIndex(new Uint32BufferAttribute(mesh.indices, 1));
      const object = objectOf(mark.entityId);
      const fill = fillOf(mark, geometry);
      if (fill !== null) {
        object.add(fill);
      }
      // A component with outlines is drawn by them; the others by the edges of their meshes.
      if (!outlined.has(mark.entityId)) {
        object.add(lineOf(mark, new EdgesGeometry(geometry)));
      }
    }
    this.group.updateMatrixWorld();
  }

  /** The marks as last set, in their order. */
  content(): ViewportDrawnMark[] {
    return this.#marks.map((mark) => {
      const part = this.group.children.find((object) => object.name === mark.entityId)
        ?.children[0] as Mesh | LineSegments | undefined;
      const material = part?.material as LineBasicMaterial | MeshBasicMaterial | undefined;
      return {
        ...mark,
        colour: material === undefined ? null : `#${material.color.getHexString()}`,
        dashed: material instanceof LineDashedMaterial,
      };
    });
  }

  /** Removes what it draws. */
  clear(): void {
    for (const object of this.group.children) {
      for (const part of object.children) {
        if (part instanceof Mesh || part instanceof LineSegments) {
          part.geometry.dispose();
        }
      }
    }
    this.group.clear();
  }

  /** Frees the resources of three.js. */
  dispose(): void {
    this.clear();
    this.#materials.dispose();
  }
}
