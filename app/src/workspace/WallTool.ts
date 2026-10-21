import { useEffect, useMemo, useRef, useState } from "react";

import type {
  BackendClient,
  ErrorMessage,
  ParameterDefinition,
  ParameterSetting,
  Result,
  ProjectUnits,
  SceneWall,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { PreviewShape, ProjectPoint, ViewportPointer } from "../viewport";
import type { ChangeHandler } from "./Changes";
import { drawingAid, type ConnectedPoint } from "./DrawingAid";
import type { InputAids } from "./InputAids";
import { usePointerField, type PointerField } from "./PointerField";
import { lengthSymbol, lengthText, useUnits } from "./Units";

export type { PointerField } from "./PointerField";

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
  /** The Werkzeug-Voreinstellungen the next wall takes, once loaded; `null` before. */
  readonly presets: WallPresets | null;
  /**
   * Saves `settings` into the Werkzeug-Voreinstellungen (`saveToolPresets`, no change to the
   * project and no Undo Step) and, once saved, loads them anew; resolves with the answer of
   * `saveToolPresets` once the new presets are shown.
   */
  readonly savePresets: (settings: ParameterSetting[]) => Promise<Result<null, ErrorMessage>>;
}

/** The presets of the wall and the parameter list, which names their Assemblies. */
export interface WallPresets {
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
 * whenever it is switched on, with {@link WallTool.reloadPresets} and after
 * {@link WallTool.savePresets}; its hint names their
 * thickness or Assembly and height in the units of the project. The answer of the backend
 * goes to `handleChange`, so the new wall appears at once, and a wall the kernel blocks, a
 * preset that fell back, or an error of the backend, shows its message.
 *
 * While a wall is being drawn, typing a digit, a minus or a bracket outside any input field
 * opens the Eingabefeld am Zeiger ({@link WallTool.field}) with that key as the length; Tab
 * goes to the angle. The end point lies at the typed length from the first point, in the
 * typed angle or, without one, in the direction of the pointer; the preview and the
 * Live-Anzeige show it at once. Lying on a wall end (or the middle or the reference line of a
 * wall) within 1 mm, it snaps there like a click (see {@link usePointerField}). Enter creates
 * the wall like a click, unless a value is no number or the length is 0: then that field is
 * marked and nothing is created. Escape closes the field only, and the wall hangs on at the
 * pointer.
 */
export function useWallTool({
  active,
  storeyId,
  walls,
  aids,
  handleChange,
}: {
  active: boolean;
  storeyId: string;
  /** The walls of the Storey, whose ends the points snap to. */
  walls: readonly SceneWall[];
  /** The state of the input aids (Eingabehilfen), handed on unchanged to {@link drawingAid}. */
  aids: InputAids;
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
  // The last pointer, for the drawing aid once a typed wall is created.
  const lastPointer = useRef<ViewportPointer | null>(null);
  const drawing = first !== null;
  const [reloads, setReloads] = useState(0);
  const [presets, setPresets] = useState<WallPresets | null>(null);
  // The presets being loaded, which the next wall waits for.
  const loading = useRef<Promise<WallPresets> | null>(null);
  // The presets once loaded, until they are loaded anew.
  const loadedPresets = useRef<WallPresets | null>(null);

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
    typing.close();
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

  // The tracker; Enter sets the first point or creates the wall like a click at the typed point.
  const typing = usePointerField({
    active,
    origin: active && first !== null ? first.point : null,
    pointer,
    walls,
    aids,
    onEnter: (typed) => {
      if (first !== null) {
        finish(first, typed.point);
      } else {
        begin(typed.point);
      }
    },
  });
  const { typed, field } = typing;

  const startValues = presets === null ? "Wand" : `Wand: ${startValuesText(presets, units)}`;
  const hint = !active
    ? null
    : field !== null && drawing
      ? `${startValues}. Enter legt die Wand an, Tab wechselt das Feld, Escape schließt das Feld.`
      : field !== null
        ? `${startValues}. Enter setzt den Anfangspunkt, Tab wechselt das Feld, Escape schließt das Feld.`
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
    const aid = drawingAid({ pointer: event, walls, origin: first?.point, aids, units });
    const { point } = aid;
    setAidPreview(aid.preview);
    setLive(aid.live?.text ?? null);
    if (event.kind === "move") {
      setPointer(point.point);
      return;
    }
    if (first === null) {
      begin(point);
      return;
    }
    finish(first, point);
  };

  /** Sets `point` as the first point of the wall; the tracker closes. */
  const begin = (point: ConnectedPoint) => {
    setFirst(point);
    setPointer(point.point);
    typing.close();
  };

  /**
   * Creates the wall from `start` to `end`. Ready for the next wall at once, while the
   * backend creates this one: without a first point, the angle snap does not show.
   */
  const finish = (start: ConnectedPoint, end: ConnectedPoint) => {
    setFirst(null);
    setPointer(null);
    typing.close();
    const last = lastPointer.current;
    setAidPreview(last === null ? [] : drawingAid({ pointer: last, walls, aids }).preview);
    void createWall(start, end);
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
    field,
    onPointer,
    cancel,
    reloadPresets: () => setReloads((count) => count + 1),
    presets,
    savePresets: async (settings) => {
      const saved = await backend.saveToolPresets("wall", settings);
      if (saved.status === "ok") {
        const load = loadPresets(backend);
        loading.current = load;
        loadedPresets.current = null;
        const loaded = await load;
        if (loading.current === load) {
          loadedPresets.current = loaded;
        }
        setPresets(loaded);
      }
      return saved;
    },
  };
}

/**
 * The presets of the wall and its parameter list from `backend`; none if the backend has
 * none, so the kernel decides.
 */
async function loadPresets(backend: BackendClient): Promise<WallPresets> {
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
function startValuesText(presets: WallPresets, units: ProjectUnits): string {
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
