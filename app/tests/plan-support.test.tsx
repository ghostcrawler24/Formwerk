import { fireEvent } from "@testing-library/react";
import { expect, test } from "vitest";

import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent } from "../src/viewport";
import { clientPoint, openFloorPlan } from "./planSupport";

/*
 * Der gemeinsame Support der UI-Tests (#238, ADR 0001, Seam C): das Setup gibt dem
 * Viewport 800 × 600 px, `openFloorPlan` öffnet das Musterhaus, und `clientPoint` rechnet
 * einen Punkt in Metern über den Maßstab des Viewports in Bildschirmkoordinaten um.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** Musterhaus: im Erdgeschoss wall-001 von (0, 0) bis (2, 0), wall-002 von (2, 0) bis (4, 0). */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/** Die Mitte des Grundrisses liegt auf der Mitte der beiden Wände, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

test("the setup gives the plan 800 × 600 px", async () => {
  const plan = await openFloorPlan(musterhausBackend());
  expect(plan.clientWidth).toBe(800);
  expect(plan.clientHeight).toBe(600);
});

test("a point in metres lies where the fixed pixel coordinate was, and hits the same wall", async () => {
  const plan = await openFloorPlan(musterhausBackend());
  expect(viewportContent(plan)?.pixelsPerMetre).toBeCloseTo(160, 6);

  // Bisher fest: (1, 0) bei 160 px/m um (2, 0) in der Mitte (400, 300) liegt bei (240, 300).
  const point = clientPoint(plan, { x: 1, y: 0 }, PLAN_CENTRE);
  expect(point.clientX).toBeCloseTo(240, 6);
  expect(point.clientY).toBeCloseTo(300, 6);

  fireEvent.click(plan, point);
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-001"]);

  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 0 }, PLAN_CENTRE));
  expect(viewportContent(plan)?.highlightedIds).toEqual(["wall-002"]);
});

test("y points up on the screen: a point above the wall lies at a smaller clientY", async () => {
  const plan = await openFloorPlan(musterhausBackend());
  const point = clientPoint(plan, { x: 2, y: 0.625 }, PLAN_CENTRE);
  expect(point.clientX).toBeCloseTo(400, 6);
  expect(point.clientY).toBeCloseTo(200, 6);
});
