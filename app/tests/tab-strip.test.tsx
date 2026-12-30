import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { Shell } from "../src/layout/Shell";
import type { Registration } from "../src/layout/contract";

/*
 * The row of the tabs of the middle (#598): the active tab is always wholly in sight, the others
 * stay in reach by wheel, arrows and keys. jsdom has no layout, so every tab is 100 px wide here and
 * the row 250 px; what the window shows is measured in `e2e/no-sideways-scroll.e2e.ts`.
 */

const TAB = 100;
const ROW = 250;

beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(TAB);
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(ROW);
  vi.spyOn(Element.prototype, "scrollWidth", "get").mockImplementation(function (this: Element) {
    return this.children.length * TAB;
  });
});

afterEach(() => {
  vi.restoreAllMocks();
});

function shell(titles: readonly string[]) {
  const registrations: Registration[] = titles.map((title) => ({
    id: title,
    title,
    place: "center",
    component: <p>{title}</p>,
  }));
  return <Shell title="Musterhaus" registrations={registrations} />;
}

const FIVE = ["A", "B", "C", "D", "E"];

function tab(name: string): HTMLElement {
  return screen.getByRole("tab", { name });
}

/** The part of the row in sight, in px from its start. */
function scrolled(): number {
  return tab("A").closest('[role="tablist"]')!.scrollLeft;
}

test("a tab chosen scrolls wholly into sight, as little as needed", () => {
  render(shell(FIVE));
  expect(scrolled()).toBe(0);

  fireEvent.click(tab("E"));
  expect(scrolled()).toBe(5 * TAB - ROW);
  fireEvent.click(tab("D"));
  expect(scrolled()).toBe(5 * TAB - ROW);
  fireEvent.click(tab("B"));
  expect(scrolled()).toBe(TAB);
});

test("arrows show that there are more tabs, each greyed out at its end, and go there", () => {
  render(shell(FIVE));
  const before = screen.getByRole("button", { name: "Tabs davor zeigen" });
  const after = screen.getByRole("button", { name: "Weitere Tabs zeigen" });
  expect(before).toBeDisabled();

  fireEvent.click(after);
  expect(scrolled()).toBeGreaterThan(0);
  fireEvent.scroll(screen.getByRole("tab", { name: "A" }).closest('[role="tablist"]')!);
  expect(before).toBeEnabled();

  fireEvent.click(tab("E"));
  expect(after).toBeDisabled();
});

test("tabs that all fit have no arrows", () => {
  render(shell(["A", "B"]));
  expect(screen.queryByRole("button", { name: "Weitere Tabs zeigen" })).toBeNull();
});

test("the mouse wheel scrolls the row", () => {
  render(shell(FIVE));
  fireEvent.wheel(tab("A"), { deltaY: 60 });
  expect(scrolled()).toBe(60);
});

test("the arrow keys, Pos1 and Ende move the focus, beside the active tab that stays at the edge", () => {
  render(shell(FIVE));
  tab("A").focus();
  fireEvent.keyDown(tab("A"), { key: "End" });
  expect(tab("E")).toHaveFocus();
  expect(scrolled()).toBe(5 * TAB - ROW);
  expect(tab("A")).toHaveAttribute("aria-selected", "true");

  // The active „A“ covers the first 100 px of what is in sight.
  fireEvent.keyDown(tab("E"), { key: "ArrowLeft" });
  fireEvent.keyDown(tab("D"), { key: "ArrowLeft" });
  expect(tab("C")).toHaveFocus();
  expect(scrolled()).toBe(TAB);
  fireEvent.keyDown(tab("C"), { key: "Home" });
  expect(tab("A")).toHaveFocus();
  expect(scrolled()).toBe(0);
});

test("the tooltip has the whole title", () => {
  render(shell(["Abbruchplan Erdgeschoss mit allen Einbauten · main"]));
  expect(screen.getByRole("tab").title).toBe("Abbruchplan Erdgeschoss mit allen Einbauten · main");
});
