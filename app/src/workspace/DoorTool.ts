import { useEffect, useRef, useState } from "react";

import type {
  BackendClient,
  OpeningAnchor,
  ParameterSetting,
  SceneOpening,
  SceneWall,
  WallSide,
} from "../backend/BackendClient";
import { useBackend, useBackendActivity } from "../backend/BackendContext";
import { useOpenDialog } from "../layout/contract";
import { alongAndAcross, facesAcrossAxis, pointBeside, wallLength } from "../plan/WallPlan";
import type { PreviewShape, ViewportPointer } from "../viewport";
import { roundToMillimetres } from "./Millimetres";
import {
  centreForDistance,
  distanceShown,
  FROM_WALL_START,
  snapOpening,
  type OpeningReference,
  type OpeningSnapFound,
} from "./OpeningSnap";
import { anchorField, snapMarker } from "./OpeningTool";
import { TOOL_PRESETS_DIALOG, type SettingsTarget } from "./ObjectSettingsDialog";
import { EMPTY_TEXTS, type PointerField, type TrackerField } from "./PointerField";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import type { ComponentToolPresets, ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { wallUnder } from "./Track";
import { lengthSymbol, lengthText, parseLength, useUnits } from "./Units";

/** The anchor point of the door tool, for every tab and the session; not stored. */
export const DOOR_ANCHOR = sessionSetting<OpeningAnchor>("center");

/** What the tool tells over no wall. */
export const DOOR_ONLY_IN_A_WALL = "Tür nur in eine Wand setzen";

/**
 * The values of a door while the presets are not loaded, as the kernel's standard values
 * (metres): its rough opening, threshold height, installation gap, block frame and leaf.
 */
const STANDARD_DOOR = {
  width: 1,
  height: 2.1,
  thresholdHeight: 0,
  installationGap: 0.01,
  "doorFrame.width": 0.05,
  "doorFrame.depth": 0.1,
  "leaf.thickness": 0.04,
  insetOffset: 0,
  overlap: 0.05,
} as const;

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
 * side of the wall): the preview shows the leaf opened into it with its swing arc, the hint
 * the direction of rotation after DIN. The second click sets it, „Tür anlegen“
 * (`createDoor`) with the Werkzeug-Voreinstellungen of the door (`toolPresets("door")`,
 * loaded whenever it is switched on). Over no wall it sets nothing and the hint says „Tür nur
 * in eine Wand setzen“; over another opening of the wall it sets nothing and names it.
 * Escape takes back the place, then switches the tool off. Its key D is also that of the
 * Segmentart „Bogen: drei Punkte“, whose palette comes first while it is open.
 */
export const DOOR_TOOL = {
  id: "door",
  action: { id: "door-tool", label: "Tür", title: "Tür (D)", icon: "door" },
  shortcut: "D",
  changesProject: true,
  use: useDoorInstance,
} as const satisfies ToolDescription;

/**
 * Where the door would go: its wall and the distance of its anchor point along it, and, if
 * the centre snapped, the snap and what the tracker measures from.
 */
interface DoorPlace {
  readonly wall: SceneWall;
  readonly distance: number;
  readonly snap?: OpeningSnapFound;
  readonly reference?: OpeningReference;
}

function useDoorInstance({ scene, handleChange, selection, active }: ToolContext): ToolInstance {
  const backend = useBackend();
  const activity = useBackendActivity();
  const units = useUnits();
  const [anchor, setAnchor] = useSessionSetting(DOOR_ANCHOR);
  const [presets, setPresets] = useState<readonly ParameterSetting[] | null>(null);
  const [reloads, setReloads] = useState(0);
  const openPresetsDialog = useOpenDialog<SettingsTarget>(TOOL_PRESETS_DIALOG);
  const loading = useRef<Promise<readonly ParameterSetting[]> | null>(null);
  // The place under the pointer, the place of the first click, which waits for the quadrant,
  // and the quadrant under the pointer since.
  const [over, setOver] = useState<DoorPlace | null>(null);
  const [placed, setPlaced] = useState<DoorPlace | null>(null);
  const [quadrant, setQuadrant] = useState<Quadrant>({ hinge: "left", swing: "left" });
  const [overWall, setOverWall] = useState(false);
  const [typed, setTyped] = useState("");

  useEffect(() => {
    if (!active) {
      return;
    }
    let current = true;
    const load = loadPresets(backend);
    loading.current = load;
    void load.then((loaded) => {
      if (current) {
        setPresets(loaded);
      }
    });
    return () => {
      current = false;
    };
  }, [active, backend, reloads]);

  const savePresets: ComponentToolPresets["savePresets"] = async (settings) => {
    const saved = await backend.saveToolPresets("door", settings);
    if (saved.status === "ok") {
      setReloads((count) => count + 1);
    }
    return saved;
  };

  const value = (key: keyof typeof STANDARD_DOOR) => {
    const found = presets?.find((setting) => setting.key === key)?.value;
    return typeof found === "number" ? found : STANDARD_DOOR[key];
  };
  const insetReference = presets?.find((setting) => setting.key === "insetReference")?.value;
  // A sliding door (#442) shows where its leaf runs to instead of a swing symbol.
  const sliding = presets?.find((setting) => setting.key === "doorKind")?.value === "sliding";
  const overlap = value("overlap");
  const width = value("width");
  /** The centre of the door whose anchor point lies `distance` along its wall. */
  const centreOf = (distance: number) =>
    anchor === "left" ? distance + width / 2 : anchor === "right" ? distance - width / 2 : distance;
  /** The anchor point of a door whose centre lies at `centre`. */
  const distanceOf = (centre: number) =>
    anchor === "left" ? centre - width / 2 : anchor === "right" ? centre + width / 2 : centre;
  /** The other openings of `wall`. */
  const neighboursOf = (wall: SceneWall) =>
    (scene.openings ?? []).filter((opening) => opening.hostId === wall.entityId);
  /** The opening of the wall the door at `place` would overlap; `null` for none. */
  const overlapped = (place: DoorPlace): SceneOpening | null => {
    const centre = centreOf(place.distance);
    const bottom = value("thresholdHeight");
    const top = bottom + value("height");
    return (
      (scene.openings ?? []).find(
        (opening) =>
          opening.hostId === place.wall.entityId &&
          centre - width / 2 < opening.centerDistance + opening.width / 2 - 1e-9 &&
          opening.centerDistance - opening.width / 2 < centre + width / 2 - 1e-9 &&
          bottom < opening.top - 1e-9 &&
          opening.bottom < top - 1e-9,
      ) ?? null
    );
  };

  /** The place at `pointer` over a wall of the scene; `null` beside every wall. */
  const placeAt = (pointer: ViewportPointer): DoorPlace | null => {
    const wallId = wallUnder(pointer.point, 0, scene.walls, true);
    const wall = scene.walls.find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return null;
    }
    const { along } = alongAndAcross(wall, pointer.point);
    const bottom = value("thresholdHeight");
    const snapped = snapOpening({
      centre: centreOf(roundToMillimetres(along)),
      width,
      bottom,
      top: bottom + value("height"),
      wallLength: wallLength(wall),
      neighbours: neighboursOf(wall),
    });
    return {
      wall,
      distance: roundToMillimetres(distanceOf(snapped.centre)),
      ...(snapped.snap === null ? {} : { snap: snapped.snap }),
      reference: snapped.reference,
    };
  };

  /** „Tür anlegen“ at `place` in the quadrant `at`. */
  const create = (place: DoorPlace, at: Quadrant) =>
    activity.inOrder(async (backend) => {
      const parameters = presets ?? (await (loading.current ?? loadPresets(backend)));
      handleChange(
        await backend.createDoor({
          hostRef: place.wall.entityId,
          distance: place.distance,
          anchor,
          hingeSide: at.hinge,
          swingSide: at.swing,
          parameters: [...parameters],
        }),
      );
    });

  /** The first click, or Enter in the tracker: the place, unless it overlaps an opening. */
  const place = (at: DoorPlace) => {
    if (overlapped(at) === null) {
      setPlaced(at);
      setTyped("");
    }
  };

  /** The quadrant of `pointer` round the door placed at `at`. */
  const quadrantAt = (at: DoorPlace, pointer: ViewportPointer): Quadrant => {
    const { along, across } = alongAndAcross(at.wall, pointer.point);
    return {
      hinge: along < centreOf(at.distance) ? "left" : "right",
      swing: across >= 0 ? "left" : "right",
    };
  };

  const onPointer = (pointer: ViewportPointer) => {
    if (placed !== null) {
      const at = quadrantAt(placed, pointer);
      setQuadrant(at);
      if (pointer.kind === "click") {
        setPlaced(null);
        void create(placed, at);
      }
      return;
    }
    const at = placeAt(pointer);
    setOverWall(at !== null);
    setOver(at);
    if (pointer.kind === "click" && at !== null) {
      setQuadrant(quadrantAt(at, pointer));
      place(at);
    }
  };

  const shown = placed ?? over;
  const blocking = shown === null || placed !== null ? null : overlapped(shown);
  const startValues =
    presets === null
      ? "Tür"
      : `Tür ${lengthText(width, units)} × ${lengthText(value("height"), units)} ${lengthSymbol(units)}`;
  const hint = !active
    ? null
    : placed !== null
      ? `${startValues}, ${dinText(quadrant)}: in den Quadranten des Aufschlags klicken.`
      : blocking !== null
        ? `Hier nicht: die Tür würde die Öffnung ${blocking.entityId} überschneiden.`
        : overWall
          ? `${startValues}: in die Wand klicken.`
          : DOOR_ONLY_IN_A_WALL;
  /** The distance the tracker shows at `at`: from its reference, from the start of the wall. */
  const shownDistance = (at: DoorPlace) =>
    distanceShown(
      centreOf(at.distance),
      width,
      anchor,
      at.reference ?? FROM_WALL_START,
      neighboursOf(at.wall),
    ) ?? at.distance;
  const live =
    active && shown !== null
      ? `Abstand ${lengthText(shownDistance(shown), units)} ${lengthSymbol(units)}`
      : null;

  const field: PointerField | null =
    active && placed === null && over !== null
      ? {
          fields: ["length"] satisfies TrackerField[],
          texts: { ...EMPTY_TEXTS, length: typed },
          live: { ...EMPTY_TEXTS, length: lengthText(shownDistance(over), units) },
          focus: "length",
          invalid: new Set(),
          onChange: (_, text) => setTyped(text),
          onTab: () => {},
          onEnter: () => {
            const parsed = parseLength(typed, units);
            const centre =
              parsed === null
                ? null
                : centreForDistance(
                    parsed,
                    width,
                    anchor,
                    over.reference ?? FROM_WALL_START,
                    neighboursOf(over.wall),
                  );
            if (centre !== null) {
              place({ wall: over.wall, distance: roundToMillimetres(distanceOf(centre)) });
            }
          },
          onEscape: () => setTyped(""),
          readOnly: typed === "",
        }
      : null;

  /** The faces of the block frame across the axis of `wall`, by the installation position. */
  const frameFaces = (wall: SceneWall): [number, number] => {
    const [right, left] = facesAcrossAxis(wall);
    const depth = value("doorFrame.depth");
    const offset = value("insetOffset");
    // A door counts its left face as exterior, like the kernel.
    switch (insetReference) {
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

  return {
    active,
    preview:
      active && shown !== null
        ? [
            ...doorPreview(shown.wall, centreOf(shown.distance), width),
            ...(shown.snap === undefined || placed !== null ? [] : [snapMarker(shown.wall, shown.snap)]),
            ...(placed === null
              ? []
              : sliding
                ? slidingSymbol(placed.wall, centreOf(placed.distance), { width, overlap, quadrant })
                : swingSymbol(placed.wall, centreOf(placed.distance), {
                    width,
                    border: value("installationGap") + value("doorFrame.width"),
                    faces: frameFaces(placed.wall),
                    quadrant,
                  })),
          ]
        : [],
    hint,
    live,
    field,
    infobox: active ? [anchorField("door-anchor", anchor, setAnchor)] : [],
    componentPresets: {
      tool: "door",
      parameters: presets,
      savePresets,
      open: () =>
        openPresetsDialog({
          tool: "door",
          entityIds: [],
          onPresetsSaved: () => setReloads((count) => count + 1),
        }),
    },
    pointerTool: null,
    onPointer,
    escape: () => {
      if (placed !== null) {
        setPlaced(null);
        return true;
      }
      return false;
    },
    cancel: () => {
      const had = placed !== null;
      setPlaced(null);
      return had;
    },
    start: () => selection.clear(),
  };
}

/**
 * The door `width` wide with its centre `centre` along `wall`, in plan: the rectangle of its
 * chord across the wall, from its right face to its left one.
 */
function doorPreview(wall: SceneWall, centre: number, width: number): PreviewShape[] {
  const [right, left] = facesAcrossAxis(wall);
  const length = wallLength(wall);
  const from = Math.max(0, centre - width / 2);
  const to = Math.min(length, centre + width / 2);
  const point = (along: number, across: number) => {
    const [x, y] = pointBeside(wall, along, across);
    return { x, y };
  };
  return [
    {
      kind: "polygon",
      points: [point(from, right), point(to, right), point(to, left), point(from, left)],
    },
  ];
}

/**
 * The swing symbol of the door `width` wide with its centre `centre` along `wall`, as the
 * kernel draws it in the floor plan: the leaf, as wide as the rough opening less `border`
 * (installation gap and frame) on either side, opened square to the wall from its hinge on
 * the face of the frame (`faces` across the axis) on the swing side, and its swing arc to the
 * closed leaf at the other jamb.
 */
function swingSymbol(
  wall: SceneWall,
  centre: number,
  {
    width,
    border,
    faces,
    quadrant,
  }: { width: number; border: number; faces: [number, number]; quadrant: Quadrant },
): PreviewShape[] {
  const radius = width - 2 * border;
  const [hinge, closed] =
    quadrant.hinge === "left" ? [centre - width / 2 + border, 1] : [centre + width / 2 - border, -1];
  const [face, opened] = quadrant.swing === "left" ? [faces[1], 1] : [faces[0], -1];
  const point = (along: number, across: number) => {
    const [x, y] = pointBeside(wall, along, across);
    return { x, y };
  };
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

/** The Werkzeug-Voreinstellungen of the door from `backend`; none if it has none. */
async function loadPresets(backend: BackendClient): Promise<readonly ParameterSetting[]> {
  const presets = await backend.toolPresets("door");
  return presets.status === "ok" ? presets.data : [];
}
