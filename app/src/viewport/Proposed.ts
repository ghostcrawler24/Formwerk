import {
  BufferGeometry,
  Color,
  DoubleSide,
  Group,
  LineBasicMaterial,
  LineDashedMaterial,
  LineSegments,
  Mesh,
  MeshBasicMaterial,
  Vector3,
} from "three";

import { componentsOf } from "./MeshOwners";
import { piecesOf } from "./MeshParts";
import type { MeshTable } from "./MeshTable";
import { edges } from "./PlanGeometry";
import type { ViewportMesh, ViewportMeshPart } from "./ViewportTypes";

/**
 * What the entries of an open AI Change Set do to a component (#223); `hidden`: it stays in the
 * project, but the floor plan no longer shows it (#596).
 */
export type ViewportProposed = "created" | "updated" | "deleted" | "hidden";

/**
 * The preview of an open AI Change Set (#223) as a view draws it: the components the
 * proposals create, change, delete or hide, as they would be (a deleted or hidden one as it
 * is), each wall and mesh with `proposed`, and so a promoted detail in a mesh (#646). A
 * `StoreyScene` or `AllStoreysScene` of the `preview` of `BackendClient` is one.
 */
export interface ViewportProposal {
  readonly meshes: readonly (Omit<ViewportMesh, "parts"> & {
    readonly proposed?: ViewportProposed | null;
    readonly parts?:
      | readonly (ViewportMeshPart & { readonly proposed?: ViewportProposed | null })[]
      | null;
  })[];
  /** The walls of a floor plan, which name the mark of each component first. */
  readonly walls?: readonly {
    readonly entityId: string;
    readonly proposed?: ViewportProposed | null;
  }[];
  /** The outlines of a floor plan, drawn instead of the meshes where there are some. */
  readonly outlines?: readonly {
    readonly entityId: string;
    readonly points: readonly (readonly [number, number])[];
  }[];
}

/** A proposed component in the content of a view: its ID and what the proposal does. */
export interface ViewportProposedComponent {
  readonly entityId: string;
  readonly proposed: ViewportProposed;
}

/** Draws over the scene, never hit by a click or a highlight. */
const PROPOSED_ORDER = 2;

/**
 * The preview of an open AI Change Set in a view (#223), apart from its scene: created and
 * changed components in the colour of the highlight, those about to be hidden dashed in it
 * (#596), deleted ones dashed and pale. The floor plan draws their outlines, the 3D view
 * their meshes with the model edges, from the {@link MeshTable} of the view (#622); nothing of
 * it can be clicked.
 */
export class ProposedShapes {
  /** Add it to the scene of the view. */
  readonly group = new Group();
  readonly #meshes: MeshTable;
  /** The Mesh Keys of the meshes it draws from {@link #meshes}. */
  readonly #meshKeys = new Set<string>();
  /** The geometry of the outlines and the promoted details it draws, which is its own. */
  #own: BufferGeometry[] = [];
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
      opacity: 0.7,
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
    const line = (proposed: ViewportProposed | undefined, geometry: BufferGeometry) => {
      const dashed = this.#dashedMaterial(proposed);
      const segments = new LineSegments(geometry, dashed ?? this.#lineMaterial);
      if (dashed !== null) {
        segments.computeLineDistances();
      }
      segments.renderOrder = PROPOSED_ORDER;
      return segments;
    };
    if (proposal.outlines !== undefined) {
      for (const outline of proposal.outlines) {
        if (!mark.has(outline.entityId)) {
          continue;
        }
        const geometry = new BufferGeometry().setFromPoints(
          edges(outline.points).flatMap((segment) =>
            segment.map(([x, y]) => new Vector3(x, y, 0)),
          ),
        );
        this.#own.push(geometry);
        objectOf(outline.entityId).add(line(mark.get(outline.entityId), geometry));
      }
    } else {
      for (const mesh of proposal.meshes) {
        const markOf = markIn(mesh, mark);
        if (!componentsOf(mesh).some((entityId) => markOf(entityId) !== null)) {
          continue;
        }
        this.#meshKeys.add(mesh.meshKey);
        const drawn = piecesOf(
          mesh,
          this.#meshes.get(mesh),
          (entityId) => markOf(entityId) !== null,
        );
        for (const { entityId, faces, edges: modelEdges, owned } of drawn) {
          if (owned) {
            this.#own.push(faces, modelEdges);
          }
          const proposed = markOf(entityId) ?? undefined;
          const object = objectOf(entityId);
          if (this.#dashedMaterial(proposed) === null) {
            const fill = new Mesh(faces, this.#fillMaterial);
            fill.renderOrder = PROPOSED_ORDER;
            object.add(fill);
          }
          object.add(line(proposed, modelEdges));
        }
      }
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
    this.#own.forEach((geometry) => geometry.dispose());
    this.#own = [];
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
 * What `mesh` draws each component in it as: without promoted details its component by `marks`,
 * those of the whole proposal. With some (#646) by the marks of the mesh itself, as the opening
 * may be there twice, as it would be and, for a detail taken back, as it is; a detail without a
 * mark of its own is drawn as its opening. `null`: not at all.
 */
function markIn(
  mesh: ViewportProposal["meshes"][number],
  marks: ReadonlyMap<string, ViewportProposed>,
): (entityId: string) => ViewportProposed | null {
  const parts = mesh.parts ?? [];
  if (parts.length === 0) {
    return (entityId) => marks.get(entityId) ?? null;
  }
  return (entityId) =>
    parts.find((part) => part.entityId === entityId)?.proposed ?? mesh.proposed ?? null;
}

/**
 * The components `proposal` marks, each once: first from its walls, then from its meshes, which
 * also hold a window, door or slab without a wall in the proposal (#433), and their promoted
 * details (#646).
 */
function proposedComponents(proposal: ViewportProposal | null): ViewportProposedComponent[] {
  const parts =
    proposal === null
      ? []
      : [
          ...(proposal.walls ?? []),
          ...proposal.meshes.flatMap((mesh) => [mesh, ...(mesh.parts ?? [])]),
        ];
  const components: ViewportProposedComponent[] = [];
  for (const part of parts) {
    if (part.proposed != null && !components.some((other) => other.entityId === part.entityId)) {
      components.push({ entityId: part.entityId, proposed: part.proposed });
    }
  }
  return components;
}
