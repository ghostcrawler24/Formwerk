import { useEffect, useRef, useState } from "react";

import type {
  BackendClient,
  OpeningAnchor,
  ParameterSetting,
  SceneOpening,
  SceneWall,
  WallSide,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useOpenDialog, type ActionIcon, type InfoboxField } from "../layout/contract";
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
import { TOOL_PRESETS_DIALOG, type SettingsTarget } from "./ObjectSettingsDialog";
import { EMPTY_TEXTS, type PointerField, type TrackerField } from "./PointerField";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import type { ComponentToolPresets, ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { wallUnder } from "./Track";
import { lengthSymbol, lengthText, parseLength, useUnits } from "./Units";

/** The anchor point of the window tool, for every tab and the session; not stored. */
export const WINDOW_ANCHOR = sessionSetting<OpeningAnchor>("center");

/** The anchor points of the field „Ankerpunkt“, in its order, each a symbol button. */
const WINDOW_ANCHORS: readonly {
  readonly value: OpeningAnchor;
  readonly label: string;
  readonly icon: ActionIcon;
}[] = [
  { value: "left", label: "Linke Kante", icon: "anchor-left" },
  { value: "center", label: "Mitte", icon: "anchor-center" },
  { value: "right", label: "Rechte Kante", icon: "anchor-right" },
];

/** What the tool tells over no wall. */
export const ONLY_IN_A_WALL = "Fenster nur in eine Wand setzen";

/** Width, height and sill height of a window while the presets are not loaded (metres). */
const STANDARD_WINDOW = { width: 1, height: 1.25, sillHeight: 0.9 } as const;

/**
 * The tool *Fenster* of the Tool Registry (#331): over a wall of the Storey the preview shows
 * the window in the wall at the pointer, its anchor point (Infobox „Ankerpunkt“: linke Kante,
 * Mitte, rechte Kante; the left edge is the one nearer the start of the axis) at the pointer,
 * the Live-Anzeige and the tracker the distance of that point from the start of the wall,
 * which can be typed too. The centre snaps to the middle of the wall, to the same gap as
 * elsewhere in the wall, to the edge of a neighbour and to the line of its edge (see
 * `OpeningSnap.ts`); the tracker then shows the gap to that neighbour, and a distance typed is
 * that gap. The first click sets the place, the second, on a side of the wall,
 * the exterior side; then „Fenster anlegen“ (`createWindow`) with the Werkzeug-Voreinstellungen
 * of the window (`toolPresets("window")`, loaded whenever it is switched on). Over no wall it
 * sets nothing and the hint says „Fenster nur in eine Wand setzen“; over another opening of the
 * wall it sets nothing and names it, as the kernel would refuse the overlap. Escape takes
 * back the place, then switches the tool off.
 */
export const WINDOW_TOOL = {
  id: "window",
  action: { id: "window-tool", label: "Fenster", title: "Fenster (N)", icon: "window" },
  shortcut: "N",
  use: useWindowInstance,
} as const satisfies ToolDescription;

/**
 * Where the window would go: its wall and the distance of its anchor point along it, and, if
 * the centre snapped (#340), the snap and what the tracker measures from (the neighbour whose
 * gap it shows; otherwise the start of the wall).
 */
interface WindowPlace {
  readonly wall: SceneWall;
  readonly distance: number;
  readonly snap?: OpeningSnapFound;
  readonly reference?: OpeningReference;
}

function useWindowInstance({
  scene,
  handleChange,
  selection,
  active,
}: ToolContext): ToolInstance {
  const backend = useBackend();
  const units = useUnits();
  const [anchor, setAnchor] = useSessionSetting(WINDOW_ANCHOR);
  const [presets, setPresets] = useState<readonly ParameterSetting[] | null>(null);
  const [reloads, setReloads] = useState(0);
  const openPresetsDialog = useOpenDialog<SettingsTarget>(TOOL_PRESETS_DIALOG);
  const loading = useRef<Promise<readonly ParameterSetting[]> | null>(null);
  // The place under the pointer, and the place of the first click, which waits for the side.
  const [over, setOver] = useState<WindowPlace | null>(null);
  const [placed, setPlaced] = useState<WindowPlace | null>(null);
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
    const saved = await backend.saveToolPresets("window", settings);
    if (saved.status === "ok") {
      setReloads((count) => count + 1);
    }
    return saved;
  };

  const value = (key: keyof typeof STANDARD_WINDOW) => {
    const found = presets?.find((setting) => setting.key === key)?.value;
    return typeof found === "number" ? found : STANDARD_WINDOW[key];
  };
  const width = value("width");
  /** The centre of the window whose anchor point lies `distance` along its wall. */
  const centreOf = (distance: number) =>
    anchor === "left" ? distance + width / 2 : anchor === "right" ? distance - width / 2 : distance;
  /** The anchor point of a window whose centre lies at `centre`. */
  const distanceOf = (centre: number) =>
    anchor === "left" ? centre - width / 2 : anchor === "right" ? centre + width / 2 : centre;
  /** The other openings of `wall`. */
  const neighboursOf = (wall: SceneWall) =>
    (scene.openings ?? []).filter((opening) => opening.hostId === wall.entityId);
  /** The opening of the wall the window at `place` would overlap; `null` for none. */
  const overlapped = (place: WindowPlace): SceneOpening | null => {
    const centre = centreOf(place.distance);
    const bottom = value("sillHeight");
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
  const placeAt = (pointer: ViewportPointer): WindowPlace | null => {
    const wallId = wallUnder(pointer.point, 0, scene.walls, true);
    const wall = scene.walls.find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return null;
    }
    const { along } = alongAndAcross(wall, pointer.point);
    const bottom = value("sillHeight");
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

  /** „Fenster anlegen“ at `place` with its exterior on `side`. */
  const create = async (place: WindowPlace, side: WallSide) => {
    const parameters = presets ?? (await (loading.current ?? loadPresets(backend)));
    handleChange(
      await backend.createWindow({
        hostRef: place.wall.entityId,
        distance: place.distance,
        anchor,
        exteriorSide: side,
        parameters: [...parameters],
      }),
    );
  };

  /** The first click, or Enter in the tracker: the place, unless it overlaps an opening. */
  const place = (at: WindowPlace) => {
    if (overlapped(at) === null) {
      setPlaced(at);
      setTyped("");
    }
  };

  const onPointer = (pointer: ViewportPointer) => {
    if (placed !== null) {
      if (pointer.kind === "click") {
        const { across } = alongAndAcross(placed.wall, pointer.point);
        setPlaced(null);
        void create(placed, across >= 0 ? "left" : "right");
      }
      return;
    }
    const at = placeAt(pointer);
    setOverWall(at !== null);
    setOver(at);
    if (pointer.kind === "click" && at !== null) {
      place(at);
    }
  };

  const shown = placed ?? over;
  const blocking = shown === null || placed !== null ? null : overlapped(shown);
  const startValues =
    presets === null
      ? "Fenster"
      : `Fenster ${lengthText(width, units)} × ${lengthText(value("height"), units)} ${lengthSymbol(units)}`;
  const hint = !active
    ? null
    : placed !== null
      ? `${startValues}: auf die Außenseite der Wand klicken.`
      : blocking !== null
        ? `Hier nicht: das Fenster würde die Öffnung ${blocking.entityId} überschneiden.`
        : overWall
          ? `${startValues}: in die Wand klicken.`
          : ONLY_IN_A_WALL;
  /** The distance the tracker shows at `place`: from its reference, from the start of the wall. */
  const shownDistance = (at: WindowPlace) =>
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

  return {
    active,
    preview:
      active && shown !== null
        ? [
            ...windowPreview(shown.wall, centreOf(shown.distance), width),
            ...(shown.snap === undefined || placed !== null ? [] : [snapMarker(shown.wall, shown.snap)]),
          ]
        : [],
    hint,
    live,
    field,
    infobox: active ? [anchorField(anchor, setAnchor)] : [],
    componentPresets: {
      tool: "window",
      parameters: presets,
      savePresets,
      open: () =>
        openPresetsDialog({
          tool: "window",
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
 * The window `width` wide with its centre `centre` along `wall`, in plan: the rectangle of its
 * chord across the wall, from its right face to its left one.
 */
function windowPreview(wall: SceneWall, centre: number, width: number): PreviewShape[] {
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

/** The marker of `snap` at its place along `wall`, on the axis. */
function snapMarker(wall: SceneWall, snap: OpeningSnapFound): PreviewShape {
  const [x, y] = pointBeside(wall, snap.along, 0);
  return { kind: "snapMarker", snap: snap.kind, point: { x, y }, text: snap.text };
}

/**
 * The field „Ankerpunkt“ of the window tool: symbol buttons for the left edge, the centre and
 * the right edge, `anchor` chosen; a new one goes to `onChoose`, for the session.
 */
function anchorField(anchor: OpeningAnchor, onChoose: (anchor: OpeningAnchor) => void): InfoboxField {
  return {
    kind: "choice",
    id: "window-anchor",
    label: "Ankerpunkt",
    value: anchor,
    options: WINDOW_ANCHORS.map(({ value, label, icon }) => ({ value, label, icon })),
    onChoose: (value) => {
      const chosen = WINDOW_ANCHORS.find((option) => option.value === value);
      if (chosen !== undefined) {
        onChoose(chosen.value);
      }
    },
  };
}

/** The Werkzeug-Voreinstellungen of the window from `backend`; none if it has none. */
async function loadPresets(backend: BackendClient): Promise<readonly ParameterSetting[]> {
  const presets = await backend.toolPresets("window");
  return presets.status === "ok" ? presets.data : [];
}
