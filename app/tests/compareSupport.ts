import { fireEvent, screen, within } from "@testing-library/react";

import { modelViewportContent, viewportContent } from "../src/viewport";

// The Compare Mode at Seam C (#386, #390, #394): the head of a view, the panel „Änderungen“ and
// the colours a view draws, for every test of the Compare Mode.

/** The tab of the middle that shows the drawing `view`. */
export function tabOf(view: HTMLElement): HTMLElement {
  const tab = view.closest<HTMLElement>("[role='tabpanel']");
  if (tab === null) {
    throw new Error("The drawing stands in no tab.");
  }
  return tab;
}

/** The group „Vergleich“ in the head of the view whose drawing is `view`. */
export function headOf(view: HTMLElement): HTMLElement {
  return within(tabOf(view)).getByRole("group", { name: "Vergleich" });
}

/** The switch „Vergleich“ in the head of the view whose drawing is `view`. */
export function compareSwitch(view: HTMLElement): HTMLElement {
  return within(headOf(view)).getByRole("button", { name: "Vergleich" });
}

/** The choice „Basis“ in the head of `view`, there while it compares. */
export function baseChoice(view: HTMLElement): Promise<HTMLElement> {
  return within(headOf(view)).findByRole("combobox", { name: "Basis" });
}

/** The switch „Geändert violett“ in the head of `view`, there while it compares. */
export function violetSwitch(view: HTMLElement): Promise<HTMLElement> {
  return within(headOf(view)).findByRole("button", { name: "Geändert violett" });
}

/** The list of the panel „Änderungen“, once it is there. */
export async function changesList(): Promise<HTMLElement> {
  const panel = await screen.findByRole("region", { name: "Änderungen" });
  return within(panel).findByRole("list", { name: "Änderungen" });
}

/** The rows of the panel „Änderungen“ by their names, e.g. „Wand wall-001“. */
export async function changeTitles(): Promise<string[]> {
  const list = await changesList();
  return within(list)
    .queryAllByRole("listitem")
    .filter((item) => item.parentElement === list)
    .map((item) => item.getAttribute("aria-label") ?? "");
}

/** The row of the panel „Änderungen“ named `title`. */
export async function changeRow(title: string): Promise<HTMLElement> {
  return within(await changesList()).getByRole("listitem", { name: title });
}

/** The colours the plan draws the lines of `entityId` in, each once. */
export function lineColours(plan: HTMLElement, entityId: string): string[] {
  const lines = viewportContent(plan)?.plan?.lines ?? [];
  return [...new Set(lines.filter((line) => line.entityId === entityId).map(({ color }) => color))];
}

/** The colours the 3D view `view` draws the layers of `entityId` in, each once. */
export function drawnColours(view: HTMLElement, entityId: string): string[] {
  const layers = modelViewportContent(view)?.layers ?? [];
  return [
    ...new Set(
      layers
        .filter((layer) => layer.entityId === entityId)
        .flatMap(({ compared }) => compared ?? []),
    ),
  ];
}

/** Opens the tab 3D with its button in the title bar; returns its drawing. */
export async function openThreeD(): Promise<HTMLElement> {
  fireEvent.click(within(screen.getByRole("banner")).getByRole("button", { name: "3D" }));
  return screen.findByRole("img", { name: "3D" });
}
