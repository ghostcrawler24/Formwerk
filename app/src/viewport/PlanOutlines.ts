import { Box3, type Group, Vector3 } from "three";

import { edges, type PlanCoordinates } from "./PlanGeometry";
import {
  BACKGROUND_LAYOUT,
  type Block,
  LINE_LAYOUT,
  middleOf,
  type OutlineMaterials,
  type PlanBackground,
  type PlanLine,
  type PlanOrigin,
  StoreyBuffer,
  trianglesFrom,
} from "./plan2d";
import type { ViewportOptions, ViewportPlanKey } from "./ViewportTypes";

/** A closed outline of a component, as a scene of the backend has it. */
export interface ComponentOutline {
  readonly entityId: string;
  readonly points: readonly PlanCoordinates[];
}

/** A component with all outlines it has in its floor plan, in their order. */
export interface OutlinedComponent {
  /** Names it among all that is drawn together. */
  readonly id: string;
  readonly entityId: string;
  readonly outlines: readonly (readonly PlanCoordinates[])[];
  /** The same key is the same outlines; without one they are written anew every time. */
  readonly key: string | undefined;
  readonly geometryKey: string | null;
}

/** How a component is drawn by its outlines. */
export interface DrawnOutlines extends OutlinedComponent {
  /** Its lines, all 1 px wide, dashed or solid. */
  readonly line: { readonly color: string; readonly opacity: number; readonly dashed: boolean };
  /** Its fill; `null`: none. */
  readonly fill: { readonly color: string; readonly opacity: number } | null;
}

/** The components `outlines` belong to, in the order in which they first name them. */
export function outlinedComponents(
  outlines: readonly ComponentOutline[],
  planKeys: readonly ViewportPlanKey[] | null | undefined,
): OutlinedComponent[] {
  const keys = new Map((planKeys ?? []).map((entry) => [entry.entityId, entry]));
  const byId = new Map<string, (readonly PlanCoordinates[])[]>();
  for (const { entityId, points } of outlines) {
    const known = byId.get(entityId);
    if (known === undefined) {
      byId.set(entityId, [points]);
    } else {
      known.push(points);
    }
  }
  return [...byId].map(([entityId, rings]) => {
    const { planKey, geometryKey = null } = keys.get(entityId) ?? {};
    return {
      id: entityId,
      entityId,
      outlines: rings,
      key: geometryKey ?? planKey,
      geometryKey,
    };
  });
}

/** A component with its ranges in the buffers. */
interface Shown {
  readonly component: DrawnOutlines;
  readonly lines: Block<PlanLine>;
  readonly fills: Block<PlanBackground> | null;
}

/**
 * What a source beside the scene draws of the floor plan (#664, ADR 0024), e.g. the underlay, the
 * marks of a merge or the base of a comparison: components by their outlines, all lines in one
 * buffer, all fills in another, so at most two draw calls. The fills are the triangles of the
 * backend, which leave the cut-outs of a slab open. A component keeps its ranges as long as its key
 * stays the same; another colour writes only its look. Switched off, the source keeps what it showed
 * last, so the same is back at once. Nothing of it can be hit.
 */
export class PlanOutlines {
  /** Add it to the scene of the view. */
  readonly group: Group;
  readonly #origin: PlanOrigin;
  readonly #materials: OutlineMaterials;
  readonly #planGeometryOf: NonNullable<ViewportOptions["planGeometryOf"]>;
  readonly #lines: StoreyBuffer<PlanLine, keyof typeof LINE_LAYOUT.geometry>;
  readonly #fills: StoreyBuffer<PlanBackground, keyof typeof BACKGROUND_LAYOUT.geometry>;
  /** What it shows, or, while its group is hidden, showed last. */
  #shown = new Map<string, Shown>();

  /**
   * Draws at the render order `order`, over everything of the scene and its highlight with
   * `overScene`, with what the plan of the view shares.
   */
  constructor(
    { name, order, overScene = false }: {
      readonly name: string;
      readonly order: number;
      readonly overScene?: boolean;
    },
    { origin, materials, planGeometryOf }: {
      readonly origin: PlanOrigin;
      readonly materials: OutlineMaterials;
      readonly planGeometryOf: ViewportOptions["planGeometryOf"];
    },
  ) {
    const layer = origin.layer(name);
    this.group = layer.group;
    this.group.renderOrder = overScene ? order : 0;
    this.#origin = origin;
    this.#materials = materials;
    this.#planGeometryOf = planGeometryOf ?? (() => undefined);
    this.#fills = new StoreyBuffer(BACKGROUND_LAYOUT, layer, {
      drawn: { name: "fills", role: "fill", material: materials.fills, order },
    });
    this.#lines = new StoreyBuffer(LINE_LAYOUT, layer, {
      drawn: { name: "lines", role: "line", material: materials.lines, order },
    });
    // What is hidden follows once it is shown again.
    origin.onMove(() => this.group.visible && this.#draw());
  }

  /** The components drawn, in their order. */
  get components(): readonly DrawnOutlines[] {
    return this.group.visible ? [...this.#shown.values()].map(({ component }) => component) : [];
  }

  /** The box around the components with the entity IDs `entityIds`. */
  boxOf(entityIds: ReadonlySet<string>): Box3 {
    const box = new Box3();
    const corner = new Vector3();
    for (const { entityId, outlines } of this.components) {
      if (entityIds.has(entityId)) {
        outlines.flat().forEach(([x, y]) => box.expandByPoint(corner.set(x, y, 0)));
      }
    }
    return box;
  }

  /**
   * Draws `components`, one over the other in their order, instead of those before; none: draws
   * nothing, but keeps the buffers for when the same ones come back.
   */
  show(components: readonly DrawnOutlines[]): void {
    this.group.visible = components.length > 0;
    if (!this.group.visible) {
      return;
    }
    const before = this.#shown;
    this.#shown = new Map(
      components.map((component) => [component.id, this.#update(component, before.get(component.id))]),
    );
    this.#origin.followWithoutScene(middleOf(components.flatMap(({ outlines }) => outlines)));
    this.#draw();
  }

  /** Draws nothing and frees the buffers. */
  clear(): void {
    this.group.visible = false;
    this.#shown.clear();
    this.#draw();
  }

  /** The ranges of `component`: those of `before`, the one with its ID, if they are the same. */
  #update(component: DrawnOutlines, before: Shown | undefined): Shown {
    const { outlines, key, geometryKey, line, fill } = component;
    const same = key !== undefined && before?.component.key === key ? before : undefined;
    const lineLook = {
      color: line.color,
      opacity: line.opacity,
      // Thinner than any pixel: the shader draws it 1 px wide.
      penWidth: 0,
      row: this.#materials.rowOf(line.dashed),
    };
    const fillLook = fill === null ? null : { ...fill, penWidth: 0, row: 0 };
    const lines = same?.lines ?? {
      items: outlines.map((points) => ({ pieces: edges(points), look: lineLook })),
    };
    if (same !== undefined && !sameLook(same.component.line, line)) {
      lines.items.forEach((item) => (item.look = lineLook));
      this.#lines.paint(lines);
    }
    if (fillLook === null) {
      return { component, lines, fills: null };
    }
    let fills = same?.fills ?? null;
    if (fills === null) {
      const triangles = trianglesFrom(
        geometryKey === null ? undefined : this.#planGeometryOf(geometryKey),
      );
      fills = {
        items: outlines.map((points, index) => ({
          triangles: triangles("areas", index, points),
          look: fillLook,
        })),
      };
    } else if (!sameLook(same!.component.fill, fill)) {
      fills.items.forEach((item) => (item.look = fillLook));
      this.#fills.paint(fills);
    }
    return { component, lines, fills };
  }

  #draw(): void {
    const shown = [...this.#shown.values()];
    showAll(
      this.#lines,
      shown.map(({ lines }) => lines),
    );
    showAll(
      this.#fills,
      shown.flatMap(({ fills }) => (fills === null ? [] : [fills])),
    );
  }
}

/** Shows all items of `blocks` in `buffer` in their order; without any the buffer goes. */
function showAll<Item extends PlanLine | PlanBackground, Name extends string>(
  buffer: StoreyBuffer<Item, Name>,
  blocks: readonly Block<Item>[],
): void {
  if (blocks.length === 0) {
    buffer.clear();
    return;
  }
  buffer.show(
    blocks,
    blocks.flatMap((block) => block.items.map((_, item) => ({ block, item }))),
  );
}

type SimpleLook = { readonly color: string; readonly opacity: number; readonly dashed?: boolean };

const sameLook = (one: SimpleLook | null, other: SimpleLook | null): boolean =>
  one?.color === other?.color && one?.opacity === other?.opacity && one?.dashed === other?.dashed;
