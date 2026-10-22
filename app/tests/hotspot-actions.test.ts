import { expect, test, vi } from "vitest";

import type { ViewportHotspot, ViewportPointer } from "../src/viewport";
import {
  offeredActions,
  startHotspotAction,
  type HotspotActions,
} from "../src/workspace/HotspotActions";

const CLICK: ViewportPointer = {
  kind: "click",
  point: { x: 2, y: 0 },
  shift: false,
  alt: false,
  ctrl: false,
  pixelsPerMetre: 100,
};
const BODY: ViewportHotspot = { kind: "body", entityId: "wall-001" };

/** A table with `body` as the actions on a body and an action that starts nothing elsewhere. */
function table(body: HotspotActions["body"]): HotspotActions {
  const none = { name: "Nichts", shortcut: null, refusal: () => null, start: () => {} };
  return { body, endpoint: [none], referenceLine: [none] };
}

test("a click on a hotspot starts the first of its actions, from the click", () => {
  const move = vi.fn();
  const rotate = vi.fn();
  const actions = table([
    { name: "Verschieben", shortcut: null, refusal: () => null, start: move },
    { name: "Drehen", shortcut: "Ctrl+E", refusal: () => null, start: rotate },
  ]);

  expect(startHotspotAction(actions, CLICK, BODY)).toBe(true);

  expect(move).toHaveBeenCalledWith(CLICK, BODY);
  expect(rotate).not.toHaveBeenCalled();
});

test("an action marked as not possible does not start", () => {
  const move = vi.fn();
  const actions = table([
    {
      name: "Verschieben",
      shortcut: null,
      refusal: () => "Gesperrte Wände lassen sich nicht verschieben.",
      start: move,
    },
  ]);

  expect(startHotspotAction(actions, CLICK, BODY)).toBe(false);

  expect(move).not.toHaveBeenCalled();
});

test("the actions offered on a hotspot carry name, shortcut, whether possible and why not", () => {
  const rotate = vi.fn();
  const refused = vi.fn();
  const actions = table([
    { name: "Verschieben", shortcut: null, refusal: () => null, start: () => {} },
    { name: "Drehen", shortcut: "Ctrl+E", refusal: () => null, start: rotate },
    {
      name: "Krümmen",
      shortcut: null,
      refusal: (hotspot) => `${hotspot.entityId} ist schon gekrümmt.`,
      start: refused,
    },
  ]);

  const offered = offeredActions(actions, CLICK, BODY);

  expect(
    offered.map(({ name, shortcut, possible, reason }) => ({ name, shortcut, possible, reason })),
  ).toEqual([
    { name: "Verschieben", shortcut: null, possible: true, reason: null },
    { name: "Drehen", shortcut: "Ctrl+E", possible: true, reason: null },
    { name: "Krümmen", shortcut: null, possible: false, reason: "wall-001 ist schon gekrümmt." },
  ]);
  offered[1].start();
  expect(rotate).toHaveBeenCalledWith(CLICK, BODY);
  offered[2].start();
  expect(refused).not.toHaveBeenCalled();
});
