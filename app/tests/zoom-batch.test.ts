import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { mockStoreyScene } from "../src/backend/MockBackendClient";
import { Viewport, viewportContent, type ViewportOptions } from "../src/viewport";
import { showingMocks } from "./meshSupport";

// Zoomen im Grundriss gebündelt (#505): die Kamera höchstens einmal je Frame, der Grundriss
// einmal 150 ms nach dem letzten Zoom-Ereignis.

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
 * so that a line is 1 px at the scale the plan was drawn at.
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
  /** The scale the plan shown was built at. */
  const builtAt = () => 1 / content().plan!.lines[0].width;
  return { viewport, host, content, builtAt };
}

const wheel = (host: HTMLElement) =>
  fireEvent.wheel(host, { deltaY: -100, clientX: 600, clientY: 200 });

test("mehrere Mausrad-Ereignisse in einem Frame bewegen die Kamera einmal, der Grundriss baut erst 150 ms nach dem letzten einmal neu", () => {
  // Jede Bewegung der Kamera meldet die Ansicht einmal.
  const camera = vi.fn();
  const { host, content, builtAt } = openPlan({ onView: camera });
  camera.mockClear();
  const plan = content().plan;

  wheel(host);
  wheel(host);
  wheel(host);
  expect(camera).not.toHaveBeenCalled();
  vi.advanceTimersToNextFrame();
  expect(camera).toHaveBeenCalledTimes(1);

  // Ein weiteres Ereignis startet die 150 ms neu.
  vi.advanceTimersByTime(100);
  wheel(host);
  vi.advanceTimersByTime(149);
  expect(camera).toHaveBeenCalledTimes(2);
  expect(content().plan).toBe(plan);
  expect(builtAt()).toBeCloseTo(50, 9);

  vi.advanceTimersByTime(1);
  const rebuilt = content().plan;
  expect(rebuilt).not.toBe(plan);
  expect(builtAt()).toBeCloseTo(content().pixelsPerMetre, 9);
  vi.advanceTimersByTime(1000);
  expect(content().plan).toBe(rebuilt);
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

test("ein neuer Zustand während des Wartens baut sofort neu, danach nicht noch einmal", () => {
  const { viewport, host, content, builtAt } = openPlan();

  wheel(host);
  viewport.setScene(scene);
  const rebuilt = content().plan;
  expect(builtAt()).toBeCloseTo(content().pixelsPerMetre, 9);

  vi.advanceTimersByTime(1000);
  expect(content().plan).toBe(rebuilt);
});

test("eine gekoppelte Ansicht, deren Maßstab gesetzt wird, baut ebenso erst danach neu", () => {
  const { viewport, content, builtAt } = openPlan();

  viewport.setView({ centre: { x: 0, y: 0 }, pixelsPerMetre: 80 });
  viewport.setView({ centre: { x: 0, y: 0 }, pixelsPerMetre: 100 });
  expect(content().pixelsPerMetre).toBe(100);
  expect(builtAt()).toBeCloseTo(50, 9);

  vi.advanceTimersByTime(150);
  expect(builtAt()).toBeCloseTo(100, 9);
});

test("ein Sprung zu einem Bauteil während des Wartens baut sofort im neuen Maßstab, danach nicht noch einmal", () => {
  const { viewport, host, content, builtAt } = openPlan();

  wheel(host);
  // Ein Punkt weit weg gehört dazu: die Ansicht muss herauszoomen.
  viewport.reveal(["wall-001"], [{ x: 400, y: 300 }]);
  const rebuilt = content().plan;
  expect(content().pixelsPerMetre).toBeLessThan(50);
  expect(builtAt()).toBeCloseTo(content().pixelsPerMetre, 9);

  vi.advanceTimersByTime(1000);
  expect(content().plan).toBe(rebuilt);
});

test("ein geschlossener Viewport baut nicht mehr nach", () => {
  const { viewport, host } = openPlan();

  wheel(host);
  viewport.dispose();

  expect(vi.getTimerCount()).toBe(0);
});
