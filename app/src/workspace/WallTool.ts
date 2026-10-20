import { useEffect, useMemo, useRef, useState } from "react";

import type {
  BackendClient,
  ParameterDefinition,
  ParameterSetting,
  ProjectUnits,
  SceneWall,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { leavesKeysAlone } from "../shortcuts/useShortcuts";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { drawingAid, SNAP_PIXELS, type ConnectedPoint, type DrawingAid } from "./DrawingAid";
import { lengthSymbol, lengthText, parseLength, parseNumber, useUnits } from "./Units";

/** What the wall tool gives the tools of the floor plan. */
export interface WallTool {
  /** The preview: the axis of the wall being drawn, from its first point to the pointer. */
  readonly preview: readonly PreviewShape[];
  /** While the tool is on, what the hint text says: the start values and the next step. */
  readonly hint: string | null;
  /**
   * While a wall is being drawn, its length and angle up to the pointer as text for the
   * status bar (Live-Anzeige), e.g. „3.50 m · 90.0°“; `null` otherwise.
   */
  readonly live: string | null;
  /**
   * While a wall is being drawn and a length is typed, the Eingabefeld am Zeiger (see
   * {@link PointerField}); `null` otherwise.
   */
  readonly field: PointerField | null;
  /** Hands the tool the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /** Drops the first point of the wall being drawn. Whether there was one. */
  readonly cancel: () => boolean;
  /** Loads the Werkzeug-Voreinstellungen anew, e.g. after they were saved. */
  readonly reloadPresets: () => void;
}

/**
 * The Eingabefeld am Zeiger of the wall being drawn: its texts for length and angle, which
 * of both has the focus and which is marked invalid, and what its keys do.
 */
export interface PointerField {
  /**
   * The length as typed, in the length unit of the project; it may be a sum (see
   * {@link parseLength}).
   */
  readonly length: string;
  /** The angle as typed, in degrees counter-clockwise from +x; empty: the pointer's direction. */
  readonly angle: string;
  /** Which of both fields has the focus. */
  readonly focus: "length" | "angle";
  /** Which of both fields Enter found invalid, until it is changed. */
  readonly invalid: { readonly length: boolean; readonly angle: boolean };
  readonly onLengthChange: (text: string) => void;
  readonly onAngleChange: (text: string) => void;
  /** Tab: the focus to the other field. */
  readonly onTab: () => void;
  /** Enter: creates the wall like a click, or marks what is invalid and creates nothing. */
  readonly onEnter: () => void;
  /** Escape: closes the field; the wall hangs on at the pointer. */
  readonly onEscape: () => void;
}

/** The state of the Eingabefeld am Zeiger, without what its keys do. */
type FieldState = Pick<PointerField, "length" | "angle" | "focus" | "invalid">;

/** The keys that open the Eingabefeld am Zeiger while a wall is being drawn. */
const OPENING_KEY = /^[0-9(\-−]$/;

/**
 * How near a typed end point must lie to a wall end, the middle or the reference line of a
 * wall for it to snap there (Verknüpfung), in metres: the typed values stay exact.
 */
const TYPED_SNAP_METRES = 0.001;

/** The presets of the wall and the parameter list, which names their Assemblies. */
interface Presets {
  readonly parameters: readonly ParameterSetting[];
  readonly list: readonly ParameterDefinition[];
}

/**
 * The wall tool of the floor plan of the Storey `storeyId`, outside the viewport: while
 * `active`, it turns two clicks into „Wand anlegen“ through `BackendClient`. Which tool is
 * on, and the keys, are up to the tools of the floor plan (see `useTools`).
 *
 * Its states: ready → first point → (second click) „Wand anlegen“ → ready again; it stays
 * on after a wall. Both points are rounded to millimetres, unless the pointer is within the
 * snap radius of an end of one of `walls` (see {@link drawingAid}): then the point is
 * exactly that end, the preview shows it with the snap marker of the drawing aid, before the
 * first point too, and the new wall is connected there to that end
 * and the ends already connected to it (Verknüpfung). While a wall is being drawn, the
 * drawing aid gives its length and angle up to the point set (Live-Anzeige), as a label at
 * that point in the preview and as {@link WallTool.live} for the status bar. Within the
 * snap radius of the reference line of a wall, between its ends, the point lies exactly on
 * the line, and the new wall is connected there to the body of that wall (T). Beside both,
 * the direction from the first point snaps onto the axes of the plan and onto straight
 * walls, parallel or at right angles, with a guide line, unless Alt is held
 * (Winkel-Einrasten, see {@link drawingAid}). Every wall gets the Storey
 * `storeyId` and the Werkzeug-Voreinstellungen of the wall as its parameters, which the tool loads
 * whenever it is switched on and with {@link WallTool.reloadPresets}; its hint names their
 * thickness or Assembly and height in the units of the project. The answer of the backend
 * goes to `handleChange`, so the new wall appears at once, and a wall the kernel blocks, a
 * preset that fell back, or an error of the backend, shows its message.
 *
 * While a wall is being drawn, typing a digit, a minus or a bracket outside any input field
 * opens the Eingabefeld am Zeiger ({@link WallTool.field}) with that key as the length; Tab
 * goes to the angle. The end point lies at the typed length from the first point, in the
 * typed angle or, without one, in the direction of the pointer; the preview and the
 * Live-Anzeige show it at once. Lying on a wall end (or the middle or the reference line of a
 * wall) within {@link TYPED_SNAP_METRES}, it snaps there like a click. Enter creates the wall
 * like a click, unless a value is no number or the length is 0: then that field is marked
 * and nothing is created. Escape closes the field only, and the wall hangs on at the pointer.
 */
export function useWallTool({
  active,
  storeyId,
  walls,
  snapping,
  handleChange,
}: {
  active: boolean;
  storeyId: string;
  /** The walls of the Storey, whose ends the points snap to. */
  walls: readonly SceneWall[];
  /** Whether the snap is on (Schalter „Fang“, see {@link drawingAid}). */
  snapping: boolean;
  handleChange: ChangeHandler;
}): WallTool {
  const backend = useBackend();
  const units = useUnits();
  // The first point of the wall being drawn, and the pointer since.
  const [first, setFirst] = useState<ConnectedPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  // The shapes of the drawing aid at the pointer, e.g. the snap marker, and its live display.
  const [aidPreview, setAidPreview] = useState<readonly PreviewShape[]>([]);
  const [live, setLive] = useState<string | null>(null);
  const [field, setField] = useState<FieldState | null>(null);
  // The last pointer, for the drawing aid once a typed wall is created.
  const lastPointer = useRef<ViewportPointer | null>(null);
  const drawing = first !== null;
  const [reloads, setReloads] = useState(0);
  const [presets, setPresets] = useState<Presets | null>(null);
  // The presets being loaded, which the next wall waits for.
  const loading = useRef<Promise<Presets> | null>(null);
  // The presets once loaded, until they are loaded anew.
  const loadedPresets = useRef<Presets | null>(null);

  useEffect(() => {
    if (!active) {
      return;
    }
    let current = true;
    const load = loadPresets(backend);
    loading.current = load;
    loadedPresets.current = null;
    void load.then((loaded) => {
      if (current) {
        loadedPresets.current = loaded;
        setPresets(loaded);
      }
    });
    return () => {
      current = false;
    };
  }, [active, reloads, backend]);

  const cancel = () => {
    setFirst(null);
    setPointer(null);
    setField(null);
    // Without a first point, the angle snap does not show.
    setAidPreview((shapes) => shapes.filter((shape) => shape.kind !== "guideLine"));
    return drawing;
  };

  // Switched off, the tool shows nothing at the pointer.
  useEffect(() => {
    if (!active) {
      setAidPreview([]);
    }
  }, [active]);

  // Typing opens the field while a wall is being drawn and none is open.
  const opens = active && drawing && field === null;
  useEffect(() => {
    if (!opens) {
      return;
    }
    const listener = (event: KeyboardEvent) => {
      if (
        event.ctrlKey ||
        event.altKey ||
        event.metaKey ||
        !OPENING_KEY.test(event.key) ||
        leavesKeysAlone(event.target)
      ) {
        return;
      }
      // The key is the start of the length, not typed a second time into the field.
      event.preventDefault();
      setField({
        length: event.key,
        angle: "",
        focus: "length",
        invalid: { length: false, angle: false },
      });
    };
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, [opens]);

  // The end point the typed values set, with the drawing aid at it, or `null` if they set
  // none: no length, a length of 0 or no number as angle.
  const typed = useMemo((): DrawingAid | null => {
    if (field === null || first === null) {
      return null;
    }
    const length = parseLength(field.length, units);
    const typedAngle = field.angle.trim() === "" ? undefined : parseNumber(field.angle);
    if (length === null || length === 0 || typedAngle === null) {
      return null;
    }
    const origin = first.point;
    const radians =
      typedAngle === undefined
        ? pointer === null || (pointer.x === origin.x && pointer.y === origin.y)
          ? 0
          : Math.atan2(pointer.y - origin.y, pointer.x - origin.x)
        : (typedAngle * Math.PI) / 180;
    const end = {
      x: origin.x + length * Math.cos(radians),
      y: origin.y + length * Math.sin(radians),
    };
    // Like a click at the end point, without the angle snap, which would move it.
    return drawingAid({
      pointer: {
        kind: "click",
        point: end,
        shift: false,
        alt: true,
        pixelsPerMetre: SNAP_PIXELS / TYPED_SNAP_METRES,
      },
      walls,
      origin,
      snapping,
      units,
    });
  }, [field, first, pointer, walls, snapping, units]);

  const startValues = presets === null ? "Wand" : `Wand: ${startValuesText(presets, units)}`;
  const hint = !active
    ? null
    : field !== null && drawing
      ? `${startValues}. Enter legt die Wand an, Tab wechselt zum Winkel, Escape schließt das Feld.`
      : drawing
        ? `${startValues}. Endpunkt klicken, Escape bricht ab.`
        : `${startValues}. Anfangspunkt klicken.`;

  async function createWall(start: ConnectedPoint, end: ConnectedPoint): Promise<void> {
    // Sent at once with the presets shown, else once they are there.
    const loaded = loadedPresets.current ?? (await (loading.current ?? loadPresets(backend)));
    handleChange(
      await backend.createWall({
        baseStorey: storeyId,
        start: [start.point.x, start.point.y],
        end: [end.point.x, end.point.y],
        parameters: [...loaded.parameters],
        connections: {
          start: [...start.connections],
          end: [...end.connections],
          ...(start.bodies?.length ? { startOnBody: [...start.bodies] } : {}),
          ...(end.bodies?.length ? { endOnBody: [...end.bodies] } : {}),
        },
      }),
    );
  }

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    lastPointer.current = event;
    const aid = drawingAid({ pointer: event, walls, origin: first?.point, snapping, units });
    const { point } = aid;
    setAidPreview(aid.preview);
    setLive(aid.live?.text ?? null);
    if (event.kind === "move") {
      if (drawing) {
        setPointer(point.point);
      }
      return;
    }
    if (first === null) {
      setFirst(point);
      setPointer(point.point);
      return;
    }
    finish(first, point);
  };

  /**
   * Creates the wall from `start` to `end`. Ready for the next wall at once, while the
   * backend creates this one: without a first point, the angle snap does not show.
   */
  const finish = (start: ConnectedPoint, end: ConnectedPoint) => {
    setFirst(null);
    setPointer(null);
    setField(null);
    const last = lastPointer.current;
    setAidPreview(last === null ? [] : drawingAid({ pointer: last, walls, snapping }).preview);
    void createWall(start, end);
  };

  const pointerField: PointerField | null =
    field === null || !active || first === null
      ? null
      : {
          ...field,
          onLengthChange: (text) =>
            setField({ ...field, length: text, invalid: { ...field.invalid, length: false } }),
          onAngleChange: (text) =>
            setField({ ...field, angle: text, invalid: { ...field.invalid, angle: false } }),
          onTab: () => setField({ ...field, focus: field.focus === "length" ? "angle" : "length" }),
          onEnter: () => {
            if (typed !== null) {
              finish(first, typed.point);
              return;
            }
            const length = parseLength(field.length, units);
            setField({
              ...field,
              invalid: {
                length: length === null || length === 0,
                angle: field.angle.trim() !== "" && parseNumber(field.angle) === null,
              },
            });
          },
          onEscape: () => setField(null),
        };

  // The end point the typed values set stands for the pointer in the preview.
  const end = typed?.point.point ?? pointer;
  const endPreview = typed?.preview ?? aidPreview;
  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...(first === null || end === null
        ? []
        : [{ kind: "line", start: first.point, end } as const]),
      // Length and angle only while a wall is being drawn.
      ...endPreview.filter((shape) => drawing || shape.kind !== "label"),
    ],
    [first, end, endPreview, drawing],
  );
  return {
    preview,
    hint,
    live: drawing && active ? (typed?.live?.text ?? live) : null,
    field: pointerField,
    onPointer,
    cancel,
    reloadPresets: () => setReloads((count) => count + 1),
  };
}

/**
 * The presets of the wall and its parameter list from `backend`; none if the backend has
 * none, so the kernel decides.
 */
async function loadPresets(backend: BackendClient): Promise<Presets> {
  const [parameters, list] = await Promise.all([
    backend.toolPresets("wall"),
    backend.parameterList("wall"),
  ]);
  return {
    parameters: parameters.status === "ok" ? parameters.data : [],
    list: list.status === "ok" ? list.data : [],
  };
}

/**
 * The start values of the hint, e.g. „Dicke 0.24 m · Höhe 2.80 m“ or „Aufbau Innenwand ·
 * Höhe 2.80 m“, lengths in `units`.
 */
function startValuesText(presets: Presets, units: ProjectUnits): string {
  const value = (key: string) => presets.parameters.find((setting) => setting.key === key)?.value;
  const length = (key: string) => {
    const metres = value(key);
    return typeof metres === "number" ? `${lengthText(metres, units)} ${lengthSymbol(units)}` : "–";
  };
  let structure: string;
  if (value("structure") === "assembly") {
    const id = value("assemblyRef");
    const option = presets.list
      .find((parameter) => parameter.key === "assemblyRef")
      ?.options.find((candidate) => candidate.value === id);
    structure = `Aufbau ${option?.label ?? String(id ?? "–")}`;
  } else {
    structure = `Dicke ${length("thickness")}`;
  }
  return `${structure} · Höhe ${length("height")}`;
}
