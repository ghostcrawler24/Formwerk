import { describe, expect, it } from "vitest";

import { placeOf, type Action } from "../src/layout/contract";

/** An action with what decides its place, the rest as any. */
function action(place: Pick<Action, "group" | "menu" | "panel">): Action {
  return { id: "probe", label: "Probe", run: () => {}, ...place };
}

describe("where an action stands (#253)", () => {
  it("puts a tool into the toolbar, also one that names a menu", () => {
    expect(placeOf(action({ group: "tool" }))).toBe("toolbar");
    expect(placeOf(action({ group: "tool", menu: "settings" }))).toBe("toolbar");
  });

  it("puts an input aid into the snap palette, also one that names a menu", () => {
    expect(placeOf(action({ group: "snap" }))).toBe("aids");
    expect(placeOf(action({ group: "snap", menu: "project" }))).toBe("aids");
  });

  it("puts a command without a menu into the topbar, also one without a group", () => {
    expect(placeOf(action({ group: "command" }))).toBe("topbar");
    expect(placeOf(action({}))).toBe("topbar");
  });

  it("puts a command that names a menu into that menu", () => {
    expect(placeOf(action({ menu: "project" }))).toBe("menu:project");
    expect(placeOf(action({ group: "command", menu: "attributes" }))).toBe("menu:attributes");
    expect(placeOf(action({ menu: "settings" }))).toBe("menu:settings");
  });

  it("puts the switch of a panel among the switches of the panels, unless it names a menu", () => {
    expect(placeOf(action({ panel: "find-select" }))).toBe("panel");
    expect(placeOf(action({ group: "command", panel: "find-select", menu: "settings" }))).toBe(
      "menu:settings",
    );
  });
});
