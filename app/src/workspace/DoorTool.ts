import { useState } from "react";

import type { OpeningAnchor, SceneWall, WallSide } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { alongAndAcross, facesAcrossAxis, pointBeside } from "../plan/WallPlan";
import type { PreviewShape, ViewportPointer } from "../viewport";
import { useOpeningTool, type OpeningPlace, type OpeningToolDescription } from "./OpeningTool";
import { sessionSetting } from "./SessionSettings";
import { toolMethod, type MethodOption } from "./ToolMethod";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";

/** The anchor point of the door tool, for every tab and the session; not stored. */
export const DOOR_ANCHOR = sessionSetting<OpeningAnchor>("center");

/** The one method of the door tool, so its infobox has the field „Methode“ like every other. */
const DOOR_METHODS: readonly MethodOption<"door">[] = [{ value: "door", label: "Tür", icon: "door" }];

/** What the tool tells over no wall. */
export const DOOR_ONLY_IN_A_WALL = "Tür nur in eine Wand setzen";

/** What the tool shares with the tool *Fenster*, see `useOpeningTool`. */
const DOOR: OpeningToolDescription = {
  tool: "door",
  label: "Tür",
  subject: "die Tür",
  title: "Startwerte neuer Türen",
  onlyInAWall: DOOR_ONLY_IN_A_WALL,
  anchor: DOOR_ANCHOR,
  bottomKey: "thresholdHeight",
  standard: {
    width: 1,
    height: 2.1,
    thresholdHeight: 0,
    installationGap: 0.01,
    "doorFrame.width": 0.05,
    "doorFrame.depth": 0.1,
    overlap: 0.05,
    activeLeafShare: 0.5,
  },
  byClick: ["hingeSide", "swingSide", "slideTo"],
};

/** The hinge side and the swing side of a door, the quadrant of the second click. */
interface Quadrant {
  readonly hinge: WallSide;
  readonly swing: WallSide;
}

/**
 * The direction of rotation after DIN of a door with `quadrant`, seen from its swing side, as
 * the kernel computes it: DIN links where its hinge side and its swing side differ.
 */
export function dinText({ hinge, swing }: Quadrant): string {
  return hinge === swing ? "DIN rechts" : "DIN links";
}

/**
 * The tool *Tür* of the Tool Registry (#335), set like the window (`WindowTool.ts`): over a
 * wall of the Storey the preview shows the door in the wall at the pointer, its anchor point
 * (Infobox „Ankerpunkt“) at the pointer, the Live-Anzeige and the tracker the distance of that
 * point from the start of the wall, which can be typed too. The centre snaps like the window's
 * (`OpeningSnap.ts`, #340): to the middle of the wall, the same gap, the edge of a neighbour
 * and the line of its edge; the tracker then shows the gap to that neighbour, and a distance
 * typed is that gap. The first click sets the place;
 * then the quadrant under the pointer, left or right of the middle of the door and on one
 * side of the wall, gives the hinge side (the edge on that side) and the swing side (that
 * side of the wall): the preview shows the leaf opened into it with its swing arc, of a double door
 * both, the hint
 * the direction of rotation after DIN. The second click sets it, „Tür anlegen“
 * (`createDoor`) with the Werkzeug-Voreinstellungen of the door (`toolPresets("door")`,
 * loaded whenever it is switched on), whose values the Infobox shows and changes (#556).
 * Over no wall it sets nothing and the hint says „Tür nur
 * in eine Wand setzen“; over another opening of the wall it sets nothing and names it.
 * Escape takes back the place, then switches the tool off. Its key D is also that of the
 * Segmentart „Bogen: drei Punkte“, whose palette comes first while it is open.
 */
export const DOOR_TOOL = {
  id: "door",
  action: { id: "door-tool", label: "Tür", title: "Tür (D)", icon: "door" },
  shortcut: "D",
  draws: {
    kind: "door",
    page: "fenster-tuer.md",
    named: "Die Tür",
    hidesInfoboxOf: ["window", "door"],
    settingsExtra: "protrusions",
  },
  use: useDoorInstance,
} as const satisfies ToolDescription;

function useDoorInstance(context: ToolContext): ToolInstance {
  const { handleChange, selection, active } = context;
  const backend = useBackend();
  const opening = useOpeningTool(DOOR, context);
  const { toolPresets, width, value, length, placed, centreOf, release } = opening;
  // The quadrant under the pointer since the first click.
  const [quadrant, setQuadrant] = useState<Quadrant>({ hinge: "left", swing: "left" });
  // A sliding door (#442) shows where its leaf runs to instead of a swing symbol.
  const sliding = value("doorKind") === "sliding";

  /** „Tür anlegen“ at `place` in the quadrant `at`. */
  const create = async (place: OpeningPlace, at: Quadrant) => {
    handleChange(
      await backend.createDoor({
        hostRef: place.wall.entityId,
        distance: place.distance,
        anchor: opening.anchor,
        hingeSide: at.hinge,
        swingSide: at.swing,
        parameters: await opening.parameters(),
      }),
    );
  };

  /** The quadrant of `pointer` round the door placed at `at`. */
  const quadrantAt = (at: OpeningPlace, pointer: ViewportPointer): Quadrant => {
    const { along, across } = alongAndAcross(at.wall, pointer.point);
    return {
      hinge: along < centreOf(at) ? "left" : "right",
      swing: across >= 0 ? "left" : "right",
    };
  };

  const onPointer = (pointer: ViewportPointer) => {
    const at = placed ?? opening.onPointer(pointer);
    if (at === null) {
      return;
    }
    const under = quadrantAt(at, pointer);
    setQuadrant(under);
    if (placed !== null && pointer.kind === "click") {
      release();
      void create(placed, under);
    }
  };

  /** The faces of the frame across the axis of `wall`, by the installation position. */
  const frameFaces = (wall: SceneWall): [number, number] => {
    const [right, left] = facesAcrossAxis(wall);
    // A wraparound frame reaches from face to face of the wall.
    if (value("doorFrame.kind") === "wraparound") {
      return [right, left];
    }
    const depth = length("doorFrame.depth");
    const offset = length("insetOffset");
    // A door counts its left face as exterior, like the kernel.
    switch (value("insetReference")) {
      case "exterior":
      case "core":
        return [left - offset - depth, left - offset];
      case "interior":
        return [right + offset, right + offset + depth];
      default: {
        const middle = (left + right) / 2 - offset;
        return [middle - depth / 2, middle + depth / 2];
      }
    }
  };

  /** The symbol of the door placed at `at`: how it opens. */
  const symbolOf = (at: OpeningPlace): PreviewShape[] =>
    sliding
      ? slidingSymbol(at.wall, centreOf(at), { width, overlap: length("overlap"), quadrant })
      : swingSymbol(at.wall, centreOf(at), {
          width,
          border: length("installationGap") + length("doorFrame.width"),
          faces: frameFaces(at.wall),
          quadrant,
          activeShare: value("doorKind") === "double" ? length("activeLeafShare") : 1,
        });

  return {
    active,
    preview: active ? [...opening.preview, ...(placed === null ? [] : symbolOf(placed))] : [],
    hint: !active
      ? null
      : placed !== null
        ? `${opening.startValues}, ${dinText(quadrant)}: in den Quadranten des Aufschlags klicken.`
        : opening.hint,
    live: active ? opening.live : null,
    field: active ? opening.field : null,
    method: toolMethod(DOOR_METHODS, "door", () => {}),
    infobox: active ? [opening.anchorField, ...opening.fields] : [],
    presets: toolPresets.presets,
    pointerTool: null,
    onPointer,
    escape: release,
    cancel: release,
    start: () => selection.clear(),
  };
}

/**
 * The swing symbol of the door `width` wide with its centre `centre` along `wall`, as the
 * kernel draws it in the floor plan: the leaf opened square to the wall from its hinge at the
 * jamb of the hinge side, on the face of the frame (`faces` across the axis) on the swing side,
 * and its swing arc to the closed leaf. The leaf is `activeShare` as wide as the rough opening
 * less `border` (installation gap and frame) on either side; below 1 the standing leaf of a
 * double door follows at the other jamb with the rest, opened to the same side.
 */
function swingSymbol(
  wall: SceneWall,
  centre: number,
  {
    width,
    border,
    faces,
    quadrant,
    activeShare,
  }: {
    width: number;
    border: number;
    faces: [number, number];
    quadrant: Quadrant;
    activeShare: number;
  },
): PreviewShape[] {
  const between = width - 2 * border;
  // The way from the hinge of the active leaf to its other edge.
  const closing = quadrant.hinge === "left" ? 1 : -1;
  const [face, opened] = quadrant.swing === "left" ? [faces[1], 1] : [faces[0], -1];
  const point = (along: number, across: number) => {
    const [x, y] = pointBeside(wall, along, across);
    return { x, y };
  };
  /** The leaf `radius` wide with its hinge at `hinge`, closing the way `closed`. */
  const leaf = (hinge: number, closed: number, radius: number): PreviewShape[] => {
    const tip = point(hinge, face + opened * radius);
    return [
      { kind: "line", start: point(hinge, face), end: tip },
      {
        kind: "line",
        start: tip,
        end: point(hinge + closed * radius, face),
        arcAngle: 90 * closed * opened,
      },
    ];
  };
  const active = between * activeShare;
  return [
    ...leaf(centre - (closing * between) / 2, closing, active),
    ...(activeShare < 1
      ? leaf(centre + (closing * between) / 2, -closing, between - active)
      : []),
  ];
}

/**
 * The direction of the sliding door `width` wide with its centre `centre` along `wall` (#442):
 * an arrow along the face of the wall on the swing side, from the middle of the closed leaf as
 * far as the leaf runs (its width and its overlap) towards the side of the hinge quadrant, the
 * start of the axis for `left`.
 */
function slidingSymbol(
  wall: SceneWall,
  centre: number,
  { width, overlap, quadrant }: { width: number; overlap: number; quadrant: Quadrant },
): PreviewShape[] {
  const [right, left] = facesAcrossAxis(wall);
  const [face, opened] = quadrant.swing === "left" ? [left + 0.1, 1] : [right - 0.1, -1];
  const way = quadrant.hinge === "left" ? -1 : 1;
  const point = (along: number, across: number) => {
    const [x, y] = pointBeside(wall, along, across);
    return { x, y };
  };
  const tip = centre + way * (width + overlap);
  const head = 0.12 * way;
  return [
    { kind: "line", start: point(centre, face), end: point(tip, face) },
    { kind: "line", start: point(tip, face), end: point(tip - head, face + 0.05 * opened) },
    { kind: "line", start: point(tip, face), end: point(tip - head, face - 0.05 * opened) },
  ];
}
