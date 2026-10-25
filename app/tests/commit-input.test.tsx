import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { CommitInput } from "../src/layout/CommitInput";

/**
 * Das gemeinsame Eingabefeld (#252): Enter und Verlassen übernehmen, Escape setzt zurück;
 * was nicht gesetzt ist, tut das Feld nicht.
 */

function field(): HTMLInputElement {
  return screen.getByRole("textbox", { name: "Wert" });
}

test("Enter übernimmt und lässt das Formular nicht abschicken", () => {
  const onEnter = vi.fn();
  render(<CommitInput aria-label="Wert" defaultValue="3" onEnter={onEnter} />);
  const unprevented = fireEvent.keyDown(field(), { key: "Enter" });
  expect(onEnter).toHaveBeenCalledTimes(1);
  expect(unprevented).toBe(false);
});

test("Verlassen übernimmt", () => {
  const onLeave = vi.fn();
  render(<CommitInput aria-label="Wert" defaultValue="3" onLeave={onLeave} />);
  field().focus();
  field().blur();
  expect(onLeave).toHaveBeenCalledTimes(1);
});

test("Escape setzt zurück", () => {
  const onEscape = vi.fn();
  render(<CommitInput aria-label="Wert" defaultValue="3" onEscape={onEscape} />);
  fireEvent.keyDown(field(), { key: "Escape" });
  expect(onEscape).toHaveBeenCalledTimes(1);
});

test("ohne onEnter bleibt Enter für das Formular", () => {
  render(<CommitInput aria-label="Wert" defaultValue="3" onEscape={() => undefined} />);
  expect(fireEvent.keyDown(field(), { key: "Enter" })).toBe(true);
});

test("andere Tasten gehen an onKeyDown", () => {
  const onKeyDown = vi.fn();
  render(<CommitInput aria-label="Wert" defaultValue="3" onKeyDown={onKeyDown} />);
  fireEvent.keyDown(field(), { key: "Tab" });
  expect(onKeyDown).toHaveBeenCalledTimes(1);
});
