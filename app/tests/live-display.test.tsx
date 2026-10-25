import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { clientPoint } from "./planSupport";
import { findToolButton } from "./shellButtons";

/*
 * Live-Anzeige (#103): while a wall is being drawn, the plan shows its length and angle at
 * the pointer, and the status bar shows them in a field of its own beside the coordinates.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with Musterhaus in `length` units, empty or with wall-001 from (2, 0) to (2, 4)
 * on the Erdgeschoss.
 */
function backendOf({
  length = "m",
  withWall = false,
}: { length?: "m" | "cm"; withWall?: boolean } = {}): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.units = { ...project.units, length, lengthDecimals: length === "cm" ? 1 : 2 };
  if (withWall) {
    project.scenes = [
      mockStoreyScene("storey-ground", [
        { entityId: "wall-001", start: { x: 2, y: 0 }, end: { x: 2, y: 4 } },
      ]),
    ];
  }
  return new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project } },
  });
}

/**
 * Opens Musterhaus and switches the wall tool on; returns the plan of the Erdgeschoss. Its
 * plan shows the point (x, y) at (400 + s·x, 300 − s·y) px, s = 50 px per metre when empty.
 */
async function openWallTool(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  fireEvent.click(await findToolButton("Wand"));
  await waitFor(() => expect(screen.getByRole("contentinfo")).toHaveTextContent("Dicke"));
  return plan;
}

/** The labels at the pointer among the preview of `plan`. */
function labels(plan: HTMLElement): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === "label");
}

/** The field of the status bar with length and angle. */
function liveField(): HTMLElement {
  return within(screen.getByRole("contentinfo")).getByLabelText("Länge und Winkel");
}

test("drawing from (0, 0) towards (0, 3.5), the label at the pointer and the status bar show 3.50 m and 90.0°; before the first point the field is empty", async () => {
  const plan = await openWallTool(backendOf());

  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 1, y: 1 }), pointerId: 1 });
  expect(liveField()).toHaveTextContent(/^$/);
  expect(labels(plan)).toEqual([]);

  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0, y: 3.5 }), pointerId: 1 });

  expect(labels(plan)).toEqual([
    { kind: "label", point: { x: 0, y: 3.5 }, text: "3.50 m · 90.0°" },
  ]);
  expect(liveField()).toHaveTextContent("3.50 m · 90.0°");
  // The label stands in the plan as text.
  expect(plan).toHaveTextContent("3.50 m · 90.0°");

  // Down and to the left the angle runs on counter-clockwise from +x: 225°.
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: -1, y: -1 }), pointerId: 1 });
  expect(liveField()).toHaveTextContent("1.41 m · 225.0°");
});

test("the values follow the snapped point, not the raw pointer", async () => {
  // wall-001 from (2, 0) to (2, 4); the plan shows it at 120 px per metre, (x, y) at
  // (400 + 120·(x − 2), 300 − 120·(y − 2)) px.
  const plan = await openWallTool(backendOf({ withWall: true }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  const at = (x: number, y: number) => clientPoint(plan, { x, y }, { x: 2, y: 2 });

  fireEvent.click(plan, at(0, 0));
  // 5 px beside the end (2, 4): it snaps there.
  const end = at(2, 4);
  fireEvent.pointerMove(plan, { clientX: end.clientX + 5, clientY: end.clientY, pointerId: 1 });

  // √(2² + 4²) = 4.472 m, atan(4 / 2) = 63.43°.
  expect(liveField()).toHaveTextContent("4.47 m · 63.4°");
  expect(labels(plan)).toEqual([{ kind: "label", point: { x: 2, y: 4 }, text: "4.47 m · 63.4°" }]);
});

test("in a project in centimetres the values stand in cm", async () => {
  const plan = await openWallTool(backendOf({ length: "cm" }));

  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0, y: 3.5 }), pointerId: 1 });

  expect(liveField()).toHaveTextContent("350.0 cm · 90.0°");
  expect(labels(plan)).toEqual([
    { kind: "label", point: { x: 0, y: 3.5 }, text: "350.0 cm · 90.0°" },
  ]);
});

test("after the second click or Escape the label and the value are gone", async () => {
  const backend = backendOf();
  const plan = await openWallTool(backend);

  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 0, y: 3.5 }), pointerId: 1 });
  expect(liveField()).toHaveTextContent("3.50 m");

  fireEvent.click(plan, clientPoint(plan, { x: 0, y: 3.5 }));
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]));
  expect(liveField()).toHaveTextContent(/^$/);
  expect(labels(plan)).toEqual([]);
  expect(plan).not.toHaveTextContent("3.50 m");

  fireEvent.click(plan, clientPoint(plan, { x: 2, y: 0 }));
  fireEvent.pointerMove(plan, { ...clientPoint(plan, { x: 2, y: 2 }), pointerId: 1 });
  expect(liveField()).toHaveTextContent("2.00 m · 90.0°");

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(liveField()).toHaveTextContent(/^$/);
  expect(labels(plan)).toEqual([]);
});
