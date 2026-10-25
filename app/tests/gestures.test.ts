import { expect, test } from "vitest";

import {
  GESTURES_AT_REST,
  gestureStep,
  type GestureInput,
  type GestureIntent,
  type GestureKeys,
  type GestureState,
} from "../src/viewport/Gestures";
import type { ProjectPoint } from "../src/viewport";

/*
 * Die Gesten des Grundrisses (#246) als reine Zustandsmaschine: Eingaben in Client-Pixeln
 * mit dem Projektpunkt darunter, heraus kommen Absichten. Kein Viewport, kein jsdom, kein
 * WebGL. Im Test liegt der Projektpunkt (x, y) bei (100·x, −100·y) px.
 */

/** Runs `inputs` one after the other from `state`: the state after them and every intent. */
function run(
  inputs: readonly GestureInput[],
  state: GestureState = GESTURES_AT_REST,
): { state: GestureState; intents: GestureIntent[] } {
  const intents: GestureIntent[] = [];
  for (const input of inputs) {
    const step = gestureStep(state, input);
    state = step.state;
    intents.push(...step.intents);
  }
  return { state, intents };
}

/** The point at `x`, `y` px in the test. */
function at(x: number, y: number): { x: number; y: number; point: ProjectPoint } {
  return { x, y, point: { x: x / 100, y: -y / 100 } };
}

const NO_KEYS: GestureKeys = { shift: false, alt: false, ctrl: false };

function down(x: number, y: number, button = 0, pointerId = 1): GestureInput {
  return { kind: "down", pointerId, button, ...at(x, y) };
}

function move(x: number, y: number, keys = NO_KEYS, buttons = 1, pointerId = 1): GestureInput {
  return { kind: "move", pointerId, buttons, ...at(x, y), ...keys };
}

function up(x: number, y: number, shift = false, pointerId = 1): GestureInput {
  return { kind: "up", pointerId, point: at(x, y).point, shift };
}

function click(x: number, y: number, keys = NO_KEYS, button = 0): GestureInput {
  return { kind: "click", button, point: at(x, y).point, ...keys };
}

/** The kinds of the intents that report to the tools: pointer, picks, drags. */
function reported(intents: readonly GestureIntent[]): string[] {
  return intents.flatMap((intent) => {
    switch (intent.kind) {
      case "pointer":
        return [`pointer ${intent.pointer.kind}`];
      case "pick":
      case "contextPick":
      case "doublePick":
        return [intent.kind];
      case "drag":
        return [`drag ${intent.drag}`];
      default:
        return [];
    }
  });
}

test("a press that moves no more than 4 px is a click: moves of the pointer, then the click and the pick", () => {
  const { intents } = run([
    down(100, 100),
    move(103, 102),
    up(103, 102),
    click(103, 102, { shift: true, alt: false, ctrl: true }),
  ]);
  expect(reported(intents)).toEqual(["pointer move", "pointer click", "pick"]);
  const pointer = {
    kind: "click",
    point: { x: 1.03, y: -1.02 },
    shift: true,
    alt: false,
    ctrl: true,
  };
  expect(intents.filter((intent) => intent.kind === "pick")).toEqual([{ kind: "pick", pointer }]);
});

test("a press that moves farther than 4 px is a drag: it keeps the pointer, reports each move and its end, and the click after it is none", () => {
  const { intents, state } = run([
    down(100, 100),
    move(103, 102),
    move(105, 100),
    move(150, 160),
    up(150, 160, true),
    click(150, 160),
  ]);
  expect(reported(intents)).toEqual([
    "pointer move",
    "pointer move",
    "drag move",
    "pointer move",
    "drag move",
    "drag end",
  ]);
  const start = { x: 1, y: -1 };
  expect(intents.filter((intent) => intent.kind === "drag" || intent.kind === "capture")).toEqual([
    { kind: "capture", pointerId: 1 },
    { kind: "drag", drag: "move", corners: [start, { x: 1.05, y: -1 }], shift: false },
    { kind: "drag", drag: "move", corners: [start, { x: 1.5, y: -1.6 }], shift: false },
    { kind: "drag", drag: "end", corners: [start, { x: 1.5, y: -1.6 }], shift: true },
  ]);
  // Only the one click after the drag is none.
  expect(state.swallowClick).toBe(false);
  expect(reported(gestureStep(state, click(150, 160)).intents)).toEqual(["pointer click", "pick"]);
});

function key(name: string, down: boolean, inField = false, keys = NO_KEYS): GestureInput {
  return { kind: "key", key: name, down, inField, ...keys };
}

test("with Space held over the view the primary button moves it with a hand: no pointer, no pick, no drag, also not the click and double click after", () => {
  const over = run([move(100, 100, NO_KEYS, 0)]).state;
  const { intents, state } = run(
    [
      key(" ", true),
      down(100, 100),
      move(130, 90),
      move(160, 80),
      up(160, 80),
      click(160, 80),
      { kind: "doubleClick", button: 0, point: at(160, 80).point },
      key(" ", false),
    ],
    over,
  );
  expect(reported(intents)).toEqual([]);
  expect(intents.filter((intent) => intent.kind !== "pointerAt")).toEqual([
    // Space presses no focused button.
    { kind: "preventDefault" },
    { kind: "hand", hand: "grab" },
    { kind: "panStart", pointerId: 1 },
    { kind: "hand", hand: "grabbing" },
    { kind: "pan", dx: 30, dy: -10 },
    { kind: "pan", dx: 30, dy: -10 },
    { kind: "hand", hand: "grab" },
    { kind: "preventDefault" },
    { kind: "hand", hand: null },
  ]);
  expect(state.spaceHeld).toBe(false);
  expect(reported(gestureStep(state, click(160, 80)).intents)).toEqual(["pointer click", "pick"]);
});

test("the middle button moves the view without Space; the browser does not scroll, and the press of the primary button after it is a click again", () => {
  const { intents } = run([
    down(100, 100, 1),
    move(90, 120, NO_KEYS, 4),
    up(90, 120),
    down(90, 120),
    up(90, 120),
    click(90, 120),
  ]);
  expect(intents.filter((intent) => intent.kind !== "pointerAt")).toEqual([
    { kind: "preventDefault" },
    { kind: "panStart", pointerId: 1 },
    { kind: "hand", hand: "grabbing" },
    { kind: "pan", dx: -10, dy: 20 },
    { kind: "hand", hand: null },
    { kind: "pointer", pointer: { kind: "click", point: { x: 0.9, y: -1.2 }, ...NO_KEYS } },
    { kind: "pick", pointer: { kind: "click", point: { x: 0.9, y: -1.2 }, ...NO_KEYS } },
  ]);
});

test("Space typed into an input field or a dialog is no hand; released anywhere, the hand is gone; away from the view it keeps what Space does", () => {
  const over = run([move(100, 100, NO_KEYS, 0)]).state;
  expect(gestureStep(over, key(" ", true, true)).intents).toEqual([]);
  const held = run([key(" ", true)], GESTURES_AT_REST);
  expect(held.intents).toEqual([{ kind: "hand", hand: "grab" }]);
  expect(gestureStep(held.state, key(" ", false, true)).intents).toEqual([
    { kind: "hand", hand: null },
  ]);
  expect(gestureStep(held.state, { kind: "blur" })).toEqual({
    state: GESTURES_AT_REST,
    intents: [{ kind: "hand", hand: null }],
  });
});

test("Alt and Ctrl over the view move the pointer where it is, so that it follows without a move of the mouse; Alt does not open the menu of the window", () => {
  const over = run([move(100, 100, NO_KEYS, 0)]).state;
  const alt = { shift: false, alt: true, ctrl: false };
  expect(gestureStep(over, key("Alt", true, false, alt)).intents).toEqual([
    { kind: "preventDefault" },
    { kind: "pointer", pointer: { kind: "move", point: { x: 1, y: -1 }, ...alt } },
  ]);
  expect(gestureStep(over, key("Control", false)).intents).toEqual([
    { kind: "pointer", pointer: { kind: "move", point: { x: 1, y: -1 }, ...NO_KEYS } },
  ]);
  // Away from the view, and while it moves, nothing.
  expect(gestureStep(GESTURES_AT_REST, key("Alt", true, false, alt)).intents).toEqual([]);
  const panning = run([down(100, 100, 1)], over).state;
  expect(gestureStep(panning, key("Control", true)).intents).toEqual([]);
});

test("once the pointer leaves the view, it is gone and over no component; Space then presses what it presses", () => {
  const { state, intents } = run([move(100, 100, NO_KEYS, 0), { kind: "leave" }]);
  expect(intents.slice(-2)).toEqual([{ kind: "pointerLeft" }, { kind: "hover", point: null }]);
  expect(gestureStep(state, key(" ", true)).intents).toEqual([{ kind: "hand", hand: "grab" }]);
});

test("a right click reports the component under the pointer as a context pick, no pointer and no pick", () => {
  const ctrl = { shift: false, alt: false, ctrl: true };
  const { intents } = run([{ kind: "contextMenu", point: at(120, 80).point, ...ctrl }]);
  expect(intents).toEqual([
    { kind: "contextPick", pointer: { kind: "click", point: { x: 1.2, y: -0.8 }, ...ctrl } },
  ]);
});

test("the wheel zooms: a notch of 100 px by about 16 %, lines of 16 px and pages of the view's height; down zooms out", () => {
  const zoom = (input: Partial<Extract<GestureInput, { kind: "wheel" }>>) => {
    const wheel: GestureInput = {
      kind: "wheel",
      delta: 0,
      unit: "pixel",
      viewHeight: 600,
      ...input,
    };
    const [intent] = gestureStep(GESTURES_AT_REST, wheel).intents;
    return intent?.kind === "zoom" ? intent.factor : null;
  };
  expect(zoom({ delta: -100 })).toBeCloseTo(1.1618, 4);
  expect(zoom({ delta: 100 })).toBeCloseTo(0.8607, 4);
  // Three lines are 48 px, one page 600 px.
  expect(zoom({ delta: -3, unit: "line" })).toBeCloseTo(1.07466, 5);
  expect(zoom({ delta: 1, unit: "page" })).toBeCloseTo(0.40657, 5);
});

test("a drag the browser takes away is cancelled, and the click after it is not swallowed; one released beyond the view ends at the next move", () => {
  const dragging = run([down(100, 100), move(200, 100)]).state;
  const cancelled = run([{ kind: "cancel", pointerId: 1, point: null, shift: false }], dragging);
  expect(cancelled.intents).toEqual([
    { kind: "drag", drag: "cancel", corners: [{ x: 1, y: -1 }, { x: 2, y: -1 }], shift: false },
  ]);
  expect(cancelled.state.swallowClick).toBe(false);
  const released = run([move(250, 100, NO_KEYS, 0)], dragging);
  expect(reported(released.intents)).toEqual(["pointer move", "drag end"]);
  expect(released.state.press).toBeNull();
  expect(released.state.swallowClick).toBe(true);
});
