import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { App } from "../src/App";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";
import { Shell } from "../src/layout/Shell";
import { SymbolButton } from "../src/layout/SymbolButton";
import { useAction } from "../src/layout/contract";
import { ariaKeyShortcuts, shortcutText } from "../src/layout/keyShortcuts";
import { findToolButton } from "./shellButtons";

/*
 * Symbol-Knopf (#270): Werkzeugleiste und Fang-Palette wie die Topbar in `topbar-symbols`
 * (jeder Knopf ein Symbol ohne Text, Name, Tooltip, Kürzel) und die Komponente selbst, auf
 * der Pet Palette, Palette „Segment“ und die Methoden der Infobox aufsetzen.
 */

const FOLDER = "C:\\Projekte\\Musterhaus";

async function openProject(): Promise<void> {
  const backend = new MockBackendClient({
    recentProjects: [{ folder: FOLDER, name: "Musterhaus", lastOpened: "2026-10-18T09:30:00Z" }],
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus") } },
  });
  render(<App backend={backend} />);
  fireEvent.click(await screen.findByRole("button", { name: /Musterhaus/ }));
  await findToolButton("Wand");
}

test("every button of the toolbar and the snap palette is a symbol without visible text", async () => {
  await openProject();

  for (const name of ["Werkzeuge", "Fang-Palette"]) {
    const buttons = within(screen.getByRole("toolbar", { name })).getAllByRole("button");
    expect(buttons.length, `${name} is empty`).toBeGreaterThan(0);
    for (const button of buttons) {
      const label = button.getAttribute("aria-label");
      expect(label, "a button without a name").not.toBeNull();
      expect(button.textContent, `${label} shows text`).toBe("");
      expect(button.querySelector("svg"), `${label} has no symbol`).not.toBeNull();
    }
  }
});

test("the tools carry name and key in the tooltip and announce the key", async () => {
  await openProject();
  const tools = within(screen.getByRole("toolbar", { name: "Werkzeuge" }));

  expect(tools.getByRole("button", { name: "Wand" })).toHaveAttribute("title", "Wand (W)");
  expect(tools.getByRole("button", { name: "Wand" })).toHaveAttribute("aria-keyshortcuts", "W");
  expect(tools.getByRole("button", { name: "Auswahl" })).toHaveAttribute("aria-keyshortcuts", "Q");
});

test("an action without a symbol does not slip into the toolbar as text", () => {
  function ToolWithoutSymbol() {
    useAction({ id: "no-symbol", label: "Ohne Symbol", group: "tool", run: () => {} });
    return null;
  }
  const error = vi.spyOn(console, "error").mockImplementation(() => {});
  expect(() =>
    render(
      <Shell
        registrations={[
          { id: "probe", title: "Probe", place: "topbar", component: <ToolWithoutSymbol /> },
        ]}
      />,
    ),
  ).toThrow(/Ohne Symbol/);
  error.mockRestore();
});

test("the symbol button makes name, tooltip, key, pressed and not possible from its props", () => {
  const run = vi.fn();
  render(
    <>
      <SymbolButton icon="wall" name="Drehen" shortcut="Ctrl+E" pressed onClick={run} />
      <SymbolButton icon="wall" name="Messen" />
      <SymbolButton
        icon="wall"
        name="Versetzen"
        shortcut="Ctrl+V"
        impossible="Nur eine Wand."
        onClick={run}
      />
    </>,
  );

  const rotate = screen.getByRole("button", { name: "Drehen" });
  expect(rotate).toHaveAttribute("title", "Drehen (Strg+E)");
  expect(rotate).toHaveAttribute("aria-keyshortcuts", "Control+E");
  expect(rotate).toHaveAttribute("aria-pressed", "true");
  expect(rotate.textContent).toBe("");
  expect(rotate.querySelector("svg")).not.toBeNull();
  fireEvent.click(rotate);
  expect(run).toHaveBeenCalledTimes(1);

  const measure = screen.getByRole("button", { name: "Messen" });
  expect(measure).toHaveAttribute("title", "Messen");
  expect(measure).not.toHaveAttribute("aria-keyshortcuts");
  expect(measure).not.toHaveAttribute("aria-pressed");

  const move = screen.getByRole("button", { name: "Versetzen" });
  expect(move).toHaveAttribute("title", "Versetzen: Nur eine Wand.");
  expect(move).toHaveAttribute("aria-disabled", "true");
  fireEvent.click(move);
  expect(run).toHaveBeenCalledTimes(1);
});

test("a click can leave the focus where it is", () => {
  render(
    <>
      <input aria-label="Abstand" />
      <SymbolButton icon="wall" name="Drehen" keepFocus />
    </>,
  );
  screen.getByRole("textbox").focus();

  // A prevented mousedown keeps the focus; fireEvent returns false then.
  expect(fireEvent.mouseDown(screen.getByRole("button", { name: "Drehen" }))).toBe(false);
});

test("the shortcuts are rewritten in one place, as text and for aria-keyshortcuts", () => {
  expect(shortcutText("Ctrl+E")).toBe("Strg+E");
  expect(shortcutText("Strg+Shift+Z")).toBe("Strg+Shift+Z");
  expect(ariaKeyShortcuts("Ctrl+E")).toBe("Control+E");
  expect(ariaKeyShortcuts("Strg+Shift+Z")).toBe("Control+Shift+Z");
  expect(ariaKeyShortcuts("Entf")).toBe("Delete");
  expect(ariaKeyShortcuts(undefined)).toBeUndefined();
});
