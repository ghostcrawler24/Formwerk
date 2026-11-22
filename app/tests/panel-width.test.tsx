import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import { Shell } from "../src/layout/Shell";

const BOTH = [
  { id: "left", title: "Links", place: "left" as const, component: <p>links</p> },
  { id: "right", title: "Rechts", place: "right" as const, component: <p>rechts</p> },
];

beforeEach(() => {
  localStorage.clear();
});

function shell(container: HTMLElement): HTMLElement {
  const element = container.querySelector<HTMLElement>(".shell");
  if (element === null) {
    throw new Error("no shell");
  }
  return element;
}

/** jsdom gives every element 800 px; a window of `width` px lets the middle keep its room. */
function windowOf(container: HTMLElement, width: number) {
  Object.defineProperty(shell(container), "clientWidth", { configurable: true, value: width });
}

/** Renders the shell in a window wide enough that only the limits of the panels count. */
function renderWide() {
  const result = render(<Shell registrations={BOTH} />);
  windowOf(result.container, 1600);
  result.rerender(<Shell registrations={BOTH} />);
  return result;
}

const left = () => screen.getByRole("separator", { name: "Breite des linken Panels" });
const right = () => screen.getByRole("separator", { name: "Breite des rechten Panels" });

function drag(separator: HTMLElement, from: number, to: number) {
  fireEvent.pointerDown(separator, { clientX: from, pointerId: 1, button: 0 });
  fireEvent.pointerMove(document, { clientX: to, pointerId: 1 });
  fireEvent.pointerUp(document, { clientX: to, pointerId: 1 });
}

test("every visible side panel has a vertical separator, a hidden one has none", () => {
  const { container } = renderWide();

  for (const separator of [left(), right()]) {
    expect(separator).toHaveAttribute("aria-orientation", "vertical");
    expect(separator).toHaveAttribute("tabindex", "0");
  }
  expect(left()).toHaveAttribute("aria-valuenow", "240");
  expect(left()).toHaveAttribute("aria-valuemin", "180");
  expect(left()).toHaveAttribute("aria-valuemax", "480");
  expect(right()).toHaveAttribute("aria-valuenow", "300");
  expect(right()).toHaveAttribute("aria-valuemin", "220");
  expect(right()).toHaveAttribute("aria-valuemax", "560");
  expect(shell(container).style.getPropertyValue("--shell-left-width")).toBe("240px");
  expect(shell(container).style.getPropertyValue("--shell-right-width")).toBe("300px");

  fireEvent.click(screen.getByRole("button", { name: "Linkes Panel" }));
  expect(screen.queryByRole("separator", { name: "Breite des linken Panels" })).toBeNull();
  expect(right()).toBeInTheDocument();
});

test("dragging the left separator outwards makes the panel narrower, inwards wider; the right one the other way round", () => {
  const { container } = renderWide();

  drag(left(), 300, 350);
  expect(left()).toHaveAttribute("aria-valuenow", "290");
  expect(shell(container).style.getPropertyValue("--shell-left-width")).toBe("290px");
  drag(left(), 300, 250);
  expect(left()).toHaveAttribute("aria-valuenow", "240");

  drag(right(), 900, 850);
  expect(right()).toHaveAttribute("aria-valuenow", "350");
  expect(shell(container).style.getPropertyValue("--shell-right-width")).toBe("350px");
});

test("the arrow keys move a separator by 10 px", () => {
  renderWide();

  fireEvent.keyDown(left(), { key: "ArrowRight" });
  expect(left()).toHaveAttribute("aria-valuenow", "250");
  fireEvent.keyDown(left(), { key: "ArrowLeft" });
  fireEvent.keyDown(left(), { key: "ArrowLeft" });
  expect(left()).toHaveAttribute("aria-valuenow", "230");
  fireEvent.keyDown(right(), { key: "ArrowLeft" });
  expect(right()).toHaveAttribute("aria-valuenow", "310");
});

test("the limits hold: left 180 to 480, right 220 to 560", () => {
  renderWide();

  drag(left(), 300, 0);
  expect(left()).toHaveAttribute("aria-valuenow", "180");
  drag(left(), 300, 3000);
  expect(left()).toHaveAttribute("aria-valuenow", "480");
  drag(right(), 900, 3000);
  expect(right()).toHaveAttribute("aria-valuenow", "220");
  drag(right(), 900, -3000);
  expect(right()).toHaveAttribute("aria-valuenow", "560");
});

test("the middle keeps at least 320 px, and wins in a small window", () => {
  const { container } = render(<Shell registrations={BOTH} />);
  windowOf(container, 900);

  // 900 - 300 (right) - 320 = 280 is all the left panel may take.
  drag(left(), 300, 3000);
  expect(left()).toHaveAttribute("aria-valuenow", "280");
  expect(left()).toHaveAttribute("aria-valuemax", "280");

  windowOf(container, 700);
  fireEvent.keyDown(left(), { key: "ArrowRight" });
  expect(left()).toHaveAttribute("aria-valuenow", "80");
});

test("a double click sets the standard width again", () => {
  renderWide();
  drag(left(), 300, 380);
  drag(right(), 900, 800);

  fireEvent.doubleClick(left());
  fireEvent.doubleClick(right());

  expect(left()).toHaveAttribute("aria-valuenow", "240");
  expect(right()).toHaveAttribute("aria-valuenow", "300");
});

test("the widths stay after a restart", () => {
  renderWide();
  drag(left(), 300, 360);
  drag(right(), 900, 840);
  expect(localStorage.getItem("formwerk.size.left-panel")).toBe("300");
  expect(localStorage.getItem("formwerk.size.right-panel")).toBe("360");

  cleanup();
  renderWide();

  expect(left()).toHaveAttribute("aria-valuenow", "300");
  expect(right()).toHaveAttribute("aria-valuenow", "360");
});

test("the shell has four surfaces, and each separator lies in the gap between two of them with a grip of three dots (#429)", () => {
  const { container } = renderWide();

  const surfaces = [...container.querySelectorAll<HTMLElement>(".shell-surface:not(.infobox)")];
  expect(surfaces.map((surface) => surface.tagName.toLowerCase())).toEqual([
    "div",
    "aside",
    "main",
    "aside",
  ]);
  const [toolbar, leftPanel, middle, rightPanel] = surfaces;
  // The row of the commands in the topbar; the title bar is none, the infobox is one only while it has fields (#430).
  expect(toolbar.closest(".shell-topbar")).not.toBeNull();
  expect(toolbar).not.toContainElement(screen.getByRole("group", { name: "Titelleiste" }));
  expect(leftPanel).toHaveAccessibleName("Linkes Panel");
  expect(rightPanel).toHaveAccessibleName("Rechtes Panel");
  for (const separator of [left(), right()]) {
    expect(separator.querySelectorAll(".separator-grip > span")).toHaveLength(3);
    expect(separator.closest(".shell-surface")).toBeNull();
  }
  expect(left().previousElementSibling).toBe(leftPanel);
  expect(left().nextElementSibling).toBe(middle);
  expect(right().previousElementSibling).toBe(middle);
  expect(right().nextElementSibling).toBe(rightPanel);
});

test("a hidden side panel leaves no empty surface and no separator; the middle reaches the gap at the window edge (#429)", () => {
  const { container } = renderWide();

  fireEvent.click(screen.getByRole("button", { name: "Linkes Panel" }));
  fireEvent.click(screen.getByRole("button", { name: "Rechtes Panel" }));

  expect(shell(container)).toHaveClass("shell--no-left", "shell--no-right");
  const shown = [...container.querySelectorAll<HTMLElement>(".shell-surface:not(.infobox):not([hidden])")];
  expect(shown.map((surface) => surface.tagName.toLowerCase())).toEqual(["div", "main"]);
  expect(screen.queryAllByRole("separator")).toEqual([]);
});
