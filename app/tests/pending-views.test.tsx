import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { mockWallMesh } from "../src/backend/MockBackendClient";
import {
  ModelViewportView,
  modelViewportContent,
  viewportContent,
  type ModelGeometry,
} from "../src/viewport";
import { selectInPanel } from "./branchSupport";
import { holdDrawing, musterhausBackend } from "./pendingSupport";
import { clientPoint, type Metres } from "./planSupport";
import { findToolButton, toolButton } from "./shellButtons";

/*
 * Was die Ansichten zeigen, solange Grundrisse und Körper noch nicht gerechnet sind (#667): Der
 * gezeigte Grundriss ist bedienbar, ein Wechsel zieht das Geschoss vor, 3D füllt sich nach, und
 * ein Bauteil ohne Körper fehlt weder in der Liste noch in der Auswahl.
 */

const PENDING_PLAN = "Der Grundriss wird gezeichnet …";
const PENDING_MODEL = "Das Modell wird gezeichnet …";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Opens Musterhaus while every delivery waits; the plan of the Erdgeschoss once its tools listen. */
async function openPlan(backend: MockBackendClient = musterhausBackend()) {
  const drawing = holdDrawing(backend);
  const shows = vi.spyOn(backend, "showPlans");
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  const plan = await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await findToolButton("Wand");
  return { backend, drawing, shows, plan };
}

/** Waits until the hint text of the statusbar is `text`. */
async function expectHint(text: string): Promise<void> {
  await waitFor(() => expect(document.querySelector(".statusbar-hint")).toHaveTextContent(text));
}

test("der Grundriss erscheint vor den übrigen Geschossen und ist bedienbar", async () => {
  const { shows, plan } = await openPlan();

  expect(viewportContent(plan)?.objectIds).toEqual(["wall-001"]);
  expect(screen.queryByText(PENDING_PLAN)).not.toBeInTheDocument();
  await waitFor(() =>
    expect(shows).toHaveBeenLastCalledWith(
      [
        { kind: "storey", id: "storey-ground" },
        { kind: "belowStorey", id: "storey-ground" },
      ],
      false,
    ),
  );

  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  await expectHint("wall-001");
});

test("ein Wechsel zieht das Geschoss vor, bis dahin steht ein Hinweis statt eines leeren Plans", async () => {
  const { drawing, shows } = await openPlan();

  fireEvent.click(screen.getByRole("tab", { name: "Grundriss Dachgeschoss · main" }));
  const plan = await screen.findByRole("img", { name: "Grundriss Dachgeschoss" });

  expect(screen.getByText(PENDING_PLAN)).toBeInTheDocument();
  expect(viewportContent(plan)?.objectIds).toEqual([]);
  await waitFor(() =>
    expect(shows).toHaveBeenLastCalledWith(
      [
        { kind: "storey", id: "storey-roof" },
        { kind: "belowStorey", id: "storey-roof" },
      ],
      false,
    ),
  );

  // The first piece was under way before the switch, the next is the Storey shown.
  drawing.deliver();
  await waitFor(() => expect(drawing.waiting()).toBe(1));
  drawing.deliver();
  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-003"]));
  expect(screen.queryByText(PENDING_PLAN)).not.toBeInTheDocument();
});

test("3D füllt sich nach, seine Bauteile sind schon vorher wählbar", async () => {
  const { drawing, shows } = await openPlan();

  fireEvent.keyDown(document.body, { key: "F3" });
  const model = await screen.findByRole("img", { name: "3D" });
  expect(screen.getByText(PENDING_MODEL)).toBeInTheDocument();
  await waitFor(() => expect(shows).toHaveBeenLastCalledWith([], true));
  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  await expectHint("3 Bauteile ausgewählt");

  drawing.deliverAll();

  await waitFor(() =>
    expect(modelViewportContent(model)?.objectIds).toEqual(["wall-001", "wall-002", "wall-003"]),
  );
  expect(screen.queryByText(PENDING_MODEL)).not.toBeInTheDocument();
  await expectHint("3 Bauteile ausgewählt");
  expect([...(modelViewportContent(model)?.highlightedIds ?? [])].sort()).toEqual([
    "wall-001",
    "wall-002",
    "wall-003",
  ]);
});

test("ein Bauteil ohne Körper steht in der Liste und gilt nicht als eines ohne Zeichenwerkzeug", async () => {
  const shown = musterhausBackend({ freeform: true });
  const asked = vi.spyOn(shown, "selectByCriteria");
  const { drawing } = await openPlan(shown);

  await selectInPanel("freeform-001");

  await expectHint("freeform-001");
  expect(asked).not.toHaveBeenCalled();
  drawing.deliverAll();
  await expectHint("freeform-001");
});

test("nach einem Fehler holt der Wechsel auf ein fehlendes Geschoss es trotzdem", async () => {
  const backend = musterhausBackend();
  const drawing = vi
    .spyOn(backend, "drawPending")
    .mockResolvedValue({ status: "error", error: { message: "Nein." } });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await screen.findByRole("img", { name: "Grundriss Erdgeschoss" });
  await waitFor(() => expect(drawing).toHaveBeenCalled());
  drawing.mockRestore();

  fireEvent.click(await screen.findByRole("tab", { name: "Grundriss Dachgeschoss · main" }));
  const plan = await screen.findByRole("img", { name: "Grundriss Dachgeschoss" });

  await waitFor(() => expect(viewportContent(plan)?.objectIds).toEqual(["wall-003"]));
  expect(screen.queryByText(PENDING_PLAN)).not.toBeInTheDocument();
});

test("Strg+A in 3D nimmt ohne Körper nur, was der Umbau-Filter zeigt", async () => {
  const backend = musterhausBackend();
  await openPlan(backend);
  await backend.changeObjectParameters(
    ["wall-003"],
    [{ key: "renovationStatus", value: "demolish" }],
  );
  fireEvent.keyDown(document.body, { key: "F3" });
  await screen.findByRole("img", { name: "3D" });

  // „Neu und Bestand“
  fireEvent.change(
    within(screen.getByRole("main")).getByRole("combobox", { name: "Umbau-Filter" }),
    { target: { value: "renovation-filter-002" } },
  );
  await waitFor(() => {
    fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
    expect(document.querySelector(".statusbar-hint")).toHaveTextContent("2 Bauteile ausgewählt");
  });
});

/** Draws a Markierungsbereich from `from` to `to` in the plan around the middle of wall-001. */
function mark(plan: HTMLElement, from: Metres, to: Metres): void {
  fireEvent.click(toolButton("Markierungsbereich"));
  for (const corner of [from, to]) {
    const point = clientPoint(plan, corner, { x: 2, y: 0 });
    fireEvent.pointerMove(plan, { pointerId: 1, ...point });
    fireEvent.click(plan, { button: 0, ...point });
  }
  fireEvent.click(toolButton("Auswahl"));
}

test("ein Markierungsbereich in 3D nimmt ein Bauteil ohne Körper, und eine geänderte Wand bleibt", async () => {
  const { backend, drawing, plan } = await openPlan();
  mark(plan, { x: 1, y: 0.3 }, { x: 3, y: -0.3 });
  fireEvent.keyDown(document.body, { key: "F3" });
  const model = await screen.findByRole("img", { name: "3D" });

  fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
  await expectHint("wall-001");

  drawing.deliverAll();
  await waitFor(() => expect(modelViewportContent(model)?.objectIds).toEqual(["wall-001"]));
  await expectHint("wall-001");

  // Rückgängig brings another height of the wall, whose body never comes: the old one stays.
  for (const value of [2.5, 2.6]) {
    await backend.changeObjectParameters(["wall-001"], [{ key: "height", value }]);
  }
  drawing.spy.mockClear();
  drawing.spy.mockReturnValue(new Promise(() => {}));
  fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
  await waitFor(() => expect(drawing.spy).toHaveBeenCalledOnce());
  expect(modelViewportContent(model)?.objectIds).toEqual(["wall-001"]);
});

/** A wall for the 3D view alone, `x` along, with its geometry. */
function body(entityId: string, x: number) {
  return mockWallMesh(entityId, { x, y: 0 }, { x: x + 4, y: 0 });
}

test("nur der Nutzer hält die 3D-Kamera fest, nicht ein gezeigtes Bauteil", () => {
  const meshes = [body("wall-001", 0), body("wall-002", 20)];
  const geometryOf = (key: string): ModelGeometry | undefined => {
    const mesh = meshes.find(({ meshKey }) => meshKey === key);
    return mesh === undefined
      ? undefined
      : {
          positions: Float32Array.from(mesh.positions),
          normals: Float32Array.from(mesh.normals),
          indices: Uint32Array.from(mesh.indices),
          groups: mesh.groups,
          edges: new Float32Array(),
        };
  };
  const first = { meshes: meshes.slice(0, 1), surfaces: [] };
  const all = { meshes, surfaces: [] };
  const reveal = { entityIds: ["wall-001"], signal: 1 };
  const shown = (byUser: boolean) => {
    const view = (scene: typeof all, pending: boolean, revealed: typeof reveal | null) => (
      <ModelViewportView
        label="3D"
        scene={scene}
        pending={pending}
        geometryOf={geometryOf}
        reveal={revealed}
      />
    );
    const { rerender, unmount } = render(view(first, true, null));
    const element = screen.getByRole("img", { name: "3D" });
    rerender(view(first, true, reveal));
    if (byUser) {
      fireEvent.wheel(element, { deltaY: 100, clientX: 400, clientY: 300 });
    }
    rerender(view(first, true, null));
    rerender(view(all, false, null));
    const [x] = modelViewportContent(element)!.camera.target;
    unmount();
    return x;
  };

  // The middle of both walls, or still that of the first.
  expect(shown(false)).toBeCloseTo(12);
  expect(shown(true)).toBeLessThan(6);
});
