import { Color, type Material } from "three";

import type { ViewportCompareColours } from "./Comparison";
import {
  type ComponentOutline,
  type DrawnOutlines,
  outlinedComponents,
  type PlanOutlines,
} from "./PlanOutlines";
import type { ViewportMesh, ViewportPlanKey } from "./ViewportTypes";

/** What a state of a merge did to a component since the common state (#368). */
export type ViewportMarkChange = "created" | "updated" | "deleted";

/** A marked component: its ID, what its state did to it, and whether an answer confirmed it. */
export interface ViewportMark {
  readonly entityId: string;
  readonly change: ViewportMarkChange;
  readonly confirmed: boolean;
}

/** The marks of a state of a merge (#368), whatever the view draws them with. */
interface Marked {
  /** The diff palette of the working environment, that of the Compare Mode (#474). */
  readonly colours: ViewportCompareColours;
  readonly marks: readonly ViewportMark[];
}

/**
 * The marks of the floor plan of a merge (#368) as a view draws them: each marked component,
 * with the outlines it is drawn with. A deleted component is not in the scene; its outlines
 * come from the common state.
 */
export interface ViewportMarks extends Marked {
  readonly outlines: readonly ComponentOutline[];
  /** The Plan Keys (#624) of these components, which name the triangles of the outlines (#662). */
  readonly planKeys?: readonly ViewportPlanKey[] | null;
}

/** The marks of the 3D view of a merge (#379): each marked component with its meshes. */
export interface ViewportModelMarks extends Marked {
  readonly meshes: readonly ViewportMesh[];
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

/** How opaque the fill of a marked component is: pale, so the plan under it shows. */
const FILL_OPACITY = 0.35;

/**
 * The marks of the floor plan of a merge in a view (#368, ADR 0016), apart from its scene:
 * created, updated and deleted components each in its colour of the diff palette, deleted ones
 * dashed, each in that of unchanged once an answer confirmed it. The floor plan draws their
 * outlines, filled pale, a deleted one only dashed. Nothing of it can be clicked.
 */
export class MarkShapes {
  readonly #outlines: PlanOutlines;
  #marks: ViewportMark[] = [];

  /** Draws into `outlines`. */
  constructor(outlines: PlanOutlines) {
    this.#outlines = outlines;
  }

  /** Shows `marks` instead of the previous ones; `null`: none. */
  set(marks: ViewportMarks | null): void {
    this.#marks = marks === null ? [] : marks.marks.map((mark) => ({ ...mark }));
    this.#outlines.show(marks === null ? [] : markedOf(marks));
  }

  /** The marks as last set, in their order. */
  content(): ViewportDrawnMark[] {
    const lines = new Map(this.#outlines.components.map(({ entityId, line }) => [entityId, line]));
    return this.#marks.map((mark) => {
      const line = lines.get(mark.entityId);
      return {
        ...mark,
        colour: line === undefined ? null : `#${new Color(line.color).getHexString()}`,
        dashed: line?.dashed ?? false,
      };
    });
  }
}

/** The components `marks` draws. */
function markedOf({ colours, marks, outlines, planKeys }: ViewportMarks): DrawnOutlines[] {
  const palette = markColours(colours);
  const byId = new Map(marks.map((mark) => [mark.entityId, mark]));
  return outlinedComponents(outlines, planKeys).flatMap((component) => {
    const mark = byId.get(component.entityId);
    if (mark === undefined) {
      return [];
    }
    const color = palette[mark.confirmed ? "confirmed" : mark.change];
    const dashed = mark.change === "deleted";
    return [
      {
        ...component,
        line: { color, opacity: 1, dashed },
        fill: dashed ? null : { color, opacity: FILL_OPACITY },
      },
    ];
  });
}
