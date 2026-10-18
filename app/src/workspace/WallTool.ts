import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import type { ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAction, useLayoutContract } from "../layout/contract";
import type { PreviewLine, ProjectPoint, ViewportPointer } from "../viewport";

/**
 * Thickness of a new wall in metres. Fixed in M1 (confirmed in #15); M3 takes it from the
 * presets of the tool.
 */
export const WALL_THICKNESS = 0.24;
/** Height of a new wall above its Base Storey in metres; like {@link WALL_THICKNESS}. */
export const WALL_HEIGHT = 2.8;

/** The id of the wall tool's action with the layout contract. */
const WALL_TOOL_ACTION = "wall-tool";

/** What the wall tool gives the floor plan. */
export interface WallTool {
  /** Whether the tool is on. Then a click in the plan is a point of a wall, not a pick. */
  readonly active: boolean;
  /** The axis of the wall being drawn, from its first point to the pointer; or `null`. */
  readonly preview: PreviewLine | null;
  /** Hands the tool the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
}

/**
 * The wall tool of the floor plan of the Storey `storeyId`, outside the viewport: it turns
 * two clicks into „Wand anlegen“ through `BackendClient`. While the calling component is
 * mounted, it offers itself as the action „Wand“ (on or off) and listens to the keys: W
 * switches it on, Escape drops the first point of a wall or, without one, switches it off.
 * Keys typed into an input field or in a dialog are left alone, as are those with Ctrl,
 * Alt or Meta.
 *
 * Its states: off → ready → first point → (second click) „Wand anlegen“ → ready again; it
 * stays on after a wall. Both points are rounded to millimetres. Every wall gets the
 * Storey `storeyId` and the start values {@link WALL_THICKNESS} and {@link WALL_HEIGHT},
 * which the hint text of the status bar names while the tool is on. The state of the
 * project after the change goes to `onChanged`, so the new wall appears at once; a wall
 * the kernel blocks, or an error of the backend, goes to `notify` with the message of
 * the core.
 */
export function useWallTool({
  storeyId,
  onChanged,
  notify,
}: {
  storeyId: string;
  onChanged: (state: ProjectState) => void;
  notify: (message: string) => void;
}): WallTool {
  const backend = useBackend();
  const contract = useLayoutContract();
  const [active, setActive] = useState(false);
  // The first point of the wall being drawn, and the pointer since.
  const [first, setFirst] = useState<ProjectPoint | null>(null);
  const [pointer, setPointer] = useState<ProjectPoint | null>(null);
  const drawing = first !== null;

  const switchTo = useCallback((on: boolean) => {
    setActive(on);
    setFirst(null);
    setPointer(null);
  }, []);

  useAction({
    id: WALL_TOOL_ACTION,
    label: "Wand",
    title: "Wand (W)",
    pressed: active,
    run: () => switchTo(!active),
  });

  // The latest handler of the keys, so the listener stays the same.
  const keyDown = useRef<(event: KeyboardEvent) => void>(() => {});
  useLayoutEffect(() => {
    keyDown.current = (event) => {
      if (event.ctrlKey || event.altKey || event.metaKey || leavesKeysAlone(event.target)) {
        return;
      }
      if (event.key === "w" || event.key === "W") {
        if (!active) {
          switchTo(true);
        }
      } else if (event.key === "Escape") {
        if (drawing) {
          setFirst(null);
          setPointer(null);
        } else if (active) {
          switchTo(false);
        }
      }
    };
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => keyDown.current(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);

  // While the tool is on, the hint text names the start values and the next step.
  useEffect(() => {
    if (!active) {
      return;
    }
    const startValues = `Wand: Dicke ${WALL_THICKNESS.toFixed(2)} m · Höhe ${WALL_HEIGHT.toFixed(2)} m`;
    contract.setStatus(
      "hint",
      drawing
        ? `${startValues}. Endpunkt klicken, Escape bricht ab.`
        : `${startValues}. Anfangspunkt klicken.`,
    );
    return () => contract.setStatus("hint", null);
  }, [contract, active, drawing]);

  async function createWall(start: ProjectPoint, end: ProjectPoint): Promise<void> {
    const result = await backend.createWall({
      baseStorey: storeyId,
      start: [start.x, start.y],
      end: [end.x, end.y],
      thickness: WALL_THICKNESS,
      height: WALL_HEIGHT,
    });
    if (result.status === "error") {
      notify(result.error.message);
      return;
    }
    onChanged(result.data.state);
    if (result.data.status === "blocked" && result.data.message !== null) {
      notify(result.data.message);
    }
  }

  const onPointer = (event: ViewportPointer) => {
    if (!active) {
      return;
    }
    const point = roundToMillimetres(event.point);
    if (event.kind === "move") {
      if (drawing) {
        setPointer(point);
      }
      return;
    }
    if (first === null) {
      setFirst(point);
      setPointer(point);
      return;
    }
    // Ready for the next wall at once, while the backend creates this one.
    setFirst(null);
    setPointer(null);
    void createWall(first, point);
  };

  const preview = useMemo(
    () => (first === null || pointer === null ? null : { start: first, end: pointer }),
    [first, pointer],
  );
  return { active, preview, onPointer };
}

/** `point` rounded to millimetres, without −0. */
export function roundToMillimetres(point: ProjectPoint): ProjectPoint {
  const round = (metres: number) => Math.round(metres * 1000) / 1000 || 0;
  return { x: round(point.x), y: round(point.y) };
}

/**
 * Whether keys typed at `target` belong to it and are no shortcuts: in an input field,
 * and in a dialog, which keeps the rest of the UI out of reach while it is open.
 */
function leavesKeysAlone(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  return target.isContentEditable || target.closest("input, textarea, select, dialog") !== null;
}
