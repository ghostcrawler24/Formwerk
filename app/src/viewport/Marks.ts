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
  Mesh,
  MeshBasicMaterial,
  Uint32BufferAttribute,
  Vector3,
} from "three";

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

/** The colours of the marks, from the variables of the app. */
export interface MarkColours {
  readonly created: string;
  readonly updated: string;
  readonly deleted: string;
  readonly confirmed: string;
}

/**
 * The colours of the marks from the variables of the app at `host`: created `--ok` (green),
 * updated `--warning` (yellow), deleted `--danger` (red), confirmed `--dim` (grey); the floor
 * plan and the 3D view of a merge colour the same.
 */
export function markColours(host: Element): MarkColours {
  const style = getComputedStyle(host);
  const colour = (variable: string, fallback: string) =>
    style.getPropertyValue(variable).trim() || fallback;
  return {
    created: colour("--ok", "#34c759"),
    updated: colour("--warning", "#b7791f"),
    deleted: colour("--danger", "#ff3b30"),
    confirmed: colour("--dim", "#86868b"),
  };
}

/** Draws over the scene, never hit by a click or a highlight. */
const MARK_ORDER = 2;

/**
 * The marks of the floor plan of a merge in a view (#368, ADR 0016), apart from its scene:
 * created components green, updated ones yellow, deleted ones red and dashed, each grey once
 * an answer confirmed it. The floor plan draws their outlines, filled pale, a deleted one only
 * dashed; nothing of it can be clicked.
 */
export class MarkShapes {
  /** Add it to the scene of the view. */
  readonly group = new Group();
  #marks: ViewportMark[] = [];
  readonly #lines: Record<ViewportMarkChange | "confirmed", LineBasicMaterial>;
  readonly #dashed: Record<"deleted" | "confirmed", LineDashedMaterial>;
  readonly #fills: Record<"created" | "updated" | "confirmed", MeshBasicMaterial>;

  constructor(colours: MarkColours) {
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
    this.#lines = {
      created: line(colours.created),
      updated: line(colours.updated),
      deleted: line(colours.deleted),
      confirmed: line(colours.confirmed),
    };
    this.#dashed = { deleted: dashed(colours.deleted), confirmed: dashed(colours.confirmed) };
    this.#fills = {
      created: fill(colours.created),
      updated: fill(colours.updated),
      confirmed: fill(colours.confirmed),
    };
    this.group.renderOrder = MARK_ORDER;
  }

  /** Shows `marks` instead of the previous ones; `null`: none. */
  set(marks: ViewportMarks | null): void {
    this.clear();
    this.#marks = marks === null ? [] : marks.marks.map((mark) => ({ ...mark }));
    if (marks === null) {
      return;
    }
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
        ? this.#dashed[mark.confirmed ? "confirmed" : "deleted"]
        : this.#lines[mark.confirmed ? "confirmed" : mark.change];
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
      const shape = new Mesh(geometry, this.#fills[mark.confirmed ? "confirmed" : mark.change]);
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
  content(): ViewportMark[] {
    return this.#marks.map((mark) => ({ ...mark }));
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
    for (const material of [
      ...Object.values(this.#lines),
      ...Object.values(this.#dashed),
      ...Object.values(this.#fills),
    ]) {
      material.dispose();
    }
  }
}
