/*
 * The gestures of the floor plan as a pure state machine: from its state and one input (a
 * button pressed, the pointer moved, a button released, a click, a key, the wheel) it makes
 * the next state and what the viewport is to do, its intents (report the pointer, a pick or
 * a drag, move or zoom the view, show the hand). It knows neither the DOM nor three.js nor
 * the scene: the viewport hands it the place of the pointer in px and in project
 * coordinates, finds what a pick or a drag hits (see HitTest.ts) and reports it.
 */

import type { PointerHand } from "./PointerLayer";
import type { ProjectPoint, ViewportPointer } from "./ViewportTypes";

/** A press of the primary button that moves farther than this, in px, is a drag. */
const DRAG_PIXELS = 4;
/** Zoom per pixel the wheel turns: one notch of 100 px zooms by about 16 %. */
const ZOOM_PER_WHEEL_PIXEL = 0.0015;
/** Pixels per line, for a wheel that counts in lines. */
const WHEEL_LINE_PIXELS = 16;

/** The keys held with an input: Shift, Alt and Ctrl. */
export interface GestureKeys {
  readonly shift: boolean;
  readonly alt: boolean;
  readonly ctrl: boolean;
}

/** The pointer as the tools hear it, without the scale, which the viewport adds. */
export type GesturePointer = Omit<ViewportPointer, "pixelsPerMetre">;

/**
 * What the gestures know: whether Space is held, whether the pointer is over the view and
 * where it was last, the button moving the view, the press of the primary button and whether
 * the click after it is none.
 */
export interface GestureState {
  /** Whether Space is held: then the primary button moves the view. */
  readonly spaceHeld: boolean;
  /** Whether the pointer is over the view (then Space does nothing else, e.g. press a button). */
  readonly over: boolean;
  /** Where the last move put the pointer, in project coordinates; `null` outside. */
  readonly point: ProjectPoint | null;
  /** While a button moves the view: its pointer and where it was last, in px. */
  readonly pan: { readonly pointerId: number; readonly x: number; readonly y: number } | null;
  /**
   * While the primary button is down: its pointer, where it went down (in px and in project
   * coordinates), where the pointer was last, and whether it has become a drag.
   */
  readonly press: {
    readonly pointerId: number;
    readonly x: number;
    readonly y: number;
    readonly start: ProjectPoint;
    readonly end: ProjectPoint;
    readonly dragging: boolean;
  } | null;
  /** After a drag or moving the view with Space, the click the browser sends is none. */
  readonly swallowClick: boolean;
}

/** The gestures before anything happened. */
export const GESTURES_AT_REST: GestureState = {
  spaceHeld: false,
  over: false,
  point: null,
  pan: null,
  press: null,
  swallowClick: false,
};

/**
 * One input, as the browser reports it: `x`, `y` in px on the screen, `point` the project
 * point under the pointer, `null` where the view has none (e.g. before it has a size).
 */
export type GestureInput =
  | {
      readonly kind: "down";
      readonly pointerId: number;
      /** 0 the primary button, 1 the middle one. */
      readonly button: number;
      readonly x: number;
      readonly y: number;
      readonly point: ProjectPoint | null;
    }
  | ({
      readonly kind: "move";
      readonly pointerId: number;
      /** The buttons held, one bit each: 1 the primary button. */
      readonly buttons: number;
      readonly x: number;
      readonly y: number;
      readonly point: ProjectPoint | null;
    } & GestureKeys)
  | {
      /** `"cancel"`: the browser took the pointer away. */
      readonly kind: "up" | "cancel";
      readonly pointerId: number;
      readonly point: ProjectPoint | null;
      readonly shift: boolean;
    }
  | ({
      readonly kind: "click";
      readonly button: number;
      readonly point: ProjectPoint | null;
    } & GestureKeys)
  | {
      readonly kind: "doubleClick";
      readonly button: number;
      readonly point: ProjectPoint | null;
    }
  /** A right click, which would open the browser's menu. */
  | ({ readonly kind: "contextMenu"; readonly point: ProjectPoint | null } & GestureKeys)
  /** The pointer left the view. */
  | { readonly kind: "leave" }
  | {
      /** The wheel turned by `delta` (up below 0) in `unit`s; a page is `viewHeight` px. */
      readonly kind: "wheel";
      readonly delta: number;
      readonly unit: "pixel" | "line" | "page";
      readonly viewHeight: number;
    }
  | ({
      /** A key went down or up, anywhere in the window. */
      readonly kind: "key";
      /** The key as the browser names it, e.g. `" "` for Space or `"Alt"`. */
      readonly key: string;
      readonly down: boolean;
      /** Whether it was typed into an input field or while a dialog is open. */
      readonly inField: boolean;
    } & GestureKeys)
  /** The window lost the focus: it hears no key go up. */
  | { readonly kind: "blur" };

/** What the viewport is to do after an input, in this order. */
export type GestureIntent =
  /** The pointer drawn over the view moved to `point`, `null` where the view has none. */
  | { readonly kind: "pointerAt"; readonly point: ProjectPoint | null }
  /** The pointer drawn over the view left it. */
  | { readonly kind: "pointerLeft" }
  /** Report the pointer to the tools (`onPointer`). */
  | { readonly kind: "pointer"; readonly pointer: GesturePointer }
  /** Report the components under `point` (`onHover`), `null`: none. */
  | { readonly kind: "hover"; readonly point: ProjectPoint | null }
  /** Report what the click `pointer` hits (`onPick`). */
  | { readonly kind: "pick"; readonly pointer: GesturePointer }
  /**
   * Report a drag with the primary button (`onDrag`); once it `"end"`s, with the components
   * its rectangle touches and those it contains.
   */
  | {
      readonly kind: "drag";
      readonly drag: "move" | "end" | "cancel";
      readonly corners: readonly [ProjectPoint, ProjectPoint];
      readonly shift: boolean;
    }
  /** Report the double click at `point` (`onDoublePick`). */
  | { readonly kind: "doublePick"; readonly point: ProjectPoint }
  /** Report what the right click `pointer` hits (`onContextPick`). */
  | { readonly kind: "contextPick"; readonly pointer: GesturePointer }
  /** Zoom by `factor` (above 1: closer) so that the point under the pointer stays. */
  | { readonly kind: "zoom"; readonly factor: number }
  /** Keep the pointer `pointerId`, also beyond the element. */
  | { readonly kind: "capture"; readonly pointerId: number }
  /** The pointer `pointerId` starts moving the view: keep it, also beyond the element. */
  | { readonly kind: "panStart"; readonly pointerId: number }
  /** Move the view with the pointer, which moved by `dx`, `dy` px. */
  | { readonly kind: "pan"; readonly dx: number; readonly dy: number }
  /** Show the hand of moving the view, `null`: the pointer of the view again. */
  | { readonly kind: "hand"; readonly hand: PointerHand | null }
  /** The browser is not to do what it does with the input, e.g. scroll or press a button. */
  | { readonly kind: "preventDefault" };

/** The next state after `input` in `state`, and what the viewport is to do. */
export function gestureStep(
  state: GestureState,
  input: GestureInput,
): { state: GestureState; intents: GestureIntent[] } {
  const intents: GestureIntent[] = [];
  switch (input.kind) {
    case "down":
      if (input.button === 0 && state.spaceHeld) {
        // Moves the view; the click the browser sends on release is none.
        state = startPan({ ...state, swallowClick: true }, input, intents);
      } else if (input.button === 0) {
        state = {
          ...state,
          swallowClick: false,
          press:
            input.point === null
              ? null
              : {
                  pointerId: input.pointerId,
                  x: input.x,
                  y: input.y,
                  start: input.point,
                  end: input.point,
                  dragging: false,
                },
        };
      } else if (input.button === 1) {
        intents.push({ kind: "preventDefault" });
        state = startPan(state, input, intents);
      }
      break;
    case "move": {
      const { point } = input;
      const { pan } = state;
      state = { ...state, over: true, point };
      intents.push({ kind: "pointerAt", point });
      if (pan !== null && pan.pointerId === input.pointerId) {
        // The plan moves with the pointer.
        intents.push({ kind: "pan", dx: input.x - pan.x, dy: input.y - pan.y });
        state = { ...state, pan: { ...pan, x: input.x, y: input.y } };
      } else if (point !== null) {
        intents.push({ kind: "pointer", pointer: { kind: "move", point, ...keysOf(input) } });
        intents.push({ kind: "hover", point });
        state = followPress(state, input, point, intents);
      }
      break;
    }
    case "up":
    case "cancel":
      if (state.pan?.pointerId === input.pointerId) {
        state = { ...state, pan: null };
        intents.push(handOf(state));
      }
      state = endPress(state, input, input.kind === "up" ? "end" : "cancel", intents);
      break;
    case "click":
      if (state.swallowClick) {
        state = { ...state, swallowClick: false };
        break;
      }
      if (input.button === 0 && input.point !== null) {
        const pointer: GesturePointer = { kind: "click", point: input.point, ...keysOf(input) };
        intents.push({ kind: "pointer", pointer }, { kind: "pick", pointer });
      }
      break;
    case "doubleClick":
      // With Space held a double click opens nothing: it belongs to moving the view.
      if (input.button === 0 && !state.spaceHeld && input.point !== null) {
        intents.push({ kind: "doublePick", point: input.point });
      }
      break;
    case "contextMenu":
      if (input.point !== null) {
        const pointer: GesturePointer = { kind: "click", point: input.point, ...keysOf(input) };
        intents.push({ kind: "contextPick", pointer });
      }
      break;
    case "leave":
      state = { ...state, over: false, point: null };
      intents.push({ kind: "pointerLeft" }, { kind: "hover", point: null });
      break;
    case "key":
      state = followSpace(state, input, intents);
      followModifiers(state, input, intents);
      break;
    case "wheel": {
      const pixels =
        input.unit === "line"
          ? input.delta * WHEEL_LINE_PIXELS
          : input.unit === "page"
            ? input.delta * input.viewHeight
            : input.delta;
      intents.push({ kind: "zoom", factor: Math.exp(-pixels * ZOOM_PER_WHEEL_PIXEL) });
      break;
    }
    case "blur":
      state = { ...state, spaceHeld: false };
      intents.push(handOf(state));
      break;
  }
  return { state, intents };
}

/** Starts moving the view with the pointer that went down at `x`, `y` px. */
function startPan(
  state: GestureState,
  { pointerId, x, y }: Extract<GestureInput, { kind: "down" }>,
  intents: GestureIntent[],
): GestureState {
  state = { ...state, pan: { pointerId, x, y } };
  intents.push({ kind: "panStart", pointerId }, handOf(state));
  return state;
}

/** The hand for `state`: closed while the view moves, open while Space is held. */
function handOf(state: GestureState): GestureIntent {
  return { kind: "hand", hand: state.pan !== null ? "grabbing" : state.spaceHeld ? "grab" : null };
}

/**
 * Space, not typed into an input field or a dialog, makes the primary button move the view;
 * released anywhere, it no longer does (the focus may have gone into a field).
 */
function followSpace(
  state: GestureState,
  input: Extract<GestureInput, { kind: "key" }>,
  intents: GestureIntent[],
): GestureState {
  if (input.key !== " " || (input.down && input.inField)) {
    return state;
  }
  if (state.over && (input.down || state.spaceHeld)) {
    // Over the view Space is only the hand: it presses no focused button.
    intents.push({ kind: "preventDefault" });
  }
  state = { ...state, spaceHeld: input.down };
  intents.push(handOf(state));
  return state;
}

/**
 * Alt and Ctrl change what a click does (#199): the tools hear it as a move of the pointer
 * that stays where it is, so that the pointer follows without a move of the mouse.
 */
function followModifiers(
  state: GestureState,
  input: Extract<GestureInput, { kind: "key" }>,
  intents: GestureIntent[],
): void {
  if ((input.key !== "Alt" && input.key !== "Control") || !state.over) {
    return;
  }
  if (input.key === "Alt" && input.down) {
    // Alt alone would put the focus on the menu of the window.
    intents.push({ kind: "preventDefault" });
  }
  if (state.point !== null && state.pan === null) {
    const pointer: GesturePointer = { kind: "move", point: state.point, ...keysOf(input) };
    intents.push({ kind: "pointer", pointer });
  }
}

/**
 * Follows the press of the primary button to the pointer of `input` at `point`: once it has
 * moved more than {@link DRAG_PIXELS}, it is a drag, reported with every move.
 */
function followPress(
  state: GestureState,
  input: Extract<GestureInput, { kind: "move" }>,
  point: ProjectPoint,
  intents: GestureIntent[],
): GestureState {
  const press = state.press;
  if (press === null || press.pointerId !== input.pointerId) {
    return state;
  }
  if ((input.buttons & 1) === 0) {
    // Released where the viewport did not see it.
    return endPress(state, input, "end", intents);
  }
  if (!press.dragging && Math.hypot(input.x - press.x, input.y - press.y) <= DRAG_PIXELS) {
    return { ...state, press: { ...press, end: point } };
  }
  if (!press.dragging) {
    // Keeps the pointer while the rectangle grows, also beyond the element.
    intents.push({ kind: "capture", pointerId: input.pointerId });
  }
  intents.push({ kind: "drag", drag: "move", corners: [press.start, point], shift: input.shift });
  return { ...state, press: { ...press, end: point, dragging: true } };
}

/**
 * Ends the press of the primary button by the pointer of `input`. A drag reports how it
 * ended; the click the browser sends after the release is none.
 */
function endPress(
  state: GestureState,
  input: Extract<GestureInput, { kind: "move" | "up" | "cancel" }>,
  kind: "end" | "cancel",
  intents: GestureIntent[],
): GestureState {
  const press = state.press;
  if (press === null || press.pointerId !== input.pointerId) {
    return state;
  }
  if (!press.dragging) {
    return { ...state, press: null };
  }
  const corners = [press.start, input.point ?? press.end] as const;
  intents.push({ kind: "drag", drag: kind, corners, shift: input.shift });
  return { ...state, press: null, swallowClick: kind === "end" };
}

/** Only the keys of `input`. */
function keysOf({ shift, alt, ctrl }: GestureKeys): GestureKeys {
  return { shift, alt, ctrl };
}
