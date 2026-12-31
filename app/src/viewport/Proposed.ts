import {
  type BufferGeometry,
  Color,
  DoubleSide,
  Group,
  LineBasicMaterial,
  LineDashedMaterial,
  LineSegments,
  Mesh,
  MeshBasicMaterial,
} from "three";

import type { MeshTable } from "./MeshTable";
import {
  type ComponentOutline,
  type DrawnOutlines,
  outlinedComponents,
  type PlanOutlines,
} from "./PlanOutlines";
import type { ViewportMesh, ViewportPlanKey } from "./ViewportTypes";

/**
 * What the entries of an open AI Change Set do to a component (#223); `hidden`: it stays in the
 * project, but the floor plan no longer shows it (#596).
 */
export type ViewportProposed = "created" | "updated" | "deleted" | "hidden";

/**
 * The preview of an open AI Change Set (#223) as a view draws it: the components the
 * proposals create, change, delete or hide, as they would be (a deleted or hidden one as it
 * is), each wall and mesh with `proposed`. A `StoreyScene` or `AllStoreysScene` of the
 * `preview` of `BackendClient` is one.
 */
export interface ViewportProposal {
  readonly meshes: readonly (ViewportMesh & { readonly proposed?: ViewportProposed | null })[];
  /** The walls of a floor plan, which name the mark of each component first. */
  readonly walls?: readonly {
    readonly entityId: string;
    readonly proposed?: ViewportProposed | null;
  }[];
}

/** The preview of an open AI Change Set as a floor plan draws it: by the outlines of a Storey. */
export interface ViewportPlanProposal extends ViewportProposal {
  readonly outlines: readonly ComponentOutline[];
  /** The Plan Keys (#624) of these components. */
  readonly planKeys?: readonly ViewportPlanKey[] | null;
}

/** A proposed component in the content of a view: its ID and what the proposal does. */
export interface ViewportProposedComponent {
  readonly entityId: string;
  readonly proposed: ViewportProposed;
}

/** Draws over the scene, never hit by a click or a highlight. */
const PROPOSED_ORDER = 2;

/** How opaque the lines of a component are that is to be deleted. */
const DELETED_OPACITY = 0.7;

/**
 * The preview of an open AI Change Set in the floor plan (#223), apart from its scene: the
 * outlines of created and changed components in the colour of the highlight, of those about to be
 * hidden dashed in it (#596), of deleted ones dashed and pale; nothing of it can be clicked.
 */
export class ProposedOutlines {
  readonly #outlines: PlanOutlines;
  readonly #accent: string;
  readonly #dim: string;
  #components: ViewportProposedComponent[] = [];

  /** Draws into `outlines`, with `accent`, the colour of the highlight, and `dim` for deleted ones. */
  constructor(outlines: PlanOutlines, accent: string, dim: string) {
    this.#outlines = outlines;
    this.#accent = accent;
    this.#dim = dim;
  }

  /** Shows `proposal` instead of the previous one; `null`: none. */
  set(proposal: ViewportPlanProposal | null): void {
    this.#components = proposedComponents(proposal);
    this.#outlines.show(proposal === null ? [] : this.#drawnOf(proposal));
  }

  /** The proposed components as last set, each once, in the order of the proposal. */
  content(): ViewportProposedComponent[] {
    return this.#components.map((part) => ({ ...part }));
  }

  #drawnOf({ outlines, planKeys }: ViewportPlanProposal): DrawnOutlines[] {
    const proposed = new Map(this.#components.map((part) => [part.entityId, part.proposed]));
    return outlinedComponents(outlines, planKeys)
      .filter(({ entityId }) => proposed.has(entityId))
      .map((component) => {
        const mark = proposed.get(component.entityId);
        return {
          ...component,
          line:
            mark === "deleted"
              ? { color: this.#dim, opacity: DELETED_OPACITY, dashed: true }
              : { color: this.#accent, opacity: 1, dashed: mark === "hidden" },
          fill: null,
        };
      });
  }
}

/**
 * The preview of an open AI Change Set in the 3D view (#223), apart from its scene: the meshes of
 * created and changed components with their model edges in the colour of the highlight, the edges
 * of those about to be hidden dashed in it (#596), of deleted ones dashed and pale, from the
 * {@link MeshTable} of the view (#622); nothing of it can be clicked.
 */
export class ProposedShapes {
  /** Add it to the scene of the view. */
  readonly group = new Group();
  readonly #meshes: MeshTable;
  /** The Mesh Keys of the meshes it draws from {@link #meshes}. */
  readonly #meshKeys = new Set<string>();
  #components: ViewportProposedComponent[] = [];
  readonly #lineMaterial: LineBasicMaterial;
  readonly #deletedMaterial: LineDashedMaterial;
  readonly #hiddenMaterial: LineDashedMaterial;
  readonly #fillMaterial: MeshBasicMaterial;

  /**
   * With `meshes`, the geometry of the view, `accent`, the colour of the highlight, and `dim` for
   * deleted components.
   */
  constructor(meshes: MeshTable, accent: string, dim: string) {
    this.#meshes = meshes;
    this.#lineMaterial = new LineBasicMaterial({
      color: new Color(accent),
      depthTest: false,
      transparent: true,
    });
    this.#deletedMaterial = new LineDashedMaterial({
      color: new Color(dim),
      dashSize: 0.15,
      gapSize: 0.1,
      transparent: true,
      opacity: DELETED_OPACITY,
      depthTest: false,
    });
    this.#hiddenMaterial = new LineDashedMaterial({
      color: new Color(accent),
      dashSize: 0.15,
      gapSize: 0.1,
      transparent: true,
      depthTest: false,
    });
    this.#fillMaterial = new MeshBasicMaterial({
      color: new Color(accent),
      side: DoubleSide,
      transparent: true,
      opacity: 0.35,
      depthWrite: false,
    });
    this.group.renderOrder = PROPOSED_ORDER;
  }

  /** Shows `proposal` instead of the previous one; `null`: none. */
  set(proposal: ViewportProposal | null): void {
    this.clear();
    this.#components = proposedComponents(proposal);
    if (proposal === null) {
      return;
    }
    const mark = new Map(this.#components.map((part) => [part.entityId, part.proposed]));
    const objectOf = (entityId: string): Group => {
      let object = this.group.children.find((child) => child.name === entityId);
      if (object === undefined) {
        object = new Group();
        object.name = entityId;
        this.group.add(object);
      }
      return object as Group;
    };
    const line = (entityId: string, geometry: BufferGeometry) => {
      const dashed = this.#dashedMaterial(mark.get(entityId));
      const segments = new LineSegments(geometry, dashed ?? this.#lineMaterial);
      if (dashed !== null) {
        segments.computeLineDistances();
      }
      segments.renderOrder = PROPOSED_ORDER;
      return segments;
    };
    for (const mesh of proposal.meshes) {
      if (!mark.has(mesh.entityId)) {
        continue;
      }
      const built = this.#meshes.get(mesh);
      this.#meshKeys.add(mesh.meshKey);
      const object = objectOf(mesh.entityId);
      if (this.#dashedMaterial(mark.get(mesh.entityId)) === null) {
        const fill = new Mesh(built.faces, this.#fillMaterial);
        fill.renderOrder = PROPOSED_ORDER;
        object.add(fill);
      }
      object.add(line(mesh.entityId, built.edges));
    }
    this.group.updateMatrixWorld();
  }

  /** The line of a component that goes from the view; `null` for one that stays in it. */
  #dashedMaterial(mark: ViewportProposed | undefined): LineDashedMaterial | null {
    switch (mark) {
      case "deleted":
        return this.#deletedMaterial;
      case "hidden":
        return this.#hiddenMaterial;
      default:
        return null;
    }
  }

  /** The proposed components as last set, each once, in the order of the proposal. */
  content(): ViewportProposedComponent[] {
    return this.#components.map((part) => ({ ...part }));
  }

  /** The Mesh Keys of what it draws from the {@link MeshTable}, which must keep them. */
  get meshKeys(): ReadonlySet<string> {
    return this.#meshKeys;
  }

  /** Removes what it draws. */
  clear(): void {
    this.#meshKeys.clear();
    this.group.clear();
  }

  /** Frees the resources of three.js. */
  dispose(): void {
    this.clear();
    this.#lineMaterial.dispose();
    this.#deletedMaterial.dispose();
    this.#hiddenMaterial.dispose();
    this.#fillMaterial.dispose();
  }
}

/**
 * The components `proposal` marks, each once: first from its walls, then from its meshes, which
 * also hold a window, door or slab without a wall in the proposal (#433).
 */
function proposedComponents(proposal: ViewportProposal | null): ViewportProposedComponent[] {
  const parts = proposal === null ? [] : [...(proposal.walls ?? []), ...proposal.meshes];
  const components: ViewportProposedComponent[] = [];
  for (const part of parts) {
    if (part.proposed != null && !components.some((other) => other.entityId === part.entityId)) {
      components.push({ entityId: part.entityId, proposed: part.proposed });
    }
  }
  return components;
}
