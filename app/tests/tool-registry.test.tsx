import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { describe, expect, it } from "vitest";

import type { ProjectPoint, ViewportDrag, ViewportPointer } from "../src/viewport";
import { DEFAULT_INPUT_AIDS } from "../src/workspace/InputAids";
import { MARQUEE_TOOL, MARQUEES } from "../src/workspace/Marquee";
import type { Selection } from "../src/workspace/Selection";
import { SessionSettingsProvider, useSessionSetting } from "../src/workspace/SessionSettings";
import { TOOLS, type ToolContext } from "../src/workspace/ToolRegistry";
import type { ToolName } from "./shellButtons";

// The tool „Markierungsbereich“ through its instance, without the app: what a tool of M5
// gets tested like (US 5 of #237). Its points snap to nothing here: the Storey has no walls,
// and „Fang“ is off.

const STOREY_ID = "storey-eg";

const NO_SELECTION: Selection = {
  ids: new Set(),
  hint: null,
  click: () => {},
  drag: () => {},
  preview: [],
  clear: () => false,
  selectable: (entityIds) => [...entityIds],
  select: () => {},
  selectNew: () => {},
};

/** The context of a tool on, over a Storey without components. */
function context(): ToolContext {
  return {
    storeyId: STOREY_ID,
    savedViewId: null,
    storeys: [],
    scene: { meshes: [], walls: [] },
    aids: { ...DEFAULT_INPUT_AIDS, snapping: false },
    handleChange: () => null,
    selection: NO_SELECTION,
    on: true,
    active: true,
    settingOrigin: false,
    beneath: null,
    edits: {
      editing: undefined,
      onPointer: () => {},
      cancel: () => false,
      startAt: () => {},
    },
    eyedropper: {
      actionFor: () => null,
      wallUnderPointer: null,
      onPointer: () => {},
      markPickedUp: () => {},
      onPick: () => false,
    },
    hovered: null,
    clearTrack: () => false,
    openSettings: () => {},
  };
}

/** The instance of „Markierungsbereich“ and the Markierungsbereich of the Storey it draws. */
function renderMarqueeTool() {
  return renderHook(
    () => {
      const instance = MARQUEE_TOOL.use(context());
      const [marquees] = useSessionSetting(MARQUEES);
      return { instance, marquee: marquees.get(STOREY_ID) ?? null };
    },
    {
      wrapper: ({ children }: { children: ReactNode }) => (
        <SessionSettingsProvider>{children}</SessionSettingsProvider>
      ),
    },
  );
}

function click(point: ProjectPoint): ViewportPointer {
  return { kind: "click", point, shift: false, alt: false, ctrl: false, pixelsPerMetre: 100 };
}

function drag(kind: ViewportDrag["kind"], from: ProjectPoint, to: ProjectPoint): ViewportDrag {
  return { kind, corners: [from, to], shift: false, entityIds: [], containedEntityIds: [] };
}

describe("Tool Registry", () => {
  it("draws a Markierungsbereich from two clicks on opposite corners", () => {
    const { result } = renderMarqueeTool();
    act(() => result.current.instance.onPointer(click({ x: 0, y: 0 })));
    expect(result.current.instance.hint).toBe(
      "Markierungsbereich: gegenüberliegende Ecke klicken, Escape bricht ab.",
    );
    act(() => result.current.instance.onPointer(click({ x: 2, y: 1 })));

    expect(result.current.marquee).toEqual({
      points: [
        { x: 0, y: 0 },
        { x: 2, y: 0 },
        { x: 2, y: 1 },
        { x: 0, y: 1 },
      ],
      scope: "single",
    });
    expect(result.current.instance.hint).toBe(
      "Markierungsbereich: erste Ecke klicken oder ein Rechteck ziehen.",
    );
  });

  it("draws a Markierungsbereich from a drag, showing it dashed while it lasts", () => {
    const { result } = renderMarqueeTool();
    act(() => result.current.instance.onDrag?.(drag("move", { x: 1, y: 1 }, { x: 3, y: 2 })));
    expect(result.current.instance.preview).toContainEqual({
      kind: "polygon",
      points: [
        { x: 1, y: 1 },
        { x: 3, y: 1 },
        { x: 3, y: 2 },
        { x: 1, y: 2 },
      ],
      dashed: true,
    });
    expect(result.current.marquee).toBeNull();

    act(() => result.current.instance.onDrag?.(drag("end", { x: 1, y: 1 }, { x: 3, y: 2 })));

    expect(result.current.marquee?.points).toEqual([
      { x: 1, y: 1 },
      { x: 3, y: 1 },
      { x: 3, y: 2 },
      { x: 1, y: 2 },
    ]);
  });

  it("drops the begun area with Escape, and then has nothing more to take back", () => {
    const { result } = renderMarqueeTool();
    act(() => result.current.instance.onPointer(click({ x: 0, y: 0 })));

    let escaped = false;
    act(() => {
      escaped = result.current.instance.escape();
    });
    expect(escaped).toBe(true);
    expect(result.current.instance.hint).toBe(
      "Markierungsbereich: erste Ecke klicken oder ein Rechteck ziehen.",
    );
    expect(result.current.instance.preview).toEqual([]);
    expect(result.current.marquee).toBeNull();

    act(() => {
      escaped = result.current.instance.escape();
    });
    expect(escaped).toBe(false);
  });

  it("names the tools of the shell helpers, for the unit and the end-to-end tests", () => {
    const names: readonly ToolName[] = TOOLS.map((tool) => tool.action.label);
    expect(names).toEqual(["Auswahl", "Wand", "Decke", "Fenster", "Tür", "Treppe", "Messen", "Markierungsbereich"]);
    // The end-to-end tests cannot import the app; their list is checked here.
    const e2e = readFileSync(resolve(__dirname, "../e2e/shellButtons.ts"), "utf8");
    const union = /export type ToolName =([^;]*);/.exec(e2e)?.[1] ?? "";
    expect([...union.matchAll(/"([^"]+)"/g)].map((match) => match[1])).toEqual(names);
  });
});
