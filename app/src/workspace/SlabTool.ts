import { useEffect, useMemo, useRef, useState } from "react";

import type { BackendClient, NewSlab, ParameterSetting, ProjectUnits } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { ActionIcon, InfoboxField } from "../layout/contract";
import { distance, samePoint } from "../plan/Plane";
import { roundCoordinate } from "../plan/WallPlan";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import { drawingAid, liveValues, snapRadiusAt, type ConnectedPoint } from "./DrawingAid";
import { usePointerField } from "./PointerField";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { lengthSymbol, lengthText, useUnits } from "./Units";
import { wallMethod, type WallMethod, type WallMethodContext } from "./WallMethods";

/**
 * The methods of the tool *Decke* (#303), as the infobox field „Methode“ offers them:
 * „Polygon“ (point by point, closed on the first point, with a double click or Enter),
 * „Rechteck“ (two opposite corners) and „Gedrehtes Rechteck“ (a side, then its depth). Each
 * draws its outline with the rule of the wall method of the same shape (see
 * {@link WALL_METHODS}), with the same tracker and preview; the outline is the start points of
 * its walls. Bögen and Kreis follow (#304).
 */
export type SlabMethod = "polygon" | "rectangle" | "rotatedRectangle";

/** The method of the tool *Decke*, for every tab and the session; not stored. */
export const SLAB_METHOD = sessionSetting<SlabMethod>("polygon");

/** A method of the tool *Decke* and the wall method that draws its outline. */
interface SlabMethodRule {
  readonly value: SlabMethod;
  /** Its name in the infobox, e.g. „Polygon“. */
  readonly label: string;
  /** Its symbol in the infobox. */
  readonly icon: ActionIcon;
  /** The wall method whose walls run along the outline. */
  readonly drawnAs: WallMethod;
}

/** The methods, in the order of the infobox; the first one is the start. */
export const SLAB_METHODS: readonly SlabMethodRule[] = [
  { value: "polygon", label: "Polygon", icon: "polygon", drawnAs: "polywall" },
  { value: "rectangle", label: "Rechteck", icon: "rectangle", drawnAs: "rectangle" },
  {
    value: "rotatedRectangle",
    label: "Gedrehtes Rechteck",
    icon: "rotated-rectangle",
    drawnAs: "rotatedRectangle",
  },
];

/**
 * The tool *Decke* of the Tool Registry (#303): with the method of the infobox (see
 * {@link SLAB_METHODS}) it turns clicks into the outline of a new slab on the Storey of the
 * view, „Decke anlegen“ (`createSlab`) with the Werkzeug-Voreinstellungen of the slab
 * (`toolPresets("slab")`, loaded whenever it is switched on). A polygon closes with a click on
 * its first point (within the snap radius, from the third point on), with a double click or
 * with Enter, once it has three points; Backspace takes back the last point, Escape the whole
 * outline. Rechteck ends with its second click, Gedrehtes Rechteck with its third. The points
 * snap like those of the wall tool (drawing aid, tracker), and the preview shows the edges up
 * to the pointer. Points are rounded to 1e-9 m. Switching it on clears the selection. The answer
 * of the backend goes to `handleChange`, so the new slab appears at once and a slab the kernel
 * blocks shows its message.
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
  const slabRule = SLAB_METHODS.find((rule) => rule.value === method) ?? SLAB_METHODS[0];
  const rule = wallMethod(slabRule.drawnAs);
  const walls = scene.walls;
  // The points set so far, and the pointer since.
  const [points, setPoints] = useState<readonly ConnectedPoint[]>([]);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const last = points.at(-1) ?? null;
  const drawing = last !== null;
  const chain = rule.points === null;
  const [presets, setPresets] = useState<readonly ParameterSetting[] | null>(null);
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
    return () => {
      current = false;
    };
  }, [active, backend]);

  const typing = usePointerField({
    active,
    origin: active && last !== null ? last.point : null,
    pointer,
    walls,
    aids,
    onEnter: (typed) => add(typed.point),
  });
  const { typed, field } = typing;

  const context: WallMethodContext = { walls, previous: null };
  const at = typed?.point.point ?? pointer;
  // The edges of the outline up to the pointer, for the preview.
  const planned = useMemo(
    () =>
      points.length === 0 || at === null
        ? null
        : rule.walls([...points, { point: at, connections: [] }], false, {
            walls,
            previous: null,
          }),
    [points, at, rule, walls],
  );

  const cancel = () => {
    setPoints([]);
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
    setPointer(point.point);
  };

  /** Closes the polygon at its last point, once it has three; whether it did. */
  const close = (): boolean => {
    if (!active || !chain || points.length < 3) {
      return false;
    }
    finish(points);
    return true;
  };

  /** Creates the slab whose outline the method makes of `ended`; ready for the next one. */
  const finish = (ended: readonly ConnectedPoint[]) => {
    setPoints([]);
    setPointer(null);
    typing.close();
    const outline = chain
      ? ended.map(({ point }) => point)
      : rule.walls(ended, true, context).walls.map(({ start }) => start.point);
    if (outline.length >= 3) {
      void createSlabOf(outline);
    }
  };
  const createSlabOf = async (outline: readonly ProjectPoint[]) => {
    const parameters = presets ?? (await (loading.current ?? loadPresets(backend)));
    const slab: NewSlab = {
      baseStorey: storeyId,
      outline: outline.map(({ x, y }) => ({
        point: [roundCoordinate(x), roundCoordinate(y)],
        bulge: 0,
      })),
      parameters: [...parameters],
    };
    handleChange(await backend.createSlab(slab));
  };

  useShortcuts(
    active && chain && drawing
      ? {
          Enter: () => {
            close();
          },
          Backspace: () => {
            setPoints(points.slice(0, -1));
          },
        }
      : {},
  );

  const startValues = presets === null ? "Decke" : `Decke: ${startValuesText(presets, units)}`;
  const ends = rule.points !== null && points.length + 1 >= rule.points;
  const next = rule.steps?.[points.length - 1] ?? (ends ? "Endpunkt" : "Nächsten Punkt");
  const step = chain
    ? "Nächsten Punkt klicken; Klick auf den ersten Punkt, Doppelklick oder Enter schließt den Umriss, Backspace nimmt den letzten Punkt zurück, Escape bricht ab."
    : method === "rectangle"
      ? "Gegenüberliegende Ecke klicken, Escape bricht ab."
      : `${next} klicken, Escape bricht ab.`;
  const hint = !active
    ? null
    : field !== null
      ? `${startValues}. Enter setzt den Punkt, Tab wechselt das Feld, Escape schließt das Feld.`
      : drawing
        ? `${startValues}. ${step}`
        : `${startValues}. ${rule.first ?? "Anfangspunkt"} klicken.`;

  const endPreview = typed?.preview ?? aidPreview;
  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...(planned?.walls ?? []).map(
        ({ start, end }): PreviewShape => ({ kind: "line", start: start.point, end: end.point }),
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
    infobox: active ? [methodField(method, (next) => {
      cancel();
      setMethod(next);
    })] : [],
    pointerTool: null,
    onPointer,
    onDoublePick: () => {
      close();
    },
    escape: () => clearTrack() || cancel(),
    cancel,
    start: () => {
      selection.clear();
    },
    takeLength: drawing ? (metres) => typing.open("length", lengthText(metres, units)) : null,
  };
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
