import { useEffect, useMemo, useRef, useState } from "react";

import type {
  BackendClient,
  OpeningAnchor,
  ParameterSetting,
  SceneOpening,
  SceneWall,
  WallSide,
} from "../backend/BackendClient";
import { useBackend, useBackendActivity } from "../backend/BackendContext";
import { useOpenDialog, type InfoboxField, type LengthFormat } from "../layout/contract";
import { cornerNear, type CornerSpot } from "../plan/CornerWindow";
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
import { infoboxLengthFormat } from "./WallInfobox";

/** The anchor point of the window tool, for every tab and the session; not stored. */
export const WINDOW_ANCHOR = sessionSetting<OpeningAnchor>("center");

/** The method of the window tool: a window or a corner window (#441); not stored. */
export type WindowMethod = "window" | "corner";

export const WINDOW_METHOD = sessionSetting<WindowMethod>("window");

/** The width of the second leg of the next corner window in its partner wall (metres, #441). */
export const CORNER_LEG_WIDTH = sessionSetting<number>(1);

/** Whether the next corner window has a corner post or is all of glass (#441). */
export const CORNER_POST = sessionSetting<"post" | "glass">("post");

/** Whether the second leg of the next corner window has a mullion in the middle (#441). */
export const CORNER_DIVISION = sessionSetting<"none" | "mullion">("none");

/** The corner window goes to a corner within this many metres of the pointer (#441). */
const CORNER_RADIUS = 0.6;

/** What the tool tells over no wall. */
export const ONLY_IN_A_WALL = "Fenster nur in eine Wand setzen";

/** What the method Eckfenster tells away from a connected corner. */
export const ONLY_AT_A_CORNER = "Eckfenster nur an eine verknüpfte Ecke setzen";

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
 *
 * With the method *Eckfenster* of the Infobox (#441) the first click near a connected L corner
 * (see `cornerNear`) chooses the corner and the wall the pointer is nearer to, the second the
 * exterior side; the window goes into that wall with its own leg ending at the corner and the
 * second leg of the width of the Infobox in the partner wall, with a corner post or all of
 * glass and with or without a mullion in the second leg. Away from such a corner it sets
 * nothing and says so.
 */
export const WINDOW_TOOL = {
  id: "window",
  action: { id: "window-tool", label: "Fenster", title: "Fenster (N)", icon: "window" },
  shortcut: "N",
  changesProject: true,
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
  const activity = useBackendActivity();
  const units = useUnits();
  const [anchor, setAnchor] = useSessionSetting(WINDOW_ANCHOR);
  const [method, setMethod] = useSessionSetting(WINDOW_METHOD);
  const [legWidth, setLegWidth] = useSessionSetting(CORNER_LEG_WIDTH);
  const [post, setPost] = useSessionSetting(CORNER_POST);
  const [division, setDivision] = useSessionSetting(CORNER_DIVISION);
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [presets, setPresets] = useState<readonly ParameterSetting[] | null>(null);
  const [reloads, setReloads] = useState(0);
  const openPresetsDialog = useOpenDialog<SettingsTarget>(TOOL_PRESETS_DIALOG);
  const loading = useRef<Promise<readonly ParameterSetting[]> | null>(null);
  // The place under the pointer, and the place of the first click, which waits for the side.
  const [over, setOver] = useState<WindowPlace | null>(null);
  const [placed, setPlaced] = useState<WindowPlace | null>(null);
  const [overWall, setOverWall] = useState(false);
  // The corner under the pointer and the corner of the first click, with the method Eckfenster.
  const [overCorner, setOverCorner] = useState<CornerSpot | null>(null);
  const [placedCorner, setPlacedCorner] = useState<CornerSpot | null>(null);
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
  /** A number of the presets, else `standard`. */
  const presetNumber = (key: string, standard: number) => {
    const found = presets?.find((setting) => setting.key === key)?.value;
    return typeof found === "number" ? found : standard;
  };
  /** The centre along its wall of the own leg of a corner window at `spot`, which ends at the corner. */
  const cornerCentre = (spot: CornerSpot) =>
    roundToMillimetres(
      spot.end === "end" ? spot.geometry.along - width / 2 : spot.geometry.along + width / 2,
    );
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
  const create = (place: WindowPlace, side: WallSide) =>
    activity.inOrder(async (backend) => {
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
    });

  /**
   * „Fenster anlegen“ as a corner window at `spot` with its exterior on `side`: the settings of
   * the corner after the presets, which carry none of their own.
   */
  const createCorner = (spot: CornerSpot, side: WallSide) =>
    activity.inOrder(async (backend) => {
      const parameters = presets ?? (await (loading.current ?? loadPresets(backend)));
      const gap = presetNumber("installationGap", 0.01);
      const frame = presetNumber("frame.width", 0.07);
      // A mullion in the middle of the frame of the second leg, from its left to its right edge.
      const middle = Math.round(((legWidth - 2 * gap) / 2) * 1e4) / 1e4;
      handleChange(
        await backend.createWindow({
          hostRef: spot.wall.entityId,
          distance: cornerCentre(spot),
          anchor: "center",
          exteriorSide: side,
          parameters: [
            ...parameters.filter(({ key }) => key !== "corner" && !key.startsWith("corner.")),
            { key: "corner", value: true },
            { key: "corner.end", value: spot.end },
            { key: "corner.legWidth", value: legWidth },
            { key: "corner.post", value: post === "post" },
            ...(division === "mullion"
              ? [
                  { key: "corner.division", value: true },
                  {
                    key: "corner.division.mullions",
                    value: [
                      [
                        { key: "position", value: middle },
                        { key: "width", value: frame },
                      ],
                    ],
                  },
                ]
              : []),
          ],
        }),
      );
    });

  /** The first click, or Enter in the tracker: the place, unless it overlaps an opening. */
  const place = (at: WindowPlace) => {
    if (overlapped(at) === null) {
      setPlaced(at);
      setTyped("");
    }
  };

  const onPointer = (pointer: ViewportPointer) => {
    if (method === "corner") {
      if (placedCorner !== null) {
        if (pointer.kind === "click") {
          const { across } = alongAndAcross(placedCorner.wall, pointer.point);
          setPlacedCorner(null);
          void createCorner(placedCorner, across >= 0 ? "left" : "right");
        }
        return;
      }
      const spot = cornerNear(scene.walls, pointer.point, CORNER_RADIUS, legWidth);
      setOverCorner(spot);
      if (pointer.kind === "click" && spot !== null) {
        setPlacedCorner(spot);
      }
      return;
    }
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

  const shown = method === "corner" ? null : (placed ?? over);
  const cornerShown = method === "corner" ? (placedCorner ?? overCorner) : null;
  const blocking = shown === null || placed !== null ? null : overlapped(shown);
  const startValues =
    presets === null
      ? "Fenster"
      : `Fenster ${lengthText(width, units)} × ${lengthText(value("height"), units)} ${lengthSymbol(units)}`;
  const cornerValues =
    presets === null
      ? "Eckfenster"
      : `Eckfenster ${lengthText(width, units)} + ${lengthText(legWidth, units)} × ${lengthText(value("height"), units)} ${lengthSymbol(units)}`;
  const hint = !active
    ? null
    : method === "corner"
      ? placedCorner !== null
        ? `${cornerValues}: auf die Außenseite der Wand klicken.`
        : overCorner !== null
          ? `${cornerValues}: an die Ecke klicken.`
          : ONLY_AT_A_CORNER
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
    active && method === "window" && placed === null && over !== null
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
      active && cornerShown !== null
        ? [
            ...windowPreview(cornerShown.wall, cornerCentre(cornerShown), width),
            ...windowPreview(
              cornerShown.geometry.partner,
              cornerShown.geometry.legCentre,
              legWidth,
            ),
          ]
        : active && shown !== null
          ? [
              ...windowPreview(shown.wall, centreOf(shown.distance), width),
              ...(shown.snap === undefined || placed !== null
                ? []
                : [snapMarker(shown.wall, shown.snap)]),
            ]
          : [],
    hint,
    live,
    field,
    infobox: active
      ? [
          methodField(method, (chosen) => {
            setPlaced(null);
            setPlacedCorner(null);
            setMethod(chosen);
          }),
          ...(method === "window"
            ? [anchorField("window-anchor", anchor, setAnchor)]
            : cornerFields({
                format,
                width,
                legWidth,
                post,
                division,
                setLegWidth,
                setPost,
                setDivision,
              })),
        ]
      : [],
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
      if (placed !== null || placedCorner !== null) {
        setPlaced(null);
        setPlacedCorner(null);
        return true;
      }
      return false;
    },
    cancel: () => {
      const had = placed !== null || placedCorner !== null;
      setPlaced(null);
      setPlacedCorner(null);
      return had;
    },
    start: () => selection.clear(),
  };
}

/** The field „Methode“ of the tool: Fenster or Eckfenster, each a symbol button; a new one goes to `onChoose`. */
function methodField(method: WindowMethod, onChoose: (method: WindowMethod) => void): InfoboxField {
  return {
    kind: "choice",
    id: "window-method",
    label: "Methode",
    value: method,
    options: [
      { value: "window", label: "Fenster", icon: "window" },
      { value: "corner", label: "Eckfenster", icon: "window-corner" },
    ],
    onChoose: (value) => onChoose(value === "corner" ? "corner" : "window"),
  };
}

/**
 * The fields of the method Eckfenster (#441): the width of the own leg (read only, from the
 * presets of the window), the width of the second leg in the partner wall, the corner post or
 * all of glass, and the division of the second leg.
 */
function cornerFields({
  format,
  width,
  legWidth,
  post,
  division,
  setLegWidth,
  setPost,
  setDivision,
}: {
  readonly format: LengthFormat;
  readonly width: number;
  readonly legWidth: number;
  readonly post: "post" | "glass";
  readonly division: "none" | "mullion";
  readonly setLegWidth: (metres: number) => void;
  readonly setPost: (post: "post" | "glass") => void;
  readonly setDivision: (division: "none" | "mullion") => void;
}): InfoboxField[] {
  return [
    {
      kind: "length",
      id: "corner-own-leg",
      label: "Breite Schenkel Wand",
      value: width,
      format,
      readOnly: true,
      note: "Breite aus den Voreinstellungen des Fensters",
      onCommit: () => undefined,
    },
    {
      kind: "length",
      id: "corner-leg-width",
      label: "Breite Schenkel Partnerwand",
      value: legWidth,
      format,
      onCommit: setLegWidth,
    },
    {
      kind: "choice",
      id: "corner-post",
      label: "Eckpfosten",
      value: post,
      options: [
        { value: "post", label: "Eckpfosten" },
        { value: "glass", label: "Ganzglasecke" },
      ],
      onChoose: (value) => setPost(value === "glass" ? "glass" : "post"),
    },
    {
      kind: "choice",
      id: "corner-division",
      label: "Teilung zweiter Schenkel",
      value: division,
      options: [
        { value: "none", label: "Keine" },
        { value: "mullion", label: "Ein Pfosten" },
      ],
      onChoose: (value) => setDivision(value === "mullion" ? "mullion" : "none"),
    },
  ];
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

/** The Werkzeug-Voreinstellungen of the window from `backend`; none if it has none. */
async function loadPresets(backend: BackendClient): Promise<readonly ParameterSetting[]> {
  const presets = await backend.toolPresets("window");
  return presets.status === "ok" ? presets.data : [];
}
