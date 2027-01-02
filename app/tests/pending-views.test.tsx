import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { App } from "../src/App";
import type { MockBackendClient } from "../src/backend/MockBackendClient";
import { modelViewportContent, viewportContent } from "../src/viewport";
import { selectInPanel } from "./branchSupport";
import { holdDrawing, musterhausBackend } from "./pendingSupport";
import { findToolButton } from "./shellButtons";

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
  const { backend, drawing } = await openPlan();
  const asked = vi.spyOn(backend, "selectByCriteria");

  await selectInPanel("wall-001");

  await expectHint("wall-001");
  expect(asked).not.toHaveBeenCalled();
  drawing.deliverAll();
  await expectHint("wall-001");
});
