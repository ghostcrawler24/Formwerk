import { useState } from "react";

import type {
  ParameterSetting,
  ParameterValue,
  ProjectStorey,
  ProjectUnits,
} from "../backend/BackendClient";
import { useBackendActivity } from "../backend/BackendContext";
import type { ActionIcon, InfoboxField } from "../layout/contract";
import { samePoint } from "../plan/Plane";
import { arrowHead } from "../plan/SlopeArrow";
import {
  StairLayoutError,
  builtWalkingLine,
  stairLayout,
  stairOutlines,
  type StairLayout,
} from "../plan/StairLayout";
import { roundCoordinate } from "../plan/WallPlan";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { useCadAttributeLists } from "./AttributePreviews";
import { refused } from "./Changes";
import { drawingAid } from "./DrawingAid";
import { valueOf } from "./ParameterForm";
import { usePointerField } from "./PointerField";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import { risersText, stairFields, stepText } from "./StairInfobox";
import { toolMethod, type MethodOption } from "./ToolMethod";
import { useToolPresets } from "./ToolPresets";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { lengthText, lengthWithSymbol, useUnits } from "./Units";

/**
 * The methods of the tool *Treppe* (#609): „Einzeln“ draws the Walking Line as a polyline from
 * the Antritt to the Austritt, each turn of it a landing; „Rechteck“ makes a straight stair of two
 * opposite corners (see {@link stairOfRectangle}).
 */
export type StairMethod = "single" | "rectangle";

/** The method of the tool *Treppe*, for every tab and the session; not stored. */
export const STAIR_METHOD = sessionSetting<StairMethod>("single");

/** The methods, in the order of the infobox; the first one is the start. */
const STAIR_METHODS: readonly (MethodOption<StairMethod> & { readonly icon: ActionIcon })[] = [
  { value: "single", label: "Einzeln", icon: "polywall" },
  { value: "rectangle", label: "Rechteck", icon: "rectangle" },
];

/**
 * The tool *Treppe* of the Tool Registry (#609): with the method of the infobox it turns clicks
 * into a new stair from the Storey of the view up to another one, „Treppe anlegen“
 * (`createStair`), with the Werkzeug-Voreinstellungen of the stair (`toolPresets("stair")`).
 * „Einzeln“ sets the Walking Line point by point; a double click or Enter ends it at its last
 * point, Backspace takes back the last point, Escape the whole line. „Rechteck“ ends with its
 * second click. The points snap like those of the wall tool.
 *
 * The preview shows the runs, steps and landings the kernel would make of the line up to the
 * pointer, with its arrow; the hint names number and height of the risers and the going, or why
 * no stair is possible there. Such a line is not sent: it stays, to be drawn on.
 *
 * The stair leads to the next Storey above unless the field „Oberes Geschoss“ of the infobox says
 * another one above, for the session; without a Storey above, the tool says so and takes no click.
 */
export const STAIR_TOOL = {
  id: "stair",
  action: { id: "stair-tool", label: "Treppe", title: "Treppe (T)", icon: "stair" },
  shortcut: "T",
  draws: { kind: "stair", page: "treppe.md", named: "Die Treppe", hidesInfoboxOf: ["stair"] },
  use: useStairInstance,
} as const satisfies ToolDescription;

/** The Top Storey chosen for new stairs, by the Storey they begin on; for the session. */
const TOP_STOREYS = sessionSetting<Readonly<Record<string, string>>>({});

/** A stair as drawn: its Walking Line and, by a rectangle, its width. */
interface DrawnStair {
  readonly walkingLine: readonly (readonly [number, number])[];
  readonly width: number | null;
}

function useStairInstance(context: ToolContext): ToolInstance {
  const { storeyId, storeys, scene, aids, handleChange, selection, on, active, clearTrack } =
    context;
  const activity = useBackendActivity();
  const units = useUnits();
  const [method, setMethod] = useSessionSetting(STAIR_METHOD);
  const [topStoreys, setTopStoreys] = useSessionSetting(TOP_STOREYS);
  const toolPresets = useToolPresets({
    tool: "stair",
    label: "Treppe",
    title: "Startwerte neuer Treppen",
    context,
  });
  const { parameters: presets } = toolPresets.presets;
  const list = toolPresets.loaded?.list ?? [];
  const attributes = useCadAttributeLists(on, scene);

  const base = storeys.find(({ id }) => id === storeyId);
  const above = storeysAbove(storeys, base);
  const top = above.find(({ id }) => id === topStoreys[storeyId]) ?? above[0];

  // The points set so far, and the pointer since.
  const [points, setPoints] = useState<readonly ProjectPoint[]>([]);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const last = points.at(-1) ?? null;
  const drawing = last !== null;
  const rectangle = method === "rectangle";

  const typing = usePointerField({
    active,
    origin: active ? last : null,
    pointer,
    walls: scene.walls,
    aids,
    onEnter: (typed) => add(typed.point.point),
  });
  const { typed, field } = typing;

  const side = String(settingOf(presets, "walkingLineSide") ?? "center");
  /** The stair through `line`, `null` for one that is not drawn far enough yet. */
  const drawnStair = (line: readonly ProjectPoint[]): DrawnStair | null => {
    if (line.length < 2) {
      return null;
    }
    return rectangle
      ? stairOfRectangle(line[0], line[1], side)
      : { walkingLine: line.map(coordinates), width: null };
  };
  /** How the kernel would lay `stair` out; `null` while Storeys or presets are missing. */
  const layoutOf = (stair: DrawnStair | null) =>
    stair === null || base === undefined || top === undefined || presets === null
      ? null
      : layoutWith(stair, presets, base, top);

  const at = typed?.point.point ?? pointer;
  // The line up to the pointer; on the last point the line set, which a double click ends.
  const line = last === null || at === null || samePoint(last, at) ? points : [...points, at];
  const drawn = drawnStair(line);
  const layout = layoutOf(drawn);

  /** Drops what is drawn, as a cancel and the finished stair do. */
  const cancel = () => {
    setPoints([]);
    setPointer(null);
    typing.close();
    setAidPreview((shapes) => shapes.filter((shape) => shape.kind !== "guideLine"));
    return drawing;
  };

  const create = (stair: DrawnStair, topStorey: string) => {
    void toolPresets.create(async (inTurn, { parameters }) => {
      handleChange(
        await inTurn.createStair({
          baseStorey: storeyId,
          topStorey,
          walkingLine: stair.walkingLine.map(([x, y]) => [x, y]),
          parameters: [
            // The Storeys come from the drawing, whatever the presets name.
            ...parameters.filter(
              ({ key }) => key !== "topStorey" && (key !== "width" || stair.width === null),
            ),
            ...(stair.width === null ? [] : [{ key: "width", value: stair.width }]),
          ],
        }),
      );
    });
  };

  /** Ends the stair at `ended`, unless none is possible there: then it stays. Whether it ended. */
  const finish = (ended: readonly ProjectPoint[]): boolean => {
    const stair = drawnStair(ended);
    if (stair === null || top === undefined || layoutOf(stair) instanceof StairLayoutError) {
      return false;
    }
    cancel();
    create(stair, top.id);
    return true;
  };

  /** Sets `point` as the next one; the second of a rectangle ends the stair. */
  const add = (point: ProjectPoint) => {
    typing.close();
    if (top === undefined || (last !== null && samePoint(last, point))) {
      return;
    }
    setPointer(point);
    if (rectangle && drawing) {
      finish([...points, point]);
      return;
    }
    setPoints([...points, point]);
  };

  const end = (): boolean => {
    // In the first moment of a long action the line stays (#502); a click never gets here.
    if (!active || rectangle || points.length < 2 || refused(activity.refusal(), handleChange)) {
      return false;
    }
    if (finish(points)) {
      return true;
    }
    // The hint then says why, for the line set.
    typing.close();
    setPointer(last);
    return false;
  };

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    if (top === undefined) {
      setAidPreview([]);
      return;
    }
    const aid = drawingAid({
      pointer: event,
      walls: scene.walls,
      origin: last ?? undefined,
      aids,
      units,
    });
    setAidPreview(aid.preview);
    setLive(aid.live?.text ?? null);
    if (event.kind === "move") {
      setPointer(aid.point.point);
      return;
    }
    add(aid.point.point);
  };

  // Only while a line is drawn, so that Enter goes to a focused button otherwise.
  useShortcuts(
    active && !rectangle && drawing
      ? {
          Enter: () => {
            end();
          },
          Backspace: () => setPoints(points.slice(0, -1)),
        }
      : {},
  );

  const endPreview = typed?.preview ?? aidPreview;
  const preview: readonly PreviewShape[] = [
    ...(drawn === null ? [] : stairPreview(drawn, layout)),
    ...endPreview.filter((shape) => drawing || shape.kind !== "label"),
  ];

  const lead =
    presets === null || top === undefined
      ? "Treppe"
      : `Treppe bis ${top.name}${widthText(
          rectangle ? (drawn?.width ?? null) : settingOf(presets, "width"),
          units,
        )}`;
  const risers =
    layout === null || layout instanceof StairLayoutError
      ? null
      : `${risersText(layout.riserCount, layout.riserHeight, units)}, Auftritt ${stepText(layout.going, units)}`;
  const problem = layout instanceof StairLayoutError ? noStairText(layout, units) : null;
  const step = rectangle
    ? "Gegenüberliegende Ecke klicken, Escape bricht ab."
    : points.length < 2
      ? "Nächsten Punkt klicken; ein Knick ergibt ein Podest, Escape bricht ab."
      : "Nächsten Punkt klicken; Doppelklick oder Enter beendet, Backspace nimmt den letzten Punkt zurück, Escape bricht ab.";
  const hint = !active
    ? null
    : base !== undefined && top === undefined
      ? `Über „${base.name}“ gibt es kein Geschoss, zu dem eine Treppe führen kann. Zuerst unter „Geschosse“ eines darüber anlegen.`
      : field !== null
        ? `${lead}. Enter setzt den Punkt, Tab wechselt das Feld, Escape schließt das Feld.`
        : !drawing
          ? `${lead}. ${rectangle ? "Ecke am Antritt" : "Antritt"} klicken.`
          : [lead, risers, problem].filter((text) => text !== null).join(". ") + `. ${step}`;

  return {
    active,
    preview,
    hint,
    live: drawing && active ? (typed?.live?.text ?? live) : null,
    field,
    method: toolMethod(STAIR_METHODS, method, (chosen) => {
      cancel();
      setMethod(chosen);
    }),
    infobox:
      !on || presets === null || list.length === 0
        ? []
        : withTopStorey(
            // The values of the next stair, from its Werkzeug-Voreinstellungen: a change saves
            // them (no change to the project, no Undo Step).
            stairFields(
              {
                parameters: list,
                values: presets
                  .filter(({ key }) => key !== "topStorey")
                  .map(({ key, value }) => ({ key, value, varied: false })),
                attributes,
              },
              units,
              { parameter: toolPresets.change },
            ),
            above,
            top,
            (id) => setTopStoreys({ ...topStoreys, [storeyId]: id }),
          ),
    presets: toolPresets.presets,
    pointerTool: null,
    onPointer,
    onDoublePick: () => {
      end();
    },
    escape: () => clearTrack() || cancel(),
    cancel,
    start: () => selection.clear(),
    takeLength: drawing ? (metres) => typing.open("length", lengthText(metres, units)) : null,
  };
}

/** The Storeys of `storeys` higher than `base`, the next one first; none without `base`. */
function storeysAbove(
  storeys: readonly ProjectStorey[],
  base: ProjectStorey | undefined,
): readonly ProjectStorey[] {
  return base === undefined
    ? []
    : storeys
        .filter(({ elevation }) => elevation > base.elevation)
        .sort((lower, upper) => lower.elevation - upper.elevation);
}

/** `fields` with „Oberes Geschoss“ of the next stair before the offset at the top. */
function withTopStorey(
  fields: readonly InfoboxField[],
  above: readonly ProjectStorey[],
  top: ProjectStorey | undefined,
  onChoose: (id: string) => void,
): readonly InfoboxField[] {
  const field: InfoboxField =
    top === undefined
      ? {
          kind: "text",
          id: "stair-topStorey",
          label: "Oberes Geschoss",
          value: "keines",
          note: "Es gibt kein Geschoss über diesem",
        }
      : {
          kind: "choice",
          id: "stair-topStorey",
          label: "Oberes Geschoss",
          value: top.id,
          options: above.map(({ id, name }) => ({ value: id, label: name })),
          onChoose,
        };
  const found = fields.findIndex(({ id }) => id === "stair-topOffset");
  const index = found < 0 ? fields.length : found;
  return [...fields.slice(0, index), field, ...fields.slice(index)];
}

/** The value of `key` in `presets`, `null` for none. */
function settingOf(presets: readonly ParameterSetting[] | null, key: string): ParameterValue | null {
  return valueOf(presets ?? [], key)?.value ?? null;
}

function coordinates({ x, y }: ProjectPoint): [number, number] {
  return [roundCoordinate(x), roundCoordinate(y)];
}

/**
 * The straight stair in the rectangle from the corner `from` at the Antritt to the opposite one:
 * it runs along the longer side, away from `from`, as wide as the shorter one; its Walking Line
 * lies in the middle or, by `side`, on the left or right edge, seen upwards. `null` for a
 * rectangle without area.
 */
export function stairOfRectangle(
  from: ProjectPoint,
  to: ProjectPoint,
  side: string,
): DrawnStair | null {
  const [dx, dy] = [to.x - from.x, to.y - from.y];
  const alongX = Math.abs(dx) >= Math.abs(dy);
  const [length, across] = alongX ? [dx, dy] : [dy, dx];
  const width = roundCoordinate(Math.abs(across));
  if (width === 0) {
    return null;
  }
  // Whether the corner `from` lies on the left edge: the stair then reaches to its right.
  const onLeft = alongX ? length > 0 !== across > 0 : length > 0 === across > 0;
  const share = side === "center" ? 0.5 : (side === "left") === onLeft ? 0 : 1;
  const point = (along: number): [number, number] =>
    coordinates(
      alongX
        ? { x: from.x + along, y: from.y + across * share }
        : { x: from.x + across * share, y: from.y + along },
    );
  return { walkingLine: [point(0), point(length)], width };
}

/** How the kernel lays out `stair` with `presets` from the Storey `base` to `top`. */
function layoutWith(
  stair: DrawnStair,
  presets: readonly ParameterSetting[],
  base: ProjectStorey,
  top: ProjectStorey,
): StairLayout | StairLayoutError {
  const number = (key: string): number | null => {
    const value = settingOf(presets, key);
    return typeof value === "number" ? value : null;
  };
  const kind = settingOf(presets, "riserMode") === "stepRule" ? "stepRule" : "targetRiser";
  return stairLayout({
    form: String(settingOf(presets, "form") ?? "landing"),
    walkingLine: stair.walkingLine,
    walkingLineSide: String(settingOf(presets, "walkingLineSide") ?? "center"),
    width: stair.width ?? number("width") ?? 0,
    base: roundCoordinate(base.elevation + (number("baseOffset") ?? 0)),
    top: roundCoordinate(top.elevation + (number("topOffset") ?? 0)),
    landingLength: number("landing.length"),
    rise: { kind, length: number(kind) ?? 0 },
    riserCount: number("riserCountOverride"),
    going: number("goingOverride"),
  });
}

/**
 * The preview of `stair`: with its layout the outlines of its runs and landings, its risers and
 * its Walking Line as built with the arrow at the Austritt; without one the Walking Line alone.
 */
function stairPreview(
  stair: DrawnStair,
  layout: StairLayout | StairLayoutError | null,
): readonly PreviewShape[] {
  const point = ([x, y]: readonly [number, number]): ProjectPoint => ({ x, y });
  const lines = (polyline: readonly (readonly [number, number])[]): PreviewShape[] =>
    polyline.slice(1).map((to, index) => ({
      kind: "line",
      start: point(polyline[index]),
      end: point(to),
    }));
  if (layout === null || layout instanceof StairLayoutError) {
    return lines(stair.walkingLine);
  }
  const walkingLine = builtWalkingLine(layout);
  return [
    ...stairOutlines(layout).map(
      (outline): PreviewShape => ({ kind: "polygon", points: outline.map(point) }),
    ),
    // The first riser of a run is an edge of its outline.
    ...layout.runs.flatMap(({ steps }) =>
      steps.slice(1).flatMap(({ outline }) => lines([outline[0], outline[3]])),
    ),
    ...lines(walkingLine),
    ...lines(
      arrowHead(
        walkingLine[walkingLine.length - 1],
        layout.runs[layout.runs.length - 1].direction,
      ),
    ),
  ];
}

/** The width of the stair in the hint, e.g. „: Laufbreite 1.00 m“; nothing while unknown. */
function widthText(width: ParameterValue | null, units: ProjectUnits): string {
  return typeof width === "number" ? `: Laufbreite ${lengthWithSymbol(width, units)}` : "";
}

/** Why no stair is possible, in words for the one who draws; the kernel's own are for the record. */
function noStairText({ reason, needed }: StairLayoutError, units: ProjectUnits): string {
  const none = "Hier ist keine Treppe möglich";
  switch (reason) {
    case "form":
      return `${none}: Diese Form lässt sich noch nicht bauen, nur „Mit Podest“`;
    case "walkingLine":
    case "samePoint":
      return `${none}: Die Lauflinie braucht zwei verschiedene Punkte`;
    case "reversal":
      return `${none}: Die Lauflinie läuft auf sich selbst zurück`;
    case "height":
      return `${none}: Sie endet nicht höher, als sie beginnt; die Versätze prüfen`;
    case "notPositive":
      return `${none}: Laufbreite, Steigung und Auftritt müssen größer als 0 sein`;
    case "landingTooShort":
      return `${none}: Das Podest muss für diesen Knick mindestens ${stepText(needed ?? 0, units)} lang sein`;
    case "pieceTooShort":
      return `${none}: Ein Stück der Lauflinie ist zu kurz für das Podest in Laufbreite`;
    case "tooFewRisers":
      return `${none}: Mit diesen Podesten braucht sie mindestens ${needed ?? 0} Steigungen`;
    case "tooManyRisers":
      return `${none}: Es wären zu viele Steigungen; die Steigung in der Voreinstellung prüfen`;
    case "goingBeyondStepRule":
      return `${none}: Der Auftritt muss kleiner sein als das Schrittmaß`;
    case "noRoomForTreads":
      return `${none}: Die Lauflinie ist zu kurz für die Stufen`;
  }
}
