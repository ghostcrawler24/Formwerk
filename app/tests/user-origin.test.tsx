import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";
import { viewportContent, type PreviewShape } from "../src/viewport";
import { findToolButton, snapButton, toolButton } from "./shellButtons";
import { type Metres, clientPoint } from "./planSupport";

/*
 * Der Benutzerursprung (#118): eine Aktion macht den nächsten Klick, mit Fang, zum
 * vorübergehenden Nullpunkt der Koordinaten in der Statusleiste; „zurücksetzen“ führt zum
 * Projekt-Nullpunkt. Nur Zustand der UI: kein Aufruf am Backend, kein Undo-Schritt.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

/** The project point in the middle of the plan: the middle of wall-001 and wall-002, (2, 0). */
const PLAN_CENTRE = { x: 2, y: 0 };

afterEach(() => {
  vi.restoreAllMocks();
});

/**
 * The mock with the project Musterhaus: on the Erdgeschoss wall-001 from (0, 0) to (2, 0)
 * and wall-002 from (2, 0) to (4, 0). When the plan opens, it shows them in its middle at
 * 160 px per metre: the point (x, y) lies at (400 + 160·(x − 2), 300 − 160·y) px, so the
 * snap radius of 10 px is 62.5 mm.
 */
function musterhausBackend(): MockBackendClient {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 2, y: 0 } },
      { entityId: "wall-002", start: { x: 2, y: 0 }, end: { x: 4, y: 0 } },
    ]),
  ];
  return new MockBackendClient({
    recentProjects: [
      {
        folder: FOLDER,
        name: "Musterhaus",
        lastOpened: "2026-10-18T09:30:00Z",
      },
    ],
    folders: { [FOLDER]: { project } },
  });
}

/** (2.025, 0.025), 5.7 px from the corner (2, 0) where wall-001 and wall-002 meet. */
const NEAR_CORNER = { x: 2.025, y: 0.025 };
/** Exactly on the corner (2, 0). */
const ON_CORNER = { x: 2, y: 0 };
/** (3, 0.5): 1 m right of the corner and 0.5 m above it, far from every wall. */
const RIGHT_OF_CORNER = { x: 3, y: 0.5 };

/** Queries within the topbar. */
function topbar() {
  return within(screen.getByRole("banner"));
}

/** The coordinates in the status bar, e.g. „x 1.00 m · y 0.50 m“. */
function coordinates(): string | null {
  return within(screen.getByRole("contentinfo")).getByText(/^x /).textContent;
}

/** Opens Musterhaus; returns the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient): Promise<HTMLElement> {
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", {
    name: "Grundriss Erdgeschoss",
  });
  await findToolButton("Wand");
  return plan;
}

/** The shapes of `plan`'s preview of the kind `kind`. */
function shapesOf(plan: HTMLElement, kind: PreviewShape["kind"]): PreviewShape[] {
  return (viewportContent(plan)?.preview ?? []).filter((shape) => shape.kind === kind);
}

/** Every method of the backend called after this, in order. */
function watchBackend(backend: MockBackendClient): () => string[] {
  const names = Object.getOwnPropertyNames(MockBackendClient.prototype).filter(
    (name) => name !== "constructor",
  ) as (keyof MockBackendClient)[];
  const spies = names.map((name) => ({ name, spy: vi.spyOn(backend, name) }));
  return () =>
    spies
      .flatMap(({ name, spy }) => spy.mock.invocationCallOrder.map((order) => ({ name, order })))
      .sort((a, b) => a.order - b.order)
      .map(({ name }) => name);
}

/** Sets the user origin with a click at `at`. */
function setUserOrigin(plan: HTMLElement, at: Metres): void {
  const point = clientPoint(plan, at, PLAN_CENTRE);
  fireEvent.click(snapButton("Benutzerursprung setzen"));
  fireEvent.pointerMove(plan, { ...point, pointerId: 1 });
  fireEvent.click(plan, point);
}

test("set beside a wall corner, the user origin snaps onto it, and the status bar shows the pointer from there", async () => {
  const plan = await openPlan(musterhausBackend());

  setUserOrigin(plan, NEAR_CORNER);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, ON_CORNER, PLAN_CENTRE), pointerId: 1 });
  expect(coordinates()).toBe("x 0.00 m · y 0.00 m");
  fireEvent.pointerMove(plan, { ...clientPoint(plan, RIGHT_OF_CORNER, PLAN_CENTRE), pointerId: 1 });
  expect(coordinates()).toBe("x 1.00 m · y 0.50 m");
});

test("the user origin shows as its own preview shape at the corner; „zurücksetzen“ takes it away, and the coordinates are from the project zero point again", async () => {
  const plan = await openPlan(musterhausBackend());
  expect(shapesOf(plan, "userOrigin")).toEqual([]);
  expect(snapButton("Benutzerursprung zurücksetzen")).toBeDisabled();

  setUserOrigin(plan, NEAR_CORNER);
  expect(shapesOf(plan, "userOrigin")).toEqual([{ kind: "userOrigin", point: { x: 2, y: 0 } }]);

  fireEvent.click(snapButton("Benutzerursprung zurücksetzen"));
  expect(shapesOf(plan, "userOrigin")).toEqual([]);
  expect(snapButton("Benutzerursprung zurücksetzen")).toBeDisabled();
  fireEvent.pointerMove(plan, { ...clientPoint(plan, RIGHT_OF_CORNER, PLAN_CENTRE), pointerId: 1 });
  expect(coordinates()).toBe("x 3.00 m · y 0.50 m");
});

test("setting and resetting the user origin update the coordinates in the status bar at once, at the last pointer", async () => {
  const plan = await openPlan(musterhausBackend());

  setUserOrigin(plan, ON_CORNER);
  expect(coordinates()).toBe("x 0.00 m · y 0.00 m");

  fireEvent.pointerMove(plan, { ...clientPoint(plan, RIGHT_OF_CORNER, PLAN_CENTRE), pointerId: 1 });
  expect(coordinates()).toBe("x 1.00 m · y 0.50 m");
  fireEvent.click(snapButton("Benutzerursprung zurücksetzen"));
  expect(coordinates()).toBe("x 3.00 m · y 0.50 m");
});

test("Escape after „Benutzerursprung setzen“ cancels it: the next click sets nothing, and the coordinates stay from the project zero point", async () => {
  const plan = await openPlan(musterhausBackend());
  const setAction = () => snapButton("Benutzerursprung setzen");

  fireEvent.click(setAction());
  expect(setAction()).toHaveAttribute("aria-pressed", "true");
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(setAction()).toHaveAttribute("aria-pressed", "false");
  fireEvent.pointerMove(plan, { ...clientPoint(plan, NEAR_CORNER, PLAN_CENTRE), pointerId: 1 });
  fireEvent.click(plan, clientPoint(plan, NEAR_CORNER, PLAN_CENTRE));

  expect(shapesOf(plan, "userOrigin")).toEqual([]);
  fireEvent.pointerMove(plan, { ...clientPoint(plan, RIGHT_OF_CORNER, PLAN_CENTRE), pointerId: 1 });
  expect(coordinates()).toBe("x 3.00 m · y 0.50 m");
});

test("the pointer of the wall tool snaps onto the user origin, with its own marker and hint text, connected to nothing", async () => {
  const backend = musterhausBackend();
  const createWall = vi.spyOn(backend, "createWall");
  const plan = await openPlan(backend);
  setUserOrigin(plan, RIGHT_OF_CORNER);

  fireEvent.click(toolButton("Wand"));
  // (3.025, 0.525), 5.7 px from the user origin (3, 0.5).
  const nearUserOrigin = clientPoint(plan, { x: 3.025, y: 0.525 }, PLAN_CENTRE);
  fireEvent.pointerMove(plan, { ...nearUserOrigin, pointerId: 1 });
  expect(shapesOf(plan, "snapMarker")).toEqual([
    {
      kind: "snapMarker",
      snap: "userOrigin",
      point: { x: 3, y: 0.5 },
      text: "Benutzerursprung",
    },
  ]);
  fireEvent.click(plan, nearUserOrigin);
  // (3, 1.5), straight above.
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 1.5 }, PLAN_CENTRE));

  await waitFor(() =>
    expect(createWall).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        start: [3, 0.5],
        end: [3, 1.5],
        connections: { start: [], end: [] },
      }),
    ),
  );
});

test("setting and resetting the user origin calls nothing of the backend, and Rückgängig still takes back the last wall", async () => {
  const backend = musterhausBackend();
  const plan = await openPlan(backend);
  // A wall from (3, 0.5) to (3, 1.5), far from the others.
  fireEvent.click(toolButton("Wand"));
  fireEvent.click(plan, clientPoint(plan, RIGHT_OF_CORNER, PLAN_CENTRE));
  fireEvent.click(plan, clientPoint(plan, { x: 3, y: 1.5 }, PLAN_CENTRE));
  const undo = () => topbar().getByRole("button", { name: "Rückgängig" });
  await waitFor(() => expect(undo()).toHaveAttribute("title", "Rückgängig: Wand anlegen (Strg+Z)"));

  const called = watchBackend(backend);
  setUserOrigin(plan, NEAR_CORNER);
  fireEvent.click(snapButton("Benutzerursprung zurücksetzen"));
  setUserOrigin(plan, NEAR_CORNER);

  expect(called()).toEqual([]);
  expect(undo()).toHaveAttribute("title", "Rückgängig: Wand anlegen (Strg+Z)");
  expect(shapesOf(plan, "userOrigin")).toEqual([{ kind: "userOrigin", point: { x: 2, y: 0 } }]);
});
