import { useEffect, useMemo, useRef, useState } from "react";

import type {
  BackendClient,
  NewSlab,
  ParameterDefinition,
  ParameterSetting,
  ProjectUnits,
  SceneSlab,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { ActionIcon, InfoboxField } from "../layout/contract";
import { distance, samePoint } from "../plan/Plane";
import { bulgeOfArcAngle, type Vertex } from "../plan/Polygon";
import type { WallEdge } from "../plan/SlabFromWalls";
import { roundCoordinate } from "../plan/WallPlan";
import { useHeldKey } from "../shortcuts/useHeldKey";
import { useShortcuts, type Letter } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid, liveValues, snapRadiusAt, type ConnectedPoint } from "./DrawingAid";
import { usePointerField } from "./PointerField";
import { TOOL_PRESETS_DIALOG, type SettingsTarget } from "./ObjectSettingsDialog";
import { slabFields } from "./SlabInfobox";
import { infoboxLengthFormat } from "./WallInfobox";
import { useOpenDialog } from "../layout/contract";
import { roundToMillimetres } from "./Millimetres";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import type { SlabToolPresets, ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { lengthSymbol, lengthText, useUnits } from "./Units";
import {
  nextSegmentStep,
  pendingPiece,
  wallMethod,
  type PlannedWall,
  type PlannedWalls,
  type WallMethodContext,
  type WallMethodRule,
  type WallSegment,
} from "./WallMethods";

/**
 * The methods of the tool *Decke* (#303), as the infobox field „Methode“ offers them:
 * „Polygon“ (point by point, closed on the first point, with a double click or Enter; each
 * piece straight or an arc as the palette „Segment“ says, #304), „Rechteck“ (two opposite
 * corners), „Gedrehtes Rechteck“ (a side, then its depth) and „Kreis“ (centre and radius,
 * #304). Each draws its outline with the rule of the wall method of the same shape (see
 * {@link WALL_METHODS}), with the same tracker and preview, the circle as two half arcs; the
 * outline is the start points of its walls, each with the bulge of its arc. „Zauberstab“ (#317)
 * draws nothing: a click into an area that walls enclose makes the slab of it (see
 * {@link MAGIC_WAND_KEY}).
 */
export type SlabMethod = "polygon" | "rectangle" | "rotatedRectangle" | "circle" | "magicWand";

/** The method of the tool *Decke*, for every tab and the session; not stored. */
export const SLAB_METHOD = sessionSetting<SlabMethod>("polygon");

/**
 * The key that, held down, makes a click of any method of the tool *Decke* the magic wand
 * (#317): Z for Zauberstab. The space bar stays „Ansicht verschieben“.
 */
export const MAGIC_WAND_KEY: Letter = "Z";

/** The edges of the walls the magic wand follows, for every tab and the session; not stored. */
export const MAGIC_WAND_EDGE = sessionSetting<WallEdge>("inside");

/** The edges of the field „Kante“, in its order. */
const MAGIC_WAND_EDGES: readonly { readonly value: WallEdge; readonly label: string }[] = [
  { value: "inside", label: "Innenkanten" },
  { value: "outside", label: "Außenkanten" },
  { value: "axis", label: "Achsen" },
];

/** How a method of the tool *Decke* turns its points into walls along the outline. */
type SlabDrawing = Omit<WallMethodRule, "value" | "label" | "icon">;

/** A method of the tool *Decke* and the rule that draws its outline. */
interface SlabMethodRule {
  readonly value: SlabMethod;
  /** Its name in the infobox, e.g. „Polygon“. */
  readonly label: string;
  /** Its symbol in the infobox. */
  readonly icon: ActionIcon;
  /**
   * The rule whose walls run along the outline: a wall method's, or that of the circle; `null`
   * for the magic wand, which draws nothing.
   */
  readonly draws: SlabDrawing | null;
}

/**
 * The circle of „Kreis“ (#304): round the first point through the second, as two half arcs
 * from the second point to the one opposite and back, each turning counter-clockwise (arc
 * angle -180°, bulge 1), with the radius as a guide.
 */
const CIRCLE: SlabDrawing = {
  points: 2,
  first: "Mittelpunkt",
  steps: ["Radius"],
  walls: ([centre, rim]) => {
    if (centre === undefined || rim === undefined || samePoint(centre.point, rim.point)) {
      return { walls: [], chain: "closed" };
    }
    const opposite = {
      point: {
        x: roundCoordinate(2 * centre.point.x - rim.point.x),
        y: roundCoordinate(2 * centre.point.y - rim.point.y),
      },
      connections: [],
    };
    const start = { point: rim.point, connections: [] };
    return {
      walls: [
        { start, end: opposite, arcAngle: -180 },
        { start: opposite, end: start, arcAngle: -180 },
      ],
      chain: "closed",
      guides: [{ start: centre.point, end: rim.point }],
    };
  },
};

/** The rule of „Polygon“, which the magic wand keeps for the clicks without its key. */
const POLYGON: SlabDrawing = wallMethod("polywall");

/** The methods, in the order of the infobox; the first one is the start. */
export const SLAB_METHODS: readonly SlabMethodRule[] = [
  { value: "polygon", label: "Polygon", icon: "polygon", draws: POLYGON },
  { value: "rectangle", label: "Rechteck", icon: "rectangle", draws: wallMethod("rectangle") },
  {
    value: "rotatedRectangle",
    label: "Gedrehtes Rechteck",
    icon: "rotated-rectangle",
    draws: wallMethod("rotatedRectangle"),
  },
  { value: "circle", label: "Kreis", icon: "circle", draws: CIRCLE },
  { value: "magicWand", label: "Zauberstab", icon: "magic-wand", draws: null },
];

/**
 * The tool *Decke* of the Tool Registry (#303): with the method of the infobox (see
 * {@link SLAB_METHODS}) it turns clicks into the outline of a new slab on the Storey of the
 * view, each piece with the bulge of its arc, „Decke anlegen“ (`createSlab`) with the Werkzeug-Voreinstellungen of the slab
 * (`toolPresets("slab")`, loaded whenever it is switched on). A polygon closes with a click on
 * its first point (within the snap radius, from the third point on), with a double click or
 * with Enter, once it has three points; from its first point on, the palette „Segment“ chooses
 * the kind of the next piece, straight or one of the arcs of the Polywand (see
 * {@link WALL_SEGMENTS}). Backspace takes back the last point, Escape the whole outline.
 * Rechteck and Kreis end with their second click, Gedrehtes Rechteck with its third. The points
 * snap like those of the wall tool (drawing aid, tracker), and the preview shows the edges up
 * to the pointer. Points are rounded to 1e-9 m. With exactly one slab selected, the outline
 * becomes a cut-out of that slab instead, „Aussparung anlegen“ (`createSlabCutout`, #307), and
 * switching the tool on keeps that selection; otherwise switching it on clears the selection.
 * The answer of the backend goes to `handleChange`, so the new slab or the hole appears at once
 * and a change the kernel blocks or refuses shows its message.
 *
 * The magic wand (#317): with the method „Zauberstab“, or with {@link MAGIC_WAND_KEY} held down
 * before the first point of any method, a click into an area that walls of the Storey enclose
 * makes the slab of it, „Decke aus Wänden“ (`createSlabFromWalls`), along the inner faces, the
 * outer faces or the axes of the walls as the field „Kante“ says (shown with the method or the
 * key); over exactly one selected slab, a cut-out of it. A click in no enclosed area shows the
 * kernel's message.
 */
export const SLAB_TOOL = {
  id: "slab",
  action: { id: "slab-tool", label: "Decke", title: "Decke (F)", icon: "slab" },
  shortcut: "F",
  use: useSlabInstance,
} as const satisfies ToolDescription;

function useSlabInstance({
  storeyId,
  scene,
  aids,
  handleChange,
  selection,
  active,
  clearTrack,
}: ToolContext): ToolInstance {
  const backend = useBackend();
  const units = useUnits();
  const [method, setMethod] = useSessionSetting(SLAB_METHOD);
  const [edge, setEdge] = useSessionSetting(MAGIC_WAND_EDGE);
  const slabRule = SLAB_METHODS.find((rule) => rule.value === method) ?? SLAB_METHODS[0];
  const rule = slabRule.draws ?? POLYGON;
  const held = useHeldKey(MAGIC_WAND_KEY, active);
  const walls = scene.walls;
  // The points set so far, and the pointer since.
  const [points, setPoints] = useState<readonly ConnectedPoint[]>([]);
  // For a polygon, the Segmentart each point was set with (see `WallMethodContext.segments`),
  // so that Backspace takes it back with the point, and the one of the next piece (#304).
  const [segments, setSegments] = useState<readonly WallSegment[]>([]);
  const [segment, setSegment] = useState<WallSegment>("straight");
  // The walls the method made for the pointer as it last moved, which an arc round its centre
  // follows.
  const [pointerWalls, setPointerWalls] = useState<PlannedWalls | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const last = points.at(-1) ?? null;
  const drawing = last !== null;
  // A click is the magic wand: its method, or its key held down before the first point.
  const wand = !drawing && (slabRule.draws === null || held);
  const chain = rule.points === null;
  const [presets, setPresets] = useState<readonly ParameterSetting[] | null>(null);
  // The parameter list of the slab, for the fields of the infobox.
  const [list, setList] = useState<readonly ParameterDefinition[]>([]);
  const [reloads, setReloads] = useState(0);
  const openPresetsDialog = useOpenDialog<SettingsTarget>(TOOL_PRESETS_DIALOG);
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  // The presets being loaded, which the next slab waits for.
  const loading = useRef<Promise<readonly ParameterSetting[]> | null>(null);

  useEffect(() => {
    if (!active) {
      setAidPreview([]);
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
    void backend.parameterList("slab").then((parameters) => {
      if (current && parameters.status === "ok") {
        setList(parameters.data);
      }
    });
    return () => {
      current = false;
    };
  }, [active, backend, reloads]);

  /** Saves `settings` into the presets of the tool and loads them anew. */
  const savePresets: SlabToolPresets["savePresets"] = async (settings) => {
    const saved = await backend.saveToolPresets("slab", settings);
    if (saved.status === "ok") {
      setReloads((count) => count + 1);
    }
    return saved;
  };

  const typing = usePointerField({
    active,
    origin: active && last !== null ? last.point : null,
    pointer,
    walls,
    aids,
    onEnter: (typed) => add(typed.point),
  });
  const { typed, field } = typing;

  // The point at the pointer is set with the Segmentart chosen now.
  const context: WallMethodContext = {
    walls,
    previous: pointerWalls,
    segments: [...segments, segment],
  };
  const at = typed?.point.point ?? pointer;
  // The edges of the outline up to the pointer, for the preview.
  const planned = useMemo(
    () =>
      points.length === 0 || at === null
        ? null
        : rule.walls([...points, { point: at, connections: [] }], false, {
            walls,
            previous: pointerWalls,
            segments: [...segments, segment],
          }),
    [points, at, rule, walls, pointerWalls, segments, segment],
  );

  const cancel = () => {
    setPoints([]);
    setSegments([]);
    setSegment("straight");
    setPointerWalls(null);
    setPointer(null);
    typing.close();
    setAidPreview((shapes) => shapes.filter((shape) => shape.kind !== "guideLine"));
    return drawing;
  };

  /** The first point, if the polygon has three points or more and `event` lies on it. */
  const closesOn = (event: ViewportPointer): ConnectedPoint | null => {
    const first = points[0];
    if (!chain || points.length < 3 || first === undefined) {
      return null;
    }
    const radius = snapRadiusAt(aids.environment, event.pixelsPerMetre);
    return distance(event.point, first.point) <= radius ? first : null;
  };

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    if (wand) {
      setAidPreview([]);
      setLive(null);
      if (event.kind !== "move") {
        void wandAt(event.point);
      }
      return;
    }
    const aid = drawingAid({ pointer: event, walls, origin: last?.point, aids, units });
    const closing = closesOn(event);
    const moved = last === null ? null : (rule.nextPoint?.(points, aid.point.point, context) ?? null);
    const movedLive = moved === null || last === null ? null : liveValues(last.point, moved, units);
    const point = closing ?? (moved === null ? aid.point : { point: moved, connections: [] });
    setAidPreview(
      closing !== null
        ? [{ kind: "snapMarker", snap: "endpoint", point: closing.point, text: "Umriss schließen" }]
        : moved === null || movedLive === null
          ? aid.preview
          : [
              ...aid.preview.filter((shape) => shape.kind !== "label"),
              { kind: "label", point: moved, text: movedLive.text },
            ],
    );
    setLive(movedLive?.text ?? aid.live?.text ?? null);
    if (event.kind === "move") {
      setPointer(point.point);
      if (points.length > 0) {
        setPointerWalls(rule.walls([...points, point], false, context));
      }
      return;
    }
    if (closing !== null) {
      finish(points);
      return;
    }
    add(point);
  };

  /** Sets `point` as the next point; with as many points as the method takes, the slab goes. */
  const add = (point: ConnectedPoint) => {
    typing.close();
    if (last !== null && samePoint(last.point, point.point)) {
      return;
    }
    const added = [...points, point];
    if (rule.points !== null && added.length >= rule.points) {
      finish(added);
      return;
    }
    setPoints(added);
    setSegments([...segments, segment]);
    setPointer(point.point);
    setPointerWalls(null);
  };

  /** Closes the polygon at its last point, once it has three; whether it did. */
  const close = (): boolean => {
    if (!active || !chain || points.length < 3) {
      return false;
    }
    finish(points);
    return true;
  };

  /**
   * Creates the slab whose outline the method makes of `ended`, a polygon closed back to its
   * first point; ready for the next one.
   */
  const finish = (ended: readonly ConnectedPoint[]) => {
    setPoints([]);
    setSegments([]);
    setSegment("straight");
    setPointerWalls(null);
    setPointer(null);
    typing.close();
    const outline = outlineOf(rule.walls(ended, true, context).walls);
    if (outline.length >= 2) {
      void createSlabOf(outline);
    }
  };
  const createSlabOf = async (outline: readonly Vertex[]) => {
    const ring = outline.map(({ point, bulge }) => ({
      point: [point[0], point[1]] as [number, number],
      bulge,
    }));
    const target = selectedSlab(selection.ids, scene.slabs);
    if (target !== null) {
      handleChange(await backend.createSlabCutout({ slabId: target.entityId, ring }));
      return;
    }
    const parameters = presets ?? (await (loading.current ?? loadPresets(backend)));
    const slab: NewSlab = {
      baseStorey: storeyId,
      outline: ring,
      parameters: [...parameters],
    };
    handleChange(await backend.createSlab(slab));
  };

  /** „Decke aus Wänden“ at `point`, or over the selected slab its cut-out (#317). */
  const wandAt = async (point: ProjectPoint) => {
    const target = selectedSlab(selection.ids, scene.slabs);
    const parameters =
      target !== null ? [] : (presets ?? (await (loading.current ?? loadPresets(backend))));
    handleChange(
      await backend.createSlabFromWalls({
        baseStorey: storeyId,
        // Rounded to millimetres, like a point the drawing aid does not snap.
        point: [roundToMillimetres(point.x), roundToMillimetres(point.y)],
        edge,
        slabId: target?.entityId ?? null,
        parameters: [...parameters],
      }),
    );
  };

  useShortcuts(
    active && chain && drawing
      ? {
          Enter: () => {
            close();
          },
          // The last point goes with the Segmentart it was set with; back in a piece not
          // complete, that piece is drawn on in its Segmentart, as with the Polywand.
          Backspace: () => {
            const kept = segments.slice(0, -1);
            setPoints(points.slice(0, -1));
            setSegments(kept);
            setSegment(kept.length === 0 ? "straight" : (pendingPiece(kept)?.segment ?? segment));
            setPointerWalls(null);
          },
        }
      : {},
  );

  // Another Segmentart in the middle of a piece, e.g. an arc with its centre set, drops the
  // points set of that piece, as with the Polywand.
  const chooseSegment = (next: WallSegment) => {
    const piece = next === segment ? null : pendingPiece(segments);
    if (piece !== null) {
      setPoints(points.slice(0, -piece.set));
      setSegments(segments.slice(0, -piece.set));
    }
    setSegment(next);
    setPointerWalls(null);
  };

  const startValues = presets === null ? "Decke" : `Decke: ${startValuesText(presets, units)}`;
  const ends = rule.points !== null && points.length + 1 >= rule.points;
  const next = rule.steps?.[points.length - 1] ?? (ends ? "Endpunkt" : "Nächsten Punkt");
  const step = chain
    ? `${nextSegmentStep(segments, segment)} klicken; Klick auf den ersten Punkt, Doppelklick oder Enter schließt den Umriss, Backspace nimmt den letzten Punkt zurück, Escape bricht ab.`
    : method === "rectangle"
      ? "Gegenüberliegende Ecke klicken, Escape bricht ab."
      : `${next} klicken, Escape bricht ab.`;
  const edgeLabel = MAGIC_WAND_EDGES.find(({ value }) => value === edge)?.label ?? "Innenkanten";
  const hint = !active
    ? null
    : wand
      ? `${startValues}. Zauberstab: in einen von Wänden umschlossenen Bereich klicken (${edgeLabel}).`
      : field !== null
      ? `${startValues}. Enter setzt den Punkt, Tab wechselt das Feld, Escape schließt das Feld.`
      : drawing
        ? `${startValues}. ${step}`
        : `${startValues}. ${rule.first ?? "Anfangspunkt"} klicken.`;

  const endPreview = typed?.preview ?? aidPreview;
  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...(planned?.walls ?? []).map(
        ({ start, end, arcAngle }): PreviewShape => ({
          kind: "line",
          start: start.point,
          end: end.point,
          ...(arcAngle ? { arcAngle } : {}),
        }),
      ),
      ...(planned?.guides ?? []).map(
        ({ start, end }): PreviewShape => ({ kind: "line", start, end }),
      ),
      ...endPreview.filter((shape) => drawing || shape.kind !== "label"),
    ],
    [planned, endPreview, drawing],
  );

  return {
    active,
    preview,
    hint,
    live: drawing && active ? (typed?.live?.text ?? live) : null,
    field,
    infobox: active
      ? [
          methodField(method, (next) => {
            cancel();
            setMethod(next);
          }),
          ...(slabRule.draws === null || held ? [edgeField(edge, setEdge)] : []),
          // The values of the next slab, from its Werkzeug-Voreinstellungen: a change saves
          // them (no change to the project, no Undo Step).
          ...(presets === null || list.length === 0
            ? []
            : slabFields(
                {
                  parameters: list,
                  values: presets.map(({ key, value }) => ({ key, value, varied: false })),
                  thickness: presetThickness(presets),
                  top: null,
                  attributes: null,
                },
                format,
                {
                  parameter: async (key, value) => {
                    const saved = await savePresets([{ key, value }]);
                    if (saved.status === "error") {
                      handleChange(saved);
                    }
                  },
                },
              )),
        ]
      : [],
    slabPresets: {
      parameters: presets,
      savePresets,
      open: () =>
        openPresetsDialog({
          tool: "slab",
          entityIds: [],
          onPresetsSaved: () => setReloads((count) => count + 1),
        }),
    },
    palette: active && chain && drawing ? { chosen: segment, choose: chooseSegment } : null,
    pointerTool: null,
    onPointer,
    onDoublePick: () => {
      close();
    },
    escape: () => clearTrack() || cancel(),
    cancel,
    start: () => {
      if (selectedSlab(selection.ids, scene.slabs) === null) {
        selection.clear();
      }
    },
    takeLength: drawing ? (metres) => typing.open("length", lengthText(metres, units)) : null,
  };
}

/**
 * The slab of `slabs` that is the whole selection `ids`, over which the tool draws a cut-out
 * (#307); `null` for no selection, several components or one that is no slab.
 */
function selectedSlab(
  ids: ReadonlySet<string>,
  slabs: readonly SceneSlab[] | null | undefined,
): SceneSlab | null {
  const [id] = ids;
  return ids.size === 1 ? ((slabs ?? []).find((slab) => slab.entityId === id) ?? null) : null;
}

/**
 * The outline along `walls`, a closed chain: the start of each wall with the bulge of its arc;
 * if the last wall does not end at the first start (a last piece not complete yet), its end
 * with a straight piece back. Rounded to 1e-9 m like the kernel.
 */
function outlineOf(walls: readonly PlannedWall[]): Vertex[] {
  const rounded = ({ x, y }: ProjectPoint): [number, number] => [
    roundCoordinate(x),
    roundCoordinate(y),
  ];
  const outline: Vertex[] = walls.map(({ start, arcAngle }) => ({
    point: rounded(start.point),
    bulge: bulgeOfArcAngle(arcAngle ?? 0),
  }));
  const [first, last] = [walls[0], walls.at(-1)];
  if (first !== undefined && last !== undefined && !samePoint(last.end.point, first.start.point)) {
    outline.push({ point: rounded(last.end.point), bulge: 0 });
  }
  return outline;
}

/**
 * The field „Methode“ of the tool *Decke*: a symbol button per method (see
 * {@link SLAB_METHODS}), `method` chosen; a new one goes to `onChoose`, for the session.
 */
function methodField(method: SlabMethod, onChoose: (method: SlabMethod) => void): InfoboxField {
  return {
    kind: "choice",
    id: "slab-method",
    label: "Methode",
    value: method,
    options: SLAB_METHODS.map(({ value, label, icon }) => ({ value, label, icon })),
    onChoose: (value) => {
      const chosen = SLAB_METHODS.find((rule) => rule.value === value);
      if (chosen !== undefined) {
        onChoose(chosen.value);
      }
    },
  };
}

/**
 * The field „Kante“ of the magic wand (#317): which edges of the walls the outline follows,
 * `edge` chosen; a new one goes to `onChoose`, for the session.
 */
function edgeField(edge: WallEdge, onChoose: (edge: WallEdge) => void): InfoboxField {
  return {
    kind: "choice",
    id: "slab-magic-wand-edge",
    label: "Kante",
    value: edge,
    options: MAGIC_WAND_EDGES.map(({ value, label }) => ({ value, label })),
    onChoose: (value) => {
      const chosen = MAGIC_WAND_EDGES.find((option) => option.value === value);
      if (chosen !== undefined) {
        onChoose(chosen.value);
      }
    },
  };
}

/** The thickness of the presets as the infobox shows it; `null` with an Assembly (unknown here). */
function presetThickness(presets: readonly ParameterSetting[]): number | null {
  const value = (key: string) => presets.find((setting) => setting.key === key)?.value;
  const thickness = value("thickness");
  return value("structure") !== "assembly" && typeof thickness === "number" ? thickness : null;
}

/** The Werkzeug-Voreinstellungen of the slab from `backend`; none if it has none. */
async function loadPresets(backend: BackendClient): Promise<readonly ParameterSetting[]> {
  const presets = await backend.toolPresets("slab");
  return presets.status === "ok" ? presets.data : [];
}

/** The start values of the hint, e.g. „Dicke 0.25 m“ or „Aufbau assembly-003“. */
function startValuesText(presets: readonly ParameterSetting[], units: ProjectUnits): string {
  const value = (key: string) => presets.find((setting) => setting.key === key)?.value;
  if (value("structure") === "assembly") {
    return `Aufbau ${String(value("assemblyRef") ?? "–")}`;
  }
  const metres = value("thickness");
  return typeof metres === "number"
    ? `Dicke ${lengthText(metres, units)} ${lengthSymbol(units)}`
    : "Dicke –";
}
