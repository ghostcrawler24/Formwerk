import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { mockStoreyScene } from "../src/backend/MockBackendClient";
import { Viewport, viewportContent, type ViewportOptions } from "../src/viewport";
import { showingMocks } from "./meshSupport";

// Zoomen im Grundriss gebündelt (#505): die Kamera höchstens einmal je Frame, und mit ihr die Breite
// der Linien, ohne etwas zu bauen (#660).

const scene = mockStoreyScene("eg", [
  { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
]);

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  for (const { viewport, host } of opened.splice(0)) {
    viewport.dispose();
    host.remove();
  }
  vi.useRealTimers();
  vi.restoreAllMocks();
});

/**
 * A viewport of 800 × 600 px (see `planSupport`) with the plan of one wall, every line thin,
 * so that a line is 1 px at the scale the plan is drawn at.
 */
function openPlan(options: Omit<ViewportOptions, "renderer" | "geometryOf"> = {}) {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = showingMocks(
    (geometryOf) => new Viewport(host, { ...options, renderer: "none", geometryOf }),
  );
  opened.push({ viewport, host });
  viewport.setLineWeight("thin");
  viewport.setScene(scene);
  const content = () => viewportContent(host)!;
  /** The scale the plan is drawn at. */
  const drawnAt = () => 1 / content().plan!.lines[0].width;
  return { viewport, host, content, drawnAt };
}

const wheel = (host: HTMLElement) =>
  fireEvent.wheel(host, { deltaY: -100, clientX: 600, clientY: 200 });

test("mehrere Mausrad-Ereignisse in einem Frame bewegen die Kamera einmal, und die Linien sind im selben Frame so breit wie beim neuen Maßstab", () => {
  // Jede Bewegung der Kamera meldet die Ansicht einmal.
  const camera = vi.fn();
  const { host, content, drawnAt } = openPlan({ onView: camera });
  camera.mockClear();

  wheel(host);
  wheel(host);
  wheel(host);
  expect(camera).not.toHaveBeenCalled();
  expect(drawnAt()).toBeCloseTo(50, 9);
  vi.advanceTimersToNextFrame();
  expect(camera).toHaveBeenCalledTimes(1);
  expect(content().pixelsPerMetre).toBeGreaterThan(50);
  expect(drawnAt()).toBeCloseTo(content().pixelsPerMetre, 9);

  // Danach kommt nichts mehr nach.
  expect(vi.getTimerCount()).toBe(0);
});

test("der Maßstab ist direkt nach dem Ereignis abfragbar, und der Punkt unter dem Zeiger bleibt auch ohne Frame dazwischen stehen", () => {
  const onPointer = vi.fn();
  const onScale = vi.fn();
  const { host, content } = openPlan({ onPointer, onScale });

  wheel(host);
  // Vor dem Zoomen lag (4, 2) unter dem Zeiger bei (600, 200).
  const once = content().pixelsPerMetre;
  expect(once).toBeGreaterThan(50);
  expect(onScale).toHaveBeenLastCalledWith(once);
  // Das zweite Ereignis in der Mitte, noch ohne Frame: was dort jetzt liegt, bleibt stehen.
  const middle = { x: 4 - 200 / once, y: 2 - 100 / once };
  fireEvent.wheel(host, { deltaY: -100, clientX: 400, clientY: 300 });
  const twice = content().pixelsPerMetre;
  expect(twice / once).toBeCloseTo(once / 50, 9);

  // 100 px rechts davon liegen 100 px beim neuen Maßstab weiter rechts.
  fireEvent.click(host, { clientX: 500, clientY: 300 });
  expect(onPointer.mock.lastCall?.[0]).toMatchObject({
    point: { x: expect.closeTo(middle.x + 100 / twice, 9), y: expect.closeTo(middle.y, 9) },
    pixelsPerMetre: twice,
  });
});

test("eine gekoppelte Ansicht, deren Maßstab gesetzt wird, folgt ebenso mit dem nächsten Frame", () => {
  const { viewport, content, drawnAt } = openPlan();

  viewport.setView({ centre: { x: 0, y: 0 }, pixelsPerMetre: 80 });
  viewport.setView({ centre: { x: 0, y: 0 }, pixelsPerMetre: 100 });
  expect(content().pixelsPerMetre).toBe(100);
  expect(drawnAt()).toBeCloseTo(50, 9);

  vi.advanceTimersToNextFrame();
  expect(drawnAt()).toBeCloseTo(100, 9);
});

test("ein Sprung zu einem Bauteil vor dem nächsten Frame zeichnet sofort im neuen Maßstab", () => {
  const { viewport, host, content, drawnAt } = openPlan();

  wheel(host);
  // Ein Punkt weit weg gehört dazu: die Ansicht muss herauszoomen.
  viewport.reveal(["wall-001"], [{ x: 400, y: 300 }]);
  expect(content().pixelsPerMetre).toBeLessThan(50);
  expect(drawnAt()).toBeCloseTo(content().pixelsPerMetre, 9);
});

test("ein geschlossener Viewport zeichnet nicht mehr nach", () => {
  const { viewport, host } = openPlan();

  wheel(host);
  viewport.dispose();

  expect(vi.getTimerCount()).toBe(0);
});
