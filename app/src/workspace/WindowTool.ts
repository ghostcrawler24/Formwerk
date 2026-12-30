import { useState } from "react";

import type { OpeningAnchor, ParameterSetting, WallSide } from "../backend/BackendClient";
import type { InfoboxField, LengthFormat } from "../layout/contract";
import { cornerNear, type CornerSpot } from "../plan/CornerWindow";
import { alongAndAcross } from "../plan/WallPlan";
import type { ViewportPointer } from "../viewport";
import { roundToMillimetres } from "./Millimetres";
import {
  openingPreview,
  useOpeningTool,
  type OpeningPlace,
  type OpeningToolDescription,
} from "./OpeningTool";
import { valueOf } from "./ParameterForm";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import { toolMethod, type MethodOption } from "./ToolMethod";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { lengthSymbol, lengthText } from "./Units";

/** The anchor point of the window tool, for every tab and the session; not stored. */
export const WINDOW_ANCHOR = sessionSetting<OpeningAnchor>("center");

/** The method of the window tool: a window or a corner window (#441); not stored. */
export type WindowMethod = "window" | "corner";

export const WINDOW_METHOD = sessionSetting<WindowMethod>("window");

/** The methods, in the order of the infobox. */
const WINDOW_METHODS: readonly MethodOption<WindowMethod>[] = [
  { value: "window", label: "Fenster", icon: "window" },
  { value: "corner", label: "Eckfenster", icon: "window-corner" },
];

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

/** What the tool shares with the tool *Tür*, see `useOpeningTool`. */
const WINDOW: OpeningToolDescription = {
  tool: "window",
  typeKind: "windowType",
  label: "Fenster",
  subject: "das Fenster",
  title: "Startwerte neuer Fenster",
  onlyInAWall: ONLY_IN_A_WALL,
  anchor: WINDOW_ANCHOR,
  bottomKey: "sillHeight",
  standard: {
    width: 1,
    height: 1.25,
    sillHeight: 0.9,
    archRise: 0.2,
    installationGap: 0.01,
    "frame.width": 0.07,
  },
  byClick: ["exteriorSide"],
};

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
 * of the window (`toolPresets("window")`, loaded whenever it is switched on), whose values the
 * Infobox shows and changes (#556). Over no wall it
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
  draws: {
    kind: "window",
    page: "fenster-tuer.md",
    named: "Das Fenster",
    hidesInfoboxOf: ["window", "door"],
    settingsExtra: "protrusions",
  },
  use: useWindowInstance,
} as const satisfies ToolDescription;

function useWindowInstance(context: ToolContext): ToolInstance {
  const { scene, selection, on, active } = context;
  const opening = useOpeningTool(WINDOW, context);
  const { units, toolPresets, width, length, placed } = opening;
  const [method, setMethod] = useSessionSetting(WINDOW_METHOD);
  const [legWidth, setLegWidth] = useSessionSetting(CORNER_LEG_WIDTH);
  const [post, setPost] = useSessionSetting(CORNER_POST);
  const [division, setDivision] = useSessionSetting(CORNER_DIVISION);
  // The corner under the pointer and the corner of the first click, with the method Eckfenster.
  const [overCorner, setOverCorner] = useState<CornerSpot | null>(null);
  const [placedCorner, setPlacedCorner] = useState<CornerSpot | null>(null);

  /** The centre along its wall of the own leg of a corner window at `spot`, which ends at the corner. */
  const cornerCentre = (spot: CornerSpot) =>
    roundToMillimetres(
      spot.end === "end" ? spot.geometry.along - width / 2 : spot.geometry.along + width / 2,
    );

  /** Those of `parameters` without a corner: that is up to the method. */
  const withoutCorner = (parameters: readonly ParameterSetting[]) =>
    parameters.filter(({ key }) => key !== "corner" && !key.startsWith("corner."));

  /** „Fenster anlegen“ at `place` with its exterior on `side`. */
  const create = (place: OpeningPlace, side: WallSide) =>
    opening.create((backend, parameters) =>
      backend.createWindow({
        hostRef: place.wall.entityId,
        distance: place.distance,
        anchor: opening.anchor,
        exteriorSide: side,
        parameters: withoutCorner(parameters),
      }),
    );

  /**
   * „Fenster anlegen“ as a corner window at `spot` with its exterior on `side`: the settings of
   * the corner after the presets.
   */
  const createCorner = (spot: CornerSpot, side: WallSide) =>
    opening.create((backend, parameters) => {
      // By the values sent: those of the render may lack a type not loaded yet.
      const sent = (key: string) => {
        const value = valueOf(parameters, key)?.value;
        return typeof value === "number" ? value : length(key);
      };
      // A mullion in the middle of the frame of the second leg, from its left to its right edge.
      const middle = Math.round(((legWidth - 2 * sent("installationGap")) / 2) * 1e4) / 1e4;
      const mullion = [
        { key: "position", value: middle },
        { key: "width", value: sent("frame.width") },
      ];
      return backend.createWindow({
        hostRef: spot.wall.entityId,
        distance: cornerCentre(spot),
        anchor: "center",
        exteriorSide: side,
        parameters: [
          ...withoutCorner(parameters),
          { key: "corner", value: true },
          { key: "corner.end", value: spot.end },
          { key: "corner.legWidth", value: legWidth },
          { key: "corner.post", value: post === "post" },
          ...(division === "mullion"
            ? [
                { key: "corner.division", value: true },
                { key: "corner.division.mullions", value: [mullion] },
              ]
            : []),
        ],
      });
    });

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
    if (placed === null) {
      opening.onPointer(pointer);
    } else if (pointer.kind === "click") {
      const { across } = alongAndAcross(placed.wall, pointer.point);
      opening.release();
      void create(placed, across >= 0 ? "left" : "right");
    }
  };

  /** Takes back the place or the corner of the first click; whether there was one. */
  const release = () => {
    const had = opening.release() || placedCorner !== null;
    setPlacedCorner(null);
    return had;
  };

  const cornerShown = placedCorner ?? overCorner;
  const cornerValues =
    toolPresets.loaded === null
      ? "Eckfenster"
      : `Eckfenster ${lengthText(width, units)} + ${lengthText(legWidth, units)} × ${lengthText(length("height"), units)} ${lengthSymbol(units)}`;
  const cornerHint =
    placedCorner !== null
      ? `${cornerValues}: auf die Außenseite der Wand klicken.`
      : overCorner !== null
        ? `${cornerValues}: an die Ecke klicken.`
        : ONLY_AT_A_CORNER;
  const windowHint =
    placed !== null
      ? `${opening.startValues}: auf die Außenseite der Wand klicken.`
      : opening.hint;
  const cornerPreview =
    cornerShown === null
      ? []
      : [
          ...openingPreview(cornerShown.wall, cornerCentre(cornerShown), width),
          ...openingPreview(
            cornerShown.geometry.partner,
            cornerShown.geometry.legCentre,
            legWidth,
          ),
        ];
  const placing = active && method === "window";

  return {
    active,
    preview: !active ? [] : method === "corner" ? cornerPreview : opening.preview,
    hint: !active ? null : method === "corner" ? cornerHint : windowHint,
    live: placing ? opening.live : null,
    field: placing ? opening.field : null,
    method: toolMethod(WINDOW_METHODS, method, (chosen) => {
      release();
      setMethod(chosen);
    }),
    infobox: !on
      ? []
      : [
          ...(method === "window"
            ? [opening.anchorField]
            : cornerFields({
                format: opening.format,
                legWidth,
                post,
                division,
                setLegWidth,
                setPost,
                setDivision,
              })),
          ...opening.fields,
        ],
    presets: toolPresets.presets,
    pointerTool: null,
    onPointer,
    escape: release,
    cancel: release,
    start: () => selection.clear(),
  };
}

/**
 * The fields of the method Eckfenster (#441): the width of the second leg in the partner wall,
 * the corner post or all of glass, and the division of the second leg. The width of the own leg
 * is „Breite“ of the presets.
 */
function cornerFields({
  format,
  legWidth,
  post,
  division,
  setLegWidth,
  setPost,
  setDivision,
}: {
  readonly format: LengthFormat;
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
