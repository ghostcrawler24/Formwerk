import {
  BufferGeometry,
  Color,
  DoubleSide,
  Group,
  LineBasicMaterial,
  LineSegments,
  Mesh,
  MeshBasicMaterial,
  Vector3,
} from "three";

import { hostsOfParts, withHostMarks } from "./MeshParts";
import type { MeshTable } from "./MeshTable";
import { edges } from "./PlanGeometry";
import type { ViewportMesh } from "./ViewportTypes";

/** What the state compared did to a component since the base of the Compare Mode (#386). */
export type ViewportCompareChange = "added" | "deleted" | "changed";

/** A component that differs from the base: its ID and what was done to it. */
export interface ViewportCompareMark {
  readonly entityId: string;
  readonly change: ViewportCompareChange;
}

/** The colours of the Compare Mode, CSS colours, e.g. `#0a64ff`. */
export interface ViewportCompareColours {
  /** What did not change: the whole plan but the marked components. */
  readonly unchanged: string;
  /** What was deleted, and the old state of what was changed, as the base has it. */
  readonly deleted: string;
  /** What was added, and the new state of what was changed. */
  readonly added: string;
  /** What was changed, drawn only in its new state unless old and new are overlaid (#394). */
  readonly changed: string;
}

/**
 * The Compare Mode of a floor plan (#386) as a view draws it: the plan in `colours` instead of
 * its pens, unchanged components in `unchanged`, added ones and the new state of changed ones
 * in `added`; what was deleted and the old state of what was changed come from the base,
 * `baseMeshes` and `baseOutlines`, drawn in `deleted` over the plan. Without
 * `changedAsOverlay` (#394) a changed component is drawn only in its new state, in `changed`.
 */
export interface ViewportComparison {
  readonly colours: ViewportCompareColours;
  /** Whether a changed component shows its old state over the new one (#394). */
  readonly changedAsOverlay: boolean;
  readonly marks: readonly ViewportCompareMark[];
  readonly baseMeshes: readonly ViewportMesh[];
  /** The outlines of the base, drawn instead of the edges of the meshes where there are some. */
  readonly baseOutlines: readonly {
    readonly entityId: string;
    readonly points: readonly (readonly [number, number])[];
  }[];
}

/**
 * The Compare Mode of the 3D view (#390): the model in `colours` instead of its Surfaces,
 * unchanged components in `unchanged`, added ones and the new state of changed ones in `added`;
 * what was deleted and the old state of what was changed come from the base, `baseMeshes`,
 * drawn translucent in `deleted` and never hit by a click. Without `changedAsOverlay` (#394)
 * a changed component is drawn only in its new state, in `changed`.
 */
export interface ViewportModelComparison {
  readonly colours: ViewportCompareColours;
  readonly changedAsOverlay: boolean;
  readonly marks: readonly ViewportCompareMark[];
  readonly baseMeshes: ViewportComparison["baseMeshes"];
}

/** What a view keeps of a comparison: how it colours, without what the base has. */
export type ComparisonColouring = Pick<
  ViewportModelComparison,
  "colours" | "changedAsOverlay" | "marks"
>;

/** The {@link ComparisonColouring} of `comparison`, a copy; `null` without one. */
export function comparisonColouring(
  comparison: ViewportModelComparison | null,
): ComparisonColouring | null {
  if (comparison === null) {
    return null;
  }
  const { colours, changedAsOverlay, marks } = comparison;
  return structuredClone({ colours, changedAsOverlay, marks });
}

/** What a view draws of a comparison, as plain data, for tests. */
export interface ViewportComparisonContent {
  /** The marks as last set, in their order. */
  readonly marks: readonly ViewportCompareMark[];
  /** The IDs of the components drawn from the base, each once, in the order drawn. */
  readonly fromBase: readonly string[];
  /** The colour they are drawn in. */
  readonly baseColour: string;
}

/** Draws over the scene, like the marks of a merge; never hit by a click or a highlight. */
const COMPARISON_ORDER = 2;

/** How opaque the fill of a deleted component is: pale, so the plan under it shows. */
const DELETED_OPACITY = 0.25;

/**
 * What the Compare Mode draws from its base in a view (#386), apart from the scene: the outlines
 * of what was deleted, filled pale, and of the old state of what was changed, in the colour of
 * deleted components. The fills and the edges of a mesh without outlines come from the
 * {@link MeshTable} of the view (#622). Nothing of it can be clicked, so a deleted component
 * cannot be selected or changed.
 */
export class ComparisonShapes {
  /** Add it to the scene of the view. */
  readonly group = new Group();
  readonly #meshes: MeshTable;
  /** The Mesh Keys of the meshes it draws from {@link #meshes}. */
  readonly #meshKeys = new Set<string>();
  /** The geometry of the outlines it draws, which is its own. */
  #outlines: BufferGeometry[] = [];
  #comparison: ComparisonColouring | null = null;
  #line: LineBasicMaterial | null = null;
  #fill: MeshBasicMaterial | null = null;

  /** With `meshes`, the geometry of the view. */
  constructor(meshes: MeshTable) {
    this.#meshes = meshes;
    this.group.renderOrder = COMPARISON_ORDER;
  }

  /** Draws `comparison` instead of the previous one; `null`: none. */
  set(comparison: ViewportComparison | null): void {
    this.clear();
    this.#comparison = comparisonColouring(comparison);
    if (comparison === null) {
      return;
    }
    const colour = new Color(comparison.colours.deleted);
    this.#line = new LineBasicMaterial({ color: colour, depthTest: false, transparent: true });
    this.#fill = new MeshBasicMaterial({
      color: colour,
      side: DoubleSide,
      transparent: true,
      opacity: DELETED_OPACITY,
      depthWrite: false,
    });
    // Only overlaid has a changed component its old state from the base (#394).
    const changes = new Map(
      withHostMarks(comparison.marks, hostsOfParts(comparison.baseMeshes), "changed")
        .filter(({ change }) => change !== "changed" || comparison.changedAsOverlay)
        .map((mark) => [mark.entityId, mark.change]),
    );
    const objectOf = (entityId: string): Group => {
      let object = this.group.children.find((child) => child.name === entityId);
      if (object === undefined) {
        object = new Group();
        object.name = entityId;
        this.group.add(object);
      }
      return object as Group;
    };
    const lineOf = (geometry: BufferGeometry) => {
      const segments = new LineSegments(geometry, this.#line!);
      segments.renderOrder = COMPARISON_ORDER;
      return segments;
    };
    const outlined = new Set(comparison.baseOutlines.map(({ entityId }) => entityId));
    for (const outline of comparison.baseOutlines) {
      if (changes.get(outline.entityId) === undefined) {
        continue;
      }
      const geometry = new BufferGeometry().setFromPoints(
        edges(outline.points).flatMap((segment) => segment.map(([x, y]) => new Vector3(x, y, 0))),
      );
      this.#outlines.push(geometry);
      objectOf(outline.entityId).add(lineOf(geometry));
    }
    for (const mesh of comparison.baseMeshes) {
      const change = changes.get(mesh.entityId);
      // Only what was deleted is filled; the old state of a changed one leaves its new one seen.
      const filled = change === "deleted";
      const edged = !outlined.has(mesh.entityId);
      if (change === undefined || (!filled && !edged)) {
        continue;
      }
      const built = this.#meshes.get(mesh);
      this.#meshKeys.add(mesh.meshKey);
      const object = objectOf(mesh.entityId);
      if (filled) {
        const fill = new Mesh(built.faces, this.#fill);
        fill.renderOrder = COMPARISON_ORDER;
        object.add(fill);
      }
      if (edged) {
        object.add(lineOf(built.edges));
      }
    }
    this.group.updateMatrixWorld();
  }

  /** What it draws, as plain data; `null` without a comparison. */
  content(): ViewportComparisonContent | null {
    const comparison = this.#comparison;
    return comparison === null
      ? null
      : {
          marks: comparison.marks.map((mark) => ({ ...mark })),
          fromBase: this.group.children.map((object) => object.name),
          baseColour: comparison.colours.deleted,
        };
  }

  /** The Mesh Keys of what it draws from the {@link MeshTable}, which must keep them. */
  get meshKeys(): ReadonlySet<string> {
    return this.#meshKeys;
  }

  /** Removes what it draws. */
  clear(): void {
    this.#outlines.forEach((geometry) => geometry.dispose());
    this.#outlines = [];
    this.#meshKeys.clear();
    this.group.clear();
    this.#line?.dispose();
    this.#fill?.dispose();
    this.#line = null;
    this.#fill = null;
  }

  /** Frees the resources of three.js. */
  dispose(): void {
    this.clear();
  }
}
